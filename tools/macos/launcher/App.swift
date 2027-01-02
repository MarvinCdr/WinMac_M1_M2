// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import SwiftUI

@main
struct WinMacApp: App {
    @StateObject private var session = Session()
    @StateObject private var updater = Updater()
    var body: some Scene {
        Window("WinMac", id: "main") {
            Launcher(s: session, updater: updater)
                .onAppear { if !session.profile.isolated { updater.check() } }
                .frame(minWidth: 1000, minHeight: 640)
                .tint(mint)
                .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in session.readF10() }
                .onReceive(NotificationCenter.default.publisher(for: NSApplication.willTerminateNotification)) { _ in session.cleanUp() }
        }
        .defaultSize(width: 1280, height: 820)
        .windowResizability(.contentMinSize)
        .commands {
            SidebarCommands()
            CommandGroup(after: .appInfo) {
                Button(updater.checking ? "Checking for Updates…" : "Check for Updates…") {
                    updater.check(manual: true)
                    NSApp.windows.first { $0.title == "WinMac" }?.makeKeyAndOrderFront(nil)
                }.disabled(updater.checking || session.running)
            }
        }
    }
}

enum Page: String, CaseIterable, Identifiable {
    case play = "Play", tune = "Tuning guide", settings = "Settings", controls = "Controls", configs = "Configs", benchmarks = "Benchmarks"
    case setup = "Setup", switches = "All switches", log = "Log", help = "Help"
    case m1m2 = "M1-M2", presets = "Configs M1-M2", mods = "Mods", online = "Online"
    var id: String { rawValue }
    static let main: [Page] = [.play, .tune, .settings, .controls, .configs, .benchmarks]
    static let tools: [Page] = [.setup, .switches, .log, .help]
    var icon: String {
        switch self {
        case .play: "play.fill"
        case .tune: "dial.medium"
        case .settings: "slider.horizontal.3"
        case .controls: "gamecontroller"
        case .configs: "square.grid.2x2"
        case .benchmarks: "gauge.with.dots.needle.50percent"
        case .setup: "arrow.down.circle"
        case .switches: "switch.2"
        case .log: "text.alignleft"
        case .help: "questionmark.circle"
        case .m1m2: "cpu"
        case .presets: "square.stack.3d.up"
        case .mods: "puzzlepiece.extension"
        case .online: "globe"
        }
    }
    var subtitle: String {
        switch self {
        case .tune: "A few settings that matter most, in the order to try them"
        case .settings: "Saved as you change them. Used the next time you play."
        case .configs: "Settings that players share"
        case .switches: "For testing and fine tuning. Most players only need Settings."
        default: ""
        }
    }
}

struct Launcher: View {
    @ObservedObject var s: Session
    @ObservedObject var updater: Updater
    @State private var page: Page? = .play
    @State private var option: String?
    @State private var reset = false
    @State private var copied = false
    @State private var firstVisit = true

    var body: some View {
        NavigationSplitView {
            sidebar.navigationSplitViewColumnWidth(min: 200, ideal: 218, max: 280)
        } detail: {
            detail
                .safeAreaInset(edge: .top, spacing: 0) { update }
                .navigationTitle((page ?? .play).rawValue)
                .navigationSubtitle((page ?? .play).subtitle)
                .toolbar {
                    if [.play, .tune, .settings, .controls, .switches].contains(page) {
                        ToolbarItem {
                            Button("Reset all") { reset = true }.help("Put every launch option back to its default")
                        }
                    }
                }
        }
        .onAppear {
            if firstVisit && s.needsSetup { page = .m1m2 }
            firstVisit = false
        }
        .alert("Update WinMac_M1_M2?", isPresented: Binding(get: { updater.offer != nil }, set: { if !$0 { updater.offer = nil } })) {
            Button("Cancel", role: .cancel) {}
            Button("Update") { s.fork("update"); page = .log }
        } message: { Text((updater.offer ?? "") + " Keep WinMac open.") }
        .alert("WinMac", isPresented: Binding(get: { s.updated != nil }, set: { if !$0 { s.updated = nil } })) {
            Button("Reopen WinMac") { reopen() }
        } message: { Text(s.updated ?? "") }
        .alert("WinMac Updates", isPresented: Binding(get: { updater.notice != nil }, set: { if !$0 { updater.notice = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(updater.notice ?? "") }
        .alert("WinMac", isPresented: Binding(get: { s.error != nil }, set: { if !$0 { s.error = nil } })) {
            Button("View log") { page = .log }
            Button("OK", role: .cancel) {}
        } message: { Text(s.error ?? "") }
        .alert("Reset all launch options?", isPresented: $reset) {
            Button("Cancel", role: .cancel) {}
            Button("Reset", role: .destructive) { s.settings = s.profile.reset(s.settings) }
        } message: { Text("Settings, Controls and All switches go back to their defaults. Your game, its folder and your F10 choices stay.") }
    }

    // MARK: Sidebar

    private var sidebar: some View {
        List(selection: $page) {
            Section { ForEach(Page.main, id: \.self) { item($0) } }
            Section("This Mac") { ForEach(Page.tools, id: \.self) { item($0) } }
            Section("WinMac") {
                link("Community", "person.2", "https://fluxer.gg/z1ZmC3sG")
                Link(destination: URL(string: "https://buymeacoffee.com/sahib453")!) {
                    Label { Text("Support") } icon: { Image(systemName: "heart.fill").foregroundStyle(heartRed) }
                }.buttonStyle(.plain).help("Opens Buy Me a Coffee in your browser")
            }
            Section {
                ForEach([Page.mods, .online], id: \.self) { item($0) }
            } header: {
                VStack(alignment: .leading, spacing: 10) {
                    Divider()
                    Text("Mods and online")
                }
            }
            Section {
                // A row outside a ForEach did not open its page when clicked.
                ForEach([Page.m1m2, .presets], id: \.self) { item($0) }
                action("Update M1-M2", "arrow.triangle.2.circlepath", "Gets the newest WinMac_M1_M2 and builds it. With nothing new it changes nothing.") { updater.check(manual: true) }
                    .badge(updater.checking ? Text("Checking") : updater.available ? Text("New") : nil)
            } header: {
                VStack(alignment: .leading, spacing: 10) {
                    Divider()
                    Text("WinMac M1-M2")
                }
            }
        }
        .listStyle(.sidebar)
        .safeAreaInset(edge: .bottom) { mac }
    }

    private func item(_ page: Page) -> some View {
        Label(page.rawValue, systemImage: page.icon)
            .badge(page == .m1m2 && s.needsSetup ? Text("!") : page == .log && s.running ? Text(s.settingUp ? "Setup" : s.benchmarking ? "Benchmark" : "Playing") : nil)
            .tag(page as Page?)
    }

    private func link(_ name: String, _ icon: String, _ address: String) -> some View {
        Link(destination: URL(string: address)!) { Label(name, systemImage: icon) }.buttonStyle(.plain)
    }

    /// A button in the sidebar. The game or a setup that runs has to end first.
    private func action(_ name: String, _ icon: String, _ help: String, _ run: @escaping () -> Void) -> some View {
        let busy = s.running || updater.checking || s.profile.isolated
        return Button(action: run) { Label(name, systemImage: icon).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle()) }
            .buttonStyle(.plain).disabled(busy).help(s.running ? "Quit the game, or wait for the setup that runs." : help)
    }

    private func reopen() {
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.createsNewApplicationInstance = true
        NSWorkspace.shared.openApplication(at: Bundle.main.bundleURL, configuration: configuration) { _, error in
            if error == nil { DispatchQueue.main.async { NSApp.terminate(nil) } }
        }
    }

    private var mac: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("\(MacHardware.chipName.isEmpty ? "This Mac" : MacHardware.chipName), \(MacHardware.ramGB) GB").font(.callout.weight(.semibold))
            Text(MacHardware.kind.isEmpty ? "macOS \(MacHardware.macOS)" : "\(MacHardware.kind), macOS \(MacHardware.macOS)")
            HStack {
                Text(s.status)
                Spacer()
                if let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String { Text("v" + version) }
            }
        }
        .font(.caption).foregroundStyle(.secondary).lineLimit(1)
        .padding(12).frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.primary.opacity(0.05), in: RoundedRectangle(cornerRadius: 10))
        .padding(10)
    }

    // MARK: Pages

    @ViewBuilder private var detail: some View {
        switch page ?? .play {
        case .play: PlayPage(s: s) { page = $0 }
        case .tune: TunePage(s: s) { page = $0 }
        case .settings: SettingsPage(s: s, open: { page = $0 }, selection: $option)
        case .controls:
            PageBody {
                if s.profile.isolated { Label("Separate profile", systemImage: "person.crop.circle").foregroundStyle(mint) }
                F10Note(s: s, wins: s.f10Wins().filter { ConfigMapping.personal.contains($0.id) })
                Controls(settings: s.settings)
                Panel(spacing: 0) {
                    let shown = inputOptions.filter { opt in s.settings.active.contains { $0.id == opt.id } }
                    ForEach(shown) { opt in
                        if opt.id != shown.first?.id { Divider() }
                        OptionRow(s: s, option: opt).padding(.horizontal, -16)
                        if opt.id == "WINMAC_KEYMAP" {
                            Divider()
                            DualSenseControls(settings: $s.settings, seed: s.profile.seed).padding(.vertical, 10)
                        }
                    }
                }
            }
        case .configs: ConfigsPage(s: s)
        case .benchmarks: BenchmarksPage(s: s) { page = $0 }
        case .setup: PageBody { system }
        case .switches:
            SwitchesPage(s: s) { key in
                if SettingsTab.holding(key) != nil { option = key; page = .settings } else { page = .controls }
            }
        case .log: PageBody { session }
        case .help: PageBody { help }
        case .mods: PageBody { ModsPage(s: s) }
        case .online: PageBody { OnlinePage(s: s) }
        case .presets: PageBody { PresetsPage(s: s) }
        case .m1m2: PageBody { M1M2Page(s: s, updater: updater, open: { page = $0 }, show: { option = $0; page = .settings }) }
        }
    }

    @ViewBuilder private var update: some View {
        if updater.available && !s.running {
            HStack(spacing: 12) {
                Text("A newer WinMac_M1_M2 is available.").bold()
                Spacer()
                Link("What is new", destination: URL(string: "https://github.com/MarvinCdr/WinMac_M1_M2")!)
                Button("Later") { updater.available = false }
                Button("Update") { updater.check(manual: true) }.disabled(updater.checking)
            }.padding(.horizontal, 20).padding(.vertical, 10).background(mint.opacity(0.15)).background(.bar)
        }
        if let tag = updater.official {
            HStack(alignment: .top, spacing: 12) {
                Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(warning)
                VStack(alignment: .leading, spacing: 2) {
                    Text("The official WinMac \(tag) is out. Do not install it over this folder.").bold()
                    Text("It would remove the M1-M2 changes, features and improvements. Wait for it in WinMac_M1_M2, and get it with Update M1-M2.").lineLimit(2)
                }
                Spacer()
                Link("What is new", destination: URL(string: "https://github.com/sahib453/WinMac/releases/tag/\(tag)")!)
                Button("OK") { updater.dismissOfficial() }
            }.padding(.horizontal, 20).padding(.vertical, 10).background(warning.opacity(0.14)).background(.bar)
        }
    }

    func path(_ label: String, _ value: String, _ kind: String) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 4) {
                Text(label).bold()
                Text(value.isEmpty ? "None selected" : value).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle).help(value)
            }
            Spacer()
            if kind == "toml" && !value.isEmpty { Button("Clear") { s.settings.profile = "" } }
            Button("Choose…") { s.choose(kind) }
        }
    }

    var system: some View {
        Group {
            Panel(spacing: 10) {
                Label { Text("Setup is on the M1-M2 page now").font(.title3.bold()) } icon: { Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(warning) }
                Text("Use **M1-M2** in the sidebar to set up this Mac, install what is missing and update. The steps below come from the original WinMac: they do not install this fork’s engine. Files and saves are still here.").wraps()
                Button("Open M1-M2") { page = .m1m2 }.buttonStyle(Primary())
            }
            SetupSteps(s: s) { page = $0 }
            // First the one engine that every player needs.
            if !s.needsSetup || s.settings.wineArm64 {
                Heading("Recommended and optional parts")
                SetupGuide(s: s, part: .extras) { page = .log }
            }
            Heading("Files")
            Panel {
                path("Game executable", s.settings.exe, "exe")
                path("Game folder", s.settings.folder, "folder")
                path("Optional title profile", s.settings.profile, "toml")
                Text("Choosing an executable sets the game folder to its parent. For nested executables, choose the game’s root folder separately.").foregroundStyle(.secondary)
            }
            Heading("Saves")
            Panel {
                HStack {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Saves folder").bold()
                        Text(s.savesFolder.path).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle).help(s.savesFolder.path)
                    }
                    Spacer()
                    Button("Show in Finder") {
                        try? fm.createDirectory(at: s.savesFolder, withIntermediateDirectories: true)
                        NSWorkspace.shared.open(s.savesFolder)
                    }
                    if !s.savesDefault { Button("Use default") { s.resetSavesFolder() }.disabled(s.running) }
                    Button("Change…") { s.chooseSavesFolder() }.disabled(s.running)
                }
                Text(s.savesShared
                     ? "Saves, in-game settings and controls, shared by Rosetta 2 and Native ARM64 Wine. Changing the folder copies everything into the new one and leaves the old one as it is; when two copies differ, the newest saves are used and the other copy goes to Backups in the folder."
                     : "WINMAC_DATA_DIR, WINMAC_SAVES_FOLDER=0 or data_dir in winmac.toml keeps saves elsewhere, so this folder is not used.")
                    .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            Heading("Shader cache")
            Panel {
                let legacyCache = s.settings.cacheDir.isEmpty ? s.settings.extra["WINMAC_CACHE_DIR"] : nil
                let display = !s.settings.cacheDir.isEmpty ? s.settings.cacheDir : (legacyCache ?? "Default (Wine prefix)")
                HStack {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Shader cache folder").bold()
                        Text(display)
                            .foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
                            .help(display)
                    }
                    Spacer()
                    if let cacheURL = s.cacheFolderURL {
                        Button("Show in Finder") { NSWorkspace.shared.open(cacheURL) }
                    }
                    if !s.settings.cacheDir.isEmpty || legacyCache != nil {
                        Button("Use default") {
                            s.settings.cacheDir = ""
                            s.settings.extra["WINMAC_CACHE_DIR"] = nil
                        }.disabled(s.running)
                    }
                    Button("Change…") { s.chooseCacheFolder() }.disabled(s.running)
                }
                if let issue = s.settings.cacheProblem(root: root, savesFolder: s.activeSavesFolder) {
                    Label(issue, systemImage: "exclamationmark.triangle").foregroundStyle(warning)
                }
                Text(
                    "Optional. Keep the cache outside the WinMac folder and separate from your saves folder. "
                    + "Stores translated shaders, pipelines and Metal caches; both Rosetta 2 and Native ARM64 Wine can share one folder."
                )
                    .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    var session: some View {
        Group {
            Panel {
                HStack {
                    Text(s.status).font(.title3.bold())
                    Spacer()
                    if let log = s.log {
                        Button("Show log in Finder") { NSWorkspace.shared.activateFileViewerSelecting([log]) }
                    }
                }
                Text(s.settingUp ? "Keep WinMac open during setup. When setup completes, return to Play and choose your game." : "Quit from the game menu or close its window. The latest output appears below.").foregroundStyle(.secondary)
                Text(s.output.isEmpty ? "Waiting for output…" : String(s.output.suffix(1600)))
                    .font(.system(.caption, design: .monospaced)).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
            }
            if s.profile.isolated {
                Panel { Text("Separate launch profile. Use Play here to keep the wrapper’s Wine environment and permissions.") }
            } else {
                Heading("Next launch from the WinMac folder")
                Panel {
                    let cacheIssue = s.settings.cacheProblem(root: root, savesFolder: s.activeSavesFolder)
                    Text(s.settings.command).font(.system(.callout, design: .monospaced)).textSelection(.enabled)
                    if let cacheIssue {
                        Label(cacheIssue, systemImage: "exclamationmark.triangle").foregroundStyle(warning)
                    }
                    Button(copied ? "Copied" : "Copy command") {
                        NSPasteboard.general.clearContents()
                        NSPasteboard.general.setString(s.settings.command, forType: .string)
                        copied = true
                        DispatchQueue.main.asyncAfter(deadline: .now() + 2) { copied = false }
                    }.disabled(s.settings.exe.isEmpty || cacheIssue != nil)
                }
            }
        }
    }

    func openFile(_ name: String) {
        NSWorkspace.shared.open(root.appendingPathComponent(name))
    }

    var help: some View {
        Group {
            Heading("The first start")
            Panel { Text(shaderAdvice).lineSpacing(3).wraps() }
            Heading("When something is wrong")
            Panel {
                Text("**The window stays black.** Look at M1-M2 for missing parts, then turn off Retina resolution under Settings → Picture.").wraps()
                Text("**The game stops.** Turn on “Keep a log of each session” under Settings → While you play, and play again. The log says more.").wraps()
                Text("**It runs slowly.** Open the tuning guide: it lists what to change first.").wraps()
                HStack {
                    Button("Open the tuning guide") { page = .tune }
                    Button("Mac guide") { openFile("docs/macos.md") }
                    Button("All about tuning") { openFile("docs/tuning.md") }
                    Button("Open the log") { page = .log }
                }
            }
            Heading("Community")
            Panel {
                Text("Ask questions, share results and follow development with other players on the WinMac community server on Fluxer.").wraps()
                Link("Join the community on Fluxer", destination: URL(string: "https://fluxer.gg/z1ZmC3sG")!)
            }
        }
    }
}
