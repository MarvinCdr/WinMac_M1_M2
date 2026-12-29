// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import Foundation
import Metal

struct Option: Identifiable {
    let id: String
    let name: String
    let choices: [(String, String)]
    let hint: String
    /// What "Default" means, shown beside it ("Off", "8"...); empty: not said.
    var def = ""
    var defaultLabel: String {
        switch id {
        case "WINMAC_CONSOLE": "Series S (default)"
        case "WINMAC_METAL_ASPECT_16_9": "Fit 16:9 (default)"
        case "WINMAC_UPSCALER_MODE": "Balanced (58%)"
        case "WINMAC_FIDELITYFX_METALFX": "FSR 4 Lite (default)"
        case "WINMAC_OUTPUT": "Game default"
        case "RAYS": "Automatic"
        case "WINMAC_PREWARM": "Automatic (default)"
        case "WINMAC_KEYMAP": "PC (default)"
        case "WINMAC_KEYS": "On (default)"
        case "WINMAC_WINE_RUNTIME": "Rosetta 2 (default)"
        default: def.isEmpty ? "Default" : "Default (\(def))"
        }
    }
    init(_ key: String, _ name: String, _ values: String = "1:On|0:Off", _ hint: String = "", def: String = "") {
        self.def = def
        id = ["RAYS", "RAYS_PLUS"].contains(key) ? key : "WINMAC_" + key
        self.name = name
        self.hint = hint
        choices = values.components(separatedBy: "|").map {
            // The value ends at the first colon; a label may hold colons of its own ("16:10").
            let parts = $0.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
            return (parts[0], parts.last!)
        }
    }
}

let quick = [
    // "ps5-pro" is the launcher's own value: the game gets Series X with WINMAC_PRO_LOOK (`environment`). It is the only
    // thing saved, so another choice here puts everything back as it was.
    Option("CONSOLE", "Console profile", "series-x:Series X|ps5-pro:PS5 Pro look (Series X, more detail)", "Series X needs more memory and GPU power."),
    Option("OUTPUT", "Output size", "640x360:*** 640x360 (Monitor)|640x400:*** 640x400 (Mac)|768x432:*** 768x432 (Monitor)|768x480:*** 768x480 (Mac)|896x504:*** 896x504 (Monitor)|960x540:*** 960x540 (Monitor)|960x600:*** 960x600 (Mac)|1024x576:*** 1024x576 (Monitor)|1024x640:*** 1024x640 (Mac)|1152x648:*** 1152x648 (Monitor)|1152x720:*** 1152x720 (Mac)|1280x720:1280x720 (Monitor)|1280x800:*** 1280x800 (Mac)|1408x792:*** 1408x792 (Monitor)|1440x900:*** 1440x900 (Mac)|1600x900:*** 1600x900 (Monitor)|1664x936:1664x936 (Monitor)|1680x1050:*** 1680x1050 (Mac)|1792x1008:*** 1792x1008 (Monitor)|1728x1080:1728x1080 (Mac)|1920x1080:1920x1080 (Monitor)|1920x1200:*** 1920x1200 (Mac)|2048x1152:*** 2048x1152 (Monitor)|2048x1280:*** 2048x1280 (Mac)|2304x1296:*** 2304x1296 (Monitor)|2304x1440:2304x1440 (Mac)|2560x1440:2560x1440 (Monitor)|2560x1600:*** 2560x1600 (Mac)|2880x1620:*** 2880x1620 (Monitor)|2880x1800:*** 2880x1800 (Mac)|3024x1890:*** 3024x1890 (Mac)|3200x1800:*** 3200x1800 (Monitor)|3456x2160:*** 3456x2160 (Mac)|3840x2160:3840x2160 (Monitor)|3840x2400:*** 3840x2400 (Mac)|5120x2880:*** 5120x2880 (Monitor)|5120x3200:*** 5120x3200 (Mac)|6912x4320:*** 6912x4320 (Mac)|7680x4320:*** 7680x4320 (Monitor)", "Series S normally outputs 1920 × 1080. The 16:10 sizes fill a MacBook screen with no black bars; At 2304 × 1440 on Series S, set Render quality to 44% to keep most of the frame rate. 2560 × 1440 and 3840 × 2160 need the Series X profile."),
    Option("RAYS", "Lighting", "0:No rays (fill)|1:Hardware rays|compute:Compute rays|hybrid:Hybrid (experimental)"),
    Option("APP", "Game as its own app", "1:On|0:Off", "macOS turns Game Mode on for the game in full screen. Screen recording and agents can also select it by name. On native ARM64 Wine this needs a loader such as CrossOver Preview's.")
]
let renderQuality = Option("UPSCALER_MODE", "Render quality",
    "quality:Quality|70%|68%|" + ((44...66).reversed().filter { $0 != 58 } + [42, 40, 38, 35, 33]).map { "\($0)%" }.joined(separator: "|"),
    "Balanced (58%) is the default. Quality uses the game’s original render size. Below 58% runs faster and looks softer; below 44% is untested; 68% and 70% go past the game's own Quality size, also untested. At 2304 × 1440, 44% renders about as much as Balanced does at 1728 × 1080.")
// The "fsr4-" values are the launcher's own: the game gets the temporal path with WINMAC_FSR4 and WINMAC_FSR4_MODE
// (tools/macos/fsr4). Unset is FSR 4 Lite on every Apple Silicon Mac (M1 to M4 run it on the port's slower kernels).
// Where the optional FSR 4 bridge is not installed, or FSR 4 cannot start, MetalFX temporal upscales.
let upscaler = Option("FIDELITYFX_METALFX", "Upscaler",
    "fsr4-lite:FSR 4 Lite|fsr4-lite-pixfix:FSR 4 Lite + pixel fix|fsr4-full:FSR 4.1.1 full model|fsr4-full-exact:FSR 4.1.1 full, exact math|fsr4-full-lossy:FSR 4.1.1 full, lossy|fsr4-lite-rg:FSR 4 Lite, reduced grid|fsr4-full-rg:FSR 4.1.1 full, reduced grid|temporal:MetalFX temporal|spatial:MetalFX spatial|bilinear:Bilinear|0:Game",
    "FSR 4 needs its optional component (Setup → FSR 4 upscaler → Install). Above 1920 × 1080 only FSR 4 Lite runs, and a component installed before 20 Dec 2026 must be installed again for it. Otherwise MetalFX temporal upscales. The full models cost more GPU time than Lite. The reduced-grid choices cost less and are lossy.")
let display = [
    renderQuality,
    Option("FRAME_RATE", "Frame-rate limit", "10|11|12|13|14|15|16|17|18|19|20|24|25|30|40|45|50|60|75|90|120",
           "The most frames a second the game makes (its own is 30). A limit at or just under your real frame rate keeps frames evenly paced. The world keeps its speed at any limit. A choice in F10 wins over this one."),
    upscaler,
    Option("METALFX_FG", "Frame generation", "0:Off|1:WinMac (MetalFX)|mvfg:ZverDVD (motion vectors)|duck:MetalDuck (picture flow)",
           "Requires macOS 26 and FSR 4 or MetalFX temporal. Doubles the frames shown; only the real ones count as fps. WinMac: MetalFX frame interpolation. ZverDVD: its own generator, made from the game's motion vectors and depth (cheaper on the GPU, fewer trails in ZverDVD's tests). MetalDuck: its block search, splatting and artifact guard, made from the two pictures (no Vision)."),
    Option("METALFX_FG_CLEAN", "Motion clean-up", "1:On|0:Off", "Mends the game's motion vectors before a frame is made (both generators)."),
    Option("METALFX_FG_EVEN", "Even frame pacing", "1:On|0:Off",
           "The made frame is shown half way between two real ones. Without it, below about 20 real fps the made frame comes at most 14 ms before the real one (gaps of 14 and 63 ms at 13 fps), so it hardly looks smoother. Adds no GPU work; the picture is shown a little later.", def: "Off"),
    // m2pro: ZverDVD generator's own rules (fg-mvfg.h).
    Option("METALFX_FG_ZVD_EDGE", "ZverDVD: shadow edges", "1:Compare both frames|2:Stronger|0:As made",
           "A shadow that moves with the camera (the car's own): its edge is taken from where the two frames agree better. Stronger also catches faint shadows."),
    Option("METALFX_FG_ZVD_RIM", "ZverDVD: picture edge line", "1:Remove|0:As made", "Removes a thin bright line along the picture's sides and bottom when driving ahead."),
    // m2pro: MetalDuck generator's own settings (fg-duck.h).
    Option("METALFX_FG_DUCK_MULT", "MetalDuck: frames shown", "1.5:1.5x|2:2x (one made frame)|2.5:2.5x|3:3x (two)|3.5:3.5x|4:4x (three)|4.5:4.5x|5:5x (four)|5.5:5.5x|6:6x (five)|6.5:6.5x",
           "How many pictures are shown for each real one. The motion is searched once for all of them, so each further frame costs less than the first. Whole numbers move most evenly: with a half, one real frame gets one made frame more than the next. More of them look smoother, not faster: the controls answer at the real frame rate.", def: "2x (one made frame)"),
    Option("METALFX_FG_DUCK_TEXT", "MetalDuck: whole text", "1:On|0:Off",
           "Letters, the map and other things that stand still on screen are kept whole in the made frames. They would be moved a little with the world behind them otherwise.", def: "Off"),
    Option("METALFX_FG_DUCK_GUARD", "MetalDuck: artifact guard", "balanced:Balanced|soft:Soft (for ~13 fps)|strong:Strong|off:Off",
           "When the two frames cannot be matched well (fast action), the made frame leans toward the nearer real one instead of tearing. Balanced starts at 0.3% of the picture unmatched, Strong at 0.1%, Soft at 2% (MetalDuck's steps were set for video; a game at low fps passes them on nearly every frame, so it looks less smooth). Off: always made, smoothest, tears in fast turns.", def: "Balanced"),
    Option("METALFX_FG_DUCK_FLOW", "MetalDuck: motion from", "picture:The pictures (like MetalDuck)|game:Game motion + pictures",
           "The pictures: motion found by comparing the two frames, as MetalDuck does without Vision. Game motion + pictures: the game's exact motion vectors, with the picture search fixing where they are wrong (smoke, shadows, glass).", def: "The pictures"),
    Option("METAL_ASPECT_16_9", "Aspect ratio", "0:Stretch to fill", "Fit keeps the picture in proportion with black bars where needed. Stretch fills the window or fullscreen display."),
    Option("METAL_PRESENT_FILTER", "Scaling filter", "nearest:Nearest|linear:Linear|metalfx:MetalFX|edge:Edge", "Edge: a cheaper scaler than MetalFX on the Metal 4 path."),
    Option("METAL_QUIT_KEY", "Command-Q quits at once", "1:On|0:Off", "Ends the game immediately, like Force Quit. Unsaved progress is lost."),
    Option("METAL_RETINA", "Retina resolution", "1:On|0:Off", "Try Off if the window stays black."),
    Option("HDR", "HDR (HDR10)", "1:On|0:Off",
           "Highlights go brighter than white on a screen with HDR, such as a MacBook Pro's XDR display. Other screens stay in SDR. On M5 Macs generated frames show much less tearing with it. You can also turn it off and on in the game: F10, HDR page. If the picture freezes at the start, turn it off."),
    Option("HDR_SCENE_WHITE", "HDR brightness", "150:150 nits|200:200 nits|250:250 nits|300:300 nits|350:350 nits|400:400 nits|450:450 nits|500:500 nits",
           "How bright plain white is in the HDR picture. Raise it if HDR looks too dark. The default is the game's own Paper White. Works with HDR on, macOS 26 or later."),
    Option("HDR_SHADOWS", "HDR dark areas", "0:As they are|0.5:A little brighter|1:Brighter|1.5:Clearly brighter|2:Much brighter|3:Very bright|4:Brightest",
           "Makes dark streets, rooms and nights easier to see. Lamps, signs and the sky stay as they are. The highest steps look flat. Works with HDR on, macOS 26 or later."),
    Option("PREWARM", "Shader cache", "1:Rescan before launch|full:All pipelines before launch|only:Prepare only|0:Off",
           "Prepare shaders, Metal IR, and standalone compute pipelines before play. All pipelines before launch prebuilds every graphics and compute pipeline from the shader pack before starting the game."),
    Option("METAL_FPS_OVERLAY", "Frame rate and pipeline progress"),
    Option("METAL_HUD_SCALE", "Counter size", "1|2|3|4|5|6"),
    Option("SETTINGS_MENU", "In-game settings (F10)")
]
func percentages(_ low: Int) -> String {
    stride(from: low, through: 150, by: 5).map { "\(Double($0)/100):\($0)%" }.joined(separator: "|")
}
let world = [
    Option("METAL_INIT_PROBE_RAYS", "Reflection speckle fix", "1:On|0:Off",
           "Clear stale ray directions to prevent colored flashes in reflections with stand-in lighting."),
    Option("WAIT_FOR_CULL", "Scenery flicker fix", "1:On|0:Off",
           "Wait for the GPU before culling distant scenery. Can stop trees and buildings blinking, but may lower frame rate."),
    Option("CROWD_DENSITY", "Crowds", percentages(0)),
    Option("TRAFFIC_DENSITY", "Traffic", percentages(0)),
    Option("DRAW_SCALE", "Draw distance", percentages(20))
]
// The screen-effect rows (crates/winmac-shader/src/emit/postfx.rs): each effect stays unless set to Off.
// Only the programs that make an effect are translated again, on the next start after a change.
let screenEffects = [
    Option("DEPTH_OF_FIELD", "Depth of field", "1:On|0:Off",
           "Off keeps the whole picture in focus, backgrounds in cutscenes and when aiming included."),
    Option("DARK_EDGES", "Dark screen edges", "1:On|0:Off",
           "Off removes the dark gradient at the top and bottom of the screen. It is strongest at night."),
    Option("VIGNETTE", "Vignette", "1:On|0:Off", "Off removes the darker corners."),
    Option("HEAT_HAZE", "Heat haze", "1:On|0:Off", "Off removes heat shimmer. The sky and haze stay.")
]
let inputOptions = [
    Option("KEYMAP", "Control layout", "pc:PC|playstation:PlayStation|xbox:Xbox (pre-PR #21)|legacy:Legacy",
           "PlayStation uses the PC keys with Cross, Circle, Square and Triangle prompts. Xbox restores the original controls and icons. Change layouts before launching."),
    Option("KEYS", "Press Enter on startup", ":Off", "By default, presses Enter after 20, 30 and 40 seconds."),
    Option("PROMPTS", "Button prompts", "auto:Follow input|keyboard:Keyboard|xbox:Xbox|playstation:PlayStation|nintendo:Nintendo",
           "Native DualSense input follows the last device used by default. Xbox layout keeps Xbox icons. Custom icons require a supported game build."),
    Option("HOST_PADS", "Game controllers", "1:On|0:Off", "Pair a DualSense, Xbox or other SDL-compatible controller with macOS before play."),
    Option("NATIVE_ANY_PAD", "Other controllers natively", "1:On|0:Off", "With DualSense native input on, also reads a DualShock 4 or another controller that macOS pairs but the game does not see."),
    Option("ONE_PAD", "Combine keyboard and controllers", "1:On|0:Off", "On by default. Turn off to expose separate controllers."),
    Option("MOUSE_PAD", "Mouse look"),
    Option("MOUSE_SENS", "Mouse speed", "0.5|0.75|1|1.25|1.5|1.75|2|2.5|3"),
    Option("MOUSE_DEADZONE", "Mouse dead zone", "0|0.05|0.1|0.15|0.2|0.25|0.3"),
    Option("STEER_RAMP", "Gradual steering"),
    Option("STICK_DEADZONE", "Stick dead zone", "0|0.05|0.1|0.15|0.2|0.25|0.3"),
    Option("PAD_RUMBLE", "Wine controller vibration", "1:On|0:Off", "Xbox and other Wine controllers. For native feedback, choose Configure next to DualSense.")
]
let wineRuntime = Option("WINE_RUNTIME", "Wine runtime",
    "arm64-crossarch:Native ARM64 (CrossArch)|arm64-fex:Native ARM64 (FEX)",
    "Rosetta 2 is the default. Native ARM64 removes Rosetta overhead on macOS 27+ (install under Setup → Native ARM64 Wine).")
let memoryOptions = [
    wineRuntime,
    Option("SET", "Performance & memory preset", "16gb:16 GB Mac|m4max-seriesx:M4 Max Series X RT", "Use 16 GB Mac on 16 GB Macs, or M4 Max Series X RT for Series X hardware ray tracing on Apple family 9 (measured on M4 Max 36 GB)."),
    Option("METAL_TEX_MIP_DROP", "Texture levels to skip", "0|1|2|3", "Higher values save memory and soften textures."),
    Option("METAL_BUDGET_GB", "Metal budget (GB)", (4...48).map(String.init).joined(separator: "|")),
    Option("METAL_GOVERNOR", "Release unused textures"),
    Option("METAL_NO_APP_NAP", "Prevent App Nap"),
    Option("METAL_NO_CACHE", "Bypass shader cache"),
    Option("DIAGNOSTICS", "Build with diagnostics")
]
let compute = [Option("COMPUTE_PACK", "Compute helpers of your shader folder"), Option("BVH_BRANCH", "Traversal mode", "2:Previous|3:Standard|4:Experimental")]
let hybrid = [Option("RAYS_PLUS", "Load all replacements")]
// Local add-on: the title's own settings.xml has these, without a menu in the title. winmac.sh writes a choice
// (WINMAC_GXML_<name>) into it before the start; Default leaves the file as it is. "(game)" marks the title's own value.
let advancedGraphics = [
    Option("GXML_anisotropicFiltering", "Anisotropic filtering", "0:Off (game)|2:2x|4:4x|8:8x|16:16x",
           "Keeps ground, roads and walls sharp at a slant and far away. Costs little GPU time."),
    Option("GXML_sharpenIntensity", "Game sharpening", "0.000000:Off|0.250000:25%|0.500000:50%|0.750000:75%|1.000000:100% (game)",
           "The game's own sharpening pass. Not tested with FSR 4 here."),
    Option("GXML_grassLod", "Grass detail", "0.400000:40%|0.600000:60%|0.800000:80% (game)|1.000000:100%",
           "How far grass keeps its detail. Lower runs faster."),
    Option("GXML_smallCullThreshold", "Small far objects", "1.000000:Normal (game)|2.000000:Hide sooner|3.000000:Hide much sooner",
           "Leaves out small objects far away sooner. Faster, rarely noticed."),
    Option("GXML_shadowParticleShadows", "Smoke and dust shadows", "true:On (game)|false:Off"),
    Option("GXML_shadowLongShadows", "Long shadows", "false:Off (game)|true:On", "Longer sun shadows at dawn and dusk. Costs GPU time."),
    Option("GXML_shadowAlphaTintedShadows", "Tinted shadows", "false:Off (game)|true:On", "Coloured shadows through glass and foliage. Costs GPU time."),
    Option("GXML_ssroSampleCount", "Corner shading samples", "1:1 (faster)|2:2 (game)", "Ambient occlusion: soft shading in corners and under objects."),
    Option("GXML_waterReflectionRes", "Water reflection detail", "256x128:Low|512x256:Normal (game)"),
    Option("GXML_waterReflectionSSR", "Water screen reflections", "true:On (game)|false:Off", "Reflections of what is on screen in water. Costs GPU time."),
    Option("GXML_treeTessellationEnabled", "Tree tessellation", "false:Off (game)|true:On", "Smoother tree trunks up close. Costs GPU time."),
    Option("GXML_volumetricsRaymarchResolutionUnclamped", "Fine volumetric fog", "false:Off (game)|true:On", "Finer fog and light shafts. Costs GPU time."),
    Option("GXML_rtDynamicShadows", "Ray-traced dynamic shadows", "true:On (game)|false:Off", "Only matters with hardware rays."),
    Option("GXML_directionalScreenSpaceShadowQuality", "Contact shadows", "0.000000:Off (game)|1.000000:On",
           "Fine sun shadows where objects touch the ground. Sharpens the soft ray-traced sun shadows. Costs little GPU time."),
]
// Local add-on: the Rays tab. Ray-structure switches of WinMac and ours, for Hardware rays.
let rayOptions = [
    Option("MTL4_RT_M3", "Indoor sky fix (M1 and M2)", "2:On, batched|1:On|0:Off",
           "Hardware rays on the Metal 4 queue, Macs without hardware ray tracing (M1, M2). Metal 4 cannot build ray structures where rays are emulated in software (Apple's validation says so on an M2 Pro): the builds silently did nothing and rooms saw the sky by day. With this the builds run on the Metal 3 queue and the rest stays on Metal 4. Test: a room by day; the log line 'size slots let go with a size N' should show N above 0. 'On, batched' also moves the layer's position copies between structure commands, so consecutive calls make one trip between the queues. Real structures make rays cost real GPU time: expect the Metal 3 queue's picture at a few ms less than the Metal 3 queue, not the old Metal 4 speed.", def: "Off"),
    Option("MTL4_RT_M3_LEAN", "Indoor sky fix: fewer barriers", "1:On|0:Off",
           "With the indoor sky fix: a barrier between the fix's small passes only where one reads what another writes. M2 Pro: about 75% of those barriers left out, ray-structure GPU time per run 6.5-10 → 5-6 ms, same picture, no faults.", def: "Off"),
    Option("MTL4_RT_M3_SPLIT", "Indoor sky fix: structures side by side", "1:On|0:Off",
           "With the indoor sky fix: the ray structures that do not wait for each other are prepared at the same time instead of one after the other. Same rays, same picture. In play on an M2 Pro, structure work took about 38% less GPU time while moving fast, and the same standing still.", def: "Off"),
    Option("REFLECT_MOST", "Reflection ray cap (trims every RT mode)", "200:200,000 rays|190:190,000 rays|180:180,000 rays|170:170,000 rays|160:160,000 rays|150:150,000 rays|140:140,000 rays|130:130,000 rays|120:120,000 rays|110:110,000 rays|100:100,000 rays|90:90,000 rays|80:80,000 rays|70:70,000 rays|60:60,000 rays|50:50,000 rays|40:40,000 rays|30:30,000 rays|20:20,000 rays",
           "The most reflection rays in one frame. It trims whatever the RT mode is, Complete and Enhanced 100% included: with a cap, Complete is no longer every ray. Only frames that ask for more rays than this lose some, and there some pixels take a neighbour's reflection. Lower is lighter and noisier. Off keeps every ray the game asks for. Gain not measured yet.", def: "Off, no cap"),
    Option("MTL4_CLAMP_BARRIER", "Fewer cuts in GPU work", "1:On|0:Off",
           "A light wait instead of a new block of work where the engine checks the size of indirect tasks. M2 Pro: no gain seen standing still, and one player saw reflections move oddly while turning the camera in a session with it (cause not confirmed). Off is the safe choice.", def: "Off"),
    Option("METAL_RT_WORLD", "Merged world", "1:On|0:Off",
           "The largest standing objects are traced as one structure, built in the background and renewed as you move; moving objects stay on their own. For the bounced-light rays and most of the transparent ones. Same rays, same reach. Faster in a bench, but in play on an M2 Pro it gave no gain in four sessions. Translates the ray shaders again the first time. Needs the positions pool (on by default).", def: "Off"),
    Option("METAL_RT_GOOD_BUILD", "Ray structures built for tracing", "1:Static geometry|2:All, until it first moves|0:Off",
           "Ray structures get Metal's full-quality build, so each ray walks less to find the same hit. On two real scenes of the game (M2 Pro) rays were only 3-10% faster, and builds took about 7 times longer: not worth it while driving. Same picture. Overrides fast-built structures.", def: "Off"),
    Option("METAL_RT_FAST_BUILD", "Fast-built ray structures", "1:On|0:Off",
           "Ray structures build about 7 times faster; on two real scenes of the game (M2 Pro) rays then took 3-10% longer. Same picture. The better choice while driving.", def: "Off"),
    Option("METAL_RT_KEEP_MB", "Keep rehydrated ray structures", "256:256 MB|512:512 MB|1024:1 GB",
           "A ray structure the game loads again with the same geometry (same bytes) is reused instead of built again. Counted on an M2 Pro while driving: about half the reloaded pieces, a third of their triangles, were seen before. Fewer structure builds in streaming bursts; uses that much more memory. Not measured in play yet.", def: "Off"),
    Option("LIGHTING_QUALITY", "Game lighting quality", "2:High|3:Highest",
           "The game's own lighting level, raised only (Series S uses 1; the game menu cannot lower it while this is set). 2: better shadows, same fps on an M2 Pro. 3: not tested.", def: "Game (1)"),
    Option("TITLE_GI", "Game global illumination", "0:Low|1:Series S (game)",
           "The game's own bounced-light level, written into its settings at start (WINMAC_TITLE_SET). The bounced-light rays are the costliest GPU work with Hardware rays on an M1/M2. Low: fewer of them; bounced light indoors may look rougher. Not measured yet.", def: "Game"),
    Option("TITLE_DUMP", "Log the game's quality levels", "1:On|0:Off",
           "Diagnostic: the log lists the game's own quality settings (GI, reflections, shadows, ray structures...) once at start. Changes nothing.", def: "Off"),
    Option("MTL4_RT_SYNC", "Fence ray-structure builds (indoor sky fix)", "1:Own encoders|2:Own encoders + barrier each",
           "Hardware rays, Metal 4 queue only. Structure builds, copies and size writes run in encoders of their own, ordered by the queue's fence, as on the Metal 3 queue (which shows clean interiors here). Test: a room by day with Hardware rays; the sky-blue light and blotches should go. Costs a few encoder breaks a frame.", def: "Off"),
    Option("MTL4_RT_SIZE_DIRECT", "Compacted sizes written directly", "1:On|0:Off",
           "Hardware rays, Metal 4 queue only. A structure's compacted size goes straight into its slot instead of through a staging copy. On the Metal 4 queue the game never compacted a structure in any log (thousands on Metal 3). The log line 'size slots let go with a size N, still 0 M' tells whether sizes arrive.", def: "Off"),
    Option("METAL_RT_ASK_PERCENT", "Tell the game full structure sizes", "100:Full size",
           "Hardware rays. A diagnostic and workaround: the game's ask for a compacted size is answered on the CPU with the structure's full size, so it never waits for the GPU's answer. Uses more memory (no compaction).", def: "Off"),
    Option("ARM64_MSC", "Native ARM64: Rosetta's shader converter", "rosetta:On",
           "Native ARM64 only (no effect on Rosetta 2). Shaders are converted with the converter the Rosetta 2 run uses (D3DMetal's, GPTK 4.0 beta 4) instead of the standalone Metal Shader Converter 4.0.3 in /usr/local/lib. Hardware rays faulted the GPU only on ARM64, where the converter was the one difference. First start recompiles pipelines (another cache folder). Test: Hardware rays on ARM64; the log names the converter and should show no 'mtl4 ... failed' lines.", def: "Off"),
    Option("METAL_RT_FAST_TRACE", "Structures for fast tracing", "1:Top levels|2:Top + static bottom levels|3:Static bottom levels only",
           "Hardware rays only. Ray structures are built for faster traversal (Metal's prefer-fast-intersection) at the cost of slower builds. Ray programs are about half the GPU time here, so faster traversal can pay. 2 also builds the never-updated bottom levels that way, once. M2 Pro: 1 tinted rooms yellow-green, 3 no gain. A Metal bench showed no change on Apple8.", def: "Off"),
    Option("METAL_RT_TOP_REFIT", "Update top levels in place", "12:12 in a row|6:6 in a row|24:24 in a row",
           "Hardware rays only. A top-level structure is updated where it stands instead of built again each frame, at most so many times in a row (the game builds five a frame). WinMac's note: 12 saved 0.8 ms on an M5. Updated structures trace a little slower. M2 Pro with the indoor sky fix: GPU fault at start, do not use.", def: "Off"),
    Option("METAL_RT_SKIP_STATIC_TLAS", "Reuse unchanged top levels", "1:On|0:Off",
           "Hardware rays only. A top level whose instances did not change is not built again. Measured here 23 Dec: no gain (14.1 vs 16.0 fps, inside the noise).", def: "Off"),
]
// Local add-on: GPU options measured on other Macs, not yet on M1/M2.
let m2Options = [
    Option("SHADER_CLEAN_PASSES", "Shader clean-up passes", "223:All (M4/M5 default)|31:Basic (M1/M2 default)",
           "WinMac cleans translated shaders with more passes on M4/M5 (same results, less GPU time); M1/M2 kept the basic set only because nobody had measured them. On an M1 Max, all passes with other switches: 15.8 → 19.5 fps. Translates shaders again once (a new cache of several GB).", def: "Default"),
    Option("METAL_DRAWABLE", "Full-screen picture size", "game:The game's size",
           "In full screen the final picture is made at the game's size and the window system scales it, instead of at the screen's size (2560x1440 here for a 1280x720 game). Less GPU work in full screen; no change in a window.", def: "Screen size"),
]
// Local add-on: speed-ups ported from ZverDVD (Animacustoms/ZverDVD_M1_Max, GPL-3.0), all off unless turned on here.
let zverdvdOptions = [
    Option("SUBRENDER_WORKERS", "Render workers", "6|4|8",
           "Threads that record the game's draw lists. WinMac's default is 8; ZverDVD uses the Mac's performance cores (6 on an M2 Pro), so no recording waits on an efficiency core.", def: "8"),
    Option("THREAD_PRIORITY", "Recording threads first", "record_high:Highest (ZverDVD)|record_all_pool:Above normal (fewer cores)",
           "The game's draw-list threads run above WinMac's own streaming and helper threads. ZverDVD: frame 59.0 → 53.2 ms, 21 → 23 fps at 720p. Above normal suits a Mac with fewer performance cores (on the motorway the world may load later with Highest). Off when Thread order is on.", def: "Off"),
    Option("METAL_NULL_GUARD", "Empty views read zeros", "1:On|0:Off",
           "Views with nothing behind them point at a small block of zeros instead of address 0. Only matters with bounds checks off (Bounds: graphics only): a stray read then finds zeros instead of faulting the GPU. No speed change by itself.", def: "Off"),
    Option("RCP_FAST", "Fast reciprocals", "1:On|0:Off",
           "Compute and pixel shaders use the GPU's own reciprocal (positions stay exact). ZverDVD: GPU −1.0 to −1.5 ms, no visible change. Translates shaders again once.", def: "Off"),
    Option("MINMAX_ZERO_SIGN", "Exact zero sign after fast min/max", "1:On|0:Off",
           "With fast min/max (on by default here), a reciprocal or square root of a min/max result gets the exact sign of zero, so no lone black or white specks from a wrong infinity. From ZverDVD's MED3_NAN fix. Costs a few GPU instructions; translates shaders again once.", def: "Off"),
    Option("NOFENCE", "Volumetric light without fences", "1:On|0:Off",
           "The 32 volumetric-light programs read the textures they write through read-only views, so the GPU waits less inside them. Same picture. ZverDVD: −0.75 ms in those programs. Translates them again once.", def: "Off"),
    Option("METAL_CLAMP_NO_SPLIT", "Indirect work without encoder splits", "1:On|0:Off",
           "On the Metal 3 queue, checked indirect dispatches follow a barrier instead of a new encoder (the Metal 4 queue's is WINMAC_MTL4_CLAMP_BARRIER). ZverDVD: neutral in play (−2.1 ms GPU in one bench, noise in another).", def: "Off"),
    Option("METAL_COPIES_IN_COMPUTE", "Copies in compute", "1:On|0:Off",
           "Small buffer copies next to compute work run inside it, with no blit encoder between. ZverDVD: −0.46 ms of encoder gaps.", def: "Off"),
    Option("METAL_TILE16", "Small tiles for small passes", "1:Up to 65,536 pixels|32768:Up to 32,768 pixels|16384:Up to 16,384 pixels",
           "Small render targets use 16 × 16 tiles so more GPU cores work on them. ZverDVD: up to −0.4 ms a small pass on an M1 Max; this M2 Pro has 16 GPU cores, so the best limit may be lower.", def: "Off"),
    Option("METAL_DETILE_BYTES", "Even texture work across threads", "1:On|0:Off",
           "Texture uploads are shared among threads by the bytes they read, not by texture size, so one big texture does not hold the rest back. Fewer stutters while streaming.", def: "Off"),
    Option("METAL_BG_REFRESH", "Texture refresh in the background", "1:On|0:Off",
           "The check of which textures changed starts right after each frame is shown, on a thread of its own, instead of holding back the next frame's first GPU work. ZverDVD's biggest stutter fix. A texture the game redraws on the CPU may show one frame later.", def: "Off"),
    Option("METAL_BG_NO_WAIT", "Don't wait for the texture refresh", "1:On|0:Off",
           "With Texture refresh in the background on: a submission does not wait for a refresh still running, unless it holds new textures. ZverDVD: submit wait 0.8–1.2 → 0.2 ms a frame. A changed texture may show a frame later.", def: "Off"),
    Option("KEPT_MIPS_MB", "Kept texture levels (MB)", "256|320|512|1024|1536",
           "How much already-read texture detail is kept to reuse when you come back to a place. Default is automatic: a 24th of WinMac's memory target, 128 to 512 MB, less when memory runs short (best on 16 GB). ZverDVD uses 1024 on 32 GB Macs: fewer textures read again. More memory.", def: "Automatic"),
    Option("METAL_STREAM_FAST", "Fast streaming (all parts)", "1:On|0:Off",
           "Turns on the streaming parts below that are not set themselves. CPU only: ZverDVD measured upload −1.7 ms and the CPU side of a frame −4.7 ms while moving, no GPU change. WinMac has two of its five parts.", def: "Off"),
    Option("METAL_UPLOAD_QUEUE", "Queue new textures once", "1:On|0:Off",
           "A texture streamed in is queued for its first upload once, not once for every slot that names it. Less lock waiting while the world streams in.", def: "Off"),
    Option("METAL_HASH_ONE_PASS", "Hash new textures in one pass", "1:On|0:Off",
           "A texture uploaded for the first time is read once to check it, not twice. Less CPU time while streaming.", def: "Off"),
    Option("METAL_RECT_VERTEX", "Rectangles without mesh emulation", "1:On|0:Off",
           "Rectangle draws (tiled lighting, weathering) are completed by their own vertex program instead of the mesh emulation, which costs the M2 a gap before each pass. ZverDVD: GPU −1.7 ms. Translates some shaders again once.", def: "Off"),
    Option("METAL_MESH_PULL", "Mesh draws as compute", "all:Every pass|1:Shadow maps only|0:Off",
           "Mesh draws run as compute before their pass, then as a plain draw (the M2 has no mesh hardware). A pass of 32 draws on an M2 Pro: 234 µs of GPU time without, 87 with it. Every pass is where the gain is; ZverDVD had GPU −8.8 ms on an M1 Max. The game’s mesh shaders are translated again once.", def: "Off"),
    Option("METAL_MESH_PULL_MORE", "Mesh pull: more pipelines", "clip,linked:Clip + linked|clip:Clip distances only|linked:Linked pairs only",
           "With Mesh draws as compute on: meshes with clip distances and linked mesh/pixel pairs are pulled too. ZverDVD: un-pulled draws 144 → 0, frame 59.3 → 57.2 ms (one run). Translates those meshes again once.", def: "Off"),
    Option("METAL_PULL_ONE_ENC", "Mesh pull: one encoder", "1:On|0:Off",
           "With Mesh draws as compute on: a pass's mesh kernels share their setup's encoder (one encoder switch less per pass). ZverDVD: encoder gaps −0.29 ms a frame; frame within noise.", def: "Off"),
    Option("METAL_PULL_LEAN", "Mesh pull: lean vertices", "reads:On",
           "With Mesh draws as compute on: mesh compute writes only the vertex channels the pixel shader reads. ZverDVD: mesh kernels −0.35 ms a frame; frame within noise. Translates those meshes again once.", def: "Off"),
    Option("METAL_MESH_PULL_AHEAD", "Mesh compute runs ahead", "1:On|0:Off",
           "With mesh draws as compute: a 1 GB ring instead of 512 MB, so a pass's compute runs beside the pass before it. Unproven in ZverDVD. Does nothing without the option above.", def: "Off"),
]
private let commonOptions = quick + display + world + screenEffects + advancedGraphics + inputOptions + memoryOptions + m2Options + zverdvdOptions + rayOptions
let allOptions = commonOptions + compute + hybrid

// Keep the controller page independent of Wine's input and rumble settings.
enum PadOptions {
    static let prefix = "WINMAC_DUALSENSE"
    static let rgb = prefix + "_LIGHT"
    static let steps = (0...10).map(String.init).joined(separator: "|")
    static let route = [
        Option("DUALSENSE", "Native input", "1:On|0:Off", "Use your DualSense over USB or Bluetooth with Metal."),
        Option("DUALSENSE_FEEDBACK", "Native feedback", "1:On|0:Input only", "Required for the DualSense page in F10."),
        Option("PROMPTS", "Button prompts", "auto:Follow input|keyboard:Keyboard|xbox:Xbox|playstation:PlayStation|nintendo:Nintendo", "Independent of routing. The controller diagram stays unchanged.")
    ]
    static let vibration = [
        Option("DUALSENSE_GRIP", "Grip vibration", steps),
        Option("DUALSENSE_BOOST", "Soft vibration boost", "0:Off|1:Light|2:Medium|3:High", "Lift faint effects while preserving silence and full impacts."),
        Option("DUALSENSE_PULSES", "Short grip pulses"),
        Option("DUALSENSE_SPLIT", "Grip routing", "0:Combined|1:Split", "Separate low and high tones when both grips are available."),
        Option("DUALSENSE_TRIGGER", "Trigger vibration", steps, "Resistance takes priority during a vehicle stop.")
    ]
    static let driving = [
        Option("DUALSENSE_NOTCH", "Adaptive triggers for driving", "1:On|0:Off", "Adds an R2 stop at 70% travel. Adjust braking and resistance in Advanced."),
        Option("DUALSENSE_BRAKE", "Brake resistance", "1:On|0:Off", "Add an L2 stop for recognized braking effects."),
        Option("DUALSENSE_EFFECTS", "Game effects", "1:On|0:Off", "Enable game lighting, adaptive triggers and additional brake detection."),
        Option("DUALSENSE_EARLY_BRAKE", "Early braking", "1:On|0:Off", "Prepares L2 after acceleration and between quick brake taps. Requires brake resistance and game effects."),
        Option("DUALSENSE_SPEED_LIMITER", "Adaptive speed limiter", "1:Allow|0:Off", "Changes driving input. Brake or squeeze R2 to 88% to override. F10 can pause it.")
    ]
    static let stops = [
        Option("DUALSENSE_RESISTANCE", "Vehicle resistance", "0:Off|10:10%|15:15%|20:20%|25:25%|30:30%|35:35%|40:40%"),
        Option("DUALSENSE_ADAPTIVE", "Adaptive resistance", steps, "Game effects outside vehicles.")
    ]
    static let observers = [
        Option("DUALSENSE_MAP", "Map gestures", "1:On|0:Off", "Enable map drag and pinch. Touchpad click always sends View."),
        Option("DUALSENSE_AUDIO", "USB audio observer", "1:On|0:Off", "Enables detailed grip effects over USB or Bluetooth by default. A muted or unavailable controller output falls back to ordinary vibration."),
        Option("DUALSENSE_USB_VOLUME", "Temporary USB volume", "0:Off|1:On", "Raise a silent controller to −12 dB for USB playback. Keep headphones unplugged. Restores the previous level when playback ends."),
        Option("DUALSENSE_USB_DETAIL", "USB detail enhancement", "1:Standard|2:Strong|0:Off", "Boost quiet effects by up to 2.5× or 6×. Both settings preserve full-scale impacts."),
        Option("DUALSENSE_SPEAKER", "USB speaker trial", "1:On|0:Off", "Enable speaker controls in F10, for USB and Bluetooth. Requires the USB audio observer and USB playback."),
        Option("DUALSENSE_TRACE", "Diagnostic trace", "1:On|0:Off", "Write controller activity summaries to the session log.")
    ]
    static let live = [
        Option("DUALSENSE_TOUCHPAD", "Touchpad", "0:Click|1:Map|2:Swipes|3:Both", "Swipes tap the D-pad. Map gestures require the map observer."),
        Option("DUALSENSE_LIGHT_MODE", "Light bar", "0:System|1:Game|2:Custom|3:Off|4:Blue|5:Red|6:Amber|7:White", "Game colors require game effects."),
        Option("DUALSENSE_AUDIO_MODE", "USB haptics", "0:Off|1:Trace only|2:USB playback", "One DualSense on USB or Bluetooth required. F10 shows actual availability and fallback."),
        Option("DUALSENSE_GAIN", "USB strength", steps, "Lower this for gentler vibration, also on Bluetooth. Zero also mutes the controller speaker.")
    ]
    static let speaker = [
        Option("DUALSENSE_CONTROLLER_SPEAKER", "Controller speaker", "1:On|0:Off", "Turn on to hear GPS and phone ringing from the pad on the next launch, over USB or Bluetooth."),
        Option("DUALSENSE_SCANNER", "Police scanner", "0:Off|1:Dispatch|2:Environmental radio|3:Automatic", "Dispatch plays when the game sends it. Automatic adds nearby radio during quiet periods. Off mutes only the scanner."),
        Option("DUALSENSE_SPEAKER_LEVEL", "Speaker volume", steps, "Zero mutes only the controller speaker.")
    ]
    static let all = route + vibration + driving + stops + observers + live + speaker
    static let byKey = Dictionary(uniqueKeysWithValues: all.map { ($0.id, $0) })
    // Presentation only. Collapsing Advanced must never change launch defaults or routing.
    static let basicKeys = Set(["", "_GRIP", "_NOTCH", "_CONTROLLER_SPEAKER", "_SPEAKER_LEVEL"].map { prefix + $0 })
    static let basics = all.filter { basicKeys.contains($0.id) }
    static let advanced: [(title: String, options: [Option], live: Bool)] = [
        ("Input and prompts", route, false),
        ("Vibration", vibration, true),
        ("Driving and game effects", driving, false),
        ("Resistance", stops, true),
        ("Gestures, USB and diagnostics", observers, false),
        ("Touchpad, light and USB", live, true),
        ("Radio", speaker, true)
    ].map { title, options, live in
        (title, options.filter { !basicKeys.contains($0.id) }, live)
    }
    static let keys = Set(byKey.keys).union([rgb])
    static let inherited = ProcessInfo.processInfo.environment
    static func valid(_ key: String, _ value: String) -> Bool {
        if key == rgb { return value.utf8.count == 6 && value.allSatisfy(\.isHexDigit) && value.allSatisfy(\.isASCII) }
        return byKey[key]?.choices.contains(where: { $0.0 == value }) == true
    }
}

extension Settings {
    var padBasics: [Option] {
        PadOptions.basics.filter {
            $0.id != "WINMAC_DUALSENSE_SPEAKER_LEVEL" || padActive($0.id)
        }
    }

    mutating func migratePad() {
        for key in Array(extra.keys) where PadOptions.keys.contains(key) || ["WINMAC_HOST_PADS", "WINMAC_ONE_PAD"].contains(key) {
            let old = extra.removeValue(forKey: key)
            if values[key] == nil { values[key] = old }
        }
        if let prompt = values["WINMAC_PROMPTS"] {
            let key = prompt.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            let aliases = ["switch": "nintendo", "0": "keyboard", "ps4": "playstation", "ps5": "playstation"]
            values["WINMAC_PROMPTS"] = aliases[key] ?? key
        }
    }

    mutating func resetPad(to seed: Settings = Settings()) {
        extra["WINMAC_DUALSENSE_SWIPES"] = seed.extra["WINMAC_DUALSENSE_SWIPES"]
        for key in PadOptions.keys {
            extra[key] = nil
            values[key] = seed.values[key]
        }
    }

    func padValue(_ key: String, parent: [String: String] = PadOptions.inherited) -> String? {
        values[key] ?? extra[key] ?? parent[key]
    }

    // Only a direct selection in Basic enables the two launch options. Restoring
    // a profile or disabling either advanced option must never re-enable it.
    mutating func selectPad(_ key: String, _ value: String?) {
        values[key] = value
        if key == "WINMAC_DUALSENSE_CONTROLLER_SPEAKER", value == "1" {
            values["WINMAC_DUALSENSE_AUDIO"] = "1"
            values["WINMAC_DUALSENSE_SPEAKER"] = "1"
        }
    }

    func padDisabledReason(_ key: String, parent: [String: String] = PadOptions.inherited) -> String? {
        // A saved color can always be cleared. The speaker switch enables its
        // own audio prerequisites, so only the general feedback gates apply.
        if key == PadOptions.rgb && values[key] != nil { return nil }
        if key == "WINMAC_DUALSENSE_CONTROLLER_SPEAKER" {
            return padRequirement("WINMAC_DUALSENSE_AUDIO", parent: parent)
        }
        return padRequirement(key, parent: parent)
    }

    var speakerHint: String {
        let key = "WINMAC_DUALSENSE_CONTROLLER_SPEAKER"
        guard padValue(key) != "0" else { return "Speaker off. Navigation plays through your Mac." }
        guard padActive(key) else {
            if padValue(key) == "1" {
                return "Wired audio disabled. Enable USB audio observer and USB speaker trial in Advanced."
            }
            return PadOptions.byKey[key]!.hint
        }
        let mode = padValue("WINMAC_DUALSENSE_AUDIO_MODE") ?? padAudioDefault()
        if mode != "2" { return "Select USB playback under Advanced → USB haptics or in F10 to hear sound." }
        if padValue("WINMAC_DUALSENSE_GAIN") == "0" { return "Set USB strength above zero in Advanced or F10 to hear sound." }
        if padValue("WINMAC_DUALSENSE_SPEAKER_LEVEL") == "0" { return "Raise Speaker volume above zero to hear sound." }
        let tip = padValue("WINMAC_DUALSENSE_USB_VOLUME") == "1"
            ? "Temporary USB volume is on. Leave the headphone jack empty."
            : "If the controller volume is at minimum, see Advanced → Temporary USB volume."
        return "Check F10 → DualSense → Test speaker after launch. " + tip
    }

    func padActive(_ key: String, parent: [String: String] = PadOptions.inherited) -> Bool {
        padRequirement(key, parent: parent) == nil
    }

    // Keep launch eligibility and the instructions for unlocking a row together.
    private func padRequirement(_ key: String, parent: [String: String]) -> String? {
        let prefix = PadOptions.prefix
        func on(_ suffix: String) -> Bool { padValue(prefix + suffix, parent: parent) == "1" }
        if key == "WINMAC_PROMPTS" {
            if playstationLayout { return "The PlayStation layout always shows PlayStation prompts. Choose PC to change them." }
            return xboxLayout ? "In Controls, set Control layout to PC or Legacy to change button prompts." : nil
        }
        if key == prefix { return nil }
        if padValue("WINMAC_HOST_PADS", parent: parent) == "0" {
            return "In Controls, turn on Game controllers."
        }
        guard on("") else { return "Turn on Native input under Basic." }
        if key == prefix + "_FEEDBACK" { return nil }
        if padValue(prefix + "_FEEDBACK", parent: parent) == "0" {
            return "Turn on Native feedback under Advanced → Input and prompts."
        }
        switch key {
        case "WINMAC_DUALSENSE_EARLY_BRAKE", "WINMAC_DUALSENSE_ADAPTIVE", "WINMAC_DUALSENSE_BRAKE",
             "WINMAC_DUALSENSE_EFFECTS", "WINMAC_DUALSENSE_RESISTANCE", "WINMAC_DUALSENSE_SPEED_LIMITER":
            guard on("_NOTCH") else { return "Turn on Adaptive triggers for driving under Basic." }
            if key == prefix + "_EARLY_BRAKE" {
                if !on("_BRAKE") && !on("_EFFECTS") { return "Turn on Brake resistance and Game effects above." }
                if !on("_BRAKE") { return "Turn on Brake resistance above." }
                if !on("_EFFECTS") { return "Turn on Game effects above." }
            }
            if key == prefix + "_ADAPTIVE" && !on("_EFFECTS") {
                return "Turn on Game effects under Advanced → Driving and game effects."
            }
        case "WINMAC_DUALSENSE_USB_DETAIL", "WINMAC_DUALSENSE_USB_VOLUME", "WINMAC_DUALSENSE_SPEAKER":
            if !on("_AUDIO") { return "Turn on USB audio observer above." }
        case "WINMAC_DUALSENSE_AUDIO_MODE", "WINMAC_DUALSENSE_GAIN":
            if !on("_AUDIO") { return "Turn on USB audio observer under Advanced → Gestures, USB and diagnostics." }
        case "WINMAC_DUALSENSE_CONTROLLER_SPEAKER", "WINMAC_DUALSENSE_SCANNER",
             "WINMAC_DUALSENSE_SPEAKER_LEVEL":
            if !on("_AUDIO") || !on("_SPEAKER") {
                let master = padValue(prefix + "_CONTROLLER_SPEAKER", parent: parent)
                if master == "0" || (master == nil && !on("_SPEAKER")) {
                    return key == prefix + "_SCANNER"
                        ? "Turn on Controller speaker under Basic to use the police scanner."
                        : "Turn on Controller speaker under Basic."
                }
                if !on("_AUDIO") && !on("_SPEAKER") {
                    return "Turn on USB audio observer and USB speaker trial under Advanced → Gestures, USB and diagnostics."
                }
                let needed = on("_AUDIO") ? "USB speaker trial" : "USB audio observer"
                return "Turn on \(needed) under Advanced → Gestures, USB and diagnostics."
            }
        default: break
        }
        return nil
    }

    func padAudioDefault(parent: [String: String] = PadOptions.inherited) -> String {
        padValue("WINMAC_DUALSENSE_AUDIO", parent: parent) == "1" ? "2" : "0"
    }

    func padDefault(_ option: Option, parent: [String: String] = PadOptions.inherited) -> String {
        let effects = padValue("WINMAC_DUALSENSE_EFFECTS", parent: parent) == "1"
        func fallback() -> String {
            switch option.id {
            case "WINMAC_PROMPTS":
                let layout = padValue("WINMAC_KEYMAP", parent: parent)
                if layout == "xbox" { return "xbox" }
                if layout == "playstation" { return "playstation" }
                if padValue(PadOptions.prefix, parent: parent) == "1",
                   padValue("WINMAC_HOST_PADS", parent: parent) != "0" { return "auto" }
                return layout == "legacy" ? "xbox" : "keyboard"
            case "WINMAC_DUALSENSE_FEEDBACK": return "1"
            case "WINMAC_DUALSENSE_GRIP", "WINMAC_DUALSENSE_TRIGGER", "WINMAC_DUALSENSE_GAIN": return "10"
            case "WINMAC_DUALSENSE_RESISTANCE": return "20"
            case "WINMAC_DUALSENSE_ADAPTIVE": return effects ? "5" : "0"
            case "WINMAC_DUALSENSE_USB_DETAIL": return "2"
            case "WINMAC_DUALSENSE_CONTROLLER_SPEAKER", "WINMAC_DUALSENSE_SCANNER":
                return padValue("WINMAC_DUALSENSE_SPEAKER", parent: parent) == "1" ? "1" : "0"
            case "WINMAC_DUALSENSE_SPEAKER_LEVEL": return "3"
            case "WINMAC_DUALSENSE_AUDIO_MODE": return padAudioDefault(parent: parent)
            case "WINMAC_DUALSENSE_LIGHT_MODE":
                if padValue(PadOptions.rgb, parent: parent) != nil { return "2" }
                return effects ? "1" : "0"
            case "WINMAC_DUALSENSE_TOUCHPAD":
                let map = padValue("WINMAC_DUALSENSE_MAP", parent: parent) == "1"
                let swipe = padValue("WINMAC_DUALSENSE_SWIPES", parent: parent) == "1"
                return String((map ? 1 : 0) + (swipe ? 2 : 0))
            default: return "0"
            }
        }
        let key = parent[option.id] ?? fallback()
        guard let label = option.choices.first(where: { $0.0 == key })?.1 else { return "Default" }
        return parent[option.id] == nil ? "Default · \(label)" : "Inherited · \(label)"
    }

    var padProblem: String? {
        for (key, value) in values where PadOptions.keys.contains(key) && !PadOptions.valid(key, value) {
            return key == PadOptions.rgb ? "Enter six hexadecimal digits for the DualSense light bar." : "Invalid \(key). Choose a value or reset DualSense."
        }
        if padActive(PadOptions.rgb), padValue("WINMAC_DUALSENSE_LIGHT_MODE") == "2",
           !PadOptions.valid(PadOptions.rgb, padValue(PadOptions.rgb) ?? "") {
            return "Custom light needs a six-digit RGB color."
        }
        return nil
    }
}

struct Settings: Codable {
    var exe = ""
    var folder = ""
    var profile = ""
    var keepLog = false
    var values: [String: String] = [:]
    var extra: [String: String] = [:]

    // The switch could previously be saved as a custom Advanced override.
    mutating func migrateAspectRatio() {
        let key = "WINMAC_METAL_ASPECT_16_9"
        if let old = extra.removeValue(forKey: key), values[key] == nil, old == "0" {
            values[key] = old
        }
    }

    // So could this one, and a custom value would win over the option's menu.
    mutating func migrateGameApp() {
        let key = "WINMAC_APP"
        if let old = extra.removeValue(forKey: key), values[key] == nil, ["0", "1"].contains(old) {
            values[key] = old
        }
    }

    static func validCustomKey(_ name: String) -> Bool {
        name.hasPrefix("WINMAC_") && name.utf8.count > 7 && name.utf8.dropFirst(7).allSatisfy {
            (65...90).contains($0) || (48...57).contains($0) || $0 == 95
        }
    }

    func supportsOutput(_ size: String) -> Bool {
        ["series-x", "ps5-pro"].contains(values["WINMAC_CONSOLE"] ?? "") || !["2560x1440", "3840x2160"].contains(size)
    }

    var hardwareRays: Bool { values["RAYS"] == "1" }

    /// The Upscaler menu says what will run: without the optional FSR 4 component, MetalFX temporal upscales
    /// whatever FSR 4 choice is saved, so the default is named for it and the FSR 4 choices cannot be picked.
    func upscalerDefault(fsrInstalled: Bool) -> String {
        fsrInstalled ? upscaler.defaultLabel : "MetalFX temporal (default)"
    }

    func upscalerLabel(_ value: String, _ label: String, fsrInstalled: Bool, reducedGrid: Bool = true) -> String {
        guard value.hasPrefix("fsr4-") else { return label }
        if fsrInstalled && !reducedGrid && Self.needsReducedGrid(value) { return label + " (reinstall FSR 4)" }
        return fsrInstalled ? label : label + " (not installed)"
    }

    /// The reduced-grid choices came with the port's v4.7 release: an install of v3.2 from before keeps its own
    /// modes, and lists these as needing the FSR 4 step on the Setup page run again.
    static func needsReducedGrid(_ value: String) -> Bool { value.hasPrefix("fsr4-") && value.hasSuffix("-rg") }

    static func fsrReducedGrid(root: URL, runtime: URL? = nil) -> Bool {
        FileManager.default.fileExists(atPath: (runtime ?? fsrRuntime(root: root))
            .appendingPathComponent("src/fsr41x/fsr41x_reduced_grid.h").path)
    }

    func upscalerHint(fsrInstalled: Bool) -> String {
        let saved = values[upscaler.id]?.hasPrefix("fsr4-") == true
        if fsrInstalled { return upscaler.hint + (Self.fsrNative ? "" : Self.fsrSlowerHint) }
        return (saved ? "FSR 4 is not installed, so MetalFX temporal upscales instead of this choice. " : "MetalFX temporal upscales. ")
            + "To use FSR 4, which keeps thin details steady in motion, install it on Setup → FSR 4 upscaler."
    }

    /// Said on M1 to M4, where FSR 4 is the default as on M5 and costs more.
    static let fsrSlowerHint = " On M1 to M4 FSR 4 costs more GPU time than on M5: choose MetalFX temporal if the frame rate matters more."

    /// Native ARM64 Wine requires macOS 27 (for Apple's cross-architecture-support entitlement).
    /// A variable so that the launcher test covers both cases on any Mac.
    static var arm64Supported = ProcessInfo.processInfo.isOperatingSystemAtLeast(
        .init(majorVersion: 27, minorVersion: 0, patchVersion: 0))

    var wineArm64: Bool {
        Self.arm64Supported && values[wineRuntime.id]?.hasPrefix("arm64-") == true
    }

    var arm64Translator: String? {
        guard Self.arm64Supported else { return nil }
        switch values[wineRuntime.id] {
        case "arm64-crossarch": return "crossarch"
        case "arm64-fex": return "fex"
        default: return nil
        }
    }

    func runtimeLabel(_ value: String, _ label: String, arm64Installed: Bool, crossArch: Bool) -> String {
        switch value {
        case "arm64-crossarch": return (arm64Installed && crossArch) ? label : label + " (not installed)"
        case "arm64-fex": return arm64Installed ? label : label + " (not installed)"
        default: return label
        }
    }

    /// Under the runtime's picker, for a Wine that `arm64WineOutdated` finds; the Setup page has its own line.
    static let arm64OutdatedHint = "Your Native ARM64 Wine is out of date, and its sound can start to stutter while you play. Update it on Setup → Native ARM64 Wine."

    func runtimeHint(arm64Installed: Bool, crossArch: Bool, outdated: Bool = false) -> String {
        if arm64Installed && outdated { return Self.arm64OutdatedHint }
        if arm64Installed && crossArch {
            return "Rosetta 2 is the default. Native ARM64 is installed with Apple CrossArchitecture.framework and FEX-darwin."
        }
        if arm64Installed {
            return "Rosetta 2 is the default. Native ARM64 is installed with FEX-darwin. To enable CrossArchitecture, add GPTK 4.0 beta 4+ or CrossOver Preview on Setup → Native ARM64 Wine."
        }
        return "Rosetta 2 runs the game by default. To use Native ARM64 Wine on macOS 27+, install it on Setup → Native ARM64 Wine."
    }

    /// Whether the GPU runs FSR 4 on the port's tensor kernels (Apple GPU family 10, M5). M1 to M4 run its slower
    /// simdgroup kernels: FSR 4 Lite is the default there too once installed, and the launcher says that it costs
    /// more GPU time. A variable so that the launcher test covers both cases on any Mac.
    static var fsrNative = MTLCreateSystemDefaultDevice().map { device in
        MTLGPUFamily(rawValue: 1010).map(device.supportsFamily) ?? false
    } ?? false

    /// Whether the PS5 Pro look is offered: Macs with 24 GB of memory or more. A variable so that the launcher test covers
    /// both cases on any Mac.
    static var proLook = ProcessInfo.processInfo.physicalMemory >> 30 >= 24

    /// The Console profile choices listed.
    var consoleChoices: [(String, String)] {
        quick[0].choices.filter { $0.0 != "ps5-pro" || Self.proLook }
    }

    /// Under the Console profile's picker.
    var consoleHint: String {
        guard Self.proLook else { return quick[0].hint }
        return quick[0].hint + " PS5 Pro look is Series X with the game's own picture settings turned up: more distant objects, sharper shadows and, with ray tracing on, full detail reflections. It makes the game prettier, not faster, and needs the most memory. Any other choice puts it all back."
    }

    /// The Upscaler choices listed: the default is FSR 4 Lite already.
    var upscalerChoices: [(String, String)] {
        upscaler.choices.filter { $0.0 != "fsr4-lite" }
    }

    /// The FSR 4 model asked for (a `WINMAC_FSR4_MODE`), or nil for another upscaler. Unset is FSR 4 Lite.
    var fsrMode: String? {
        let choice = values[upscaler.id] ?? "fsr4-lite"
        return choice.hasPrefix("fsr4-") ? String(choice.dropFirst(5)) : nil
    }

    var lightingHint: String {
        switch values["RAYS"] {
        case "0": "Usually fastest overall. Even fill lighting without ray tracing."
        case "1": "Usually the fastest ray tracing on supported Macs. Uses Metal ray queries."
        case "compute": "Slower ray tracing without hardware ray queries. Try 1280 × 720 for better performance."
        case "hybrid": "Experimental. Needs your own shader folder (custom variable WINMAC_SHADERS_DIR); without one it runs as Hardware rays."
        default: "Normally uses fill lighting. Choose No rays for speed or Hardware rays for fast ray tracing."
        }
    }

    // Let rays.sh discover the full pack even when a saved override or a parent
    // shell specifies a partial list, an external folder or disabled tracing.
    var ignoredOverrides: [String] {
        hardwareRays ? ["WINMAC_SHADER_REPLACE", "WINMAC_SHADER_REPLACE_DIR", "WINMAC_METAL_RT",
                        "WINMAC_RAY_SKIP", "WINMAC_AMBIENT", "WINMAC_ALPHA_LIGHT"] : []
    }

    /// MetalFX frame generation needs macOS 26. A variable so that the launcher test covers both cases on any Mac.
    static var frameGeneration = ProcessInfo.processInfo.isOperatingSystemAtLeast(
        .init(majorVersion: 26, minorVersion: 0, patchVersion: 0))

    var xboxLayout: Bool { values["WINMAC_KEYMAP"] == "xbox" }
    /// The PC keyboard layout with the title's prompts fixed to PlayStation symbols (the runtime's
    /// WINMAC_PROMPTS=playstation hook). The runtime itself only knows pc, xbox and legacy.
    var playstationLayout: Bool { values["WINMAC_KEYMAP"] == "playstation" }

    var active: [Option] {
        var options = commonOptions
        if xboxLayout {
            options.removeAll { ["WINMAC_PROMPTS", "WINMAC_ONE_PAD"].contains($0.id) }
        }
        if playstationLayout { options.removeAll { $0.id == "WINMAC_PROMPTS" } }
        switch values["RAYS"] {
        case "compute": options += compute
        case "hybrid": options += hybrid
        default: break
        }
        if !Self.arm64Supported { options.removeAll { $0.id == wineRuntime.id } }
        if !Self.frameGeneration
            || (fsrMode == nil && values[upscaler.id] ?? "temporal" != "temporal") {
            options.removeAll { $0.id.hasPrefix("WINMAC_METALFX_FG") }
        }
        if values["WINMAC_METALFX_FG"] == "0" { options.removeAll { $0.id == "WINMAC_METALFX_FG_CLEAN" } }
        if values["WINMAC_METALFX_FG"] != "mvfg" { options.removeAll { $0.id.hasPrefix("WINMAC_METALFX_FG_ZVD") } }
        if values["WINMAC_METALFX_FG"] != "duck" { options.removeAll { $0.id.hasPrefix("WINMAC_METALFX_FG_DUCK") } }
        return options
    }

    /// Switches that the game takes as on whenever they are there, 0 included. Off means leaving them out.
    static let onWhenSet: Set<String> = ["WINMAC_METAL_CPU_TIMES", "WINMAC_METAL_NO_CACHE", "WINMAC_METAL_ZERO_SCAN"]

    /// Why an option of `allOptions` is not used now, or nil while it is. Said beside its dimmed menu.
    func inactiveReason(_ id: String) -> String? {
        guard !active.contains(where: { $0.id == id }) else { return nil }
        func name(_ key: String) -> String { allOptions.first { $0.id == key }?.name ?? key }
        if id == wineRuntime.id { return "Needs macOS 27 or later." }
        if id.hasPrefix("WINMAC_METALFX_FG") {
            if !Self.frameGeneration { return "Needs macOS 26 or later." }
            if fsrMode == nil && values[upscaler.id] ?? "temporal" != "temporal" {
                return "Needs FSR 4 or MetalFX temporal. Change \(upscaler.name) first."
            }
            return "Turn on \(name("WINMAC_METALFX_FG")) first."
        }
        if xboxLayout && ["WINMAC_PROMPTS", "WINMAC_ONE_PAD"].contains(id) { return "The Xbox control layout decides this one." }
        if compute.contains(where: { $0.id == id }) { return "Set \(name("RAYS")) to Compute rays first." }
        if hybrid.contains(where: { $0.id == id }) { return "Set \(name("RAYS")) to Hybrid first." }
        return "Not used with your other settings."
    }

    /// The option that decides a switch in place of a value set by hand under All switches, or nil when that value
    /// reaches the game. `environment` below leaves out or replaces exactly these.
    func decider(_ key: String) -> Option? {
        if ignoredOverrides.contains(key) { return allOptions.first { $0.id == "RAYS" } }
        if fsrMode != nil && ["WINMAC_FSR4", "WINMAC_FSR4_MODE"].contains(key) { return upscaler }
        if arm64Translator != nil && ["WINMAC_WINE_ARM64", "WINMAC_ARM64_TRANSLATOR"].contains(key) { return wineRuntime }
        return nil
    }

    var environment: [String: String] {
        let keys = Set(active.map(\.id))
        var result = values.filter { key, value in
            keys.contains(key) || (PadOptions.keys.contains(key) && PadOptions.valid(key, value) && padActive(key))
        }
        result.removeValue(forKey: wineRuntime.id)
        if !profile.isEmpty { result["WINMAC_TITLE_PROFILE"] = profile }
        if !folder.isEmpty { result["WINMAC_GAME_DIR"] = "Z:" + folder.replacingOccurrences(of: "/", with: "\\") }
        if keepLog { result["WINMAC_METAL_HITCH_MS"] = "100" }
        for (key, value) in extra where key == "WINEMSYNC" || Self.validCustomKey(key) {
            if !PadOptions.keys.contains(key) { result[key] = value }
        }
        for key in Self.onWhenSet where result[key] == "0" { result.removeValue(forKey: key) }
        if let translator = arm64Translator {
            result["WINMAC_WINE_ARM64"] = "1"
            result["WINMAC_ARM64_TRANSLATOR"] = translator
        } else if padActive("WINMAC_DUALSENSE_SPEAKER"), padValue("WINMAC_DUALSENSE_SPEAKER") == "1" {
            result["BRIDGE_DIR"] = "metal-speaker-trial"
        }
        // FSR 4 takes MetalFX temporal's place on the same inputs, and frame generation works from them as before.
        if let mode = fsrMode {
            result[upscaler.id] = "temporal"
            result["WINMAC_FSR4"] = "412"
            result["WINMAC_FSR4_MODE"] = mode
        }
        // A look saved on a bigger Mac runs as plain Series X where it isn't offered.
        if result["WINMAC_CONSOLE"] == "ps5-pro" {
            result["WINMAC_CONSOLE"] = "series-x"
            if Self.proLook && result["WINMAC_PRO_LOOK"] == nil { result["WINMAC_PRO_LOOK"] = "1" }
        }
        if xboxLayout {
            result["WINMAC_PROMPTS"] = "xbox"
            result["WINMAC_ONE_PAD"] = "0"
        }
        if playstationLayout {
            result["WINMAC_KEYMAP"] = "pc"
            result["WINMAC_PROMPTS"] = "playstation"
        }
        result["WINMAC_GPU"] = "metal"
        if hardwareRays {
            result["RAYS_PLUS"] = "1"
            for key in ignoredOverrides { result.removeValue(forKey: key) }
        }
        // Hybrid needs a shader folder of the player's own. Without one the game would not start, so a saved
        // Hybrid choice runs as hardware rays.
        if values["RAYS"] == "hybrid", (result["WINMAC_SHADERS_DIR"] ?? "").isEmpty,
           (result["WINMAC_SHADER_REPLACE_DIR"] ?? "").isEmpty {
            result["RAYS"] = "1"
            result.removeValue(forKey: "RAYS_PLUS")
        }
        return result
    }

    var arguments: [String] { ["tools/macos/repro-native.sh", exe] }

    var command: String {
        func quote(_ s: String) -> String { "'" + s.replacingOccurrences(of: "'", with: "'\\''") + "'" }
        let unset = ignoredOverrides.isEmpty ? [] : ["env"] + ignoredOverrides.flatMap { ["-u", $0] }
        return (unset + environment.sorted { $0.key < $1.key }.map { $0.key + "=" + quote($0.value) }
            + arguments.map(quote)).joined(separator: " ")
    }

    func problem(root: URL) -> String? {
        if let padProblem { return padProblem }
        let fm = FileManager.default
        let base = root.resolvingSymlinksInPath().path.lowercased()
        for file in [exe, folder, profile] where !file.isEmpty {
            let path = URL(fileURLWithPath: file).resolvingSymlinksInPath().path.lowercased()
            if path == base || path.hasPrefix(base + "/") { return "Keep game files and profiles outside the WinMac folder." }
            var dir: ObjCBool = false
            if !fm.fileExists(atPath: file, isDirectory: &dir) || !fm.isReadableFile(atPath: file) || dir.boolValue != (file == folder) {
                return "Choose a readable path for \(file)."
            }
        }
        if environment["BRIDGE_DIR"] == "metal-speaker-trial" {
            for file in ["x86_64-unix/winmac_metal.so", "x86_64-windows/winmac_metal.dll"] {
                if !fm.isReadableFile(atPath: root.appendingPathComponent("target/metal-speaker-trial/" + file).path) {
                    return "Wired speaker support is missing. Run setup from the Setup page or turn off USB speaker trial in Controls → DualSense → Advanced."
                }
            }
        }
        if !fm.isExecutableFile(atPath: root.appendingPathComponent(arguments[0]).path) {
            return "Keep WinMac.app in the main WinMac folder next to setup.sh."
        }
        if exe.isEmpty || !exe.lowercased().hasSuffix(".exe") { return "Choose your game’s .exe file." }
        if folder.isEmpty { return "Choose your game folder." }
        return executableProblem()
    }

    /// Quick header check before launch. The loader still validates the PE image.
    private func executableProblem() -> String? {
        let choose = "Choose the 64-bit x86 (AMD64 PE32+) .exe from your game dump."
        let malformed = "The selected .exe has a missing or damaged PE header. " + choose
        let unreadable = "Could not read the selected .exe. Check its permissions or choose another file."

        // Nonblocking open avoids waiting on a FIFO. Inspect the opened file so symlinks still work.
        let fd = open(exe, O_RDONLY | O_NONBLOCK | O_CLOEXEC)
        guard fd >= 0 else { return unreadable }
        let file = FileHandle(fileDescriptor: fd, closeOnDealloc: true)
        defer { try? file.close() }
        var info = stat()
        guard fstat(fd, &info) == 0 else { return unreadable }
        guard (info.st_mode & S_IFMT) == S_IFREG else {
            return "Choose a regular file for the game .exe."
        }

        let dosSize = 64
        let coffEnd = 24  // PE signature (4 bytes) and COFF header (20 bytes).
        let prefixSize = coffEnd + 2  // Include the optional header magic.
        func word(_ bytes: Data, at offset: Int) -> UInt16 {
            UInt16(bytes[offset]) | (UInt16(bytes[offset + 1]) << 8)
        }

        do {
            guard let dos = try file.read(upToCount: dosSize), dos.count == dosSize,
                  word(dos, at: 0) == 0x5a4d else { return malformed }
            // e_lfanew is a signed 32-bit offset. Widen before doing any offset arithmetic.
            let peOffset = Int64(word(dos, at: 0x3c)) | (Int64(word(dos, at: 0x3e)) << 16)
            guard peOffset >= Int64(dosSize), peOffset <= Int64(Int32.max),
                  peOffset + Int64(prefixSize) <= info.st_size else { return malformed }
            try file.seek(toOffset: UInt64(peOffset))
            guard let pe = try file.read(upToCount: prefixSize), pe.count == prefixSize,
                  pe.prefix(4).elementsEqual([0x50, 0x45, 0, 0]) else { return malformed }

            let optionalSize = Int64(word(pe, at: 20))
            guard optionalSize >= 2, peOffset + Int64(coffEnd) + optionalSize <= info.st_size else {
                return malformed
            }
            let magic = word(pe, at: coffEnd)
            if magic == 0x010b { return "This game .exe is 32-bit (PE32). " + choose }
            // The fixed PE32+ optional header is 112 bytes, before any data-directory entries.
            guard magic == 0x020b, optionalSize >= 112 else { return malformed }

            let machine = word(pe, at: 4)
            if machine == 0xaa64 { return "This game .exe uses ARM64. " + choose }
            guard machine == 0x8664 else {
                return String(format: "This game .exe uses an unsupported CPU architecture (0x%04X). ", machine) + choose
            }
            return nil
        } catch {
            return unreadable
        }
    }

    func process(root: URL, prepareRecent: Bool = false, prewarmMode: String? = nil) -> Process {
        let p = Process()
        p.currentDirectoryURL = root
        p.executableURL = root.appendingPathComponent(arguments[0])
        p.arguments = Array(arguments.dropFirst())
        var base = Self.baseEnvironment
        for key in ignoredOverrides { base.removeValue(forKey: key) }
        var launch = base.merging(environment) { _, new in new }
        if let mode = prewarmMode {
            launch["WINMAC_PREWARM"] = mode
        } else if prepareRecent {
            launch["WINMAC_PREWARM"] = "recent"
        }
        p.environment = launch
        return p
    }

    static var baseEnvironment: [String: String] {
        var env = ProcessInfo.processInfo.environment
        env.removeValue(forKey: "WM_LAUNCHER_PRESET")
        env["PATH"] = "/opt/homebrew/bin:/usr/local/bin:\(NSHomeDirectory())/.cargo/bin:" + (env["PATH"] ?? "/usr/bin:/bin:/usr/sbin:/sbin")
        return env
    }

    /// Where tools/macos/fsr4/install.sh downloads the FSR 4 runtime: WinMac's own folder, since the port's own
    /// app keeps another version in `fsr4-native-macos` beside it.
    static let fsrDownload = URL(fileURLWithPath: NSHomeDirectory())
        .appendingPathComponent("Library/Application Support/WinMac/fsr4-native-macos-v4.7")

    /// The runtime folder the FSR 4 bridge was built against: install.sh notes it beside the bridge. An install
    /// from before that used the port's folder.
    static func fsrRuntime(root: URL) -> URL {
        let noted = (try? String(contentsOf: root.appendingPathComponent("target/metal-fsr4/fsr4-root"), encoding: .utf8))?
            .split(separator: "\n").first.map(String.init) ?? ""
        return noted.hasPrefix("/") ? URL(fileURLWithPath: noted)
            : URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support/fsr4-native-macos")
    }

    /// Whether the optional FSR 4 upscaler is ready: its bridge in the checkout and its runtime folder.
    static func fsrInstalled(root: URL, runtime: URL? = nil, arm64: Bool = false) -> Bool {
        let fm = FileManager.default
        let runtime = runtime ?? fsrRuntime(root: root)
        let dir = arm64 ? "target/metal-arm64-fsr4" : "target/metal-fsr4"
        let win = arm64 ? "aarch64-windows" : "x86_64-windows"
        let unix = arm64 ? "aarch64-unix" : "x86_64-unix"
        // A bridge older than its sources is refused by repro-native.sh, so it does not count as installed.
        func modified(_ url: URL) -> Date? { (try? fm.attributesOfItem(atPath: url.path))?[.modificationDate] as? Date }
        guard let dll = modified(root.appendingPathComponent("\(dir)/\(win)/winmac_metal.dll")),
              let so = modified(root.appendingPathComponent("\(dir)/\(unix)/winmac_metal.so")),
              fm.fileExists(atPath: runtime.appendingPathComponent("build/fsr412_native_1080").path) else { return false }
        let built = min(dll, so)
        for source in ["tools/macos/metal-bridge.sh", "tools/macos/fsr4/build.sh",
                       "tools/macos/fsr4/simd_kernels.py", "tools/metal/fsr4/simd_kernels.metal",
                       "tools/metal/fsr4/simd_epilogue.h", "tools/metal/fg-projection/projected.h"] {
            if let changed = modified(root.appendingPathComponent(source)), changed > built { return false }
        }
        for folder in ["bridge", "frame-replay"] {
            let dir = root.appendingPathComponent("tools/metal/" + folder)
            for file in (try? fm.contentsOfDirectory(atPath: dir.path)) ?? [] {
                let input = folder == "bridge"
                    ? file.hasSuffix(".h") || file == "msc-worker.c" || (file.hasPrefix("dualsense") && file.hasSuffix(".m"))
                    : file.hasSuffix("capture.h")
                if input, let changed = modified(dir.appendingPathComponent(file)), changed > built { return false }
            }
        }
        return true
    }

    /// The optional FSR 4 install (Setup page): downloads the port's release, compiles its graphs, builds its bridge.
    static func fsrProcess(root: URL) -> Process {
        let p = Process()
        p.currentDirectoryURL = root
        p.executableURL = URL(fileURLWithPath: "/bin/sh")
        p.arguments = [root.appendingPathComponent("tools/macos/fsr4/install.sh").path]
        var env = baseEnvironment
        env.removeValue(forKey: "WINMAC_FSR4_ROOT")
        p.environment = env
        return p
    }

    /// Installs or updates this fork: `what` is "install", with one part's name or none, or "update".
    static func forkProcess(root: URL, _ what: [String], dmg: URL?) -> Process {
        let p = Process()
        p.currentDirectoryURL = root
        p.executableURL = URL(fileURLWithPath: "/bin/bash")
        p.arguments = [root.appendingPathComponent("tools/macos/fork.sh").path] + what
        var env = baseEnvironment
        if let dmg { env["GPTK_DMG"] = dmg.path }
        p.environment = env
        return p
    }

    static func setupProcess(root: URL, dmg: URL?) -> Process {
        let p = Process()
        p.currentDirectoryURL = root
        p.executableURL = URL(fileURLWithPath: "/bin/zsh")
        p.arguments = [root.appendingPathComponent("setup.sh").path]
        var env = baseEnvironment
        env["WINMAC_SKIP_LAUNCHER_BUILD"] = "1"
        if let dmg { env["GPTK_DMG"] = dmg.path }
        p.environment = env
        return p
    }

    /// Shared space-free alias used by tools/macos/setup-arm64.sh and winmac.sh.
    static let arm64Cache = URL(fileURLWithPath: NSHomeDirectory())
        .appendingPathComponent("Library/Caches/winmac-macos-arm64")

    /// Standalone universal Apple Metal Shader Converter required by native arm64 Wine.
    static let arm64MscLib = URL(fileURLWithPath: "/usr/local/lib/libmetalirconverter.dylib")

    /// Local CrossOver Preview installations whose GPTK 4.0 beta 4+ bundle includes a fat arm64 Metal Shader Converter.
    static let crossOverPreviewApps: [URL] = [
        URL(fileURLWithPath: "/Applications/CrossOver Preview.app"),
        URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Applications/CrossOver Preview.app"),
    ]

    static var crossOverPreviewMscPaths: [URL] {
        crossOverPreviewApps.map {
            $0.appendingPathComponent("Contents/SharedSupport/CrossOver/lib/apple_gptk/external/D3DMetal.framework/Versions/A/Resources/libmetalirconverter.dylib")
        }
    }

    static var crossOverPreviewLoaders: [URL] {
        crossOverPreviewApps.map {
            $0.appendingPathComponent("Contents/SharedSupport/CrossOver/lib/wine/aarch64-unix/wine.app")
        }
    }

    /// Locates the native ARM64 Wine prefix in this checkout first, then the shared alias cache.
    static func arm64WineDir(root: URL, cache: URL = arm64Cache) -> URL? {
        let fm = FileManager.default
        for dir in [root.appendingPathComponent("target/wine-arm64"),
                    cache.appendingPathComponent("target/wine-arm64")] {
            let bin = dir.appendingPathComponent("bin/wine").path
            let app = dir.appendingPathComponent("lib/wine/aarch64-unix/wine.app/Contents/MacOS/wine").path
            if fm.isExecutableFile(atPath: bin) && fm.isExecutableFile(atPath: app) { return dir }
        }
        return nil
    }

    /// Whether the optional Native ARM64 Wine runtime and its ARM64 Metal bridge are ready.
    static func arm64Installed(root: URL, cache: URL = arm64Cache, msc: URL = arm64MscLib) -> Bool {
        let fm = FileManager.default
        let hasMsc = fm.fileExists(atPath: msc.path)
            || (msc == arm64MscLib && crossOverPreviewMscPaths.contains { fm.fileExists(atPath: $0.path) })
        guard arm64WineDir(root: root, cache: cache) != nil, hasMsc else { return false }
        let dll = root.appendingPathComponent("target/metal-arm64/aarch64-windows/winmac_metal.dll")
        let so = root.appendingPathComponent("target/metal-arm64/aarch64-unix/winmac_metal.so")
        func modified(_ url: URL) -> Date? { (try? fm.attributesOfItem(atPath: url.path))?[.modificationDate] as? Date }
        if let built = modified(dll),
           let changed = modified(root.appendingPathComponent("tools/macos/metal-bridge.sh")),
           changed > built { return false }
        return fm.fileExists(atPath: dll.path) && fm.fileExists(atPath: so.path)
    }

    /// Whether Apple CrossArchitecture.framework is staged into the installed Native ARM64 Wine prefix.
    static func arm64CrossArchInstalled(root: URL, cache: URL = arm64Cache) -> Bool {
        let fm = FileManager.default
        guard let dir = arm64WineDir(root: root, cache: cache) else { return false }
        return fm.fileExists(atPath: dir.appendingPathComponent("lib/external/CrossArchitecture.framework").path)
            && fm.fileExists(atPath: dir.appendingPathComponent("lib/wine/aarch64-unix/libcrossarchitecture.so").path)
            && fm.fileExists(atPath: dir.appendingPathComponent("lib/wine/aarch64-windows/libcrossarchitecture.dll").path)
    }

    /// Whether the installed Native ARM64 Wine is older than the fix for sound that stutters after a busy moment
    /// (patches-wine12/coreaudio-z-timer-and-level.patch), by its sound driver, as winmac.sh looks at it.
    static func arm64WineOutdated(root: URL, cache: URL = arm64Cache) -> Bool {
        guard let dir = arm64WineDir(root: root, cache: cache),
              let driver = try? Data(contentsOf: dir.appendingPathComponent("lib/wine/aarch64-unix/winecoreaudio.so"),
                                     options: .mappedIfSafe) else { return false }
        return driver.range(of: Data("WINMAC_AUDIO_LEVEL".utf8)) == nil
    }

    /// The optional Native ARM64 Wine install (Setup page): runs tools/macos/setup-arm64.sh.
    static func arm64SetupProcess(root: URL, dmg: URL?, signedLoader: URL?, profile: URL?) -> Process {
        let p = Process()
        p.currentDirectoryURL = root
        p.executableURL = URL(fileURLWithPath: "/bin/zsh")
        p.arguments = [root.appendingPathComponent("tools/macos/setup-arm64.sh").path]
        var env = baseEnvironment
        for key in ["GPTK_DMG", "WINE_SIGNED_LOADER", "WINE_PROVISIONING_PROFILE"] { env.removeValue(forKey: key) }
        if let dmg { env["GPTK_DMG"] = dmg.path }
        if let signedLoader { env["WINE_SIGNED_LOADER"] = signedLoader.path }
        if let profile { env["WINE_PROVISIONING_PROFILE"] = profile.path }
        p.environment = env
        return p
    }

    /// Validates a pre-signed ARM64 wine.app or .zip via tools/macos/build-wine-arm64.sh --check-loader.
    /// Returns nil when valid, or the script's stderr diagnostic on failure.
    static func arm64LoaderProblem(root: URL, loader: URL) -> String? {
        let script = root.appendingPathComponent("tools/macos/build-wine-arm64.sh")
        guard FileManager.default.fileExists(atPath: script.path) else { return nil }
        let p = Process()
        let err = Pipe()
        p.currentDirectoryURL = root
        p.executableURL = URL(fileURLWithPath: "/bin/zsh")
        p.arguments = [script.path, "--check-loader", loader.path]
        p.environment = baseEnvironment
        p.standardOutput = FileHandle.nullDevice
        p.standardError = err
        do { try p.run() } catch { return error.localizedDescription }
        let data = err.fileHandleForReading.readDataToEndOfFile()
        p.waitUntilExit()
        guard p.terminationStatus != 0 else { return nil }
        let msg = String(decoding: data, as: UTF8.self)
            .split(whereSeparator: \.isNewline)
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }
            .joined(separator: "\n")
        return msg.isEmpty ? "wine.app loader check failed (exit \(p.terminationStatus))" : msg
    }
}

// A trusted local wrapper can seed a separate set of launcher preferences.
// Only read settings. Wine and its sandbox stay in the parent's environment.
struct LaunchProfile {
    let key: String
    let seed: Settings
    var isolated: Bool { key != "settings" }

    init(path: String? = nil) throws {
        guard let path else {
            key = "settings"
            seed = Settings()
            return
        }
        guard path.hasPrefix("/") else { throw CocoaError(.fileReadInvalidFileName) }
        let url = URL(fileURLWithPath: path).standardizedFileURL
        key = "settings:" + url.path
        var saved = try JSONDecoder().decode(Settings.self, from: Data(contentsOf: url))
        saved.migratePad()
        guard saved.padProblem == nil else { throw CocoaError(.fileReadCorruptFile) }
        seed = saved
    }

    func restore(_ data: Data?) -> Settings {
        var saved = data.flatMap { try? JSONDecoder().decode(Settings.self, from: $0) } ?? seed
        saved.migrateAspectRatio()
        saved.migrateGameApp()
        saved.migratePad()
        if saved.values[renderQuality.id] == "balanced" { saved.values[renderQuality.id] = nil }
        return saved
    }

    func reset(_ current: Settings) -> Settings {
        var settings = seed
        settings.exe = current.exe
        settings.folder = current.folder
        settings.profile = current.profile
        return settings
    }
}
