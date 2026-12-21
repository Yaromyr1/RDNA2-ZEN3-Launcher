MAIN GOAL OF THIS BUILD : Best possible performance and quality on RDNA2,  ZEN3 systems. Other systems may work but are untested and may perform much worse.

# YAO ZEN3 RDNA2 Launcher

YAO is a Windows launcher for Grand Theft Auto VI with guided setup, Radeon graphics profiles, bundled runtimes, and automatic launcher updates. The larp build was used for development.

## Set up YAO

1. On the [GitHub Releases page](https://github.com/Yaromyr1/RDNA2-ZEN3-Launcher/releases), download and run **YAO-ZEN3-RDNA2-Full-Setup-1.2.5.exe**. Full Setup includes the runtimes and graphics libraries. The launcher updater uses **YAO-1.2.5.zip**.
2. Install to a writable folder on 64-bit Windows 10 (build 19041 or later) or Windows 11. Use a supported GPU with its current driver.
3. Open YAO Launcher. Under **Setup**, select the folder containing your own game files, including `game_scarlett_master.exe` and `shaders.rpf`. The game artwork appears after the launcher verifies the folder.
4. Choose the Radeon model that matches your PC. Start with the **Series S** profile and the recommended resolution and FSR mode for your card. Continue to **Review & play** and start the game.
5. Allow the first launch time to prepare shaders and pipelines for your GPU and driver. Keep the generated cache for later launches.

YAO checks GitHub for launcher updates by default. Verified updates install after you close the game and launcher. RX 500 support is experimental. The optional in-game phone browser uses an installed copy of Firefox.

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
