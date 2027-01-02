// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import Foundation

// What the app knows about switches and chips. Both come from files in data/, which Build Launcher.command copies into
// the app. `cargo test -p xtask` fails when a launch script or guide names a switch that switches.json does not have.

/// One launch switch, explained for players and testers.
struct SwitchInfo: Codable, Identifiable, Equatable {
    var key: String
    var name: String
    var summary: String
    var group: String
    /// Allowed values joined by "|", or a description such as "number of MB".
    var values: String
    /// The value in effect in a normal start: a value, "unset", "auto" or "unknown".
    var `default`: String
    /// Apple GPU family -> its default, where that differs.
    var families: [String: String]?
    /// Apple GPU family -> "measured" (a number is on record) or "played".
    var tested: [String: String]?
    /// The measured result, with the Mac it was measured on.
    var effect: String?
    /// Another switch, macOS version or part it needs.
    var needs: String?
    var status: Status

    enum Status: String, Codable, CaseIterable {
        case stable, optIn = "opt-in", experiment, diagnostic, `internal`
        var label: String {
            switch self {
            case .stable: "Stable"
            case .optIn: "You turn it on"
            case .experiment: "Experiment"
            case .diagnostic: "For bug reports"
            case .internal: "Used by the scripts"
            }
        }
    }

    var id: String { key }

    /// The choices for a menu, or nil when the value is typed.
    var choices: [String]? {
        let parts = values.components(separatedBy: "|")
        return parts.count > 1 && parts.allSatisfy { SwitchLine.safeValue($0) && !$0.isEmpty } ? parts : nil
    }

    /// The first sentence of the summary, for lists.
    var gist: String {
        summary.range(of: ". ").map { String(summary[..<$0.lowerBound]) } ?? String(summary.last == "." ? summary.dropLast() : summary[...])
    }

    var isToggle: Bool { choices.map { Set($0) == ["0", "1"] } ?? false }

    /// A value in words: 1 and 0 of a plain switch read On and Off.
    func label(_ value: String) -> String {
        if value == "unset" { return "Not set" }
        if value == "auto" { return "Automatic" }
        if value == "unknown" { return "Not known" }
        // Also with a third choice that is a word, such as swap. In 0 to 3 the numbers are steps.
        let numbers = Set((choices ?? []).filter { Double($0) != nil })
        if numbers == ["0", "1"], let word = ["1": "On", "0": "Off"][value] { return word }
        if let word = ["series-s": "Series S", "series-x": "Series X", "balanced": "Balanced", "quality": "Quality"][value] { return word }
        if value.range(of: #"^[0-9]{3,4}x[0-9]{3,4}$"#, options: .regularExpression) != nil { return value.replacingOccurrences(of: "x", with: " × ") }
        return value.isEmpty ? "Empty" : value
    }

    func defaultValue(family: Int?) -> String { family.flatMap { families?[String($0)] } ?? self.default }

    func matches(_ text: String) -> Bool {
        let words = text.split(separator: " ")
        let all = "\(key) \(name) \(summary) \(group)"
        return words.allSatisfy { all.localizedCaseInsensitiveContains($0) }
    }
}

/// What a family of Apple chips can do, and what the three choices of Play mean there.
struct ChipFamily: Codable, Identifiable, Equatable {
    var family: Int
    var label: String
    var hardwareRays: Bool
    var ownFrameGeneration: Bool
    /// The first plan whose memory the Mac has is used. A Mac without a fan takes the last one.
    var plans: [Plan]
    /// Switch values that did harm on these chips.
    var avoid: [Avoided]?
    var id: Int { family }
}

/// What More fps, Balanced and Best picture set on a Mac, and which one is recommended. Each names a `Goal`.
struct Plan: Codable, Equatable {
    enum Sure: String, Codable { case measured, reported, untested }
    var minGB: Int
    var recommended: Choice
    var fps: String
    var balanced: String
    var picture: String
    var sure: Sure
    /// The Mac it was measured on.
    var on: String?
    /// The steady frame rate of generated frames works on these chips.
    var steady: Bool?

    /// The same three names on every Mac.
    enum Choice: String, Codable, CaseIterable, Identifiable {
        case fps, balanced, picture
        var id: String { rawValue }
        var name: String {
            switch self {
            case .fps: "More fps"
            case .balanced: "Balanced"
            case .picture: "Best picture"
            }
        }
        /// Five steps each, for the bars on the card.
        var speed: Int { self == .fps ? 5 : self == .balanced ? 3 : 1 }
        var look: Int { self == .fps ? 2 : self == .balanced ? 3 : 5 }
    }

    func goal(_ choice: Choice) -> Goal {
        let id = choice == .fps ? fps : choice == .balanced ? balanced : picture
        return Goal.all.first { $0.id == id } ?? Goal.all[0]
    }

    /// The choice these settings are, or nil for the player's own mix.
    func choice(_ settings: Settings) -> Choice? { Choice.allCases.first { goal($0).matches(settings) } }

    /// How sure the recommendation is, in the words of the app.
    var proof: String {
        switch sure {
        case .measured: "Measured on an \(on ?? "Mac like this")."
        case .reported: "From single reports of players with this kind of Mac."
        case .untested: "Not tested on this kind of Mac yet. A benchmark of yours would help."
        }
    }

    static let steadyKey = "WINMAC_METALFX_FG_TARGET"

    /// The settings after a choice. The recommended one brings the steady 60 with it where the chip has it;
    /// another choice leaves the frame generation as the player has it.
    func apply(_ choice: Choice, to settings: Settings, ram: Int) -> Settings {
        var out = goal(choice).apply(to: settings, ram: ram)
        if steady == true, choice == recommended, out.values[generatedFrames.id] != "0", out.values[Self.steadyKey] == nil {
            out.extra[Self.steadyKey] = nil
            out.values[Self.steadyKey] = "60"
        }
        return out
    }

    /// Whether these settings are all that is recommended.
    func follows(_ settings: Settings, ram: Int) -> Bool {
        choice(settings) == recommended
            && apply(recommended, to: settings, ram: ram).values[Self.steadyKey] == settings.values[Self.steadyKey]
    }

    static func of(_ chips: ChipTable, family: Int?, ram: Int, fanless: Bool) -> Plan {
        let plans = chips.families.first { $0.family == family }?.plans ?? []
        let fits = fanless ? plans.last : plans.first { ram >= $0.minGB }
        return fits ?? Plan(minGB: 0, recommended: .balanced, fps: "cool", balanced: "smooth", picture: "clear", sure: .untested)
    }
}

/// A switch value that did harm, and what it did.
struct Avoided: Codable, Equatable {
    var key: String
    var values: [String]
    var why: String
}

/// Switches against a full memory, from one player's report. Unproven, so never on by itself.
enum MemoryTest {
    static let switches = ["WINMAC_PAGER_STEP_MB": "8", "WINMAC_PAGER_SPLIT_SMALL": "1", "WINMAC_PAGER_DEFER_CPU_WRAP": "1",
                           "WINMAC_METAL_LAZY_STEP_MB": "8", "WINMAC_METAL_TIGHT_SPANS": "1", "WINMAC_METAL_EVICT_LAZY_WRAPS": "1",
                           "WINMAC_METAL_EVICT_IDLE_WRAPS": "1", "WINMAC_METAL_EVICT_SPANS": "1", "WINMAC_LEAN_SHADERS": "1"]
    private static let governor = "WINMAC_METAL_GOVERNOR"

    static func offered(family: Int?, ram: Int) -> Bool { (16...18).contains(ram) && [9, 10].contains(family) }
    static func on(_ s: Settings) -> Bool { switches.allSatisfy { s.chosen($0.key) == $0.value } }

    static func set(_ on: Bool, in settings: Settings) -> Settings {
        var out = settings
        for (key, value) in switches { out.choose(key, on ? value : nil) }
        // The 16 GB set has the governor already; with 18 GB it has to be asked for.
        if out.values["WINMAC_SET"] != "16gb" { out.choose(governor, on ? "1" : nil) }
        return out
    }
}

struct Chip: Codable, Identifiable, Equatable {
    var id: String
    var name: String
    var family: Int
}

struct ChipTable: Codable {
    var families: [ChipFamily]
    /// Switch values that did harm on every chip they were tested on.
    var avoid: [Avoided]?
    var chips: [Chip]
    static let empty = ChipTable(families: [], chips: [])

    /// The switches of a config that did harm on this kind of Mac, by name, with the reason.
    func harmful(_ switches: [String: String], family: Int?) -> [Avoided] {
        let all = (avoid ?? []) + (families.first { $0.family == family }?.avoid ?? [])
        return all.filter { item in switches[item.key].map(item.values.contains) ?? false }.sorted { $0.key < $1.key }
    }
}

struct Catalogue {
    let switches: [SwitchInfo]
    let chips: ChipTable
    private let byKey: [String: SwitchInfo]

    static let groups = ["Picture", "Upscaling", "Frame generation", "Lighting", "World", "Sound", "Controls", "Loading",
                         "Memory", "Shaders", "GPU work", "Speed", "Stability", "Diagnostics", "Setup"]

    init(switches: [SwitchInfo], chips: ChipTable) {
        self.switches = switches
        self.chips = chips
        byKey = Dictionary(switches.map { ($0.key, $0) }, uniquingKeysWith: { first, _ in first })
    }

    init(folder: URL) throws {
        let decoder = JSONDecoder()
        self.init(switches: try decoder.decode([SwitchInfo].self, from: Data(contentsOf: folder.appendingPathComponent("switches.json"))),
                  chips: try decoder.decode(ChipTable.self, from: Data(contentsOf: folder.appendingPathComponent("chips.json"))))
    }

    /// The copy inside the app. Without it the app still runs, only without explanations.
    static let app = Bundle.main.resourceURL.flatMap { try? Catalogue(folder: $0) } ?? Catalogue(switches: [], chips: .empty)

    subscript(key: String) -> SwitchInfo? { byKey[key] }
}

// MARK: - Settings tabs

/// The tabs of the Settings page. Together they hold every option of the launcher but those of Controls.
enum SettingsTab: String, CaseIterable, Identifiable {
    case picture = "Picture", world = "World", effects = "Effects", speed = "Speed and memory", game = "While you play"
    // m2pro: our own tabs, on a row of their own.
    case rays = "Ray tracing", frames = "Frame generation", boost = "More FPS", memory = "Memory and loading"
    case graphics = "Game graphics", testing = "Testing"
    var id: String { rawValue }

    private static let pictureKeys = ["WINMAC_OUTPUT", "WINMAC_UPSCALER_MODE", "WINMAC_FRAME_RATE", "WINMAC_FIDELITYFX_METALFX", "RAYS", "WINMAC_COMPUTE_PACK",
                                  "WINMAC_BVH_BRANCH", "RAYS_PLUS", "WINMAC_CONSOLE",
                                  "WINMAC_HDR", "WINMAC_HDR_SCENE_WHITE", "WINMAC_HDR_SHADOWS", "WINMAC_METAL_ASPECT_16_9", "WINMAC_METAL_PRESENT_FILTER", "WINMAC_METAL_RETINA"]
    private static let gameKeys = ["WINMAC_SKIP_INTRO", "WINMAC_SETTINGS_MENU", "WINMAC_METAL_FPS_OVERLAY", "WINMAC_METAL_HUD_SCALE", "WINMAC_APP", "WINMAC_METAL_QUIT_KEY"]
    private static let speedKeys = ["WINMAC_WINE_RUNTIME", "WINMAC_SET", "WINMAC_PREWARM"]
    static let winmac: [SettingsTab] = [.picture, .world, .effects, .speed, .game]
    static let ours: [SettingsTab] = [.rays, .frames, .boost, .memory, .graphics, .testing]

    /// What one of our tabs is for, in a line.
    var about: String {
        switch self {
        case .rays: "Light and reflections worked out from the world around you."
        case .frames: "Extra pictures between the real ones, for smoother motion."
        case .boost: "Less work for the same picture, steadier controls and fewer crashes."
        case .memory: "What 16 GB Macs need, and fewer hitches while the world loads."
        case .graphics: "Settings the game has but does not show in its menus."
        case .testing: "What we tried and does not help yet, and tools to look into problems."
        default: ""
        }
    }

    /// Our tabs in groups: a heading, and the options under it.
    private var groups: [(String, [String])] {
        switch self {
        case .rays: [
            ("Right light indoors (M1 and M2)", ["WINMAC_RAYS_INDOORS", "WINMAC_MTL4_RT_M3", "WINMAC_MTL4_RT_M3_LEAN", "WINMAC_MTL4_RT_M3_SPLIT", "WINMAC_METAL_RT_FAST_BUILD"]),
            ("Light and shadows", ["WINMAC_LIGHTING_QUALITY", "WINMAC_GXML_rtDynamicShadows"]),
            ("Fewer rays", ["WINMAC_REFLECT_MOST", "WINMAC_TITLE_GI"])]
        case .frames: [
            ("Choose a generator", ["WINMAC_METALFX_FG", "WINMAC_METALFX_FG_CLEAN", "WINMAC_METALFX_FG_EVEN"]),
            ("MetalFX and AMD Redstone", ["WINMAC_METALFX_FG_FACTOR", "WINMAC_METALFX_FG_TARGET", "WINMAC_FG_PICTURES", "WINMAC_REDSTONE_NEURAL"]),
            ("ZverDVD generator", ["WINMAC_METALFX_FG_ZVD_EDGE", "WINMAC_METALFX_FG_ZVD_RIM"]),
            ("MetalDuck generator", ["WINMAC_METALFX_FG_DUCK_MULT", "WINMAC_METALFX_FG_DUCK_TEXT", "WINMAC_METALFX_FG_DUCK_GUARD", "WINMAC_METALFX_FG_DUCK_FLOW"])]
        case .boost: [
            ("The shapes of the world", ["WINMAC_METAL_MESH_PULL", "WINMAC_METAL_MESH_PULL_MORE", "WINMAC_METAL_PULL_ONE_ENC", "WINMAC_METAL_PULL_LEAN", "WINMAC_METAL_RECT_VERTEX"]),
            ("Shaders", ["WINMAC_LIGHT_SHADERS", "WINMAC_SHADER_CLEAN_PASSES"]),
            ("Controls and processor", ["WINMAC_INPUT_PRIORITY", "WINMAC_THREAD_PRIORITY", "WINMAC_SUBRENDER_WORKERS"]),
            ("Against crashes and freezes", ["WINMAC_METAL_NULL_GUARD", "WINMAC_TITLE_GUARDS", "WINMAC_STABILITY", "WINMAC_MTL4_PRESENT_WHEN_DONE"]),
            ("Full screen", ["WINMAC_METAL_DRAWABLE"])]
        case .memory: [
            ("How much memory to use", ["WINMAC_MEMORY_SAVER", "WINMAC_KEPT_MIPS_MB", "WINMAC_METAL_RT_KEEP_MB"]),
            ("Loading while you move", ["WINMAC_METAL_DETILE_BYTES", "WINMAC_METAL_BG_REFRESH", "WINMAC_METAL_BG_NO_WAIT", "WINMAC_METAL_STREAM_FAST", "WINMAC_METAL_UPLOAD_QUEUE", "WINMAC_METAL_HASH_ONE_PASS"])]
        case .graphics: [
            ("Sharpness", ["WINMAC_GXML_anisotropicFiltering", "WINMAC_GXML_sharpenIntensity"]),
            ("World detail", ["WINMAC_GXML_grassLod", "WINMAC_GXML_smallCullThreshold", "WINMAC_GXML_treeTessellationEnabled"]),
            ("Shadows", ["WINMAC_GXML_directionalScreenSpaceShadowQuality", "WINMAC_GXML_ssroSampleCount", "WINMAC_GXML_shadowParticleShadows", "WINMAC_GXML_shadowLongShadows", "WINMAC_GXML_shadowAlphaTintedShadows"]),
            ("Water and fog", ["WINMAC_GXML_waterReflectionRes", "WINMAC_GXML_waterReflectionSSR", "WINMAC_GXML_volumetricsRaymarchResolutionUnclamped"])]
        case .testing: [
            ("Not measured here yet", ["WINMAC_MINMAX_ZERO_SIGN", "WINMAC_METAL_CLAMP_NO_SPLIT"]),
            ("Tried on an M2 Pro: no gain", ["WINMAC_RCP_FAST", "WINMAC_METAL_TILE16", "WINMAC_MTL4_CLAMP_BARRIER", "WINMAC_MTL4_BESIDE_PIXELS", "WINMAC_METAL_MESH_PULL_AHEAD", "WINMAC_METAL_RT_WORLD", "WINMAC_METAL_RT_GOOD_BUILD", "WINMAC_METAL_RT_FAST_TRACE", "WINMAC_METAL_RT_SKIP_STATIC_TLAS"]),
            ("Tried on an M2 Pro: the graphics chip failed", ["WINMAC_NOFENCE", "WINMAC_METAL_COPIES_IN_COMPUTE", "WINMAC_METAL_RT_TOP_REFIT"]),
            ("Tools and older fixes", ["WINMAC_TITLE_DUMP", "WINMAC_ARM64_MSC", "WINMAC_MTL4_RT_SYNC", "WINMAC_MTL4_RT_SIZE_DIRECT", "WINMAC_METAL_RT_ASK_PERCENT"])]
        default: []
        }
    }
    /// The indoor light fix has a card of its own above the others (`RayFixCard`).
    static let rayFix = Set(SettingsTab.rays.groups[0].1)
    /// A group's heading shows above the first of its options that shows.
    static let headings = Dictionary(uniqueKeysWithValues: ours.flatMap(\.groups).flatMap { group in group.1.map { ($0, group.0) } })

    var options: [Option] {
        let all = Dictionary(uniqueKeysWithValues: allOptions.map { ($0.id, $0) })
        switch self {
        case .picture: return Self.pictureKeys.compactMap { all[$0] }
        case .world: return winmacWorld
        case .effects: return screenEffects
        case .speed: return Self.speedKeys.compactMap { all[$0] } + memoryOptions.filter { !Self.speedKeys.contains($0.id) }
        case .game: return Self.gameKeys.compactMap { all[$0] }
        default: return groups.flatMap(\.1).compactMap { all[$0] }
        }
    }

    static func holding(_ key: String) -> SettingsTab? { allCases.first { $0.options.contains { $0.id == key } } }
}

// `world` inside the enum is its own case.
private var winmacWorld: [Option] { world }

// MARK: - Which Mac an option is for

/// What we would do with one of our options on each Mac, and how we know. Measurements are from one M2 Pro with 32 GB
/// unless the text says otherwise.
struct Advice {
    enum Verdict: String {
        case yes = "Recommended", maybe = "Worth a try", taste = "Your choice", unknown = "Not tried", no = "Leave off", useless = "Not needed"
    }
    enum Memory: String { case any = "Any", small = "Made for 16 GB", large = "24 GB or more" }
    /// The value to choose, nil: the default.
    let value: String?
    let m1: Verdict, m2: Verdict, newer: Verdict
    let memory: Memory
    let why: String

    func verdict(family: Int?, ram: Int) -> Verdict {
        let chip = family == 7 ? m1 : family == 8 ? m2 : newer
        guard chip == .yes || chip == .maybe || chip == .unknown || chip == .taste else { return chip }
        if memory == .small && ram >= 24 { return .useless }
        if memory == .large && ram < 24 { return .no }
        return chip
    }

    private static func a(_ key: String, _ value: String?, _ m1: Verdict, _ m2: Verdict, _ newer: Verdict, _ why: String, _ memory: Memory = .any) -> (String, Advice) {
        ("WINMAC_" + key, Advice(value: value, m1: m1, m2: m2, newer: newer, memory: memory, why: why))
    }

    static let all = Dictionary(uniqueKeysWithValues: [
        // Ray tracing
        a("MTL4_RT_M3", "2", .maybe, .yes, .useless, "On an M2 Pro rooms by day have the right light with it. In our one log from an M1 Pro with 16 GB, graphics memory ran out 13 seconds into the world. M3 and later have hardware for rays.", .large),
        a("MTL4_RT_M3_LEAN", "1", .maybe, .yes, .useless, "Same picture. Preparing the scene for rays took 5 to 6 ms a time instead of 6.5 to 10."),
        a("RAYS_INDOORS", "3", .maybe, .maybe, .useless, "On an M2 Pro (output 936p at 44 %) streets ran at about 20 real fps with the first choice and 22 with the second, by turns in one play."),
        a("MTL4_RT_M3_SPLIT", "1", .maybe, .yes, .useless, "Same picture. Preparing the scene took about 38 % less while moving fast, and the same standing still."),
        a("METAL_RT_FAST_BUILD", "1", .maybe, .yes, .unknown, "Structures are built about 7 times faster; rays then take 3 to 10 % longer. Better while driving."),
        a("LIGHTING_QUALITY", "2", .unknown, .yes, .unknown, "Better shadows at the same frame rate in play. Highest was not tried."),
        a("GXML_rtDynamicShadows", "false", .unknown, .maybe, .taste, "Little gain in a 16-minute session. Lights then cast plainer shadows."),
        a("REFLECT_MOST", nil, .unknown, .no, .unknown, "No gain shown in one short session with 6 comparisons, and reflections get noisier."),
        a("TITLE_GI", nil, .unknown, .no, .unknown, "Low saved about 5 ms of 71, and dark patches flickered outdoors."),
        // Frame generation
        a("METALFX_FG", "0", .taste, .taste, .taste, "It adds pictures, not real frames, and the controls answer later. Best from about 20 real frames a second; at 11 moving things broke up. On an M1 Pro a delay went away with it off."),
        a("METALFX_FG_CLEAN", nil, .taste, .taste, .taste, "Its default is on."),
        a("METALFX_FG_EVEN", "1", .maybe, .maybe, .unknown, "Used in our longest sessions. Not compared by itself."),
        a("METALFX_FG_FACTOR", nil, .unknown, .unknown, .maybe, "3× and 4× cost graphics time, and from under 20 real frames a second they show what was made more than what was drawn. Measured on M5 only."),
        a("METALFX_FG_TARGET", nil, .unknown, .unknown, .maybe, "Measured on M5 only. Not tried on M1 and M2 yet."),
        a("FG_PICTURES", nil, .unknown, .unknown, .maybe, "For AMD Redstone. It needs a 120 Hz screen."),
        a("REDSTONE_NEURAL", nil, .useless, .useless, .maybe, "The Neural Engine takes AMD Redstone’s network from M3 on. On M1 and M2 the graphics chip does all of it."),
        a("METALFX_FG_ZVD_EDGE", nil, .taste, .taste, .taste, "A matter of picture. Not measured."),
        a("METALFX_FG_ZVD_RIM", nil, .taste, .taste, .taste, "A matter of picture. Not measured."),
        a("METALFX_FG_DUCK_MULT", "2", .maybe, .maybe, .unknown, "At 1080p one made picture takes about 3 ms of a real frame, five take about 6. Go higher only if the frame rate stays up and your display is fast enough."),
        a("METALFX_FG_DUCK_TEXT", "1", .maybe, .maybe, .unknown, "Letters and the map stay whole. It takes 1.5 to 2.3 ms more a real frame."),
        a("METALFX_FG_DUCK_GUARD", "soft", .taste, .taste, .taste, "Soft was made for frame rates of about 13."),
        a("METALFX_FG_DUCK_FLOW", nil, .taste, .taste, .taste, "A matter of picture. Not measured."),
        // More FPS
        a("METAL_MESH_PULL", "all", .maybe, .yes, .useless, "The largest gain we have found: 11.5 ms less a frame, 13.5 to 15.8 fps, over 21 minutes with rays on. ZverDVD measured 8.8 ms on an M1 Max. M3 and later have hardware for it."),
        a("METAL_MESH_PULL_MORE", "clip,linked", .maybe, .yes, .useless, "Part of the set we measured for Faster meshes."),
        a("METAL_PULL_ONE_ENC", "1", .maybe, .yes, .useless, "Part of the set we measured for Faster meshes."),
        a("METAL_PULL_LEAN", "reads", .maybe, .yes, .useless, "Part of the set we measured for Faster meshes."),
        a("METAL_RECT_VERTEX", "1", .maybe, .yes, .useless, "18.0 to 20.5 fps in two short sessions, before the light indoors was fixed. ZverDVD measured 1.7 ms on an M1 Max."),
        a("LIGHT_SHADERS", "1", .maybe, .maybe, .unknown, "New. The program for reflections is 13 % smaller, for glass 9 %. Not measured in play yet."),
        a("SHADER_CLEAN_PASSES", nil, .useless, .maybe, .useless, "M1 and M3 or later have it by default: 16.3 to 16.8 fps on an M1 Max. On M2 choose All, or Lighter shaders above, which has more."),
        a("INPUT_PRIORITY", "1", .yes, .maybe, .maybe, "On an M1 Pro controls that were lost at 100 % processor became “practically ideal”."),
        a("THREAD_PRIORITY", "record_high", .maybe, .unknown, .unknown, "ZverDVD measured 59 to 53 ms on an M1 Max. An M2 Pro waits for its graphics chip, so expect less."),
        a("SUBRENDER_WORKERS", nil, .unknown, .unknown, .unknown, "ZverDVD uses one for each performance core. Not compared here."),
        a("METAL_NULL_GUARD", "1", .yes, .yes, .unknown, "Our sessions with Faster meshes had it on, without graphics errors. It costs no speed we could see."),
        a("TITLE_GUARDS", "1", .maybe, .maybe, .maybe, "Repairs five faults in the game itself. Checked against the game’s code. On by itself."),
        a("STABILITY", "1", .maybe, .maybe, .maybe, "Fixes found by Florida Driving Sim and PengVIn. On an M2 Pro all twenty go in and the speed stays the same. They do not depend on the chip. On by itself."),
        a("MTL4_PRESENT_WHEN_DONE", "1", .maybe, .yes, .unknown, "After it, 12 minutes without the 4-second freezes of the session before. One pause on entering the world was still seen with 6.5x frame generation."),
        a("METAL_DRAWABLE", "game", .unknown, .unknown, .unknown, "Only matters in full screen. Not measured."),
        // Memory and loading
        a("MEMORY_SAVER", "balanced", .maybe, .maybe, .maybe, "New, after Florida Driving Sim. Not measured in play yet. No rays saves more still.", .small),
        a("KEPT_MIPS_MB", nil, .taste, .taste, .taste, "With 32 GB, 1024 reads fewer textures again. With 16 GB keep the default, which gives way when memory runs short."),
        a("METAL_RT_KEEP_MB", "512", .unknown, .unknown, .unknown, "Walking into a building loaded 4,500 pieces again in six seconds, in a scene of 1,900. This reuses them. Gain not measured.", .large),
        a("METAL_DETILE_BYTES", "1", .maybe, .yes, .unknown, "The slowest frame in five seconds fell to about 84 ms, from 88 to 100, in 11 minutes of driving."),
        a("METAL_BG_REFRESH", "1", .maybe, .unknown, .unknown, "ZverDVD’s best remedy for stutter on an M1 Max. A texture may change one frame late."),
        a("METAL_BG_NO_WAIT", "1", .maybe, .unknown, .unknown, "Goes with the option above. ZverDVD: waits of 0.8 to 1.2 ms became 0.2."),
        a("METAL_STREAM_FAST", "1", .maybe, .unknown, .unknown, "ZverDVD measured 4.7 ms less processor time while moving, and no change for the graphics chip."),
        a("METAL_UPLOAD_QUEUE", nil, .unknown, .unknown, .unknown, "Part of Fast loading above."),
        a("METAL_HASH_ONE_PASS", nil, .unknown, .unknown, .unknown, "Part of Fast loading above."),
        // Game graphics
        a("GXML_anisotropicFiltering", "8", .maybe, .maybe, .maybe, "Sharper roads and walls. We play with 8 or 16; the cost was not measured by itself."),
        a("GXML_sharpenIntensity", nil, .taste, .taste, .taste, "A matter of picture."),
        a("GXML_grassLod", "0.600000", .maybe, .maybe, .taste, "Part of our lighter set. Not measured by itself."),
        a("GXML_smallCullThreshold", "3.000000", .maybe, .maybe, .taste, "Part of our lighter set. Not measured by itself."),
        a("GXML_treeTessellationEnabled", nil, .taste, .taste, .taste, "Leave it off for speed."),
        a("GXML_directionalScreenSpaceShadowQuality", "1.000000", .taste, .taste, .taste, "Makes the soft sun shadows of ray tracing crisper where things touch the ground."),
        a("GXML_ssroSampleCount", "1", .maybe, .maybe, .taste, "Part of our lighter set. Not measured by itself."),
        a("GXML_shadowParticleShadows", "false", .maybe, .maybe, .taste, "Part of our lighter set. Not measured by itself."),
        a("GXML_shadowLongShadows", nil, .taste, .taste, .taste, "Leave it off for speed."),
        a("GXML_shadowAlphaTintedShadows", nil, .taste, .taste, .taste, "Leave it off for speed."),
        a("GXML_waterReflectionRes", "256x128", .maybe, .maybe, .taste, "Part of our lighter set. Not measured by itself."),
        a("GXML_waterReflectionSSR", "false", .maybe, .maybe, .taste, "Part of our lighter set. Not measured by itself."),
        a("GXML_volumetricsRaymarchResolutionUnclamped", nil, .taste, .taste, .taste, "Leave it off for speed."),
        // Testing
        a("MTL4_BESIDE_PIXELS", nil, .unknown, .no, .unknown, "No gain on an M2 Pro in two runs of a fixed route: the game itself asks for nearly all of the waits."),
        a("METAL_MESH_PULL_AHEAD", nil, .unknown, .no, .useless, "No gain on an M2 Pro on a fixed route, and it takes 512 MB more. ZverDVD could not show one either.", .large),
        a("MINMAX_ZERO_SIGN", nil, .unknown, .unknown, .unknown, "Only if you see lone black or white specks."),
        a("METAL_CLAMP_NO_SPLIT", nil, .unknown, .unknown, .unknown, "Only acts on the older Metal 3 path. No clear gain in ZverDVD."),
        a("RCP_FAST", nil, .maybe, .no, .unknown, "ZverDVD measured 1.0 to 1.5 ms on an M1 Max. Here 17.9 fps with it against 20.1, on another route."),
        a("METAL_TILE16", nil, .no, .no, .unknown, "Does nothing on the Metal 4 path WinMac uses here."),
        a("MTL4_CLAMP_BARRIER", nil, .unknown, .no, .unknown, "No gain in 7 minutes of comparisons, nor on a fixed route."),
        a("METAL_RT_WORLD", nil, .unknown, .no, .unknown, "Faster in a bench, no gain in four sessions of play."),
        a("METAL_RT_GOOD_BUILD", nil, .unknown, .no, .unknown, "Rays 3 to 10 % faster, structures 7 times slower to build."),
        a("METAL_RT_FAST_TRACE", nil, .unknown, .no, .unknown, "No gain, and rooms looked yellow-green in one session."),
        a("METAL_RT_SKIP_STATIC_TLAS", nil, .unknown, .no, .unknown, "No gain in 47 minutes."),
        a("NOFENCE", nil, .unknown, .no, .unknown, "No gain, and a graphics error after 16 minutes, before other fixes."),
        a("METAL_COPIES_IN_COMPUTE", nil, .unknown, .no, .unknown, "A graphics error after about a minute, before other fixes."),
        a("METAL_RT_TOP_REFIT", nil, .unknown, .no, .unknown, "Two starts in a row failed with the indoor light fix. WinMac measured a gain on an M5."),
        a("TITLE_DUMP", nil, .taste, .taste, .taste, "Only writes to the log."),
        a("ARM64_MSC", nil, .taste, .taste, .unknown, "Only for native ARM64. An alternative if hardware rays give graphics errors; changing it prepares everything again."),
        a("MTL4_RT_SYNC", nil, .no, .no, .unknown, "Older try at the light indoors. The fix on the Ray tracing tab took its place."),
        a("MTL4_RT_SIZE_DIRECT", nil, .no, .no, .unknown, "Older try at the light indoors. The fix on the Ray tracing tab took its place."),
        a("METAL_RT_ASK_PERCENT", nil, .no, .no, .unknown, "Older try at the light indoors. It takes more memory."),
    ])
}

// MARK: - Options that go together

/// While one option is on, another is better on or better off, and why.
struct Pairing: Identifiable {
    let when: String
    /// The values of `when` it counts for, empty: any but off.
    let values: [String]
    let other: String
    /// The value `other` is better at, nil: off, or its default.
    let better: String?
    let why: String
    var id: String { when + other }

    private static func on(_ when: String, _ other: String, _ better: String, _ why: String, at values: [String] = []) -> Pairing {
        Pairing(when: "WINMAC_" + when, values: values, other: "WINMAC_" + other, better: better, why: why)
    }
    private static func off(_ when: String, _ other: String, _ why: String) -> Pairing {
        Pairing(when: "WINMAC_" + when, values: [], other: "WINMAC_" + other, better: nil, why: why)
    }

    static let all: [Pairing] = [
        on("METAL_MESH_PULL", "METAL_MESH_PULL_MORE", "clip,linked", "More meshes go the faster way."),
        on("METAL_MESH_PULL", "METAL_PULL_ONE_ENC", "1", "Fewer cuts in the graphics work."),
        on("METAL_MESH_PULL", "METAL_PULL_LEAN", "reads", "Works out only what the picture uses."),
        on("METAL_MESH_PULL", "METAL_NULL_GUARD", "1", "We always had it on with Faster meshes. It guards against graphics errors."),
        on("METAL_MESH_PULL_AHEAD", "METAL_MESH_PULL", "all", "It does nothing without Faster meshes."),
        on("METAL_COPIES_IN_COMPUTE", "METAL_NULL_GUARD", "1", "The graphics chip failed with this option while the guard was off."),
        Pairing(when: "RAYS", values: ["1"], other: "WINMAC_MTL4_RT_M3", better: "2", why: "Without it rays find nothing on an M1 or M2, and rooms get the sky’s light by day."),
        on("MTL4_RT_M3", "MTL4_RT_M3_LEAN", "1", "Makes the fix cheaper. Same picture."),
        on("RAYS_INDOORS", "MTL4_RT_M3", "2", "Without it rays find nothing in rooms either on an M1 or M2."),
        on("MTL4_RT_M3", "MTL4_RT_M3_SPLIT", "1", "Makes the fix cheaper while you move. Same picture."),
        on("MTL4_RT_M3", "METAL_RT_FAST_BUILD", "1", "The world for rays is built faster while driving."),
        off("MTL4_RT_M3", "METAL_RT_TOP_REFIT", "With both, two starts in a row ended in a graphics error."),
        off("MTL4_RT_M3", "MTL4_RT_SYNC", "An older try at the same problem. The fix takes its place."),
        off("MTL4_RT_M3", "MTL4_RT_SIZE_DIRECT", "An older try at the same problem. The fix takes its place."),
        off("MTL4_RT_M3", "METAL_RT_ASK_PERCENT", "An older try at the same problem, and it takes more memory."),
        off("METAL_RT_GOOD_BUILD", "METAL_RT_FAST_BUILD", "They ask for opposite things, and the careful way wins."),
        off("LIGHT_SHADERS", "SHADER_CLEAN_PASSES", "A choice of its own there wins, and leaves out part of the lighter set."),
        on("METAL_BG_NO_WAIT", "METAL_BG_REFRESH", "1", "It does nothing without the check in the background."),
        on("METAL_BG_REFRESH", "METAL_BG_NO_WAIT", "1", "Saves most of the wait that is left."),
        off("THREAD_PRIORITY", "THREAD_ORDER", "Thread order decides the same thing, and turns this one off."),
        Pairing(when: "WINMAC_MEMORY_SAVER", values: ["balanced", "fps"], other: "RAYS", better: "0", why: "No rays saves more memory than anything else. You lose ray-traced light and reflections."),
        off("MEMORY_SAVER", "KEPT_MIPS_MB", "A number set there wins over the saver’s."),
        off("MEMORY_SAVER", "METAL_RT_KEEP_MB", "It takes 256 MB or more."),
        off("MEMORY_SAVER", "METAL_MESH_PULL_AHEAD", "It takes 512 MB more."),
        on("METALFX_FG", "METALFX_FG_EVEN", "1", "Real and made pictures come at an even pace.", at: ["1", "mvfg", "duck"]),
        on("METALFX_FG", "MTL4_PRESENT_WHEN_DONE", "1", "Guards against pictures that stop for about 4 seconds.", at: ["1", "mvfg", "duck"]),
        on("METALFX_FG", "METALFX_FG_DUCK_TEXT", "1", "Letters and the map stay whole, for 1.5 to 2.3 ms more a frame.", at: ["duck"]),
    ]
}

extension Settings {
    private func isOn(_ key: String) -> Bool { chosen(key).map { $0 != "0" && !$0.isEmpty } ?? false }

    /// What goes with this option as it is set now. Turning on is only suggested where it is good for this Mac.
    func pairings(_ key: String, family: Int?, ram: Int) -> [Pairing] {
        guard let now = chosen(key), isOn(key) else { return [] }
        return Pairing.all.filter { pair in
            guard pair.when == key, pair.values.isEmpty || pair.values.contains(now) else { return false }
            guard pair.better != nil, let verdict = Advice.all[pair.other]?.verdict(family: family, ram: ram) else { return true }
            return verdict != .no && verdict != .useless
        }
    }
    func pairingOn(_ pair: Pairing) -> Bool { isOn(pair.other) }
    /// RAYS is better at a value that is off, so it counts as followed only when it is chosen.
    func follows(_ pair: Pairing) -> Bool { pair.better == "0" ? !hardwareRays : isOn(pair.other) == (pair.better != nil) }

    /// The switch of a pairing: on takes the better value, else the one we advise, else the first that is not off.
    mutating func turn(_ pair: Pairing, on: Bool) {
        guard on else { return choose(pair.other, pair.better == "0" ? "0" : nil) }
        let offered = allOptions.first { $0.id == pair.other }?.choices.map(\.0) ?? ["1"]
        choose(pair.other, pair.better.flatMap { $0 == "0" ? nil : $0 } ?? Advice.all[pair.other]?.value ?? (pair.other == "RAYS" ? "1" : offered.first { $0 != "0" }))
    }
}

// MARK: - One switch

extension Settings {
    /// The launcher's own options keep their value in `values`; every other switch keeps it in `extra`.
    static let optionKeys = PadOptions.keys.union(allOptions.map(\.id))

    /// The player's own value of a switch, nil at its default.
    func chosen(_ key: String) -> String? { Self.optionKeys.contains(key) ? values[key] : extra[key] }

    /// How much ray tracing an M1 or M2 does, as one choice. nil: another lighting mode is chosen.
    enum RayMode: String, CaseIterable { case off = "No rays", light = "Light rays", small = "16 GB Macs", enhanced = "Enhanced", full = "Complete rays" }
    var rayMode: RayMode? {
        switch values["RAYS"] {
        case "0": .off
        case "1": rayQuality.map { $0 < 10 ? .small : .enhanced } ?? (["1", "2"].contains(values["WINMAC_MTL4_RT_M3"]) ? .full : .light)
        default: nil
        }
    }
    /// How much of the scene rays get under Enhanced, 10 to 100 (rays.sh says what each number leaves out). Under 10: no scene, for 16 GB.
    var rayQuality: Int? { extra["WINMAC_RAYS_QUALITY"].flatMap { Int($0) } }
    static let rayLevels: [(quality: Int, name: String)] = [(10, "Minimum"), (25, "Low"), (50, "Medium"), (75, "High"), (100, "Best")]
    mutating func choose(rayQuality q: Int) { choose("WINMAC_RAYS_QUALITY", String(min(max(q, 10), 100))) }

    /// Complete and Enhanced turn on the indoor sky fix with all that makes it cheaper at the same picture. The others leave those as they are.
    mutating func choose(rays mode: RayMode) {
        choose("RAYS", mode == .off ? "0" : "1")
        choose("WINMAC_RAYS_QUALITY", mode == .small ? "9" : mode == .enhanced ? String(rayMode == .enhanced ? rayQuality ?? 75 : 75) : nil)
        if mode == .light || mode == .small { choose("WINMAC_MTL4_RT_M3", nil) }
        guard mode == .full || mode == .enhanced else { return }
        choose("WINMAC_MTL4_RT_M3", "2")
        for key in ["WINMAC_MTL4_RT_M3_LEAN", "WINMAC_MTL4_RT_M3_SPLIT", "WINMAC_METAL_RT_FAST_BUILD"] { choose(key, "1") }
    }

    mutating func choose(_ key: String, _ value: String?) {
        guard Self.optionKeys.contains(key) else { extra[key] = value; return }
        // A size from an imported profile that the console profile does not offer stays as it is while other settings
        // change. One that was offered and no longer is goes.
        let imported = values["WINMAC_OUTPUT"].map { !supportsOutput($0) } ?? false
        if PadOptions.keys.contains(key) { selectPad(key, value) } else { values[key] = value }
        if imported && key != "WINMAC_OUTPUT" { return }
        if let size = values["WINMAC_OUTPUT"], !supportsOutput(size) { values["WINMAC_OUTPUT"] = nil }
    }

    /// Why the game would not get this switch with the settings as they are, or nil when it does.
    func blocked(_ key: String) -> String? {
        if ignoredOverrides.contains(key) { return "Hardware rays decides this one, so your value is left out." }
        if key == "WINMAC_REDSTONE_FG" { return "Choose AMD Redstone as Frame generation instead." }
        if PadOptions.keys.contains(key) {
            // The DualSense dialog says where an option is in the dialog. Here every option is in one list.
            return padDisabledReason(key)?.replacingOccurrences(of: #" (above|under [^.]*)\.$"#, with: ".", options: .regularExpression)
                .replacingOccurrences(of: "Native input", with: "Native DualSense input")
        }
        // Without a shader folder of the player's own Hybrid runs as Hardware rays (`environment`).
        if hybrid.contains(where: { $0.id == key }), values["RAYS"] == "hybrid", environment["RAYS"] != "hybrid" {
            return "Hybrid needs your own shader folder (WINMAC_SHADERS_DIR)."
        }
        guard Self.optionKeys.contains(key), !active.contains(where: { $0.id == key }) else { return nil }
        if compute.contains(where: { $0.id == key }) { return "Works when Lighting is set to Compute rays." }
        if hybrid.contains(where: { $0.id == key }) {
            return hardwareRays ? "Hardware rays turns this on by itself." : "Works when Lighting is set to Hybrid."
        }
        if key == wineRuntime.id { return "Needs macOS 27." }
        if key == redstoneNeural.id || key == redstonePictures.id { return inactiveReason(key) }
        if key.hasPrefix("WINMAC_METALFX_FG") {
            if !Self.frameGeneration { return "Needs macOS 26." }
            if key.hasPrefix("WINMAC_METALFX_FG_ZVD"), values["WINMAC_METALFX_FG"] != "mvfg" { return "Works with the ZverDVD generator." }
            if key.hasPrefix("WINMAC_METALFX_FG_DUCK"), values["WINMAC_METALFX_FG"] != "duck" { return "Works with the MetalDuck generator." }
            return values["WINMAC_METALFX_FG"] == "0" ? "Turn on Frame generation first." : "Needs FSR 4 or MetalFX temporal as the upscaler."
        }
        return "The Xbox control layout decides this one."
    }
}

// MARK: - HDR with frame generation

/// Frame generation is on by default. Where WinMac makes the frames itself (M3 and later) they show much less tearing in HDR, as
/// the HUD is kept out of them (WINMAC_METALFX_FG_SCENE), so a player who has not chosen about HDR is asked once.
enum HDRAdvice {
    static let title = "Turn on HDR?"
    static let text = "Frame generation is on. With HDR, the frames it adds show much less tearing, and lights and the sky look brighter. "
        + "Your screen can show HDR."
    static let later = "You can change this at any time: in the game press F10 and open the HDR page, or use Settings → Picture here."

    /// `f10`: what is saved in settings.ini. `screen`: whether a connected screen has room for HDR.
    static func wanted(_ settings: Settings, f10: [String: String], chips: ChipTable, family: Int?, screen: Bool) -> Bool {
        guard screen, chips.families.first(where: { $0.family == family })?.ownFrameGeneration == true,
              settings.chosen("WINMAC_HDR") == nil, f10["hdr"] == nil,
              // Without these two the frames are made another way, which HDR does nothing for.
              settings.chosen("WINMAC_METALFX_FG_PROJECT") != "0", settings.chosen("WINMAC_METALFX_FG_SCENE") != "0" else { return false }
        // The launcher's own choice beats F10 here, as in the game.
        let made = settings.chosen("WINMAC_METALFX_FG") ?? (["off", "0"].contains(f10["frame_generation"]?.lowercased()) ? "0" : "1")
        return made != "0" && settings.blocked("WINMAC_METALFX_FG") == nil
    }
}

// MARK: - Goals

/// A way to play: a few settings chosen together. Everything else stays as the player has it.
struct Goal: Identifiable, Equatable {
    let id: String
    let name: String
    let detail: String
    /// The settings it chooses. A setting it manages and does not list goes back to its default.
    let values: [String: String]
    var minGB = 0

    /// Every setting a goal decides.
    static let managed = ["WINMAC_CONSOLE", "WINMAC_OUTPUT", "RAYS", "WINMAC_UPSCALER_MODE", "WINMAC_FIDELITYFX_METALFX",
                          "WINMAC_SET", "WINMAC_CROWD_DENSITY", "WINMAC_TRAFFIC_DENSITY", "WINMAC_DRAW_SCALE"]

    static let all = [
        Goal(id: "cool", name: "Cool and quiet",
             detail: "1280 × 720, no rays, calmer streets. For battery, heat or 16 GB.",
             values: ["WINMAC_OUTPUT": "1280x720", "RAYS": "0", "WINMAC_UPSCALER_MODE": "quality",
                      "WINMAC_FIDELITYFX_METALFX": "temporal", "WINMAC_CROWD_DENSITY": "0.2",
                      "WINMAC_TRAFFIC_DENSITY": "0.2", "WINMAC_DRAW_SCALE": "0.5"]),
        Goal(id: "smooth", name: "Smooth", detail: "1920 × 1080 without rays, so more frames are left for driving.",
             values: ["WINMAC_OUTPUT": "1920x1080", "RAYS": "0"]),
        Goal(id: "clear", name: "Clear", detail: "1920 × 1080 without rays, drawn at the higher quality.",
             values: ["WINMAC_OUTPUT": "1920x1080", "RAYS": "0", "WINMAC_UPSCALER_MODE": "quality"]),
        Goal(id: "balanced", name: "Balanced", detail: "1920 × 1080 with hardware rays.",
             values: ["WINMAC_OUTPUT": "1920x1080", "RAYS": "1"]),
        Goal(id: "sharp", name: "Sharp", detail: "2304 × 1440 fills a MacBook screen. Hardware rays, Series X.",
             values: ["WINMAC_CONSOLE": "series-x", "WINMAC_OUTPUT": "2304x1440", "RAYS": "1", "WINMAC_UPSCALER_MODE": "quality"],
             minGB: 24)
    ]

    /// What an unset setting amounts to, so that a fresh install and a goal that spells it out count as the same.
    private static let unset = ["WINMAC_OUTPUT": "1920x1080", "RAYS": "0"]

    private static func effective(_ values: [String: String], _ key: String) -> String? { values[key] ?? unset[key] }

    /// The memory preset does not count: it depends on the Mac, not on the goal.
    func matches(_ settings: Settings) -> Bool {
        Self.managed.allSatisfy {
            $0 == "WINMAC_SET" || Self.effective(settings.values, $0) == Self.effective(values, $0)
        }
    }

    static func current(_ settings: Settings) -> Goal? { all.first { $0.matches(settings) } }

    /// What it sets, in a few words.
    var sets: String {
        let size = (Self.effective(values, "WINMAC_OUTPUT") ?? "").replacingOccurrences(of: "x", with: " × ")
        return [size, values["RAYS"] == "1" ? "hardware rays" : "no rays", values["WINMAC_CONSOLE"] == "series-x" ? "Series X" : "Series S",
                values["WINMAC_CROWD_DENSITY"] == nil ? nil : "calmer streets"].compactMap { $0 }.joined(separator: ", ")
    }

    var rays: Bool { values["RAYS"] == "1" }

    func apply(to settings: Settings, ram: Int) -> Settings {
        var out = settings
        for key in Self.managed {
            out.values[key] = values[key]
            out.extra[key] = nil
        }
        if ram <= 16 { out.values["WINMAC_SET"] = "16gb" }
        return out
    }
}
