// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
import SwiftUI

struct SettingsPage: View {
    @ObservedObject var s: Session
    let open: (Page) -> Void
    /// The option whose explanation shows. The launcher keeps it while another page is open.
    @Binding var selection: String?
    @State private var tab = SettingsTab.picture
    @AppStorage("settingsInspector") private var inspector = true

    private var shown: [Option] {
        let active = Set(s.settings.active.map(\.id))
        return tab.options.filter { option in
            // Options of a lighting mode or a maker of frames that is not chosen would only confuse; the others stay, dimmed.
            // The one that All switches opened is shown too, with what it needs.
            if option.id == redstoneNeural.id { return s.redstoneChosen || option.id == selection }
            return (active.contains(option.id) || option.id == selection || !(compute + hybrid).contains { $0.id == option.id }) && fgFits(option.id)
        }
    }

    // m2pro: a frame generation sub-option shows only with a generator it works with.
    private func fgFits(_ key: String) -> Bool {
        guard key.hasPrefix("WINMAC_METALFX_FG_") else { return true }
        let fg = s.settings.values["WINMAC_METALFX_FG"] ?? "1"
        if fg == "0" { return false }
        if key.hasPrefix("WINMAC_METALFX_FG_ZVD") { return fg == "mvfg" }
        if key.hasPrefix("WINMAC_METALFX_FG_DUCK") { return fg == "duck" }
        return true
    }

    var body: some View {
        SidePanel(title: "Explanation", shown: $inspector, width: 290) { page } side: {
            Explanation(s: s, option: shown.first { $0.id == selection } ?? shown.first, open: open)
        }
        .toolbar {
            ToolbarItem {
                Button { inspector.toggle() } label: { Label("Explanation", systemImage: "sidebar.right") }
                    .help(inspector ? "Hide the explanation" : "Show the explanation")
            }
        }
        .onAppear {
            if let selection, let holding = SettingsTab.holding(selection) { tab = holding }
            else { selection = shown.first?.id }
        }
        .task(id: s.redstoneTopic) { await s.checkRedstone() }
        .onChange(of: tab) { if !shown.contains(where: { $0.id == selection }) { selection = shown.first?.id } }
    }

    private var page: some View {
        PageBody {
            F10Note(s: s, wins: s.f10Wins().filter { !ConfigMapping.personal.contains($0.id) })
            if tab == .picture { FramePath(settings: s.settings) }
            VStack(alignment: .leading, spacing: 8) {
                sections("WinMac", SettingsTab.winmac)
                sections("M1-M2", SettingsTab.ours)
            }
            if !tab.about.isEmpty { note(tab.about) }
            if tab == .rays {
                RayFixCard(s: s) { rows(shown.filter { SettingsTab.rayFix.contains($0.id) }, headings: false) }
            }
            let rest = tab == .rays ? shown.filter { !SettingsTab.rayFix.contains($0.id) } : shown
            VStack(spacing: 0) { rows(rest) }.card().clipShape(RoundedRectangle(cornerRadius: 12))
            extras
        }
    }

    private func rows(_ options: [Option], headings: Bool = true) -> some View {
        ForEach(Array(options.enumerated()), id: \.element.id) { at, option in
            if headings, let heading = SettingsTab.headings[option.id], at == 0 || SettingsTab.headings[options[at - 1].id] != heading {
                if option.id != options.first?.id { Divider() }
                Text(heading).font(.headline).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 16).padding(.top, 12).padding(.bottom, 4)
            } else if option.id != options.first?.id { Divider().padding(.leading, 16) }
            OptionRow(s: s, option: option, selected: selection == option.id) { selection = option.id; inspector = true }
            Pairings(s: s, option: option, selected: selection == option.id)
        }
    }

    /// The tabs of WinMac and those of this fork, a row each. In a narrow window a row takes two lines.
    private func sections(_ name: String, _ tabs: [SettingsTab]) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(name).font(.caption.weight(.semibold)).foregroundStyle(.secondary)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 6) { ForEach(tabs) { tabButton($0).fixedSize() } }
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 6)], alignment: .leading, spacing: 6) { ForEach(tabs) { tabButton($0) } }
            }
        }
    }

    private func tabButton(_ item: SettingsTab) -> some View {
        Button { tab = item } label: {
            Text(item.rawValue).font(.callout.weight(tab == item ? .semibold : .regular)).foregroundStyle(tab == item ? AnyShapeStyle(mint) : AnyShapeStyle(.primary))
                .lineLimit(1).padding(.horizontal, 11).frame(height: 28).frame(maxWidth: .infinity)
                .background(tab == item ? AnyShapeStyle(mint.opacity(0.18)) : AnyShapeStyle(Color.primary.opacity(0.06)), in: RoundedRectangle(cornerRadius: 8))
                .contentShape(Rectangle())
        }.buttonStyle(.plain).accessibilityAddTraits(tab == item ? .isSelected : [])
    }

    @ViewBuilder private var extras: some View {
        switch tab {
        case .picture:
            if s.settings.values["RAYS"] == "1", s.settings.ignoredOverrides.contains(where: { s.settings.extra[$0] != nil }) {
                note("Hardware rays leaves out some of your extra switches for tracing and replacement shaders.")
            }
        case .effects:
            note("Turning an effect off leaves it out of the shaders that make it. The next start prepares those few shaders again.")
        case .speed:
            Panel {
                Text("Prepare shaders now").font(.headline)
                Text("The game makes most shaders while you play, which can stutter in new places. Preparing them first avoids that. All takes much longer than Recent, which covers what you met in earlier sessions. Your settings stay as they are.")
                    .foregroundStyle(.secondary).wraps()
                HStack {
                    Button("Prepare recent") { s.start(prepareRecent: true); if s.running { open(.log) } }
                    Button("Prepare all") { s.start(prewarmMode: "pipelines"); if s.running { open(.log) } }
                }.disabled(s.running || s.needsSetup || s.settings.exe.isEmpty)
            }
        case .game:
            Panel {
                Toggle(isOn: $s.settings.keepLog) {
                    Text("Keep a log of each session")
                    Text("Saved in bench-logs in the WinMac folder. Turn it on to look into a crash.").foregroundStyle(.secondary)
                }.toggleStyle(.switch)
            }
        case .world: EmptyView()
        case .rays: EmptyView()
        case .frames:
            if s.settings.values["WINMAC_METALFX_FG"] == "0" { note("Choose a generator to see its options.") }
        case .boost, .memory:
            note("Parts of this come from ZverDVD, Florida Driving Sim and other WinMac forks (GPL-3.0; see NOTICE). All count from the next start.")
        case .graphics:
            note("Default leaves the game’s own value. A choice is written before the next start.")
        case .testing:
            note("Nothing here is needed to play. Change one at a time, and go back to the default if something looks wrong.")
        }
    }

    private func note(_ text: String) -> some View { Text(text).font(.callout).foregroundStyle(.secondary).wraps() }
}

/// Enhanced's own control: every step of 5, and the levels to jump to. A drag moves only this view: the settings, which
/// draw the whole window again and are saved each time, get the number once it has stood still for a moment.
private struct RayQuality: View {
    let saved: Int
    let choose: (Int) -> Void
    @State private var moving: Int?

    var body: some View {
        let now = moving ?? saved
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("Ray quality").font(.callout.weight(.semibold))
                Spacer(minLength: 16)
                Text("\(now)%").monospacedDigit().foregroundStyle(.secondary)
            }
            Slider(value: Binding(get: { Double(now) }, set: { moving = Int($0.rounded()) }), in: 10...100, step: 5)
                .labelsHidden().accessibilityLabel("Ray quality").accessibilityValue("\(now) percent")
            HStack(spacing: 8) {
                ForEach(Settings.rayLevels, id: \.quality) { level in
                    Button("\(level.name) \(level.quality)%") { moving = nil; choose(level.quality) }
                        .disabled(level.quality == now)
                }
            }
        }
        .task(id: moving) {
            guard moving != nil, (try? await Task.sleep(for: .milliseconds(250))) != nil else { return }
            keep()
        }
        .onDisappear(perform: keep)
    }

    private func keep() {
        if let q = moving { choose(q); moving = nil }
    }
}

/// Ray tracing on an M1 or M2 as one choice, what each costs, and the settings of the indoor sky fix.
private struct RayFixCard<Rows: View>: View {
    @ObservedObject var s: Session
    @ViewBuilder let rows: () -> Rows

    /// Milliseconds of GPU a frame, measured on an M2 Pro on 27 and 28 December 2026.
    private static var costs: [(String, String)] { [
        ("Tracing the rays", "about 14 ms of a 74 ms frame"),
        ("Of it, light that bounces off things", "about 10 ms"),
        ("Keeping the scene ready for rays", "1 to 2 ms standing, about 5 moving"),
    ] }

    private var says: String {
        switch s.settings.rayMode {
        case .off: "The fastest. Light indoors and reflections are estimated from the picture."
        case .light: "Faster than complete rays, but on an M1 or M2 the rays find nothing: by day, sky light gets into rooms and tints them."
        case .small: "Made for 16 GB of memory: as fast as no rays. Streets get the whole sky's light, as with rays, and rooms get their own light from the picture. Reflections of things outside the picture are missing."
        case .enhanced:
            switch s.settings.rayQuality ?? 75 {
            case 80...: "Made to look like complete rays for less work: only small objects are missing from reflections, and moving people are brought up to date for rays every second time."
            case 60...: "Real rays for rooms, streets and reflections. Bounced light leaves out the far world. Under 70, people and other things their size are left out of reflections."
            case 25...: "Rays meet buildings and other large things only. People and furniture are missing from reflections, and from 50 down light in rooms is held close to an estimate from the picture."
            default: "Reflections still come from the real scene, buildings mostly. Bounced light is an estimate from the picture."
            }
        case .full: "Rays find the real scene, so light indoors and reflections are right. The heaviest choice: these chips have no hardware for rays."
        case nil: "Another lighting mode is chosen in Picture. Pick one here to change it."
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 12) {
                Text("Ray tracing on M1 and M2").font(.headline)
                Picker("Ray tracing on M1 and M2", selection: Binding(
                    get: { s.settings.rayMode }, set: { if let mode = $0 { s.settings.choose(rays: mode) } })) {
                    ForEach(Settings.RayMode.allCases, id: \.self) { Text($0.rawValue).tag(Optional($0)) }
                }.pickerStyle(.segmented).labelsHidden().fixedSize()
                if s.settings.rayMode == .enhanced { RayQuality(saved: s.settings.rayQuality ?? 100) { s.settings.choose(rayQuality: $0) } }
                Text(says).font(.callout).foregroundStyle(.secondary).wraps()
                if s.settings.rayMode == .full || s.settings.rayMode == .enhanced {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(s.settings.rayMode == .enhanced ? "What complete rays cost" : "What makes it heavy").font(.callout.weight(.semibold))
                        ForEach(Self.costs, id: \.0) { name, cost in
                            HStack(alignment: .firstTextBaseline) {
                                Text(name).wraps()
                                Spacer(minLength: 16)
                                Text(cost).monospacedDigit().foregroundStyle(.secondary)
                            }.font(.callout).accessibilityElement(children: .combine)
                        }
                        Text("Measured on an M2 Pro. It changes with the place and the render size.").font(.caption).foregroundStyle(.secondary)
                    }
                }
            }.padding(16)
            if s.settings.rayMode == .full || s.settings.rayMode == .enhanced {
                Divider()
                rows()
            }
        }.card().clipShape(RoundedRectangle(cornerRadius: 12))
    }
}

/// One option: what it is, its menu, and a way back to its default.
struct OptionRow: View {
    @ObservedObject var s: Session
    let option: Option
    var selected = false
    var select: (() -> Void)?
    /// Opens the Setup page, for an option that needs one of its parts.
    var setup: (() -> Void)?

    /// AMD Redstone is chosen and not ready: what happens instead, and the way to its panel.
    private var missing: (text: String, button: String)? {
        option.id == generatedFrames.id ? s.redstoneMissing : nil
    }

    private var hint: String {
        switch option.id {
        case "RAYS": s.settings.lightingHint
        case "WINMAC_CONSOLE": s.settings.consoleHint
        case upscaler.id: s.settings.upscalerHint(fsrInstalled: s.fsrInstalled, fsrCost: s.fsrCost)
        case wineRuntime.id: s.settings.runtimeHint(arm64Installed: s.arm64Installed, crossArch: s.arm64CrossArch, outdated: s.arm64Outdated)
        case generatedFrames.id: s.settings.frameGenerationHint(redstone: s.redstone, chosen: s.redstoneChosen)
        case redstoneNeural.id: s.settings.neuralHint(s.redstoneNeural)
        default: option.hint
        }
    }

    var body: some View {
        let reason = s.settings.inactiveReason(option.id)
        HStack(spacing: 10) {
            // Only the words choose the row. A gesture around the menu and the button could take their clicks.
            if let select {
                Button(action: select) { words(reason).contentShape(Rectangle()) }.buttonStyle(.plain)
                    .accessibilityHint("Explains this option")
            } else { words(reason) }
            if let missing, let setup { Button(missing.button, action: setup).help("Opens AMD Redstone on the Setup page") }
            if s.settings.values[option.id] != nil {
                Button { set(nil) } label: { Image(systemName: "arrow.uturn.backward") }
                    .buttonStyle(.borderless).help("Back to the default")
                    .accessibilityLabel("Set \(option.name) back to its default")
            }
            OptionPicker(s: s, option: option) { select?() }.frame(width: 230, alignment: .trailing).disabled(reason != nil)
        }
        .padding(.horizontal, 16).frame(minHeight: 50)
        .background(selected ? mint.opacity(0.13) : .clear)
        .help(option.id)
    }

    private func words(_ reason: String?) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack(spacing: 6) {
                Text(option.name).fontWeight(.medium)
                if select != nil, let advice = Advice.all[option.id] { AdviceTags(advice: advice) }
            }
            if let reason {
                Text(reason).font(.callout).foregroundStyle(warning).wraps()
            } else if let missing {
                Text(missing.text).font(.callout).foregroundStyle(warning).wraps()
            } else if option.id == generatedFrames.id, s.redstoneChosen, let note = s.settings.redstoneSizeNote {
                Text(note).font(.callout).foregroundStyle(warning).wraps()
            } else if select == nil {
                // Controls has no explanation beside the list, so it shows the whole hint.
                let text = hint.isEmpty ? Catalogue.app[option.id]?.summary ?? "" : hint
                if !text.isEmpty { Text(text).font(.callout).foregroundStyle(.secondary).wraps() }
            } else if let info = Catalogue.app[option.id] {
                Text(Advice.all[option.id] != nil && !option.hint.isEmpty ? option.hint : info.gist).font(.callout).foregroundStyle(.secondary).lineLimit(3)
            }
        }.padding(.vertical, 10).frame(maxWidth: .infinity, alignment: .leading)
    }

    private func set(_ value: String?) {
        s.settings.choose(option.id, value)
        select?()
    }
}

/// Under an option that is on: what is better on or off with it, why, and its switch. What is as advised shows only while the option is selected.
private struct Pairings: View {
    @ObservedObject var s: Session
    let option: Option
    let selected: Bool

    var body: some View {
        let pairs = s.settings.pairings(option.id, family: MacHardware.familyNumber, ram: MacHardware.ramGB)
        if selected ? !pairs.isEmpty : pairs.contains(where: { !s.settings.follows($0) }) {
            VStack(alignment: .leading, spacing: 10) {
                Text("Goes with \(option.name)").font(.callout.weight(.semibold))
                ForEach(pairs.filter { selected || !s.settings.follows($0) }) { pair in
                    let name = allOptions.first { $0.id == pair.other }?.name ?? Catalogue.app[pair.other]?.name ?? pair.other
                    HStack(alignment: .top, spacing: 12) {
                        VStack(alignment: .leading, spacing: 2) {
                            HStack(spacing: 6) {
                                Text(pair.other == "RAYS" ? "Ray tracing" : name)
                                let on = pair.better != nil && pair.better != "0"
                                Tag(on ? "Better on" : "Better off", color: s.settings.follows(pair) ? .secondary : on ? mint : warning)
                            }
                            Text(pair.why).font(.callout).foregroundStyle(.secondary).wraps()
                        }
                        Spacer(minLength: 8)
                        Toggle(name, isOn: Binding(get: { pair.other == "RAYS" ? s.settings.hardwareRays : s.settings.pairingOn(pair) },
                                                   set: { s.settings.turn(pair, on: $0) }))
                            .toggleStyle(.switch).labelsHidden()
                    }
                }
            }
            .padding(12).frame(maxWidth: .infinity, alignment: .leading)
            .background(mint.opacity(0.07), in: RoundedRectangle(cornerRadius: 10))
            .padding(.horizontal, 16).padding(.bottom, 12)
        }
    }
}

private extension Advice.Verdict {
    var color: Color {
        switch self {
        case .yes, .maybe: mint
        case .no: warning
        default: .secondary
        }
    }
}

/// What we would do with an option on this Mac, beside its name.
private struct AdviceTags: View {
    let advice: Advice

    var body: some View {
        let now = advice.verdict(family: MacHardware.familyNumber, ram: MacHardware.ramGB)
        if now == .yes || now == .maybe || now == .no { Tag(now.rawValue, color: now.color).help("For this \(MacHardware.chipName) with \(MacHardware.ramGB) GB") }
        if advice.memory != .any { Tag(advice.memory.rawValue) }
    }
}

/// Which Macs an option is for, and how we know.
private struct AdviceFacts: View {
    let advice: Advice
    let option: Option

    var body: some View {
        let mine = MacHardware.familyNumber
        let now = advice.verdict(family: mine, ram: MacHardware.ramGB)
        VStack(alignment: .leading, spacing: 9) {
            Text("Which Mac it is for").font(.headline)
            row("This Mac", now, bold: true)
            row("M1", advice.m1)
            row("M2", advice.m2)
            row("M3 or later", advice.newer)
            HStack {
                Text("Memory")
                Spacer()
                Text(advice.memory.rawValue).foregroundStyle(.secondary)
            }.accessibilityElement(children: .combine)
            HStack {
                Text("Choose")
                Spacer()
                Text(advice.value.map { v in option.choices.first { $0.0 == v }?.1 ?? v } ?? "The default").foregroundStyle(.secondary)
            }.accessibilityElement(children: .combine)
        }.font(.callout)
        Text("How we know").font(.headline)
        Text(advice.why).font(.callout).textSelection(.enabled).wraps()
    }

    private func row(_ name: String, _ verdict: Advice.Verdict, bold: Bool = false) -> some View {
        HStack {
            Text(name).fontWeight(bold ? .semibold : .regular)
            Spacer()
            Text(verdict.rawValue).foregroundStyle(verdict.color).fontWeight(bold ? .semibold : .regular)
        }.accessibilityElement(children: .combine)
    }
}

/// The menu of an option, the same in Settings, Controls and All switches.
struct OptionPicker: View {
    @ObservedObject var s: Session
    let option: Option
    var changed: () -> Void = {}

    var body: some View {
        let isUpscaler = option.id == upscaler.id
        let fsr = !isUpscaler || s.fsrInstalled
        let grid = !isUpscaler || s.fsrReducedGrid
        let isFrames = option.id == generatedFrames.id, isRuntime = option.id == wineRuntime.id
        return Picker(option.name, selection: Binding(
            get: { s.settings.values[option.id] ?? (isFrames ? (s.settings.redstoneByDefault ? "3" : "1") : isRuntime ? s.settings.runtime : nil) }, set: { s.settings.choose(option.id, $0); changed() })) {
            // Frame generation and the Wine have their default among their choices, and say so there.
            if !isFrames && !isRuntime { Text(isUpscaler ? s.settings.upscalerDefault(fsrInstalled: fsr)
                 : PadOptions.byKey[option.id] != nil ? s.settings.padDefault(option) : defaultLabel).tag(nil as String?) }
            ForEach(isUpscaler ? s.settings.upscalerChoices : option.id == "WINMAC_CONSOLE" ? s.settings.consoleChoices : option.choices, id: \.0) { value, label in
                Text(isRuntime
                     ? s.settings.runtimeLabel(value, label, arm64Installed: s.arm64Installed, crossArch: s.arm64CrossArch)
                     : isFrames ? s.settings.frameGenerationLabel(value, label, redstone: s.redstone)
                     : s.settings.upscalerLabel(value, label, fsrInstalled: fsr, reducedGrid: grid))
                    .tag(Optional(value))
                    .disabled((option.id == "WINMAC_OUTPUT" && !s.settings.supportsOutput(value))
                              || (!fsr && value.hasPrefix("fsr4-"))
                              || (!grid && Settings.needsReducedGrid(value))
                              || (isRuntime && value != "rosetta" && (!s.arm64Installed || (value == "arm64-crossarch" && !s.arm64CrossArch))))
            }
        }.labelsHidden()
    }

    /// "Default" says nothing; the catalogue knows the value behind it.
    private var defaultLabel: String {
        guard option.defaultLabel == "Default", let info = Catalogue.app[option.id] else { return option.defaultLabel }
        let value = info.defaultValue(family: MacHardware.familyNumber)
        guard !["unset", "unknown"].contains(value) else { return "Default" }
        let label = option.choices.first { $0.0 == value || (Double($0.0) != nil && Double($0.0) == Double(value)) }?.1 ?? info.label(value)
        return "\(label) (default)"
    }
}

/// Says which choices saved in the game beat the settings of the app, and takes them back.
struct F10Note: View {
    @ObservedObject var s: Session
    let wins: [F10Win]

    var body: some View {
        if !wins.isEmpty {
            HStack(alignment: .top, spacing: 12) {
                Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(warning).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 4) {
                    Text(wins.count == 1 ? "1 choice you made in the game with F10 is used instead"
                         : "\(wins.count) choices you made in the game with F10 are used instead").fontWeight(.semibold).wraps()
                    ForEach(wins) { win in
                        Text("\(win.name): \(win.chosen), not \(win.asked)").font(.callout).foregroundStyle(.secondary).wraps()
                    }
                }
                Spacer(minLength: 8)
                Button(wins.count == 1 ? "Clear it" : "Clear them") { s.clearF10(wins) }.disabled(s.running)
                    .help(s.running ? "Quit the game first." : "The game then uses the settings of WinMac. Your other F10 choices stay.")
            }.padding(14).frame(maxWidth: .infinity, alignment: .leading)
                .background(warning.opacity(0.1), in: RoundedRectangle(cornerRadius: 12))
        } else if !s.f10Cleared.isEmpty {
            HStack {
                Text("Cleared. The game uses the settings of WinMac from the next start.").wraps()
                Spacer(minLength: 8)
                Button("Undo") { s.undoF10() }.disabled(s.running)
                Button("OK") { s.forgetF10() }
            }.padding(14).frame(maxWidth: .infinity, alignment: .leading)
                .background(mint.opacity(0.1), in: RoundedRectangle(cornerRadius: 12))
        }
    }
}

/// What the selected option does, beside the list.
private struct Explanation: View {
    @ObservedObject var s: Session
    let option: Option?
    let open: (Page) -> Void

    private var live: String? {
        switch option?.id {
        case "RAYS": s.settings.lightingHint
        case "WINMAC_CONSOLE": s.settings.consoleHint
        case upscaler.id: s.settings.upscalerHint(fsrInstalled: s.fsrInstalled, fsrCost: s.fsrCost)
        case wineRuntime.id: s.settings.runtimeHint(arm64Installed: s.arm64Installed, crossArch: s.arm64CrossArch, outdated: s.arm64Outdated)
        case generatedFrames.id: s.settings.frameGenerationHint(redstone: s.redstone, chosen: s.redstoneChosen)
        case redstoneNeural.id: s.settings.neuralHint(s.redstoneNeural)
        default: option.flatMap { $0.hint.isEmpty ? nil : $0.hint }
        }
    }

    var body: some View {
        ScrollView {
            if let option {
                VStack(alignment: .leading, spacing: 14) {
                    Text(option.name).font(.title3.bold())
                    let advice = Advice.all[option.id]
                    if let info = Catalogue.app[option.id] {
                        // The option's own text says more about its choices, and changes with the state of this Mac.
                        Text(live ?? info.summary).wraps()
                        if option.id == generatedFrames.id, s.settings.inactiveReason(option.id) == nil, let note = Settings.redstoneNote(s.redstone) {
                            Button(note.button.replacingOccurrences(of: "…", with: " AMD Redstone…")) { open(.setup) }
                        }
                        Divider()
                        if let advice {
                            AdviceFacts(advice: advice, option: option)
                            Divider()
                        }
                        SwitchFacts(info: info, tests: advice == nil || info.tested != nil,
                                    usual: option.id == generatedFrames.id && s.settings.redstoneByDefault ? "AMD Redstone" : nil)
                    } else if let live { Text(live).wraps() }
                }.padding(18).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

/// The facts about a switch, the same in Settings and All switches.
struct SwitchFacts: View {
    let info: SwitchInfo
    /// Whether to say on which chips it was tested. Our own options say it in words instead.
    var tests = true
    /// The default in words, where it goes by more than the chip.
    var usual: String?
    /// The last list of shared configs this Mac loaded. Read once: the page is about explaining, not about news.
    private static let shared = ConfigCache.load()

    private var others: String? {
        let top = ConfigFacts.popular(info.key, in: Self.shared, catalogue: .app).prefix(3)
        guard let first = top.first, top.count > 1 || first.value != ConfigFacts.standard else { return nil }
        return top.map { "\($0.value): \($0.count)" }.joined(separator: ", ") + " of \(Self.shared.count) configs"
    }

    var body: some View {
        let mine = MacHardware.familyNumber
        VStack(alignment: .leading, spacing: 9) {
            // In the words of its menu, where it has one.
            Fact("Default", usual ?? ConfigFacts.words(info.defaultValue(family: mine), for: info.key, in: .app))
            if let needs = info.needs { Fact("Needs", needs) }
            Fact("Status", info.status.label)
            if let others { Fact("Others use", others) }
        }
        // On a line of its own: a name broken with a hyphen could be copied wrongly.
        Text(info.key).font(.system(.callout, design: .monospaced)).foregroundStyle(.secondary)
            .lineLimit(1).minimumScaleFactor(0.6).textSelection(.enabled)
        if tests {
            Text("Tested on").font(.headline)
            VStack(alignment: .leading, spacing: 7) {
                ForEach(Catalogue.app.chips.families) { family in
                    let result = info.tested?[String(family.family)]
                    HStack(spacing: 8) {
                        Image(systemName: result == nil ? "circle.dashed" : "checkmark.circle.fill")
                            .foregroundStyle(result == nil ? AnyShapeStyle(.tertiary) : AnyShapeStyle(mint)).accessibilityHidden(true)
                        Text(family.label + (family.family == mine ? " (this Mac)" : ""))
                        Spacer()
                        Text(result == "measured" ? "Measured" : result == "played" ? "Played" : "No result").foregroundStyle(.secondary)
                    }.font(.callout).accessibilityElement(children: .combine)
                }
            }
        }
        if let effect = info.effect {
            Text("Result").font(.headline)
            Text(effect).font(.callout).textSelection(.enabled).wraps()
        }
    }
}

/// How large the game draws, and how large the picture becomes, to scale.
struct FramePath: View {
    let settings: Settings

    var body: some View {
        let size = Self.output(settings)
        let drawn = Self.drawn(settings)
        let screen = Self.screen
        let fit = min(210 / screen.width, 130 / screen.height)
        HStack(spacing: 26) {
            ZStack(alignment: .bottomLeading) {
                frame(screen, fit, .secondary, fill: 0)
                frame(CGSize(width: min(size.width, screen.width), height: min(size.height, screen.height)), fit, mint, fill: 0.12)
                frame(drawn, fit, mint, fill: 0.9)
            }.accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 12) {
                let facts = [("The game draws", "About " + text(drawn)), ("Upscaled to", text(size)), ("Your display", text(screen))]
                // Side by side where they fit, else below each other.
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .top, spacing: 30) { ForEach(facts, id: \.0) { fact($0.0, $0.1).fixedSize() } }
                    VStack(alignment: .leading, spacing: 6) { ForEach(facts, id: \.0) { fact($0.0, $0.1).fixedSize() } }
                }
                Text(String(format: "%.1f million pixels are drawn for each frame. Fewer pixels means more frames per second.",
                            drawn.width * drawn.height / 1_000_000))
                    .font(.callout).foregroundStyle(.secondary).wraps()
            }
            Spacer(minLength: 0)
        }.padding(18).frame(maxWidth: .infinity, alignment: .leading).card()
    }

    private func text(_ size: CGSize) -> String { "\(Int(size.width)) × \(Int(size.height))" }

    private func fact(_ name: String, _ value: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name).font(.callout).foregroundStyle(.secondary)
            Text(value).font(.title3.weight(.semibold)).monospacedDigit()
        }.accessibilityElement(children: .combine)
    }

    private func frame(_ size: CGSize, _ fit: CGFloat, _ color: Color, fill: Double) -> some View {
        RoundedRectangle(cornerRadius: 4).fill(color.opacity(fill))
            .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(color, lineWidth: 1))
            .frame(width: size.width * fit, height: size.height * fit)
    }

    static var screen: CGSize {
        guard let main = NSScreen.main else { return CGSize(width: 2560, height: 1600) }
        return CGSize(width: main.frame.width * main.backingScaleFactor, height: main.frame.height * main.backingScaleFactor)
    }

    static func output(_ settings: Settings) -> CGSize {
        let parts = (settings.values["WINMAC_OUTPUT"] ?? "1920x1080").split(separator: "x").compactMap { Double($0) }
        return parts.count == 2 ? CGSize(width: parts[0], height: parts[1]) : CGSize(width: 1920, height: 1080)
    }

    /// Near the engine's own size, which moves it to a 16-pixel grid and past a few sizes that draw wrongly.
    static func drawn(_ settings: Settings) -> CGSize {
        let mode = settings.values["WINMAC_UPSCALER_MODE"] ?? "balanced"
        let scale = mode == "quality" ? 2.0 / 3 : mode.hasSuffix("%") ? (Double(mode.dropLast()) ?? 58) / 100 : 0.58
        let full = output(settings)
        return CGSize(width: (full.width * scale / 16).rounded() * 16, height: (full.height * scale / 16).rounded() * 16)
    }
}
