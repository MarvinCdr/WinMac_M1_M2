// WinMac_M1_M2, a fork of WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import SwiftUI

private let ember = Color(red: 1, green: 0.55, blue: 0.24)

/// Ready-made configs for each M1 and M2, and the player's own: save, use, copy and paste.
struct PresetsPage: View {
    @ObservedObject var s: Session
    @State private var mac = PresetMac.here ?? PresetMac(chip: "M2 Pro", memory: 32)
    @State private var rays = (PresetMac.here?.memory ?? 32) > 16
    @State private var wide = ScreenShape.wide
    @State private var saved = SavedConfigs().items
    @State private var name = ""
    @State private var renaming: SavedConfig?
    @State private var removing: SavedConfig?
    @State private var said = ""

    private let columns = [GridItem(.adaptive(minimum: 230), spacing: 14, alignment: .top)]
    /// The player's own settings are judged on the Mac they play on.
    private var own: PresetMac { .here ?? mac }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            now
            title("Ready-made", "Balanced for a clear picture at steady speed. Your controls, mods, game and folders stay as they are.")
            pickers
            if !s.settings.wineArm64 {
                Text("You play with Rosetta 2. These frame rates were measured with the native ARM64 engine, and a config does not switch it: do that on the page M1-M2.")
                    .font(.callout).foregroundStyle(warning).wraps()
            }
            LazyVGrid(columns: columns, spacing: 14) {
                ForEach(Preset.Level.allCases, id: \.self) { ready(Preset(level: $0, mac: mac, rays: rays)) }
            }
            Text("Real fps never count frame generation. “Measured” is a fixed route on foot and by car on an M2 Pro with 16 GPU cores and 32 GB. “Estimated” is worked out from it by GPU cores, and nobody has checked it on that Mac. Busy places and fast camera turns go lower.")
                .font(.callout).foregroundStyle(.secondary).wraps()
            title("Saved on this Mac", "Your own, and those that friends send you. They are also in Configs, under My configs.")
            if saved.isEmpty { Text("Nothing saved yet.").foregroundStyle(.secondary) }
            LazyVGrid(columns: columns, spacing: 14) { ForEach(saved) { mine($0) } }
        }
        .alert("Rename", isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } })) {
            TextField("Name", text: $name)
            Button("Cancel", role: .cancel) {}
            Button("Rename") { [renaming, name] in
                guard var c = renaming, !name.isEmpty else { return }
                c.name = name
                change { $0.update(c) }
            }
        }
        .alert("Delete “\(removing?.name ?? "")”?", isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } })) {
            Button("Cancel", role: .cancel) {}
            Button("Delete", role: .destructive) { [removing] in if let removing { change { $0.remove(removing.id) } } }
        }
        .onAppear { saved = SavedConfigs().items }
    }

    // MARK: Parts of the page

    private var now: some View {
        Panel {
            HStack(alignment: .firstTextBaseline) {
                VStack(alignment: .leading, spacing: 3) {
                    Text("You play with").foregroundStyle(.secondary)
                    Text(ConfigTitle.of(ConfigMapping.switches(from: s.settings))).font(.title3.bold()).wraps()
                }
                Spacer(minLength: 12)
                if PresetMac.here != nil { fps(s.settings, own) }
            }
            HStack(spacing: 10) {
                Button("Save these settings") {
                    let count = saved.filter { $0.name.hasPrefix("My settings") }.count
                    change { $0.add(SavedConfig(name: count == 0 ? "My settings" : "My settings \(count + 1)", from: s.settings)) }
                    said = "Saved below. Rename it if you like."
                }.buttonStyle(.borderedProminent).tint(ember)
                Button("Copy to share") { copy("\(own.chip) \(own.memory) GB", s.settings, own) }
                Button("Paste a config") { paste() }.help("Takes the config that a friend copied, or any line of switches")
                if !said.isEmpty { Text(said).font(.callout).foregroundStyle(.secondary).wraps() }
            }
        }
    }

    private var pickers: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 14) { macPickers; lookPickers }
            VStack(alignment: .leading, spacing: 10) { HStack(spacing: 14) { macPickers }; HStack(spacing: 14) { lookPickers } }
        }
    }

    @ViewBuilder private var macPickers: some View {
        Picker("Chip", selection: Binding(get: { mac.chip }, set: { chip in
            mac = PresetMac.here.flatMap { $0.chip == chip ? $0 : nil } ?? PresetMac(chip: chip, memory: mac.memory)
        })) { ForEach(PresetMac.chips, id: \.name) { Text($0.name).tag($0.name) } }.fixedSize()
        Picker("GPU cores", selection: $mac.cores) {
            ForEach(PresetMac.chips.first { $0.name == mac.chip }?.cores ?? [], id: \.self) { Text("\($0)").tag($0) }
        }.fixedSize()
        Picker("Memory", selection: $mac.memory) {
            ForEach(PresetMac.chips.first { $0.name == mac.chip }?.memory ?? [], id: \.self) { Text("\($0) GB").tag($0) }
        }.fixedSize()
    }

    @ViewBuilder private var lookPickers: some View {
        Picker("Ray tracing", selection: $rays) { Text("RT on").tag(true); Text("RT off").tag(false) }.pickerStyle(.segmented).fixedSize()
        Picker("Screen", selection: $wide) { Text("MacBook 16:10").tag(false); Text("Monitor 16:9").tag(true) }.fixedSize()
    }

    private func ready(_ p: Preset) -> some View {
        let switches = p.switches(wide: wide, fsr: s.fsrInstalled), after = ConfigMapping.apply(switches, to: s.settings)
        return card(p.level.rawValue, p.level.about, after, mac, used: after.values == s.settings.values && after.extra == s.settings.extra) {
            use(p.name) { after }
        } more: {
            Button("Copy to share") { copy(p.name, after, mac) }
            Button("Save on this Mac") { change { $0.add(SavedConfig(name: p.name, switches: switches)) }; said = "Saved." }
        } note: { if let text = p.warning { Text(text).font(.callout).foregroundStyle(warning).wraps() } }
    }

    private func mine(_ c: SavedConfig) -> some View {
        let after = c.apply(to: s.settings)
        return card(c.name, c.created.formatted(date: .abbreviated, time: .shortened), after, own, used: after.values == s.settings.values && after.extra == s.settings.extra) {
            use(c.name) { after }
        } more: {
            Button("Copy to share") { copy(c.name, c.settings, own) }
            Button("Rename…") { name = c.name; renaming = c }
            Button("Delete…", role: .destructive) { removing = c }
        } note: { if c.backup { Tag("Your settings before the last change", color: warning) } }
    }

    private func card<More: View, Note: View>(_ name: String, _ about: String, _ settings: Settings, _ mac: PresetMac, used: Bool, run: @escaping () -> Void,
                                              @ViewBuilder more: () -> More, @ViewBuilder note: () -> Note) -> some View {
        let drawn = Self.drawn(settings)
        return VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .top) {
                Text(name).font(.headline).lineLimit(2)
                Spacer(minLength: 4)
                Menu { more() } label: { Image(systemName: "ellipsis.circle") }.menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize().accessibilityLabel("More for \(name)")
            }
            fps(settings, mac)
            Text(about).font(.callout).foregroundStyle(.secondary).wraps()
            Text("\(drawn) · \(settings.fsrMode != nil ? "FSR 4" : "MetalFX") · \(settings.values["RAYS"] == "1" ? "RT on" : "RT off")").font(.callout).wraps()
            note()
            Spacer(minLength: 0)
            Button(used ? "In use" : "Use this", action: run).buttonStyle(.borderedProminent).tint(ember).disabled(used || s.running)
        }
        .padding(16).frame(maxWidth: .infinity, minHeight: 210, alignment: .topLeading)
        .background(Color.primary.opacity(0.045), in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(used ? AnyShapeStyle(ember.opacity(0.7)) : AnyShapeStyle(.separator)))
    }

    private func fps(_ settings: Settings, _ mac: PresetMac) -> some View {
        let fps = RealFPS.of(settings, on: mac)
        return HStack(alignment: .firstTextBaseline, spacing: 6) {
            Text(fps.text).font(.system(size: 26, weight: .bold)).monospacedDigit()
            Text("real fps").foregroundStyle(.secondary)
            Tag(fps.measured ? "Measured" : "Estimated", color: fps.measured ? mint : .secondary)
        }.accessibilityElement(children: .combine)
    }

    private func title(_ text: String, _ note: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Heading(text)
            Text(note).font(.callout).foregroundStyle(.secondary).wraps()
        }
    }

    private static func drawn(_ settings: Settings) -> String {
        let to = FramePath.output(settings), from = FramePath.drawn(settings)
        return "\(Int(from.width))×\(Int(from.height)) → \(Int(to.width))×\(Int(to.height))"
    }

    // MARK: What the buttons do

    private func change(_ body: (SavedConfigs) -> Void) {
        let store = SavedConfigs() // read anew: the Configs page writes the same list
        body(store)
        saved = store.items
    }

    private func use(_ name: String, _ after: () -> Settings) {
        let next = after()
        change { $0.add(SavedConfig(name: "Before \(name)", from: s.settings, backup: true)) }
        s.settings = next
        said = "Used the next time you play. Your earlier settings are kept below."
    }

    private func copy(_ name: String, _ settings: Settings, _ mac: PresetMac) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(SharedText.of(name, settings, fps: .of(settings, on: mac)), forType: .string)
        said = "Copied. Paste it in a chat; your friend presses Paste a config."
    }

    private func paste() {
        let got = SharedText.read(NSPasteboard.general.string(forType: .string) ?? "")
        guard !got.switches.isEmpty else { said = "There is no config on the clipboard. Copy one first."; return }
        change { $0.add(SavedConfig(name: got.name, switches: got.switches)) }
        said = "Saved below as “\(got.name)”. Your settings have not changed yet."
    }
}

private enum ScreenShape {
    static var wide: Bool { NSScreen.main.map { $0.frame.width / $0.frame.height > 1.7 } ?? false }
}
