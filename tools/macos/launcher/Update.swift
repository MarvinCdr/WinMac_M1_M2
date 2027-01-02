// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import AppKit
import CryptoKit
import Combine

struct Release: Decodable {
    struct Asset: Decodable {
        let name: String
        let digest: String?
    }
    let tag_name: String
    let assets: [Asset]
    let draft: Bool
    let prerelease: Bool
    /// The Git mirror that offered this release when GitHub did not answer. Such a release has no ZIP or checksum:
    /// mirror-update.sh installs it from its SSH-signed tag.
    var mirror: String? = nil

    var archive: String { "WinMac-\(tag_name)-macOS-arm64.zip" }
    var digest: String? { assets.first { $0.name == archive }?.digest }

    /// The ready-built engine of this release (tools/macos/package-engine.sh), uploaded after the release is made.
    var engine: String { "WinMac-engine-\(tag_name).tar.xz" }
    /// The ready-built Native ARM64 Wine (tools/macos/package-arm64.sh), uploaded with it.
    var arm64: String { "WinMac-arm64-\(tag_name).tar.xz" }
    /// A Mac with the ready-built engine could not play after an update whose engine is not there yet, and it has no
    /// tools to build one. A mirror holds sources only, so it never fits such a Mac.
    /// The same goes for the ready-built Native ARM64 Wine, which may stand beside an engine built from source.
    func fits(readyBuilt: Bool, arm64 readyArm64: Bool = false) -> Bool {
        let needed = (readyBuilt ? [engine, engine + ".sha256"] : []) + (readyArm64 ? [arm64, arm64 + ".sha256"] : [])
        return needed.isEmpty || (mirror == nil && needed.allSatisfy { name in assets.contains { $0.name == name } })
    }

    func newer(than current: String) -> Bool {
        guard !draft, !prerelease,
              tag_name.range(of: #"^v[0-9]+[.][0-9]+[.][0-9]+\z"#, options: .regularExpression) != nil else { return false }
        return current.compare(String(tag_name.dropFirst()), options: .numeric) == .orderedAscending
    }

    func install(in directory: URL, resources: URL) async throws {
        if let mirror {
            let signers = resources.appendingPathComponent("release-signers.txt")
            return try Self.run(resources.appendingPathComponent("mirror-update.sh"),
                                [directory.path, mirror, tag_name, signers.path])
        }
        guard let digest, digest.hasPrefix("sha256:") else {
            throw UpdateError("GitHub has no SHA-256 checksum for this release.")
        }
        let url = URL(string: "https://github.com/sahib453/WinMac/releases/download/\(tag_name)/\(archive)")!
        let (file, response) = try await URLSession.shared.download(from: url)
        defer { try? FileManager.default.removeItem(at: file) }
        try Self.validate(response)
        let bytes = try Data(contentsOf: file, options: .mappedIfSafe)
        let hash = SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined()
        guard digest == "sha256:" + hash else { throw UpdateError("The downloaded checksum did not match.") }
        try Self.run(resources.appendingPathComponent("update.sh"), [directory.path, file.path, tag_name])
    }

    private static func run(_ script: URL, _ arguments: [String]) throws {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/bin/bash")
        process.arguments = [script.path] + arguments
        process.standardInput = FileHandle.nullDevice
        let pipe = Pipe()
        process.standardError = pipe
        process.standardOutput = pipe
        try process.run()
        let output = pipe.fileHandleForReading.readDataToEndOfFile()
        process.waitUntilExit()
        guard process.terminationStatus == 0 else {
            throw UpdateError(String(decoding: output.suffix(500), as: UTF8.self))
        }
    }

    static func validate(_ response: URLResponse) throws {
        guard let http = response as? HTTPURLResponse, http.statusCode == 200,
              response.url?.scheme == "https" else { throw UpdateError("Couldn’t reach the GitHub release. Try again later.") }
    }

    /// The newest release tag in `git ls-remote` output from a mirror.
    static func newest(lsRemote output: String, mirror: String) -> Release? {
        output.split(separator: "\n").compactMap { line -> Release? in
            guard let ref = line.split(separator: "\t").last, ref.hasPrefix("refs/tags/") else { return nil }
            let release = Release(tag_name: String(ref.dropFirst(10)), assets: [], draft: false, prerelease: false,
                                  mirror: mirror)
            return release.newer(than: "0") ? release : nil
        }.max { $0.tag_name.compare($1.tag_name, options: .numeric) == .orderedAscending }
    }

    /// Lists a mirror's release tags with Git, given 20 s. Nil when the mirror did not answer.
    static func tags(at mirror: String) async -> String? {
        await withCheckedContinuation { done in
            DispatchQueue.global().async {
                let process = Process()
                process.executableURL = URL(fileURLWithPath: "/usr/bin/git")
                process.arguments = ["-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=15",
                                     "ls-remote", "--tags", "--refs", mirror, "refs/tags/v*"]
                var environment = ProcessInfo.processInfo.environment
                environment["GIT_TERMINAL_PROMPT"] = "0"
                process.environment = environment
                let pipe = Pipe()
                process.standardOutput = pipe
                process.standardError = FileHandle.nullDevice
                process.standardInput = FileHandle.nullDevice
                guard (try? process.run()) != nil else { return done.resume(returning: nil) }
                let stop = DispatchWorkItem { process.terminate() }
                DispatchQueue.global().asyncAfter(deadline: .now() + 20, execute: stop)
                let data = pipe.fileHandleForReading.readDataToEndOfFile()
                process.waitUntilExit()
                stop.cancel()
                done.resume(returning: process.terminationStatus == 0 ? String(decoding: data, as: UTF8.self) : nil)
            }
        }
    }
}

struct UpdateError: LocalizedError {
    let errorDescription: String?
    init(_ message: String) { errorDescription = message }
}

/// This fork's updates (tools/macos/fork.sh). Of the original WinMac only the number of its newest `Release` is read, to
/// warn: its own updater would put the original in place of this fork, so the app never runs it.
@MainActor
final class Updater: ObservableObject {
    /// The fork has a newer version than this folder.
    @Published var available = false
    @Published var checking = false
    /// What an update would do, for the player to say yes to.
    @Published var offer: String?
    @Published var notice: String?
    /// An official WinMac newer than the one this fork is made from, for the warning not to install it here.
    @Published var official: String?
    private static let seen = "officialReleaseSeen"
    private var started = false

    func check(manual: Bool = false) {
        guard !checking, manual || !started else { return }
        started = true
        checking = true
        Task { await lookAtOfficial() }
        Task {
            let state = await Task.detached { Self.state() }.value
            checking = false
            available = state == "new"
            guard manual else { return }
            switch state {
            case "new": offer = "A newer WinMac_M1_M2 is out. Its sources are downloaded and what you have installed is built again from them. It can take from a few minutes to about an hour. Your settings, saves and game stay."
            case "unbuilt": offer = "This folder has the newest sources, but WinMac did not build them itself. Updating builds what you have installed again; finished parts are skipped. Your settings, saves and game stay."
            case "zip": offer = "This folder was downloaded as a ZIP. Updating gets the newest WinMac_M1_M2 and builds what you have installed again. Files that you changed are kept in the target folder. Your settings, saves and game stay."
            case "current": notice = "You have the newest WinMac_M1_M2. Nothing to do."
            case "own": notice = "This folder has changes of its own that WinMac_M1_M2 does not have, so there is nothing to update here."
            default: notice = "GitHub did not answer. Try again later."
            }
        }
    }

    /// Quiet when GitHub does not answer: this is only a warning.
    private func lookAtOfficial() async {
        guard let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String,
              let url = URL(string: "https://api.github.com/repos/sahib453/WinMac/releases/latest"),
              let (data, response) = try? await URLSession.shared.data(for: URLRequest(url: url, timeoutInterval: 15)),
              (try? Release.validate(response)) != nil,
              let release = try? JSONDecoder().decode(Release.self, from: data),
              release.newer(than: version), UserDefaults.standard.string(forKey: Self.seen) != release.tag_name else { return }
        official = release.tag_name
    }

    func dismissOfficial() {
        UserDefaults.standard.set(official, forKey: Self.seen)
        official = nil
    }

    nonisolated private static func state() -> String? {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/bin/bash")
        process.arguments = [root.appendingPathComponent("tools/macos/fork.sh").path, "check"]
        process.standardInput = FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice
        let pipe = Pipe()
        process.standardOutput = pipe
        guard (try? process.run()) != nil else { return nil }
        let output = pipe.fileHandleForReading.readDataToEndOfFile()
        process.waitUntilExit()
        return process.terminationStatus == 0 ? String(decoding: output, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines) : nil
    }
}
