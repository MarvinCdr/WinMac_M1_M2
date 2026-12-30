// WinMac_M1_M2, a fork of WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import SwiftUI

private let ember = Color(red: 1, green: 0.55, blue: 0.24)
private let violet = Color(red: 0.55, green: 0.36, blue: 0.98)

/// What has to be on the Mac before anything can be built. Looked at away from the main thread.
private struct Needs: Sendable {
    var rosetta = false, tools = false, brew = false, toolkit = false, converter = false, metal = false

    static func look() -> Needs {
        func runs(_ command: String, _ arguments: [String]) -> Bool {
            let p = Process()
            p.executableURL = URL(fileURLWithPath: command)
            p.arguments = arguments
            p.standardOutput = FileHandle.nullDevice
            p.standardError = FileHandle.nullDevice
            guard (try? p.run()) != nil else { return false }
            p.waitUntilExit()
            return p.terminationStatus == 0
        }
        let files = FileManager.default
        let downloads = (try? files.contentsOfDirectory(atPath: NSHomeDirectory() + "/Downloads")) ?? []
        let tools = runs("/usr/bin/xcode-select", ["-p"])
        return Needs(rosetta: runs("/usr/bin/arch", ["-x86_64", "/usr/bin/true"]), tools: tools,
                     brew: ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"].contains { files.isExecutableFile(atPath: $0) },
                     toolkit: files.fileExists(atPath: root.appendingPathComponent("target/wine-cx/lib/external/D3DMetal.framework").path)
                        || downloads.contains { $0.hasPrefix("Game_Porting_Toolkit") && $0.hasSuffix(".dmg") },
                     converter: files.fileExists(atPath: Settings.arm64MscLib.path),
                     // Without the tools this would only offer to install them.
                     metal: tools && runs("/usr/bin/xcrun", ["metal", "--version"]))
    }
}

/// One of this fork's improvements: switches that are chosen together. `stays` are left on when it is turned off.
private struct Boost: Identifiable {
    let id: String, icon: String, text: String
    let keys: [String: String]
    var stays: Set<String> = []

    static let all = [
        Boost(id: "Faster meshes", icon: "square.stack.3d.up", text: "M1 and M2 have no mesh hardware. This does that work another way: about 11 ms less a frame on an M2 Pro. Tried with ray tracing on; not measured on M1. The next start prepares some shaders again.",
              keys: ["WINMAC_METAL_MESH_PULL": "all", "WINMAC_METAL_MESH_PULL_MORE": "clip,linked", "WINMAC_METAL_PULL_ONE_ENC": "1",
                     "WINMAC_METAL_PULL_LEAN": "reads", "WINMAC_METAL_NULL_GUARD": "1"], stays: ["WINMAC_METAL_NULL_GUARD"]),
        Boost(id: "Right light indoors", icon: "lightbulb", text: "With hardware rays, rooms keep their own light instead of the sky’s blue. It costs some speed, because the rays then really meet the world. Without rays it does nothing.",
              keys: ["WINMAC_MTL4_RT_M3": "2", "WINMAC_MTL4_RT_M3_LEAN": "1", "WINMAC_MTL4_RT_M3_SPLIT": "1", "WINMAC_METAL_RT_FAST_BUILD": "1"]),
        Boost(id: "Controls first", icon: "gamecontroller", text: "Keyboard, mouse and controller are answered ahead of the game’s own work. For controls that lag or stay held while the processor is at 100 %.",
              keys: ["WINMAC_INPUT_PRIORITY": "1"]),
        Boost(id: "Freeze guard", icon: "snowflake", text: "A frame goes to the screen only once it is drawn. For a picture that stops about 4 seconds at a time.",
              keys: ["WINMAC_MTL4_PRESENT_WHEN_DONE": "1"]),
        Boost(id: "Lighter shaders", icon: "scissors", text: "Leaves less work in the game’s shaders, meant to keep the picture. New: not measured in play yet. The next start prepares the shaders again, which takes some minutes.",
              keys: ["WINMAC_LIGHT_SHADERS": "1"]),
    ]
}

/// The page of this fork: what the Mac needs, the parts to install and the improvements to turn on.
struct M1M2Page: View {
    @ObservedObject var s: Session
    @ObservedObject var updater: Updater
    let open: (Page) -> Void
    /// Opens Settings at an option.
    let show: (String) -> Void
    @State private var needs: Needs?
    /// The part to install after a yes: "" is all that is missing.
    @State private var asked: String?

    private let major = ProcessInfo.processInfo.operatingSystemVersion.majorVersion
    private let columns = [GridItem(.adaptive(minimum: 300), spacing: 14, alignment: .top)]

    /// The original's ready-built engine leaves out this fork, so it counts as missing.
    private var base: Bool { s.engineReady && s.engine == nil }
    private var arm64: Bool { s.arm64Installed || major < 27 }
    private var fsr: Bool { s.fsrInstalled || major < 26 }
    private var ready: Bool { base && arm64 && fsr }
    private var gameProblem: String? { s.settings.exe.isEmpty ? "None selected" : s.settings.problem(root: root) }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            banner
            title("Parts", "Built on this Mac from this folder. What is there is never built twice.")
            LazyVGrid(columns: columns, spacing: 14) {
                part("WinMac M1-M2", "shippingbox", base, s.engine != nil ? "The original WinMac’s engine is here. This puts it aside and builds this fork’s." : "The engine with this fork’s changes. About an hour and 15 GB the first time.", "base")
                part("Native ARM64 Wine", "bolt", s.arm64Installed, major < 27 ? "Needs macOS 27. On this Mac WinMac plays with Rosetta 2." : "Runs without Rosetta 2. About 20 minutes and 20 GB. It needs Apple’s Metal Shader Converter.", major < 27 ? nil : "arm64")
                part("FSR 4", "sparkles", s.fsrInstalled, major < 26 ? "Needs macOS 26. MetalFX upscales on this Mac." : "The sharper upscaler. A 31 MB download, then about a minute.", major < 26 ? nil : "fsr")
            }
            title("Your game", "WinMac has no game files. Choose your own copy, in a folder outside this one.")
            game
            title("Improvements", "Used the next time you play.")
            LazyVGrid(columns: columns, spacing: 14) { ForEach(Boost.all) { boost($0) }; memory }
            title("Settings for M1 and M2", "The second row of tabs in Settings. Each option says which chip and how much memory it is for.")
            LazyVGrid(columns: columns, spacing: 14) { ForEach(SettingsTab.ours) { link($0) } }
            title("What this Mac needs first", "Set up this Mac gets these too: it installs what it can, opens Apple’s page for the rest and waits until it is there.")
            required
        }
        // While something installs, what this Mac has changes by itself.
        .task(id: s.forking) { repeat { await look(); try? await Task.sleep(for: .seconds(5)) } while s.forking != nil && !Task.isCancelled }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in Task { await look() } }
        .alert("Install on this Mac?", isPresented: Binding(get: { asked != nil }, set: { if !$0 { asked = nil } })) {
            Button("Cancel", role: .cancel) {}
            Button("Install") { [asked] in if let asked, !asked.isEmpty { s.fork("install", part: asked); open(.log) } else { s.fork("auto") } }
        } message: {
            Text((asked == "" ? "WinMac looks at what this Mac lacks, gets the newest version and builds only what is missing or changed. " : "What is there already is skipped. ")
                + "If Apple’s Rosetta 2 is missing it is installed, which accepts Apple’s license for it. For the rest Apple’s pages and installers open, and Terminal may ask for this Mac’s password; WinMac goes on by itself once they are done. Your settings, saves and game stay. Keep WinMac open.")
        }
    }

    /// The step that fork.sh says it is at.
    private var step: String? { s.output.components(separatedBy: "\n").last { $0.hasPrefix("==> ") }.map { let t = $0.dropFirst(4); return t.prefix(1).uppercased() + t.dropFirst() + "." } }

    private func look() async { needs = await Task.detached { Needs.look() }.value }

    // MARK: Parts of the page

    private var banner: some View {
        HStack(spacing: 20) {
            Image(systemName: "cpu").font(.system(size: 46, weight: .light)).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 5) {
                Text("WinMac M1-M2").font(.system(size: 28, weight: .bold))
                Text(s.forking != nil ? step ?? "Working. Log shows how far it is." : updater.available ? "A newer version is out. Only what changed is built again." : ready ? gameProblem == nil ? "Everything is ready on this \(MacHardware.chipName)." : "Everything is installed. Choose your game." : "Some parts are not installed on this \(MacHardware.chipName) yet.").font(.title3)
                HStack(spacing: 10) {
                    if s.settingUp { pill("View the log") { open(.log) } }
                    else if !ready || updater.available { pill(ready ? "Update what changed" : "Set up this Mac") { asked = "" }.disabled(s.running || s.profile.isolated) }
                    if base && !s.running { if gameProblem == nil { pill("Go to Play") { open(.play) } } else { pill("Choose your game") { s.choose("exe") } } }
                    if ready && !updater.available { pill(updater.checking ? "Checking…" : "Look for updates") { updater.check(manual: true) }.disabled(s.running || updater.checking || s.profile.isolated) }
                    Link("WinMac_M1_M2 on GitHub ↗", destination: URL(string: "https://github.com/MarvinCdr/WinMac_M1_M2")!).underline().padding(.leading, 6)
                }.padding(.top, 8)
            }
            Spacer(minLength: 0)
        }
        .foregroundStyle(.white).tint(.white).padding(26).frame(maxWidth: .infinity, alignment: .leading)
        .background(LinearGradient(colors: [Color(red: 0.28, green: 0.14, blue: 0.55), Color(red: 0.62, green: 0.2, blue: 0.36), Color(red: 0.72, green: 0.32, blue: 0.1)], startPoint: .topLeading, endPoint: .bottomTrailing),
                    in: RoundedRectangle(cornerRadius: 20))
    }

    private func pill(_ name: String, _ run: @escaping () -> Void) -> some View {
        Button(action: run) {
            Text(name).font(.headline).foregroundStyle(Color(red: 0.24, green: 0.1, blue: 0.3)).padding(.horizontal, 18).frame(height: 34).background(.white, in: Capsule())
        }.buttonStyle(.plain)
    }

    private func title(_ text: String, _ note: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Heading(text)
            Text(note).font(.callout).foregroundStyle(.secondary).wraps()
        }
    }

    private func tile<Content: View>(_ name: String, _ icon: String, on: Bool, text: String, @ViewBuilder _ action: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 10) {
                Image(systemName: icon).font(.system(size: 17, weight: .semibold)).foregroundStyle(.white).frame(width: 34, height: 34)
                    .background(LinearGradient(colors: on ? [violet, ember] : [.gray.opacity(0.7), .gray.opacity(0.5)], startPoint: .topLeading, endPoint: .bottomTrailing), in: RoundedRectangle(cornerRadius: 9))
                    .accessibilityHidden(true)
                Text(name).font(.headline)
                Spacer(minLength: 4)
                action()
            }
            Text(text).font(.callout).foregroundStyle(.secondary).wraps()
        }
        .padding(16).frame(maxWidth: .infinity, minHeight: 152, alignment: .topLeading)
        .background(Color.primary.opacity(0.045), in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(on ? AnyShapeStyle(ember.opacity(0.55)) : AnyShapeStyle(.separator)))
    }

    private func part(_ name: String, _ icon: String, _ there: Bool, _ text: String, _ id: String?) -> some View {
        tile(name, icon, on: there, text: text) {
            if there { Tag("Installed", color: ember) }
            else if let id { Button("Install") { asked = id }.disabled(s.running) }
            else { Tag("Not for this Mac") }
        }
    }

    private var game: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 12) {
                Image(systemName: gameProblem == nil ? "checkmark.seal.fill" : "circle.dashed").foregroundStyle(gameProblem == nil ? AnyShapeStyle(ember) : AnyShapeStyle(.secondary))
                    .accessibilityLabel(gameProblem == nil ? "Ready" : "Missing")
                VStack(alignment: .leading, spacing: 3) {
                    Text("Game executable")
                    Text(s.settings.exe.isEmpty ? "None selected" : s.settings.exe).font(.callout).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle).help(s.settings.exe)
                    if let gameProblem, !s.settings.exe.isEmpty { Text(gameProblem).font(.callout).foregroundStyle(warning).wraps() }
                }
                Spacer(minLength: 8)
                Button("Choose…") { s.choose("exe") }.disabled(s.running)
            }
            if s.arm64Installed {
                Divider()
                Toggle(isOn: Binding(get: { s.settings.wineArm64 }, set: { s.settings.values[wineRuntime.id] = $0 ? s.arm64CrossArch ? "arm64-crossarch" : "arm64-fex" : nil })) {
                    Text("Play with native ARM64 Wine")
                    Text("Without Rosetta 2. It prepares its own shaders at the first start.").foregroundStyle(.secondary)
                }.toggleStyle(.switch).tint(ember).disabled(s.running)
            }
        }
        .padding(16).frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.primary.opacity(0.045), in: RoundedRectangle(cornerRadius: 16))
    }

    private func link(_ tab: SettingsTab) -> some View {
        Button { if let first = tab.options.first { show(first.id) } } label: {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(tab.rawValue).font(.headline)
                    Text(tab.about).font(.callout).foregroundStyle(.secondary).multilineTextAlignment(.leading).wraps()
                }
                Spacer(minLength: 4)
                Image(systemName: "chevron.right").foregroundStyle(.secondary).accessibilityHidden(true)
            }
            .padding(16).frame(maxWidth: .infinity, minHeight: 84, alignment: .leading).contentShape(Rectangle())
            .background(Color.primary.opacity(0.045), in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(.separator))
        }.buttonStyle(.plain)
    }

    private func boost(_ b: Boost) -> some View {
        let on = b.keys.allSatisfy { s.settings.chosen($0.key) == $0.value }
        return tile(b.id, b.icon, on: on, text: b.text) {
            Toggle(b.id, isOn: Binding(get: { on }, set: { now in
                for (key, value) in b.keys where now || !b.stays.contains(key) { s.settings.choose(key, now ? value : nil) }
            })).toggleStyle(.switch).labelsHidden().tint(ember).disabled(s.running)
        }
    }

    /// One choice that tools/macos/memory-saver.sh turns into several switches.
    private var memory: some View {
        let key = "WINMAC_MEMORY_SAVER", now = s.settings.chosen(key) ?? "0"
        return tile("Memory saver", "memorychip", on: now != "0", text: "For 16 GB. Balanced: large textures are a step smaller, unused ones are let go. Most FPS: smaller still, and fewer people and cars, seen less far. No rays saves the most on top. New: not measured in play yet.") {
            Picker("Memory saver", selection: Binding(get: { now }, set: { s.settings.choose(key, $0 == "0" ? nil : $0) })) {
                Text("Off").tag("0")
                Text("Balanced").tag("balanced")
                Text("Most FPS").tag("fps")
            }.labelsHidden().fixedSize().disabled(s.running)
        }
    }

    @ViewBuilder private var required: some View {
        VStack(alignment: .leading, spacing: 12) {
            if let needs {
                need("Rosetta 2", needs.rosetta, command: "softwareupdate --install-rosetta")
                need("Apple’s command line tools", needs.tools, command: "xcode-select --install")
                need("Homebrew", needs.brew, link: "https://brew.sh")
                need("Game Porting Toolkit 4 (leave the .dmg in Downloads)", needs.toolkit, link: "https://developer.apple.com/games/game-porting-toolkit/")
                if major >= 27 { need("Metal Shader Converter, for native ARM64 Wine", needs.converter || s.arm64Installed, link: "https://developer.apple.com/metal/shader-converter/") }
                if major >= 26 { need("Metal toolchain, for FSR 4 (with Xcode)", needs.metal || s.fsrInstalled, command: "xcodebuild -downloadComponent MetalToolchain") }
            } else { ProgressView("Checking this Mac…").controlSize(.small) }
        }
        .padding(16).frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.primary.opacity(0.045), in: RoundedRectangle(cornerRadius: 16))
    }

    private func need(_ name: String, _ there: Bool, command: String? = nil, link: String? = nil) -> some View {
        HStack(spacing: 12) {
            Image(systemName: there ? "checkmark.seal.fill" : "circle.dashed").foregroundStyle(there ? AnyShapeStyle(ember) : AnyShapeStyle(.secondary))
                .accessibilityLabel(there ? "There" : "Missing")
            Text(name)
            Spacer(minLength: 8)
            if !there {
                if let command { CopyLine(command) }
                if let link { Link("Get it ↗", destination: URL(string: link)!) }
            }
        }
    }
}
