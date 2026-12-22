from __future__ import annotations

import json
import ctypes
import os
import queue
import subprocess
import sys
import tempfile
import threading
from pathlib import Path
import tkinter as tk
from tkinter import filedialog, messagebox, ttk
from PIL import Image, ImageEnhance, ImageOps, ImageTk
from input_settings import (CONTROL_FIELDS, GAME_BINDS, INPUT_MODES, STICK_SETTINGS, controls_values,
                            key_label, number, runtime_vk, save_controls, valid_vk)

APP_NAME = "YAO ZEN3 RDNA2 Launcher"
YAO_MODE = "YAO MODE"
RUNTIME_MODES = (YAO_MODE,)
OBJECT_DETAIL_PRESETS = {
    "Very close (0.25×)": "0.25", "Closer (0.5×)": "0.5", "Close (0.75×)": "0.75",
    "Default (1×)": "1", "Far (1.5×)": "1.5", "Very far (2×)": "2", "Very very far (4×)": "4",
}
PRELOAD_WORKER_PRESETS = {
    "Light (4 workers)": "4", "Balanced (6 workers)": "6", "Recommended (8 workers)": "8",
    "Fast (10 workers)": "10", "Faster (12 workers)": "12", "High (16 workers)": "16",
    "Very high (24 workers)": "24", "Maximum (32 workers)": "32",
}
FSR_MODES = ("off", "native", "ultra-quality", "quality", "balanced", "performance", "ultra-performance")
OUTPUT_RESOLUTIONS = ("720p", "936p", "1080p", "1440p", "3440x1440", "5120x1440", "2160p", "default")
STREAM_BUDGETS = {"Less": "3072", "Default": "3977", "More": "5120"}
GPU_BUDGETS = {"Automatic": "", **{f"{size} GB GPU": str(size * 1024 - 512)
                                   for size in (4, 6, 8, 10, 12, 16, 20, 24, 32)}}
HOTKEYS = {
    "settings": ("Settings overlay", "F10"),
    "performance": ("Performance overlay", "F9"),
    "perspective": ("First-person view", "F7"),
    "cursor": ("Mouse capture", "F6"),
    "vehicle_camera": ("Vehicle auto-center", "F8"),
    "on_foot": ("Force on-foot mouse mode", "F5"),
}
FRAME_CAPS = ("30", "40", "60", "Uncapped")
import radeon_cards
DEFAULT_GRAPHICS_PRESET = "RX 6600"
STOCK_GRAPHICS = {
    "profile": "Series S", "resolution": "1080p", "fsr": "native",
    "sharpening": "off", "object_detail": "Default (1×)",
    "frame_generation": False, "disable_motion_blur": False,
}
GRAPHICS_PRESETS = radeon_cards.presets(STOCK_GRAPHICS, OBJECT_DETAIL_PRESETS)
PROFILE_FIELDS = (
    "game_dir", "runtime_mode", "yao_menu",
    "profile", "resolution", "fps", "fullscreen", "stream_budget", "card_budget",
    "fsr", "frame_generation", "sharpening", "object_detail", "preload_threads",
    "retain_pipelines", "route_preload", "reduce_pipeline_hitches", "preload_shaders",
    "shader_compatibility", "disable_motion_blur", "third_person",
)
BG = "#0b0b0d"
PANEL = "#1b1b1f"
TEXT = "#ffffff"
MUTED = "#d0d0d4"
PINK = "#e31b23"
AMBER = "#ffffff"
SETTING_DESCRIPTIONS = {
    "Game folder": "Choose the local folder containing game_scarlett_master.exe. Open game saves opens the launcher’s save folder.",
    "Game runtime": "Choose the runtime and controls for your GPU or the custom YAO build.",
    "Yao Menu": "Enables the native Story Mode trainer in the selected runtime. Press backslash or LB + RB + D-pad Left in game.",
    "Graphics Preset": "Loads a hardware-inspired quality tier. Edits to its display and graphics controls are saved with that preset.",
    "Reset preset": "Restores the selected preset’s original graphics settings.",
    "Console profile": "Selects the Series S or Series X rendering and streaming profile. Series S is the tested starting point.",
    "Output resolution": "Sets the game’s output size. FSR render mode controls the internal resolution separately.",
    "Frame cap": "Limits frames rendered by the game. Uncapped disables the runtime’s pacing wait.",
    "Start game in fullscreen": "Starts in borderless fullscreen. Alt+Enter switches between fullscreen and windowed during play.",
    "Stream budget (MiB)": "Choose Less (3072), Default (3977), or More (5120), or type MiB. The title’s streaming limit still applies.",
    "GPU budget (MiB)": "Choose your card’s capacity or type MiB. 8 GB GPU requests 7680 MiB. Windows may apply a lower limit.",
    "FSR render mode": "Sets the internal resolution. At 1080p output, Quality renders at 720p before upscaling.",
    "Sharpening": "Adjusts FSR edge sharpening. Off leaves the saved sharpening setting in effect.",
    "Pipeline preload workers": "CPU threads that prepare graphics pipelines at startup. More can speed up loading and use more CPU and RAM.",
    "Object detail distance": "Scales the distance at which objects keep higher-detail models. 1× is standard. Higher values can reduce FPS.",
    "Keep known pipelines warm": "Keeps a list of frequently used graphics pipelines ready to reduce first-use waits.",
    "Route pipeline preload": "Prioritizes pipelines recorded on the benchmark route before gameplay.",
    "Short pipeline wait budget": "Limits time spent waiting for new pipelines. A draw can be skipped if its pipeline misses the deadline.",
    "Preload shader cache": "Builds the shader cache during startup, then exits before gameplay.",
    "AMD shader compatibility": "Uses an alternate AMD pixel-shader translation to diagnose rendering issues.",
    "Disable motion blur": "Disables the game’s motion blur for this session.",
    "Third-person camera": "Starts in third person by overriding the saved camera preference.",
    "FSR frame generation (2×)": "Adds one generated frame between rendered frames. Off by default.",
    "Settings overlay": "Opens or closes the in-game settings overlay.",
    "Performance overlay": "Cycles the small and full performance overlays and hides the overlay.",
    "First-person view": "Toggles the first-person camera in game.",
    "Mouse capture": "Captures or releases the mouse when using mouse and keyboard controls.",
    "Vehicle auto-center": "Cycles vehicle camera auto-center when the runtime’s vehicle hook is active.",
    "Force on-foot mouse mode": "Toggles the mouse’s on-foot behavior while using mouse and keyboard controls.",
    "Input mode": "Choose automatic switching, keyboard and mouse, controller, or the runtime’s saved mode.",
    "Mouse sensitivity": "Sets how quickly the camera turns with the mouse. Changes apply at the next launch.",
}


def app_root() -> Path:
    if getattr(sys, "frozen", False):
        return Path(sys.executable).resolve().parent
    return Path(__file__).resolve().parent


def asset_root() -> Path:
    if getattr(sys, "frozen", False):
        return Path(getattr(sys, "_MEIPASS", Path(sys.executable).resolve().parent))
    return Path(__file__).resolve().parent


def runtime_root() -> Path:
    override = os.environ.get("YAO_RUNTIME_ROOT")
    return Path(override).expanduser().resolve() if override else app_root()


def validate_game_dir(path: str) -> str:
    candidate = Path(path.strip().strip('"')).expanduser()
    if not candidate.is_dir():
        raise ValueError("Choose an existing folder containing the game executable.")
    if not (candidate / "game_scarlett_master.exe").is_file():
        raise ValueError("That folder does not contain game_scarlett_master.exe.")
    return str(candidate.resolve())


def budget_value(value: object, presets: dict[str, str], label: str) -> str:
    selected = str(value).strip()
    for name, budget in presets.items():
        if selected.casefold() == name.casefold():
            return budget
    if not selected:
        return ""
    if selected.isascii() and selected.isdecimal() and len(selected) <= 7 and int(selected) > 0:
        return str(int(selected))
    raise ValueError(f"{label} must be a preset or a positive whole number of MiB.")


def hotkey_arguments(settings: dict[str, object]) -> str:
    bindings = {
        action: str(settings.get(f"hotkey_{action}", default)).strip()
        for action, (_, default) in HOTKEYS.items()
    }
    owners: dict[int, str] = {}
    encoded = {}
    for action, key in bindings.items():
        label = HOTKEYS[action][0]
        vk = runtime_vk(key)
        if vk in owners:
            raise ValueError(f"{key_label(key)} is assigned to both {owners[vk]} and {label}.")
        owners[vk] = label
        encoded[action] = f"F{vk - 111}" if 112 <= vk <= 135 else f"0x{vk:02X}"
    if all(key == HOTKEYS[action][1] for action, key in encoded.items()):
        return ""
    return ",".join(f"{action}={key}" for action, key in encoded.items())


def build_launch_args(settings: dict[str, object], script_path: Path) -> list[str]:
    """Translate visible controls to the existing launch.ps1 contract."""
    args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script_path)]
    profile = str(settings.get("profile", "Series S"))
    resolution = str(settings.get("resolution", "1080p"))
    fps = str(settings.get("fps", "30"))
    stream = budget_value(settings.get("stream_budget", ""), STREAM_BUDGETS, "Stream budget")
    card = budget_value(settings.get("card_budget", "Automatic"), GPU_BUDGETS, "GPU budget")
    hotkeys = hotkey_arguments(settings)
    fsr = str(settings.get("fsr", "native"))
    runtime_mode = settings.get("runtime_mode", YAO_MODE)
    if runtime_mode != YAO_MODE:
        raise ValueError("Choose YAO MODE for these launch arguments.")
    if profile not in ("Series S", "Series X"):
        raise ValueError("Profile must be Series S or Series X.")
    if resolution not in OUTPUT_RESOLUTIONS:
        raise ValueError("Choose a supported output resolution.")
    if fps != "Uncapped" and not (fps.isascii() and fps.isdecimal() and len(fps)<=4 and 1<=int(fps)<=1000):
        raise ValueError("Enter a whole FPS cap from 1 to 1000 or choose Uncapped.")
    if fsr not in FSR_MODES:
        raise ValueError("Choose a supported FSR mode.")
    if settings.get("route_preload") and (
        not settings.get("quality_candidate") or not settings.get("retain_pipelines")
        or settings.get("preload_shaders") or settings.get("reduce_pipeline_hitches")
    ):
        raise ValueError("Route preload requires the quality profile and retained pipelines; turn off shader preload and the short wait budget.")

    if profile == "Series S":
        args.append("-SeriesS")
    args += ["-ResolutionPreset", resolution]
    if fsr == "off":
        if settings.get("frame_generation"):
            raise ValueError("Turn off frame generation to use the title renderer.")
        args.append("-TestWithoutFsr")
    else:
        args += ["-FsrMode", fsr]
    if fps == "Uncapped":
        args.append("-UncappedFrameRate")
    else:
        args += ["-BenchmarkCap", fps]
    if stream:
        args += ["-StreamBudgetOverrideMb", stream]
    if card:
        args += ["-CardBudgetMb", card]
    elif str(settings.get("card_budget", "")).strip().casefold() == "automatic":
        args.append("-UseAutomaticCardBudget")
    if hotkeys:
        args += ["-RuntimeHotkeys", hotkeys]
    for name, (label, default, low, high, flag) in STICK_SETTINGS.items():
        value = number(settings.get(name, default), label, low, high)
        if value != default:
            args += [flag, value]
    input_mode = INPUT_MODES.get(str(settings.get("input_mode", "Use runtime setting")))
    if input_mode is None:
        raise ValueError("Choose a supported input mode.")
    if input_mode:
        args += ["-InputMode", input_mode]
    if settings.get("controls_file"):
        args += ["-ControlsFile", str(settings["controls_file"])]
    for key, switch in (
        ("fullscreen", "-Fullscreen"),
        ("quality_candidate", "-QualityCandidate"),
        ("reduce_pipeline_hitches", "-ReducePipelineHitches"),
        ("preload_shaders", "-PreloadShaders"),
        ("retain_pipelines", "-RetainSlowPipelines"),
        ("route_preload", "-RoutePreload"),
        ("shader_compatibility", "-ShaderCompatibility"),
        ("disable_motion_blur", "-DisableMotionBlur"),
        ("third_person", "-ThirdPerson"),
        ("frame_generation", "-FrameGeneration"),
        ("yao_menu", "-YaoMenu"),
    ):
        if bool(settings.get(key, False)):
            args.append(switch)
    if settings.get("quality_candidate"):
        args.append("-SavedRayTracing")
    if "object_detail" in settings or settings.get("retain_pipelines"):
        detail = str(settings.get("object_detail", "1"))
        detail = OBJECT_DETAIL_PRESETS.get(detail, detail)
        if detail not in OBJECT_DETAIL_PRESETS.values():
            raise ValueError("Choose a supported object detail distance.")
        args += ["-ObjectDetailScale", detail]
    args += ["-StorageWorkers", "16"]
    sharpening = str(settings.get("sharpening", "0.4"))
    if sharpening not in ("off", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"):
        raise ValueError("Choose a supported sharpening value.")
    if sharpening != "off":
        args += ["-UpscalerSharpening", sharpening]
    threads = str(settings.get("preload_threads", "8"))
    threads = PRELOAD_WORKER_PRESETS.get(threads, threads)
    if threads and (not threads.isdecimal() or not 1 <= int(threads) <= 32):
        raise ValueError("Preload threads must be between 1 and 32.")
    if threads:
        args += ["-PreloadThreads", threads]
    return args


class Launcher(tk.Tk):
    def __init__(self) -> None:
        super().__init__()
        self.title(APP_NAME)
        self.geometry("1440x850")
        self.minsize(1260, 760)
        self.configure(bg=BG)
        self._background_source: Image.Image | None = None
        self._background_photo: ImageTk.PhotoImage | None = None
        self._background_resize_job: str | None = None
        self._background_label = tk.Label(self, bg=BG, bd=0, highlightthickness=0)
        self._background_label.place(x=0, y=0, relwidth=1, relheight=1)
        background_path = asset_root() / "assets" / "launcher_bg_v4_1920x1080.jpg"
        if background_path.is_file():
            try:
                with Image.open(background_path) as background:
                    self._background_source = background.convert("RGB")
                self.bind("<Configure>", self._queue_background_resize, add="+")
                self.after_idle(self._render_background)
            except OSError:
                self._background_source = None
        self._app_icon: tk.PhotoImage | None = None
        icon_path = runtime_root() / "icon_4_circle.png"
        if icon_path.is_file():
            try:
                self._app_icon = tk.PhotoImage(file=str(icon_path))
                self.iconphoto(True, self._app_icon)
            except tk.TclError:
                self._app_icon = None
        self.root_dir = runtime_root()
        self.bin_dir = self.root_dir / "bin"
        self.game_dir = tk.StringVar()
        self.runtime_mode = tk.StringVar(value=YAO_MODE)
        self.yao_menu = tk.BooleanVar(value=False)
        self.graphics_preset = tk.StringVar(value=DEFAULT_GRAPHICS_PRESET)
        self._active_graphics_preset = DEFAULT_GRAPHICS_PRESET
        self._graphics_overrides: dict[str, dict[str, object]] = {}
        self.profile = tk.StringVar(value=STOCK_GRAPHICS["profile"])
        self.resolution = tk.StringVar(value=STOCK_GRAPHICS["resolution"])
        self.fps = tk.StringVar(value="30")
        self.fullscreen = tk.BooleanVar(value=True)
        self.stream_budget = tk.StringVar(value="Default")
        self.card_budget = tk.StringVar(value="8 GB GPU")
        self.fsr = tk.StringVar(value=STOCK_GRAPHICS["fsr"])
        self.frame_generation = tk.BooleanVar(value=STOCK_GRAPHICS["frame_generation"])
        self.sharpening = tk.StringVar(value=STOCK_GRAPHICS["sharpening"])
        self.object_detail = tk.StringVar(value=STOCK_GRAPHICS["object_detail"])
        self.preload_threads = tk.StringVar(value="Recommended (8 workers)")
        self.retain_pipelines = tk.BooleanVar(value=True)
        self.route_preload = tk.BooleanVar(value=False)
        self.reduce_pipeline_hitches = tk.BooleanVar(value=False)
        self.preload_shaders = tk.BooleanVar(value=False)
        self.shader_compatibility = tk.BooleanVar(value=False)
        self.disable_motion_blur = tk.BooleanVar(value=STOCK_GRAPHICS["disable_motion_blur"])
        self.third_person = tk.BooleanVar(value=False)
        self.hotkeys = {action: tk.StringVar(value=key) for action, (_, key) in HOTKEYS.items()}
        self.sticks = {key: tk.StringVar(value=definition[1]) for key, definition in STICK_SETTINGS.items()}
        self.input_mode = tk.StringVar(value="Use runtime setting")
        candidates = (self.root_dir / "controls.ini", self.root_dir / "data" / "7952987A" / "controls.ini",
                      self.bin_dir / "controls.ini")
        self.controls_path = next((path for path in candidates if path.is_file()), candidates[0])
        self.preference_vars = {name: getattr(self, name) for name in PROFILE_FIELDS}
        self.preference_vars.update(self.sticks, input_mode=self.input_mode)
        self.preference_vars.update({f"hotkey_{action}": var for action, var in self.hotkeys.items()})
        self.preference_defaults = {name: variable.get() for name, variable in self.preference_vars.items()
                                    if name != "game_dir"}
        self.preferences_path = self.root_dir / "launcher-settings.json"
        self._save_job: str | None = None
        self.events: queue.Queue[tuple[str, str]] = queue.Queue()
        self.process: subprocess.Popen[str] | None = None
        if sys.platform == "win32":
            self._build_title_bar()
        self._build_ui()
        try:
            self._load_controls()
        except (OSError, UnicodeError) as error:
            self._load_controls("")
            self._append_log(f"Could not read controls: {error}")
        self.bind_all("<Button-1>", self._clear_input_focus, add="+")
        self._load_game_dir()
        self._load_preferences()
        self._sync_route_preload()
        for variable in self.preference_vars.values():
            variable.trace_add("write", self._queue_preferences_save)
        self.graphics_preset.trace_add("write", self._select_graphics_preset)
        self.protocol("WM_DELETE_WINDOW", self._close)
        if sys.platform == "win32":
            self.bind("<Map>", self._on_window_mapped, add="+")
        self.after(100, self._drain_events)
        if not (self.bin_dir / "launch.ps1").is_file():
            self._append_log("Runtime package not found. Set YAO_RUNTIME_ROOT to its folder while developing.")

    def _on_window_mapped(self, event: tk.Event) -> None:
        if event.widget is self:
            self.after_idle(self._style_title_bar)

    def _build_title_bar(self) -> None:
        self.title_bar = tk.Frame(self, bg="#000000", height=34)
        self.title_bar.pack(side="top", fill="x")
        self.title_bar.pack_propagate(False)
        title = tk.Label(self.title_bar, text=APP_NAME, fg=TEXT, bg="#000000",
                         font=("Segoe UI", 9), padx=12)
        title.pack(side="left", fill="y")
        for label, command in (("×", self._close), ("□", self._toggle_maximized), ("–", self.iconify)):
            tk.Button(self.title_bar, text=label, command=command, bg="#000000", fg=TEXT,
                      activebackground="#292929", activeforeground=TEXT, relief="flat", bd=0,
                      font=("Segoe UI", 12), width=4).pack(side="right", fill="y")
        for widget in (self.title_bar, title):
            widget.bind("<ButtonPress-1>", self._start_title_drag)
            widget.bind("<B1-Motion>", self._drag_title)
            widget.bind("<Double-Button-1>", lambda _event: self._toggle_maximized())

    def _start_title_drag(self, event: tk.Event) -> None:
        self._title_offset = event.x_root - self.winfo_x(), event.y_root - self.winfo_y()

    def _drag_title(self, event: tk.Event) -> None:
        if self.state() == "normal":
            x, y = self._title_offset
            self.geometry(f"{event.x_root - x:+d}{event.y_root - y:+d}")

    def _toggle_maximized(self) -> None:
        self.state("normal" if self.state() == "zoomed" else "zoomed")

    def _style_title_bar(self) -> None:
        import ctypes
        from ctypes import wintypes

        # Tk creates the native caption on the outer frame when the window is mapped.
        get_ancestor = ctypes.windll.user32.GetAncestor
        get_ancestor.argtypes = [wintypes.HWND, wintypes.UINT]
        get_ancestor.restype = wintypes.HWND
        frame = get_ancestor(self.winfo_id(), 2)  # GA_ROOT
        user = ctypes.windll.user32
        user.GetWindowLongW.argtypes = [wintypes.HWND, ctypes.c_int]
        user.SetWindowLongW.argtypes = [wintypes.HWND, ctypes.c_int, ctypes.c_long]
        user.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int,
                                     ctypes.c_int, ctypes.c_int, wintypes.UINT]
        style = user.GetWindowLongW(frame, -16)
        caption = 0x00C00000
        if style & caption:
            user.SetWindowLongW(frame, -16, style & ~caption)
            user.SetWindowPos(frame, None, 0, 0, 0, 0, 0x0037)  # Frame changed, no move or activation.

    def _build_ui(self) -> None:
        style = ttk.Style(self)
        style.theme_use("clam")
        style.configure("TCombobox", fieldbackground=PANEL, background=PANEL, foreground=TEXT,
                        arrowcolor=TEXT, relief="flat", padding=5)
        style.map("TCombobox", fieldbackground=[("readonly", PANEL)], background=[("readonly", PANEL)],
                  foreground=[("readonly", TEXT)], selectbackground=[("readonly", PANEL)],
                  selectforeground=[("readonly", TEXT)])
        style.configure("TEntry", fieldbackground=BG, foreground=TEXT, insertcolor=TEXT)
        style.configure("Controller.Horizontal.TScale", background=PINK, troughcolor="#38383e",
                        lightcolor=PINK, darkcolor=PINK, bordercolor=PANEL)
        style.configure("Input.TButton", background="#28282c", foreground=TEXT, padding=(8, 6))
        style.map("Input.TButton", background=[("active", "#3a3a40")])
        style.configure("Input.Treeview", fieldbackground=BG, background=BG, foreground=TEXT, rowheight=25)
        style.configure("Input.Treeview.Heading", background="#28282c", foreground=TEXT)
        style.map("Input.Treeview", background=[("selected", PINK)], foreground=[("selected", TEXT)])
        style.configure("TCheckbutton", background=PANEL, foreground=TEXT, font=("Segoe UI", 10))
        style.map("TCheckbutton", background=[("active", PANEL)], foreground=[("active", TEXT)])
        style.configure("TNotebook", background=BG, borderwidth=0)
        style.configure("TNotebook.Tab", background=PANEL, foreground=MUTED,
                        padding=(9, 9), font=("Segoe UI Semibold", 10))
        style.map("TNotebook.Tab", background=[("selected", PINK), ("active", "#343438")],
                  foreground=[("selected", TEXT), ("active", TEXT)])
        shell = tk.Frame(self, bg=BG, width=700, padx=16, pady=12)
        shell.pack(side="left", fill="y")
        shell.pack_propagate(False)
        self._make_banner(shell)

        content = tk.Frame(shell, bg=BG, padx=6, pady=5)
        content.pack(fill="both", expand=True)
        self.setting_help = tk.StringVar(value="Hover over a setting or select it with Tab for a description.")
        self.pages = ttk.Notebook(content)
        self.pages.pack(fill="both", expand=True)

        quick = tk.Frame(self.pages, bg=BG, padx=8, pady=10)
        advanced = tk.Frame(self.pages, bg=BG, padx=8, pady=10)
        key_bindings = tk.Frame(self.pages, bg=BG, padx=8, pady=10)
        controller = tk.Frame(self.pages, bg=BG, padx=8, pady=10)
        keyboard_mouse = tk.Frame(self.pages, bg=BG, padx=8, pady=10)
        self.pages.add(quick, text="Quick setup")
        self.pages.add(advanced, text="Advanced tuning")
        self.pages.add(key_bindings, text="Key Bindings")
        self.pages.add(controller, text="Controller")
        self.pages.add(keyboard_mouse, text="Keyboard and Mouse")


        game_setup = tk.Frame(quick, bg=BG)
        folder = tk.Frame(game_setup, bg=PANEL, padx=16, pady=13)
        folder.pack(fill="x", pady=(0, 10))
        tk.Label(folder, text="GAME FOLDER", bg=PANEL, fg=PINK,
                 font=("Segoe UI Semibold", 10), anchor="w").pack(fill="x")
        tk.Label(folder, text="Choose the folder containing game_scarlett_master.exe.",
                 bg=PANEL, fg=MUTED, font=("Segoe UI", 9), anchor="w").pack(fill="x", pady=(3, 9))
        row = tk.Frame(folder, bg=PANEL)
        row.pack(fill="x")
        game_entry = tk.Entry(row, textvariable=self.game_dir, bg=BG, fg=TEXT, insertbackground=TEXT,
                              relief="flat", font=("Segoe UI", 10))
        game_entry.pack(side="left", fill="x", expand=True, ipady=9, padx=(0, 10))
        self._describe_setting(game_entry, "Game folder")
        self._button(row, "Browse…", self._browse)
        self._button(row, "Set folder", self._set_folder, accent=True)

        display = tk.Frame(game_setup, bg=PANEL, padx=16, pady=13)
        display.pack(fill="x", pady=(0, 10))
        tk.Label(display, text="DISPLAY", bg=PANEL, fg=PINK,
                 font=("Segoe UI Semibold", 10), anchor="w").pack(fill="x", pady=(0, 5))
        preset_row = tk.Frame(display, bg=PANEL)
        preset_row.pack(fill="x")
        self._field(preset_row, "Graphics Preset", self.graphics_preset, tuple(GRAPHICS_PRESETS), 0, 0)
        reset_preset = ttk.Button(preset_row, text="Reset preset", command=self._reset_graphics_preset,
                                  style="Input.TButton")
        reset_preset.grid(row=0, column=1, sticky="se", padx=(4, 0), pady=5)
        self._describe_setting(reset_preset, "Reset preset")
        grid = tk.Frame(display, bg=PANEL)
        grid.pack(fill="x")
        self._field(grid, "Console profile", self.profile, ("Series S", "Series X"), 0, 0)
        self._field(grid, "Output resolution", self.resolution, OUTPUT_RESOLUTIONS, 0, 1)
        self._field(grid, "Frame cap", self.fps, FRAME_CAPS, 0, 2)
        fullscreen = ttk.Checkbutton(display, text="Start game in fullscreen", variable=self.fullscreen)
        fullscreen.pack(anchor="w", pady=(8, 0))
        self._describe_setting(fullscreen, "Start game in fullscreen")
        yao_menu = ttk.Checkbutton(display, text="Yao Menu (\\)", variable=self.yao_menu)
        yao_menu.pack(anchor="w", pady=(5, 0))
        self._describe_setting(yao_menu, "Yao Menu")

        tuning = tk.Frame(advanced, bg=PANEL, padx=16, pady=13)
        tuning.pack(fill="x", pady=(0, 10))
        tk.Label(tuning, text="STREAMING + UPSCALING", bg=PANEL, fg=PINK,
                 font=("Segoe UI Semibold", 10), anchor="w").pack(fill="x", pady=(0, 5))
        settings_grid = tk.Frame(tuning, bg=PANEL)
        settings_grid.pack(fill="x")
        self._field(settings_grid, "Stream budget (MiB)", self.stream_budget, tuple(STREAM_BUDGETS), 0, 0, editable=True)
        self._field(settings_grid, "GPU budget (MiB)", self.card_budget, tuple(GPU_BUDGETS), 0, 1, editable=True)
        self._field(settings_grid, "FSR render mode", self.fsr,
                    FSR_MODES, 0, 2)
        self._field(settings_grid, "Sharpening", self.sharpening,
                    ("off", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"), 1, 0)
        self._field(settings_grid, "Pipeline preload workers", self.preload_threads,
                    tuple(PRELOAD_WORKER_PRESETS), 1, 1)
        self._field(settings_grid, "Object detail distance", self.object_detail, tuple(OBJECT_DETAIL_PRESETS), 1, 2)

        flags = tk.Frame(advanced, bg=PANEL, padx=16, pady=13)
        flags.pack(fill="x")
        tk.Label(flags, text="RUNTIME TUNING FLAGS", bg=PANEL, fg=PINK,
                 font=("Segoe UI Semibold", 10), anchor="w").pack(fill="x", pady=(0, 6))
        checks_grid = tk.Frame(flags, bg=PANEL)
        checks_grid.pack(fill="x")
        checks = (
            ("retain_pipelines", "Keep known pipelines warm"),
            ("route_preload", "Route pipeline preload"),
            ("reduce_pipeline_hitches", "Short pipeline wait budget"),
            ("preload_shaders", "Preload shader cache"),
            ("shader_compatibility", "AMD shader compatibility"),
            ("disable_motion_blur", "Disable motion blur"),
            ("third_person", "Third-person camera"),
            ("frame_generation", "FSR frame generation (2×)"),
        )
        runtime_checks = {}
        for key, label in checks:
            checkbox = ttk.Checkbutton(checks_grid, text=label, variable=getattr(self, key))
            runtime_checks[key] = checkbox
            self._describe_setting(checkbox, label)
            if key == "route_preload":
                self.route_preload_control = checkbox
        for setting in (self.retain_pipelines, self.preload_shaders, self.reduce_pipeline_hitches):
            setting.trace_add("write", self._sync_route_preload)
        self._sync_route_preload()
        checks_grid.grid_columnconfigure(0, weight=1)
        checks_grid.grid_columnconfigure(1, weight=1)

        key_panel = tk.Frame(key_bindings, bg=PANEL, padx=16, pady=13)
        key_panel.pack(fill="x")
        tk.Label(key_panel, text="Changes apply the next time you launch the game.",
                 bg=PANEL, fg=MUTED, font=("Segoe UI", 9), anchor="w").pack(fill="x", pady=(0, 6))
        key_grid = tk.Frame(key_panel, bg=PANEL)
        key_grid.pack(fill="x")
        for index, (action, (label, _)) in enumerate(HOTKEYS.items()):
            cell = tk.Frame(key_grid, bg=PANEL, padx=3, pady=5)
            cell.grid(row=index // 2, column=index % 2, sticky="ew", padx=(0, 12))
            key_grid.grid_columnconfigure(index % 2, weight=1)
            tk.Label(cell, text=label, bg=PANEL, fg=TEXT).pack(anchor="w")
            value = self.hotkeys[action]
            display_key = tk.StringVar()
            value.trace_add("write", lambda *_args, v=value, d=display_key: d.set(key_label(v.get())))
            display_key.set(key_label(value.get()))
            button = ttk.Button(cell, textvariable=display_key, style="Input.TButton",
                                command=lambda a=action: self._capture_key(lambda vk: self._set_hotkey(a, vk)))
            button.pack(fill="x", pady=(3, 0))
            self._describe_setting(button, label)
        reset_row = tk.Frame(key_panel, bg=PANEL)
        reset_row.pack(fill="x", pady=(8, 0))
        self._button(reset_row, "Reset key bindings", self._reset_hotkeys)
        self._build_input_pages(controller, keyboard_mouse)

        tk.Label(content, textvariable=self.setting_help, bg=PANEL, fg=MUTED,
                 font=("Segoe UI", 9), anchor="w", justify="left", wraplength=615,
                 height=2, padx=12, pady=4).pack(fill="x", pady=(4, 0))

        actions = tk.Frame(content, bg=BG)
        actions.pack(fill="x", pady=(11, 6))
        launch_button = self._button(actions, "Launch Game", self._launch, accent=True, large=True)
        self._button(actions, "Stop", self._stop)
        self._button(actions, "Open game saves", self._open_saves)
        self._button(actions, "Open logs", self._open_logs)
        self._button(actions, "Reset Settings", self._reset_settings)
        self.status = tk.StringVar(value="Ready  •  Select your game folder, then launch")
        tk.Label(content, textvariable=self.status, bg=BG, fg=TEXT,
                 font=("Segoe UI Semibold", 10), anchor="w").pack(fill="x", pady=(1, 5))
        logpanel = tk.Frame(content, bg=PANEL, padx=13, pady=9)
        logpanel.pack(fill="both", expand=True)
        tk.Label(logpanel, text="SESSION OUTPUT", bg=PANEL, fg=PINK,
                 font=("Segoe UI Semibold", 9), anchor="w").pack(fill="x", pady=(0, 5))
        self.log = tk.Text(logpanel, height=5, bg="#101012", fg=TEXT, insertbackground=TEXT,
                           relief="flat", font=("Consolas", 9), wrap="word", state="disabled")
        self.log.pack(fill="both", expand=True)
        tk.Label(content, text="Community runtime build  •  Performance varies  •  Game files are not included",
                 bg=BG, fg=MUTED, font=("Segoe UI", 8)).pack(anchor="w", pady=(7, 0))

        game_setup.pack(fill="x")
        for index, checkbox in enumerate(runtime_checks.values()):
            checkbox.grid(row=index // 2, column=index % 2, sticky="w", padx=(2, 18), pady=5)

    def _sync_route_preload(self, *_: str) -> None:
        available = (self.retain_pipelines.get() and not self.preload_shaders.get()
                     and not self.reduce_pipeline_hitches.get())
        self.route_preload_control.state(("!disabled",) if available else ("disabled",))
        if not available:
            self.route_preload.set(False)

    def _clear_input_focus(self, event: tk.Event) -> None:
        if event.widget.winfo_class() in ("Entry", "TEntry", "TCombobox", "TScale"):
            return
        self.after_idle(self.focus_set)

    def _queue_background_resize(self, event: tk.Event) -> None:
        if event.widget is not self or self._background_source is None:
            return
        if self._background_resize_job is not None:
            self.after_cancel(self._background_resize_job)
        self._background_resize_job = self.after(120, self._render_background)

    def _render_background(self) -> None:
        self._background_resize_job = None
        if self._background_source is None:
            return
        width, height = max(1, self.winfo_width()), max(1, self.winfo_height())
        image = ImageOps.fit(self._background_source, (width, height), method=Image.Resampling.LANCZOS)
        offset = min(width, max(1, round(width * 0.05)))
        shifted = Image.new("RGB", (width, height), BG)
        shifted.paste(image, (offset, 0))
        image = ImageEnhance.Brightness(shifted).enhance(0.55)
        self._background_photo = ImageTk.PhotoImage(image)
        self._background_label.configure(image=self._background_photo)
        self._background_label.lower()

    def _make_banner(self, parent: tk.Widget) -> None:
        header = tk.Frame(parent, bg=BG)
        header.pack(fill="x", pady=(8, 5))
        tk.Label(header, text=APP_NAME, bg=BG, fg=TEXT,
                 font=("Segoe UI Semibold", 22), anchor="w").pack(fill="x")
        tk.Label(header, text="ZEN 3  /  RDNA 2  •  PERFORMANCE CONTROL", bg=BG, fg=PINK,
                 font=("Segoe UI", 10, "bold"), anchor="w").pack(fill="x", pady=(3, 0))
        tk.Frame(header, bg=PINK, height=2).pack(fill="x", pady=(9, 0))

    def _panel(self, parent: tk.Widget, title: str) -> tk.Frame:
        outer = tk.Frame(parent, bg=PANEL, padx=1, pady=1)
        outer.pack(fill="x", pady=5)
        tk.Label(outer, text=title, bg=PANEL, fg=PINK, font=("Segoe UI Semibold", 9),
                 anchor="w").pack(fill="x", padx=14, pady=(10, 5))
        return outer

    def _describe_setting(self, widget: tk.Widget, label: str) -> None:
        description = SETTING_DESCRIPTIONS[label]

        def show(_event: tk.Event) -> None:
            self.setting_help.set(description)

        widget.bind("<Enter>", show, add="+")
        widget.bind("<FocusIn>", show, add="+")

    def _field(self, parent: tk.Widget, label: str, variable: tk.StringVar,
               values: tuple[str, ...], row: int, column: int, *, editable: bool = False) -> None:
        frame = tk.Frame(parent, bg=PANEL)
        frame.grid(row=row, column=column, sticky="ew", padx=4, pady=5)
        tk.Label(frame, text=label, bg=PANEL, fg=MUTED, font=("Segoe UI", 8)).pack(anchor="w", pady=(0, 3))
        control = ttk.Combobox(frame, textvariable=variable, values=values,
                               state="normal" if editable else "readonly", width=21)
        control.pack(fill="x")
        self._describe_setting(control, label)
        parent.grid_columnconfigure(column, weight=1)

    def _button(self, parent: tk.Widget, title: str, command, accent: bool = False,
                large: bool = False) -> tk.Button:
        bg, fg = (PINK, TEXT) if accent else (PANEL, TEXT)
        button = tk.Button(parent, text=title, command=command, bg=bg, fg=fg, activebackground=AMBER,
                           activeforeground=BG, relief="flat", padx=14 if not large else 19,
                           pady=9 if not large else 12, font=("Segoe UI Semibold", 9), cursor="hand2")
        button.pack(side="left", padx=(0, 8))
        return button

    def _load_game_dir(self) -> None:
        path = self.root_dir / "game-dir.txt"
        if path.is_file():
            lines = path.read_text(encoding="utf-8-sig").splitlines()
            if lines:
                self.game_dir.set(lines[0].strip())

    def _load_preferences(self) -> None:
        try:
            saved = json.loads(self.preferences_path.read_text(encoding="utf-8"))
            if not isinstance(saved, dict):
                raise ValueError("Expected a settings object.")
        except FileNotFoundError:
            return
        except (OSError, ValueError) as error:
            self._append_log(f"Could not read launcher settings: {error}")
            return
        selected = saved.get("graphics_preset")
        known_preset = isinstance(selected, str) and selected in GRAPHICS_PRESETS
        mode = saved.get("runtime_mode", YAO_MODE)
        self.runtime_mode.set(mode if mode in RUNTIME_MODES else YAO_MODE)
        for name, variable in self.preference_vars.items():
            if name == "runtime_mode" or (known_preset and name in STOCK_GRAPHICS):
                continue
            value = saved.get(name)
            if type(value) is type(variable.get()):
                if name in ("object_detail", "preload_threads"):
                    presets = OBJECT_DETAIL_PRESETS if name == "object_detail" else PRELOAD_WORKER_PRESETS
                    value = next((label for label, number in presets.items() if value == number), value)
                variable.set(value)
        if known_preset:
            overrides = saved.get("graphics_presets")
            if isinstance(overrides, dict):
                self._graphics_overrides = {
                    preset: {key: value for key, value in values.items()
                             if key in STOCK_GRAPHICS and type(value) is type(STOCK_GRAPHICS[key])}
                    for preset, values in overrides.items() if preset in GRAPHICS_PRESETS and isinstance(values, dict)
                }
            self._active_graphics_preset = selected
            self.graphics_preset.set(selected)
            self._apply_graphics_preset()
        elif any(self.preference_vars[name].get() != value for name, value in STOCK_GRAPHICS.items()):
            self._active_graphics_preset = DEFAULT_GRAPHICS_PRESET
            self.graphics_preset.set(DEFAULT_GRAPHICS_PRESET)
            self._remember_graphics_preset()

    def _remember_graphics_preset(self) -> None:
        preset = self._active_graphics_preset
        values = {name: self.preference_vars[name].get() for name in STOCK_GRAPHICS}
        overrides = {name: value for name, value in values.items() if value != GRAPHICS_PRESETS[preset][name]}
        if overrides:
            self._graphics_overrides[preset] = overrides
        else:
            self._graphics_overrides.pop(preset, None)

    def _apply_graphics_preset(self) -> None:
        preset = self._active_graphics_preset
        settings = GRAPHICS_PRESETS[preset] | self._graphics_overrides.get(preset, {})
        for name, value in settings.items():
            self.preference_vars[name].set(value)

    def _select_graphics_preset(self, *_args) -> None:
        selected = self.graphics_preset.get()
        if selected not in GRAPHICS_PRESETS or selected == self._active_graphics_preset:
            return
        self._remember_graphics_preset()
        self._active_graphics_preset = selected
        self._apply_graphics_preset()

    def _reset_graphics_preset(self) -> None:
        self._graphics_overrides.pop(self._active_graphics_preset, None)
        self._apply_graphics_preset()

    def _queue_preferences_save(self, *_args) -> None:
        if self._save_job is not None:
            self.after_cancel(self._save_job)
        self._save_job = self.after(300, self._save_preferences)

    def _save_preferences(self) -> None:
        self._save_job = None
        temporary = None
        try:
            self._remember_graphics_preset()
            settings = {name: variable.get() for name, variable in self.preference_vars.items()}
            settings.update(graphics_preset=self._active_graphics_preset, graphics_presets=self._graphics_overrides)
            with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=self.root_dir,
                                             prefix=".launcher-settings-", delete=False) as file:
                temporary = Path(file.name)
                json.dump(settings, file, indent=2, ensure_ascii=False)
                file.write("\n")
            os.replace(temporary, self.preferences_path)
            temporary = None
        except OSError as error:
            self._append_log(f"Could not save launcher settings: {error}")
        finally:
            if temporary is not None:
                try:
                    temporary.unlink(missing_ok=True)
                except OSError:
                    pass

    def _close(self) -> None:
        if self._save_job is not None:
            self.after_cancel(self._save_job)
            self._save_preferences()
        for job in self.tk.call("after", "info"):
            self.after_cancel(job)
        self.destroy()

    def _build_input_pages(self, controller: tk.Frame, keyboard_mouse: tk.Frame) -> None:
        pad = tk.Frame(controller, bg=PANEL, padx=16, pady=13)
        pad.pack(fill="x")
        def move_slider(event: tk.Event, step: float) -> str:
            slider = event.widget
            slider.set(slider.get() + step)
            return "break"

        for index, (name, (label, _, low, high, _)) in enumerate(STICK_SETTINGS.items()):
            row, col = divmod(index, 2)
            field = tk.Frame(pad, bg=PANEL, padx=5, pady=6)
            field.grid(row=row, column=col, sticky="ew")
            pad.grid_columnconfigure(col, weight=1, uniform="stick")
            header = tk.Frame(field, bg=PANEL)
            header.pack(fill="x")
            value = self.sticks[name]
            tk.Label(header, text=label, bg=PANEL, fg=TEXT).pack(side="left")
            tk.Label(header, textvariable=value, width=8, anchor="e", bg=PANEL, fg=TEXT).pack(side="right")
            step = 0.5 if name.endswith("_deadzone") else 0.05
            slider = ttk.Scale(
                field, from_=low, to=high, variable=value, orient="horizontal", takefocus=True,
                style="Controller.Horizontal.TScale",
                command=lambda raw, value=value, step=step: value.set(format(round(float(raw) / step) * step, ".8g")),
            )
            slider.pack(fill="x", pady=(5, 0))
            for key, direction in (("Left", -1), ("Down", -1), ("Right", 1), ("Up", 1)):
                slider.bind(f"<{key}>", lambda event, delta=step * direction: move_slider(event, delta))
        tk.Label(pad, text="0% adds no dead zone. Negative values boost small stick inputs.",
                 bg=PANEL, fg=MUTED).grid(row=2, columnspan=2, sticky="w", padx=5, pady=(8, 3))

        options = tk.Frame(keyboard_mouse, bg=PANEL, padx=12, pady=8)
        options.pack(fill="x")
        self.mouse_sensitivity = tk.StringVar(value="1")
        self._field(options, "Input mode", self.input_mode, tuple(INPUT_MODES), 0, 0)
        self._field(options, "Mouse sensitivity", self.mouse_sensitivity,
                    ("0.5", "0.75", "1", "1.25", "1.5", "2", "3"), 0, 1, editable=True)

        bindings = tk.Frame(keyboard_mouse, bg=PANEL, padx=12, pady=8)
        bindings.pack(fill="both", expand=True, pady=(8, 0))
        self.game_binds = ttk.Treeview(bindings, columns=("action", "binding"), show="headings", height=7,
                                       selectmode="browse", style="Input.Treeview")
        self.game_binds.heading("action", text="Action")
        self.game_binds.heading("binding", text="Binding")
        self.game_binds.column("action", width=225)
        self.game_binds.column("binding", width=190)
        scroll = ttk.Scrollbar(bindings, command=self.game_binds.yview)
        self.game_binds.configure(yscrollcommand=scroll.set)
        actions = tk.Frame(bindings, bg=PANEL)
        actions.pack(side="bottom", fill="x", pady=(7, 0))
        self._button(actions, "Change binding", self._capture_game_binding)
        self._button(actions, "Unbind", lambda: self._update_game_binding("none"))
        self._button(actions, "Save controls", self._save_controls_page)
        scroll.pack(side="right", fill="y")
        self.game_binds.pack(side="left", fill="both", expand=True)
        self.game_binds.bind("<Double-1>", lambda _: self._capture_game_binding())
        self.game_binds.bind("<Return>", lambda _: self._capture_game_binding())

    def _load_controls(self, text: str | None = None) -> None:
        if text is None:
            text = self.controls_path.read_text(encoding="utf-8-sig") if self.controls_path.is_file() else ""
        self._control_defaults = controls_values(text)
        self._control_values = dict(self._control_defaults)
        self.mouse_sensitivity.set(self._control_values["sensitivity"])
        self.game_binds.delete(*self.game_binds.get_children())
        for key, (label, *_) in GAME_BINDS.items():
            values = ", ".join(key_label(value.strip()) for value in self._control_values[key].split(","))
            self.game_binds.insert("", "end", iid=key, values=(label, values))

    def _write_controls(self) -> None:
        sensitivity = self.mouse_sensitivity.get().strip()
        self._control_values["sensitivity"] = sensitivity
        changed = {key: value for key, value in self._control_values.items() if value != self._control_defaults[key]}
        save_controls(self.controls_path, changed)
        if changed:
            self._load_controls()

    def _save_controls_page(self) -> None:
        try:
            self._write_controls()
        except (OSError, ValueError) as error:
            messagebox.showerror("Keyboard and Mouse", str(error), parent=self)
        else:
            self.status.set("Controls saved for the next launch")

    def _capture_game_binding(self) -> None:
        if self.game_binds.selection():
            self._capture_key(lambda vk: self._update_game_binding(f"0x{vk:02X}"))

    def _update_game_binding(self, value: str) -> None:
        selected = self.game_binds.selection()
        if selected:
            key = selected[0]
            self._control_values[key] = value
            self.game_binds.set(key, "binding", key_label(value))

    def _set_hotkey(self, action: str, vk: int) -> None:
        candidate = {f"hotkey_{name}": variable.get() for name, variable in self.hotkeys.items()}
        candidate[f"hotkey_{action}"] = f"0x{vk:02X}"
        try:
            hotkey_arguments(candidate)
        except ValueError as error:
            messagebox.showerror("Key Bindings", str(error), parent=self)
        else:
            self.hotkeys[action].set(candidate[f"hotkey_{action}"])

    def _capture_key(self, changed) -> None:
        dialog = tk.Toplevel(self)
        dialog.title("Choose a binding")
        dialog.transient(self)
        dialog.configure(bg=PANEL, padx=18, pady=16)
        dialog.resizable(False, False)
        label = tk.Label(dialog, text="Press a key or click a mouse button here.", bg=PANEL, fg=TEXT,
                         padx=15, pady=22)
        label.pack(fill="x")
        ttk.Button(dialog, text="Cancel", command=dialog.destroy).pack(pady=(6, 0))

        def capture(vk: int) -> str:
            if valid_vk(vk):
                dialog.destroy()
                changed(vk)
            return "break"

        modifiers = {"Shift_L": 160, "Shift_R": 161, "Control_L": 162, "Control_R": 163,
                     "Alt_L": 164, "Alt_R": 165}
        dialog.bind("<KeyPress>", lambda event: capture(modifiers.get(event.keysym, event.keycode)))
        for button, vk in ((1, 1), (2, 4), (3, 2)):
            label.bind(f"<ButtonPress-{button}>", lambda _event, code=vk: capture(code))
        if sys.platform == "win32":
            key_state = ctypes.windll.user32.GetAsyncKeyState
            previous = {vk: bool(key_state(vk) & 0x8000) for vk in (5, 6)}

            def side_buttons() -> None:
                if not dialog.winfo_exists():
                    return
                for vk in previous:
                    down = bool(key_state(vk) & 0x8000)
                    if down and not previous[vk] and dialog.focus_get() is dialog:
                        capture(vk)
                        return
                    previous[vk] = down
                self.after(16, side_buttons)

            self.after(16, side_buttons)
        dialog.grab_set()
        dialog.focus_set()

    def _reset_hotkeys(self) -> None:
        for action, (_, default) in HOTKEYS.items():
            self.hotkeys[action].set(default)

    def _reset_settings(self) -> None:
        self._graphics_overrides.clear()
        self._active_graphics_preset = DEFAULT_GRAPHICS_PRESET
        self.graphics_preset.set(DEFAULT_GRAPHICS_PRESET)
        for name, value in self.preference_defaults.items():
            self.preference_vars[name].set(value)
        self.status.set("Launcher defaults restored")

    def _browse(self) -> None:
        folder = filedialog.askdirectory(title="Choose the game folder")
        if folder:
            self.game_dir.set(folder)

    def _set_folder(self) -> None:
        try:
            game_dir = validate_game_dir(self.game_dir.get())
            output = self._configure_game_dir(game_dir)
            self.status.set("Game folder configured")
            self._append_log(output or f"Game folder set: {game_dir}")
        except (ValueError, OSError, RuntimeError) as error:
            messagebox.showerror("Game folder", str(error), parent=self)

    def _configure_game_dir(self, game_dir: str) -> str:
        script = self.bin_dir / "configure.ps1"
        if not script.is_file():
            raise FileNotFoundError(f"Runtime setup script missing: {script}")
        command = ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script), "-GameDir", game_dir]
        result = subprocess.run(command, cwd=self.root_dir, capture_output=True, text=True,
                                encoding="utf-8", errors="replace", creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        if result.returncode:
            raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "Folder setup failed.")
        return result.stdout.strip()

    def _settings(self) -> dict[str, object]:
        return {"quality_candidate": True, **{name: variable.get() for name, variable in self.preference_vars.items()},
                "controls_file": self.controls_path if self.controls_path.is_file() else ""}

    def _launch(self) -> None:
        if self.process and self.process.poll() is None:
            messagebox.showinfo(APP_NAME, "The runtime is already running.", parent=self)
            return
        try:
            game_dir = validate_game_dir(self.game_dir.get())
            config = self.root_dir / "game-dir.txt"
            saved_lines = config.read_text(encoding="utf-8-sig").splitlines() if config.is_file() else []
            saved_dir = saved_lines[0].strip() if saved_lines else ""
            if not saved_dir or os.path.normcase(os.path.abspath(saved_dir)) != os.path.normcase(game_dir):
                self._append_log(self._configure_game_dir(game_dir))
            script = self.bin_dir / "launch.ps1"
            if not script.is_file():
                raise FileNotFoundError(f"Runtime launch script missing: {script}")
            self._write_controls()
            args = build_launch_args(self._settings(), script)
        except (ValueError, OSError, RuntimeError) as error:
            messagebox.showerror("Cannot launch", str(error), parent=self)
            return
        self.status.set("Starting runtime…")
        self._append_log(f"\n> powershell.exe {' '.join(args)}")
        try:
            self.process = subprocess.Popen(
                ["powershell.exe", *args], cwd=self.root_dir, stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace", bufsize=1,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        except OSError as error:
            self.status.set("Launch failed")
            messagebox.showerror("Launch failed", str(error), parent=self)
            return
        self.status.set("Runtime is running • first startup may compile pipelines")
        threading.Thread(target=self._read_output, args=(self.process,), daemon=True).start()

    def _read_output(self, process: subprocess.Popen[str]) -> None:
        assert process.stdout is not None
        for line in process.stdout:
            self.events.put(("line", line.rstrip()))
        process.wait()
        self.events.put(("exit", str(process.returncode)))

    def _drain_events(self) -> None:
        try:
            while True:
                kind, value = self.events.get_nowait()
                if kind == "line":
                    self._append_log(value)
                else:
                    self.status.set(f"Runtime finished • exit code {value}")
        except queue.Empty:
            pass
        self.after(100, self._drain_events)

    def _stop(self) -> None:
        if not self.process or self.process.poll() is not None:
            self.status.set("No active runtime")
            return
        subprocess.run(["taskkill.exe", "/PID", str(self.process.pid), "/T", "/F"], capture_output=True,
                       creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        self.status.set("Stop requested")
        self._append_log("Stop requested for the runtime process tree.")

    def _open_logs(self) -> None:
        root = self.root_dir
        self._open_folder(root / "logs", "Log folder")

    def _open_saves(self) -> None:
        data = self.root_dir / "data"
        self._open_folder(data / "7952987A" / "saves", "Game saves")

    def _open_folder(self, folder: Path, title: str) -> None:
        try:
            folder.mkdir(parents=True, exist_ok=True)
            if hasattr(os, "startfile"):
                os.startfile(str(folder))  # type: ignore[attr-defined]
            else:
                messagebox.showinfo(title, str(folder), parent=self)
        except OSError as error:
            messagebox.showerror(title, f"Could not open {folder}\n{error}", parent=self)

    def _append_log(self, line: str) -> None:
        self.log.configure(state="normal")
        self.log.insert("end", line + "\n")
        self.log.see("end")
        self.log.configure(state="disabled")


if __name__ == "__main__":
    Launcher().mainloop()
