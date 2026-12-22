# Yao Menu

Yao Menu adapts the ScriptHook VI Story Mode trainer by modpapi and contributors, distributed under GPL-3.0-or-later. The host, native table and vehicle catalog come from the Old Wolf trainer profile. See its trainer notices for attribution.

In **YAO MODE**, enable **In-game YAO mod menu** on **Launch**. YAO MODE uses the custom LarpCity runtime with the native ScriptHook adapter. Once Story Mode loads, press backslash to open or close Yao Menu. Use the arrow keys and Enter to navigate and Backspace to go back.

On a controller, hold **B / Circle** and press **D-pad Left** to open or close the menu. Release D-pad Left before pressing again. Use the D-pad or left stick to navigate, A / Cross to select and B / Circle to go back. Neither stick can trigger the shortcut. While YAO Menu is open, the matching YAO runtime routes controller input to the menu only, even when you opened the menu with the keyboard. A menu opened with the controller closes if the game loses focus or the controller disconnects.

- **Phone** uses the iFruit browser with Firefox in MAIN when Yao Menu is enabled outside experimental frame generation.
- **Cash on hand** sets the active wallet to $0–$20,000. Highlight Balance, type the amount and press Enter. Backspace erases a digit. Left and right change the balance immediately, with faster steps when held on the controller. The $1,000, $5,000 and $20,000 presets take one press. Undo restores the preceding verified balance within the limit. The bank stays separate.
- **Criminal profile** changes the active story character as soon as you move left or right. Freeze holds the current score and condition for this character. Undo restores the value from before the first edit. Wanted stars and individual crime statistics are separate.
- **Quick travel** offers named destinations and a return to your last departure point. Wait for the game to finish streaming before starting another trip. Inspired by [VIctoryTrainer's saved locations](https://github.com/Keel62155/VIctoryTrainer).
- **Quick actions** groups available player, vehicle and clock actions. This shortcut page was inspired by [Chiev VI](https://github.com/Lechefdev/chiev-vi). Settings controls the position and speed display while the menu is open.
- **Vehicle → Car Garage** supports single-car Jason autosaves. Enable autosave first. On first launch compatible manual saves supply older personal cars, with one entry per serial.
  - **Add current car** selects the car while seated. Park, exit, stay within 10 metres and select again within 60 seconds. The game temporarily registers the car. After autosave and restart, the new car joins the collection and the prior saved car returns.
  - **Browse** selects a saved car. On foot, choose **Make selected car active** twice to queue it. The outgoing car is stored from its latest autosave. **Cancel pending change** keeps the current car.
  - **Save and Restart** requests a game save and restarts automatically after verification. If saving is unavailable it waits for an autosave. If none arrives in 90 seconds the game stays open. Save and restart manually or cancel. Pending requests also run on the next Yao Menu launch. Resume from autosave.
  - **Remove tracker and fix stolen status** checks your active personal car. Finish with **Save and Restart**. Recall removes supported tracker parts from the selected car.
  - Only saved changes can be recovered. Loading may repair damage. Manual saves are read-only. CarGarage contains private save snapshots and a recovery journal. Other save layouts use the original personal vehicle action without the collection.
- **Weapons** uses Give and equip for one selected item. These features adapt [VIctoryTrainer](https://github.com/Keel62155/VIctoryTrainer/tree/5e5115a3faba5ba71e4f95655439b69ec0fde1e2) under GPL-3.0. Allow the story scripts to finish before repeating an action.
- **Abilities / Flight** works on foot. Use the Flight toggle. The separate Double-tap A for Flight shortcut starts off each session. Enable it to toggle flight outside the menu. Single presses and holds keep their normal behavior. Flight stays upright. Steer with WASD or vary speed and direction with the left stick, and use Space or A to climb and Ctrl or B to descend. Release movement to hover. Switching Flight off starts a controlled descent. Flight speed adjusts top speed. Turn off Freeze position and No-clip before takeoff.
- **Abilities / Super strength** amplifies punches, melee combinations, and pushes into people or vehicles. Move into a target to shove it without pressing Attack. Vehicle reach follows the car's outline, including the front and rear. Choose Strong, Super or Extreme. Bleeding and vehicle damage switch independently. Injured movement and body damage simulate impacts. Individual bone fractures and exact dent shapes are unavailable through these controls.

The game can save changes through normal autosaves. Keep a separate save before editing. Freeze and undo history end when you quit.

## Build

Use Visual Studio 2022 with the C++ build tools and the ScriptHook VI source at commit `57b1946d1a72ef055766ac76f2145151ee53feb6`. Configure this directory with CMake for x64 using `-DSHVI_SOURCE=<source directory>`, build Release, and run CTest in the build directory. Pass that directory to the launcher build script as `-YaoMenuBuildDirectory` with the YAO runtime package containing bin/menu/shvi/natives.

The trainer UI and hosted adapter source are in the YAO launcher’s `tools/yao_launcher/yao-menu` directory. [ScriptHook VI source](https://github.com/modpapi/scripthook-vi/tree/57b1946d1a72ef055766ac76f2145151ee53feb6) · [Old Wolf trainer profile and notices](https://github.com/bymsec/victory-rx580/releases/tag/v0.3.5)

The YAO runtime adapter is in `larp-host.rs`. Build it with the original YAO LarpCity source, including the release’s native Navi 23 variants. Call its `start` function after binding the title and before starting its main thread. Stage the resulting executable as `bin/larp-yao-menu.exe` in the YAO runtime package and record its SHA-256 in `BUILD.txt`.


The wallet extension uses [VIctoryTrainer](https://github.com/Keel62155/VIctoryTrainer/tree/5e5115a3faba5ba71e4f95655439b69ec0fde1e2) under GPL-3.0. Place that checkout with its third-party dependencies in `tmp/yao-menu-trainer`, run `py tools/yao_launcher/yao-menu/prepare-wallet.py`, configure `tmp/yao-wallet-core` for x64 with CMake and build the `shvi_core` Release target. Copy `Release/shvi_core.dll` to the menu build's Release folder before packaging. Profile behavior follows the [ViceX temperament notes](https://git.gtahub.st/Draco/ViceX-darner/src/commit/3dca79332a07b9835484cc8e83c8915f98d74b10/docs/PORTING.md#L158).


## Car Garage credits

This local adaptation is an unofficial modified version. Based on Save Garage by NotHGM (https://github.com/NotHGM/save-garage)
See bin/car-garage/NOTICE, LICENSE and CREDITS.md. NotHGM does not maintain this adaptation.
