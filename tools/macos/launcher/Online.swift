// WinMac_M1_M2, a fork of WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
// After the online part of Florida Driving Sim's launcher (GPL-3.0; see NOTICE). FasterMP itself is not part of WinMac:
// it is downloaded from its own site when the player asks for it.
import CryptoKit
import Foundation

struct OnlineError: LocalizedError {
    let errorDescription: String?
    init(_ text: String) { errorDescription = text }
}

/// One entry of FasterMP's public server list. Its texts are written by whoever runs the server.
struct OnlineServer: Identifiable, Equatable, Decodable {
    enum Mode: String { case free, story, any }
    let name, description, join, fingerprint: String
    let tags: [String]
    let players, maxPlayers, version: Int
    var id: String { join + fingerprint }

    private enum Keys: String, CodingKey { case name, description, join, fingerprint, tags, players, player_count, max_players, version }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        func text(_ key: Keys) -> String { ((try? c.decodeIfPresent(String.self, forKey: key)) ?? nil) ?? "" }
        func number(_ key: Keys) -> Int { max(0, ((try? c.decodeIfPresent(Int.self, forKey: key)) ?? nil) ?? 0) }
        name = text(.name).trimmingCharacters(in: .whitespacesAndNewlines)
        description = text(.description)
        join = text(.join)
        fingerprint = text(.fingerprint).lowercased()
        tags = (try? c.decode([String].self, forKey: .tags)) ?? []
        maxPlayers = number(.max_players)
        version = number(.version)
        players = max(((try? c.decode([String].self, forKey: .players)) ?? []).count, min(number(.player_count), maxPlayers))
    }

    private static let endings: [(String, Mode)] = [(" (free roam)", .free), (" (story mode)", .story)]
    var mode: Mode { Self.endings.first { name.lowercased().hasSuffix($0.0) }?.1 ?? .any }
    var title: String { mode == .any ? name : String(name.dropLast(Self.endings.first { $0.1 == mode }!.0.count)) }
    var full: Bool { maxPlayers > 0 && players >= maxPlayers }
    /// The tags that say something to a player.
    var shown: [String] { tags.filter { !$0.hasPrefix("build-") && !$0.hasPrefix("min-build-") && !$0.hasPrefix("fluxer") && $0 != "first-join-v1" } }
    /// What its tags ask of FasterMP's build when `build` is another one: "build 215", "build 212 or newer". Else nil.
    func wants(insteadOf build: Int?) -> String? {
        func numbers(_ prefix: String) -> [Int] { tags.compactMap { $0.hasPrefix(prefix) ? Int($0.dropFirst(prefix.count)) : nil } }
        guard let build, !tags.contains("build-any") else { return nil }
        let exact = numbers("build-")
        if !exact.isEmpty { return exact.contains(build) ? nil : "build \(exact.map(String.init).joined(separator: " or "))" }
        return numbers("min-build-").max().flatMap { build < $0 ? "build \($0) or newer" : nil }
    }
    func matches(_ search: String) -> Bool {
        search.isEmpty || ([name, description] + tags).contains { $0.localizedCaseInsensitiveContains(search) }
    }

    private struct List: Decodable { let servers: [OnlineServer] }
    static func list(_ data: Data) throws -> [OnlineServer] {
        guard let all = try? JSONDecoder().decode(List.self, from: data).servers else { throw OnlineError("The server list could not be read.") }
        var seen = Set<String>()
        return all.filter { !$0.name.isEmpty && (try? Online.line($0.join, $0.fingerprint, $0.mode)) != nil && seen.insert($0.id).inserted }
            .sorted { $0.players != $1.players ? $0.players > $1.players : $0.title.localizedCaseInsensitiveCompare($1.title) == .orderedAscending }
    }
}

/// What to do once the game is up: join a server, or open FasterMP's own browser.
struct OnlineTarget: Equatable {
    var address = "", fingerprint = ""
    var mode = OnlineServer.Mode.any
}

/// The folder of online play: its own saves and settings, and FasterMP. The player's own saves are only ever read.
struct Online {
    let folder: URL
    static let standard = URL(fileURLWithPath: NSHomeDirectory() + "/Library/Application Support/WinMac/Online")
    static let servers = URL(string: "https://sixm-servers.vercel.app/api/servers")!
    static let downloads = URL(string: "https://fastermp.app/downloads")!
    /// The key FasterMP signs its releases with.
    static let key = "4ff860b1fac61cad8bddc5d74929ec740df2a81506e20d71ad8309efe26e0377"
    /// The protocol of the servers this FasterMP can join.
    static let version = 11
    static let archive = "sixm-mod-p\(version).zip"

    private var fm: FileManager { .default }
    var mod: URL { folder.appendingPathComponent("mods/FasterMP") }
    var data: URL { folder.appendingPathComponent("mods-data/sixm") }
    var installed: Bool { fm.fileExists(atPath: mod.appendingPathComponent("sixm.dll").path) }
    var build: Int? { (try? String(contentsOf: mod.appendingPathComponent("build.txt"), encoding: .utf8)).flatMap { Int($0) } }

    // MARK: Name

    /// FasterMP's own rules for a name. Nil when it is a good one.
    static func problem(name: String) -> String? {
        let bytes = Array(name.utf8)
        func plain(_ b: UInt8) -> Bool { (48...57).contains(b) || (65...90).contains(b) || (97...122).contains(b) }
        guard (3...16).contains(bytes.count) else { return "Use 3 to 16 characters." }
        guard bytes.allSatisfy({ plain($0) || $0 == 32 || $0 == 95 || $0 == 45 }) else { return "Use English letters, digits, spaces, _ or -." }
        guard plain(bytes.first!), plain(bytes.last!) else { return "Start and end with a letter or a digit." }
        if name.contains("  ") { return "Only one space in a row." }
        if ["player", "unnamed"].contains(name.lowercased()) { return "Choose a name of your own." }
        return nil
    }

    var name: String? {
        guard let text = try? String(contentsOf: data.appendingPathComponent("name.txt"), encoding: .utf8) else { return nil }
        let name = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return Self.problem(name: name) == nil ? name : nil
    }

    func save(name: String) throws {
        if let problem = Self.problem(name: name) { throw OnlineError(problem) }
        try write(name + "\n", "name.txt")
    }

    private func write(_ text: String, _ file: String) throws {
        try fm.createDirectory(at: data, withIntermediateDirectories: true)
        try Data(text.utf8).write(to: data.appendingPathComponent(file), options: .atomic)
    }

    // MARK: Joining

    static func hex(_ text: String) -> Bool { text.utf8.count == 64 && text.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) } }

    /// The one line FasterMP reads at its start.
    static func line(_ address: String, _ fingerprint: String, _ mode: OnlineServer.Mode) throws -> String {
        guard let colon = address.lastIndex(of: ":"), colon != address.startIndex, let port = Int(address[address.index(after: colon)...]), (1...65535).contains(port),
              address.utf8.count <= 300, address.unicodeScalars.allSatisfy({ $0.isASCII && $0.value > 32 && $0.value < 127 })
        else { throw OnlineError("Write the address as example.com:30120.") }
        guard hex(fingerprint) else { throw OnlineError("The fingerprint has 64 characters, 0 to 9 and a to f. The server’s page or owner has it.") }
        return "\(address) \(fingerprint) \(mode.rawValue)\n"
    }

    /// Writes where to go, without anything a session before left behind. Returns what the game needs to be told.
    func prepare(_ target: OnlineTarget?, saves: URL?, statistics: Bool) throws -> [String: String] {
        let line = try target.map { try Self.line($0.address, $0.fingerprint, $0.mode) }
        for old in ["launch-join.txt", "launch-join.pending", "mode.txt"] { try? fm.removeItem(at: data.appendingPathComponent(old)) }
        try write(target?.mode == .story ? "story" : "free", "start-mode.txt")
        if let line { try write(line, "launch-join.txt") }
        if let saves { try seed(from: saves, story: target?.mode == .story) }
        func wine(_ url: URL) -> String { "Z:" + url.path.replacingOccurrences(of: "/", with: "\\") }
        var env = ["WINMAC_ONLINE": "1", "WINMAC_DATA_DIR": wine(folder), "WINMAC_MODS_DIR": mod.path]
        if let saves { env["WINMAC_CONTROLS_FILE"] = wine(saves.appendingPathComponent("controls.ini")) }
        if line != nil { env["SIXM_LAUNCH_JOIN"] = "1" }
        if !statistics { env["FASTERMP_NO_ANALYTICS"] = "1" }
        return env
    }

    /// Copies what online play lacks: the game's own settings and, for the first story server, the story saves.
    private func seed(from saves: URL, story: Bool) throws {
        for title in (try? fm.contentsOfDirectory(at: saves, includingPropertiesForKeys: nil)) ?? [] where title.lastPathComponent.count == 8 && title.lastPathComponent.allSatisfy(\.isHexDigit) {
            let to = folder.appendingPathComponent(title.lastPathComponent)
            for part in ["settings.ini", "storage"] { try copy(title.appendingPathComponent(part), to.appendingPathComponent(part)) }
            // saves/<user>/<service>/<container>
            let from = title.appendingPathComponent("saves"), own = to.appendingPathComponent("saves")
            func containers(_ root: URL) -> [String] { (try? fm.subpathsOfDirectory(atPath: root.path))?.filter { $0.split(separator: "/").count == 3 } ?? [] }
            func isStory(_ path: String) -> Bool { path.split(separator: "/").last!.hasPrefix("SARC") }
            let withStory = story && !containers(own).contains(where: isStory)
            for path in containers(from) {
                let last = path.split(separator: "/").last!
                if last.hasPrefix("Player") || last.contains("Settings") || (withStory && isStory(path)) {
                    try copy(from.appendingPathComponent(path), own.appendingPathComponent(path))
                }
            }
        }
    }

    private func copy(_ from: URL, _ to: URL) throws {
        guard fm.fileExists(atPath: from.path), !fm.fileExists(atPath: to.path) else { return }
        try fm.createDirectory(at: to.deletingLastPathComponent(), withIntermediateDirectories: true)
        try fm.copyItem(at: from, to: to)
    }

    // MARK: FasterMP

    struct Release: Decodable, Equatable { let build: Int; let sha256: String }

    /// The newest release, only when FasterMP's own key signed it.
    static func release(_ manifest: Data, signature: String, key: String = key) throws -> Release {
        func bytes(_ hex: String) -> Data {
            let digits = hex.compactMap(\.hexDigitValue)
            return Data(stride(from: 0, to: digits.count - 1, by: 2).map { UInt8(digits[$0] << 4 | digits[$0 + 1]) })
        }
        guard let signer = try? Curve25519.Signing.PublicKey(rawRepresentation: bytes(key)),
              signer.isValidSignature(bytes(signature.trimmingCharacters(in: .whitespacesAndNewlines)), for: manifest)
        else { throw OnlineError("FasterMP’s signature is not right, so nothing was installed.") }
        guard let release = try? JSONDecoder().decode(Release.self, from: manifest) else { throw OnlineError("FasterMP’s release could not be read.") }
        return release
    }

    static func latest() async throws -> Release {
        async let manifest = fetch(downloads.appendingPathComponent("update.json"))
        async let signature = fetch(downloads.appendingPathComponent("update.sig"))
        return try await release(manifest, signature: String(decoding: signature, as: UTF8.self))
    }

    func install(_ release: Release) async throws {
        try install(zip: await Self.fetch(Self.downloads.appendingPathComponent(Self.archive), seconds: 300), release)
    }

    /// Takes FasterMP's program out of its ZIP, and only when it is the one that was signed.
    func install(zip: Data, _ release: Release) throws {
        let work = fm.temporaryDirectory.appendingPathComponent("winmac-online-\(UUID().uuidString)")
        try fm.createDirectory(at: work, withIntermediateDirectories: true)
        defer { try? fm.removeItem(at: work) }
        let file = work.appendingPathComponent("fastermp.zip"), out = work.appendingPathComponent("out")
        try zip.write(to: file)
        let ditto = Process()
        ditto.executableURL = URL(fileURLWithPath: "/usr/bin/ditto")
        ditto.arguments = ["-x", "-k", file.path, out.path]
        ditto.standardError = FileHandle.nullDevice
        try ditto.run()
        ditto.waitUntilExit()
        let files = (fm.enumerator(at: out, includingPropertiesForKeys: [.isRegularFileKey])?.allObjects as? [URL] ?? [])
            .filter { (try? $0.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile) == true }
        guard let program = files.first(where: { $0.lastPathComponent == "sixm.dll" }), let bytes = try? Data(contentsOf: program) else {
            throw OnlineError("The download from FasterMP has no program in it. Try again later.")
        }
        guard SHA256.hash(data: bytes).map({ String(format: "%02x", $0) }).joined() == release.sha256.lowercased() else {
            throw OnlineError("The download is not the release FasterMP signed, so nothing was installed. Try again in a few minutes.")
        }
        let new = work.appendingPathComponent("FasterMP")
        try fm.createDirectory(at: new, withIntermediateDirectories: true)
        for file in files where file.lastPathComponent == "sixm.dll" || file.pathExtension == "txt" {
            try fm.copyItem(at: file, to: new.appendingPathComponent(file.lastPathComponent))
        }
        try Data(String(release.build).utf8).write(to: new.appendingPathComponent("build.txt"))
        try fm.createDirectory(at: mod.deletingLastPathComponent(), withIntermediateDirectories: true)
        if fm.fileExists(atPath: mod.path) { _ = try fm.replaceItemAt(mod, withItemAt: new) } else { try fm.moveItem(at: new, to: mod) }
    }

    static func fetch(_ url: URL, seconds: TimeInterval = 20) async throws -> Data {
        let session = URLSession(configuration: .ephemeral)
        defer { session.finishTasksAndInvalidate() }
        var request = URLRequest(url: url, timeoutInterval: seconds)
        request.setValue("WinMac", forHTTPHeaderField: "User-Agent")
        let (data, response) = try await session.data(for: request)
        let code = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard code == 200 else { throw OnlineError("\(url.host ?? "The site") answered with error \(code). Try again later.") }
        return data
    }
}
