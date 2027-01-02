// WinMac_M1_M2, a fork of WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import SwiftUI

/// Online play with FasterMP: the setup, the public servers, and a server by its address.
struct OnlinePage: View {
    @ObservedObject var s: Session
    @AppStorage("onlineStatistics") private var statistics = false
    @State private var name = ""
    @State private var renaming = false
    @State private var installed = false
    @State private var build: Int?
    @State private var newer: Online.Release?
    @State private var working: String?
    @State private var note: String?
    @State private var servers: [OnlineServer] = []
    @State private var loading = false
    @State private var search = ""
    @State private var mode = OnlineServer.Mode.any
    @State private var hideFull = false
    @State private var address = ""
    @State private var fingerprint = ""
    @State private var joining: OnlineServer?

    private let online = Online(folder: Online.standard)
    private var ready: Bool { installed && online.name != nil && !renaming }
    private var shown: [OnlineServer] {
        let all = servers.filter { $0.matches(search) && (mode == .any || $0.mode == mode) && !(hideFull && $0.full) }
        // Servers for another build of FasterMP turn the player away: they come last.
        return all.filter { $0.wants(insteadOf: build) == nil } + all.filter { $0.wants(insteadOf: build) != nil }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            if ready { player } else { setup }
            if let note { Label(note, systemImage: "info.circle").font(.callout).wraps() }
            if ready {
                Heading("Servers")
                list
                Heading("By address")
                direct
            }
            Heading("Good to know")
            Panel(spacing: 10) {
                Fact("Who runs it", "FasterMP and its servers belong to other people, not to WinMac. Experimental here: tell us what does not work.")
                Fact("Your address", "A server you join sees your IP address and your name, as with any online game.")
                Fact("Scripts", "Servers send scripts and pages that run in the game while you play. Join servers you trust.")
                Fact("Saves", "Online play has its own saves and settings. Your story saves are never changed; the first story server starts with a copy.")
                Fact("Mods", "Online starts with FasterMP alone, not with your mods: a server may ban players for mods.")
                Fact("Keys", "F8 servers, F9 console, T chat, ` player list. Hold Esc for a second to get the controls back from a page.")
            }
        }
        .onAppear { look(); if ready { Task { await load(); await check() } } }
        .alert("Join \(joining?.title ?? "this server")?", isPresented: Binding(get: { joining != nil }, set: { if !$0 { joining = nil } }), presenting: joining) { server in
            Button("Cancel", role: .cancel) {}
            Button("Join") { play(OnlineTarget(address: server.join, fingerprint: server.fingerprint, mode: server.mode)) }
        } message: { _ in Text("The game starts and joins. The server sees your IP address and your name, and its scripts run in your game.") }
    }

    // MARK: Setup

    private var setup: some View {
        Panel {
            HStack(spacing: 14) {
                Image(systemName: "globe").font(.system(size: 26)).foregroundStyle(mint).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text("Play online with others").font(.title3.bold())
                    Text("With FasterMP, a free multiplayer mod. WinMac gets it from fastermp.app (about 20 MB) and checks its signature.").foregroundStyle(.secondary).wraps()
                }
            }
            Divider()
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text("Your name in the game")
                TextField("3 to 16 characters", text: $name).textFieldStyle(.roundedBorder).frame(maxWidth: 220).onSubmit(finish)
                Button(installed ? "Save" : "Set up", action: finish).buttonStyle(.borderedProminent).tint(mint)
                    .disabled(working != nil || s.running || Online.problem(name: trimmed) != nil)
                if renaming { Button("Cancel") { renaming = false } }
                if let working { ProgressView().controlSize(.small); Text(working).foregroundStyle(.secondary) }
            }
            if !name.isEmpty, let problem = Online.problem(name: trimmed) { Text(problem).font(.callout).foregroundStyle(warning) }
        }
    }

    private var trimmed: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func finish() {
        guard working == nil, !s.running, Online.problem(name: trimmed) == nil else { return }
        do { try online.save(name: trimmed) } catch { note = error.localizedDescription; return }
        renaming = false
        if installed { look() } else { install(nil) }
    }

    /// Without a release, the newest one.
    private func install(_ release: Online.Release?) {
        guard working == nil, !s.running else { return }
        working = "Getting FasterMP…"
        note = nil
        Task {
            do {
                let wanted: Online.Release
                if let release { wanted = release } else { wanted = try await Online.latest() }
                let online = online
                try await Task.detached { try await online.install(wanted) }.value
                newer = nil
                note = "FasterMP \(wanted.build) is installed."
            } catch { note = error.localizedDescription }
            working = nil
            look()
            if ready && servers.isEmpty { await load() }
        }
    }

    private func look() {
        installed = online.installed
        build = online.build
        if name.isEmpty { name = online.name ?? "" }
    }

    private func check() async {
        guard newer == nil, let latest = try? await Online.latest(), latest.build > (build ?? 0) else { return }
        newer = latest
    }

    // MARK: Ready

    private var player: some View {
        Panel {
            HStack(spacing: 14) {
                Image(systemName: "globe").font(.system(size: 26)).foregroundStyle(mint).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(online.name ?? "").font(.title3.bold())
                    Text(s.running ? "Quit the game before you join a server from here." : "FasterMP \(build.map(String.init) ?? "")").foregroundStyle(.secondary)
                }
                Spacer()
                if let working { ProgressView().controlSize(.small); Text(working).foregroundStyle(.secondary) }
                else if let newer { Button("Update to \(String(newer.build))") { install(newer) }.disabled(s.running).help("Servers often need the newest FasterMP.") }
                Button("Change name") { name = online.name ?? ""; renaming = true }.disabled(s.running)
                Button("Start without a server") { play(nil) }.disabled(s.running || working != nil).help("Choose a server in the game with F8.")
            }
            Divider()
            Toggle("Send FasterMP usage counts", isOn: $statistics).help("FasterMP counts its players unless it is told not to. Off here unless you turn it on.")
        }
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 10) {
                TextField("Search name, language or tag", text: $search).textFieldStyle(.roundedBorder).frame(maxWidth: 280)
                Picker("Mode", selection: $mode) {
                    Text("All").tag(OnlineServer.Mode.any)
                    Text("Free roam").tag(OnlineServer.Mode.free)
                    Text("Story").tag(OnlineServer.Mode.story)
                }.pickerStyle(.segmented).labelsHidden().fixedSize()
                Toggle("Hide full", isOn: $hideFull)
                Spacer()
                if loading { ProgressView().controlSize(.small) } else { Text("\(shown.count) servers").foregroundStyle(.secondary) }
                Button { Task { await load() } } label: { Image(systemName: "arrow.clockwise") }.disabled(loading).help("Refresh").accessibilityLabel("Refresh the servers")
            }
            if shown.isEmpty {
                Text(loading ? "Getting the servers…" : servers.isEmpty ? "No servers to show. Try Refresh." : "No server matches.").foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, minHeight: 90).card()
            } else {
                LazyVStack(spacing: 0) {
                    ForEach(shown) { server in
                        row(server)
                        if server.id != shown.last?.id { Divider() }
                    }
                }.card()
            }
        }
    }

    private func row(_ server: OnlineServer) -> some View {
        HStack(spacing: 14) {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 8) {
                    Text(server.title).bold().lineLimit(1)
                    if server.mode != .any { Tag(server.mode == .story ? "Story" : "Free roam", color: mint) }
                    if let wants = server.wants(insteadOf: build) { Tag("Needs \(wants)", color: warning) }
                    if server.tags.contains("fluxer-required") { Tag("Needs a Fluxer account", color: warning) }
                }
                if !server.description.isEmpty { Text(server.description).font(.callout).foregroundStyle(.secondary).lineLimit(2) }
                if !server.shown.isEmpty { Text(server.shown.prefix(6).joined(separator: " · ")).font(.caption).foregroundStyle(.secondary).lineLimit(1) }
            }
            Spacer(minLength: 8)
            Text("\(server.players) / \(server.maxPlayers)").monospacedDigit().foregroundStyle(server.full ? warning : .primary).accessibilityLabel("\(server.players) of \(server.maxPlayers) players")
            Button(server.full ? "Full" : "Join") { joining = server }
                .disabled(server.full || s.running || working != nil || server.version != Online.version)
                .help(server.version != Online.version ? "This server needs another version of FasterMP." : "")
        }.padding(.horizontal, 16).padding(.vertical, 10)
    }

    private var direct: some View {
        Panel(spacing: 10) {
            HStack(spacing: 10) {
                TextField("Address, such as example.com:30120", text: $address).textFieldStyle(.roundedBorder).frame(maxWidth: 260)
                TextField("Fingerprint (64 characters)", text: $fingerprint).textFieldStyle(.roundedBorder)
                Button("Join") {
                    play(OnlineTarget(address: address.trimmingCharacters(in: .whitespacesAndNewlines), fingerprint: fingerprint.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()))
                }.disabled(address.isEmpty || fingerprint.isEmpty || s.running || working != nil)
            }
            Text("For a private server, or one that is not in the list. Its owner gives you both.").font(.callout).foregroundStyle(.secondary)
        }
    }

    private func load() async {
        guard !loading else { return }
        loading = true
        do { servers = try OnlineServer.list(await Online.fetch(Online.servers)) } catch { note = error.localizedDescription }
        loading = false
    }

    private func play(_ target: OnlineTarget?) {
        do {
            note = nil
            s.start(online: try online.prepare(target, saves: s.savesShared ? s.savesFolder : nil, statistics: statistics))
        } catch { note = error.localizedDescription }
    }
}
