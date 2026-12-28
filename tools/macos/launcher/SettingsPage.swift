// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import SwiftUI

struct SettingsPage: View {
    @ObservedObject var s: Session
    let open: (Page) -> Void
    /// The option whose explanation shows. The launcher keeps it while another page is open.
    @Binding var selection: String?
    @State private var tab = SettingsTab.picture
    @AppStorage("settingsInspector") private var inspector = true

    private var shown: [Option] {
        let active = Set(s.settings.active.map(\.id))
        return tab.options.filter { option in
            // Options of a lighting mode that is not chosen would only confuse; the others stay, dimmed.
            // The one that All switches opened is shown too, with what it needs.
            (active.contains(option.id) || option.id == selection || !(compute + hybrid).contains { $0.id == option.id }) && fgFits(option.id)
        }
    }

    // m2pro: a frame generation sub-option shows only with a generator it works with.
    private func fgFits(_ key: String) -> Bool {
        guard key.hasPrefix("WINMAC_METALFX_FG_") else { return true }
        let fg = s.settings.values["WINMAC_METALFX_FG"] ?? "1"
        if fg == "0" { return false }
        if key.hasPrefix("WINMAC_METALFX_FG_ZVD") { return fg == "mvfg" }
        if key.hasPrefix("WINMAC_METALFX_FG_DUCK") { return fg == "duck" }
        return true
    }

    var body: some View {
        SidePanel(title: "Explanation", shown: $inspector, width: 290) { page } side: {
            Explanation(s: s, option: shown.first { $0.id == selection } ?? shown.first)
        }
        .toolbar {
            ToolbarItem {
                Button { inspector.toggle() } label: { Label("Explanation", systemImage: "sidebar.right") }
                    .help(inspector ? "Hide the explanation" : "Show the explanation")
            }
        }
        .onAppear {
            if let selection, let holding = SettingsTab.holding(selection) { tab = holding }
            else { selection = shown.first?.id }
        }
        .onChange(of: tab) { if !shown.contains(where: { $0.id == selection }) { selection = shown.first?.id } }
    }

    private var page: some View {
        PageBody {
            F10Note(s: s, wins: s.f10Wins().filter { !ConfigMapping.personal.contains($0.id) })
            if tab == .picture { FramePath(settings: s.settings) }
            // In a narrow window the five tabs do not fit beside the explanation: a menu takes their place.
            ViewThatFits(in: .horizontal) {
                sections.pickerStyle(.segmented).labelsHidden().fixedSize()
                sections.pickerStyle(.menu).fixedSize()
            }
            if tab == .rays {
                RayFixCard(s: s) { rows(shown.filter { SettingsTab.rayFix.contains($0.id) }, headings: false) }
            }
            let rest = tab == .rays ? shown.filter { !SettingsTab.rayFix.contains($0.id) } : shown
            VStack(spacing: 0) { rows(rest) }.card().clipShape(RoundedRectangle(cornerRadius: 12))
            extras
        }
    }

    private func rows(_ options: [Option], headings: Bool = true) -> some View {
        ForEach(options) { option in
            if headings, let heading = SettingsTab.headings[option.id] {
                if option.id != options.first?.id { Divider() }
                Text(heading).font(.headline).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 16).padding(.top, 10)
            } else if option.id != options.first?.id { Divider().padding(.leading, 16) }
            OptionRow(s: s, option: option, selected: selection == option.id) { selection = option.id; inspector = true }
        }
    }

    private var sections: some View {
        Picker("Section", selection: $tab) { ForEach(SettingsTab.allCases) { Text($0.rawValue).tag($0) } }
    }

    @ViewBuilder private var extras: some View {
        switch tab {
        case .picture:
            if s.settings.values["RAYS"] == "1", s.settings.ignoredOverrides.contains(where: { s.settings.extra[$0] != nil }) {
                note("Hardware rays leaves out some of your extra switches for tracing and replacement shaders.")
            }
        case .effects:
            note("Turning an effect off leaves it out of the shaders that make it. The next start prepares those few shaders again.")
        case .speed:
            Panel {
                Text("Prepare shaders now").font(.headline)
                Text("The game makes most shaders while you play, which can stutter in new places. Preparing them first avoids that. All takes much longer than Recent, which covers what you met in earlier sessions. Your settings stay as they are.")
                    .foregroundStyle(.secondary).wraps()
                HStack {
                    Button("Prepare recent") { s.start(prepareRecent: true); if s.running { open(.log) } }
                    Button("Prepare all") { s.start(prewarmMode: "pipelines"); if s.running { open(.log) } }
                }.disabled(s.running || s.needsSetup || s.settings.exe.isEmpty)
            }
        case .game:
            Panel {
                Toggle(isOn: $s.settings.keepLog) {
                    Text("Keep a log of each session")
                    Text("Saved in bench-logs in the WinMac folder. Turn it on to look into a crash.").foregroundStyle(.secondary)
                }.toggleStyle(.switch)
            }
        case .world: EmptyView()
        case .advanced:
            note("Settings of the game's own file that its menus do not show. Default leaves each as it is; a choice is written before the next start.")
        case .rays:
            note("For Lighting = Hardware rays. Those below the first card are diagnostics, or did not help on an M2 Pro (see each).")
        case .zverdvd:
            note("Speed-ups ported from ZverDVD (GPL-3.0), each off unless turned on. Measure on this Mac before keeping one. Shader ones translate shaders again once.")
        }
    }

    private func note(_ text: String) -> some View { Text(text).font(.callout).foregroundStyle(.secondary).wraps() }
}

/// Enhanced's own control: every step of 5, and the levels to jump to. A drag moves only this view: the settings, which
/// draw the whole window again and are saved each time, get the number once it has stood still for a moment.
private struct RayQuality: View {
    let saved: Int
    let choose: (Int) -> Void
    @State private var moving: Int?

    var body: some View {
        let now = moving ?? saved
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("Ray quality").font(.callout.weight(.semibold))
                Spacer(minLength: 16)
                Text("\(now)%").monospacedDigit().foregroundStyle(.secondary)
            }
            Slider(value: Binding(get: { Double(now) }, set: { moving = Int($0.rounded()) }), in: 5...100, step: 5)
                .labelsHidden().accessibilityLabel("Ray quality").accessibilityValue("\(now) percent")
            HStack(spacing: 8) {
                ForEach(Settings.rayLevels, id: \.quality) { level in
                    Button("\(level.name) \(level.quality)%") { moving = nil; choose(level.quality) }
                        .disabled(level.quality == now)
                }
            }
        }
        .task(id: moving) {
            guard moving != nil, (try? await Task.sleep(for: .milliseconds(250))) != nil else { return }
            keep()
        }
        .onDisappear(perform: keep)
    }

    private func keep() {
        if let q = moving { choose(q); moving = nil }
    }
}

/// Ray tracing on an M1 or M2 as one choice, what each costs, and the settings of the indoor sky fix.
private struct RayFixCard<Rows: View>: View {
    @ObservedObject var s: Session
    @ViewBuilder let rows: () -> Rows

    /// Milliseconds of GPU a frame, measured on an M2 Pro on 27 and 28 December 2026.
    private static var costs: [(String, String)] { [
        ("Tracing the rays", "about 14 ms of a 74 ms frame"),
        ("Of it, light that bounces off things", "about 10 ms"),
        ("Keeping the scene ready for rays", "1 to 2 ms standing, about 5 moving"),
    ] }

    private var says: String {
        switch s.settings.rayMode {
        case .off: "The fastest. Light indoors and reflections are estimated from the picture."
        case .light: "Faster than complete rays, but on an M1 or M2 the rays find nothing: by day, sky light gets into rooms and tints them."
        case .enhanced:
            switch s.settings.rayQuality ?? 75 {
            case 80...: "Made to look like complete rays for less work: only small objects are missing from reflections, and moving people are brought up to date for rays every second time."
            case 60...: "Real rays for rooms, streets and reflections. Bounced light leaves out the far world. Under 70, people and other things their size are left out of reflections."
            case 25...: "Rays meet buildings and other large things only. People and furniture are missing from reflections, and from 50 down light in rooms is held close to an estimate from the picture."
            case 10...: "Reflections still come from the real scene, buildings mostly. Bounced light is an estimate from the picture."
            default: "The look of light rays with rooms held to their own light: no scene for rays, everything is an estimate from the picture."
            }
        case .full: "Rays find the real scene, so light indoors and reflections are right. The heaviest choice: these chips have no hardware for rays."
        case nil: "Another lighting mode is chosen in Picture. Pick one here to change it."
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 12) {
                Text("Ray tracing on M1 and M2").font(.headline)
                Picker("Ray tracing on M1 and M2", selection: Binding(
                    get: { s.settings.rayMode }, set: { if let mode = $0 { s.settings.choose(rays: mode) } })) {
                    ForEach(Settings.RayMode.allCases, id: \.self) { Text($0.rawValue).tag(Optional($0)) }
                }.pickerStyle(.segmented).labelsHidden().fixedSize()
                if s.settings.rayMode == .enhanced { RayQuality(saved: s.settings.rayQuality ?? 100) { s.settings.choose(rayQuality: $0) } }
                Text(says).font(.callout).foregroundStyle(.secondary).wraps()
                if s.settings.rayMode == .full || s.settings.rayMode == .enhanced {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(s.settings.rayMode == .enhanced ? "What complete rays cost" : "What makes it heavy").font(.callout.weight(.semibold))
                        ForEach(Self.costs, id: \.0) { name, cost in
                            HStack(alignment: .firstTextBaseline) {
                                Text(name).wraps()
                                Spacer(minLength: 16)
                                Text(cost).monospacedDigit().foregroundStyle(.secondary)
                            }.font(.callout).accessibilityElement(children: .combine)
                        }
                        Text("Measured on an M2 Pro. It changes with the place and the render size.").font(.caption).foregroundStyle(.secondary)
                    }
                }
            }.padding(16)
            if s.settings.rayMode == .full || s.settings.rayMode == .enhanced {
                Divider()
                rows()
            }
        }.card().clipShape(RoundedRectangle(cornerRadius: 12))
    }
}

/// One option: what it is, its menu, and a way back to its default.
struct OptionRow: View {
    @ObservedObject var s: Session
    let option: Option
    var selected = false
    var select: (() -> Void)?

    private var hint: String {
        switch option.id {
        case "RAYS": s.settings.lightingHint
        case "WINMAC_CONSOLE": s.settings.consoleHint
        case upscaler.id: s.settings.upscalerHint(fsrInstalled: s.fsrInstalled)
        case wineRuntime.id: s.settings.runtimeHint(arm64Installed: s.arm64Installed, crossArch: s.arm64CrossArch, outdated: s.arm64Outdated)
        default: option.hint
        }
    }

    var body: some View {
        let reason = s.settings.inactiveReason(option.id)
        HStack(spacing: 10) {
            // Only the words choose the row. A gesture around the menu and the button could take their clicks.
            if let select {
                Button(action: select) { words(reason).contentShape(Rectangle()) }.buttonStyle(.plain)
                    .accessibilityHint("Explains this option")
            } else { words(reason) }
            if s.settings.values[option.id] != nil {
                Button { set(nil) } label: { Image(systemName: "arrow.uturn.backward") }
                    .buttonStyle(.borderless).help("Back to the default")
                    .accessibilityLabel("Set \(option.name) back to its default")
            }
            OptionPicker(s: s, option: option) { select?() }.frame(width: 230, alignment: .trailing).disabled(reason != nil)
        }
        .padding(.horizontal, 16).frame(minHeight: 50)
        .background(selected ? mint.opacity(0.13) : .clear)
        .help(option.id)
    }

    private func words(_ reason: String?) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(option.name).fontWeight(.medium)
            if let reason {
                Text(reason).font(.callout).foregroundStyle(warning).wraps()
            } else if select == nil {
                // Controls has no explanation beside the list, so it shows the whole hint.
                let text = hint.isEmpty ? Catalogue.app[option.id]?.summary ?? "" : hint
                if !text.isEmpty { Text(text).font(.callout).foregroundStyle(.secondary).wraps() }
            } else if let info = Catalogue.app[option.id] {
                Text(info.gist).font(.callout).foregroundStyle(.secondary).lineLimit(3)
            }
        }.padding(.vertical, 10).frame(maxWidth: .infinity, alignment: .leading)
    }

    private func set(_ value: String?) {
        s.settings.choose(option.id, value)
        select?()
    }
}

/// The menu of an option, the same in Settings, Controls and All switches.
struct OptionPicker: View {
    @ObservedObject var s: Session
    let option: Option
    var changed: () -> Void = {}

    var body: some View {
        let isUpscaler = option.id == upscaler.id
        let fsr = !isUpscaler || s.fsrInstalled
        let grid = !isUpscaler || s.fsrReducedGrid
        return Picker(option.name, selection: Binding(
            get: { s.settings.values[option.id] }, set: { s.settings.choose(option.id, $0); changed() })) {
            Text(isUpscaler ? s.settings.upscalerDefault(fsrInstalled: fsr)
                 : PadOptions.byKey[option.id] != nil ? s.settings.padDefault(option) : defaultLabel).tag(nil as String?)
            ForEach(isUpscaler ? s.settings.upscalerChoices : option.id == "WINMAC_CONSOLE" ? s.settings.consoleChoices : option.choices, id: \.0) { value, label in
                Text(option.id == wineRuntime.id
                     ? s.settings.runtimeLabel(value, label, arm64Installed: s.arm64Installed, crossArch: s.arm64CrossArch)
                     : s.settings.upscalerLabel(value, label, fsrInstalled: fsr, reducedGrid: grid))
                    .tag(Optional(value))
                    .disabled((option.id == "WINMAC_OUTPUT" && !s.settings.supportsOutput(value))
                              || (!fsr && value.hasPrefix("fsr4-"))
                              || (!grid && Settings.needsReducedGrid(value))
                              || (option.id == wineRuntime.id && (!s.arm64Installed || (value == "arm64-crossarch" && !s.arm64CrossArch))))
            }
        }.labelsHidden()
    }

    /// "Default" says nothing; the catalogue knows the value behind it.
    private var defaultLabel: String {
        guard option.defaultLabel == "Default", let info = Catalogue.app[option.id] else { return option.defaultLabel }
        let value = info.defaultValue(family: MacHardware.familyNumber)
        guard !["unset", "unknown"].contains(value) else { return "Default" }
        let label = option.choices.first { $0.0 == value || (Double($0.0) != nil && Double($0.0) == Double(value)) }?.1 ?? info.label(value)
        return "\(label) (default)"
    }
}

/// Says which choices saved in the game beat the settings of the app, and takes them back.
struct F10Note: View {
    @ObservedObject var s: Session
    let wins: [F10Win]

    var body: some View {
        if !wins.isEmpty {
            HStack(alignment: .top, spacing: 12) {
                Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(warning).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 4) {
                    Text(wins.count == 1 ? "1 choice you made in the game with F10 is used instead"
                         : "\(wins.count) choices you made in the game with F10 are used instead").fontWeight(.semibold).wraps()
                    ForEach(wins) { win in
                        Text("\(win.name): \(win.chosen), not \(win.asked)").font(.callout).foregroundStyle(.secondary).wraps()
                    }
                }
                Spacer(minLength: 8)
                Button(wins.count == 1 ? "Clear it" : "Clear them") { s.clearF10(wins) }.disabled(s.running)
                    .help(s.running ? "Quit the game first." : "The game then uses the settings of WinMac. Your other F10 choices stay.")
            }.padding(14).frame(maxWidth: .infinity, alignment: .leading)
                .background(warning.opacity(0.1), in: RoundedRectangle(cornerRadius: 12))
        } else if !s.f10Cleared.isEmpty {
            HStack {
                Text("Cleared. The game uses the settings of WinMac from the next start.").wraps()
                Spacer(minLength: 8)
                Button("Undo") { s.undoF10() }.disabled(s.running)
                Button("OK") { s.forgetF10() }
            }.padding(14).frame(maxWidth: .infinity, alignment: .leading)
                .background(mint.opacity(0.1), in: RoundedRectangle(cornerRadius: 12))
        }
    }
}

/// What the selected option does, beside the list.
private struct Explanation: View {
    @ObservedObject var s: Session
    let option: Option?

    private var live: String? {
        switch option?.id {
        case "RAYS": s.settings.lightingHint
        case "WINMAC_CONSOLE": s.settings.consoleHint
        case upscaler.id: s.settings.upscalerHint(fsrInstalled: s.fsrInstalled)
        case wineRuntime.id: s.settings.runtimeHint(arm64Installed: s.arm64Installed, crossArch: s.arm64CrossArch, outdated: s.arm64Outdated)
        default: option.flatMap { $0.hint.isEmpty ? nil : $0.hint }
        }
    }

    var body: some View {
        ScrollView {
            if let option {
                VStack(alignment: .leading, spacing: 14) {
                    Text(option.name).font(.title3.bold())
                    if let info = Catalogue.app[option.id] {
                        // The option's own text says more about its choices, and changes with the state of this Mac.
                        Text(live ?? info.summary).wraps()
                        Divider()
                        SwitchFacts(info: info)
                    } else if let live { Text(live).wraps() }
                }.padding(18).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

/// The facts about a switch, the same in Settings and All switches.
struct SwitchFacts: View {
    let info: SwitchInfo
    /// The last list of shared configs this Mac loaded. Read once: the page is about explaining, not about news.
    private static let shared = ConfigCache.load()

    private var others: String? {
        let top = ConfigFacts.popular(info.key, in: Self.shared, catalogue: .app).prefix(3)
        guard let first = top.first, top.count > 1 || first.value != ConfigFacts.standard else { return nil }
        return top.map { "\($0.value): \($0.count)" }.joined(separator: ", ") + " of \(Self.shared.count) configs"
    }

    var body: some View {
        let mine = MacHardware.familyNumber
        VStack(alignment: .leading, spacing: 9) {
            Fact("Default", info.label(info.defaultValue(family: mine)))
            if let needs = info.needs { Fact("Needs", needs) }
            Fact("Status", info.status.label)
            if let others { Fact("Others use", others) }
        }
        // On a line of its own: a name broken with a hyphen could be copied wrongly.
        Text(info.key).font(.system(.callout, design: .monospaced)).foregroundStyle(.secondary)
            .lineLimit(1).minimumScaleFactor(0.6).textSelection(.enabled)
        Text("Tested on").font(.headline)
        VStack(alignment: .leading, spacing: 7) {
            ForEach(Catalogue.app.chips.families) { family in
                let result = info.tested?[String(family.family)]
                HStack(spacing: 8) {
                    Image(systemName: result == nil ? "circle.dashed" : "checkmark.circle.fill")
                        .foregroundStyle(result == nil ? AnyShapeStyle(.tertiary) : AnyShapeStyle(mint)).accessibilityHidden(true)
                    Text(family.label + (family.family == mine ? " (this Mac)" : ""))
                    Spacer()
                    Text(result == "measured" ? "Measured" : result == "played" ? "Played" : "No result").foregroundStyle(.secondary)
                }.font(.callout).accessibilityElement(children: .combine)
            }
        }
        if let effect = info.effect {
            Text("Result").font(.headline)
            Text(effect).font(.callout).textSelection(.enabled).wraps()
        }
    }
}

/// How large the game draws, and how large the picture becomes, to scale.
private struct FramePath: View {
    let settings: Settings

    var body: some View {
        let size = Self.output(settings)
        let drawn = Self.drawn(settings)
        let screen = Self.screen
        let fit = min(210 / screen.width, 130 / screen.height)
        HStack(spacing: 26) {
            ZStack(alignment: .bottomLeading) {
                frame(screen, fit, .secondary, fill: 0)
                frame(CGSize(width: min(size.width, screen.width), height: min(size.height, screen.height)), fit, mint, fill: 0.12)
                frame(drawn, fit, mint, fill: 0.9)
            }.accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 12) {
                let facts = [("The game draws", "About " + text(drawn)), ("Upscaled to", text(size)), ("Your display", text(screen))]
                // Side by side where they fit, else below each other.
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .top, spacing: 30) { ForEach(facts, id: \.0) { fact($0.0, $0.1).fixedSize() } }
                    VStack(alignment: .leading, spacing: 6) { ForEach(facts, id: \.0) { fact($0.0, $0.1).fixedSize() } }
                }
                Text(String(format: "%.1f million pixels are drawn for each frame. Fewer pixels means more frames per second.",
                            drawn.width * drawn.height / 1_000_000))
                    .font(.callout).foregroundStyle(.secondary).wraps()
            }
            Spacer(minLength: 0)
        }.padding(18).frame(maxWidth: .infinity, alignment: .leading).card()
    }

    private func text(_ size: CGSize) -> String { "\(Int(size.width)) × \(Int(size.height))" }

    private func fact(_ name: String, _ value: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name).font(.callout).foregroundStyle(.secondary)
            Text(value).font(.title3.weight(.semibold)).monospacedDigit()
        }.accessibilityElement(children: .combine)
    }

    private func frame(_ size: CGSize, _ fit: CGFloat, _ color: Color, fill: Double) -> some View {
        RoundedRectangle(cornerRadius: 4).fill(color.opacity(fill))
            .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(color, lineWidth: 1))
            .frame(width: size.width * fit, height: size.height * fit)
    }

    static var screen: CGSize {
        guard let main = NSScreen.main else { return CGSize(width: 2560, height: 1600) }
        return CGSize(width: main.frame.width * main.backingScaleFactor, height: main.frame.height * main.backingScaleFactor)
    }

    static func output(_ settings: Settings) -> CGSize {
        let parts = (settings.values["WINMAC_OUTPUT"] ?? "1920x1080").split(separator: "x").compactMap { Double($0) }
        return parts.count == 2 ? CGSize(width: parts[0], height: parts[1]) : CGSize(width: 1920, height: 1080)
    }

    /// Near the engine's own size, which moves it to a 16-pixel grid and past a few sizes that draw wrongly.
    static func drawn(_ settings: Settings) -> CGSize {
        let mode = settings.values["WINMAC_UPSCALER_MODE"] ?? "balanced"
        let scale = mode == "quality" ? 2.0 / 3 : mode.hasSuffix("%") ? (Double(mode.dropLast()) ?? 58) / 100 : 0.58
        let full = output(settings)
        return CGSize(width: (full.width * scale / 16).rounded() * 16, height: (full.height * scale / 16).rounded() * 16)
    }
}
