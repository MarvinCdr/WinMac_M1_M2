// swiftc tools/macos/{launcher/{Launch,CommunityModel,Catalogue,ConfigFacts,Presets},tests/PresetTests}.swift -o target/test-presets && target/test-presets
import Foundation

@main struct PresetTest {
    static func main() {
        func check(_ ok: Bool, _ what: String) { if !ok { print("Presets: \(what)"); exit(1) } }
        func same(_ a: Settings, _ b: Settings) -> Bool { a.values == b.values && a.extra == b.extra }
        // The two lines stay within 7 % of every run they stand for.
        for (run, ms, rays) in RealFPS.runs.map({ ($0.key, $0.value, true) }) + RealFPS.noRays.map({ ($0.key, $0.value, false) }) {
            let p = run.split(separator: " "), size = p[0].split(separator: "x").compactMap { Double($0) }
            let scale = p[1] == "67" ? 2.0 / 3 : Double(p[1])! / 100
            let line = (RealFPS.frame(points: size[0] * size[1] * scale * scale, fsr: p[2] == "fsr") - (p.count > 3 ? RealFPS.lightSaves : 0)) * (rays ? 1 : RealFPS.noRaysShare)
            check(abs(line / ms - 1) < 0.07, "the line is off for \(run)")
        }
        var all = 0, measured = 0
        for chip in PresetMac.chips { for cores in chip.cores { for memory in chip.memory { for rays in [true, false] { for wide in [true, false] { for fsr in [true, false] {
            let mac = PresetMac(chip: chip.name, memory: memory, cores: cores)
            check(mac.memory == memory && mac.cores == cores, "\(chip.name) lost its \(memory) GB")
            let set = Preset.Level.allCases.map { Preset(level: $0, mac: mac, rays: rays) }
            let applied = set.map { ConfigMapping.apply($0.switches(wide: wide, fsr: fsr), to: Settings()) }
            let fps = applied.map { RealFPS.of($0, on: mac) }
            check(zip(fps, fps.dropFirst()).allSatisfy { $0.high >= $1.high } && fps.allSatisfy { $0.low >= 5 && $0.high <= 30 && $0.low <= $0.high }, "\(set[0].name): \(fps.map(\.text))")
            for (preset, s) in zip(set, applied) {
                all += 1
                if RealFPS.of(s, on: mac).measured { measured += 1; check(chip.name == "M2 Pro" && cores == 16 && memory == 32, "\(preset.name) is not measured") }
                check((preset.switches(wide: wide, fsr: fsr)["WINMAC_METAL_MAX_TEX_DIM"] == "512") == (rays && memory <= 16 && !preset.lightRays), "\(preset.name): full rays on 16 GB need the smaller textures, and nothing else does")
                check(s.chosen("WINMAC_MTL4_RT_M3") == (rays && !preset.lightRays ? "2" : nil), "\(preset.name): the wrong kind of rays")
                let odd = preset.switches(wide: wide, fsr: fsr).filter { !ConfigMapping.shareable($0.key) || !SwitchLine.safeValue($0.value) }
                check(odd.isEmpty, "\(preset.name) holds what nobody can share: \(odd)")
                check((s.fsrMode != nil) == (fsr && preset.switches(wide: wide, fsr: fsr)["WINMAC_FSR4"] != nil), "\(preset.name): the upscaler was lost")
                // Copied and pasted it is the same config.
                let back = SharedText.read(SharedText.of(preset.name, s, fps: RealFPS.of(s, on: mac)))
                check(back.name == preset.name && same(ConfigMapping.apply(back.switches, to: Settings()), s), "\(preset.name) came back different")
            }
        } } } } } }
        // 34 Macs, four levels, with and without rays, for two shapes of screen, with and without FSR 4.
        check(all == 34 * 32 && measured > 0, "\(all) configs, \(measured) measured")
        // The player's own controls and folders stay.
        var mine = Settings(); mine.choose("WINMAC_PAD_R1_FIRE", "1"); mine.extra["WINMAC_MODS_DIR"] = "/Mods"; mine.extra["WINMAC_ARM64_MSC"] = "rosetta"
        let used = ConfigMapping.apply(Preset(level: .fluid, mac: PresetMac(chip: "M1", memory: 8), rays: false).switches(wide: false, fsr: true), to: mine)
        check(used.chosen("WINMAC_PAD_R1_FIRE") == "1" && used.extra["WINMAC_MODS_DIR"] == "/Mods" && used.extra["WINMAC_ARM64_MSC"] == "rosetta", "the player's own settings were lost")
        // The game's own graphics settings: a config that has none leaves the player's, and none go to the community server.
        mine.choose("WINMAC_GXML_grassLod", "0.800000")
        check(ConfigMapping.apply(["RAYS": "0"], to: mine).chosen("WINMAC_GXML_grassLod") == "0.800000", "the game's graphics were lost")
        check(used.chosen("WINMAC_GXML_grassLod") == "0.400000", "the game's graphics were not applied")
        check(SavedConfig(name: "", from: used).published.keys.allSatisfy { !$0.contains("GXML") }, "the server would refuse it")
        print("Presets: ok")
    }
}
