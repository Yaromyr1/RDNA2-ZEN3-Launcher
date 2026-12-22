YAO ZEN3 RDNA2 Launcher 1.2.7
==============================

Full Setup for 64-bit Windows 10 (build 19041 or newer) and Windows 11.
Close YAO before setup. To upgrade, select the existing YAO installation
folder. This keeps its launcher settings, saves, mods and caches.

Open YAO and point Setup to the folder containing game_scarlett_master.exe
from your own game installation. Choose your Radeon card or Auto.

RX 6000 uses the existing FSR 4.1.2 path when FSR is enabled. RX 500 starts
with a card-tuned 720p preset, with FSR 3.1 available at 1080p. Use the
Graphics page to choose a preset and Controls to remap PolarisDawn1 hotkeys.

RX 500 Play requires a compatible recorded pipeline and shader catalog.
Place the matching known-pipelines.bin and known-shaders.bin pair in
cache-polaris-oldwolf035/pipelines under this installation. The launcher
checks the required recipes and prepares them before the title starts.
New installations need their own compatible catalog.

Both GPU families use the shared distance-based Squeezer policy. Optional
ambient population tuning uses the enabled YAO Menu. See Special Features
for the simulated preview, which includes nearby and distant people, cars
and props.

Verify this installer against SHA256SUMS.txt on the GitHub release page.
