// WinMac_M1_M2, a fork of WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import Foundation

// Ready-made configs for every M1 and M2, and what frame rate to expect from any config. Real frames only: what frame
// generation adds is never counted.

/// An M1 or M2 as the configs tell them apart.
struct PresetMac: Equatable {
    /// Every chip with the graphics cores and the memory it is sold with, 16 GB and up (the game needs them). The first
    /// count of cores stands for a Mac nobody has described.
    static let chips: [(name: String, cores: [Int], memory: [Int])] = [
        ("M1", [8, 7], [16]), ("M1 Pro", [14, 16], [16, 32]), ("M1 Max", [24, 32], [32, 64]), ("M1 Ultra", [48, 64], [64, 128]),
        ("M2", [8, 10], [16, 24]), ("M2 Pro", [16, 19], [16, 32]), ("M2 Max", [30, 38], [32, 64, 96]), ("M2 Ultra", [60, 76], [64, 128, 192]),
    ]
    var chip = "M2 Pro"
    var cores = 16
    /// In GB.
    var memory = 32

    init(chip: String, memory: Int, cores: Int? = nil) {
        let known = Self.chips.first { $0.name == chip } ?? Self.chips[5]
        self.chip = known.name
        self.cores = cores ?? known.cores[0]
        self.memory = known.memory.last { $0 <= memory } ?? known.memory[0]
    }

    /// This Mac, or nil when it is newer than M2.
    static var here: PresetMac? {
        guard chips.contains(where: { $0.name == MacHardware.chipName }) else { return nil }
        return PresetMac(chip: MacHardware.chipName, memory: MacHardware.ramGB, cores: MacHardware.gpuCores)
    }

    /// Speed against the M2 Pro with 16 cores that the numbers below come from. Twice the cores are not twice the
    /// frames: 0.55 is what the same game build gave other players from M2 to M2 Max (MetalWatch, December 2026), where an
    /// Ultra was slower than a Max: 14.7 against 19 to 24 for M1, 21 against 22 to 26.5 for M2.
    var speed: Double {
        let m1 = chip.hasPrefix("M1")
        let used = Double(min(cores, m1 ? 32 : 38)) * (m1 ? 0.9 : 1)
        return pow(used / 16, 0.55) * (chip.hasSuffix("Ultra") ? 0.8 : 1)
    }
}

/// Real frames a second to expect.
struct RealFPS: Equatable {
    let low: Int, high: Int
    /// Measured on this kind of Mac with this size, upscaler and lighting; else worked out from those runs.
    let measured: Bool
    var text: String { low == high ? "\(low)" : "\(low)–\(high)" }

    /// Frame times of the fixed 60 s route (on foot, then driving) on an M2 Pro with 16 cores and 32 GB, 1 January 2027:
    /// rays in the streets and indoors, crowds and traffic 40 %, draw distance 50 %; "light": 20 %, 30 %, and rays at 75 %.
    static let runs: [String: Double] = [
        "1280x720 58 fsr light": 42.9, "1664x936 50 fsr": 50.9, "1664x936 58 fsr": 54.5, "1920x1080 42 fsr": 51.4, "1920x1080 48 fsr": 55.0, "1920x1080 54 fsr": 58.1,
        "1728x1080 58 metalfx": 54.7, "1728x1080 67 metalfx": 60.5, "1728x1080 67 fsr": 64.0,
    ]
    /// The same with RT off.
    static let noRays: [String: Double] = ["1280x720 58 fsr light": 37.2, "1664x936 50 fsr": 44.0, "1728x1080 58 metalfx": 45.2, "1728x1080 67 metalfx": 50.2]

    static func scale(_ mode: String?) -> Double {
        switch mode {
        case "quality": 2.0 / 3
        case let m? where m.hasSuffix("%"): (Double(m.dropLast()) ?? 58) / 100
        default: 0.58
        }
    }

    /// The same runs as two straight lines over the points drawn; the test holds them to the runs.
    static func frame(points: Double, fsr: Bool) -> Double { 39.5 + (fsr ? 29.7 : 25) * points / 1e6 }
    static let lightSaves = 5.0, noRaysShare = 0.85

    static func of(_ settings: Settings, on mac: PresetMac) -> RealFPS {
        let size = (settings.values["WINMAC_OUTPUT"] ?? "1920x1080"), sides = size.split(separator: "x").compactMap { Double($0) }
        let scale = scale(settings.values[renderQuality.id]), fsr = settings.fsrMode != nil
        let points = sides.count == 2 ? sides[0] * sides[1] * scale * scale : 1920 * 1080 * scale * scale
        // Under 10 no scene is built for rays: as fast as RT off (25.3 and 25.4 fps).
        let rays = settings.values["RAYS"] == "1" && (settings.rayQuality ?? 100) >= 10, light = (settings.values["WINMAC_DRAW_SCALE"].flatMap(Double.init) ?? 1) <= 0.3
        let run = (rays ? runs : noRays)["\(size) \(Int((scale * 100).rounded())) \(fsr ? "fsr" : "metalfx")\(light ? " light" : "")"]
        var ms = run ?? (frame(points: points, fsr: fsr) - (light ? lightSaves : 0)) * (rays ? 1 : noRaysShare)
        let usual = !rays || settings.values["WINMAC_RAYS_INDOORS"] == "3"
        if !usual { ms += settings.values["WINMAC_RAYS_INDOORS"] == "2" ? -3 : 13 } // 25.2 against 23.3 fps; 15.4 against 19.3
        let pulls = settings.values["WINMAC_METAL_MESH_PULL"] == "all"
        if !pulls { ms += 11 }                                          // 61 turns in one play
        let mean = 1000 / ms * mac.speed
        let limit = settings.values["WINMAC_FRAME_RATE"].flatMap(Double.init) ?? 30
        let measured = run != nil && usual && pulls && mac == PresetMac(chip: "M2 Pro", memory: 32)
        // An estimate reaches down towards what players of other ports saw on that chip, and never up past the line.
        let most = min(mean * (measured ? 1.03 : 1), limit)
        let least = min(mean * (measured ? 0.93 : 0.7), limit)
        return RealFPS(low: Int(least.rounded(.down)), high: Int(most.rounded()), measured: measured)
    }
}

/// One ready-made config.
struct Preset: Identifiable {
    enum Level: String, CaseIterable {
        case most = "Most FPS", fluid = "Fluid", balanced = "Balanced", sharp = "Sharp"
        var about: String {
            switch self {
            case .most: "Gives up picture for speed: smaller, fewer people and cars, seen less far."
            case .fluid: "Fast and clear. The one to start with."
            case .balanced: "Between speed and sharpness."
            case .sharp: "The sharpest picture this chip carries."
            }
        }
    }
    let level: Level, mac: PresetMac, rays: Bool
    var id: String { "\(mac.chip) \(mac.cores) \(mac.memory) \(level.rawValue) \(rays)" }
    var name: String { "\(mac.chip), \(mac.memory) GB, \(level.rawValue), \(rays ? "RT on" : "RT off")" }

    /// Output, share of it drawn, FSR 4 or MetalFX: from the fastest to the sharpest. With few points FSR 4 looks better; with
    /// many the two look alike and MetalFX is about 1 fps faster.
    private static let steps: [(output: String, mode: String, fsr: Bool)] = [
        ("1152x648", "50%", true), ("1280x720", "50%", true), ("1280x720", "balanced", true), ("1664x936", "50%", true),
        ("1728x1080", "balanced", false), ("1728x1080", "quality", false), ("1920x1080", "quality", false),
    ]

    /// Rays without a scene to meet: what rays cost a 16 GB Mac is memory, and full ones leave no room there.
    var lightRays: Bool { rays && mac.memory <= 16 && (level == .most || level == .fluid) }

    /// `wide`: a 16:9 screen; a MacBook's is taller. `fsr`: FSR 4 is installed.
    func switches(wide: Bool, fsr: Bool) -> [String: String] {
        let first = mac.chip.hasSuffix("Max") || mac.chip.hasSuffix("Ultra") ? 3 : mac.chip.hasSuffix("Pro") ? (mac.memory <= 16 ? 1 : 2) : 0
        var step = Self.steps[first + Level.allCases.firstIndex(of: level)!]
        // 1728x1080 took 12.8 GiB without rays, and macOS lets a 16 GB Mac use 11.84.
        if first == 1 && level == .balanced { step = ("1280x720", "62%", true) }
        if first == 1 && level == .sharp { step = ("1664x936", "50%", true) }
        var out = [
            "WINMAC_OUTPUT": wide ? step.output.replacingOccurrences(of: "1728", with: "1920") : step.output, "WINMAC_UPSCALER_MODE": step.mode,
            "WINMAC_METALFX_FG": "0", "WINMAC_METAL_PRESENT_FILTER": "edge", "WINMAC_METALFX_TEMPORAL_CLAMP": "1",
            "WINMAC_CROWD_DENSITY": "0.4", "WINMAC_TRAFFIC_DENSITY": "0.4", "WINMAC_DRAW_SCALE": "0.5",
            "WINMAC_DEPTH_OF_FIELD": "0", "WINMAC_HEAT_HAZE": "0", "WINMAC_LIGHTING_QUALITY": "2",
            // Less work for the same picture on a GPU without mesh shaders.
            "WINMAC_METAL_MESH_PULL": "all", "WINMAC_METAL_MESH_PULL_MORE": "clip,linked", "WINMAC_METAL_PULL_ONE_ENC": "1",
            "WINMAC_METAL_PULL_LEAN": "reads", "WINMAC_METAL_RECT_VERTEX": "1", "WINMAC_METAL_DETILE_BYTES": "1", "WINMAC_LIGHT_SHADERS": "1",
            "WINMAC_SHADER_BITS": "1", "WINMAC_CUBE_DIRECT": "1", "WINMAC_METAL_UPLOAD_QUEUE": "1", "WINMAC_METAL_HASH_ONE_PASS": "1", "WINMAC_METAL_BG_NO_WAIT": "1",
            "WINMAC_RAIN_FIX": "1", "WINMAC_RAIN_LAYER": "1",
            // Steadiness.
            "WINMAC_METAL_NULL_GUARD": "1", "WINMAC_METAL_BOUNDS_FOR": "1,particles", "WINMAC_MTL4_PRESENT_WHEN_DONE": "1",
            "WINMAC_INPUT_PRIORITY": "1", "WINMAC_FSR4_MTL4_INLINE": "0", "WINMAC_WAIT_FOR_CULL": "0",
            // The game's own costly extras.
            "WINMAC_GXML_anisotropicFiltering": "16", "WINMAC_GXML_sharpenIntensity": "1.000000", "WINMAC_GXML_grassLod": "0.400000",
            "WINMAC_GXML_smallCullThreshold": "3.000000", "WINMAC_GXML_ssroSampleCount": "1", "WINMAC_GXML_rtDynamicShadows": "false",
            "WINMAC_GXML_shadowLongShadows": "false", "WINMAC_GXML_shadowParticleShadows": "false", "WINMAC_GXML_treeTessellationEnabled": "false",
            "WINMAC_GXML_waterReflectionRes": "256x128", "WINMAC_GXML_waterReflectionSSR": "false", "WINMAC_GXML_directionalScreenSpaceShadowQuality": "1.000000",
            "RAYS": rays ? "1" : "0",
        ]
        if level == .most { out.merge(["WINMAC_CROWD_DENSITY": "0.2", "WINMAC_TRAFFIC_DENSITY": "0.2", "WINMAC_DRAW_SCALE": "0.3"]) { _, b in b } }
        if fsr && step.fsr { out["WINMAC_FSR4"] = "412"; out["WINMAC_FSR4_MODE"] = "lite-pixfix" } else { out[upscaler.id] = "temporal" }
        if rays {
            out.merge(["WINMAC_RAYS_INDOORS": "3", "WINMAC_RAYS_QUALITY": level == .most ? "75" : "100", "WINMAC_MTL4_RT_M3": "2", "WINMAC_MTL4_RT_M3_LEAN": "1",
                       "WINMAC_MTL4_RT_M3_SPLIT": "1", "WINMAC_METAL_RT_FAST_BUILD": "1", "WINMAC_METAL_INIT_PROBE_RAYS": "1", "WINMAC_RAY_OWN_LANES": "1"]) { a, _ in a }
            if lightRays {
                out["WINMAC_RAYS_QUALITY"] = "9"
                for key in ["WINMAC_MTL4_RT_M3", "WINMAC_MTL4_RT_M3_LEAN", "WINMAC_MTL4_RT_M3_SPLIT"] { out[key] = nil }
            }
        }
        if mac.memory <= 24 { out["WINMAC_MEMORY_SAVER"] = level == .most && mac.memory <= 16 ? "fps" : "balanced" } else {
            out["WINMAC_KEPT_MIPS_MB"] = "1024"
            if rays { out["WINMAC_METAL_RT_KEEP_MB"] = "512" }
        }
        if mac.memory <= 16 {
            out["WINMAC_SET"] = "16gb"
            // macOS lets these Macs use 11.84 GiB of graphics memory. Without these, rays took 11.9 to 12.4 and the game fell to 3 fps.
            if rays { out.merge(["WINMAC_KEPT_MIPS_MB": "128", "WINMAC_METAL_BUF_HEAP_MB": "32", "WINMAC_STREAM_BUDGET": "3200"]) { _, b in b } }
            if rays && !lightRays { out["WINMAC_METAL_MAX_TEX_DIM"] = "512" }
        }
        return out
    }

    /// What to know before using it here.
    var warning: String? {
        guard mac.memory <= 16 else { return nil }
        if !rays { return "Takes about 11.4 GB of the 11.8 that macOS lets a 16 GB Mac use for graphics. Close other apps." }
        return lightRays ? "Light rays: room light is estimated, and streets look close to RT off. Full rays hardly fit in 16 GB."
            : "Full rays barely fit in 16 GB, with softer textures, and a long session may not. If it falls to a few fps, use Fluid or RT off."
    }
}

/// The text a player sends to another: a line to read, then the switches. Pasting it back skips the first line.
enum SharedText {
    static func of(_ name: String, _ settings: Settings, fps: RealFPS) -> String {
        "\(name) – \(fps.measured ? "measured" : "about") \(fps.text) real fps\n" + SwitchLine.format(ConfigMapping.switches(from: settings))
    }
    /// The name and the switches of a pasted text.
    static func read(_ text: String) -> (name: String, switches: [String: String]) {
        let found = SwitchLine.parse(text).filter { ConfigMapping.shareable($0.key) }
        let first = text.trimmingCharacters(in: .whitespacesAndNewlines).components(separatedBy: "\n")[0]
        return (first.contains("=") || first.isEmpty ? ConfigTitle.of(found) : String((first.components(separatedBy: " – ").first ?? first).prefix(60)), found)
    }
}
