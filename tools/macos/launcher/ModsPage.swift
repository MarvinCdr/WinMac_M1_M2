// WinMac_M1_M2, a fork of WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import SwiftUI
import UniformTypeIdentifiers

/// The mods page: one folder for Rosetta 2 and CrossArch, what is in it, and a switch for each mod.
struct ModsPage: View {
    @ObservedObject var s: Session
    @AppStorage("modsFolder") private var chosen = ""
    @State private var mods: [Mod] = []
    @State private var note: String?
    @State private var dropping = false

    private static let key = "WINMAC_MODS_DIR"
    private var on: Bool { s.settings.chosen(Self.key)?.isEmpty == false }
    private var folder: ModsFolder {
        if let used = s.settings.chosen(Self.key), used.hasPrefix("/") { return ModsFolder(url: URL(fileURLWithPath: used)) }
        return ModsFolder(url: chosen.isEmpty ? ModsFolder.standard : URL(fileURLWithPath: chosen))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Panel {
                HStack(spacing: 14) {
                    Image(systemName: "puzzlepiece.extension.fill").font(.system(size: 26)).foregroundStyle(mint).accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Play with mods").font(.title3.bold())
                        Text(summary).foregroundStyle(.secondary).wraps()
                    }
                    Spacer()
                    Toggle("Play with mods", isOn: Binding(get: { on }, set: { turnAll($0) })).toggleStyle(.switch).labelsHidden().disabled(s.running)
                }
                Divider()
                HStack(spacing: 10) {
                    Button("Add a mod…") { pick() }.disabled(s.running)
                    Button("Open the folder") { open() }
                    Button("Use another folder…") { choose() }.disabled(s.running)
                    Spacer()
                    Text((folder.url.path as NSString).abbreviatingWithTildeInPath).font(.callout).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle).textSelection(.enabled)
                }
            }
            if let note { Label(note, systemImage: "info.circle").font(.callout).wraps() }

            Heading("Your mods")
            if mods.isEmpty {
                Text("None yet. Drop a mod here: a ZIP, an .asi or .dll file, or a folder.").foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, minHeight: 90).card(selected: dropping)
            } else {
                VStack(spacing: 0) {
                    ForEach(mods) { mod in
                        row(mod)
                        if mod.id != mods.last?.id { Divider() }
                    }
                }.card(selected: dropping)
                Text("Drop more mods anywhere on this page. A mod that is off keeps its settings.").font(.callout).foregroundStyle(.secondary)
            }

            Heading("Where mods run")
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 320), spacing: 14, alignment: .top)], spacing: 14) {
                runtime("Rosetta 2", "The mods run as they are.", used: !s.settings.wineArm64)
                runtime("Native ARM64 (CrossArch)", "Experimental. WinMac adds what a mod needs to hook into its ARM64 code; the mod itself is not changed.", used: s.settings.wineArm64)
            }
            Text("Both use this same folder and the same files. Switch between them in Settings → Speed and memory → Wine runtime.").font(.callout).foregroundStyle(.secondary).wraps()

            Heading("How it works")
            Panel(spacing: 10) {
                Fact("ViceHook", "ViceHook.dll is the base that most mods for this game need. Many ZIPs bring it; WinMac keeps the newest.")
                Fact(".asi", "A plugin, such as a menu or trainer. It goes beside ViceHook.dll with the folder of the same name, if it has one.")
                Fact(".dll", "A mod base or a library that a mod brings.")
                Fact("Scripts", "A folder with a main.lua. It goes in “scripts” and needs ViceLua.asi or ViceMenu.asi.")
                Fact("Left out", "dinput8.dll, xinput1_4.dll and the like start mods on a PC. WinMac does that itself. Mods that change the game’s own archives are not handled here.")
                Text("Mods come from other people and run with the same access as the game, so take them from their authors’ pages. Keep a copy of your saves. If the game stops, turn mods off one at a time to find the one.").font(.callout).foregroundStyle(warning).wraps()
            }
        }
        .contentShape(Rectangle())
        .dropDestination(for: URL.self) { urls, _ in
            guard !s.running else { return false }
            add(urls)
            return true
        } isTargeted: { dropping = $0 }
        // Looks again while the page is open, so files put there with Finder show up.
        .task(id: folder.url) { while !Task.isCancelled { await look(); try? await Task.sleep(for: .seconds(3)) } }
    }

    private var summary: String {
        let active = mods.filter { $0.on && $0.kind != .host }.count
        if !on { return mods.isEmpty ? "Off. Add a mod to begin." : "Off. The game starts without mods." }
        return active == 0 ? "On, but no mod is on." : "On. \(active) \(active == 1 ? "mod loads" : "mods load") the next time you play."
    }

    private func row(_ mod: Mod) -> some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 8) {
                    Text(mod.name).bold()
                    Tag(mod.kind.rawValue)
                    if let version = mod.version { Text(version).font(.caption).foregroundStyle(.secondary) }
                    if let last = last(mod) { Tag(last.0, color: last.1 ? mint : warning) }
                }
                if let problem = mod.problem { Label(problem, systemImage: "exclamationmark.triangle").font(.callout).foregroundStyle(warning).wraps() }
            }
            Spacer()
            Button { NSWorkspace.shared.activateFileViewerSelecting([mod.url]) } label: { Image(systemName: "magnifyingglass") }.buttonStyle(.borderless).help("Show in Finder").accessibilityLabel("Show \(mod.name) in Finder")
            Toggle(mod.name, isOn: Binding(get: { mod.on }, set: { now in change { try folder.turn(mod, on: now) } })).toggleStyle(.switch).labelsHidden().disabled(s.running)
        }.padding(.horizontal, 16).padding(.vertical, 11)
    }

    private func runtime(_ name: String, _ text: String, used: Bool) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack { Text(name).font(.headline); if used { Tag("In use", color: mint) } }
            Text(text).font(.callout).foregroundStyle(.secondary).wraps()
        }.padding(16).frame(maxWidth: .infinity, minHeight: 92, alignment: .topLeading).card(selected: used)
    }

    /// What the engine said about this mod in the session that Log shows.
    private func last(_ mod: Mod) -> (String, Bool)? {
        guard let line = s.output.components(separatedBy: "\n").last(where: { $0.hasPrefix("mod  ") && $0.lowercased().hasSuffix("\\" + mod.name.lowercased()) }) else { return nil }
        return line.contains(" failed (") ? ("Did not load", false) : ("Loaded", true)
    }

    // MARK: Actions

    private func look() async {
        let folder = folder
        let now = await Task.detached { folder.mods() }.value
        if now != mods { mods = now }
    }

    private func change(_ work: () throws -> Void) {
        do { try work(); note = nil } catch { note = error.localizedDescription }
        Task { await look() }
    }

    private func turnAll(_ now: Bool) {
        let path = folder.url.path
        if now { try? FileManager.default.createDirectory(at: folder.url, withIntermediateDirectories: true) } else { chosen = path == ModsFolder.standard.path ? "" : path }
        s.settings.choose(Self.key, now ? path : nil)
    }

    private func add(_ urls: [URL]) {
        var added: [String] = [], failed: String?
        for url in urls { do { added += try folder.add(url) } catch { failed = error.localizedDescription } }
        if !added.isEmpty && !on { turnAll(true) }
        note = failed ?? (added.isEmpty ? "That is here already. Nothing was changed." : "Added: \(added.joined(separator: ", ")).")
        Task { await look() }
    }

    private func pick() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.allowsMultipleSelection = true
        panel.message = "Choose a mod: a ZIP, an .asi or .dll file, or a folder."
        if panel.runModal() == .OK { add(panel.urls) }
    }

    private func choose() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        guard panel.runModal() == .OK, let url = panel.url else { return }
        chosen = url.path
        if on { s.settings.choose(Self.key, url.path) }
        Task { await look() }
    }

    private func open() {
        try? FileManager.default.createDirectory(at: folder.url, withIntermediateDirectories: true)
        NSWorkspace.shared.open(folder.url)
    }
}
