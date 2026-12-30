// Adapted, December 2026, from Florida Driving Sim (GPL-3.0-or-later, see NOTICE).
//! Pure-Rust RGBA8 panel and notification rasterizer for Mod API v4 (Task 155).
//!
//! Renders `Surface::Menu` (left), `Surface::Hud` (top-right), and transient
//! `Notice` toasts (bottom-center) into a straight-alpha RGBA8 buffer submitted
//! to WinMac's overlay (`winmac_gpu::overlay::external`) only when dirty.
//! Zero Wine GDI/font dependencies; 0 ms GPU cost when hidden.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Panel placement surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    Menu = 0,
    Hud = 1,
    Notice = 2,
}

/// Span colour palette matching `larp_mod_api::Tone`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Text,
    Heading,
    Dim,
    Value,
    Good,
    Warn,
    Accent,
    Rgb([u8; 3]),
}

impl Tone {
    pub fn from_raw(tone: u8, rgb: [u8; 3]) -> Self {
        match tone {
            0 => Self::Text,
            1 => Self::Heading,
            2 => Self::Dim,
            3 => Self::Value,
            4 => Self::Good,
            5 => Self::Warn,
            6 => Self::Accent,
            _ => Self::Rgb(rgb),
        }
    }

    fn rgba(self) -> [u8; 4] {
        let [r, g, b] = match self {
            Self::Text => [238, 240, 244],
            Self::Heading => [255, 214, 102],
            Self::Dim => [156, 163, 175],
            Self::Value => [130, 204, 255],
            Self::Good => [118, 232, 138],
            Self::Warn => [255, 180, 92],
            Self::Accent => [255, 148, 88],
            Self::Rgb(c) => c,
        };
        [r, g, b, 255]
    }
}

/// Row style matching `larp_mod_api::Band`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Band {
    Plain,
    Title,
    Selected,
    Rule,
    Head,
    Meter { value: u16, rgb: [u8; 3], thick: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub column: u16,
    pub text: String,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub band: Band,
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    pub columns: u16,
    pub rows: Vec<Row>,
}

struct OverlayState {
    surfaces: [Option<(u32, Panel)>; 2],
    notices: Vec<(String, Instant)>,
    notice_panel: Option<Panel>,
    last_rendered_gen: u64,
    last_rendered_size: (u32, u32),
    overlay_visible: bool,
    canvas: Vec<u8>,
}

static STATE: Mutex<OverlayState> = Mutex::new(OverlayState {
    surfaces: [None, None],
    notices: Vec::new(),
    notice_panel: None,
    last_rendered_gen: 0,
    last_rendered_size: (0, 0),
    overlay_visible: false,
    canvas: Vec::new(),
});

static GENERATION: AtomicU64 = AtomicU64::new(1);

fn bump_generation() {
    GENERATION.fetch_add(1, Ordering::Release);
}

/// Updates `Menu` or `Hud` panel owned by `owner_id`. Returns `true` if changed.
pub fn set_panel(surface: SurfaceKind, owner_id: u32, panel: Panel) -> bool {
    let idx = match surface {
        SurfaceKind::Menu => 0,
        SurfaceKind::Hud => 1,
        SurfaceKind::Notice => return false,
    };
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if state.surfaces[idx]
        .as_ref()
        .is_some_and(|(o, p)| *o == owner_id && *p == panel)
    {
        return false;
    }
    state.surfaces[idx] = Some((owner_id, panel));
    bump_generation();
    true
}

/// Hides `Menu` or `Hud` panel.
pub fn hide_panel(surface: SurfaceKind) {
    let idx = match surface {
        SurfaceKind::Menu => 0,
        SurfaceKind::Hud => 1,
        SurfaceKind::Notice => return,
    };
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if state.surfaces[idx].take().is_some() {
        bump_generation();
    }
}

/// Drops any panels owned by `owner_id` (used on mod unload).
pub fn clear_owner(owner_id: u32) {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let mut changed = false;
    for slot in &mut state.surfaces {
        if slot.as_ref().is_some_and(|(o, _)| *o == owner_id) {
            *slot = None;
            changed = true;
        }
    }
    if changed {
        bump_generation();
    }
}

/// Appends a transient bottom-center notice (capped at 5 simultaneous lines).
pub fn push_notice(text: String, duration: Duration) {
    if text.is_empty() {
        return;
    }
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    state.notices.push((text, Instant::now() + duration));
    let excess = state.notices.len().saturating_sub(5);
    if excess > 0 {
        state.notices.drain(..excess);
    }
    refresh_notices_locked(&mut state);
}

/// Expires stale notices and bumps the overlay generation if anything changed.
pub fn tick_notices() {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if state.notices.is_empty() && state.notice_panel.is_none() {
        return;
    }
    refresh_notices_locked(&mut state);
}

fn refresh_notices_locked(state: &mut OverlayState) {
    let now = Instant::now();
    state.notices.retain(|(_, until)| *until > now);
    let next = (!state.notices.is_empty()).then(|| {
        let mut lines: Vec<String> = Vec::new();
        for (text, _) in &state.notices {
            for wrapped in wrap_notice_lines(text, 72) {
                lines.push(wrapped);
            }
        }
        if lines.len() > 6 {
            let drain = lines.len() - 6;
            lines.drain(..drain);
        }
        let columns = lines
            .iter()
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(10)
            .max(10) as u16;
        Panel {
            columns,
            rows: lines
                .into_iter()
                .map(|text| Row {
                    band: Band::Plain,
                    spans: vec![Span {
                        column: 0,
                        text,
                        tone: Tone::Text,
                    }],
                })
                .collect(),
        }
    });
    if next != state.notice_panel {
        state.notice_panel = next;
        bump_generation();
    }
}

/// Chooses the overlay canvas dimensions from the current viewport size,
/// preserving aspect ratio while capping at 1920x1080 for fast CPU rasterization.
pub fn canvas_size(vp_w: u32, vp_h: u32) -> (u32, u32) {
    if vp_w == 0 || vp_h == 0 {
        return (1280, 720);
    }
    let max_w = 1920u32;
    let max_h = 1080u32;
    if vp_w <= max_w && vp_h <= max_h {
        return (vp_w, vp_h);
    }
    let scale = (f64::from(max_w) / f64::from(vp_w)).min(f64::from(max_h) / f64::from(vp_h));
    let w = ((f64::from(vp_w) * scale).round() as u32).clamp(320, max_w);
    let h = ((f64::from(vp_h) * scale).round() as u32).clamp(240, max_h);
    (w, h)
}

/// Synchronizes active panels/notices to Task 156's Direct-Metal RGBA8 overlay.
/// Fast-paths in nanoseconds when nothing changed since the last present.
pub fn sync_to_overlay(vp_w: u32, vp_h: u32) {
    tick_notices();
    let generation = GENERATION.load(Ordering::Acquire);
    let (cw, ch) = canvas_size(vp_w, vp_h);

    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if state.last_rendered_gen == generation && state.last_rendered_size == (cw, ch) {
        return;
    }

    let has_any = state.surfaces[0].is_some()
        || state.surfaces[1].is_some()
        || state.notice_panel.is_some();

    if !has_any {
        state.last_rendered_gen = generation;
        state.last_rendered_size = (cw, ch);
        if state.overlay_visible {
            state.overlay_visible = false;
            winmac_gpu::overlay::external::picture(None, (vp_w, vp_h));
        }
        return;
    }

    let menu = state.surfaces[0].as_ref().map(|(_, p)| p.clone());
    let hud = state.surfaces[1].as_ref().map(|(_, p)| p.clone());
    let notice = state.notice_panel.clone();

    let needed = (cw as usize) * (ch as usize) * 4;
    if state.canvas.len() != needed {
        state.canvas.resize(needed, 0);
    } else {
        state.canvas.fill(0);
    }

    render_all(
        &mut state.canvas,
        cw,
        ch,
        menu.as_ref(),
        hud.as_ref(),
        notice.as_ref(),
    );
    state.last_rendered_gen = generation;
    state.last_rendered_size = (cw, ch);

    winmac_gpu::overlay::external::picture(Some((cw, ch, &state.canvas)), (vp_w, vp_h));
    state.overlay_visible = true;
}

/// Renders up to three panels (`menu`, `hud`, `notice`) into an RGBA8 buffer
/// of dimensions `width x height`.
pub fn render_all(
    buf: &mut [u8],
    width: u32,
    height: u32,
    menu: Option<&Panel>,
    hud: Option<&Panel>,
    notice: Option<&Panel>,
) {
    let scale = if height >= 960 { 2u32 } else { 1u32 };
    let cell_w = 8 * scale + scale; // 1 px tracking between 8x8 glyphs
    let cell_h = 8 * scale + 4 * scale;
    let pad_x = 8 * scale;
    let pad_y = 6 * scale;

    for (slot, panel) in [
        (SurfaceKind::Menu, menu),
        (SurfaceKind::Hud, hud),
        (SurfaceKind::Notice, notice),
    ] {
        let Some(panel) = panel else { continue };
        let pw = (u32::from(panel.columns) * cell_w + pad_x * 2).min(width);
        let ph = (panel_content_height(panel, cell_h, scale) + pad_y * 2).min(height);
        if pw == 0 || ph == 0 {
            continue;
        }
        let (px, py) = match slot {
            // Centered horizontally so online menus/chat stay clear of both
            // the middle-left FPS HUD (`⌥⌘F`) and right-side Controls HUD (`⌥⌘K`).
            SurfaceKind::Menu => (width.saturating_sub(pw) / 2, height / 6),
            SurfaceKind::Hud => (
                width.saturating_sub(pw + 16 * scale),
                16 * scale,
            ),
            SurfaceKind::Notice => (
                width.saturating_sub(pw) / 2,
                height.saturating_sub(height / 8 + ph),
            ),
        };
        let px = px.min(width.saturating_sub(pw));
        let py = py.min(height.saturating_sub(ph));
        render_panel(buf, width, height, px, py, pw, ph, panel, scale, cell_w, cell_h, pad_x, pad_y);
    }
}

fn wrap_notice_lines(text: &str, max_cols: usize) -> Vec<String> {
    let max_cols = max_cols.max(12);
    let mut out = Vec::new();
    for raw_line in text.lines() {
        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            let word_len = word.chars().count();
            if current.is_empty() {
                if word_len <= max_cols {
                    current.push_str(word);
                } else {
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        if chunk.chars().count() == max_cols {
                            out.push(std::mem::take(&mut chunk));
                        }
                        chunk.push(ch);
                    }
                    current = chunk;
                }
            } else if current.chars().count() + 1 + word_len <= max_cols {
                current.push(' ');
                current.push_str(word);
            } else {
                out.push(std::mem::take(&mut current));
                if word_len <= max_cols {
                    current.push_str(word);
                } else {
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        if chunk.chars().count() == max_cols {
                            out.push(std::mem::take(&mut chunk));
                        }
                        chunk.push(ch);
                    }
                    current = chunk;
                }
            }
        }
        if !current.is_empty() {
            out.push(current);
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn panel_content_height(panel: &Panel, cell_h: u32, scale: u32) -> u32 {
    panel
        .rows
        .iter()
        .map(|row| row_height(&row.band, cell_h, scale))
        .sum()
}

fn row_height(band: &Band, cell_h: u32, scale: u32) -> u32 {
    match band {
        Band::Head => cell_h * 2,
        Band::Rule => (cell_h / 2).max(4 * scale),
        Band::Meter { thick, .. } => u32::from(*thick).max(4) * scale + 4 * scale,
        Band::Plain | Band::Title | Band::Selected => cell_h,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_panel(
    buf: &mut [u8],
    cw: u32,
    ch: u32,
    px: u32,
    py: u32,
    pw: u32,
    ph: u32,
    panel: &Panel,
    scale: u32,
    cell_w: u32,
    cell_h: u32,
    pad_x: u32,
    pad_y: u32,
) {
    // Translucent dark slate card with subtle border.
    fill_rect(buf, cw, ch, px, py, pw, ph, [16, 18, 24, 224]);
    let border = [72, 82, 104, 235];
    fill_rect(buf, cw, ch, px, py, pw, scale, border);
    fill_rect(buf, cw, ch, px, py + ph.saturating_sub(scale), pw, scale, border);
    fill_rect(buf, cw, ch, px, py, scale, ph, border);
    fill_rect(buf, cw, ch, px + pw.saturating_sub(scale), py, scale, ph, border);

    let mut y = py + pad_y;
    let max_y = py + ph.saturating_sub(pad_y);
    for row in &panel.rows {
        let rh = row_height(&row.band, cell_h, scale);
        if y >= max_y {
            break;
        }
        let draw_h = rh.min(max_y - y);
        match &row.band {
            Band::Title => fill_rect(buf, cw, ch, px + scale, y, pw.saturating_sub(scale * 2), draw_h, [34, 46, 72, 242]),
            Band::Selected => fill_rect(buf, cw, ch, px + scale, y, pw.saturating_sub(scale * 2), draw_h, [58, 92, 148, 244]),
            Band::Rule => {
                let ry = y + draw_h / 2;
                fill_rect(
                    buf,
                    cw,
                    ch,
                    px + pad_x,
                    ry,
                    pw.saturating_sub(pad_x * 2),
                    scale,
                    [110, 120, 142, 220],
                );
            }
            Band::Meter { value, rgb, thick } => {
                let bar_w = pw.saturating_sub(pad_x * 2);
                let bar_h = (u32::from(*thick).max(4) * scale).min(draw_h);
                let by = y + (draw_h.saturating_sub(bar_h)) / 2;
                fill_rect(buf, cw, ch, px + pad_x, by, bar_w, bar_h, [36, 40, 54, 236]);
                let fill_w = ((u64::from(bar_w) * u64::from(*value)) / 65_535) as u32;
                if fill_w > 0 {
                    fill_rect(
                        buf,
                        cw,
                        ch,
                        px + pad_x,
                        by,
                        fill_w.min(bar_w),
                        bar_h,
                        [rgb[0], rgb[1], rgb[2], 255],
                    );
                }
            }
            Band::Plain | Band::Head => {}
        }

        let glyph_scale = if matches!(row.band, Band::Head) {
            scale * 2
        } else {
            scale
        };
        let step_x = if matches!(row.band, Band::Head) {
            cell_w * 2
        } else {
            cell_w
        };
        let text_y = y + (draw_h.saturating_sub(8 * glyph_scale)) / 2;
        let max_x = px + pw.saturating_sub(pad_x);
        for span in &row.spans {
            let mut gx = px + pad_x + u32::from(span.column) * cell_w;
            let color = span.tone.rgba();
            for ch_scalar in span.text.chars() {
                if gx + 8 * glyph_scale > max_x {
                    break;
                }
                draw_glyph(buf, cw, ch, gx, text_y, ch_scalar, glyph_scale, color);
                gx += step_x;
            }
        }
        y += rh;
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_rect(
    buf: &mut [u8],
    cw: u32,
    ch: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    rgba: [u8; 4],
) {
    let x1 = (x.saturating_add(w)).min(cw);
    let y1 = (y.saturating_add(h)).min(ch);
    if x >= x1 || y >= y1 {
        return;
    }
    for row in y..y1 {
        let row_base = (row as usize * cw as usize + x as usize) * 4;
        for col in 0..(x1 - x) as usize {
            let off = row_base + col * 4;
            buf[off..off + 4].copy_from_slice(&rgba);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_glyph(
    buf: &mut [u8],
    cw: u32,
    ch: u32,
    x: u32,
    y: u32,
    c: char,
    scale: u32,
    rgba: [u8; 4],
) {
    let glyph = glyph_8x8(c);
    for (row_idx, &bits) in glyph.iter().enumerate() {
        if bits == 0 {
            continue;
        }
        let py = y + (row_idx as u32) * scale;
        if py >= ch {
            break;
        }
        for col_idx in 0..8u32 {
            if (bits & (0x80 >> col_idx)) != 0 {
                let px = x + col_idx * scale;
                fill_rect(buf, cw, ch, px, py, scale, scale, rgba);
            }
        }
    }
}

/// Clean-room 8x8 printable ASCII bitmap glyphs (`0x20..=0x7E`, MSB = leftmost pixel).
fn glyph_8x8(c: char) -> [u8; 8] {
    let code = if c.is_ascii() { c as u8 } else { b'?' };
    if !(0x20..=0x7E).contains(&code) {
        return FONT_8X8[(b'?' - 0x20) as usize];
    }
    FONT_8X8[(code - 0x20) as usize]
}

#[rustfmt::skip]
const FONT_8X8: [[u8; 8]; 95] = [
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // ' '
    [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00], // '!'
    [0x6C, 0x6C, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00], // '"'
    [0x36, 0x7F, 0x36, 0x36, 0x7F, 0x36, 0x00, 0x00], // '#'
    [0x18, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x18, 0x00], // '$'
    [0x62, 0x64, 0x08, 0x10, 0x26, 0x46, 0x00, 0x00], // '%'
    [0x38, 0x4C, 0x38, 0x76, 0xCC, 0xCC, 0x76, 0x00], // '&'
    [0x18, 0x18, 0x30, 0x00, 0x00, 0x00, 0x00, 0x00], // '\''
    [0x0C, 0x18, 0x30, 0x30, 0x30, 0x18, 0x0C, 0x00], // '('
    [0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x18, 0x30, 0x00], // ')'
    [0x00, 0x66, 0x3C, 0xFF, 0x3C, 0x66, 0x00, 0x00], // '*'
    [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00], // '+'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x30], // ','
    [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00], // '-'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00], // '.'
    [0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x00], // '/'
    [0x3C, 0x66, 0x6E, 0x76, 0x66, 0x66, 0x3C, 0x00], // '0'
    [0x18, 0x38, 0x18, 0x18, 0x18, 0x18, 0x7E, 0x00], // '1'
    [0x3C, 0x66, 0x06, 0x1C, 0x30, 0x60, 0x7E, 0x00], // '2'
    [0x3C, 0x66, 0x06, 0x1C, 0x06, 0x66, 0x3C, 0x00], // '3'
    [0x0C, 0x1C, 0x3C, 0x6C, 0x7E, 0x0C, 0x0C, 0x00], // '4'
    [0x7E, 0x60, 0x7C, 0x06, 0x06, 0x66, 0x3C, 0x00], // '5'
    [0x3C, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x3C, 0x00], // '6'
    [0x7E, 0x66, 0x0C, 0x18, 0x18, 0x18, 0x18, 0x00], // '7'
    [0x3C, 0x66, 0x66, 0x3C, 0x66, 0x66, 0x3C, 0x00], // '8'
    [0x3C, 0x66, 0x66, 0x3E, 0x06, 0x0C, 0x38, 0x00], // '9'
    [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00, 0x00], // ':'
    [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x30, 0x00], // ';'
    [0x0C, 0x18, 0x30, 0x60, 0x30, 0x18, 0x0C, 0x00], // '<'
    [0x00, 0x00, 0x7E, 0x00, 0x7E, 0x00, 0x00, 0x00], // '='
    [0x60, 0x30, 0x18, 0x0C, 0x18, 0x30, 0x60, 0x00], // '>'
    [0x3C, 0x66, 0x06, 0x1C, 0x18, 0x00, 0x18, 0x00], // '?'
    [0x3C, 0x66, 0x6E, 0x6A, 0x6E, 0x60, 0x3C, 0x00], // '@'
    [0x18, 0x3C, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x00], // 'A'
    [0x7C, 0x66, 0x66, 0x7C, 0x66, 0x66, 0x7C, 0x00], // 'B'
    [0x3C, 0x66, 0x60, 0x60, 0x60, 0x66, 0x3C, 0x00], // 'C'
    [0x78, 0x6C, 0x66, 0x66, 0x66, 0x6C, 0x78, 0x00], // 'D'
    [0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x7E, 0x00], // 'E'
    [0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x60, 0x00], // 'F'
    [0x3C, 0x66, 0x60, 0x6E, 0x66, 0x66, 0x3E, 0x00], // 'G'
    [0x66, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00], // 'H'
    [0x3C, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00], // 'I'
    [0x1E, 0x0C, 0x0C, 0x0C, 0x6C, 0x6C, 0x38, 0x00], // 'J'
    [0x66, 0x6C, 0x78, 0x70, 0x78, 0x6C, 0x66, 0x00], // 'K'
    [0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x7E, 0x00], // 'L'
    [0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x63, 0x00], // 'M'
    [0x66, 0x76, 0x7E, 0x7E, 0x6E, 0x66, 0x66, 0x00], // 'N'
    [0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00], // 'O'
    [0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60, 0x60, 0x00], // 'P'
    [0x3C, 0x66, 0x66, 0x66, 0x6A, 0x6C, 0x36, 0x00], // 'Q'
    [0x7C, 0x66, 0x66, 0x7C, 0x6C, 0x66, 0x66, 0x00], // 'R'
    [0x3C, 0x66, 0x60, 0x3C, 0x06, 0x66, 0x3C, 0x00], // 'S'
    [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00], // 'T'
    [0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00], // 'U'
    [0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00], // 'V'
    [0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00], // 'W'
    [0x66, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x66, 0x00], // 'X'
    [0x66, 0x66, 0x66, 0x3C, 0x18, 0x18, 0x18, 0x00], // 'Y'
    [0x7E, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00], // 'Z'
    [0x3C, 0x30, 0x30, 0x30, 0x30, 0x30, 0x3C, 0x00], // '['
    [0x80, 0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x00], // '\\'
    [0x3C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x3C, 0x00], // ']'
    [0x18, 0x3C, 0x66, 0x00, 0x00, 0x00, 0x00, 0x00], // '^'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7E, 0x00], // '_'
    [0x30, 0x18, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x00], // '`'
    [0x00, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E, 0x00], // 'a'
    [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x7C, 0x00], // 'b'
    [0x00, 0x00, 0x3C, 0x60, 0x60, 0x60, 0x3C, 0x00], // 'c'
    [0x06, 0x06, 0x3E, 0x66, 0x66, 0x66, 0x3E, 0x00], // 'd'
    [0x00, 0x00, 0x3C, 0x66, 0x7E, 0x60, 0x3C, 0x00], // 'e'
    [0x1C, 0x30, 0x7C, 0x30, 0x30, 0x30, 0x30, 0x00], // 'f'
    [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x3C], // 'g'
    [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00], // 'h'
    [0x18, 0x00, 0x38, 0x18, 0x18, 0x18, 0x3C, 0x00], // 'i'
    [0x0C, 0x00, 0x1C, 0x0C, 0x0C, 0x0C, 0x6C, 0x38], // 'j'
    [0x60, 0x60, 0x66, 0x6C, 0x78, 0x6C, 0x66, 0x00], // 'k'
    [0x38, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00], // 'l'
    [0x00, 0x00, 0x76, 0x7F, 0x6B, 0x63, 0x63, 0x00], // 'm'
    [0x00, 0x00, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00], // 'n'
    [0x00, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C, 0x00], // 'o'
    [0x00, 0x00, 0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60], // 'p'
    [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x06], // 'q'
    [0x00, 0x00, 0x7C, 0x66, 0x60, 0x60, 0x60, 0x00], // 'r'
    [0x00, 0x00, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x00], // 's'
    [0x30, 0x30, 0x7C, 0x30, 0x30, 0x30, 0x1C, 0x00], // 't'
    [0x00, 0x00, 0x66, 0x66, 0x66, 0x66, 0x3E, 0x00], // 'u'
    [0x00, 0x00, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00], // 'v'
    [0x00, 0x00, 0x63, 0x63, 0x6B, 0x7F, 0x36, 0x00], // 'w'
    [0x00, 0x00, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x00], // 'x'
    [0x00, 0x00, 0x66, 0x66, 0x66, 0x3E, 0x06, 0x3C], // 'y'
    [0x00, 0x00, 0x7E, 0x0C, 0x18, 0x30, 0x7E, 0x00], // 'z'
    [0x0E, 0x18, 0x18, 0x70, 0x18, 0x18, 0x0E, 0x00], // '{'
    [0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00], // '|'
    [0x70, 0x18, 0x18, 0x0E, 0x18, 0x18, 0x70, 0x00], // '}'
    [0x32, 0x4C, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // '~'
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_bands_into_non_empty_rgba_pixels() {
        let panel = Panel {
            columns: 36,
            rows: vec![
                Row {
                    band: Band::Title,
                    spans: vec![Span {
                        column: 1,
                        text: "FASTERMP ONLINE".into(),
                        tone: Tone::Heading,
                    }],
                },
                Row {
                    band: Band::Head,
                    spans: vec![Span {
                        column: 0,
                        text: "KiwiRP".into(),
                        tone: Tone::Good,
                    }],
                },
                Row {
                    band: Band::Selected,
                    spans: vec![Span {
                        column: 0,
                        text: "> Join Server".into(),
                        tone: Tone::Text,
                    }],
                },
                Row {
                    band: Band::Rule,
                    spans: vec![],
                },
                Row {
                    band: Band::Meter {
                        value: 32_768,
                        rgb: [80, 200, 120],
                        thick: 6,
                    },
                    spans: vec![],
                },
            ],
        };
        let (w, h) = canvas_size(1920, 1080);
        assert_eq!((w, h), (1920, 1080));
        assert_eq!(canvas_size(3840, 2160), (1920, 1080));
        let mut buf = vec![0u8; (w * h * 4) as usize];
        render_all(&mut buf, w, h, Some(&panel), None, None);
        let non_zero = buf.as_chunks::<4>().0.iter().filter(|px| px[3] > 0).count();
        assert!(non_zero > 10_000, "expected visible panel pixels, got {non_zero}");
        // Verify bright green meter fill pixel was drawn.
        let has_meter = buf
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[0] == 80 && px[1] == 200 && px[2] == 120 && px[3] == 255);
        assert!(has_meter, "expected meter bar fill color in canvas");
    }

    #[test]
    fn dirty_tracking_surfaces_and_notices_lifecycle() {
        let p = Panel {
            columns: 20,
            rows: vec![Row {
                band: Band::Plain,
                spans: vec![Span {
                    column: 0,
                    text: "Online".into(),
                    tone: Tone::Good,
                }],
            }],
        };
        assert!(set_panel(SurfaceKind::Menu, 1, p.clone()));
        assert!(!set_panel(SurfaceKind::Menu, 1, p));
        push_notice("Connected".into(), Duration::from_secs(5));
        sync_to_overlay(1280, 720);
        hide_panel(SurfaceKind::Menu);
        clear_owner(1);
        tick_notices();
    }
}
