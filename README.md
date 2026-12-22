MAIN GOAL OF THIS BUILD : Best possible performance and quality on RDNA2,  ZEN3 systems. Other systems may work but are untested and may perform much worse.

# YAO ZEN3 RDNA2 Launcher

YAO is a Windows launcher for Grand Theft Auto VI with guided setup, Radeon graphics profiles, bundled runtimes, and automatic launcher updates. The larp build was used for development.

The [source snapshot and build instructions](source/README.md) cover launcher 1.2.6 and its Squeezer Stress runtime. See the source notes for the build inputs still missing from the repository.

## Runtimes in YAO 1.2.5

The launcher selects the runtime based on your GPU, Runtime setting, and frame mode.

### YAO Universal · Runtime80

The compatibility option. Universal uses a general x86-64 build and automatically sets GPU memory and texture streaming budgets. It supports the optional YAO in-game menu and phone features. Choose Universal if the RX 6600-specific tuning causes problems.

### YAO RX 6600 Optimized · SQ2 Runtime99

The experimental RX 6600 path for playing with frame generation off. Depending on your settings, it can place textures earlier, adjust the reusable texture cache as VRAM fills, and reuse CPU-side buffer lookups to reduce repeated searches. Eligible profiles also offer Direct or Hybrid CPU scheduling.

### Guard5 · Runtime99

The launcher uses Guard5 for **2× Frame Generation**, **Adaptive Frame Generation**, and **Frame Rate Squeezer** on the non-Polaris path.

Squeezer can reduce selected effects and lower distant texture detail first to help reach your FPS target. **Real Frames Only** keeps those adjustments active with frame generation off. Optional Adaptive assistance can add generated frames when needed.

### YAO Polaris · Experimental RX 500 runtime

A separate runtime for Radeon RX 500 cards such as the RX 570 and RX 580. It includes its own GPU memory and streaming budgets, shader and pipeline preparation, render-scale and FSR presets, and optional same-card 2× frame generation. Playable performance remains unverified across the RX 500 series.

### Benchmark scope

The [RX 6600 comparison](#rx-6600-benchmark-comparison) used public SQ2 Runtime99 at 4K and the private City C5 runtime at 1080p. Both were compared with VODKA 0.8.1 in specific scenes. City C5 is outside the public 1.2.5 installer.

## Set up YAO

1. On the [GitHub Releases page](https://github.com/Yaromyr1/RDNA2-ZEN3-Launcher/releases), download and run **YAO-ZEN3-RDNA2-Full-Setup-1.2.5.exe**. Full Setup includes the runtimes and graphics libraries. The launcher updater uses **YAO-1.2.5.zip**.
2. Install to a writable folder on 64-bit Windows 10 (build 19041 or later) or Windows 11. Use a supported GPU with its current driver.
3. Open YAO Launcher. Under **Setup**, select the folder containing your own game files, including `game_scarlett_master.exe` and `shaders.rpf`. The game artwork appears after the launcher verifies the folder.
4. Choose the Radeon model that matches your PC. Start with the **Series S** profile and the recommended resolution and FSR mode for your card. Continue to **Review & play** and start the game.
5. Allow the first launch time to prepare shaders and pipelines for your GPU and driver. Keep the generated cache for later launches.

YAO checks GitHub for launcher updates by default. Verified updates install after you close the game and launcher. RX 500 support is experimental. The optional in-game phone browser uses an installed copy of Firefox.

## RX 6600 benchmark comparison

Local measurements from December 20–21, 2026, on a Radeon RX 6600 (8 GB), Ryzen 7 5700, and 32 GB of RAM. Both comparisons used VODKA 0.8.1 with frame generation off. Each comparison applies to the measured scenes on this PC.

![YAO 1.2.5 vs VODKA 0.8.1 on RX 6600. The chart shows average FPS at 1080p and 4K, plus peak dedicated and shared GPU memory during the 4K warm repeat.](assets/benchmarks/yao-vodka-rx6600.png)

*The 1080p measurements used the City C5 runtime (earlier version of the SQ2 Runtime99). The 4K measurements used the SQ2 Runtime99 (part of public 1.2.5 release).*

<details>
<summary>Test settings and measurement</summary>

| Setting | 1080p | 4K |
| --- | --- | --- |
| Tested YAO runtime | City C5 (Runtime99) | 1.2.5 (SQ2 Runtime99) |
| Comparison build | VODKA 0.8.1 | VODKA 0.8.1 |
| Game output | 1920×1080 | 3840×2160 |
| FSR render resolution | 1120×624 | 2560×1440 |
| Upscaling | FSR 4.1.2 Balanced | FSR 4.1.2 Quality |
| Graphics profile | Series S | Series X |
| Texture detail | One level down | Full |
| Frame generation | Off | Off |
| FPS measurement | Application present callbacks | Runtime application present batches |

At 4K, Windows stayed at 1920×1080 and 120 Hz while the game used 3840×2160 output. Both builds loaded a copy of the same city save and cleared the startup pipeline queue before scoring. FPS measures application presents.

</details>

### 1080p output · FSR Balanced

The 1080p test used Series S. YAO recorded higher average FPS in all 14 compared windows. It completed two of four launches, with two GPU hangs. VODKA completed three full-load gameplay runs.

| Scene | YAO 1.2.5 FPS | VODKA 0.8.1 FPS | VODKA Δ vs YAO | YAO 1% low | VODKA 1% low | YAO worst second | VODKA worst second |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Waterfront balcony | 33.72 | 30.12 | -10.7% | 23.97 | 22.47 | 32 | 29 |
| Pickup, first 300 m | 29.00 | 25.81 | -11.0% | 18.82 | 16.04 | 27 | 24 |
| Pickup, 60–300 m | 29.06 | 25.65 | -11.7% | 18.60 | 15.20 | 27 | 24 |
| City center heavy ray tracing | 26.55 | 12.54 | -52.8% | 16.86 | 10.67 | 25 | 12 |
| Gate and crossing | 23.38 | 12.92 | -44.7% | 20.43 | 10.95 | 22 | 12 |
| Walking along sidewalk | 23.93 | 13.55 | -43.4% | 20.35 | 10.45 | 22 | 13 |
| City walk, five legs | 23.65 | 13.24 | -44.0% | 20.34 | 10.64 | 22 | 12 |
| Sidewalk, stationary | 26.61 | 15.49 | -41.8% | 23.70 | 13.10 | 25 | 15 |
| City camera sweep | 23.73 | 9.07 | -61.8% | 18.50 | 4.61 | 21 | 6 |
| Port Gellhorn lot | 29.52 | 8.02 | -72.8% | 25.77 | 7.11 | 28 | 8 |
| Port camera sweep | 29.12 | 8.42 | -71.1% | 23.50 | 7.27 | 28 | 7 |
| Pistol aim | 30.04 | 8.08 | -73.1% | 15.21 | 6.75 | 25 | 8 |
| Pistol fire | 30.73 | 8.14 | -73.5% | 23.38 | 6.76 | 28 | 8 |
| After firing | 31.24 | 8.11 | -74.0% | 29.64 | 7.13 | 31 | 8 |

VODKA Δ uses the measured YAO FPS as the baseline. The worst second is the lowest FPS count in a full one-second interval. Some drive and walk windows overlap.

<details>
<summary>1080p frame pacing, workload, repeat runs, and stability</summary>

**Frame pacing** · Values are YAO / VODKA. CV is the coefficient of variation in frame time.

| Scene | Median (ms) | p99 (ms) | Worst (ms) | CV (%) | Frames >50 ms (%) | Frames >100 ms | Seconds below 25 FPS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Waterfront balcony | 29.6 / 31.0 | 34.0 / 44.2 | 56.3 / 45.1 | 6.2 / 17.2 | 0.2 / 0.0 | 0 / 0 | 0 of 16 / 0 of 16 |
| Pickup, first 300 m | 34.6 / 38.0 | 45.3 / 56.0 | 66.1 / 71.1 | 11.2 / 21.7 | 0.5 / 7.3 | 0 / 0 | 0 of 35 / 3 of 32 |
| Pickup, 60–300 m | 34.7 / 38.5 | 47.3 / 63.2 | 66.1 / 71.1 | 11.9 / 22.7 | 0.5 / 9.1 | 0 / 0 | 0 of 19 / 3 of 19 |
| City center heavy ray tracing | 36.8 / 79.1 | 42.3 / 92.2 | 85.3 / 95.3 | 10.2 / 8.1 | 0.6 / 100.0 | 0 / 0 | 0 of 12 / 12 of 12 |
| Gate and crossing | 42.6 / 77.9 | 47.9 / 91.2 | 49.8 / 91.5 | 3.5 / 9.2 | 0.0 / 100.0 | 0 / 0 | 18 of 18 / 19 of 19 |
| Walking along sidewalk | 42.2 / 74.4 | 48.7 / 92.6 | 49.8 / 97.8 | 6.6 / 12.0 | 0.0 / 100.0 | 0 / 0 | 11 of 18 / 20 of 20 |
| City walk, five legs | 42.5 / 76.2 | 48.7 / 91.9 | 49.8 / 97.8 | 5.4 / 10.9 | 0.0 / 100.0 | 0 / 0 | 29 of 36 / 39 of 39 |
| Sidewalk, stationary | 37.7 / 65.1 | 41.7 / 73.1 | 42.8 / 81.0 | 4.3 / 8.5 | 0.0 / 100.0 | 0 / 0 | 0 of 14 / 14 of 14 |
| City camera sweep | 43.6 / 123.7 | 53.3 / 163.6 | 55.1 / 270.0 | 14.5 / 33.3 | 5.3 / 98.6 | 0 / 85 | 10 of 16 / 16 of 16 |
| Port Gellhorn lot | 33.6 / 124.3 | 38.0 / 139.7 | 40.1 / 141.7 | 3.6 / 5.3 | 0.0 / 100.0 | 0 / 120 | 0 of 15 / 15 of 15 |
| Port camera sweep | 34.1 / 119.1 | 40.0 / 137.4 | 47.7 / 137.7 | 7.1 / 6.8 | 0.0 / 100.0 | 0 / 134 | 0 of 16 / 16 of 16 |
| Pistol aim | 32.4 / 122.5 | 44.4 / 148.2 | 118.6 / 148.2 | 15.2 / 5.7 | 0.6 / 100.0 | 1 / 98 | 0 of 12 / 12 of 12 |
| Pistol fire | 32.3 / 121.5 | 38.9 / 144.2 | 54.8 / 151.7 | 5.3 / 5.8 | 0.2 / 100.0 | 0 / 146 | 0 of 18 / 18 of 18 |
| After firing | 32.0 / 122.6 | 33.6 / 140.2 | 34.0 / 140.2 | 2.3 / 5.4 | 0.0 / 100.0 | 0 / 73 | 0 of 9 / 9 of 9 |

**Workload and telemetry** · Values are YAO / VODKA.

| Scene | Seconds | Frames | CPU (%) | GPU (%) | GPU (MHz) | System RAM (GiB) | Draws per frame |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Waterfront balcony | 16.0 / 16.0 | 539 / 482 | 68.4 / 58.8 | 98 / 98 | 2787 / 2783 | 10.8 / 14.1 | 5355 / 5364 |
| Pickup, first 300 m | 35.3 / 32.5 | 1025 / 838 | 73.7 / 65.1 | 99 / 98 | 2780 / 2788 | 10.9 / 14.3 | 7899 / 7848 |
| Pickup, 60–300 m | 19.7 / 19.4 | 572 / 497 | 74.7 / 65.8 | 98 / 98 | 2780 / 2787 | 10.9 / 14.4 | 6784 / 7668 |
| City center heavy ray tracing | 12.0 / 12.0 | 318 / 151 | 70.4 / 39.0 | 98 / 99 | 2788 / 2801 | 11.3 / 13.1 | 7331 / 7363 |
| Gate and crossing | 18.0 / 20.3 | 421 / 263 | 59.5 / 38.5 | 99 / 99 | 2794 / 2803 | 11.7 / 13.2 | 6460 / 6181 |
| Walking along sidewalk | 18.0 / 21.0 | 432 / 286 | 58.8 / 41.3 | 99 / 99 | 2792 / 2802 | 11.6 / 13.2 | 7296 / 7412 |
| City walk, five legs | 36.0 / 41.3 | 853 / 549 | 59.1 / 39.9 | 99 / 99 | 2792 / 2803 | 11.7 / 13.2 | 6772 / 6506 |
| Sidewalk, stationary | 14.0 / 14.0 | 373 / 217 | 58.9 / 40.4 | 99 / 99 | 2792 / 2799 | 11.6 / 13.1 | 5630 / 5856 |
| City camera sweep | 16.0 / 16.0 | 380 / 145 | 63.5 / 31.7 | 98 / 99 | 2789 / 2803 | 11.7 / 13.4 | 6362 / 8575 |
| Port Gellhorn lot | 15.0 / 15.0 | 443 / 120 | 55.5 / 22.8 | 99 / 99 | 2790 / 2805 | 10.8 / 11.3 | 5953 / 5876 |
| Port camera sweep | 16.0 / 16.0 | 466 / 134 | 59.9 / 25.1 | 99 / 99 | 2788 / 2808 | 10.7 / 11.4 | 5414 / 4979 |
| Pistol aim | 12.0 / 12.0 | 361 / 98 | 61.0 / 24.9 | 98 / 99 | 2790 / 2808 | 10.8 / 11.5 | 5855 / 5649 |
| Pistol fire | 18.0 / 18.0 | 554 / 146 | 65.4 / 25.9 | 99 / 99 | 2790 / 2806 | 10.9 / 11.4 | 5760 / 5704 |
| After firing | 9.0 / 9.0 | 282 / 73 | 60.5 / 27.0 | 99 / 99 | 2791 / 2808 | 10.8 / 11.4 | 5922 / 5960 |

**Repeat samples** · Values are average FPS / 1% low.

| Run | City center heavy ray tracing | Port lot | Aim | Fire |
| --- | ---: | ---: | ---: | ---: |
| yao-city-1 | 26.55 / 16.86 | 29.52 / 25.77 | 30.04 / 15.21 | 30.73 / 23.38 |
| vodka-city-1 | 7.04 / 1.45 | 8.02 / 7.11 | 8.08 / 6.75 | 8.14 / 6.76 |
| vodka-city-2 | 12.54 / 10.67 | 8.20 / 7.52 | 8.39 / 6.32 | 8.56 / 7.13 |

**Launch outcomes**

| Attempt | Startup queue | Outcome |
| --- | --- | --- |
| VODKA drive 1 | Timeout at 420 s | No gameplay, closed cleanly |
| YAO drive 1 | 55.6 s, 94,844 jobs | Waterfront and first 300 m scored |
| VODKA drive 2 | Lazy diagnostic | Discarded for incomplete rendering |
| YAO city 1 | 51.8 s, 94,844 jobs | City, Port and shooting scored |
| VODKA drive 3 | 837.4 s, 91,226 jobs | Full queue, complete waterfront and drive |
| VODKA city 1 | 21.6 s, 91,227 jobs | Port and shooting matched, first walk diverged |
| VODKA city 2 | 263.8 s, 94,719 jobs | City matched, Port repeat |
| YAO city 2 | 46.7 s, 94,844 jobs | 15:00:27 Pacific, device hung 0x887A0006 during Story entry, 12 submissions ahead of 257 lists |
| YAO city 3 | 15.1 s, 94,844 jobs | 15:02:21 Pacific, same error just after crossing, 8 submissions ahead of 195 lists |

</details>

### 4K output · FSR Quality

The 4K test used Series X and full textures, with FSR Quality upscaling from 1440p. Both builds were below 6 FPS at the matched City center heavy ray tracing checkpoint. During the vehicle attempt, YAO pulled out and stopped at the garage wall while VODKA stayed parked. The test yielded no matched 4K driving score.

| City center heavy ray tracing | YAO 1.2.5 FPS | VODKA 0.8.1 FPS | YAO / VODKA |
| --- | ---: | ---: | ---: |
| First pass | 5.45 | 1.33 | 4.10× |
| Warm repeat | 4.82 | 1.36 | 3.54× |

<details>
<summary>4K sampled windows, VRAM, and run outcomes</summary>

**Sampled windows** · Only the first pass and warm repeat are matched checkpoint pairs.

| Window | Build | Seconds | Presents | Avg FPS | Batch FPS range | Longest frame (ms) | Peak queued pipelines |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| First pass | YAO 1.2.5 | 16.52 | 90 | 5.45 | 5.4–5.5 | 203.7 | 0 |
| First pass | VODKA 0.8.1 | 18.04 | 24 | 1.33 | 1.2–1.4 | 959.9 | 0 |
| Warm repeat | YAO 1.2.5 | 31.10 | 150 | 4.82 | 4.8–4.9 | 229.4 | 0 |
| Warm repeat | VODKA 0.8.1 | 35.23 | 48 | 1.36 | 1.3–1.4 | 930.1 | 0 |
| Parking pullout | YAO 1.2.5 | 21.89 | 119 | 5.44 | 4.7–6.1 | 241.6 | 0 |
| Parked throttle attempt | VODKA 0.8.1 | 18.07 | 24 | 1.33 | 1.2–1.4 | 931.0 | 0 |

**VRAM** · Dedicated and shared values are Windows per-process counters. GPU-local usage and budget come from separate runtime readings. Both builds exceeded the reported GPU-local budget on the first pass.

| Window | Build | Median dedicated (MiB) | Peak dedicated (MiB) | Peak shared (MiB) | Samples | GPU-local usage / budget |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| First pass | YAO 1.2.5 | 7,356 | 7,359 | 3,601 | 10 | 9,998 / 6,830 MB |
| First pass | VODKA 0.8.1 | 6,994 | 7,039 | 5,400 | 11 | 11.0 / 6.7 GB (overlay) |
| Warm repeat | YAO 1.2.5 | 7,413 | 7,423 | 3,647 | 20 | 9,976 / 6,854 MB |
| Warm repeat | VODKA 0.8.1 | 6,865 | 6,873 | 5,470 | 19 | — |
| Parking pullout | YAO 1.2.5 | 7,401 | 7,460 | 3,529 | 13 | 9,962 / 6,850 MB |
| Parked throttle attempt | VODKA 0.8.1 | 6,885 | 6,919 | 5,472 | 12 | — |

**Run outcomes**

| Run | Build | Exit code | Outcome |
| --- | --- | --- | --- |
| yao-1 | YAO 1.2.5 | 0 | Startup warm-up completed |
| yao-2 | YAO 1.2.5 | 0 | First matched checkpoint; vehicle entry stopped short |
| vodka-1 | VODKA 0.8.1 | 0 | First matched checkpoint |
| vodka-2 | VODKA 0.8.1 | 0 | Warm repeat; car stayed parked |
| yao-4 | YAO 1.2.5 | 0 | Warm repeat; car pulled out and stopped at the garage wall |
| vodka-3 | VODKA 0.8.1 | 0 | Longer attempt stopped before the throttle window |

</details>

## Estimated performance

The tables reproduce the FPS ranges shown in YAO Setup at the four standard output resolutions. They estimate rendered FPS with the cap removed and Special Features, including frame generation and Squeezer, turned off.

The reference is a Radeon RX 6600 with a Ryzen 7 5700 and 32 GB of RAM. The launcher estimates lighter and busier scenes from earlier gameplay logs. Other cards, Series X, and most higher-resolution figures are projections. Laptop power limits, VRAM, traffic, drivers, and settings can change the results. A range assumes the game loads on that hardware.

### Radeon RX 6600, Series S

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 23–36 | 15–24 | 11–18 | 6–10 |
| Ultra quality | 24–38 | 19–31 | 13–22 | 8–13 |
| Quality | 24–38 | 20–33 | 15–25 | 9–15 |
| Balanced | 24–38 | 21–34 | 17–27 | 10–16 |
| Performance | 24–38 | 22–35 | 18–29 | 11–18 |
| Ultra performance | 24–38 | 23–36 | 20–31 | 14–22 |

### Desktop Radeon RX 6000 models

<details>
<summary>Radeon RX 6300</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 6–11 | 3–7 | 2–5 | 1–3 |
| Ultra quality | 7–13 | 5–9 | 3–6 | 1–4 |
| Quality | 7–13 | 5–10 | 3–7 | 1–4 |
| Balanced | 7–13 | 6–10 | 4–8 | 2–5 |
| Performance | 7–13 | 6–11 | 4–8 | 2–5 |
| Ultra performance | 7–13 | 7–12 | 5–9 | 3–6 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 5–10 | 2–6 | 1–4 | 1–3 |
| Ultra quality | 6–12 | 4–8 | 2–6 | 1–3 |
| Quality | 6–12 | 4–9 | 2–6 | 1–4 |
| Balanced | 6–12 | 4–10 | 3–7 | 1–4 |
| Performance | 6–12 | 5–10 | 3–8 | 1–5 |
| Ultra performance | 6–12 | 5–11 | 4–9 | 2–6 |

</details>

<details>
<summary>Radeon RX 6400</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 10–18 | 5–11 | 3–8 | 2–5 |
| Ultra quality | 12–20 | 8–15 | 5–10 | 2–6 |
| Quality | 12–20 | 9–16 | 5–11 | 3–7 |
| Balanced | 12–20 | 9–17 | 6–13 | 3–7 |
| Performance | 12–20 | 10–18 | 7–14 | 4–8 |
| Ultra performance | 12–20 | 11–19 | 8–15 | 5–10 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 8–17 | 4–10 | 3–7 | 1–4 |
| Ultra quality | 10–19 | 6–14 | 4–9 | 2–5 |
| Quality | 10–19 | 7–15 | 4–10 | 2–6 |
| Balanced | 10–19 | 7–16 | 5–12 | 2–7 |
| Performance | 10–19 | 8–17 | 6–13 | 3–7 |
| Ultra performance | 10–19 | 9–17 | 6–14 | 4–9 |

</details>

<details>
<summary>Radeon RX 6500</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 11–20 | 6–12 | 4–8 | 2–5 |
| Ultra quality | 13–22 | 8–16 | 5–10 | 3–6 |
| Quality | 13–22 | 9–17 | 6–12 | 3–7 |
| Balanced | 13–22 | 10–18 | 7–14 | 3–8 |
| Performance | 13–22 | 11–19 | 8–15 | 4–8 |
| Ultra performance | 13–22 | 11–20 | 9–16 | 5–11 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 9–18 | 5–11 | 3–8 | 1–4 |
| Ultra quality | 11–20 | 7–15 | 4–10 | 2–6 |
| Quality | 11–20 | 7–16 | 5–11 | 2–6 |
| Balanced | 11–20 | 8–17 | 6–13 | 3–7 |
| Performance | 11–20 | 9–18 | 6–14 | 3–8 |
| Ultra performance | 11–20 | 9–19 | 7–15 | 4–10 |

</details>

<details>
<summary>Radeon RX 6500 XT</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 13–23 | 7–14 | 5–10 | 2–6 |
| Ultra quality | 14–25 | 10–18 | 6–12 | 3–7 |
| Quality | 14–25 | 11–20 | 7–14 | 4–8 |
| Balanced | 14–25 | 11–21 | 8–16 | 4–9 |
| Performance | 14–25 | 12–22 | 9–17 | 5–10 |
| Ultra performance | 14–25 | 13–23 | 10–19 | 6–12 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 10–21 | 5–13 | 4–9 | 2–5 |
| Ultra quality | 12–23 | 8–17 | 5–11 | 2–7 |
| Quality | 12–23 | 9–18 | 6–13 | 3–7 |
| Balanced | 12–23 | 9–19 | 7–15 | 3–8 |
| Performance | 12–23 | 10–21 | 7–16 | 4–9 |
| Ultra performance | 12–23 | 11–21 | 8–17 | 5–11 |

</details>

<details>
<summary>Radeon RX 6600</summary>

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 20–35 | 12–23 | 9–16 | 5–9 |
| Ultra quality | 21–37 | 16–29 | 11–20 | 6–12 |
| Quality | 21–37 | 18–31 | 13–23 | 7–14 |
| Balanced | 21–37 | 18–32 | 14–26 | 8–15 |
| Performance | 21–37 | 19–34 | 15–28 | 9–17 |
| Ultra performance | 21–37 | 20–35 | 17–30 | 11–21 |

</details>

<details>
<summary>Radeon RX 6600 XT</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 24–39 | 16–27 | 12–20 | 7–12 |
| Ultra quality | 25–41 | 21–34 | 15–24 | 9–15 |
| Quality | 25–41 | 22–36 | 17–27 | 10–17 |
| Balanced | 25–41 | 23–37 | 19–30 | 11–19 |
| Performance | 25–41 | 24–38 | 20–32 | 12–20 |
| Ultra performance | 25–41 | 24–39 | 21–34 | 15–25 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 21–38 | 14–25 | 10–19 | 5–11 |
| Ultra quality | 23–40 | 18–32 | 12–23 | 7–14 |
| Quality | 23–40 | 19–34 | 14–26 | 8–16 |
| Balanced | 23–40 | 20–36 | 16–29 | 9–17 |
| Performance | 23–40 | 21–37 | 17–31 | 10–19 |
| Ultra performance | 23–40 | 21–38 | 18–33 | 13–23 |

</details>

<details>
<summary>Radeon RX 6650 XT</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 24–39 | 17–28 | 12–21 | 7–12 |
| Ultra quality | 25–42 | 21–34 | 15–25 | 9–16 |
| Quality | 25–42 | 22–36 | 17–28 | 10–17 |
| Balanced | 25–42 | 23–38 | 19–31 | 12–19 |
| Performance | 25–42 | 24–39 | 20–33 | 13–21 |
| Ultra performance | 25–42 | 24–40 | 22–35 | 16–25 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 21–39 | 14–26 | 10–19 | 6–11 |
| Ultra quality | 23–41 | 18–33 | 13–23 | 8–14 |
| Quality | 23–41 | 19–35 | 14–27 | 9–16 |
| Balanced | 23–41 | 20–36 | 16–30 | 9–18 |
| Performance | 23–41 | 21–38 | 17–31 | 10–19 |
| Ultra performance | 23–41 | 22–39 | 19–34 | 13–24 |

</details>

<details>
<summary>Radeon RX 6700</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 25–41 | 18–30 | 14–22 | 8–13 |
| Ultra quality | 26–44 | 22–37 | 16–27 | 10–17 |
| Quality | 26–44 | 23–39 | 18–30 | 11–19 |
| Balanced | 26–44 | 24–40 | 20–33 | 13–21 |
| Performance | 26–44 | 25–41 | 21–35 | 14–23 |
| Ultra performance | 26–44 | 25–42 | 23–37 | 17–28 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 22–41 | 15–28 | 11–21 | 6–12 |
| Ultra quality | 24–43 | 19–35 | 14–26 | 8–16 |
| Quality | 24–43 | 20–38 | 16–29 | 9–18 |
| Balanced | 24–43 | 21–39 | 17–32 | 10–19 |
| Performance | 24–43 | 22–40 | 18–34 | 11–21 |
| Ultra performance | 24–43 | 23–41 | 20–36 | 14–26 |

</details>

<details>
<summary>Radeon RX 6700 XT</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 26–44 | 20–33 | 15–25 | 9–15 |
| Ultra quality | 27–46 | 23–39 | 18–30 | 12–19 |
| Quality | 27–46 | 24–41 | 20–33 | 13–22 |
| Balanced | 27–46 | 25–42 | 22–36 | 14–24 |
| Performance | 27–46 | 26–44 | 23–38 | 15–25 |
| Ultra performance | 27–46 | 26–44 | 24–40 | 18–31 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 23–44 | 17–31 | 13–24 | 7–14 |
| Ultra quality | 24–46 | 21–39 | 15–29 | 9–18 |
| Quality | 24–46 | 22–41 | 17–32 | 11–20 |
| Balanced | 24–46 | 22–42 | 19–35 | 12–22 |
| Performance | 24–46 | 23–43 | 20–37 | 13–24 |
| Ultra performance | 24–46 | 24–44 | 21–39 | 16–29 |

</details>

<details>
<summary>Radeon RX 6750 GRE 10 GB</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 25–41 | 18–30 | 14–22 | 8–13 |
| Ultra quality | 26–44 | 22–37 | 16–27 | 10–17 |
| Quality | 26–44 | 23–39 | 18–30 | 11–19 |
| Balanced | 26–44 | 24–40 | 20–33 | 13–21 |
| Performance | 26–44 | 25–41 | 21–35 | 14–23 |
| Ultra performance | 26–44 | 25–42 | 23–37 | 17–28 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 22–41 | 15–28 | 11–21 | 6–12 |
| Ultra quality | 24–43 | 19–35 | 14–26 | 8–16 |
| Quality | 24–43 | 20–38 | 16–29 | 9–18 |
| Balanced | 24–43 | 21–39 | 17–32 | 10–19 |
| Performance | 24–43 | 22–40 | 18–34 | 11–21 |
| Ultra performance | 24–43 | 23–41 | 20–36 | 14–26 |

</details>

<details>
<summary>Radeon RX 6750 GRE 12 GB</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 26–43 | 19–32 | 15–25 | 9–15 |
| Ultra quality | 27–45 | 23–39 | 18–29 | 11–19 |
| Quality | 27–45 | 24–41 | 20–33 | 13–21 |
| Balanced | 27–45 | 25–42 | 21–36 | 14–23 |
| Performance | 27–45 | 26–43 | 22–37 | 15–25 |
| Ultra performance | 27–45 | 26–44 | 24–40 | 18–30 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 23–43 | 17–31 | 12–23 | 7–14 |
| Ultra quality | 24–45 | 20–38 | 15–28 | 9–17 |
| Quality | 24–45 | 22–40 | 17–31 | 10–20 |
| Balanced | 24–45 | 22–41 | 19–34 | 12–22 |
| Performance | 24–45 | 23–43 | 20–36 | 13–23 |
| Ultra performance | 24–45 | 23–44 | 21–39 | 15–28 |

</details>

<details>
<summary>Radeon RX 6750 XT</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 26–45 | 20–34 | 16–26 | 9–16 |
| Ultra quality | 27–46 | 24–40 | 19–31 | 12–20 |
| Quality | 27–46 | 25–42 | 20–34 | 13–22 |
| Balanced | 27–46 | 25–43 | 22–37 | 15–24 |
| Performance | 27–46 | 26–44 | 23–39 | 16–26 |
| Ultra performance | 27–46 | 26–45 | 24–41 | 19–31 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 24–44 | 17–32 | 13–24 | 7–14 |
| Ultra quality | 25–47 | 21–39 | 16–29 | 10–19 |
| Quality | 25–47 | 22–41 | 18–33 | 11–21 |
| Balanced | 25–47 | 23–43 | 19–36 | 12–23 |
| Performance | 25–47 | 23–44 | 20–38 | 13–25 |
| Ultra performance | 25–47 | 24–45 | 21–40 | 16–30 |

</details>

<details>
<summary>Radeon RX 6800</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 27–46 | 21–36 | 17–28 | 10–17 |
| Ultra quality | 28–48 | 25–42 | 20–33 | 13–22 |
| Quality | 28–48 | 26–44 | 22–36 | 15–24 |
| Balanced | 28–48 | 26–45 | 23–39 | 16–26 |
| Performance | 28–48 | 27–46 | 24–41 | 17–28 |
| Ultra performance | 28–48 | 27–47 | 25–43 | 20–34 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 24–47 | 18–35 | 14–27 | 8–16 |
| Ultra quality | 25–49 | 22–42 | 17–32 | 11–20 |
| Quality | 25–49 | 23–44 | 19–35 | 12–23 |
| Balanced | 25–49 | 23–45 | 20–38 | 13–25 |
| Performance | 25–49 | 24–46 | 21–40 | 14–27 |
| Ultra performance | 25–49 | 25–47 | 22–43 | 17–32 |

</details>

<details>
<summary>Radeon RX 6800 XT</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 27–47 | 22–37 | 18–30 | 11–18 |
| Ultra quality | 28–49 | 25–43 | 21–35 | 14–23 |
| Quality | 28–49 | 26–45 | 22–38 | 15–26 |
| Balanced | 28–49 | 26–46 | 24–41 | 17–28 |
| Performance | 28–49 | 27–47 | 25–42 | 18–30 |
| Ultra performance | 28–49 | 27–48 | 26–44 | 21–35 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 25–48 | 19–36 | 15–28 | 9–17 |
| Ultra quality | 26–50 | 23–43 | 18–33 | 11–22 |
| Quality | 26–50 | 23–45 | 19–37 | 13–24 |
| Balanced | 26–50 | 24–46 | 21–40 | 14–26 |
| Performance | 26–50 | 25–47 | 22–42 | 15–28 |
| Ultra performance | 26–50 | 25–48 | 23–44 | 18–34 |

</details>

<details>
<summary>Radeon RX 6900 XT</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 27–47 | 22–38 | 18–30 | 11–18 |
| Ultra quality | 28–49 | 25–44 | 21–35 | 14–23 |
| Quality | 28–49 | 26–45 | 22–38 | 16–26 |
| Balanced | 28–49 | 26–46 | 24–41 | 17–28 |
| Performance | 28–49 | 27–47 | 25–42 | 18–30 |
| Ultra performance | 28–49 | 27–48 | 26–44 | 21–35 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 25–48 | 19–36 | 15–28 | 9–17 |
| Ultra quality | 26–50 | 23–43 | 18–34 | 12–22 |
| Quality | 26–50 | 24–45 | 20–37 | 13–24 |
| Balanced | 26–50 | 24–46 | 21–40 | 14–27 |
| Performance | 26–50 | 25–48 | 22–42 | 15–29 |
| Ultra performance | 26–50 | 25–48 | 23–44 | 18–34 |

</details>

<details>
<summary>Radeon RX 6950 XT</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 27–48 | 23–38 | 18–31 | 11–19 |
| Ultra quality | 28–49 | 26–44 | 21–36 | 15–24 |
| Quality | 28–49 | 26–46 | 23–39 | 16–27 |
| Balanced | 28–49 | 27–47 | 24–42 | 17–29 |
| Performance | 28–49 | 27–48 | 25–43 | 19–31 |
| Ultra performance | 28–49 | 28–48 | 26–45 | 21–36 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 25–49 | 20–38 | 16–29 | 9–18 |
| Ultra quality | 26–50 | 23–44 | 18–35 | 12–23 |
| Quality | 26–50 | 24–46 | 20–38 | 13–25 |
| Balanced | 26–50 | 24–47 | 22–41 | 15–28 |
| Performance | 26–50 | 25–48 | 22–43 | 16–30 |
| Ultra performance | 26–50 | 25–49 | 23–45 | 19–35 |

</details>

### Laptop Radeon RX 6000 models

<details>
<summary>Radeon RX 6300M</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 6–10 | 3–6 | 2–4 | 1–3 |
| Ultra quality | 7–12 | 4–8 | 2–6 | 1–3 |
| Quality | 7–12 | 5–9 | 3–6 | 1–4 |
| Balanced | 7–12 | 5–10 | 3–7 | 1–4 |
| Performance | 7–12 | 6–10 | 4–8 | 2–5 |
| Ultra performance | 7–12 | 6–11 | 4–9 | 2–6 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 5–10 | 2–6 | 1–4 | 1–2 |
| Ultra quality | 5–11 | 3–8 | 2–5 | 1–3 |
| Quality | 5–11 | 4–8 | 2–6 | 1–3 |
| Balanced | 5–11 | 4–9 | 3–7 | 1–4 |
| Performance | 5–11 | 4–9 | 3–7 | 1–4 |
| Ultra performance | 5–11 | 5–10 | 3–8 | 2–5 |

</details>

<details>
<summary>Radeon RX 6450M</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 9–16 | 5–10 | 3–7 | 1–4 |
| Ultra quality | 11–18 | 7–13 | 4–9 | 2–5 |
| Quality | 11–18 | 7–14 | 5–10 | 2–6 |
| Balanced | 11–18 | 8–15 | 6–11 | 3–6 |
| Performance | 11–18 | 9–16 | 6–12 | 3–7 |
| Ultra performance | 11–18 | 9–16 | 7–13 | 4–9 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 7–15 | 4–9 | 2–6 | 1–4 |
| Ultra quality | 9–16 | 5–12 | 3–8 | 1–5 |
| Quality | 9–16 | 6–13 | 4–9 | 2–5 |
| Balanced | 9–16 | 6–14 | 4–10 | 2–6 |
| Performance | 9–16 | 7–15 | 5–11 | 2–6 |
| Ultra performance | 9–16 | 8–15 | 6–12 | 3–8 |

</details>

<details>
<summary>Radeon RX 6500M</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 11–19 | 6–11 | 4–8 | 2–5 |
| Ultra quality | 13–21 | 8–15 | 5–10 | 3–6 |
| Quality | 13–21 | 9–17 | 6–12 | 3–7 |
| Balanced | 13–21 | 10–18 | 7–13 | 3–8 |
| Performance | 13–21 | 11–19 | 7–14 | 4–8 |
| Ultra performance | 13–21 | 11–20 | 8–16 | 5–10 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 9–18 | 4–11 | 3–8 | 1–4 |
| Ultra quality | 10–20 | 6–14 | 4–9 | 2–6 |
| Quality | 10–20 | 7–15 | 5–11 | 2–6 |
| Balanced | 10–20 | 8–16 | 5–12 | 3–7 |
| Performance | 10–20 | 9–17 | 6–13 | 3–8 |
| Ultra performance | 10–20 | 9–18 | 7–15 | 4–10 |

</details>

<details>
<summary>Radeon RX 6550M</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 12–21 | 6–13 | 4–9 | 2–5 |
| Ultra quality | 14–24 | 9–17 | 5–11 | 3–7 |
| Quality | 14–24 | 10–19 | 7–13 | 3–8 |
| Balanced | 14–24 | 11–20 | 8–15 | 4–8 |
| Performance | 14–24 | 12–21 | 8–16 | 4–9 |
| Ultra performance | 14–24 | 12–22 | 9–18 | 6–12 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 10–20 | 5–12 | 3–8 | 2–5 |
| Ultra quality | 11–22 | 7–16 | 4–10 | 2–6 |
| Quality | 11–22 | 8–17 | 5–12 | 3–7 |
| Balanced | 11–22 | 9–18 | 6–14 | 3–8 |
| Performance | 11–22 | 10–19 | 7–15 | 3–8 |
| Ultra performance | 11–22 | 10–20 | 8–16 | 4–11 |

</details>

<details>
<summary>Radeon RX 6600M</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 19–36 | 12–24 | 8–17 | 4–10 |
| Ultra quality | 21–39 | 16–30 | 11–21 | 6–13 |
| Quality | 21–39 | 17–33 | 12–24 | 7–14 |
| Balanced | 21–39 | 18–34 | 14–27 | 8–16 |
| Performance | 21–39 | 19–36 | 15–29 | 9–17 |
| Ultra performance | 21–39 | 19–37 | 16–31 | 11–22 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 16–34 | 10–22 | 7–16 | 4–9 |
| Ultra quality | 18–37 | 13–29 | 9–20 | 5–12 |
| Quality | 18–37 | 14–31 | 10–22 | 6–13 |
| Balanced | 18–37 | 15–32 | 11–25 | 6–15 |
| Performance | 18–37 | 16–34 | 12–27 | 7–16 |
| Ultra performance | 18–37 | 17–35 | 14–29 | 9–20 |

</details>

<details>
<summary>Radeon RX 6650M</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 20–38 | 13–25 | 9–18 | 5–11 |
| Ultra quality | 21–41 | 17–32 | 11–23 | 7–14 |
| Quality | 21–41 | 18–34 | 13–26 | 7–15 |
| Balanced | 21–41 | 18–36 | 15–29 | 8–17 |
| Performance | 21–41 | 19–37 | 16–31 | 9–19 |
| Ultra performance | 21–41 | 20–39 | 17–33 | 12–23 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 17–36 | 10–23 | 7–17 | 4–10 |
| Ultra quality | 19–39 | 14–30 | 9–21 | 5–13 |
| Quality | 19–39 | 15–33 | 11–24 | 6–14 |
| Balanced | 19–39 | 16–34 | 12–27 | 7–16 |
| Performance | 19–39 | 17–36 | 13–29 | 7–17 |
| Ultra performance | 19–39 | 17–37 | 14–31 | 9–21 |

</details>

<details>
<summary>Radeon RX 6650M XT</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 20–40 | 14–27 | 10–20 | 5–12 |
| Ultra quality | 22–43 | 17–34 | 12–24 | 7–15 |
| Quality | 22–43 | 19–37 | 14–28 | 8–17 |
| Balanced | 22–43 | 19–38 | 16–31 | 9–19 |
| Performance | 22–43 | 20–40 | 17–33 | 10–20 |
| Ultra performance | 22–43 | 21–41 | 18–35 | 12–25 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 18–39 | 11–25 | 8–18 | 4–11 |
| Ultra quality | 19–41 | 15–33 | 10–23 | 6–14 |
| Quality | 19–41 | 16–35 | 12–26 | 7–15 |
| Balanced | 19–41 | 17–36 | 13–29 | 7–17 |
| Performance | 19–41 | 18–38 | 14–31 | 8–19 |
| Ultra performance | 19–41 | 18–39 | 15–34 | 10–23 |

</details>

<details>
<summary>Radeon RX 6700M</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 21–42 | 15–29 | 11–22 | 6–13 |
| Ultra quality | 23–45 | 18–37 | 13–27 | 8–16 |
| Quality | 23–45 | 20–39 | 15–30 | 9–18 |
| Balanced | 23–45 | 20–40 | 17–33 | 10–20 |
| Performance | 23–45 | 21–42 | 18–35 | 11–22 |
| Ultra performance | 23–45 | 22–43 | 19–38 | 14–27 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 19–41 | 12–27 | 9–20 | 5–12 |
| Ultra quality | 20–44 | 16–35 | 11–25 | 6–15 |
| Quality | 20–44 | 17–37 | 12–28 | 7–17 |
| Balanced | 20–44 | 18–39 | 14–31 | 8–19 |
| Performance | 20–44 | 18–41 | 15–33 | 9–20 |
| Ultra performance | 20–44 | 19–42 | 16–36 | 11–25 |

</details>

<details>
<summary>Radeon RX 6800M</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 23–46 | 17–33 | 12–25 | 7–15 |
| Ultra quality | 24–48 | 20–41 | 15–30 | 9–19 |
| Quality | 24–48 | 21–43 | 17–34 | 11–21 |
| Balanced | 24–48 | 22–44 | 18–37 | 12–24 |
| Performance | 24–48 | 22–46 | 19–39 | 13–25 |
| Ultra performance | 24–48 | 23–47 | 21–42 | 15–31 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 20–45 | 14–32 | 10–23 | 6–14 |
| Ultra quality | 21–48 | 17–39 | 13–29 | 8–18 |
| Quality | 21–48 | 19–42 | 14–32 | 9–20 |
| Balanced | 21–48 | 19–43 | 16–36 | 9–22 |
| Performance | 21–48 | 20–45 | 17–38 | 10–24 |
| Ultra performance | 21–48 | 20–46 | 18–40 | 13–29 |

</details>

<details>
<summary>Radeon RX 6850M XT</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 23–48 | 17–35 | 13–27 | 8–16 |
| Ultra quality | 24–50 | 21–43 | 16–32 | 10–21 |
| Quality | 24–50 | 22–45 | 18–36 | 11–23 |
| Balanced | 24–50 | 22–46 | 19–39 | 12–25 |
| Performance | 24–50 | 23–47 | 20–41 | 13–27 |
| Ultra performance | 24–50 | 23–48 | 21–44 | 16–33 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 21–47 | 15–34 | 11–25 | 6–15 |
| Ultra quality | 22–50 | 18–41 | 13–31 | 8–19 |
| Quality | 22–50 | 19–44 | 15–34 | 9–21 |
| Balanced | 22–50 | 20–45 | 17–38 | 10–23 |
| Performance | 22–50 | 20–47 | 17–40 | 11–25 |
| Ultra performance | 22–50 | 21–48 | 19–42 | 14–31 |

</details>

<details>
<summary>Radeon RX 6550S</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 11–20 | 6–12 | 4–9 | 2–5 |
| Ultra quality | 13–22 | 8–16 | 5–11 | 3–6 |
| Quality | 13–22 | 9–18 | 6–12 | 3–7 |
| Balanced | 13–22 | 10–18 | 7–14 | 4–8 |
| Performance | 13–22 | 11–20 | 8–15 | 4–9 |
| Ultra performance | 13–22 | 12–21 | 9–17 | 5–11 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 9–19 | 5–11 | 3–8 | 1–5 |
| Ultra quality | 11–21 | 7–15 | 4–10 | 2–6 |
| Quality | 11–21 | 8–16 | 5–11 | 2–7 |
| Balanced | 11–21 | 8–17 | 6–13 | 3–7 |
| Performance | 11–21 | 9–18 | 6–14 | 3–8 |
| Ultra performance | 11–21 | 10–19 | 7–15 | 4–10 |

</details>

<details>
<summary>Radeon RX 6600S</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 17–32 | 10–20 | 7–14 | 4–8 |
| Ultra quality | 19–34 | 14–26 | 9–18 | 5–11 |
| Quality | 19–34 | 15–28 | 10–20 | 6–12 |
| Balanced | 19–34 | 16–30 | 12–23 | 6–13 |
| Performance | 19–34 | 17–31 | 13–25 | 7–15 |
| Ultra performance | 19–34 | 17–32 | 14–27 | 9–18 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 14–30 | 8–18 | 6–13 | 3–8 |
| Ultra quality | 16–33 | 11–24 | 7–17 | 4–10 |
| Quality | 16–33 | 12–27 | 8–19 | 5–11 |
| Balanced | 16–33 | 13–28 | 10–21 | 5–12 |
| Performance | 16–33 | 14–29 | 11–23 | 6–13 |
| Ultra performance | 16–33 | 15–30 | 12–25 | 7–17 |

</details>

<details>
<summary>Radeon RX 6700S</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 19–37 | 12–24 | 9–18 | 5–10 |
| Ultra quality | 21–40 | 16–31 | 11–22 | 6–13 |
| Quality | 21–40 | 17–34 | 13–25 | 7–15 |
| Balanced | 21–40 | 18–35 | 14–28 | 8–17 |
| Performance | 21–40 | 19–37 | 15–30 | 9–18 |
| Ultra performance | 21–40 | 20–38 | 17–32 | 11–22 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 17–36 | 10–23 | 7–16 | 4–9 |
| Ultra quality | 18–38 | 14–30 | 9–20 | 5–12 |
| Quality | 18–38 | 15–32 | 10–23 | 6–14 |
| Balanced | 18–38 | 15–33 | 12–26 | 6–15 |
| Performance | 18–38 | 16–35 | 13–28 | 7–17 |
| Ultra performance | 18–38 | 17–36 | 14–31 | 9–21 |

</details>

<details>
<summary>Radeon RX 6800S</summary>

**Series S**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 21–41 | 14–27 | 10–20 | 5–12 |
| Ultra quality | 22–43 | 18–35 | 12–25 | 7–15 |
| Quality | 22–43 | 19–37 | 14–28 | 8–17 |
| Balanced | 22–43 | 20–38 | 16–31 | 9–19 |
| Performance | 22–43 | 20–40 | 17–33 | 10–20 |
| Ultra performance | 22–43 | 21–41 | 18–36 | 13–25 |

**Series X**

| FSR mode | 720p | 1080p | 1440p | 4K |
| --- | ---: | ---: | ---: | ---: |
| Native AA | 18–39 | 11–26 | 8–19 | 4–11 |
| Ultra quality | 19–42 | 15–33 | 10–23 | 6–14 |
| Quality | 19–42 | 16–35 | 12–26 | 7–16 |
| Balanced | 19–42 | 17–37 | 13–29 | 7–17 |
| Performance | 19–42 | 18–39 | 14–31 | 8–19 |
| Ultra performance | 19–42 | 18–40 | 15–34 | 10–24 |

</details>

Use the launcher to see estimates for 936p and ultrawide resolutions.

## Credits

Third-party notices and licenses are supplied with the bundled runtimes and helpers.

**OpenAI Codex** — assisted with launcher development, release validation, and benchmark documentation.
