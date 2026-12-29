import Foundation

@main struct ModsTest {
    static func main() throws {
        let files = FileManager.default, work = files.temporaryDirectory.appendingPathComponent("mods-test-\(UUID().uuidString)")
        try files.createDirectory(at: work, withIntermediateDirectories: true)
        defer { try? files.removeItem(at: work) }
        func check(_ ok: Bool, _ what: String) { if !ok { print("Mods: \(what)"); exit(1) } }
        func write(_ path: String, _ data: Data) { let u = work.appendingPathComponent(path); try! files.createDirectory(at: u.deletingLastPathComponent(), withIntermediateDirectories: true); try! data.write(to: u) }
        /// A small program file: its machine, one import and its version.
        func program(_ version: String, machine: UInt16 = 0x8664, needs: String = "KERNEL32.dll") -> Data {
            var d = Data(count: 0x600)
            func put(_ at: Int, _ v: Int, _ n: Int) { for i in 0..<n { d[at + i] = UInt8(v >> (8 * i) & 255) } }
            d[0] = 0x4D; d[1] = 0x5A; put(0x3C, 0x80, 4); put(0x80, 0x4550, 4); put(0x84, Int(machine), 2); put(0x86, 1, 2); put(0x94, 240, 2)
            put(0x98 + 120, 0x1000, 4)
            let s = 0x98 + 240; put(s + 12, 0x1000, 4); put(s + 16, 0x400, 4); put(s + 20, 0x200, 4)
            put(0x200 + 12, 0x1100, 4); d.replaceSubrange(0x300..<0x300 + needs.utf8.count, with: Data(needs.utf8))
            let v = "FileVersion\0\0\(version)\0".data(using: .utf16LittleEndian)!; d.replaceSubrange(0x400..<0x400 + v.count, with: v)
            return d
        }
        let mods = ModsFolder(url: work.appendingPathComponent("Mods"))
        func names() -> [String] { mods.mods().map { ($0.on ? "" : "-") + $0.name } }
        func zip(_ folder: String) -> URL { let z = work.appendingPathComponent(folder + ".zip"); let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/bin/ditto"); p.arguments = ["-c", "-k", work.appendingPathComponent(folder).path, z.path]; try! p.run(); p.waitUntilExit(); return z }
        // A ZIP as Kerosene's: helper folders, a PC loader, the mod base, a plugin and its data.
        write("K/bin/xinput1_4.dll", program("1")); write("K/sdl3/SDL3.dll", program("3")); write("K/mods/ViceHook.dll", program("0.28.1"))
        write("K/mods/Menu.asi", program("1.0", needs: "ViceHook.dll")); write("K/mods/Menu/settings.ini", Data("new".utf8)); write("K/mods/dinput8.dll", program("1"))
        check(try mods.add(zip("K")).sorted() == ["Menu.asi", "ViceHook.dll"], "the ZIP was not added well")
        check(names() == ["ViceHook.dll", "Menu.asi"], "found \(names())")
        check(mods.mods()[0].version == "0.28.1" && mods.mods().allSatisfy { $0.problem == nil }, "\(mods.mods())")
        // Off and on again, and the plugin says when its base is off.
        try mods.turn(mods.mods()[1], on: false); check(names() == ["ViceHook.dll", "-Menu.asi"], "not turned off")
        check(files.fileExists(atPath: mods.url.path + "/Menu.asi.off"), "not ViceHook's own way of off")
        try mods.turn(mods.mods()[1], on: true); try mods.turn(mods.mods()[0], on: false); check(mods.mods()[1].problem?.contains("ViceHook") == true, "a missing base was not told")
        try mods.turn(mods.mods()[0], on: true)
        // An update: the player's settings stay, an older base does not replace a newer one, what is replaced is kept.
        write("Mods/Menu/settings.ini", Data("mine".utf8)); write("U/ViceHook.dll", program("0.9.0")); write("U/Menu.asi", program("1.1", needs: "ViceHook.dll")); write("U/Menu/settings.ini", Data("other".utf8))
        check(try mods.add(work.appendingPathComponent("U")) == ["Menu.asi"], "the update was not added well")
        check(mods.mods().map(\.version) == ["0.28.1", "1.1"], "versions \(mods.mods().map(\.version))")
        check(try String(contentsOf: mods.url.appendingPathComponent("Menu/settings.ini"), encoding: .utf8) == "mine", "settings were lost")
        check(files.subpaths(atPath: mods.url.appendingPathComponent("Replaced").path)?.contains { $0.hasSuffix("-Menu.asi") } == true, "the old plugin was not kept")
        // An updated plugin that is off stays off.
        try mods.turn(mods.mods()[1], on: false); write("V/Menu.asi", program("1.2")); _ = try mods.add(work.appendingPathComponent("V")); check(names() == ["ViceHook.dll", "-Menu.asi"], "an update turned it on")
        // Scripts, and what cannot work.
        write("Taxi/main.lua", Data("x".utf8)); check(try mods.add(work.appendingPathComponent("Taxi")) == ["Taxi"], "script not added")
        var script = mods.mods().first { $0.kind == .script }!; check(script.problem != nil, "a script without Lua was not told")
        try mods.turn(script, on: false); script = mods.mods().first { $0.kind == .script }!; check(!script.on, "script still on"); try mods.turn(script, on: true); check(mods.mods().first { $0.kind == .script }!.on, "script still off")
        write("Mods/Arm.asi", program("1", machine: 0xAA64)); write("Mods/Bad.asi", Data("no".utf8)); check(mods.mods().filter { ["Arm.asi", "Bad.asi"].contains($0.name) && $0.problem != nil }.count == 2, "a plugin that cannot load was not told")
        // A link in a ZIP does not get in, and a ZIP with no mod says so.
        write("L/A.asi", program("1")); try files.createSymbolicLink(at: work.appendingPathComponent("L/secret.ini"), withDestinationURL: URL(fileURLWithPath: "/etc/hosts")); _ = try mods.add(zip("L")); check(!files.fileExists(atPath: mods.url.path + "/secret.ini"), "a link got in")
        write("N/readme.txt", Data("x".utf8)); do { _ = try mods.add(zip("N")); check(false, "an empty ZIP was taken") } catch {}
        for real in CommandLine.arguments.dropFirst() { for m in ModsFolder(url: URL(fileURLWithPath: real)).mods() { print(m.name, m.kind, m.on, m.version ?? "-", m.problem ?? "") } }
        print("Mods passed")
    }
}
