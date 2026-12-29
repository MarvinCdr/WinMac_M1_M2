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

/// What a family of Apple chips can do, and which goal suits it.
struct ChipFamily: Codable, Identifiable, Equatable {
    struct Rule: Codable, Equatable {
        var minGB: Int
        var goal: String
    }
    var family: Int
    var label: String
    var hardwareRays: Bool
    var ownFrameGeneration: Bool
    /// The first rule whose memory the Mac has is the recommended goal, for Macs with a fan.
    var goals: [Rule]
    var id: Int { family }
}

struct Chip: Codable, Identifiable, Equatable {
    var id: String
    var name: String
    var family: Int
}

struct ChipTable: Codable {
    var families: [ChipFamily]
    var chips: [Chip]
    static let empty = ChipTable(families: [], chips: [])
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
    // m2pro: our own tabs.
    case advanced = "Advanced graphics", rays = "Rays", zverdvd = "ZverDVD"
    var id: String { rawValue }

    private static let pictureKeys = ["WINMAC_OUTPUT", "WINMAC_UPSCALER_MODE", "WINMAC_FRAME_RATE", "WINMAC_FIDELITYFX_METALFX", "RAYS", "WINMAC_COMPUTE_PACK",
                                  "WINMAC_BVH_BRANCH", "RAYS_PLUS", "WINMAC_METALFX_FG", "WINMAC_METALFX_FG_CLEAN", "WINMAC_METALFX_FG_EVEN", "WINMAC_METALFX_FG_ZVD_EDGE", "WINMAC_METALFX_FG_ZVD_RIM", "WINMAC_METALFX_FG_DUCK_MULT", "WINMAC_METALFX_FG_DUCK_TEXT", "WINMAC_METALFX_FG_DUCK_GUARD", "WINMAC_METALFX_FG_DUCK_FLOW", "WINMAC_CONSOLE",
                                  "WINMAC_HDR", "WINMAC_HDR_SCENE_WHITE", "WINMAC_HDR_SHADOWS", "WINMAC_METAL_ASPECT_16_9", "WINMAC_METAL_PRESENT_FILTER", "WINMAC_METAL_RETINA"]
    private static let gameKeys = ["WINMAC_SETTINGS_MENU", "WINMAC_METAL_FPS_OVERLAY", "WINMAC_METAL_HUD_SCALE", "WINMAC_APP", "WINMAC_METAL_QUIT_KEY"]
    private static let speedKeys = ["WINMAC_WINE_RUNTIME", "WINMAC_SET", "WINMAC_PREWARM"]
    private static let rayShadows = "WINMAC_GXML_rtDynamicShadows"
    // m2pro: the Rays tab in groups; a group's heading shows above its first option.
    private static let rayGroups: [(String, [String])] = [
        ("Indoor sky fix (M1/M2)", ["WINMAC_MTL4_RT_M3", "WINMAC_MTL4_RT_M3_LEAN", "WINMAC_MTL4_RT_M3_SPLIT", "WINMAC_METAL_RT_FAST_BUILD"]),
        ("Ray structures", ["WINMAC_METAL_RT_WORLD", "WINMAC_METAL_RT_KEEP_MB"]),
        ("Reflections", ["WINMAC_REFLECT_MOST"]),
        ("The game's ray quality", ["WINMAC_LIGHTING_QUALITY", "WINMAC_TITLE_GI", rayShadows]),
        ("Diagnostics and older fixes", ["WINMAC_MTL4_CLAMP_BARRIER", "WINMAC_TITLE_DUMP", "WINMAC_MTL4_RT_SYNC", "WINMAC_MTL4_RT_SIZE_DIRECT", "WINMAC_METAL_RT_ASK_PERCENT", "WINMAC_ARM64_MSC"]),
        ("Tried here, not recommended on M2", ["WINMAC_METAL_RT_GOOD_BUILD", "WINMAC_METAL_RT_FAST_TRACE", "WINMAC_METAL_RT_TOP_REFIT", "WINMAC_METAL_RT_SKIP_STATIC_TLAS"]),
    ]
    /// The indoor sky fix has a card of its own above the others (`RayFixCard`).
    static let rayFix = Set(rayGroups[0].1)
    private static let rayKeys = rayGroups.flatMap { $0.1 }
    static let headings = Dictionary(uniqueKeysWithValues: rayGroups.map { ($0.1[0], $0.0) })

    var options: [Option] {
        let all = Dictionary(uniqueKeysWithValues: allOptions.map { ($0.id, $0) })
        switch self {
        case .picture: return Self.pictureKeys.compactMap { all[$0] }
        case .world: return winmacWorld
        case .effects: return screenEffects
        case .speed: return Self.speedKeys.compactMap { all[$0] } + m2Options + memoryOptions.filter { !Self.speedKeys.contains($0.id) }
        case .game: return Self.gameKeys.compactMap { all[$0] }
        case .advanced: return advancedGraphics.filter { $0.id != Self.rayShadows }
        case .rays: return Self.rayKeys.compactMap { all[$0] }
        case .zverdvd: return zverdvdOptions
        }
    }

    static func holding(_ key: String) -> SettingsTab? { allCases.first { $0.options.contains { $0.id == key } } }
}

// `world` inside the enum is its own case.
private var winmacWorld: [Option] { world }

// MARK: - One switch

extension Settings {
    /// The launcher's own options keep their value in `values`; every other switch keeps it in `extra`.
    static let optionKeys = PadOptions.keys.union(allOptions.map(\.id))

    /// The player's own value of a switch, nil at its default.
    func chosen(_ key: String) -> String? { Self.optionKeys.contains(key) ? values[key] : extra[key] }

    /// How much ray tracing an M1 or M2 does, as one choice. nil: another lighting mode is chosen.
    enum RayMode: String, CaseIterable { case off = "No rays", light = "Light rays", enhanced = "Enhanced", full = "Complete rays" }
    var rayMode: RayMode? {
        switch values["RAYS"] {
        case "0": .off
        case "1": rayQuality != nil ? .enhanced : ["1", "2"].contains(values["WINMAC_MTL4_RT_M3"]) ? .full : .light
        default: nil
        }
    }
    /// How much of the scene rays get under Enhanced, 5 to 100 (rays.sh says what each number leaves out).
    var rayQuality: Int? { extra["WINMAC_RAYS_QUALITY"].flatMap { Int($0) } }
    static let rayLevels: [(quality: Int, name: String)] = [(5, "Minimum"), (25, "Low"), (50, "Medium"), (75, "High"), (100, "Best")]
    mutating func choose(rayQuality q: Int) { choose("WINMAC_RAYS_QUALITY", String(min(max(q, 5), 100))) }

    /// Complete and Enhanced turn on the indoor sky fix with all that makes it cheaper at the same picture. The others leave those as they are.
    mutating func choose(rays mode: RayMode) {
        choose("RAYS", mode == .off ? "0" : "1")
        choose("WINMAC_RAYS_QUALITY", mode == .enhanced ? String(rayQuality ?? 75) : nil)
        if mode == .light { choose("WINMAC_MTL4_RT_M3", nil) }
        guard mode == .full || mode == .enhanced else { return }
        choose("WINMAC_MTL4_RT_M3", "2")
        for key in ["WINMAC_MTL4_RT_M3_LEAN", "WINMAC_MTL4_RT_M3_SPLIT", "WINMAC_METAL_RT_FAST_BUILD"] { choose(key, "1") }
    }

    mutating func choose(_ key: String, _ value: String?) {
        guard Self.optionKeys.contains(key) else { extra[key] = value; return }
        if PadOptions.keys.contains(key) { selectPad(key, value) } else { values[key] = value }
        if let size = values["WINMAC_OUTPUT"], !supportsOutput(size) { values["WINMAC_OUTPUT"] = nil }
    }

    /// Why the game would not get this switch with the settings as they are, or nil when it does.
    func blocked(_ key: String) -> String? {
        if ignoredOverrides.contains(key) { return "Hardware rays decides this one, so your value is left out." }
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

/// Frame generation is on by default. Where WinMac makes the frames itself (M5 and later) they show much less tearing in HDR, as
/// the HUD is kept out of them (WINMAC_METALFX_FG_SCENE), so a player who has not chosen about HDR is asked once.
enum HDRAdvice {
    static let title = "Turn on HDR?"
    static let text = "Frame generation is on. With HDR, the frames it adds show much less tearing, and lights and the sky look brighter. "
        + "Your screen can show HDR."
    static let later = "You can change this at any time: in the game press F10 and open the HDR page, or use Settings → Picture here."

    /// `f10`: what is saved in settings.ini. `screen`: whether a connected screen has room for HDR.
    static func wanted(_ settings: Settings, f10: [String: String], chips: ChipTable, family: Int?, screen: Bool) -> Bool {
        guard screen, chips.families.first(where: { $0.family == family })?.ownFrameGeneration == true,
              settings.chosen("WINMAC_HDR") == nil, f10["hdr"] == nil else { return false }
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

    func apply(to settings: Settings, ram: Int) -> Settings {
        var out = settings
        for key in Self.managed {
            out.values[key] = values[key]
            out.extra[key] = nil
        }
        if ram <= 16 { out.values["WINMAC_SET"] = "16gb" }
        return out
    }

    /// The goal for a Mac, and why. Rules, not measurements: they follow the settings players share for such Macs.
    static func recommended(chips: ChipTable, family: Int?, ram: Int, fanless: Bool) -> (goal: Goal, why: String) {
        func goal(_ id: String) -> Goal { all.first { $0.id == id } ?? all[0] }
        if fanless { return (goal("cool"), "Cool and quiet is recommended: this Mac has no fan, and heat slows it down in long sessions.") }
        if ram <= 16 { return (goal("cool"), "Cool and quiet is recommended: this Mac has \(ram) GB of memory, which the game nearly fills.") }
        let rule = chips.families.first { $0.family == family }?.goals.first { ram >= $0.minGB }
        let picked = goal(rule?.goal ?? "smooth")
        let label = chips.families.first { $0.family == family }?.label ?? "this chip"
        switch picked.id {
        case "balanced": return (picked, "Balanced is recommended for \(label) with \(ram) GB. The maintainer tested these settings on an M5 Pro.")
        case "cool": return (picked, "Cool and quiet is recommended for \(label) with \(ram) GB. Try Smooth if it stays cool.")
        default: return (picked, "\(picked.name) is recommended for \(label) with \(ram) GB. Rays cost many frames there.")
        }
    }
}
