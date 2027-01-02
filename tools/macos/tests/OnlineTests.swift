import CryptoKit
import Foundation

@main struct OnlineTest {
    static func main() throws {
        let files = FileManager.default, work = files.temporaryDirectory.appendingPathComponent("online-test-\(UUID().uuidString)")
        try files.createDirectory(at: work, withIntermediateDirectories: true)
        defer { try? files.removeItem(at: work) }
        func check(_ ok: Bool, _ what: String) { if !ok { print("Online: \(what)"); exit(1) } }
        func write(_ path: String, _ text: String) { let u = work.appendingPathComponent(path); try! files.createDirectory(at: u.deletingLastPathComponent(), withIntermediateDirectories: true); try! Data(text.utf8).write(to: u) }
        func read(_ path: String) -> String? { try? String(contentsOf: work.appendingPathComponent(path), encoding: .utf8) }
        func fails(_ body: () throws -> Void) -> Bool { do { try body(); return false } catch { return true } }
        func sha(_ d: Data) -> String { SHA256.hash(data: d).map { String(format: "%02x", $0) }.joined() }
        let online = Online(folder: work.appendingPathComponent("Online")), print64 = String(repeating: "ab", count: 32)

        for good in ["Ana", "Big Jim_7", "a-b"] { check(Online.problem(name: good) == nil, "\(good) refused") }
        for bad in ["ab", "12345678901234567", "José", " Ana", "Ana-", "a  b", "Player", "a\nb"] { check(Online.problem(name: bad) != nil, "\(bad) taken") }
        try online.save(name: "Ana"); check(online.name == "Ana", "the name was not kept")

        // The list: strange entries stay out, the busiest first, and nothing of a listing gets into the line but its address.
        func entry(_ name: String, _ join: String, _ more: String = "") -> String { "{\"name\":\"\(name)\",\"join\":\"\(join)\",\"fingerprint\":\"\(print64)\",\"version\":11\(more)}" }
        let json = "{\"servers\":[" + [entry("A (story mode)", "a.b:1"), entry("B", "b.b:2", ",\"players\":[\"x\",\"y\"],\"max_players\":2,\"address\":null"), entry("Twice", "b.b:2"),
                                      entry("No port", "c.c"), entry("Two lines", "d.d:3\\nx"), entry("", "e.e:4"), "{\"name\":\"No print\",\"join\":\"f.f:5\"}"].joined(separator: ",") + "]}"
        let list = try OnlineServer.list(Data(json.utf8))
        check(list.map(\.title) == ["B", "A"] && list[0].full && list[1].mode == .story && list[1].matches("a (st"), "the list is \(list)")
        for (tags, wants) in [("build-216", nil), ("build-215", "build 215"), ("build-215\",\"build-216", nil), ("build-any\",\"build-215", nil), ("min-build-212", nil), ("min-build-217", "build 217 or newer"), ("roleplay", nil)] as [(String, String?)] {
            let one = try OnlineServer.list(Data("{\"servers\":[\(entry("T", "t.t:1", ",\"tags\":[\"\(tags)\"]"))]}".utf8))[0]
            check(one.wants(insteadOf: 216) == wants && one.wants(insteadOf: nil) == nil, "\(tags) wants \(one.wants(insteadOf: 216) ?? "nothing")")
        }
        check(fails { _ = try OnlineServer.list(Data("no".utf8)) }, "a broken list was read")

        // The player's own saves: copied once, never written.
        let saves = work.appendingPathComponent("Saves"), user = "7952987A/saves/1/2/"
        for (path, text) in [("7952987A/settings.ini", "s"), (user + "Player~1/v1/manifest", "p"), (user + "SettingsProfileSettings~1/v1/manifest", "g"), (user + "SARC0001~1/v1/manifest", "story"), ("7952987A/crashes.log", "c")] { write("Saves/" + path, text) }
        write("Online/mods-data/sixm/launch-join.pending", "old"); write("Online/mods-data/sixm/mode.txt", "free 11 up")
        var env = try online.prepare(nil, saves: saves, statistics: false)
        check(env["WINMAC_ONLINE"] == "1" && env["SIXM_LAUNCH_JOIN"] == nil && env["FASTERMP_NO_ANALYTICS"] == "1" && env["WINMAC_DATA_DIR"]?.hasPrefix("Z:\\") == true, "\(env)")
        check(read("Online/mods-data/sixm/launch-join.pending") == nil && read("Online/mods-data/sixm/mode.txt") == nil, "an old session was left")
        check(read("Online/" + user + "Player~1/v1/manifest") == "p" && read("Online/7952987A/settings.ini") == "s" && read("Online/" + user + "SARC0001~1/v1/manifest") == nil, "not copied well")
        env = try online.prepare(OnlineTarget(address: "a.b:1", fingerprint: print64, mode: .story), saves: saves, statistics: true)
        check(env["SIXM_LAUNCH_JOIN"] == "1" && env["FASTERMP_NO_ANALYTICS"] == nil && read("Online/mods-data/sixm/launch-join.txt") == "a.b:1 \(print64) story\n" && read("Online/mods-data/sixm/start-mode.txt") == "story", "the join is wrong")
        check(read("Online/" + user + "SARC0001~1/v1/manifest") == "story", "no story for a story server")
        write("Online/" + user + "SARC0001~1/v1/manifest", "online"); _ = try online.prepare(OnlineTarget(address: "a.b:1", fingerprint: print64, mode: .story), saves: saves, statistics: true)
        check(read("Online/" + user + "SARC0001~1/v1/manifest") == "online" && read("Saves/" + user + "SARC0001~1/v1/manifest") == "story", "a save was written over")
        check(fails { _ = try online.prepare(OnlineTarget(address: "a b:1", fingerprint: print64), saves: nil, statistics: false) }, "a bad address was taken")

        // A release: signed, and the program inside is the signed one.
        let signer = Curve25519.Signing.PrivateKey(), key = signer.publicKey.rawRepresentation.map { String(format: "%02x", $0) }.joined()
        write("Z/sixm.dll", "program"); write("Z/README.txt", "r"); write("Z/sixm_host.dll", "host"); write("Z/evil.asi", "x")
        let zip = work.appendingPathComponent("z.zip"), p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/bin/ditto"); p.arguments = ["-c", "-k", work.appendingPathComponent("Z").path, zip.path]; try p.run(); p.waitUntilExit()
        let manifest = Data("{\"build\":7,\"sha256\":\"\(sha(Data("program".utf8)))\"}".utf8), signature = try signer.signature(for: manifest).map { String(format: "%02x", $0) }.joined()
        let release = try Online.release(manifest, signature: signature + "\n", key: key)
        check(fails { _ = try Online.release(manifest + Data(" ".utf8), signature: signature, key: key) } && fails { _ = try Online.release(manifest, signature: signature) } && fails { _ = try Online.release(manifest, signature: "", key: key) }, "a bad signature was taken")
        check(fails { try online.install(zip: Data(contentsOf: zip), .init(build: 8, sha256: print64)) } && !online.installed, "another program was installed")
        try online.install(zip: Data(contentsOf: zip), release); try online.install(zip: Data(contentsOf: zip), release)
        let there = try files.contentsOfDirectory(atPath: online.mod.path).sorted()
        check(online.installed && online.build == 7 && there == ["README.txt", "build.txt", "sixm.dll"], "not installed well")
        // A real release given by its three files: update.json, update.sig and the ZIP.
        let real = CommandLine.arguments.dropFirst().map { URL(fileURLWithPath: $0) }
        if real.count == 3 { let r = try Online.release(Data(contentsOf: real[0]), signature: String(contentsOf: real[1], encoding: .utf8)); try online.install(zip: Data(contentsOf: real[2]), r); print("FasterMP \(online.build ?? 0) installed well") }
        print("Online passed")
    }
}
