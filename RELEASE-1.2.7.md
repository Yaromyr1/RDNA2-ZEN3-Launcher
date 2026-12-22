YAO Launcher 1.2.7 brings **PolarisDawn1** to Radeon RX 500 and shares one distance-based **Frame Rate Squeezer** controller across RX 500 and RX 6000.

## RX 500 · PolarisDawn1

- **Old Wolf v0.3.5 runtime base.** PolarisDawn1 brings the Old Wolf renderer and streaming path into the guided launcher. Auto detects the GPU, and 14 RX 500 card presets provide starting settings for models including the RX 570, RX 580 2048SP, RX 580, and RX 590.
- **Recommended settings and FSR 3.1.** The recommended preset uses card-tuned 720p settings. FSR 3.1 offers 1080p output with Performance, Balanced, and Quality presets, plus Ultra Quality and Native AA in advanced settings. The RX 6000 interface labels its FSR 4.1 route. The launcher requests FSR 4.1.2 there.
- **Frame modes.** Choose Real Frames Only, same-GPU 2× Frame Generation, Adaptive FG, or Squeezer with optional FG. The same-GPU worker skips optical-flow and trust passes while interpolation is paused, while keeping the real-frame history current.
- **Zen 3 CPU profiles.** Auto selects worker counts using the detected CPU topology, available threads, memory, and FG settings. Standard, Direct, Hybrid, and Limited are available on Zen 3.
- **Controls and defaults.** Rebind the performance tracker, fullscreen toggle, vehicle camera auto-center, mouse capture, and both sensitivity shortcuts. RX 500 starts with YAO Menu enabled and traffic and NPC density both at 50%.
- **Setup and trackers.** Selecting RX 500 switches the launcher to red accents. Recommended presets are presented first, with advanced options behind expandable sections. The detailed and compact trackers distinguish real FPS from generated output. Estimated RX 500 FPS cells remain blank pending measurements.

## One Squeezer controller for both GPU series

- **Distance-based quality.** Squeezer reduces distant texture detail first and moves inward in stages while the frame rate stays below target. As performance recovers, it restores nearby detail first. RX 500 now uses the shared title-side texture selector and late-stage object detail policy. The RX 6000 path keeps its existing distance ranges and hardware-specific runtime controls.
- **Optional traffic and NPC tuning.** Turn on **Let Squeezer adjust traffic and NPC density** with YAO Menu enabled. After distant texture adjustments, Squeezer can temporarily reduce ambient spawning below your selected density. It restores your selected levels as performance recovers. The option defaults off, and traffic and NPC settings are saved separately for each GPU family.
- **Replayable preview.** The preview now shows denser scenery, pedestrians, and cars near the player and farther out. Watch the simulated wave reduce detail and population, then restore them as conditions recover.

## Install or upgrade

Run **YAO-ZEN3-RDNA2-Full-Setup-1.2.7.exe** on 64-bit Windows 10 or 11. For an upgrade, select your existing YAO folder to keep settings, saves, mods, and caches. Select the folder containing `game_scarlett_master.exe` from your own game installation in Setup. The installer updates the launcher, both Squeezer runtime paths, and YAO Menu together. Verify the download against **SHA256SUMS.txt**.

### RX 500 shader and pipeline preparation

PolarisDawn1 keeps its preparation screen active until the required recorded recipes and shaders are validated and ready. It reuses the cache when possible and compiles recorded work when needed. RX 500 Play requires a compatible `known-pipelines.bin` and `known-shaders.bin` pair in `cache-polaris-oldwolf035/pipelines` under the installation. The launcher reports missing startup recipes before starting the title. The local qualification catalog covered 5,369 of 5,455 required recipes, so full RX 500 startup and gameplay performance remain unverified.

## Verification

The shared controller passed 20 tests covering distance boundaries, target response, population changes, and recovery. Menu simulator checks and both packaged previews passed. Setup, launcher, and command checks ran on an RX 6600 and Ryzen 7 5700. This release adds no measured RX 500 gameplay FPS figures.

## Credits and build source

PolarisDawn1 builds on [VIctory](https://github.com/Marvisak/VIctory) and [Old Wolf v0.3.5](https://github.com/bymsec/victory-rx580/releases/tag/v0.3.5). The RX 6000 runtime builds on [larp](https://github.com/larpcity/larp). The source attachment includes the maintained code, notices, and a list of external build inputs.

The installer passed clean installation, repair, and an upgrade from the public 1.2.6 installer. The upgrade preserved the settings, save, and cache test files. All 1,081 installed payload files matched their manifest.
