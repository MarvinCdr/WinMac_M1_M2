// WinMac_M1_M2, a fork of WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import Foundation

/// One mod in the mods folder: a plugin file, or a folder of scripts.
struct Mod: Identifiable, Equatable {
    enum Kind: String { case host = "Mod base", plugin = "Plugin", library = "DLL", script = "Script" }
    let url: URL
    let name: String
    let kind: Kind
    let on: Bool
    var version: String?
    /// Why it cannot work, or what it lacks.
    var problem: String?
    var id: String { url.path }
}

/// The mods folder. Rosetta 2 and CrossArch use the same one: mods are x86-64 files under both.
///
/// Turning a mod off renames it (`X.asi.off`, as ViceHook's own installer does) or moves its scripts to
/// `scripts/.disabled`, so its settings stay and no other program needs to know.
struct ModsFolder {
    let url: URL
    private var scripts: URL { url.appendingPathComponent("scripts") }
    private var scriptsOff: URL { scripts.appendingPathComponent(".disabled") }

    static let standard = URL(fileURLWithPath: NSHomeDirectory() + "/Library/Application Support/WinMac/Mods")
    /// Stand-ins for Windows DLLs that start mods on a PC. WinMac starts them itself.
    static let loaders: Set<String> = ["dinput8.dll", "xinput1_3.dll", "xinput1_4.dll", "xinput9_1_0.dll", "version.dll", "winmm.dll", "dxgi.dll", "d3d12.dll", "d3d11.dll", "winhttp.dll", "vicerpf_mods.dll"]
    private static let host = "vicehook.dll"
    /// Folders in scripts/ that are not mods.
    private static let notMods: Set<String> = ["lib", "examples"]

    func mods() -> [Mod] {
        let files = FileManager.default
        var found: [Mod] = []
        for file in (try? files.contentsOfDirectory(at: url, includingPropertiesForKeys: nil)) ?? [] {
            let off = file.pathExtension.lowercased() == "off"
            let plain = off ? file.deletingPathExtension() : file
            let ext = plain.pathExtension.lowercased()
            guard ["asi", "dll"].contains(ext) else { continue }
            let name = plain.lastPathComponent, lower = name.lowercased()
            let program = Program(file)
            var problem: String?
            if program == nil { problem = "This is not a Windows plugin, or the file is damaged." }
            else if program?.machine != 0x8664 { problem = "It is not made for 64-bit Intel, so the game cannot load it." }
            else if Self.loaders.contains(lower) { problem = "It starts mods on a PC. WinMac does that itself: leave it off." }
            else if program?.draws == true && lower != Self.host { problem = "It draws with Direct3D 12 itself, so its menu may not show on a Mac." }
            found.append(Mod(url: file, name: name, kind: lower == Self.host ? .host : ext == "asi" ? .plugin : .library, on: !off, version: program?.version, problem: problem))
        }
        for (folder, on) in [(scripts, true), (scriptsOff, false)] {
            for script in (try? files.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil, options: .skipsHiddenFiles)) ?? []
            where !Self.notMods.contains(script.lastPathComponent.lowercased()) && files.fileExists(atPath: script.appendingPathComponent("main.lua").path) {
                found.append(Mod(url: script, name: script.lastPathComponent, kind: .script, on: on))
            }
        }
        let has = { (name: String) in found.contains { $0.on && $0.name.lowercased() == name } }
        let hosted = has(Self.host), lua = has("vicelua.asi") || has("vicemenu.asi")
        for i in found.indices where found[i].problem == nil {
            if found[i].kind == .plugin, !hosted, Program(found[i].url)?.needsHost == true { found[i].problem = "It needs ViceHook.dll, which is missing or off." }
            if found[i].kind == .script, !(hosted && lua) { found[i].problem = "Lua scripts need ViceHook.dll and ViceLua.asi or ViceMenu.asi." }
        }
        return found.sorted { ($0.kind == .host ? 0 : 1, $0.name.lowercased()) < ($1.kind == .host ? 0 : 1, $1.name.lowercased()) }
    }

    func turn(_ mod: Mod, on: Bool) throws {
        guard mod.on != on else { return }
        let files = FileManager.default
        let target: URL
        if mod.kind == .script {
            let folder = on ? scripts : scriptsOff
            try files.createDirectory(at: folder, withIntermediateDirectories: true)
            target = folder.appendingPathComponent(mod.name)
        } else {
            target = on ? mod.url.deletingPathExtension() : mod.url.appendingPathExtension("off")
        }
        // A move never replaces: with both there, it says so.
        try files.moveItem(at: mod.url, to: target)
    }

    enum AddError: LocalizedError {
        case nothing(String), zip(String)
        var errorDescription: String? {
            switch self {
            case .nothing(let name): "There is no mod in \(name): WinMac looks for .asi and .dll files, and for folders with a main.lua."
            case .zip(let name): "\(name) could not be opened."
            }
        }
    }

    /// Copies a mod in: a plugin file, a folder or a ZIP. Settings already here stay; plugins that are replaced go to
    /// `Replaced`. Gives the names of what was added.
    func add(_ source: URL) throws -> [String] {
        let files = FileManager.default
        try files.createDirectory(at: url, withIntermediateDirectories: true)
        if ["asi", "dll"].contains(source.pathExtension.lowercased()) { return try put(source, in: url) }
        var folder = source
        if source.pathExtension.lowercased() == "zip" {
            folder = files.temporaryDirectory.appendingPathComponent("winmac-mod-\(UUID().uuidString)")
            try files.createDirectory(at: folder, withIntermediateDirectories: true)
            let unzip = Process()
            unzip.executableURL = URL(fileURLWithPath: "/usr/bin/ditto")
            unzip.arguments = ["-x", "-k", source.path, folder.path]
            unzip.standardError = FileHandle.nullDevice
            try unzip.run()
            unzip.waitUntilExit()
            guard unzip.terminationStatus == 0 else { try? files.removeItem(at: folder); throw AddError.zip(source.lastPathComponent) }
        }
        defer { if folder != source { try? files.removeItem(at: folder) } }
        guard let (place, script) = Self.find(in: folder) else { throw AddError.nothing(source.lastPathComponent) }
        if script {
            // The folder is the mod: a ZIP without one of its own gives it the ZIP's name.
            let name = place == folder && folder != source ? source.deletingPathExtension().lastPathComponent : place.lastPathComponent
            try files.createDirectory(at: scripts, withIntermediateDirectories: true)
            return try put(place, in: scripts, as: name)
        }
        var added: [String] = []
        for item in try files.contentsOfDirectory(at: place, includingPropertiesForKeys: nil, options: .skipsHiddenFiles)
        where !Self.loaders.contains(item.lastPathComponent.lowercased()) { added += try put(item, in: url) }
        // ViceHook's package layout: plugins in asi/, their scripts beside it.
        let beside = place.deletingLastPathComponent().appendingPathComponent("scripts")
        if place.lastPathComponent.lowercased() == "asi", files.fileExists(atPath: beside.path) { added += try put(beside, in: url) }
        return added
    }

    /// The first folder, nearest first, with plugins or with a main.lua.
    private static func find(in folder: URL) -> (URL, script: Bool)? {
        var level = [folder]
        for _ in 0..<5 {
            var next: [URL] = []
            for place in level {
                let items = (try? FileManager.default.contentsOfDirectory(at: place, includingPropertiesForKeys: [.isDirectoryKey, .isSymbolicLinkKey], options: .skipsHiddenFiles)) ?? []
                if items.contains(where: { $0.pathExtension.lowercased() == "asi" }) { return (place, false) }
                if items.contains(where: { $0.lastPathComponent == "main.lua" }) { return (place, true) }
                next += items.filter { (try? $0.resourceValues(forKeys: [.isDirectoryKey, .isSymbolicLinkKey])).map { $0.isDirectory == true && $0.isSymbolicLink != true } ?? false }.sorted { $0.path < $1.path }
            }
            // A DLL alone counts only where no plugin and no script is as near: ZIPs carry helper DLLs too.
            if let place = level.first(where: { place in
                ((try? FileManager.default.contentsOfDirectory(at: place, includingPropertiesForKeys: nil)) ?? []).contains {
                    $0.pathExtension.lowercased() == "dll" && !loaders.contains($0.lastPathComponent.lowercased())
                }
            }) { return (place, false) }
            level = next
        }
        return nil
    }

    private func put(_ item: URL, in folder: URL, as name: String? = nil) throws -> [String] {
        let files = FileManager.default
        let name = name ?? item.lastPathComponent
        let target = folder.appendingPathComponent(name)
        let kind = try item.resourceValues(forKeys: [.isDirectoryKey, .isSymbolicLinkKey])
        // A link in a downloaded ZIP could point anywhere on the Mac.
        guard kind.isSymbolicLink != true, target.standardizedFileURL != item.standardizedFileURL else { return [] }
        if kind.isDirectory == true {
            let script = files.fileExists(atPath: item.appendingPathComponent("main.lua").path)
            try files.createDirectory(at: target, withIntermediateDirectories: true)
            var added: [String] = script ? [name] : []
            for inner in try files.contentsOfDirectory(at: item, includingPropertiesForKeys: nil, options: .skipsHiddenFiles) { added += try put(inner, in: target) }
            return added
        }
        let ext = item.pathExtension.lowercased()
        let plugin = ["asi", "dll"].contains(ext)
        // The same plugin may be here turned off: it is replaced where it is, and stays off.
        let off = target.appendingPathExtension("off")
        let old = plugin && files.fileExists(atPath: off.path) ? off : target
        if files.fileExists(atPath: old.path) {
            if files.contentsEqual(atPath: old.path, andPath: item.path) { return [] }
            // What a player changed stays: settings, keys and data that is already here.
            if ["ini", "json", "cfg", "toml"].contains(ext) { return [] }
            // ViceHook comes inside many mods, often an older one.
            if name.lowercased() == Self.host, let here = Program(old)?.version, let new = Program(item)?.version, new.compare(here, options: .numeric) == .orderedAscending { return [] }
            let kept = url.appendingPathComponent("Replaced/\(Self.stamp())")
            try files.createDirectory(at: kept, withIntermediateDirectories: true)
            try files.moveItem(at: old, to: kept.appendingPathComponent("\(UUID().uuidString.prefix(4))-\(name)"))
        }
        try files.copyItem(at: item, to: old)
        return plugin ? [name] : []
    }

    private static func stamp() -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyyMMdd-HHmm"
        return f.string(from: Date())
    }
}

/// What a Windows program file says about itself, read without running it.
struct Program {
    let machine: UInt16
    let needsHost: Bool, draws: Bool
    let version: String?

    init?(_ url: URL) {
        guard let data = try? Data(contentsOf: url, options: .mappedIfSafe), data.count > 0x100, data[0] == 0x4D, data[1] == 0x5A else { return nil }
        func number(_ at: Int, _ bytes: Int) -> Int { at >= 0 && at + bytes <= data.count ? (0..<bytes).reduce(0) { $0 | Int(data[at + $1]) << (8 * $1) } : 0 }
        let pe = number(0x3C, 4)
        guard number(pe, 4) == 0x4550 else { return nil }
        machine = UInt16(number(pe + 4, 2))
        let sections = number(pe + 6, 2), optional = pe + 24, table = optional + number(pe + 20, 2)
        func offset(_ rva: Int) -> Int? {
            for i in 0..<min(sections, 96) {
                let s = table + i * 40, start = number(s + 12, 4), size = number(s + 16, 4)
                if rva >= start && rva < start + size { return number(s + 20, 4) + rva - start }
            }
            return nil
        }
        var names: Set<String> = []
        if machine == 0x8664, var at = offset(number(optional + 120, 4)) {
            for _ in 0..<256 {
                guard let name = offset(number(at + 12, 4)) else { break }
                names.insert(String(decoding: data[name..<min(name + 64, data.count)].prefix { $0 != 0 }, as: UTF8.self).lowercased())
                at += 20
            }
        }
        needsHost = names.contains("vicehook.dll")
        draws = names.contains("d3d12.dll")
        if let key = "FileVersion\0".data(using: .utf16LittleEndian), let found = data.range(of: key, options: .backwards) {
            var at = found.upperBound, text = ""
            while number(at, 2) == 0, at < found.upperBound + 4 { at += 2 }
            while let c = UnicodeScalar(number(at, 2)), c.value >= 32, c.value < 127, text.count < 24 { text.unicodeScalars.append(c); at += 2 }
            version = text.isEmpty ? nil : text
        } else { version = nil }
    }
}
