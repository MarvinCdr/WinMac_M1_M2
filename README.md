# WinMac

![WinMac: a program window above the layers WinMac, Wine with D3DMetal, Metal and Apple Silicon](docs/images/banner.svg)

[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Join the WinMac community on Fluxer](https://img.shields.io/badge/Fluxer-join%20the%20community-5865F2)](https://fluxer.gg/z1ZmC3sG)

**WinMac** is a compatibility layer that runs an Xbox Series title on Apple Silicon Macs, from files you supply. The layer is a Windows program that runs under CrossOver Wine (x86-64 code through Rosetta 2). GPU work goes through WinMac's own **native Metal backend** (with the title's own ray-traced lighting, run as compute, or on Metal's ray-tracing hardware with bundled shaders), or through Apple's D3DMetal.

**This repository contains no game files, code or assets.** You need your own copy of the title. WinMac is not affiliated with or endorsed by any developer, publisher or platform holder. See [NOTICE](NOTICE).

> ## WinMac M1/M2 (this fork)
>
> **Updated to the latest version: [WinMac v0.1.23](https://github.com/sahib453/WinMac/releases/tag/v0.1.23), with our M1/M2 changes on top. Last change here: 2 Jan 2027.**
>
> For Macs with an M1 or M2 of any kind (base, Pro, Max, Ultra; 16 GB and up). Tuned and measured on one machine, an **M2 Pro with 32 GB**; what we say about other models is an estimate unless a line says otherwise. These chips have no ray-tracing or mesh hardware, and most of our changes are about that. Our speed-ups, ray-tracing fixes and picture options are switches, **off until you turn them on**. A few fixes are always active, among them the texture memory handling of v0.1.14, kept because the newer one gave GPU faults on our M2 Pro.
>
> Earlier versions stay in the branches `m2pro-v0.1.20`, `m2pro-v0.1.19` and `m2pro-v0.1.18`.
>
> **On this page:** [Install](#install-this-fork) · [Update](#update-this-fork) · [What is new](#new-on-2-jan-2027) · [Online](#online) · [Mods](#mods) · [Ready-made configs](#recommended-configs) · [Ray tracing on M1/M2](#the-ray-tracing-problem-on-m1m2-and-the-fix-we-are-working-on)
>
> ### Install this fork
>
> You need: macOS 15 or newer (**27 or newer for the native ARM64 engine**, the faster one for us), 16 GB of memory, about 15 GB free for the first build plus 20 GB for the ARM64 engine, a free Apple account, and **your own copy of the game** in a folder outside this one. No game files are here, and none are downloaded.
>
> **The short way** (new on 28 Dec 2026):
>
> 0. **Easiest: with the app ready to open.** Download **WinMac-M1-M2-….zip** from [the newest release](https://github.com/MarvinCdr/WinMac_M1_M2/releases/latest), unpack it where it can stay, and follow **START HERE.txt**: open **WinMac.app**, page **M1-M2**, *Set up this Mac*. The engine is still built on your Mac, because Apple's files cannot be handed on. Or from Terminal:
> 1. Get this fork: [download the ZIP](https://github.com/MarvinCdr/WinMac_M1_M2/archive/refs/heads/main.zip) and unpack it where it can stay, or `git clone https://github.com/MarvinCdr/WinMac_M1_M2.git`.
> 2. In Terminal, in that folder:
>    ```bash
>    tools/macos/fork.sh auto
>    ```
>    It looks at what your Mac lacks, installs what it can (Rosetta 2, which accepts Apple's license for it; Apple's command line tools; Homebrew, which asks for your password), opens Apple's pages for the downloads only you can make, waits for them, then builds WinMac, the native ARM64 engine (macOS 27) and FSR 4 (macOS 26, needs Xcode). About an hour the first time. If it stops, run it again: it goes on from there.
> 3. Double-click **Build Launcher.command** if there is no **WinMac.app** in the folder yet, and open the app. The page **M1-M2** has the same thing as a button, *Set up this Mac*, and the improvements to turn on.
> 4. On the page **M1-M2**, *Choose your game*, and turn on *Play with native ARM64 Wine* if you have it. In **Settings**, set the [recommended config](#recommended-configs) below. Press **Play**.
>
> The one-step setup passed our tests with stand-ins for a new Mac, but **nobody has run it on a really new Mac yet**. If it fails, the steps by hand are here:
>
> <details><summary>Step by step</summary>
>
> 1. **Tools:** `softwareupdate --install-rosetta`, `xcode-select --install`, then [Homebrew](https://brew.sh).
> 2. **Apple's Game Porting Toolkit 4.0 beta 4** or newer: the `.dmg` from [developer.apple.com](https://developer.apple.com/games/game-porting-toolkit/), unopened in `~/Downloads`.
> 3. **The base** (about an hour, once; finished steps are skipped): `./setup.sh`
> 4. **Native ARM64 engine (CrossArch), macOS 27 or newer:** install Apple's [Metal Shader Converter](https://developer.apple.com/metal/shader-converter/), then `tools/macos/setup-arm64.sh`. On macOS 15 or 26 skip this and play on Rosetta 2.
> 5. **FSR 4** (optional, macOS 26 or newer, needs the full Xcode app): `xcodebuild -downloadComponent MetalToolchain`, then `sh tools/macos/fsr4/install.sh`
> 6. **The app:** `bash "Build Launcher.command"`
>
> </details>
>
> **Set up from the page M1-M2, not from Setup.** Setup is the original WinMac's page and says so now. Do **not** use its *Install the engine*: that is upstream's ready-built engine, without the changes of this fork. The button refuses and says why.
>
> **The first start is slow, and that is normal.** The game's shaders are translated once (some minutes), then the GPU programs are compiled while you play: the picture can be black, white or jerky until the overlay's *Pipelines N left* is gone. Judge the speed after that. It is quick from the second start on.
>
> **It works when** you walk into a shop by day and the frame rate holds steady. If something fails, turn on *Settings → While you play → Keep a log of each session*; the log goes to `bench-logs/`.
>
> ### Update this fork
>
> Your settings, saves and game stay as they are.
>
> **From now on:** *Update M1-M2* in the app's sidebar. It gets this fork's newest version and builds only what changed. If you have the version of 28 Dec 2026, that button brings you this one: quit the game, press it, and open the app again when it says it is done. From Terminal the same is `tools/macos/fork.sh update`.
>
> **If your copy is older than 28 Dec 2026**, *Update M1-M2* is not there yet, so update once from Terminal; from then on the button does it. **Do not press *Update & Restart* in those versions:** it gets the original WinMac and takes the changes of this fork away. Close the game and WinMac.app. With a `git clone`, in the folder of the fork:
>
> ```bash
> git checkout main
> git pull
> tools/macos/fork.sh auto
> ```
>
> With a ZIP, in your folder (the one with `setup.sh`): this gets the script that updates it, and the script gets the rest. Files you changed are kept in `target/before-update-…`.
>
> ```bash
> curl -fsSLo tools/macos/fork.sh https://raw.githubusercontent.com/MarvinCdr/WinMac_M1_M2/main/tools/macos/fork.sh
> bash tools/macos/fork.sh auto
> ```
>
> - It builds the parts you have again; that takes a while, and you do not have to do anything. The first start after it translates every shader again, once.
> - **Ever pressed *Install the engine*?** Then the original engine is what starts, and nothing of this fork's engine runs. The update sets it aside by itself (`target/ready-built-…`, nothing is deleted).
> - **When a new official WinMac comes out**, do not install it over this folder: it would replace the changes for M1 and M2. The app says so too. We merge it here first; then use *Update M1-M2*.
> - To go back to the version of 28 Dec 2026: `git fetch origin 2b71f8c1a7024e189a91c92789de142141586a1b`, `git checkout FETCH_HEAD`, then `./setup.sh`, `tools/macos/setup-arm64.sh`, `sh tools/macos/fsr4/install.sh` if you use FSR 4, and `bash "Build Launcher.command"`. For v0.1.20, `git checkout m2pro-v0.1.20` in place of the first two.
>
> ### New on 2 Jan 2027
>
> - **WinMac v0.1.23** ([its notes](https://github.com/sahib453/WinMac/releases/tag/v0.1.23)), all of it, with our changes on top. The first start prepares the shaders again, once.
> - **Coming back to the game's window should no longer freeze for seconds** on native ARM64 Wine. A player's log from an M1 Pro with 16 GB showed 11 seconds of it. The fix is in Wine, so *Update M1-M2* builds part of Wine again this time.
> - **Anti-lag** is on by itself: the game reads the controller and the keys later, so a press shows sooner. Turn it off in F10.
> - **Frame generation:** *AMD Redstone* and a *Steady frame rate* are new choices beside MetalFX, ZverDVD and MetalDuck. Redstone is **meant for M3 and newer**: on M1 and M2 the graphics chip would have to do all of its work, and we have not measured it. Our configs do not use it.
> - **Screens:** 2560 × 1080, 3440 × 1440 and 3456 × 2160 in the list of outputs.
> - **Ray tracing for 16 GB Macs** (*Settings → Ray tracing → 16 GB Macs*) and **smoke in the right places**, both from earlier the same day.
> - **Upstream's ready-built ARM64 Wine is refused here,** like its ready-built engine: it holds the original Metal bridge, without the changes of this fork. Use *Set up this Mac* on the page M1-M2.
> - **"WinMac could not be built" on updating, fixed.** The first version of this update (`3266bb8`) stopped at `wineserver-priority.patch does not apply`, for everybody: one of upstream's new Wine patches and one of ours changed the same lines. Press *Update M1-M2* again; it goes on from there.
> - **Same speed as before the update,** on our M2 Pro with 32 GB, same route, no frame generation, no GPU errors: *Fluid* with real rays 19.7 fps in both runs (19.7-20.0 before), *Fluid* for 16 GB Macs with RT on 24.6 and 25.7 (25.5-25.7 before). Not tried on any other Mac.
>
> ### New on 1 Jan 2027
>
> - **Ready-made configs for every M1 and M2**: a new page, *Configs M1-M2*. See [Recommended configs](#recommended-configs).
> - **GPU faults that closed the game** (`iogpu=11` in the log) **are rarer, not cured.** We could repeat them on our M2 Pro: in 5 of about 9 runs of one route. With graphics memory tied to the queue that uses it (`WINMAC_METAL_RESIDENCY_DETACH=0`, now on by itself on M1 and M2): 2 of about 20, at the same speed. We do not know the cause yet. On 16 GB we have not tried it: if you see pauses of a tenth of a second that were not there before, set it to `1` and tell us.
> - **Memory wakes in steps of 4 MB in place of 32** (`WINMAC_METAL_LAZY_STEP_MB`), **a failed file read is tried again** for 1.8 seconds, and ray geometry with no triangle keeps an address: three fixes by way of [Hayt](https://github.com/dartersfloss/hayt) (GPL-3.0).
> - **Shared configs carry *Game graphics* too**, and using one keeps your controller fixes and your shader converter; before, both were lost.
> - **Measured on a fixed route.** Until now our numbers came from play on different routes. These come from the same minute each time (the *Rush Hour* benchmark scene: on foot, then driving, in the streets by day), on an **M2 Pro with 32 GB**, frame generation off, *Enhanced* rays at 100 with *Streets keep reflections*, and no GPU errors in the runs of the table. No room is entered on this route, and expect less there.
>
> | Output, render | Real fps, average | Slowest 5 % of the time |
> |---|---|---|
> | 1280 × 720, 58 %, fewer people and cars, seen less far (*Most FPS*) | **23.1-23.5** | 21 fps |
> | 1664 × 936, 50 % (*Fluid*) | **19.5-20.5** | 18 |
> | 1920 × 1080, 42 % | **19.6-19.8** (18.4-19.4 before this update) | 18 |
> | 1664 × 936, 58 % | **18.1-18.6** | 16-17 |
> | 1920 × 1080, 48 % | 18.2 | 16.5 |
> | 1920 × 1080, 54 % | 17.2 | 15.8 |
> | 1664 × 936, 50 %, every ray in the streets too | 15.9 | 12 |
> | 1920 × 1080, 42 %, every ray in the streets too | 15.4 | 12 |
>
> - **Stability fixes** (`WINMAC_STABILITY`, on by itself on every Mac, `0` turns them off; *Settings → More FPS*): twenty repairs for faults in the game's own code, taken from Florida Driving Sim and PengVIn (GPL-3.0). They cost no speed on our route. We have not seen one of these crashes ourselves, so we cannot say how many they stop.
> - **Game crash guards** are on by themselves and now repair five faults in place of three.
> - **One more crash of the game itself** is repaired (`WINMAC_REFERENCE_FIX`, on by itself): two threads that cleared the same person or car away at once gave one entry back twice. From [HybridMac](https://github.com/TheHandsomeShr3k/HybridMac) (GPL-3.0), whose author made it happen on purpose; we have not seen it here.
> - **Start and loading:** three repairs in the ARM64 Wine, among them one for a start that hangs with nothing on the screen, and upstream fixes still waiting to be merged there (#883, #908, #914, #917, #918, #922 and others).
> - **The app no longer closes while it opens** (2 Jan): it asked another program for the chip's name, and if its window was drawn at that moment it waited for itself. Now it asks macOS directly.
> - **Online** marks the servers that ask for another version of the client.
> - **Tried, and no faster on an M2 Pro:** work beside the pixels (`WINMAC_MTL4_BESIDE_PIXELS`), *Faster meshes* one pass ahead, tile sizes by pass, left-out loads, barriers in place of new encoders, and two ideas from Hayt: mesh triangles written once (`WINMAC_METAL_PULL_ONCE`) and more ray work left out with *RT off* (`WINMAC_RAY_SKIP=activate,shadow,chain`). They stay as switches, off.
>
> ### New on 30 Dec 2026
>
> - **WinMac v0.1.22** ([its notes](https://github.com/sahib453/WinMac/releases/tag/v0.1.22)). The first start prepares the shaders again, once. **Not measured in play on M1 or M2 yet.**
> - **"Building Metal pipelines" stuck at about 8,000 left: fixed.** The version before crashed there every time, at the same shader, also on our M2 Pro (99 of 8,213). With this version the same stretch finishes: 8,213 of 8,213, no failures. Thanks to WinMac's #880. Press *Update M1-M2*, then prepare the pipelines again; what was already made is made once more. You do not have to prepare them: the game also makes them while you play, with some stutter at first.
> - **Less processor work, on by default on every Mac** (from upstream; run by its author on an M5 Pro only): seven switches. If you see series of short stalls, turn off *Lighter hidden object check*, *Lighter character movement*, *Quicker start of path searches* and *Faster sound filters* in the app, and tell us (WinMac's #900).
> - **Skip intro**: a new option in *Settings → While you play*, off by default.
>
> ### New on 29 Dec 2026
>
> Everything new here is **off until you turn it on**, but for the fixes that say so.
>
> - **Lighter rays outdoors** (`WINMAC_RAYS_INDOORS`, *Settings → Ray tracing*): rooms get every ray, the street fewer. After an idea of Florida Driving Sim (GPL-3.0).
>
>   | Choice | In the street | In rooms |
>   |---|---|---|
>   | **Streets keep reflections** (3, the one we play with) | Reflections, glass and lamps are real rays; stored bounced light is not renewed | All rays |
>   | **Rays only indoors** (2) | No rays, light is estimated from the picture: the fastest, and closer to the look of *No rays* | All rays |
>   | **Rays only indoors, rooms ready** (1) | As 2, but stored light stays up to date on foot | All rays |
>
>   In turns of 15 seconds on an M2 Pro, choice 3 took about 4 ms of GPU a frame more than choice 2. [Numbers](#ray-tracing-at-about-20-real-fps-on-an-m2-pro).
> - **Online play** with FasterMP, experimental: see [Online](#online).
> - **Settings in two rows of tabs**: WinMac's own, and those of this fork (Ray tracing, Frame generation, More FPS, Memory and loading, Game graphics, Testing). Each option of ours says which Mac it is for, how we know, and what goes well or badly with it.
> - **Everything to get started is on the page M1-M2**: the parts, what the Mac needs, your game and the improvements. The app opens there when something is missing, and *Setup* points to it.
> - **Room on full Macs** (always on, does nothing while there is room): when the graphics memory is nearly full, what the engine keeps for its own commands is given back. On Macs with 16 or 18 GB, *Faster meshes* holds 384 MB instead of 512. The *16 GB Mac* preset counts the memory in use better, so it no longer clears textures all the time. After HybridMac (GPL-3.0). It comes from two logs of an M1 Pro whose game closed when a mission started; **not tried on that Mac yet**.
> - **Memory saver** (`WINMAC_MEMORY_SAVER=balanced` or `fps`, *Settings → Memory and loading*): for Macs with 16 GB. Smaller textures and caches, and memory given back sooner; *Most FPS* also lowers crowds, traffic and draw distance. Part of the 16 and 24 GB configs; **not tried on a real 16 GB Mac yet**: tell us how it does.
> - **Lighter shaders** (`WINMAC_LIGHT_SHADERS=1`, *Settings → More FPS*): seven ways to leave less work in the game's shaders, from WinMac's pull requests #733, #742, #785 and #872 (HybridMac and others; thanks). The compiled programs for reflections, glass and bounced light are 7 to 13 % smaller; we have not measured what that gains by itself. The first start prepares the shaders again.
> - **Keep ray structures** (`WINMAC_METAL_RT_KEEP_MB=512`, *Settings → Memory and loading*): for 24 GB or more. A place that loads again uses its structures again.
> - **Game crash guards** (`WINMAC_TITLE_GUARDS`, on by itself; *Settings → More FPS*): repairs faults in the game's own code, two of which write over other memory. No crash seen by us is proven to come from them.
> - **Fixed for everybody:** with the indoor fix FSR 4 leaves the Metal 4 queue by itself (fewer failed starts); a crash of the shader converter no longer closes the game (WinMac's #873).
>
> ### Online
>
> Page **Online** in the app. **Experimental:** on our M2 Pro the mod loads and free roam starts at about 15 fps, but **we have not confirmed yet that joining a server works**. Tell us what happens on yours.
>
> - It uses [FasterMP](https://fastermp.app), a multiplayer mod made and run by other people. It is **not part of WinMac and not included here**: the app downloads it from its own site only when you ask, and checks its signature.
> - A server you join sees your IP address and your name, and **its scripts and pages run in your game**. Join servers you trust.
> - Online play has saves and settings of its own; your story saves are not changed. It starts without your mods: a server may ban players for them.
> - Keys: F8 servers, F9 console, T chat. Hold Esc for a second to get the controls back from a page.
> - The host part comes from Florida Driving Sim (GPL-3.0), see [NOTICE](NOTICE).
>
> ### New on 28 Dec 2026
>
> - **Faster meshes** (`WINMAC_METAL_MESH_PULL=all`, page *M1-M2*, off by default): M1 and M2 have no mesh hardware, and nearly all of the world is drawn with meshes. Their work now runs as compute first, after [ZverDVD](https://github.com/Animacustoms/ZverDVD) (GPL-3.0), in every pass and with the same positions. In play on an M2 Pro, switched on and off every 20 seconds for 21 minutes: **11.5 ms of GPU less a frame** (95 %: 10.3 to 12.7), **15.8 real fps against 13.5**, no GPU errors. Not measured on M1. Use it with `WINMAC_METAL_NULL_GUARD=1` (the page sets both).
> - **WinMac v0.1.21** ([its notes](https://github.com/sahib453/WinMac/releases/tag/v0.1.21)). One of its changes measured ray structures in a way that breaks our indoor fix on these chips; here it is left out while the fix is on. Its smoother power lines stay off on M1 and M2: not measured there.
> - **Page M1-M2, Set up this Mac and Update M1-M2:** see [Install](#install-this-fork) and [Update](#update-this-fork).
> - **Mods with the native ARM64 engine:** see [Mods](#mods).
> - **MetalDuck shows 1.5x to 6.5x** in halves (*Settings → Frame generation*). At 1080p on an M2 Pro it takes 3.3 to 6.3 ms of GPU a real frame, 2.3 more with whole text at 6x. It adds pictures, not response: the camera still answers at the real frame rate, so 2x or 2.5x feels better than 6x under about 20 real fps.
> - **Freeze guard** (`WINMAC_MTL4_PRESENT_WHEN_DONE=1`, page *M1-M2*): for pictures that stop about 4 seconds at a time. One such stop as the world appears is still there at times.
> - **Reflection ray cap** (*Settings → Ray tracing*, off): trims reflection rays of heavy frames, in Complete too. In a short session we could not show that it gains anything.
> - **No rays:** the estimated light's costliest step takes 0.43 ms instead of 1.03 on an M2 Pro, with 0.1 % mean difference (WinMac's pull request #858).
>
> ### Mods
>
> Page **Mods** in the app: add a ZIP, an `.asi`, a `.dll` or a folder, or drop it there, and turn each one on or off. One folder serves both runtimes, `~/Library/Application Support/WinMac/Mods`.
>
> | Runtime | State |
> |---|---|
> | **Native ARM64 (CrossArch)** | **Experimental.** Kerosene 0.14.2 with ViceHook 0.28.1 runs unmodified: its menu shows (F4) and its functions work. Three sessions of 6 to 8 minutes on one M2 Pro, no crash; two before them froze on a MetalDuck fault above 3x, now mended. Kerosene 0.15.0-alpha with ViceHook 0.33.0 ran for 10 minutes without a crash. No other mod tried yet. |
> | **Rosetta 2** | The same two ran there on an earlier version of this fork; not tried again on this one. |
>
> Before, a mod that hooks into WinMac's storage functions stopped the ARM64 engine at the start (`0xc000001d`): it wrote x86 code over ARM64 code. It now finds an x86-64 entry to hook into. No mods are included here: take them from their authors, and keep a copy of your saves. In our earlier sessions on Rosetta 2, Kerosene's *Body Shape* and *Unlimited Nitrous* came just before crashes: leave them off.
>
> ### What v0.1.20 brings to M1 and M2
>
> From upstream ([full notes](https://github.com/sahib453/WinMac/releases/tag/v0.1.20)); all of it is in this version too. The *Recommended config* below was measured on v0.1.18.
>
> - **On by itself:** power lines without dark dots, better generated frames in SDR, a faster *No rays* lighting pass, GPU fences kept alive until they are used, smaller fixes for saves, controls and the map. On **M1** the newer frame generation is on too (upstream measured 0.95 ms a frame against 1.71 on an M1 Max), and two more shader clean-up passes.
> - **Worth trying on M1/M2, off by default** (page *All switches*, one at a time): `WINMAC_IDLE_TEXTURE_MEMORY=60` gives unused texture memory back (for 16 GB), `WINMAC_SHADER_CLEAN_PASSES=223` on M2 (the passes M1 now has), `WINMAC_LDS_WAITS=1` and `WINMAC_LANE_BRANCHES=1` (less GPU waiting), `WINMAC_METAL_DISCARD_LOADS=1` (less loading around drawing), and `WINMAC_MIP_GUARDS=1`, `WINMAC_WAIT_EVENTS=1`, `WINMAC_TEXTURE_ROOM=1` (against crashes).
> - **Not for these Macs:** *PS5 Pro look* and *Full detail sun shadows* cost GPU time and are meant for M5/M6 or 24 GB and more.
>
> New in this fork since v0.1.19:
>
> - **Controls that lag or stay held at 100 % CPU** (27 Dec 2026, `WINMAC_INPUT_PRIORITY=1`, *Controls first* on the page *All switches*, off by default). Every key and controller report passes through one thread of Wine that ran behind the game's own 13 job threads: with every core busy it waited its turn while the frame rate held. With the switch it answers first. In our offline test on an M2 Pro with all cores busy, its longest answer went from 26-202 ms to 0.25 ms at most, and the busy threads got through about the same work. **Not measured in play yet:** tell us if it helps you. Wine is built again for it: run the setup scripts of [Update](#update-this-fork).
> - **Controller input that arrives seconds late** (27 Dec 2026, always on; WinMac's pull request #695): Wine kept every unread controller report, one for each axis that moved, so with two sticks moving the queue could grow and the game got older and older input, such as a shot that comes a couple of seconds after the trigger. Now at most 32 wait, and the axes of one reading are one report. Its author measured it fixed on an M4 Pro under Rosetta; on the native ARM64 engine it is **not measured in play yet**. Wine is built again for it: run the setup scripts of [Update](#update-this-fork).
> - **Choice of frame generator:** WinMac (MetalFX), ZverDVD's or MetalDuck's, each with its own options. Generated frames do not count as real fps.
> - **Ray tracing in one card** (28 Dec 2026, *Settings → Ray tracing*): *No rays*, *Light rays*, *Enhanced* and *Complete rays*, with what makes rays heavy. **Enhanced** has a quality control from 5 to 100: see [below](#pick-how-much-ray-tracing-you-want). New: only a few short sessions so far.
> - **Ray structures built side by side** (`WINMAC_MTL4_RT_M3_SPLIT=1`, part of *Complete rays*): in busy moments on an M2 Pro, 5.4 ms a frame where 8.6 was expected.
> - **Quick shots count** (28 Dec 2026): a trigger pulled and let go between two frames is no longer missed. In our test at 14 frames a second 13 of 13 pulls arrived, before 3 of 13.
> - **31 of WinMac's open pull requests** that suit M1 and M2, nearly all as switches that are off: #430 #451 #482 #554 #561 #621 #646 #648 (part) #653 #654 #695 #698 #723 #761 #762 #763 #764 #767 #786 #787 #788 #790 #793 #794 #813 #815 #816 #828 #830 #834 #842. Thanks to their authors.
> - **MetalDuck can make more than one frame** between two real ones, and keep text and the map whole (after [Silvex](https://github.com/zidhuship/silvex), GPL-3.0). Under about 20 real fps generated frames still break up in motion and add delay: leave frame generation off there.
> - **Render scale** never goes under a third of the output: past that MetalFX and FSR 4 do not run, and edges shook.
> - **Merged world** (`WINMAC_METAL_RT_WORLD=1`, experimental): traces the largest standing objects as one structure. **Leave it off:** it was faster in our offline tests, but in play on an M2 Pro we measured no gain.
> - **Advanced graphics** now reach the game's settings in memory; before, some of them had no effect.
>
> ### What this fork adds
> - **Real hardware rays on M1/M2.** Upstream's Metal 4 queue cannot build ray structures on Apple 7/8, so rays hit nothing: fast, but rooms are lit sky-blue or purple by day. `WINMAC_MTL4_RT_M3=2` builds them on a Metal 3 queue (*Settings → Ray tracing*: *Right light indoors → On, batched*). `WINMAC_MTL4_RT_M3_LEAN=1` leaves out about three quarters of those builds' barriers.
> - Speed-ups ported from ZverDVD (GPL-3.0), each a switch: *Settings → More FPS* and *Memory and loading*.
> - **Game graphics** tab: settings of the game's own file its menus do not show (grass, small-object culling, water reflections...).
> - More output sizes (16:9 and 16:10), a frame-rate limit, render scale down to 33%, 5% steps for density and draw distance, an **Edge** scaling filter.
> - `WINMAC_NO_HANG_WATCHDOG=1`: long world loads on slow Macs no longer end in the title's own watchdog crash.
> - Native ARM64 (CrossArch): `WINMAC_ARM64_MSC=rosetta` converts shaders with the same converter as Rosetta (fixed GPU failures with rays).
>
> ### Recommended configs
>
> **Use the page *Configs M1-M2* in the app.** Pick your chip, its GPU cores, its memory, ray tracing on or off and your screen, and press *Use this*. Your controls, mods, game and folders stay, and your earlier settings are kept to go back to. You can also save your own there, copy one as text for a friend, or paste theirs. Each says the real fps to expect and whether we **measured** it or **estimated** it.
>
> | Level | What it is |
> |---|---|
> | **Most FPS** | Gives up picture for speed: smaller, fewer people and cars, seen less far |
> | **Fluid** | The one to start with: fast and clear |
> | **Balanced** | Sharper, a little slower |
> | **Sharp** | The sharpest this chip carries |
>
> Real fps, in the order Most FPS / Fluid / Balanced / Sharp. **Bold: measured** on the fixed 60-second route, on foot and then driving (the average of each run; the slowest twentieth of the time was 1 to 2 fps lower). The rest are **estimates**. The game itself stops at 30.
>
> | Chip | GPU cores | Memory, GB | RT on | RT off |
> |---|---|---|---|---|
> | M1 | 8 | 16 | 13–19 / 11–16 / 10–16 / 10–15 | 13–19 / 11–16 / 10–16 / 10–15 |
> | M1 | 7 | 16 | 12–18 / 10–15 / 10–14 / 9–14 | 12–18 / 10–15 / 10–14 / 9–14 |
> | M1 Pro | 14 | 16 | 17–25 / 14–21 / 14–21 / 13–20 | 17–25 / 14–21 / 14–21 / 13–20 |
> | M1 Pro | 14 | 32 | 14–20 / 12–17 / 11–16 / 10–14 | 16–24 / 13–20 / 13–19 / 12–17 |
> | M1 Pro | 16 | 16 | 18–27 / 15–23 / 15–22 / 15–21 | 18–27 / 15–23 / 15–22 / 15–21 |
> | M1 Pro | 16 | 32 | 15–22 / 12–19 / 12–17 / 10–16 | 17–25 / 15–21 / 14–21 / 13–19 |
> | M1 Max | 24 | 32, 64 | 17–26 / 15–22 / 13–19 / 13–19 | 21–30 / 18–26 / 16–23 / 15–22 |
> | M1 Max | 32 | 32, 64 | 20–30 / 17–25 / 15–23 / 15–22 | 24–30 / 21–30 / 19–28 / 18–26 |
> | M1 Ultra | 48 | 64, 128 | 16–24 / 14–20 / 12–18 / 12–18 | 19–28 / 17–24 / 15–22 / 14–21 |
> | M1 Ultra | 64 | 64, 128 | 16–24 / 14–20 / 12–18 / 12–18 | 19–28 / 17–24 / 15–22 / 14–21 |
> | M2 | 8 | 16 | 14–20 / 12–17 / 11–16 / 10–16 | 14–20 / 12–17 / 11–16 / 10–16 |
> | M2 | 8 | 24 | 11–17 / 10–15 / 9–14 / 9–13 | 14–20 / 12–17 / 11–16 / 10–16 |
> | M2 | 10 | 16 | 15–23 / 13–20 / 13–19 / 12–18 | 15–23 / 13–20 / 13–19 / 12–18 |
> | M2 | 10 | 24 | 13–19 / 11–17 / 11–16 / 10–15 | 15–23 / 13–20 / 13–19 / 12–18 |
> | M2 Pro | 16 | 16 | 19–28 / 16–24 / 16–24 / 15–23 | 19–28 / 16–24 / 16–24 / 15–23 |
> | M2 Pro | 16 | 32 | **21–24** / **18–20** / **17–19** / **15–17** | **25–28** / **21–23** / **20–23** / **18–21** |
> | M2 Pro | 19 | 16 | 21–30 / 18–27 / 18–26 / 17–25 | 21–30 / 18–27 / 18–26 / 17–25 |
> | M2 Pro | 19 | 32 | 17–26 / 15–22 / 14–20 / 12–18 | 20–30 / 17–25 / 17–24 / 15–22 |
> | M2 Max | 30 | 32, 64, 96 | 21–30 / 18–26 / 16–23 / 15–23 | 25–30 / 21–30 / 19–28 / 18–27 |
> | M2 Max | 38 | 32, 64, 96 | 24–30 / 20–29 / 18–27 / 18–26 | 28–30 / 24–30 / 22–30 / 21–30 |
> | M2 Ultra | 60 | 64, 128, 192 | 19–28 / 16–24 / 14–21 / 14–21 | 23–30 / 19–28 / 17–26 / 16–24 |
> | M2 Ultra | 76 | 64, 128, 192 | 19–28 / 16–24 / 14–21 / 14–21 | 23–30 / 19–28 / 17–26 / 16–24 |
>
> Estimates take the M2 Pro's runs and scale them by GPU cores. Players of other ports report that twice the cores give about 1.5 times the frames, and that an Ultra is slower than a Max; the low end of each range allows for that. Nobody has checked these numbers on those Macs: tell us yours. Busy places, rooms and fast turns go lower. They are for the native ARM64 engine, not for Rosetta 2.
>
> **RT on, above 16 GB:** real rays, at the *Enhanced* quality of 100. Macs with more than 32 GB run like those with 32: the chip decides, not the memory.
>
> **16 GB:** macOS lets these Macs use about 11.8 GB for graphics, and the game needs nearly all of it. Close other apps.
> - **RT on uses a ray mode of its own,** *16 GB Macs* in *Settings → Ray tracing*. Streets get the whole sky's light, as with rays; rooms get their own light, estimated from the picture. Nothing is kept in memory for rays, and reflections of things outside the picture are missing. Real rays went over the limit here and fell to 3 fps, as a player saw.
> - **It costs nothing here:** *Fluid* on our M2 Pro, told to stay under that limit, ran at 25.5-25.7 fps with 11.1-11.3 GB; RT off ran at 25.1-25.9 fps with 11.5 GB. On the same route 2 % of the picture was nearly black, as with real rays, against 18 % with RT off. We have not looked at rooms by day yet.
> - Our Mac has 32 GB in all, so a real 16 GB Mac may do worse, above all in a long session. Tell us.
>
> That makes 272 configs: 34 Macs, four levels, with and without rays. Macs with 8 GB are not here: 16 GB is the least we support.
>
> Every one of these choices is also a switch of its own in *Settings*: take more picture away, or put it back, one thing at a time.
>
> **The older list below** is from December, before these configs. Tested on our M2 Pro (32 GB) and on a friend's 16 GB Mac: about **20-30 real fps** depending on the scene (our logged sessions, on v0.1.18: 19.9-20.5 fps on average, GPU 49-51 ms a frame, no GPU errors; they also had `WINMAC_METAL_BARRIER_REACH=1`, which we have since taken out because we suspect it in rare GPU faults). Real frames only, frame generation off.
>
> | Where | Setting |
> |---|---|
> | Play | Runtime **CrossArch** (native ARM64), with *Native ARM64: Rosetta's shader converter* on (`WINMAC_ARM64_MSC=rosetta`) |
> | Picture | Output **1152 × 648** (or 1280 × 720), render **54%**, upscaler **FSR 4 Lite (pixel fix)**, scaling filter **Edge**, frame generation **off** |
> | Picture, World, Effects | Lighting **Hardware rays**, crowds **40%**, traffic **40%**, draw distance **70%**, depth of field off, heat haze off, wait for culling off |
> | Game graphics | Anisotropic 16, grass 0.4, small-object culling 3, corner shading samples 1, water reflections low + screen reflections off, ray-traced dynamic shadows off, long shadows off, tinted shadows off, particle shadows off, tree tessellation off, fine volumetric fog off, sharpen 1.0 |
> | More FPS, Memory and loading | Render workers 6, *Rectangles without mesh emulation* on (`WINMAC_METAL_RECT_VERTEX=1`), *Even texture work across threads* on (`WINMAC_METAL_DETILE_BYTES=1`) |
> | All switches | `WINMAC_METALFX_TEMPORAL_CLAMP=1 WINMAC_LIGHTING_QUALITY=2 WINMAC_NO_HANG_WATCHDOG=1` |
>
> On 16 GB keep the launcher's `WINMAC_SET=16gb` (added by itself) and lower draw distance or crowds if the Mac starts swapping.
>
> ### Another Mac: M1 Pro (8-core), 16 GB
>
> Sent by a player on 27 Dec 2026: MacBook Pro 14", M1 Pro 8-core, 16 GB, macOS 27.3.1, native ARM64 engine (CrossArch), in the middle of Vice City, the heaviest part of the map. Their numbers, not measured by us. **Correction:** this Mac was starting upstream's ready-built game program (*Install the engine* in Setup) with this fork's Metal part, so these are **not** results of this fork as a whole; new ones will replace them:
>
> | | fps |
> |---|---|
> | **Real frames** | 12-17.5, mostly steady at **14.5-15.2**, sometimes 20-22 |
> | With frame generation (ZverDVD's) | 24.5-33 shown |
>
> **With this fork's own program** (28 Dec 2026, logs of the same player, 672 × 368 drawn, no rays): **13.8 fps on average** with frame generation off, worst frame 245 ms, no GPU errors, and no late input any more ("solved"). With frame generation on: 13.1, worst frame 668 ms, and shots still came late at times. So on this Mac: *Controls first* on, frame generation off.
>
> Settings: output 1024 × 576 with 33% asked for, which upstream's program does not take (44% is its least): a log from this Mac shows the game drawing 682 × 384. With this fork's program 33% is taken (about 338 × 190): quicker and much softer, so ask for 66% to keep the same picture. Also FSR 4 Lite, no rays, crowds and traffic 10%, draw distance 20%. The processor often sits at 100% there, and then the controls can stop answering: `WINMAC_INPUT_PRIORITY=1` (above) is meant for that, and is **not in this list** because upstream's program does not know it: it has not been tried in full on this Mac yet.
>
> <details><summary>All their switches</summary>
>
> ```bash
> RAYS=0 WINMAC_SET=16gb
> WINMAC_OUTPUT=1024x576 WINMAC_UPSCALER_MODE=33% WINMAC_FIDELITYFX_METALFX=temporal
> WINMAC_METALFX_SHARPNESS=0 WINMAC_METAL_RETINA=1 WINMAC_FSR4=412 WINMAC_FSR4_MODE=lite-pixfix
> WINMAC_METALFX_FG=mvfg WINMAC_METALFX_FG_EVEN=1 WINMAC_METALFX_FG_PROJECT=0
> WINMAC_CROWD_DENSITY=0.1 WINMAC_TRAFFIC_DENSITY=0.1 WINMAC_DRAW_SCALE=0.2
> WINMAC_DEPTH_OF_FIELD=0 WINMAC_SHADOW_26=1
> WINMAC_SUBRENDER_WORKERS=6 WINMAC_DSTORAGE_BATCH=1 WINMAC_AUDIO_CUSHION_MS=20
> WINMAC_METAL_F16_RNE=1 WINMAC_METAL_SINGLE_CLAMP=1 WINMAC_SHADER_CLEAN_PASSES=31
> WINMAC_METAL_GOVERNOR=1 WINMAC_METAL_INIT_PROBE_RAYS=1
> ```
>
> </details>
>
> **Correction, 29 Dec 2026:** this list had `WINMAC_METAL_GOVERNOR=0`, which turns off the guard that gives memory back on 16 GB Macs. If you copied it, **set it to 1**. A player with an M1 Pro and 16 GB ran out of GPU memory; there also keep frame generation off and close other apps. **The game closes when a mission starts, but free roam is fine?** That was the same thing in two more logs of that Mac (`iogpu=8` in the log, 12.8 to 13.2 GB used of 11.8). Try, in this order: other apps closed, frame generation off, *Memory saver* on *Most FPS*, and *Faster meshes* off (it holds 384 MB; without it the game is slower). Not confirmed as a cure yet.
>
> ### Upscaler and scaling filter: what they are and which to pick
>
> The picture goes through two separate steps, set in two separate places:
>
> 1. **Upscaler** (Picture → *Upscaler*): the game draws at the *render* size (54% of 1152 × 648 is about 624 × 352) and the upscaler rebuilds it at the *output* size, using earlier frames and motion vectors. This is where the speed comes from: the GPU shades about 3.4 times fewer pixels.
> 2. **Scaling filter** (Picture → *Scaling filter*): the finished output picture is then stretched to your window or screen (for example 1152 × 648 to a 3024 × 1890 Retina screen). It does not add detail; it only decides how clean that last stretch looks.
>
> **Upscalers, as seen on our M2 Pro:**
>
> | Upscaler | What it is | On M1/M2 |
> |---|---|---|
> | **FSR 4 Lite + pixel fix** (recommended) | AMD's FSR 4 machine-learning upscaler, light INT8 model, plus the port's fix: a wider filter where the history is thrown away, so edges that just appeared (turning the camera, things moving in front) do not show as blocky pixels | Best picture for its cost; the one we play with. Needs FSR 4 installed (Setup → FSR 4). |
> | **FSR 4 Lite** | The same model without the fix | Same speed; can show blocky pixels where the picture changes fast. Use it if the pixel fix looks too soft to you. |
> | FSR 4.1.1 full / exact / lossy | The bigger model | More GPU time: too heavy for M1/M2 at these frame rates. |
> | FSR 4 reduced grid (`-rg`) | Lite or full on a reduced grid, lossy | Not tested by us. |
> | **MetalFX temporal** | Apple's temporal upscaler, built into macOS | A little lighter, nothing to install, softer picture with more shimmer than FSR 4. The safe choice if FSR 4 gives trouble (freezes, GPU faults, memory on 16 GB). |
> | MetalFX spatial / Bilinear | Single-frame scaling, no history | Fastest, clearly blurrier. Last resort. |
>
> Our own A/B (18 Dec, older build, not the same output size, so only a hint): MetalFX 736 × 416 → 1280 × 720 ran at 13.6 fps; FSR 4 Lite 1120 × 624 → 1920 × 1080 at 11.1 fps, and we kept FSR 4 for its picture. At the same render size FSR 4 Lite costs only a little more than MetalFX.
>
> **Scaling filters:**
>
> | Filter | What it does | Notes |
> |---|---|---|
> | **Edge** (recommended) | Our own edge-following scaler: one pass that follows the local edge over 12 taps, and a single bilinear tap where the area is flat | Sharp, clean edges without MetalFX's over-sharpening. Upstream measured 0.7 ms a frame less than MetalFX on an M4 Pro. On our M2 Pro: same fps as before within noise (15.5 vs 16.0 fps, GPU 64 vs 66 ms), and a slightly cleaner picture. Metal 4 path and SDR only (it falls back to MetalFX otherwise). |
> | MetalFX | Apple's spatial scaler, with a copy before and a full-screen pass after it | Sharper, can look over-sharpened; about 1 ms a frame (twice with frame generation). |
> | Linear | Plain bilinear | Cheapest; a bit soft. WinMac's default on M1/M2. |
> | Nearest | Copies pixels | Blocky, uneven edges unless the screen is a whole multiple of the output size. |
>
> **Why this combination:** a low render size (54%) is the biggest speed-up on a GPU this busy; FSR 4 Lite with the pixel fix gives back the most detail from it with the fewest artefacts; Edge stretches the result to the screen cleanly for almost nothing. Remember that the upscaler and frame generation chosen in the in-game F10 menu win over the launcher: leave F10's upscaler on *default*.
>
> ### The ray-tracing problem on M1/M2, and the fix we are working on
>
> **The problem.** M1 and M2 (Apple GPU families 7 and 8) have no ray-tracing hardware: Metal runs rays in software there. Upstream WinMac builds the game's ray structures on the Metal 4 queue, and on these chips Metal 4 cannot build them: the builds do nothing and the structures stay empty. Every ray then misses everything. That is why the config above is fast, but it is also why **interiors look wrong by day**: rooms, shops and bathrooms get blue, purple or white blotches, because every ray "sees the sky" through walls and roofs. Outdoors it mostly looks right.
>
> **The fix.** `WINMAC_MTL4_RT_M3=2` builds the ray structures on a Metal 3 queue, where M1/M2 can build them. Rays now hit real geometry: interiors are lit correctly, reflections and shadows are real.
>
> **The cost.** Real rays are real work for a GPU without ray-tracing hardware: building the structures (~6 ms a frame) plus the tracing itself in software. On our M2 Pro the same settings go from about **20 fps** (empty rays) to about **14 fps** (real rays), GPU ~50 → ~70 ms a frame. We are working on bringing that cost down (fewer and grouped build passes, faster tracing that keeps the picture exact), measured one step at a time. `WINMAC_MTL4_RT_M3_LEAN=1` is the first step: it leaves out about three quarters of the build barriers.
>
> #### Pick how much ray tracing you want
>
> *Settings → Ray tracing*, the first card (changes count from the next start):
>
> | Choice | What you get |
> |---|---|
> | **No rays** | The fastest. Light indoors and reflections are estimated from the picture. |
> | **Light rays** | Rays that find nothing on M1/M2: quick, but sky-coloured rooms by day. |
> | **16 GB Macs** | Streets with the whole sky's light, rooms with their own light, no scene in memory. The *Configs M1-M2* for 16 GB turn it on. |
> | **Enhanced**, 10-100 % | From real reflections with estimated light (10) to nearly the look of complete rays (100). |
> | **Complete rays** | Everything real, with the fix above. The heaviest. |
>
> What Enhanced leaves out as the number falls. The last two columns are an offline test on a real street scene, near world only, not frame rates:
>
> | Level | Rays go past | Time tracing | Rays that still hit the same place |
> |---|---|---|---|
> | **100 Best** | objects under 0.5 m | -7 % | 99.9 % |
> | **75 High** | under 1.3 m; bounced light also past the far world | -12 to -16 % | 97-98 % |
> | **50 Medium** | under 3.75 m (people, furniture); light from rays is capped | -15 to -22 % | 91-96 % |
> | **25 Low** | under 6.6 m | about -29 % | 88-89 % |
> | **10-20**, 10 is *Minimum* | as Low, and bounced light is an estimate; reflections stay real | not measured | not measured |
>
> People and plants are also brought up to date less often: every second time, under 60 every fourth. Played only for a few minutes so far ([numbers](#measured-on-v0120-m2-pro-32-gb)), and we have not compared the levels in one place yet: tell us how rooms and reflections look on your Mac.
>
> #### Measured on v0.1.20 (M2 Pro, 32 GB)
>
> Our own play sessions, frame generation off. Different routes, so compare with care:
>
> | Rays | Output, render | Real fps, average | GPU a frame |
> |---|---|---|---|
> | No rays | 1280 × 720, 50 % | 18.7 | 54 ms |
> | Complete rays | 1280 × 720, 50 % | 12.6 | 84 ms |
> | Complete rays | 1920 × 1080, 44 % | 11.7-12.6 | 75-89 ms |
> | Enhanced at 100 | 1280 × 720, 55 % | 17.1 (2 minutes) | 51 ms |
> | Enhanced at 50 | 1280 × 720, 55 % | 14.3 (30 seconds only) | 68 ms |
> | Enhanced at 5 | 1280 × 720, 55 % | 16.3 and 17.4 (40 seconds each) | 58-64 ms |
> | Enhanced at 5 | 1664 × 936, 44 % | 13.4 | 76 ms |
> | Enhanced at 5 | 1920 × 1080, 44 % | 14.0 (90 seconds) | 74 ms |
>
> **On v0.1.21 with *Faster meshes*** (28 Dec 2026, Enhanced at 100):
>
> | Output, render | Frame generation | Real fps, average | GPU a frame | Session |
> |---|---|---|---|---|
> | 1920 × 1080, 44 % | off | 15.8 (13.5 without *Faster meshes*) | 63 ms (74) | 21 minutes, on and off by turns |
> | 1664 × 936, 44 % | off | 19.6 | 51 ms | 8 minutes, one place, turning the camera; every other 15 seconds part of the rays was left out for a test |
>
> In that last session the frame went from 36 to 75 ms with where the camera looked. Leaving out every ray saved only 5 and 10 ms of it (two tries): most of the cost of turning is the amount of world that has to be drawn.
>
> #### Ray tracing at about 20 real fps on an M2 Pro
>
> Our own setup since 29 Dec 2026: *Enhanced* at 100 with *Lighter rays outdoors → Streets keep reflections*, *Faster meshes* and *Lighter shaders* on, FSR 4 Lite (pixel fix), frame generation off, crowds and traffic 40 %, draw distance 50 %. Two sessions in the streets, different routes, **no room entered in either**, no GPU errors:
>
> | Output, render | Real fps, average | On foot / driving | Frames in time | Session |
> |---|---|---|---|---|
> | 1920 × 1080, 42 % | **20.1** | 20.2 / 19.4 | 98 % of the time at 60 ms or less | 10 minutes, mostly on foot |
> | 1664 × 936, 44 % | **17.7** | 16.2 / 18.6 | 71 % at 60 ms or less, 88 % at 70 | 12 minutes, mostly driving |
>
> **In rooms expect less.** With choice 2 and the same rays indoors, one flat ran at 12 to 19 fps. Going into a building can still stop the picture for about 0.3 seconds, and turning the camera towards a busy view still costs fps.
>
> **By hand.** The card sets the first two of these; the others go on the page *All switches*:
>
> ```
> WINMAC_MTL4_RT_M3=2
> WINMAC_MTL4_RT_M3_LEAN=1
> WINMAC_METAL_NULL_GUARD=1
> WINMAC_METAL_INIT_PROBE_RAYS=1
> WINMAC_FSR4_MTL4_INLINE=0
> ```
>
> (`WINMAC_FSR4_MTL4_INLINE=0` only with FSR 4: in line on the Metal 4 queue the GPU faulted as the world appeared. If FSR 4 then freezes for ~4 s again and again, seen upstream on a 16 GB Mac (#452), use MetalFX and drop that line.) The check: walk into a shop by day; no sky-coloured blotches. To go back to the fast config, remove these lines.
>
> **Do not combine with the fix on M1/M2** (fatal GPU faults or a wrong picture on our M2 Pro): `WINMAC_METAL_RT_TOP_REFIT`, `WINMAC_METAL_RT_SKIP_STATIC_TLAS`, `WINMAC_METAL_RT_FAST_TRACE=1` (yellow-green interiors), `WINMAC_METAL_RT_COALESCE_CALLS`, `WINMAC_METAL_COPIES_IN_COMPUTE`, `WINMAC_METAL_NOFENCE`. Black flicker or coloured noise on textures: put *Texture levels to skip* (`WINMAC_METAL_TEX_MIP_DROP`) at 0 and take out `WINMAC_TITLE_GI=0`, which older 16 GB configs carry.
>
> **Other starting points** (Settings in WinMac.app)
>
> | Mac | Start from | Then |
> |---|---|---|
> | **16 GB, lowest load** | Play → *Cool and quiet* (sets `WINMAC_SET=16gb`) | Output 1280 × 720, render 50%, crowds/traffic 20-30%, draw distance 50%, Lighting *No rays (fill)*. Close other apps. |
> | **Upstream v0.1.19, no fork switches** (measured on that version) | CrossArch, 1280 × 720, render 54%, FSR 4 Lite (pixel fix), Hardware rays (empty rays) | M2 Pro 32 GB: 17.2 real fps, GPU 59 ms. |
>
> The upscaler and frame generation chosen in F10 win over the launcher: leave F10's upscaler on *default* to use the launcher's choice.
>
> **Known problems**
> - **A rare GPU fault** on M1/M2 (`iogpu=3` or `iogpu=11` in the log): the game stops and the whole screen can freeze for some seconds. On our M2 Pro, 6 of 131 starts ended in one just as the world appeared, with and without the ray fix; it can also come later. A player had GPU errors on an M1 Pro with 16 GB too. **We do not know the cause yet.** Save often, and just start again. With FSR 4 keep `WINMAC_FSR4_MTL4_INLINE=0`: fewer of our starts failed with it (2 of 92, against 4 of 39). To help find it, set `WINMAC_PROGRAM_NAMES=1` and *Keep a log of each session*: since 28 Dec the log names the compute programs of the work that hung ("begun, never ended").
> - Native ARM64 (CrossArch): pipeline preparation crashes or stalls at the same pipeline (seen on a 16 GB M2 Pro with Apple's standalone converter in /usr/local/lib): turn on **Native ARM64: Rosetta's shader converter** (`WINMAC_ARM64_MSC=rosetta`), or play on Rosetta 2. On Rosetta, a crash while *Preparing shaders*: `WINMAC_NATIVE_PREBUILD=0`.
> - The first Play right after the shader pack can end without the game starting ("View Log"): close WinMac, end leftover `wine` processes (or restart the Mac), and press Play again.
> - Benchmark scenes (Benchmarks page) can hang the GPU on M2 with hardware rays right after the scene teleports. Use No rays for scenes.
> - Generic USB PS2-style pad (0079:0006) with crossed right stick: `WINMAC_PAD_RIGHT_SWAP=1 WINMAC_PAD_R1_FIRE=1` (page *All switches*).

---

## Documentation

| Guide | What it covers |
|---|---|
| **[Tuning guide](docs/tuning.md)** | Every setting worth changing before and during play: the F10 menu, `settings.ini`, rays, memory presets, the frame-rate counter |
| **[Mac reference](docs/macos.md)** | Controls, game controllers, Wine patches, Metal and Rosetta problems and the switches that fix them |
| **[Native ARM64 (optional)](docs/macos-arm64.md)** | Guided setup (`tools/macos/setup-arm64.sh`) for running natively on ARM64 Wine 12 + ARM64EC (CrossArchitecture.framework or FEX) on macOS 27+ |
| **[Benchmark scenes](docs/scenes.md)** | What a benchmark scene is, how to run one, and how WinMac checks it |
| **[Architecture](docs/architecture.md)** | How the loader, runtime, GPU layer and shader translator fit together |
| **[Asset policy](docs/asset-policy.md)** | What may and may not be committed |
| **[Developing](DEVELOPING.md) / [Contributing](CONTRIBUTING.md)** | Building, tests, the rules for a change |

---

## Requirements

- Apple Silicon Mac (M1 or newer), macOS 15 or newer. Measured mostly on a Mac mini M5 Pro with 24 GB.
- Rosetta 2 (`softwareupdate --install-rosetta`).
- For the ready-built engine that WinMac.app installs: 4 GB of free disk space.
- To build it yourself instead: the Xcode command line tools, [Homebrew](https://brew.sh) and about 15 GB. The first `./setup.sh` run takes about an hour.
- Apple's **Game Porting Toolkit 4.0 beta 3 or newer** (the `.dmg`, left unopened in `~/Downloads`).
- When you build it yourself: an `x86_64-w64-mingw32` C compiler for the Windows side of the Metal bridge (`brew install mingw-w64`, or llvm-mingw).
- Your own copy of the title, in its original folder layout.

## Start with the macOS launcher

[Download WinMac for Apple Silicon](https://github.com/sahib453/WinMac/releases/latest). Choose the **WinMac-v…-macOS-arm64.zip** asset for the prebuilt launcher. GitHub’s automatic source archives only include the source files. Read **START HERE.txt** after extracting the ZIP.

If your download includes **WinMac.app**, extract the whole folder to a writable location and keep the app beside `setup.sh`. A source checkout can build the app first with **Build Launcher.command** once the Xcode Command Line Tools are installed.

WinMac checks GitHub for a newer stable release when it opens. If GitHub doesn’t answer, it checks the Radicle mirror and installs only a release signed by the maintainer, after building the launcher on your Mac (a few minutes). Choose **Update & Restart** to download and verify the release, update the launcher and sources, and rebuild the Metal bridge if installed. Finish setup or stop the game first. **Later** dismisses the offer. To retry, use **WinMac → Check for Updates…**. If the shader translator changed, expect another shader warm-up on the next game start.

Updates keep your settings, Wine prefix, saves and logs. Saves, F10 settings and controls are in one **saves folder** outside every Wine prefix (`~/Library/Application Support/WinMac/Saves`), shared by Rosetta 2 and Native ARM64 Wine. **Setup → Saves** shows it and moves it to another folder; the first start brings in the saves already in your Wine prefixes and leaves those copies in place. When two copies differ, the newest saves are used and the other copy is kept in the folder's `Backups`. To keep saves inside the Wine prefix instead, set `WINMAC_SAVES_FOLDER=0`. ZIP installations keep replaced files in a hidden `.winmac-backup-*` folder. Git checkouts update only when tracked files are clean and the current branch can fast-forward to the release tag.

**If macOS cannot verify the developer**, open WinMac.app once and dismiss the warning. This preview is not notarized. Only proceed if you trust the source and are confident the files are intact. Go to **Apple menu → System Settings → Privacy & Security → Security**, find WinMac and click **Open Anyway**. Authenticate if asked and confirm **Open**. This creates an exception for WinMac. If macOS reports malware or damage, stop. See [Apple’s guidance](https://support.apple.com/en-us/102445) and [START HERE.txt](START%20HERE.txt).

WinMac.app always uses native Metal. On a fresh installation the **Setup** page leads you through four steps:

1. **Check this Mac**: chip, memory, free space and Rosetta 2.
2. **Get Apple’s Game Porting Toolkit**: only Apple may hand it out, so you download the `.dmg` yourself with a free Apple Account and leave it in Downloads. WinMac finds it there.
3. **Install the engine**: Wine, WinMac and the Metal bridges come ready-built from the release of the same version. It takes a few minutes and 4 GB, and needs no Homebrew or Xcode tools. **Build it from source instead** runs `setup.sh`, which takes about an hour and 15 GB.
4. **Choose your game**: pick or drop the folder that holds your own copy. WinMac finds the right `.exe` in it.

Setup saves a log in `bench-logs/`, and a step that stops can be started again. Native ARM64 Wine (recommended on macOS 27 or newer) and FSR 4 are further parts on the same page. ARM64 Wine comes ready-built like the engine and needs 4 GB and the Game Porting Toolkit 4.0, beta 4 or newer; FSR 4 is compiled on your Mac, so it needs Apple’s developer tools. Once ARM64 Wine is installed the app uses it by default, and Rosetta 2 can be chosen again under **Settings → Speed and memory → Wine runtime**. An update of the app offers its own ready-built engine again; an engine built from source is rebuilt as before.

Once setup finishes, open **Play** and choose how the game should run. One of the three choices, **More fps**, **Balanced** or **Best picture**, is recommended for your Mac and set on a new installation; each shows what it changes first and can be undone. The **Tuning guide** page says what to try next. On native Metal, press **F10** or **fn + F10** in game for quick settings. Read step 5 below before the first launch.

## Quick start

1. **Get Apple's Game Porting Toolkit** `.dmg` from [developer.apple.com](https://developer.apple.com/games/game-porting-toolkit/) (any Apple account) into `~/Downloads`.
2. **Build everything**: Wine, D3DMetal, WinMac and the Metal bridge. About an hour the first time; finished steps are skipped when you run it again.
   ```bash
   ./setup.sh
   ```
3. **Open WinMac.app** in the WinMac folder. Choose your own game’s `.exe` outside the repository, review the launch options and click **Play game**. If the executable is in a subfolder, select the main game folder under **Setup**. Skip to step 5 for the first start.

   Already set up? Double-click **Build Launcher.command** in Finder to build or update the app by itself. Keep the app beside `setup.sh`. You can drag it to the Dock. It saves your choices locally, passes the game folder directly to Wine and leaves `winmac.toml` alone. **Default** follows the launch scripts and game settings. **All switches** explains every switch of the scripts and guides. **Log** shows recent output and a copyable command. Turn on the log under **Settings → Game** to keep the full log in `bench-logs/`.

   **For command-line play**, setup makes `winmac.toml` from `winmac.example.toml`: set `game_dir` in it to your game folder (outside this repository). `tools/macos/winmac.sh config` shows what was read.
   The patches WinMac places in the title's code (the streaming pager, mip streaming, the recording threads, the lookup guard and others) take their offsets from tables built in for the supported build; every patch compares the bytes it replaces first, so another build is left as it is. A **title profile** (a TOML file of those offsets, `crates/winmac-core/src/profile.rs`) takes their place where it has a section, You need none to play. Name one with `title_profile` in `winmac.toml` (or `WINMAC_TITLE_PROFILE`), or put it in `<data_dir>/profiles/`; the start-up line `title profile` says whether it was found and matches your executable, and each patch's line says `from the profile` or `built in`.
4. **Play on the native Metal backend** with the measured defaults:
   ```bash
   tools/macos/repro-native.sh "/path/to/<title executable>.exe"
   ```
   Or keep a log of the session in `bench-logs/<name>.log`:
   ```bash
   WINMAC_GAME_EXE="/path/to/<title executable>.exe" tools/macos/play-logged.sh mysession
   ```
5. **Wait for shader preparation.** On the first native Metal launch, WinMac translates the shader pack before starting the game automatically. This can take several minutes. Subsequent launches reuse the cache. Metal builds pipelines as you play, so new effects can still cause short pauses.

Using an AI agent? Point it at [AGENTS.md](AGENTS.md): it has the setup, the run command, the defaults and what to tell you about the first run.

`tools/macos/play-main-mac.sh "<title executable>"` alone runs the D3DMetal path, which has no Metal ray tracing.

---

## Shader preparation

The launcher’s **Shader cache** setting defaults to **Automatic**. WinMac reads
`shaders.rpf` beside the executable when needed. It skips the scan after a successful
pass for the same pack revision, translator and translation settings. A missing
pack or failed automatic pass falls back to in-game translation. Unsupported
shaders and runtime variants may still need work during play.

| Setting | Environment | Behavior |
|---|---|---|
| Automatic | `WINMAC_PREWARM=auto` | Prepare when needed, then launch |
| Rescan before launch | `WINMAC_PREWARM=1` | Recheck the pack even if already prepared |
| Prepare only | `WINMAC_PREWARM=only` | Recheck the pack and exit before gameplay |
| Prepare all | `WINMAC_PREWARM=pipelines` | Also make every Metal pipeline of the pack, then exit |
| All pipelines before launch | `WINMAC_PREWARM=full` | The same, then launch |
| Off | `WINMAC_PREWARM=0` | Skip preparation and use existing cache entries |

To prepare shaders separately, use the same graphics settings as for play.

```sh
WINMAC_PREWARM=only tools/macos/repro-native.sh "/path/to/game.exe"
```

Closing the progress window leaves preparation running. `WINMAC_PREWARM_WINDOW=0`
hides it. `WINMAC_PREWARM_JOBS` sets the worker count (default 4).

Automatic preparation makes the compute pipelines and leaves the graphics ones to
gameplay, so the first drive through a new place stutters. **Prepare all**
(WinMac.app: **Settings → Speed and memory**) makes those too. It takes a few
minutes and about 1.7 GB of disk; `docs/tuning.md` has the numbers.

When updating an existing build, rebuild the bridge before running.

```sh
sh tools/macos/metal-bridge.sh target/metal "$(brew --prefix)/bin/x86_64-w64-mingw32-gcc"
```

## Tune before you play

Everything below has a working default; change it only if your Mac or your taste differs. Full details: **[docs/tuning.md](docs/tuning.md)**.

| What | How | Default |
|---|---|---|
| **Settings menu over the game** | **F10** (fn+F10 on a Mac keyboard), or a pad's **View + Menu** together | on (`WINMAC_SETTINGS_MENU=0` turns it off) |
| **Skip intro** | **WinMac.app → Settings → Game → Skip intro**, or `WINMAC_SKIP_INTRO=1` before launch | off |
| **Ray-traced lighting** | `RAYS=compute` before the launcher: the title's own ray programs. No shader files are needed. See [Lighting modes](#lighting-modes) for every mode, its command and which to choose | off: the stand-in lighting |
| **Aspect ratio** (native Metal) | **Settings → Aspect ratio** in WinMac.app. Select **Stretch to fill** or set `WINMAC_METAL_ASPECT_16_9=0` to use the whole screen. | Fit 16:9 with black bars where needed |
| **Render quality** | **Settings → Render quality** or `WINMAC_UPSCALER_MODE=quality` for the game’s original render size | Balanced (58%) |
| **Single game effects** | `WINMAC_TITLE_SET="volumetrics_quality=0,shadow_soft_shadows=0"` writes single settings of the game over its own preset; `WINMAC_TITLE_DUMP=1` logs every name and value. Unknown or bad entries are logged and ignored. Effects not checked in play | the game’s own |
| **Output size** | `WINMAC_OUTPUT=1280x720` (or `1664x936`) | the title's own, 1920x1080 |
| **Frame generation** | F10 > Frame generation (MetalFX, macOS 26 or newer), or `WINMAC_METALFX_FG=0` | on |
| **Adaptive frame generation** | F10 > Speed > Steady frame rate (60, 80 or 120 a second), or WinMac.app > Settings > Picture. An even rate while the game's own goes up and down. Applies to: Apple family 10 (M5), measured on M5 Pro only | off |
| **3x or 4x frame generation** | F10 > Speed > Frame generation multiplier, or WinMac.app > Settings > Picture. Smoother, with more delay. Applies to: Apple family 10 (M5), measured on M5 Pro only | 2x |
| **HDR** | F10 > HDR page: on or off, brightness, dark areas and more, or `WINMAC_HDR=1` | off |
| **Mouse look** | Click the window to capture the mouse; **F6** or **Option+Esc** releases it. F10 > Mouse look speed | on |
| **Full statistics panel** | F10 > Stats, or **F11**. Frame times, what holds the rate back, processor, graphics, memory and loading. Its background, size and place can be changed there, size and place also with the mouse (F6 frees it) | off |
| **Frame-rate counter** | F10 > Stats > Small counter, or `WINMAC_METAL_FPS_OVERLAY=0` | on |
| **16 GB Macs** | `WINMAC_SET=16gb` before the launcher | Macs with 32 GB or less automatically give empty Metal heaps back past 45 % of memory (not a cap) |

Examples:

```bash
# Keep 16:9 in fullscreen and windowed mode (default)
WINMAC_METAL_ASPECT_16_9=1 tools/macos/repro-native.sh "/path/to/<title executable>.exe"

# Stretch the image to fill the entire window or screen
WINMAC_METAL_ASPECT_16_9=0 tools/macos/repro-native.sh "/path/to/<title executable>.exe"

# A 16 GB Mac:
WINMAC_SET=16gb tools/macos/repro-native.sh "/path/to/<title executable>.exe"
```

A `WINMAC_*` variable you set before a launcher wins over the launcher's default. Every F10 change is saved at once to `settings.ini` beside your saves and is read again at the next start; an option set there (not `default`) wins over its `WINMAC_*` variable, except `WINMAC_METALFX_FG`, `WINMAC_METALFX_FG_FACTOR`, `WINMAC_METALFX_FG_TARGET`, `WINMAC_METALFX_FG_CLEAN` and the screen effect switches (`WINMAC_VIGNETTE`, `WINMAC_DARK_EDGES`, `WINMAC_DEPTH_OF_FIELD`, `WINMAC_HEAT_HAZE`, `WINMAC_AIM_VIGNETTE`), which win when you set them.

## Lighting modes

**Hardware ray tracing with balanced rendering.** Replace the example path with the executable from your own copy.

```bash
RAYS=1 WINMAC_UPSCALER_MODE=balanced tools/macos/repro-native.sh "/path/to/<title executable>.exe"
```

This keeps 1920×1080 output and renders at 1120×624 internally. Fine details can look softer. Set `WINMAC_UPSCALER_MODE=quality` to restore the game’s render size.

The native Metal launchers take the lighting from `RAYS`, set in front of the command. Each line runs as written; put the path of your own copy's executable in place of `/path/to/<title executable>.exe`.

| Lighting | Command |
|---|---|
| **Stand-in lighting** (the default): the title's translated shaders with an even fill light in place of its rays; flat, above all at night | `tools/macos/repro-native.sh "/path/to/<title executable>.exe"` |
| **The title's own ray-traced lighting from its own programs** (`RAYS=compute`): lamps, headlamps and windows light their surroundings, with shadows and reflections. The title's structure builder and ray programs run as translated compute. No extra files are required | `RAYS=compute tools/macos/repro-native.sh "/path/to/<title executable>.exe"` |
| **Metal hardware ray tracing** (`RAYS=1`) translates the title's own ray programs to Metal ray queries over Metal acceleration structures. No shader files are needed. The first launch compiles shaders and may show missing effects. | `RAYS=1 tools/macos/repro-native.sh "/path/to/<title executable>.exe"` |
| **Experimental hybrid tracing** (`RAYS=hybrid`) runs one screen-probe pass in compute and keeps the remaining hardware replacements. It pays for both structure builders. | `RAYS=hybrid tools/macos/repro-native.sh "/path/to/<title executable>.exe"` |
| The stand-in lighting even with replacements in place | `RAYS=0 tools/macos/repro-native.sh "/path/to/<title executable>.exe"` |

**Hardware rays.** Run `RAYS=1` on the native Metal backend. Allow shader preparation to finish before measuring. The title's ray programs trace by their own translation (`WINMAC_RAY_QUERIES`, [tuning](docs/tuning.md)); the Series S profile is covered, the Series X profile only in part. To use replacement shaders of your own, give their folder: `WINMAC_SHADERS_DIR=/path/to/folder`, then run `tools/macos/winmac.sh --version` to compile them ([format](shaders/replace/README.md)). A folder given also selects hardware rays without `RAYS=1`.

**Your own shaders.** WinMac ships no title shaders. `WINMAC_SHADERS_DIR=/path/to/folder` gives a folder of [replacement shaders](shaders/replace/README.md) of your own: the build compiles it, `RAYS=1` takes its tracing replacements and `RAYS=compute` its eight compute helpers, where it has them.

```bash
WINMAC_SHADERS_DIR=/path/to/folder tools/macos/winmac.sh --version
WINMAC_SHADERS_DIR=/path/to/folder RAYS=compute tools/macos/repro-native.sh "/path/to/<title executable>.exe"
```

The build compiles your folder's sources. Set `WINMAC_COMPUTE_PACK=0` to compare with the translated shaders. An explicit `WINMAC_SHADER_REPLACE` list takes precedence. Both runs use `WINMAC_BVH_BRANCH=3` by default. Set it to `2` to restore the previous box test. See [tuning](docs/tuning.md) for profiling instructions.

In one nighttime comparison on a 24 GB M5 Pro at 1920×1080 output with frame generation off, the seven replaced passes visible in both timing windows took 1.71 ms per frame with the pack off and 1.18 ms with it on. Rendered FPS went from 18.88 to 19.25. A single comparison cannot establish a consistent FPS gain. The replacements measured here are no longer in the repository.

To keep a log in `bench-logs/<name>.log`, the same `RAYS` goes in front of `play-logged.sh`:

```bash
RAYS=compute WINMAC_GAME_EXE="/path/to/<title executable>.exe" tools/macos/play-logged.sh compute1
```

**Default resolution.** Series S outputs 1920×1080. On the supported build, the Mac launchers default to [Balanced (58%)](docs/tuning.md#balanced-rendering) in every lighting mode. At 1080p, MetalFX temporal scales 1120×624 up to the output size. Choose Quality for 1280×720 internal rendering. Other executable builds keep their original render size.

**FSR 4 (optional).** In WinMac.app, **Setup → FSR 4 upscaler → Install FSR 4** sets up AMD's FSR 4 upscaler through a community Metal port (about a minute, a 31 MB download); **Skip for now** puts it off, and the same panel installs it later. From a terminal, `sh tools/macos/fsr4/install.sh` does the same. It keeps thin things such as overhead wires whole while the camera moves, where MetalFX temporal breaks them into dashes. Once installed, WinMac.app uses FSR 4 Lite by default on every Apple Silicon Mac (**Settings → Upscaler** lists the other FSR 4 models, two of them on the port's cheaper, lossy reduced grid, and MetalFX). M1 to M4 run slower kernels, so it costs more GPU time there than on M5: choose MetalFX temporal on that menu if the frame rate matters more. If FSR 4 cannot start, MetalFX temporal upscales. On the command line `WINMAC_FSR4=1` in front of a launcher turns it on. It works with frame generation and needs 1920×1080 output. See [tools/macos/fsr4/README.md](tools/macos/fsr4/README.md).

`WINMAC_OUTPUT=<width>x<height>` sets another output size, one of the title's display modes (1280x720, 1664x936 or 1920x1080 on the Series S profile, or the 16:10 sizes [below](#a-macbook-screen-with-no-black-bars-and-series-x-defaults-v014)), and the render size follows it (736×416 at 1280×720 with Balanced). It changes the title's code at load, at places built in for the supported build or named by a title profile's `[resolution]` ([docs/tuning.md](docs/tuning.md#output-size-winmac_output)); every place is compared first, so another build keeps its own size (`resolution not applied`). The first starts at a new size translate shaders again (here about 4,200 programs over two starts; the first of them stopped by itself once, the title's own hang check, so start it again).

```bash
RAYS=compute WINMAC_OUTPUT=1280x720 tools/macos/repro-native.sh "/path/to/<title executable>.exe"
```

Frame generation is the F10 menu's row (MetalFX, macOS 26 or newer); `WINMAC_METALFX_FG=0` in front of a launcher turns it off, whatever that row says.

**AMD Redstone (recommended on an M3 or newer with Native ARM64 Wine).** AMD's network makes the generated frames there, on the Neural Engine; everywhere else, and until it is installed, MetalFX does. WinMac does not contain AMD's files. In WinMac.app, **Setup → AMD Redstone** installs it (a 37 MB download from AMD, after a question; it needs Apple's command line tools), and **Settings → Picture → Frame generation** chooses between the two. **Frame multiplier** there shows 2× (default), 3× or 4× (both experimental). MetalFX steps in where AMD Redstone cannot. Played on an M5 Pro only so far ([docs/tuning.md](docs/tuning.md)).

**Compute lighting** changes translation settings and may trigger a separate shader preparation pass.

### Which to choose

On **Settings → Lighting**, choose **No rays** for the highest expected frame rate at a given resolution. **Hardware rays** is the recommended speed option for ray tracing on supported GPUs. The launcher sets `RAYS=1 RAYS_PLUS=1` and uses the local replacement pack, ignoring conflicting shader list, folder and tracing overrides for this mode. **Compute rays** is the slower fallback without hardware ray queries. **Hybrid** is experimental. **Automatic** follows the launch scripts, normally fill lighting. Actual speeds vary by Mac and scene. The table below has no matched hardware measurement.

| You want | Use | Output (rendered) | Measured |
|---|---|---|---|
| **Balanced hardware rays at 1080p** | `RAYS=1 WINMAC_UPSCALER_MODE=balanced tools/macos/repro-native.sh "/path/to/<title executable>.exe"` | 1920×1080 (1120×624) | — |
| **Highest measured ray-traced FPS at 720p output** | `RAYS=compute WINMAC_OUTPUT=1280x720 WINMAC_UPSCALER_MODE=quality tools/macos/repro-native.sh "/path/to/<title executable>.exe"` | 1280x720 (853x480) | 24.5 fps (lowest 5 s window 24.1), GPU 40 ms a frame |
| **Ray-traced lighting, sharper**: `RAYS=compute` at the title's size | `RAYS=compute WINMAC_UPSCALER_MODE=quality tools/macos/repro-native.sh "/path/to/<title executable>.exe"` | 1920x1080 (1280x720) | 18.5 fps (lowest 16.2), GPU 53 ms |
| **Higher resolution and frame rate, no ray tracing**: the title's size + the stand-in lighting | `WINMAC_UPSCALER_MODE=quality tools/macos/repro-native.sh "/path/to/<title executable>.exe"` | 1920x1080 (1280x720) | 22.7 fps (lowest 21.0), GPU 42 ms |
| Metal hardware ray tracing | `RAYS=1 WINMAC_UPSCALER_MODE=quality tools/macos/repro-native.sh "/path/to/<title executable>.exe"` | 1920x1080 (1280x720) | — |

Frame generation (on by default, macOS 26) doubles the frames shown in every mode. The compute and stand-in measurements used a 24 GB M5 Pro, a stationary nighttime scene and frame generation off. They cover seconds 70–105 across three runs each at 1920×1080 and two warm runs at 1280×720. `RAYS=compute` is not yet tried driving, by day, indoors, in long sessions, with the Series X profile or measured with frame generation on.

---

## Known issues and fixes

Each entry says which Macs it applies to, by chip and Apple GPU family: M1 is family 7, M2 is family 8, M3 and M4 are family 9, M5 is family 10. `sysctl -n machdep.cpu.brand_string` prints your chip. A fix marked for another family may only cost you frame rate.

**If an AI agent is setting WinMac up for you:** it must read this section, find your chip, and tell you which entries apply to your Mac before the first start.

### Thrown out of the water at Kelly River (#468)

**Applies to:** reported on Apple family 10 (M5 Pro). Copy-back tested on M4 Max (family 9) only; not verified in the game.

If the log says `Swizzle(27)` cannot be tiled for `256x256 f41 (R32_FLOAT)`, try `WINMAC_WATER_XOR=1` in front of the launcher. It copies another 256 KiB per matching texture back from the GPU for the CPU to read. The frame-rate cost is not measured. Leave it unset for the old behaviour.

This tests water physics, not speckles or black squares. It applies to both Metal and D3D12. If you override `WINMAC_TEXTURE_BACK`, keep `256x256f41` in the list.
### Ray-traced light gone after a GPU error

**Applies to every Apple family with `RAYS=1`, tested on family 10 (M5 Pro) only, with made-up errors.** The ray scene is built on a GPU queue of its own (`WINMAC_MTL4_RT_QUEUE`). If the GPU loses one of these builds, rays hit nothing until you start the game again, because a ray in a half-built scene can hang the GPU. The log says `mtl4 ray queue given up`. Start the game again. If it comes back, set `WINMAC_MTL4_RT_QUEUE=0`: the scene is then built between the other passes, as before.

On Apple family 9 (M3, M4) three more guards are on with `RAYS=1`: `WINMAC_MTL4_TURNS=2`, `WINMAC_MTL4_RAY_START=6` and `WINMAC_MTL4_RAY_START_AFTER_ERROR=8`. They only make the GPU wait, and nobody has yet shown on these chips that they help. Set the first two to `0` if you never see a GPU error and want the time back.

### Deep shadows at low sun with ray tracing off

Applies to Apple family 7, measured on M1 Max only. With Metal, `RAYS=0` and
`WINMAC_AMBIENT=estimate`, try `WINMAC_AMBIENT_ADAPTIVE=1` to lift daylight
shadows. This experiment uses distant surfaces in the upper half of the view
to limit extra sky light in rooms. Looking at a nearby wall can reduce the
effect outdoors. Large windows can admit too much light. Unset it to restore
the usual lighting.

### Long frames while driving on a base M5

**Applies to** Macs with few fast cores. Measured on Apple family 10, a base M5 MacBook Air (4 fast cores, 16 GB) only.

While the city streams in, the game's job threads take the fast cores, and the threads every frame passes through wait for one. `WINMAC_THREAD_ORDER=1` runs the job threads below them. It is off by default. In drives through the city at the same scene load, 0.3 to 0.4 % of the frames took over 60 ms instead of 6 to 12 %, and the mean frame took 38 ms instead of 41 to 45. Standing still it made no clear difference there. Sound kept its full rate.

An M4 Max with many fast cores gained nothing clear. On an M1 Pro the game froze once in its one run with the switch on; whether the switch caused it is not known. Set it back to `0` if that happens.

### Uneven motion with MetalFX frame generation at low frame rates

With the rebuilt audio driver, `WINMAC_AUDIO_SHARED_CLOCK=1` keeps shared playback
from changing the hardware buffer size when the client and device sample rates
differ. This leaves the timer and cushion unchanged, so an overloaded device
can still underrun. Leave it unset for the original behavior. Playback and impact on frame times
still need in-game verification.
**Applies to:** native ARM64 Wine on Apple family 9. Tested offline on M4 Pro only.
**Applies to Apple family 7, measured on M1 Max only.** On the built-in 120 Hz screen at about 16 rendered FPS, try `WINMAC_METALFX_FG_SPACING=1` (#197). In a stationary scene the generated image appeared closer to halfway between the rendered images. Rendered FPS stayed near 16. The longer hold can increase input latency and make interpolation artifacts easier to see. Set it back to `0` if that happens. See [frame pacing diagnostics](docs/tuning.md#metal-frame-pacing-diagnostics) to check both display gaps.

### Rippling controller speaker over Bluetooth

**Applies to Apple family 10 (M5), measured on M5 Pro only.** macOS can keep a DualSense in a Bluetooth mode that is too slow for its speaker sound. On M5 WinMac then changes to shorter sound frames by itself. If the speaker ripples on another Mac, try `WINMAC_DUALSENSE_BT_SHORT=1`; it is not measured there. The detailed grip effects pause while the speaker plays. Play in full screen, so that macOS turns on Game Mode. See [Bluetooth audio](docs/dualsense.md#bluetooth-audio).

### Stretched startup videos on 16:10 and ultrawide screens

**Applies to** native Metal with a non-16:9 output (#491). Reported on M5 (Apple family 10). Tested on M1 Max (Apple family 7) only.

Set `WINMAC_VIDEO_ASPECT=1` to centre the startup videos in their original 16:9 shape. The bars are above and below on a 16:10 screen and on the sides on an ultrawide screen. The setting is off by default. Set it to `0` to restore the original stretch.

The [Skip intro](docs/tuning.md#1-pick-a-launcher) option can also skip the opening movie. Tested on Apple family 10 (base M5) only.

### HUD flicker with HDR10 and frame generation

**Applies to: Apple families 9 and 10 (M3, M4, M5), measured on M5 Pro and M3 Max only.** On the Metal 4 presenter the last HDR10 draw can already contain the HUD. When it moves with the background in generated frames, the HUD flickers. Fixed by default since 26 Dec 2026 (`WINMAC_METALFX_FG_SCENE`, on with HDR). It separates the scene before the HUD blend and checks fast road edges, shadows and windshield reflections against both rendered pictures. It needs extra GPU work and a coverage texture. `WINMAC_METALFX_FG_SCENE=0` goes back. See [tuning](docs/tuning.md#hdr10-with-a-separate-hud).

### Shadows that jump, square edges and HUD movement with frame generation

These corrections apply to Apple families 9 and 10 (M3, M4, M5) with Metal 4. They were measured on the base M5 only.

With frame generation on, `WINMAC_METALFX_FG_SETTLE=1` is the default. In SDR the bridge checks both real frames for the narrow shadow under a car, even when the road moves much faster than the car on screen. It also checks which surfaces are visible around a character and how to fill the screen edges during a turn. On a separate RGBA8 HUD, the bridge moves matched icons halfway between their two positions and keeps fixed text in place.

Lane markings can still break up, especially at speed. Overlapping icons may still move at the game's rate. The extra HUD buffers use about 65 MiB at 3840×2160. Use `WINMAC_METALFX_FG_SETTLE=0` to turn off these checks and return to the older projection path. See [Projected frames](docs/tuning.md#projected-frames) for the startup messages, GPU cost and test commands.

### Audio breaks up when playback restarts
### Coloured speckles on water, and fringes on edges in dark scenes

**Applies to:** seen on Apple family 10 (M5 Air, M5 Pro, M5 Max, with temporal upscaling) and on an M6; other families are not measured.

Two different things look alike here:

- **Specks, black blocks or holes on water**, next to anything standing in front of it (a shoreline, a pole, a figure), by day or night. Fixed by default since 21 Dec 2026 (`WINMAC_WATER_FIX`, #469). `WINMAC_WATER_FIX=0` brings the old picture back, for comparing.
- **Green or magenta fringes on object edges in dark scenes** that move with the camera (#356). Set `WINMAC_METALFX_TEMPORAL_CLAMP=1` (**WinMac.app:** under **All switches**, type the name as a custom switch; **command line:** in front of the launcher). It is off by default. Testers report it removes the fringes with MetalFX temporal; with FSR 4 it is not confirmed yet.

### Dots in trees and other things that fade in and out

**Applies to:** every Apple family with MetalFX temporal on the Metal 4 path. Measured on an M5 Pro (family 10) only.

The title fades trees and other things in and out as a pattern of dots and counts on its own temporal filter to blend them. MetalFX leaves the dots visible, most of all while driving or in fast turns. Set `WINMAC_METALFX_UNDITHER=1` (**WinMac.app:** **All switches**, *Blend fading dots*; **command line:** in front of the launcher). It costs under 0.2 ms a frame at 1728x972. Off by default.

If fast motion still looks grainy, add `WINMAC_METALFX_FAST=1` (*Less grain in fast motion*; needs `WINMAC_METALFX_CALM` and `WINMAC_METALFX_RIM` above 0). It leaves what moves fast unsharpened and a little softer.

### White haze from the top of the picture in indoor cutscenes (v0.1.15 and older)

**Applies to:** every Apple family, wherever the game puts black bars above and below the picture: in cutscenes, and when its own camera takes over after you stand still for a minute. The fix was checked on Apple families 9 (M4 Pro) and 10 (M5 Pro) only.

A soft white light came down from under the top bar, mostly on the right, and covered faces and walls (#385, #481). WinMac kept the black bars from writing their depth, so the fog behind them was worked out as open sky. The bars write it again by default. On an older version set `WINMAC_NO_DEPTH_WRITE=0` (**WinMac.app:** under **All switches**, type the name as a custom switch; **command line:** in front of the launcher).

### Black squares at lamps by night, and small lamps that give no light

**Applies to:** every Apple family, as none has conservative rasterization. Played on an M5 Pro (family 10) and an M3 Max (family 9) only.

Lamps lose their light in whole squares of the picture, which come and go as you move past, mostly at the foot of buildings; small and distant lamps may stay dark. `WINMAC_GRID_CORNERS=1`, on by default on every family, is meant to light those squares (not yet played on any); it can still miss a lamp smaller than such a square. If you see them all the same, set `WINMAC_CONSERVATIVE_GRID=1` (**WinMac.app:** under **All switches**, type the name as a custom switch; **command line:** in front of the launcher). It is on by default on Apple family 9 (M3, M4) and off on the others, and cost about 1 fps on one drive by day on the M5 Pro (35.1 to 34.0, one start each).

### Teeth on steep edges in the sun, and dots in soft shadows

**Applies to:** every Apple family. Corrected by default on Apple family 10 (M5, M6), measured on an M5 Pro only; M1 to M4 (families 7 to 9) are not measured and keep it off.

The title works out the sun's shadow for every other pixel and copies it to the one beside, so the corner of a post gets a row lit and a row dark. `WINMAC_FULL_SUN_SHADOWS=1` works it out for every pixel (**WinMac.app:** **All switches**, *Full detail sun shadows*; **command line:** in front of the launcher). On the M5 Pro it cost up to 0.9 ms a frame on a sunny deck and nothing that could be seen in a busy street. The PS5 Pro look turns it on for every Mac. `WINMAC_FULL_SUN_SHADOWS=0` turns it off.

### Faster defaults from 20 Dec 2026: what to switch off if something breaks

**Applies to:** every Apple family. Measured on family 10 (M5) and family 9 (M4 Max); families 7 and 8 (M1, M2) are not measured yet.

`main` turns on the faster shader translation, the Metal 4 command queue and pipeline compiler, and the barrier changes of #381 on every Mac (about 4 fps more on an M5 Pro at 1080p). The first start after updating prepares every shader again, which takes several minutes.

If you see new GPU errors, crashes at start, flickering or wrong colours, add these switches one group at a time (**WinMac.app:** under **All switches**; **command line:** in front of the launcher) and tell us which group fixed it:

- Freezes of about 4 seconds with FSR 4 (#452): from v0.1.14 FSR 4 is encoded in line on the Metal 4 command queue, which removes the hand-off that stalled (measured on Apple family 10, M5 Pro: 40,499 frames without one; not yet confirmed on the 16 GB Mac it was reported on). If freezes come back, set `WINMAC_METAL4_CMD=0`. On v0.1.13 set `WINMAC_METAL4_CMD=0`, or choose MetalFX temporal.
- Far trees and buildings blinking for a frame, which came back with these defaults (v0.1.13): fixed in v0.1.14, where indirect compute dispatches go through the clamp again (seen and checked on Apple family 10, M5 Pro, only). On v0.1.13 set `WINMAC_METAL_DIRECT_INDIRECT_COMPUTE=0`. After v0.1.21 Apple family 10 (M5, M6) runs them directly again in another way (`5`), which did not blink in play on an M5 Pro; if you see it, set `0`. The **M4 Max Series X RT** preset still sets it to 1.
- Black or flickering surfaces after a cutscene or a new area (from 21 Dec 2026 render targets the title gave up are released, so memory no longer climbs across scenes; played on Apple family 10, M5 Pro, only): `WINMAC_METAL_TARGET_EVICT_ANY=0`.
- Dark specks around tyres, under the bumper or where things touch the ground, with `RAYS=1`: set `WINMAC_CONES_SMOOTH=1`. Applies to: Apple family 10 (M5), measured on an M5 Pro only; untested on other chips.
- Dark lines or black blocks around overhead wires, or wires drawn in front of things that should hide them (from 21 Dec 2026 power lines are drawn again at full resolution after the upscale, so they are no longer thin and broken; played on Apple family 10, M5 Pro, only): `WINMAC_WIRE_OVERLAY=0`.
- HDR10 (opt-in from 22 Dec 2026: **WinMac.app → Settings → HDR (HDR10)**, the **HDR** page of the F10 menu, or `WINMAC_HDR=1`; played on Apple family 10, M5 Pro, only): on a screen with HDR headroom the game renders HDR10. Too dark or bright: change **HDR brightness** and **HDR dark areas** on the F10 menu's HDR page while you play ([how](docs/tuning.md#hdr-in-winmacapp-and-in-the-game)). If the picture stops at the start screen (seen once in two launches), turn it off.
- **macOS 26 only:** the game ends at the start with `0xc0000094` in the log (#484, #516). The Metal 4 pipeline compiler is off by default there now; on v0.1.12 to v0.1.15 set `WINMAC_METAL_MTL4_COMPILER=0`. If it still ends, also try `WINMAC_METALFX_FG=0`. Reported on Apple family 9 (M3 Max, M4) and confirmed by one M4 user; not reproduced on macOS 27.
- **M3 or M4 (Apple family 9) on v0.1.16:** GPU errors with `iogpu=3` in the log, freezes of the game or the whole Mac (#663). Set `WINMAC_MTL4_ALIAS_VISIBILITY=0 WINMAC_NATIVE_ATOMICS=0 WINMAC_METAL_BUF_HEAP_MB=256`, the values of v0.1.15; later versions set them on this family. One M4 Max had no GPU error with them in 3 minutes; the cause is not known. Far scenery can blink without the first: try `WINMAC_MTL4_ALIAS_VISIBILITY=encoder` (keeps intra-encoder compute alias barriers only; measured on an 18 GB M3 Pro only, 0 GPU errors across 6,744 day-and-night frames and no scenery blinking; not yet tested on M4) or `WINMAC_WAIT_FOR_CULL=1`.
- **After updating to v0.1.16**, "Prepare all pipelines" fails with `the library has ABI 38 and the caller 41`, or the game starts at a few fps with scrambled or missing parts while it makes thousands of pipelines (every Apple family, #664): quit the game, run `rm -f target/metal*/arm64-unix/winmac_metal.dylib` and then `./setup.sh` in the WinMac folder, and prepare all pipelines again. Later versions repair it by themselves.
- **M6:** freezes of 4 s again and again with FSR 4 (#517): `WINMAC_METAL_PRESENT_FILTER=linear`. Later versions set it on the M6. Seen on one 16 GB M6.
- Hair missing, or holes in leaves and fences, on M5 or later: `WINMAC_NATIVE_ATOMICS=0` (from 22 Dec 2026 they are drawn with the GPU's own 64-bit atomics, which ends the freezes of about 0.4 s when a crowd loads in; measured on Apple family 10, M5 Pro, only).
- Rooms or night scenes flooded with green light (#494): try `WINMAC_METAL_BOUNDS_FOR=1`, which gives the lighting and reflection programs that read past their data (19 of them, 17 after Florida Driving Sim's list) their bounds checks back. Applies to: every Apple family. With only the first two it was not the whole fix: of two sessions with it on Apple family 9 (M4 Pro, one tester), one had four short green flashes on the character, and in the other the picture slowly turned blue until a scene cut.
- M1 or M2 crashes or GPU faults: `WINMAC_METAL_BOUNDS=1`, then `WINMAC_METAL4_CMD=0 WINMAC_METAL_MTL4_COMPILER=0`.
- Hardware rays (`RAYS=1`): rooms lit sky-blue by day, with frosty blotches, which `WINMAC_METAL4_CMD=0` cures at a cost in speed (M2 Pro, 24 Dec 2026). Opt-in tries that keep the Metal 4 queue, one at a time: `WINMAC_MTL4_RT_SYNC=1` (structure builds, copies and size writes in encoders of their own, fenced as on the Metal 3 queue; `2` adds a barrier before each), `WINMAC_MTL4_RT_SIZE_DIRECT=1` (compacted sizes written straight into their slots: on the Metal 4 queue the title never compacted a structure in any log), `WINMAC_METAL_RT_ASK_PERCENT=100` (the title is told full sizes on the CPU; more memory). The `metal rt: only:` log line counts `size slots let go with a size N, still 0 M`.
- Flicker, missing shadows or reflections: `WINMAC_METAL_BARRIER_FILTER=0 WINMAC_METAL_SCOPED_BARRIERS=0 WINMAC_METAL_SERIAL_COMPUTE=1`.
- Wrong colours, black spots or NaN-looking pixels: `WINMAC_DXIL_FAST_MATH=0 WINMAC_FAST_LEGACY_MUL=0 WINMAC_FAST_MATH=0`.

### Full-width 16:10 output on a 16-inch MacBook Pro

**Measured on Apple family 10 (M5 Max) only.** In **Settings → Picture**, choose **Series X** to unlock **3456 × 2160**. [Render quality](docs/tuning.md#output-size-winmac_output) stays at your chosen setting.

### Capturing consecutive freezes (#535)

With `WINMAC_METAL_HITCH_MS` enabled on any Apple family, a second freeze can now produce
stack dumps even when the first freeze lowered the measured frame rate below 12 fps.
The observer captures at most two freezes per run, at five and ten seconds each.

### A MacBook screen with no black bars, and Series X defaults (v0.1.14)

**Applies to:** every Apple family. Played on family 10 (M5 Pro) only; not checked on families 7, 8 and 9.

- **16:10 output.** In **WinMac.app** choose **Output size → 1728 × 1080** (or `WINMAC_OUTPUT=1728x1080`): the picture fills a MacBook screen, with FSR 4 or MetalFX and frame generation as at 1920 × 1080. **2304 × 1440** gives a sharper picture on both console profiles; on Series S set **Render quality** to **44%** with it, which renders about as much as 1728 × 1080 does at Balanced. Loading-screen art is cut a little at the sides at these sizes. `WINMAC_UPSCALER=own` gives the title's own upscaler back (no FSR 4 or frame generation).
- **Series X profile.** Its menus and HUD are now the right size below 3840 × 2160 by default (`WINMAC_VIRTUAL_4K_UI=0` turns that off), and it takes MetalFX or FSR 4 with frame generation by default (`WINMAC_UPSCALER=own` turns that off). Series X is still heavy: about 24 to 27 fps at 2560 × 1440 on a 24 GB M5 Pro, close to that Mac's memory limit.
- **FSR 4 above 1920 × 1080** needs the FSR 4 Lite model's larger tier: install the FSR 4 component again (**Setup → FSR 4 upscaler**) if you installed it before v0.1.14. Until then MetalFX temporal upscales at those sizes. The full FSR 4 models run at 1920 × 1080 only.
- **Missing heads or faces right after shaders were prepared again** (#456): compute pipelines now get a wait allowance of their own.

### Solid power lines, and memory that stays down across scenes (v0.1.15)

**Applies to:** every Apple family. Played on family 10 (M5 Pro) only; not checked on families 7, 8 and 9.

- **Overhead wires.** Power lines were thin and broken (dotted against the sky) with MetalFX and FSR 4 alike: the title draws them with conservative rasterization, which Apple GPUs do not have. They are now drawn again at full output resolution right after the upscale, as solid, smooth lines that no longer flash or break up in motion (played on Apple family 9, M3 Max, and family 10, M5 Pro; if it costs too much GPU time on an older chip, `WINMAC_WIRE_OVERLAY_SMOOTH=0` draws them with fewer strokes). `WINMAC_WIRE_OVERLAY=0` turns it off.
- **Render targets after cutscenes and new areas** are released once the title gives them up, so memory no longer climbs from scene to scene. `WINMAC_METAL_TARGET_EVICT_ANY=0` turns it off.
- Fixes to Metal 4 residency, buffer overflows and releases, the texture census in the memory log, and opt-in memory switches (`WINMAC_DEPTH_TWIN_POOL`, `WINMAC_METAL_EVICT_IDLE_WRAPS`, `WINMAC_METAL_ASYNC_REAP`, see [docs/tuning.md](docs/tuning.md)).
- The bridges' interface changed (ABI 38): updating rebuilds them, as usual.

### Fewer freezes, faster shaders and cleaner generated frames (v0.1.16)

**Applies to:** every Apple family unless a line says otherwise. Played on family 10 (M5 Pro) only.

- **The first start prepares every shader again**, so it takes longer than usual. Updating also rebuilds the bridges (ABI 41) and brings Wine up to date with four new patches.
- **Faster shaders, same picture.** Apple families 7 (M1), 9 (M3, M4) and 10 (M5) run two extra cleanup passes by default. With `RAYS=0`, a base M1 (#667) and an M1 Max each gained about 3%. An M4 Max went from 34.2 to 36.3 fps. Set `WINMAC_SHADER_CLEAN_PASSES=31` to restore the earlier set. Changing passes translates shaders again on first use. With `RAYS=1` on family 10, ray structures are also updated in place (25.3 to 27.0 fps with both on an M5 Pro). Set `WINMAC_METAL_RT_TOP_REFIT=0` to turn off those updates.
- **Frame generation** tears far less under and behind a moving car and at poles. Apple family 10 (M5) only; `WINMAC_METALFX_FG_SETTLE=0` turns it off.
- **Black patches on faces and necks** with the Series X profile at 2304 × 1440 and Quality are gone: that size now renders at 1552 × 970.
- **Native ARM64 setup** no longer stops with `Undefined symbols: _thread_set_x86_64_compat` where Xcode's SDK lacks that function (#649). Checked by linking only, not with the Xcode version it was reported on. Run the ARM64 setup again after updating.

### Video freezes while audio continues after GPU hangs

Applies to all Apple families using the Metal 3 presentation path. Observed on M4 Pro only.
If the log shows repeated GPU hangs followed by rejected submissions, close the game and restart it.
Unsaved progress may be lost. For diagnosis, set `WINMAC_METAL_ERROR_ENCODERS=1` to log compute
pipeline identities (more logging and encoder tracking). With `WINMAC_METAL_REVOKE_GUARD=1` a
Metal access revocation on the presentation buffer stops further presentation attempts and frame
counting. The game can still accept input with a frozen picture. This cannot restore GPU access
or prevent the initial hang.

### The game closes at the start on M1 and M2 (v0.1.10)

**Applies to:** Apple families 7 and 8 (M1 and M2, every variant), on v0.1.10 only. Families 9 and 10 (M3, M4, M5) are not affected.

After shader preparation the game closes, and the log ends with:

```
failed assertion `Texture Descriptor Validation
This device does not support ulong texture atomics, so MTLPixelFormatRG32Uint cannot be used with texture atomics
```

v0.1.10 asked Metal for a texture feature that M1 and M2 do not have, in the path that lets the title's render targets share GPU memory. It is fixed on `main` (#267; reports #298 and #362) and in every release after v0.1.10. In a source checkout, update with `git pull` and run `./setup.sh` again. The guard was confirmed in the game on M1 Max; no M2 has reported yet.

If you stay on v0.1.10, turn that sharing off. It uses about 1 GiB more GPU memory, so keep `WINMAC_SET=16gb` on a 16 GB Mac:

- **WinMac.app:** under **All switches**, add the switch `WINMAC_METAL_ALIAS_SHARE` with the value `0`.
- **Command line:** put `WINMAC_METAL_ALIAS_SHARE=0` in front of the launcher:

  ```bash
  WINMAC_METAL_ALIAS_SHARE=0 tools/macos/repro-native.sh "/path/to/<title executable>.exe"
  ```

Take the switch out again once you have updated.

### Distant trees and buildings blink in and out

**Applies to:** Apple family 9 (reported on M3 Max and M4 Max). On family 10 (M5 Pro) the fix lowers the frame rate.

On some Macs (reported on M3 Max and M4 Max), far trees, forests and buildings vanish or appear for a single frame, about once a second, also when the camera is still. On M3 and M4 a lighter fix, `WINMAC_MTL4_ALIAS_BEFORE=1`, is on by default after v0.1.22. If you still see it, or on an older version, turn on the full fix, which can lower the frame rate, in one of these ways:

- **WinMac.app:** **World detail → Scenery flicker fix → On**.
- **Command line:** put `WINMAC_WAIT_FOR_CULL=1` in front of the launcher:

  ```bash
  WINMAC_WAIT_FOR_CULL=1 tools/macos/repro-native.sh "/path/to/<title executable>.exe"
  ```

- **v0.1.8 and older**, which do not have that switch: use `WINMAC_DRAIN_BEFORE=4fb41636` in the same place. It does the same thing.
- **To try instead, without the wait for the GPU:** `WINMAC_MTL4_ALIAS_VISIBILITY=0 WINMAC_MTL4_ALIAS_BEFORE=1` in the same place. Measured on one M3 and one M5 Max only ([what it does](docs/tuning.md)). On M3 and M4 (Apple family 9) it can freeze the GPU: see the next entry.

What it costs: nothing measurable on an M3 Max (24.1 fps with it, 21 to 26 fps without). On a 24 GB M5 Pro with hardware rays, FSR 4 and frame generation at 1920x1080, it took the game from 25.1 fps to between 20.7 and 22.1 fps. If you do not see the blinking, leave it off.

### GPU freezes on M3 and M4 with the alias switches

**Applies to:** Apple family 9 (M3, M4).

`WINMAC_MTL4_ALIAS_VISIBILITY=1`, `WINMAC_MTL4_ALIAS_VISIBILITY=encoder` and `WINMAC_MTL4_ALIAS_BEFORE=1` stop far scenery from blinking, but each of them was followed by GPU errors or a freeze on some of these Macs (#241, #663). They ran well on others. All are off there by default. If you set one of them yourself and the game freezes or the log shows GPU errors, take it out again and use the **Scenery flicker fix** above.

### Sustained GPU load below 30 rendered fps

**Applies to Apple family 10, measured on M5 Pro only.** Other chips are untested.

For testing at 1920×1080 with balanced scaling, `WINMAC_FRAME_BUDGET=adaptive` lets the title change the internal size after sustained GPU load. Output and lighting stay the same. The smaller image is softer, and each switch stutters for about a quarter of a second while the title rebuilds targets. This experiment is off by default. Remove the variable to return to fixed scaling or use `WINMAC_FRAME_BUDGET=observe` for timing alone. See the [measurements and limitations](docs/metal-frame-budget.md).

### Thrown out of the water at Kelly River (#468)

**Applies to:** every chip. Seen on Apple family 10 (M5 Pro) and family 7 (M1 Max); on both the fix below was checked in the game.

Rivers and pools pushed everything in them one way, because the game read five water textures that never reached its memory. They are copied back now, by default. `WINMAC_WATER_XOR=0` goes back to the old behaviour, to compare the frame rate or if water looks wrong.

This is about water physics, not speckles or black squares. It applies to both Metal and D3D12. If you override `WINMAC_TEXTURE_BACK`, name the river and pool kinds too (`256x256f41,256x256f61,64x64f50,2048x128f62,4096x64f62,4096x64f57`).

### Black squares on water, or nearby foliage popping in and out

**Applies to:** measured on Apple family 10 (M5 Pro, 24 GB) only; other families are not tested.

With `WINMAC_METAL_CANONICAL_SPANS=1`, open water showed sharp black squares for a frame at a time, so the launchers leave that switch off. It was added to stop nearby foliage and geometry popping in and out. If you see that popping and no squares on water, put `WINMAC_METAL_CANONICAL_SPANS=1` in front of the launcher; if the squares appear, take it out again.

More symptoms and the switches for them: [tuning guide, "When something is wrong"](docs/tuning.md#8-when-something-is-wrong).

---

## Testing it yourself

Every command runs from the WinMac folder. Put your game's executable in a variable once (a macOS path; the launchers turn it into Wine's `Z:` path):

```bash
export GAME="/path/to/<title executable>.exe"
```

**1. Build and the tests.** The first command runs the platform-neutral tests on the Mac; the second builds for Windows and runs the tests of the app, the loader, the title tables and the profile reader under Wine; the third checks that nothing from the game is in the tree.

```bash
cargo test -p winmac-core -p winmac-loader -p winmac-game
```
```bash
tools/macos/test-wine.sh -p winmac -p winmac-loader -p winmac-game -p winmac-core
```
```bash
cargo xtask policy
```

**2. A load-only check (no game code runs).** `winmac run` without `--execute` maps the executable, places every patch that is switched on, prints one line for each and stops. Each line ends with `built in` (the table WinMac carries) or `from the profile`; a patch that does not find the bytes it expects says so and changes nothing.

```bash
WINMAC_GUARD_LOOKUP=1 WINMAC_MAPDATA_BUDGET=40 WINMAC_TIME_STEP_MAX=0.25 WINMAC_NO_HANG_WATCHDOG=1 WINMAC_OUTPUT=1280x720 tools/macos/winmac.sh run "$GAME" --console series-s
```

The same with your title profile (any path outside this repository), and with profiles turned off:

```bash
WINMAC_TITLE_PROFILE="/path/to/profile.toml" WINMAC_GUARD_LOOKUP=1 WINMAC_OUTPUT=1280x720 tools/macos/winmac.sh run "$GAME" --console series-s
```
```bash
WINMAC_TITLE_PROFILE=0 WINMAC_GUARD_LOOKUP=1 WINMAC_OUTPUT=1280x720 tools/macos/winmac.sh run "$GAME" --console series-s
```

The first line, `title profile`, says which profile was read and whether its BLAKE3 matches your executable (`none` and `not used: ...` say why not).

**3. Play, one command per lighting mode** (see [Lighting modes](#lighting-modes)). The patches the launcher turns on (the pager arena, mips on the card, 8 recording threads, the lookup guard, ...) take their tables as above.

| What | Command |
|---|---|
| The defaults: stand-in lighting, the title's size | `tools/macos/repro-native.sh "$GAME"` |
| Balanced hardware ray tracing | `RAYS=1 WINMAC_UPSCALER_MODE=balanced tools/macos/repro-native.sh "$GAME"` |
| Ray-traced lighting from the title's own programs | `RAYS=compute tools/macos/repro-native.sh "$GAME"` |
| The same at 1280x720 output (the fastest ray-traced setup) | `RAYS=compute WINMAC_OUTPUT=1280x720 tools/macos/repro-native.sh "$GAME"` |
| With your title profile in place of the built-in tables | `WINMAC_TITLE_PROFILE="/path/to/profile.toml" tools/macos/repro-native.sh "$GAME"` |
| With the built-in tables only (a profile in `<data_dir>/profiles/` ignored) | `WINMAC_TITLE_PROFILE=0 tools/macos/repro-native.sh "$GAME"` |

A new output size or lighting mode may trigger shader preparation before play.

**4. A logged run and its score.** The run's log goes to `bench-logs/<name>.log` (git-ignored); the score is the frame rate of its 5-second windows (minimum, low percentiles, median, mean, and the share at 20, 25 and 30 fps), and the start-up lines say which patch was placed and from where.

```bash
WINMAC_GAME_EXE="$GAME" tools/macos/play-logged.sh mytest
```
```bash
tools/macos/score-bench.sh bench-logs/mytest.log
```
```bash
grep -E "^(title profile|shader names|hang watchdog|heap reports|lookup guard|map budget|mips on card|pager arena|stream budget|time step|resolution)|recording threads" bench-logs/mytest.log
```

**5. An A/B of two settings**, for example your profile against the built-in tables, or the two ray-traced setups. Stand still (or drive the same street in the same vehicle) in both, with nothing else running on the Mac:

```bash
WINMAC_TITLE_PROFILE="/path/to/profile.toml" WINMAC_GAME_EXE="$GAME" tools/macos/play-logged.sh ab-profile
```
```bash
WINMAC_TITLE_PROFILE=0 WINMAC_GAME_EXE="$GAME" tools/macos/play-logged.sh ab-builtin
```
```bash
tools/macos/score-bench.sh bench-logs/ab-profile.log bench-logs/ab-builtin.log
```

---

## Controls (PC layout, the default)

W A S D move, mouse looks, left / right button shoot / aim, 1 to 8 pick from the weapon wheel, W / S drive. The full table and `controls.ini` are in [docs/macos.md](docs/macos.md#controls). F10 opens the settings menu.

Open **WinMac.app → Controls → View and edit…** to change keyboard, mouse and controller buttons. Save and restart the game. WASD drives while the arrow keys navigate the phone. Backspace sends B during gameplay and in menus. F6 or Option+Esc releases the mouse.

For the controls from before PR #21, select **Controls → Control layout → Xbox (pre-PR #21)** or set `WINMAC_KEYMAP=xbox`. This restores Xbox prompts, the fixed key layout, stick-based mouse look and F8 for mouse release. The separate Legacy layout remains available.

Pair a DualSense, DualShock 4, Xbox or other SDL-compatible pad with macOS. Select **Controls → Button prompts** for PlayStation, Xbox or Nintendo icons. See [Game controllers](docs/macos.md#game-controllers) for setup and troubleshooting.

On Metal, open **Controls** and choose **Configure…** next to **DualSense** under **Control layout**
for [native DualSense input and feedback](docs/dualsense.md) over USB or Bluetooth.
The experimental controller speaker and audio-based grip effects work over both.

---

## Repository layout

| Path | What it is |
|---|---|
| `apps/winmac` | The `winmac.exe` program: commands and the run loop |
| `crates/winmac-loader` | Maps and patches the title's image and starts it |
| `crates/winmac-hle` | The console runtime: system library stand-ins, input, memory, the settings file |
| `crates/winmac-gpu` | D3D12.X to PC D3D12, and the native Metal backend in `src/metal/` |
| `crates/winmac-shader` | The shader recompiler (console GPU shaders to DXIL and Metal) |
| `crates/winmac-formats` | Texture layouts and codecs |
| `crates/winmac-game` | Build identification, hooks and shader-pack formats |
| `crates/winmac-metal-host`, `crates/winmac-metal-proto` | The macOS side of the Metal bridge and its protocol |
| `shaders/replace` | The replacement shader format and the heap layout include. No title shaders |
| `tools/macos` | Setup, the Wine build and its patches, launchers, `metal-bridge.sh`, the test runner |

## Development

```bash
cargo test --workspace
tools/macos/test-wine.sh --workspace   # GPU tests, under Wine
```

One fix per commit, and new behaviour behind a `WINMAC_*` switch. See [DEVELOPING.md](DEVELOPING.md).

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

**Using WinMac's code in your project?** You are welcome to, under the same licence and with credit. The credit is a condition of the licence ([NOTICE](NOTICE), GPL section 7 b), for forks, single functions and ported code alike. Put these two lines in your NOTICE or README:

```text
Contains code from WinMac by sahib453 and the WinMac contributors
https://github.com/sahib453/WinMac
```

Porting more than once? Please name the commit each time, too: `Ported from sahib453/WinMac, commit <id>`. If WinMac only gave you an idea, a mention is not required, but appreciated.
