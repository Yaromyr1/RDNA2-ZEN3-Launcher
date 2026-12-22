"""YAO guided launcher integration. Reuse the shipping launch argument and input backends."""
from __future__ import annotations

import collections
import copy
import ctypes
from ctypes import wintypes
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess as sp
import sys
import tempfile
import threading
import time

import psutil
import native
import cpu_mode
import polaris
import polaris_cards
import vendor_prerequisites
import mod_library
import cache_status

if not getattr(sys, "frozen", False):
    sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/yao_launcher"))
import launcher as legacy
import radeon_cards
import input_settings as keys

FG_MODES = ("off", "2x", "adaptive30", "squeeze")
HAIR = "hair_gpu_memory_budget"
HAIR_LINE = re.compile(rb"(?im)^([ \t]*hair_gpu_memory_budget[ \t]*=[ \t]*)([a-z]+)\b")
STOCK_GRAPHICS = dict(legacy.STOCK_GRAPHICS, frame_generation="off", sharpening="0.6")
GRAPHICS_PRESETS = {k:dict(v, frame_generation="off") for k,v in legacy.GRAPHICS_PRESETS.items()}

DIRECT_FSR = frozenset(legacy.FSR_MODES) - {"off"}
QUALITY_PRESET = "RX 6600"


def normal_cap(value):
    return value=="Uncapped" or bool(re.fullmatch(r"[1-9][0-9]{0,3}",value) and int(value)<=1000)

def fg_mode(value):
    if value is True:
        return "2x"
    return value if value in FG_MODES else "off"

UNIVERSAL = "YAO Universal"
UNIVERSAL_EXE = "yao-launcher-Runtime80.exe"
DENSITY_PERCENTAGES = tuple(str(n) for n in range(100,-1,-1))
DENSITY_FIELDS = ("traffic_density","npc_density","pol_traffic_density","pol_npc_density")
DENSITY_ENV = ("YAO_TRAFFIC_DENSITY","YAO_NPC_DENSITY","YAO_HALF_TRAFFIC")
DEFAULTS = dict(hair_gpu_memory_budget="medium",
    game_dir="", runtime_mode=legacy.YAO_MODE, yao_menu=False, half_traffic=False, buffer_lookup=False, phone_systems=False, amd_antilag=False,
    traffic_density="100",npc_density="100",
    pol_traffic_density="50",pol_npc_density="50",
    yao_engine=UNIVERSAL, early_texture_placement=False, gpu_profiler=False, gpu_recovery=False, recovery_auto=False, recovery_key="F11", long_session_memory=False, adaptive_texture_cache=True, texture_cache_reserve="Auto",
    graphics_preset="", graphics_presets={},
    **STOCK_GRAPHICS, fps="30", adaptive_fps="30", squeeze_floor="balanced", fullscreen=True, stream_budget="Default",
    card_budget="8 GB GPU", preload_threads="Recommended (8 workers)",
    retain_pipelines=True, route_preload=False, reduce_pipeline_hitches=False,
    preload_shaders=False, shader_compatibility=False, third_person=False,
    **{k: v[1] for k, v in keys.STICK_SETTINGS.items()},
    input_mode="Use runtime setting", **{"hotkey_"+k:v[1] for k,v in legacy.HOTKEYS.items()},
    texture="Full", lower_cpu=False, direct_graphics=False, pipeline_path="", shader_path="", controls=keys.controls_values(""))
EXTRAS = ("adaptive_fps","squeeze_floor","half_traffic",*DENSITY_FIELDS,"buffer_lookup","gpu_recovery","recovery_auto","recovery_key","gpu_profiler", "long_session_memory", "yao_engine", "early_texture_placement", "adaptive_texture_cache", "texture_cache_reserve", "amd_antilag", "phone_systems", "texture", "lower_cpu", "direct_graphics", "pipeline_path", "shader_path")
# A reset targets the recommended playback settings only. Keep identity,
# input, cache locations and other named presets independent.
RECOMMENDED = dict(GRAPHICS_PRESETS[QUALITY_PRESET], graphics_preset=QUALITY_PRESET,
    runtime_mode=legacy.YAO_MODE, yao_menu=True, half_traffic=True, traffic_density="50", npc_density="100", buffer_lookup=True,
    amd_antilag=True, yao_engine="YAO RX 6600 Optimized (experimental)",
    early_texture_placement=True, gpu_profiler=False, gpu_recovery=False, recovery_auto=False,
    long_session_memory=False, adaptive_texture_cache=True, texture_cache_reserve="Auto",
    fps="30", adaptive_fps="30", squeeze_floor="balanced", fullscreen=True, stream_budget="Default", card_budget="8 GB GPU",
    preload_threads="Recommended (8 workers)", retain_pipelines=True,
    route_preload=False, reduce_pipeline_hitches=False, preload_shaders=False, shader_compatibility=False,
    texture="One level down", lower_cpu=False, direct_graphics=True, hair_gpu_memory_budget="medium")

def playback_defaults(optimized, card):
    if optimized and card == QUALITY_PRESET:
        return dict(RECOMMENDED)
    patch = {k: ("Automatic" if k=="card_budget" else DEFAULTS[k]) for k in RECOMMENDED}
    if card in GRAPHICS_PRESETS:
        patch.update(GRAPHICS_PRESETS[card], graphics_preset=card)
    return patch

def recommended_patch(settings, profile, optimized, card):
    patch = playback_defaults(optimized, card)
    if HAIR not in profile:
        patch.pop(HAIR)
    patch.update({k: DEFAULTS[k] for k in ADVANCED if k in profile})
    patch["graphics_presets"] = {k:v for k,v in settings["graphics_presets"].items() if k!=patch["graphics_preset"]}
    return patch

def recovery_key(value):
    vk = keys.runtime_vk(value)
    if vk < 7:
        raise ValueError("Choose a keyboard key for recovery.")
    return f"F{vk-111}" if 112 <= vk <= 135 else f"0x{vk:02X}"

CHOICES = dict(yao_engine=(UNIVERSAL,"YAO RX 6600 Optimized (experimental)"),
    texture_cache_reserve=("Auto","192 MiB","256 MiB","320 MiB"), frame_generation=FG_MODES, squeeze_floor=("quality","balanced","max"), squeeze_assistance=("off","adaptive","2x"), hair_gpu_memory_budget=("default","low","medium","high","ultra"),
               runtime_mode=legacy.RUNTIME_MODES, profile=("Series S","Series X"),
               graphics_preset=list(GRAPHICS_PRESETS), resolution=legacy.OUTPUT_RESOLUTIONS,
               fps=legacy.FRAME_CAPS, fsr=legacy.FSR_MODES,
               object_detail=list(legacy.OBJECT_DETAIL_PRESETS), preload_threads=list(legacy.PRELOAD_WORKER_PRESETS),
               stream_budget=list(legacy.STREAM_BUDGETS), card_budget=list(legacy.GPU_BUDGETS),
               sharpening=["off", *[f"0.{i}" for i in range(1,10)], "1"],
               input_mode=list(keys.INPUT_MODES), texture=["Full","One level down","Two levels down"])
CHOICES.update(dict.fromkeys(DENSITY_FIELDS,DENSITY_PERCENTAGES))
QUALITY_LEVELS = ("default", "low", "medium", "high", "ultra")
ADVANCED = {
    "shadow_soft_shadows": QUALITY_LEVELS,
    "directional_shadow_quality": QUALITY_LEVELS,
    "mirror_quality": QUALITY_LEVELS,
    "lighting_quality": QUALITY_LEVELS,
    "water_lighting_quality": QUALITY_LEVELS,
    "particle_quality": QUALITY_LEVELS,
    "decal_quality": QUALITY_LEVELS,
    "subsurface_scatter_quality": QUALITY_LEVELS,
    "ssro_sample_count": ("default", "1", "2", "4", "8"),
    "grass_lod": ("default", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"),
    "small_cull_threshold": ("default", "0", "0.5", "1", "2", "4"),
}
DEFAULTS.update(dict.fromkeys(ADVANCED, "default"))
CHOICES.update(ADVANCED)
DEFAULTS.update(polaris.DEFAULTS)
CHOICES.update(polaris.CHOICES)
EXTRAS += tuple(polaris.DEFAULTS) + ("hybrid_graphics", "fg_blur", "squeeze_assistance", "squeeze_all", "squeeze_factor", "squeeze_lower_scale", "squeeze_population")
DEFAULTS["fg_blur"] = True
DEFAULTS["squeeze_assistance"] = "adaptive"
DEFAULTS["squeeze_lower_scale"] = False
DEFAULTS["squeeze_all"] = False
DEFAULTS["squeeze_population"] = False
DEFAULTS["squeeze_factor"] = "120"
CHOICES["squeeze_factor"] = tuple(str(n) for n in range(105, 136, 5))
DEFAULTS["hybrid_graphics"] = False
PROFILE_LINES = {HAIR: HAIR_LINE, **{
    key: re.compile(rb"(?im)^([ \t]*" + key.encode() + rb"[ \t]*=[ \t]*)([^ \t\r\n;#]+)(?=[ \t]*(?:[;#]|\r?$))")
    for key in ADVANCED
}}


def profile_values(data):
    values = {}
    for key, pattern in PROFILE_LINES.items():
        matches = pattern.findall(data)
        if len(matches) == 1:
            value = matches[0][1].decode("ascii", "replace").lower()
            if value in CHOICES[key]:
                values[key] = value
    return values


CACHE_NAME = "cache-v1.3.0-amd"
SCRIPT_CACHE = "$env:LARP_CACHE_DIR = Join-Path $here '" + CACHE_NAME + "'"
POWERSHELL = Path(os.environ["SystemRoot"])/"System32/WindowsPowerShell/v1.0/powershell.exe"


UPDATE_LINK = re.compile(
    r"https://github\.com/([A-Za-z0-9][A-Za-z0-9-]{0,38})/"
    r"([A-Za-z0-9_.-]{1,100})(/releases(?:/latest)?)?/?"
)


def update_url(raw):
    error = "Enter an HTTPS GitHub repository, Releases, or Latest release URL."
    if not isinstance(raw, str) or len(raw) > 240 or any(ord(c) < 32 or ord(c) == 127 for c in raw):
        raise ValueError(error)
    if not raw.strip():
        return ""
    match = UPDATE_LINK.fullmatch(raw.strip())
    if not match or match[2] in {".", ".."} or match[2].lower().endswith(".git"):
        raise ValueError(error)
    owner, repo, suffix = match.groups()
    return f"https://github.com/{owner}/{repo}{suffix or '/releases'}"


def file_text(path):
    try:
        return path.read_text(encoding="utf-8-sig")
    except FileNotFoundError:
        return ""


def profile_files_absent(*paths):
    # Existing empty objects, links and unreadable locations are not new profiles.
    for path in paths:
        try:
            path.lstat()
        except FileNotFoundError:
            continue
        except OSError:
            return False
        return False
    return True


def read_json(path):
    if not path.exists():
        return {}
    try:
        data = json.loads(file_text(path))
        if not isinstance(data, dict):
            raise ValueError()
        return data
    except ValueError:
        raise ValueError(f"Unable to read {path.name}. Original file preserved.") from None


def atomic_bytes(path, data):
    tmp = None
    try:
        with tempfile.NamedTemporaryFile(dir=path.parent,prefix=".yao-",delete=False) as out:
            tmp = Path(out.name)
            out.write(data)
        os.replace(tmp, path)
    finally:
        if tmp:
            tmp.unlink(missing_ok=True)


def encode(data):
    return (json.dumps(data, ensure_ascii=False, indent=2)+"\n").encode()


def local(path, label):
    if not isinstance(path, str) or any(ord(c)<32 for c in path):
        raise ValueError(f"Invalid {label}.")
    result = Path(path.strip().strip('"')).expanduser()
    if (not result.is_absolute() or result.drive.startswith("\\") or ":" in str(result)[2:]
        or any(c in str(result) for c in '*?<>|"')):
        raise ValueError(f"Select a local drive and folder for {label}.")
    return result.resolve()


def game_folder(value):
    return legacy.validate_game_dir(str(local(value, 'game folder')))


def two_level_textures(script):
    """Reuse the runtime's texture override in a private per-launch script."""
    original = "if ($TextureDetailTest) { $env:LARP_TEXTURE_DETAIL = '1 level down' }"
    if script.count(original) != 1 or script.count("[switch]$TextureDetailTest,") != 1:
        raise ValueError("This runtime cannot select two levels down. Choose another texture quality.")
    return (script.replace(original, original.replace("1 level down", "2 levels down"))
            .replace("$TextureDetailTest", "$TextureTwoLevelsDown"))


def direct_graphics_script(script):
    """Use the recording threads for translation on the measured Radeon profile."""
    param = "[switch]$TestWindowed,"
    marker = "$env:LARP_COPY_QUEUE_HIGH = '0'"
    if script.count(param)!=1 or script.count(marker)!=1:
        raise ValueError("Choose Standard CPU mode for this runtime.")
    block = """
if ($DirectGraphics) {
    if ($YaoMenu -and $env:LARP_RESIDENCY_PRIORITY -eq '0') {
        $env:LARP_DEFER_LISTS = '0'
        Write-Host 'CPU mode: direct graphics commands, normal processor scheduling'
    } else {
        Write-Warning 'Direct graphics requires the RX 6600 YAO Menu profile. Standard CPU mode is active.'
    }
}
"""
    return script.replace(param, "[switch]$DirectGraphics,\n    "+param).replace(marker, marker+block)


def universal(s):
    return s["yao_engine"] == UNIVERSAL and s["frame_generation"] in ("off", "2x")


def universal_script(script, refresh):
    from universal_build import SHA256
    # The same runtime supports plain, menu, phone and combined sessions.
    # Leave the opt-in menu and phone helpers under their own switches.
    edits = {
        """$exe = Join-Path $bin 'larp.exe'
if ($YaoMenu -or $PhoneSystems) {
    $exe = Join-Path $bin 'larp-yao-menu.exe'
}""": f"$exe = Join-Path $bin '{UNIVERSAL_EXE}'",
        "$env:YAO_Q44_PREP = '0'": f"""if ((Get-YaoRuntimeDigest $exe) -ne '{SHA256}') {{
    throw 'YAO Universal executable failed verification.'
}}
Write-Host 'YAO Universal | automatic memory budgets'
$env:YAO_Q44_PREP = '0'""",
        "Get-Content -LiteralPath (Join-Path $here 'BUILD.txt') |": f"'{UNIVERSAL_EXE} SHA-256: {SHA256}' |",
        "if ($YaoMenu) {\n    try {\n        $adapters": "if ($Rx6600Optimized -and $YaoMenu) {\n    try {\n        $adapters",
        "$streamBudget = $opt['stream_budget']": "$streamBudget = 'default'",
    }
    if refresh:
        edits["larp_gpu::host=info"] = "larp_gpu::recovery=info,larp_gpu::host=info"
    return patch_session(script, edits)


def direct_active(settings):
    return (not universal(settings) and settings["direct_graphics"] and settings["yao_menu"] and
            settings["resolution"]=="1080p" and settings["fsr"] in DIRECT_FSR and
            settings["frame_generation"]=="off")


def prep_active(s):
    return rx_active(s) and s["early_texture_placement"] and s["frame_generation"] == "off"


def long_memory(s):
    return (s.get("long_session_memory", False) and prep_active(s)
            and s["profile"]=="Series S" and s["resolution"]=="1080p")


def profiling(s):
    return s.get("gpu_profiler", False) and s["frame_generation"] == "off"


def profile_script(script, enhanced):
    # Keep profiling local to this session. launch.ps1 clears inherited LARP_*.
    edits = {
        "$env:LARP_CARD_TIMES = '1'": """$env:LARP_CARD_TIMES = 'all'
    $env:LARP_CARD_TARGETS = '1'
    $env:LARP_LOG_HOST_MEMORY = '1'
    $env:LARP_LOG_PRESENT_INTERVALS = '1'""",
        ",larp_gpu::cardzones=info'": ",larp_gpu::cardzones=info,larp_gpu::present_intervals=info,larp_gpu::framewaits=info,larp_gpu::hostmem=info'",
        '-RedirectStandardError "$log.err"': '-RedirectStandardError $gpuTrace',
        '$p = Start-Process -FilePath $exe': """$gpuTrace = Join-Path $logs ('gpu-' + [DateTime]::UtcNow.Ticks + '.log')
$p = Start-Process -FilePath $exe""",
        'Get-Content "$log.err" | Add-Content $log': 'Write-Host "GPU trace: $gpuTrace"',
        'Remove-Item -LiteralPath "$log.err"': '# Preserve each raw GPU trace, including garage restarts.',
        "$logs = Join-Path $here 'logs'": "$logs = $env:YAO_PROFILE_DIR",
        '$log = Join-Path $logs "$logName.log"': """$log = Join-Path $logs 'stdout.txt'""",
    }
    if enhanced:
        script = select_runtime(script, False)
    return patch_session(script, edits)


def recovery(s):
    return s.get("gpu_recovery",False) and (prep_active(s) or (universal(s) and s["frame_generation"]=="off"))


def buffer_active(s):
    return (s.get("buffer_lookup",False) and prep_active(s) and direct_active(s)
            and s["profile"]=="Series S" and not recovery(s))


def select_runtime(script, recover, buffer=False):
    if recover:
        from recovery_build import SHA256
        name = "yao-launcher-Runtime99.exe"
    elif buffer:
        from recovery_build import SHA256
        name = "yao-launcher-Runtime99.exe"
    else:
        from profile_build import SHA256
        name = "yao-launcher-Runtime53.exe"
    edits = {
        "'larp-rx6600-prep.exe'": repr(name),
        "BA07FE902C4F461805B383F2C4FFAB6C16F78E9C5516DF95AAE820D0F7D90D65": SHA256,
        "Get-Content -LiteralPath (Join-Path $here 'BUILD.txt') |": f"'{name} SHA-256: {SHA256}' |",
    }
    if recover or buffer:
        from recovery_build import SIDECAR_DIR
        shader_path = "$env:LARP_SHADER_REPLACE = Join-Path $bin "
        edits[shader_path+repr("shader-replace")] = shader_path+repr(SIDECAR_DIR)
    if recover:
        edits["larp_gpu::host=info"] = "larp_gpu::recovery=info,larp_gpu::host=info"
    return patch_session(script, edits)


def patch_session(script, edits):
    for before, after in edits.items():
        if script.count(before) != 1:
            raise ValueError("This installation needs a compatible YAO launch script.")
        script = script.replace(before, after)
    return script


FG_EXE = "fg30/yao-launcher-Runtime99.exe"
FG_PIN = "3690BBE82E7F6820146F49C994D90BF50C1DCFA0C70B42D170CC062FACDA9261"


def adaptive_enabled(s):
    return s["frame_generation"] == "adaptive30" or (
        s["frame_generation"] == "squeeze" and s["squeeze_assistance"] == "adaptive"
    )


def fixed_fg_enabled(s):
    return s["frame_generation"] == "squeeze" and s["squeeze_assistance"] == "2x"


def lower_squeeze_scale(s):
    return (s["frame_generation"] == "squeeze" and s["squeeze_lower_scale"]
            and s["fsr"] == "quality" and s["resolution"] == "1080p")


def frame_script(script, adaptive, *, fixed=False, hybrid=False, limited=False, lower_scale=False):
    # The FG image is pinned separately. Its normal script clears Q44 and Q48
    # before selection, so set these only after validating the selected image.
    cpu_label = "Limited threads" if limited else "Hybrid" if hybrid else "Standard"
    cpu_setup = """$env:YAO_Q44_PREP = '1'
$env:YAO_Q48_CPU = '1'
$env:RUST_LOG += ',larp_gpu::list::thin::hybrid=info'
""" if hybrid else ""
    from recovery_build import SIDECAR_DIR
    # Both modes use an isolated image beside the regular C5 runtime.
    # Check the binary in Play as well as setup, after selecting the profile.
    marker = "if (-not (Test-Path -LiteralPath $exe -PathType Leaf))"
    edits = {
        marker: f"""$exe = Join-Path $bin '{FG_EXE}'
if ((Get-YaoRuntimeDigest $exe) -ne '{FG_PIN}') {{
    throw 'Frame generation runtime failed verification.'
}}
{cpu_setup}Write-Host "Frame generation CPU mode | {cpu_label}"
$env:RUST_LOG += ',larp_gpu::dlssfg=info,larp_gpu::mvfg=info,yao_squeezer=info'
if ($env:YAO_SQUEEZER -and $env:LARP_FRAME_GENERATION -eq 'off') {{
    Write-Host "Frame Rate Squeezer | $env:YAO_SQUEEZER | real frames only | $env:LARP_FRAME_RATE FPS target"
}}
{marker}""",
        "$env:LARP_SHADER_REPLACE = Join-Path $bin 'shader-replace'":
            f"$env:LARP_SHADER_REPLACE = Join-Path $bin '{SIDECAR_DIR}'",
    }
    if lower_scale:
        edits["quality = '0.6666667'"] = "quality = '0.625'"
    if fixed:
        edits["$env:LARP_FRAME_GENERATOR = 'fsr'"] = "$env:LARP_FRAME_GENERATOR = 'mvfg'"
    if adaptive:
        edits.update({
            "'4x','adaptive60')][string]$FgMode": "'4x','adaptive60','adaptive30')][string]$FgMode",
            "$FrameGeneration = $FgMode -eq '2x'": "$FrameGeneration = $FgMode -in '2x','adaptive30'",
            "$env:LARP_FRAME_GENERATOR = 'fsr'": """$env:LARP_FRAME_GENERATOR = 'mvfg'
        $env:LARP_ADAPTIVE_FG = $env:LARP_FRAME_RATE
        if ($env:YAO_FG_BLUR -eq '1') { Write-Host "Enhanced blur requested | 1.5x | limit 24 | custom settings take priority" }
        if ($env:YAO_SQUEEZER) {
            Write-Host "Frame Rate Squeezer | $env:YAO_SQUEEZER | real frames first"
        }
        Write-Host "Adaptive FG | $env:LARP_FRAME_RATE FPS target"
""",
            "$env:LARP_FRAME_GENERATION = '2x'": "$env:LARP_FRAME_GENERATION = 'Adaptive FG'",
            "frame generation $env:LARP_FRAME_GENERATION": "frame generation Adaptive FG",
            "frame generation: $env:LARP_FRAME_GENERATION;": "frame generation: Adaptive FG;",
            "$logName += '-fg-2x'": "$logName += '-adaptive30'",
        })
    # Universal has already substituted its own verified checksum line.
    from universal_build import SHA256
    original = "Get-Content -LiteralPath (Join-Path $here 'BUILD.txt') |"
    if original not in script:
        original = f"'{UNIVERSAL_EXE} SHA-256: {SHA256}' |"
    edits[original] = f"'{Path(FG_EXE).name} SHA-256: {FG_PIN}' |"
    return patch_session(script, edits)


def runtime_name(s):
    if s.get("polaris"):
        return polaris.EXE
    if s["frame_generation"] in ("adaptive30","squeeze","2x"):
        return FG_EXE
    if prep_active(s):
        if buffer_active(s): return "yao-launcher-Runtime99.exe"
        if recovery(s): return "yao-launcher-Runtime99.exe"
        return "yao-launcher-Runtime53.exe" if profiling(s) else "larp-rx6600-prep.exe"
    if rx_active(s):
        return "larp-rx6600.exe"
    return UNIVERSAL_EXE


def rx_active(s):
    return (s["runtime_mode"] == legacy.YAO_MODE and s["yao_engine"] == CHOICES["yao_engine"][1]
            and s["frame_generation"] in ("off","2x"))


def antilag_script(script):
    marker = "$env:LARP_ANTILAG2 = '0'"
    if script.count(marker) != 1:
        raise ValueError("This runtime does not expose AMD Anti-Lag 2.")
    return script.replace(marker, "$env:LARP_ANTILAG2 = '1'\nif (!$env:RUST_LOG) { $env:RUST_LOG = 'warn' }\n$env:RUST_LOG += ',larp_gpu::antilag=info'")


def adapt(script, *, custom_cache=True):
    """Use the installed bin directory when running a temporary session script."""
    if script.count("$bin = $PSScriptRoot") != 1:
        raise ValueError("The runtime script cannot be used for a custom session.")
    script = script.replace("$bin = $PSScriptRoot", "$bin = $env:YAO_GUIDED_BIN")
    if not custom_cache:
        return script
    # Supply cache paths as data, never as interpolated PowerShell.
    replacements = {
        SCRIPT_CACHE: "$env:LARP_CACHE_DIR = $env:YAO_GUIDED_ROOT\n$env:LARP_PIPELINE_CACHE_DIR = $env:YAO_GUIDED_PIPELINES",
        'Write-Host "shader cache: $env:LARP_CACHE_DIR"':
            'Write-Host "shader cache: $env:LARP_CACHE_DIR"\n    Write-Host "pipeline cache: $env:LARP_PIPELINE_CACHE_DIR"',
    }
    for original,replacement in replacements.items():
        if script.count(original)!=1:
            raise ValueError("This runtime uses a different cache layout. Reset the custom cache folders to continue.")
        script = script.replace(original, replacement)
    return script


# Exact main-image mapping line emitted by both runtimes, before title code.
TITLE_IMAGE_MAPPED = re.compile(r"mapped at      0x[0-9a-f]+ \(preferred 0x[0-9a-f]+\)")
WARM_PHASES = ("isolated","waiting","background","done")


class StartupTiming:
    """Launcher observations for this attempt, never display or Play readiness."""
    def __init__(self, now, dry):
        self.start = now
        self.report = dict(dryRun=dry, launchKind=None, playSignal="not_reported",
                           events={"preflight_started":{"ms":0}})

    def has(self, event):
        return event in self.report["events"]

    def set_route(self, direct):
        self.report = {**self.report,"launchKind":"direct" if direct else "wrapper"}

    def note(self, event, now, detail=None):
        if self.has(event):
            return
        receipt={"ms":max(0,round((now-self.start)*1000))}
        if detail is not None:
            receipt["detail"]=detail
        # Previous status replies retain their own immutable-by-convention snapshot.
        self.report={**self.report,"events":{**self.report["events"],event:receipt}}

    def failed(self, now):
        if not self.has("preflight_ended"):
            self.note("preflight_ended",now,"failed")
        elif not self.report["dryRun"] and not self.has("launch_process_started"):
            self.note("launch_process_failed",now)


class Backend:
    def __init__(self, root, dry=False):
        self.root = Path(root).resolve(strict=True)
        self.bin = self.root/"bin"
        self.script = self.bin/"launch.ps1"
        self.prefs = self.root/"launcher-settings.json"
        self.extra = self.root/"guided-settings.json"
        self.game = self.root/"game-dir.txt"
        from updates import Updates
        self.updater=Updates(self.root)
        self.updates = self.root/"launcher-updates.json"
        self.notice_seen = self.root/"data"/"Launcher"/("test.seen" if dry else "compatibility.seen")
        self.data = self.root/"data/7952987A"
        self.controls = next((f/"controls.ini" for f in (self.root, self.data, self.bin)
                              if (f/"controls.ini").is_file()), self.root/"controls.ini")
        self.dry = dry
        self.lock = threading.RLock()
        self._cache_key = None
        self._cache_revision = 0
        self._cache_issued_revision = None
        self.process = None
        self.preflight=None
        self.prep_cancel=threading.Event()
        self._startup = None
        self.refresh_path = None
        self.refresh_after = 0.0
        self.refresh_id = 0
        self.runtime = None
        self.expected = None
        self.started = None
        self.game_started = None
        self.elapsed = 0
        self.lines = collections.deque(maxlen=50)
        self.exit_code = None
        self.error = None
        self.args = None
        self.raw = read_json(self.prefs)
        self.guided = read_json(self.extra)
        self.ini = self.data/"settings.ini"
        self.cpu_mask = cpu_mode.available_mask()
        self.mods=mod_library.Library(self.root)
        self.hardware=native.hardware()
        self.sizing=polaris.plan(self.hardware)
        self.settings = self.read_settings()
        self.snapshot = self.files()
    def files(self):
        return {p: p.read_bytes() if p.is_file() else None for p in (self.prefs,self.controls,self.extra,self.game)}

    def rx_default(self, hw):
        return (self.bin/"yao-launcher-Runtime99.exe").is_file() and bool(
            re.search(r"\bRX 6600$", hw.get("gpu") or "", re.I))

    def read_settings(self):
        s = copy.deepcopy(DEFAULTS)
        s["game_dir"] = (file_text(self.game).splitlines() or [""])[0].strip()
        self.profile = profile_values(self.ini.read_bytes() if self.ini.is_file() else b"")
        s[HAIR] = "default"
        s.update(self.profile)
        for k,v in self.raw.items():
            if k in PROFILE_LINES:
                continue
            if k == "frame_generation":
                v = fg_mode(v)
            if k in s and k not in (*EXTRAS, 'controls') and type(s[k]) is type(v):
                s[k] = v
        for k in EXTRAS:
            if type(self.guided.get(k)) is type(DEFAULTS[k]):
                s[k] = self.guided[k]
        if "squeeze_assistance" not in self.guided and self.guided.get("squeeze_fg") is False:
            s["squeeze_assistance"] = "off"
        if not re.fullmatch(r"[1-9][0-9]{1,2}",s["adaptive_fps"]) or int(s["adaptive_fps"])>240:
            s["adaptive_fps"]="30"
        if not normal_cap(s["fps"]):
            s["fps"]=DEFAULTS["fps"]
        if s["yao_engine"] == "YAO Standard":
            s["yao_engine"] = UNIVERSAL
        for key in ("yao_engine","texture_cache_reserve","squeeze_floor","squeeze_factor","squeeze_assistance"):
            if s[key] not in CHOICES[key]:
                s[key] = DEFAULTS[key]
        try:
            s["recovery_key"]=recovery_key(s["recovery_key"])
        except ValueError:
            s["recovery_key"]="F11"
        if not self.cpu_mask or s["direct_graphics"]:
            s["lower_cpu"] = False
        s["controls"] = keys.controls_values(file_text(self.controls))
        if s["runtime_mode"] not in legacy.RUNTIME_MODES:
            s["runtime_mode"] = legacy.YAO_MODE
        s["graphics_presets"] = self.presets(s["graphics_presets"])
        selected = self.raw.get("graphics_preset")
        detected = radeon_cards.detect(self.hardware)
        if not self.raw and not self.guided:
            # Only detected hardware can opt in to the RX 6600 runtime.
            patch = recommended_patch(s, self.profile, self.rx_default(self.hardware), detected)
            s.update({k:v for k,v in patch.items() if k not in ADVANCED})
        elif isinstance(selected,str) and selected in GRAPHICS_PRESETS:
            s.update(GRAPHICS_PRESETS[selected])
            s.update(s["graphics_presets"].get(selected,{}))
        else:
            # Retire old menu keys without applying a new preset on upgrade.
            # The old Quality preset used its base plus overrides, even
            # if the raw file still contained stale top-level values.
            quality = selected == "RX 6600 · 1080p Quality"
            if quality:
                s.update(GRAPHICS_PRESETS[QUALITY_PRESET])
            old = self.raw.get("graphics_presets", {})
            overrides = old.get(selected, {}) if isinstance(old,dict) and isinstance(selected,str) else {}
            if isinstance(overrides,dict):
                for key, value in overrides.items():
                    if key in STOCK_GRAPHICS and (quality or key not in self.raw):
                        value = fg_mode(value) if key=="frame_generation" else value
                        if type(value) is type(STOCK_GRAPHICS[key]):
                            s[key]=value
            s["graphics_preset"] = detected
        for k,t in (("object_detail",legacy.OBJECT_DETAIL_PRESETS),("preload_threads",legacy.PRELOAD_WORKER_PRESETS)):
            s[k]=next((label for label,n in t.items() if n==s[k]),s[k])
        if s["graphics_preset"] and s["graphics_preset"] != selected:
            self.remember_card(s)
        if s["pol_scale"]=="FSR Quality (host)":s["pol_scale"]="FSR Quality"
        if "gpu_choice" not in self.guided and self.guided.get("polaris") and s["input_mode"]=="Use runtime setting":
            s["input_mode"]={"Pad":"Controller","Keyboard":"Keyboard and mouse"}.get(self.guided.get("pol_input"),"Automatic")
        if s["pol_card"] not in polaris.CHOICES["pol_card"]:
            s["pol_card"]="Auto"
        pol_defaults=polaris.recommended(self.hardware,s["pol_card"])
        for key,values in polaris.CHOICES.items():
            if s[key] not in values:
                s[key]=pol_defaults[key]
        if "gpu_choice" not in self.guided and "polaris" in self.guided:
            s["gpu_choice"]="RX 500" if self.guided["polaris"] else "Auto"
        for key,value in pol_defaults.items():
            if key.startswith("pol_") and key not in self.guided:s[key]=value
        s["polaris"]=s["gpu_choice"]=="RX 500" or (s["gpu_choice"]=="Auto" and self.sizing["family"]=="RX 500")
        if "traffic_density" not in self.guided:
            s["traffic_density"]="50" if s["half_traffic"] else "100"
        # Move the legacy RX 500 default pair together. Preserve other saved densities.
        if ("pol_cpu_mode" not in self.guided and self.guided.get("pol_menu") is False
                and self.guided.get("pol_npc_density","100") == "100"):
            s.update(pol_menu=True,pol_npc_density="50")
        # Older releases saved their 100% RX 500 default even when untouched.
        if ("pol_hotkey_performance" not in self.guided
                and self.guided.get("pol_traffic_density") == "100"):
            s["pol_traffic_density"]=DEFAULTS["pol_traffic_density"]
        for field in DENSITY_FIELDS:
            if s[field] not in DENSITY_PERCENTAGES:
                s[field]=DEFAULTS[field]
        try:
            polaris.hotkey_codes(s)
        except ValueError:
            s.update({field: value for field,value in polaris.DEFAULTS.items()
                      if field.startswith("pol_hotkey_")})
        return s

    def remember_card(self,s):
        selected=s["graphics_preset"]
        presets=self.presets(s["graphics_presets"])
        if selected:
            diff={k:s[k] for k,v in GRAPHICS_PRESETS[selected].items() if s[k]!=v}
            if diff:
                presets[selected]=diff
            else:
                presets.pop(selected,None)
        s["graphics_presets"]=presets

    def presets(self,data):
        return {name: {k:v for k,raw in values.items()
                       for v in [fg_mode(raw) if k=="frame_generation" else raw] if k in STOCK_GRAPHICS
                       and type(v) is type(STOCK_GRAPHICS[k])}
                for name,values in data.items() if name in GRAPHICS_PRESETS and isinstance(values,dict)}

    def paths(self, settings=None):
        s = settings or self.settings
        data = self.data/"saves"
        logs = self.root/"logs"
        if s.get("polaris"):
            root=polaris.cache_root(self.root)
            pipelines=root/"pipelines"
        else:
            default_root = self.root/CACHE_NAME
            root = Path(s["shader_path"]) if s["shader_path"] else default_root
            custom = s["pipeline_path"]
            if not custom:
                for line in file_text(self.data/"settings.ini").splitlines():
                    left,_,value = line.partition("=")
                    if left.strip().lower()=="pipeline_cache_dir":
                        value=value.split(';')[0].strip().strip('"')
                        if value and value.lower()!="default":
                            custom=value
            pipelines = self.root/custom if custom else default_root/"pipelines"
        return dict(game_dir=s["game_dir"], logs=str(logs), save_dir=str(data),
                    cache_root=str(root), shader_path=str(root/"shaders"),pipeline_path=str(pipelines))

    def _cache_scope(self, paths=None):
        # As with Open, derive paths from saved state, under self.lock. Do
        # not resolve, stat, or list the cache simply to issue a view revision.
        if paths is None:
            paths = self.paths()
        pol = bool(self.settings.get("polaris"))
        key = (pol, runtime_name(self.settings), paths["game_dir"],
               paths["shader_path"], paths["pipeline_path"])
        if key != self._cache_key:
            self._cache_key = key
            self._cache_revision += 1
        return dict(revision=self._cache_revision, polaris=pol,
                    shader_path=paths["shader_path"], pipeline_path=paths["pipeline_path"],
                    path_authority="fixed_launcher_layout" if pol else "configured_location")

    def cache_inventory(self, params):
        if (not isinstance(params, dict) or set(params) != {"revision"}
                or type(params["revision"]) is not int or params["revision"] <= 0):
            raise ValueError("Refresh My Data before checking cache folders.")
        revision = params["revision"]
        stale = dict(revision=revision, state="stale", inventory=None)
        with self.lock:
            if revision != self._cache_issued_revision:
                return stale
            paths = self.paths()
            scope = self._cache_scope(paths)
            if revision != scope["revision"]:
                return stale
        # Do not hold the launcher state lock during directory metadata I/O.
        pol = scope["polaris"]
        default = polaris.cache_root(self.root) if pol else self.root/CACHE_NAME
        result = cache_status.inspect(self.root, "RX 500" if pol else "RX 6000",
                                      paths=paths, default_cache_root=default)
        with self.lock:
            if revision != self._cache_scope()["revision"]:
                return stale
        return dict(revision=revision, state="ready", inventory=result)

    def info(self, *, issue_cache_scope=False):
        paths = self.paths()
        parent = Path(paths['save_dir'])
        saves = []
        if parent.is_dir():
            for folder, dirs, names in os.walk(parent,followlinks=False):
                base = Path(folder)
                dirs[:] = [d for d in dirs if not (base/d).is_symlink() and not (base/d).is_junction()]
                for name in names:
                    p=base/name
                    if p.is_symlink():
                        continue
                    try:
                        stat=p.stat()
                    except OSError:
                        continue
                    stamp=dt.datetime.fromtimestamp(stat.st_mtime).isoformat(timespec="seconds")
                    saves.append(dict(name=str(p.relative_to(parent)),size=stat.st_size,modified=stamp))
        saves.sort(key=lambda row:row['modified'],reverse=True)
        result = dict(paths=paths,saves=saves)
        if issue_cache_scope:
            result["cache_scope"] = self._cache_scope(paths)
            self._cache_issued_revision = result["cache_scope"]["revision"]
        return result

    def open_folder(self, key):
        if key not in {"game_dir","logs","save_dir","pipeline_path","shader_path","cache_root"}:
            raise ValueError("Unknown folder.")
        paths=self.paths()
        folder=local(paths[key],key.replace('_',' '))
        cache={"shader_path":("Shader","shaders"),"pipeline_path":("Pipeline","pipelines")}.get(key)
        if cache and paths["game_dir"]:
            game=local(paths["game_dir"],"game folder")
            if folder.is_relative_to(game):
                # A portable installation may live in the game's folder. Only its
                # exact real dedicated defaults qualify, never redirected aliases.
                root=polaris.cache_root(self.root) if self.settings.get("polaris") else self.root/CACHE_NAME
                expected=root/cache[1]
                portable=(self.root.is_relative_to(game) and Path(paths[key])==expected and folder==expected)
                if folder==game or not portable:
                    raise ValueError(f"The {cache[0].lower()} cache location resolves inside the game installation. Review the cache location in My Data.")
        if not folder.is_dir():
            if cache:
                if folder.exists():
                    raise ValueError(f"The {cache[0].lower()} cache location is not a folder.")
                raise ValueError(f"{cache[0]} cache folder does not exist yet. It may be created when this runtime runs.")
            raise ValueError("This folder does not exist yet. The runtime creates it when needed.")
        if not self.dry:
            os.startfile(str(folder),"open")

    def validate(self, patch, launch=False):
        if not isinstance(patch,dict):
            raise ValueError("Expected a settings object.")
        s=copy.deepcopy(self.settings)
        for k,v in patch.items():
            if k not in DEFAULTS:
                raise ValueError("Unknown setting.")
            if type(v) is not type(DEFAULTS[k]):
                raise ValueError("Invalid value for "+k)
            if k == 'controls':
                s[k].update(v)
            else:
                s[k]=copy.deepcopy(v)
        if "half_traffic" in patch and "traffic_density" not in patch:
            s["traffic_density"]="50" if s["half_traffic"] else "100"
        if any(s[field] not in DENSITY_PERCENTAGES for field in DENSITY_FIELDS):
            raise ValueError("Enter a whole density percentage from 0 to 100.")
        s["half_traffic"]=s["traffic_density"]=="50"
        if "gpu_choice" in patch:
            if s["gpu_choice"] not in polaris.CHOICES["gpu_choice"]:raise ValueError("Invalid graphics card selection.")
            s["polaris"]=s["gpu_choice"]=="RX 500" or (s["gpu_choice"]=="Auto" and self.sizing["family"]=="RX 500")
        elif "polaris" in patch:
            s["gpu_choice"]="RX 500" if s["polaris"] else "RX 6000"
        if s["pol_card"] not in polaris.CHOICES["pol_card"]:
            raise ValueError("Invalid RX 500 graphics card preset.")
        if s["polaris"] and s["pol_card"] != self.settings["pol_card"]:
            for key, value in polaris_cards.preset(self.hardware, s["pol_card"]).items():
                if key not in patch:
                    s[key]=value
        for key in ADVANCED:
            if s[key] not in ADVANCED[key] or (key not in self.profile and s[key] != self.settings[key]):
                raise ValueError("Invalid or unavailable graphics setting: " + key)
        if launch or s["game_dir"]:
            s["game_dir"]=game_folder(s["game_dir"])
        if s["polaris"]:
            # The UI submits a full settings object. Do not read, validate or overwrite
            # inactive RX 6000 locations/budgets. They are validated when selected.
            for key in ("shader_path","pipeline_path","stream_budget","card_budget"):
                s[key]=self.settings[key]
        else:
            for key in ('shader_path','pipeline_path'):
                if s[key]:
                    where = local(s[key],key)
                    if where.exists() and not where.is_dir():
                        raise ValueError("Select a folder for the cache.")
                    if not where.name or where==self.root or where.is_relative_to(self.root/'bin') or where.is_relative_to(self.root/'data'):
                        raise ValueError("Choose a dedicated cache folder outside the game data.")
                    if s["game_dir"] and where.is_relative_to(local(s["game_dir"],"game folder")):
                        raise ValueError("Use a cache folder outside the game installation.")
                    s[key]=str(where)
            paths=self.paths(s)
            if (s['pipeline_path'] or s['shader_path']) and Path(paths['pipeline_path']) in map(Path,[paths['cache_root'],paths['shader_path']]):
                raise ValueError("Choose separate locations for the pipeline and shader caches.")
        if any(s[k] not in CHOICES[k] for k in ("yao_engine","texture_cache_reserve","squeeze_floor","squeeze_factor","squeeze_assistance")):
            raise ValueError("Invalid runtime, cache reserve or Squeezer setting.")
        if s["runtime_mode"] not in legacy.RUNTIME_MODES or s["texture"] not in CHOICES["texture"]:
            raise ValueError("Unsupported runtime or texture setting.")
        s["recovery_key"] = recovery_key(s["recovery_key"])
        if not s["polaris"] and recovery(s):
            key = s["recovery_key"]
            for action,(title,_) in legacy.HOTKEYS.items():
                if keys.runtime_vk(s["hotkey_"+action]) == keys.runtime_vk(key):
                    raise ValueError(f"{keys.key_label(key)} already controls {title}. Choose another recovery key.")
        for k,v in s['controls'].items():
            if k not in keys.CONTROL_FIELDS or not isinstance(v,str) or any(ord(c)<32 for c in v):
                raise ValueError("Invalid control.")
            if v==self.settings["controls"].get(k):
                continue
            if k=='sensitivity':
                s['controls'][k]=keys.number(v,'Mouse sensitivity',.01,100)
            elif v.casefold() not in {'none','unbound',keys.GAME_BINDS[k][1].casefold()}:
                for item in v.split(','):
                    keys.runtime_vk(item)
        if s["graphics_preset"] and s["graphics_preset"] not in GRAPHICS_PRESETS:
            raise ValueError("Unknown RX 6000 card preset.")
        self.remember_card(s)
        self.arguments(s,self.script)
        return s

    def arguments(self,s,script):
        if s["polaris"]:
            return polaris.arguments(self.root,s)
        if not re.fullmatch(r"[1-9][0-9]{1,2}",s["adaptive_fps"]) or int(s["adaptive_fps"])>240:
            raise ValueError("Enter a target from 10 to 240 whole FPS.")
        if not normal_cap(s["fps"]):
            raise ValueError("Enter a whole FPS cap from 1 to 1000 or choose Uncapped.")
        mode = s["frame_generation"]
        if mode not in FG_MODES or s[HAIR] not in CHOICES[HAIR]:
            raise ValueError("Unsupported frame generation or hair budget.")
        if mode != "off" and s["fsr"] == "off":
            raise ValueError("Choose an FSR mode to enable frame generation.")
        tuned=dict(s)
        if s["gpu_choice"]=="Auto":
            if s["preload_threads"]=="Recommended (8 workers)":
                tuned["preload_threads"]=str(self.sizing["preload"])
            if rx_active(s) and self.sizing["gpu"]:
                if s["card_budget"]=="8 GB GPU":tuned["card_budget"]=str(self.sizing["gpu"])
                if s["stream_budget"]=="Default" and self.sizing["low"]:
                    tuned["stream_budget"]="Less"
        if mode=="squeeze":
            # Squeezer owns object distance. The user's manual selection is
            # left in the saved profile. Both modes share the same memory policy.
            # Follow the pager's one-third rule on detected RX 6000 adapters.
            # Only size the default. Explicit pool choices remain user-owned.
            if self.sizing["family"]=="RX 6000" and self.sizing["gpu"]:
                gpu = self.sizing["gpu"]
                if s["gpu_choice"]=="Auto" and s["card_budget"]=="8 GB GPU":
                    tuned["card_budget"]=str(gpu)
                if s["stream_budget"]=="Default":
                    selected=legacy.budget_value(tuned["card_budget"], legacy.GPU_BUDGETS, "GPU budget")
                    available=min(gpu, int(selected or gpu))
                    native=int(legacy.STREAM_BUDGETS["Default"])
                    tuned["stream_budget"]=str(max(1,min(native, available//3)))
            tuned["object_detail"]=next(k for k,v in legacy.OBJECT_DETAIL_PRESETS.items() if v=="1")
        args=legacy.build_launch_args({**tuned,"quality_candidate":True,
              "frame_generation":mode=="2x", "fps":s["adaptive_fps"] if mode in ("adaptive30","squeeze") else s["fps"],
              "controls_file":str(self.controls) if self.controls.is_file() or s["controls"]!=self.settings["controls"] else ""},script)
        if adaptive_enabled(s):
            args.extend(["-FgMode", "adaptive30"])
        elif fixed_fg_enabled(s):
            args.extend(["-FgMode", "2x"])
        elif mode != "squeeze" and s["phone_systems"]:
            args.append("-PhoneSystems")
        if universal(s):
            for flag in ("-CardBudgetMb", "-StreamBudgetOverrideMb"):
                if flag in args:
                    index=args.index(flag)
                    del args[index:index+2]
            if "-UseAutomaticCardBudget" not in args:
                args.append("-UseAutomaticCardBudget")
        if rx_active(s):
            reserve = s["texture_cache_reserve"].split()[0] if s["adaptive_texture_cache"] else "Off"
            if long_memory(s):
                reserve = "Off"
                if "-CardBudgetMb" in args:
                    index = args.index("-CardBudgetMb")+1
                    args[index] = str(min(6144, int(args[index])))
                else:
                    if "-UseAutomaticCardBudget" in args:
                        args.remove("-UseAutomaticCardBudget")
                    args.extend(["-CardBudgetMb","6144"])
            args.extend(["-Rx6600Optimized","-TextureCacheReserve",reserve])
            if prep_active(s):
                args.append("-EarlyTexturePlacement")
        if profiling(s):
            args.append("-CardTimes")
        if s["texture"]=="One level down":
            args.append("-TextureDetailTest")
        elif s["texture"]=="Two levels down":
            args.append("-TextureTwoLevelsDown")
        if s["direct_graphics"] and s["lower_cpu"]:
            raise ValueError("Choose one CPU mode.")
        if direct_active(s):
            args.append("-DirectGraphics")
        if s["lower_cpu"]:
            if not self.cpu_mask:
                raise ValueError("Lower CPU usage is unavailable on this processor configuration.")
            args.append("-LowerCpuUsage")
        return [str(POWERSHELL),"-NoProfile",*args[args.index("-File"):]]

    def save(self,s):
        if self.running():
            raise ValueError("Close the current session before changing settings.")
        if self.files()!=self.snapshot:
            raise ValueError("Settings changed outside the launcher. Reopen it to load the new values.")
        prefs={**self.raw, **{k:v for k,v in s.items() if k not in (*EXTRAS,'controls',*PROFILE_LINES)}}
        prefs.pop("old_wolf_path", None)
        extra={**self.guided,**{k:s[k] for k in EXTRAS}}
        if "squeeze_fg" in extra:
            extra["squeeze_fg"] = s["squeeze_assistance"] != "off"
        for stale in ("pol_sound","pol_input","pol_fast","pol_compact"):extra.pop(stale,None)
        controls={k:v for k,v in s['controls'].items() if self.settings['controls'][k]!=v}
        changed={}
        edits = [key for key in PROFILE_LINES if s[key] != self.settings[key] or (key == HAIR and key in self.profile and s[key] != self.profile[key])]
        if edits:
            if not self.ini.is_file():
                raise ValueError("Start the game once and reopen the launcher to load the game profile.")
            original = self.ini.read_bytes()
            current = profile_values(original)
            updated = original
            for key in edits:
                if s[key] not in CHOICES[key] or current.get(key) != self.profile.get(key) or key not in self.profile:
                    raise ValueError("Missing or changed setting: " + key + ". Reopen the launcher.")
                match = PROFILE_LINES[key].search(updated)
                updated = updated[:match.start(2)] + s[key].encode() + updated[match.end(2):]
            changed[self.ini] = updated
        if prefs!=self.raw:
            changed[self.prefs]=encode(prefs)
        if extra!=self.guided and (self.extra.exists() or any(s[k]!=DEFAULTS[k] for k in EXTRAS)):
            changed[self.extra]=encode(extra)
        if s["game_dir"] and s["runtime_mode"]==legacy.YAO_MODE:
            old=(file_text(self.game).splitlines() or [''])[0].strip()
            if Path(old)!=Path(s["game_dir"]):
                # Same single-line, BOM-tagged contract as configure.ps1.
                changed[self.game]=(s["game_dir"]+"\r\n").encode("utf-8-sig")
        applied=[]
        try:
            for file,content in changed.items():
                atomic_bytes(file,content)
                applied.append(file)
            if controls:
                keys.save_controls(self.controls,controls)
        except OSError:
            for path in reversed(applied):
                old=original if path==self.ini else self.snapshot[path]
                if old is None:
                    path.unlink(missing_ok=True)
                else:
                    atomic_bytes(path,old)
            raise
        if edits:
            self.profile = profile_values(updated)
        self.raw, self.guided, self.settings=prefs,extra,s
        self.snapshot=self.files()
        paths = self.paths()
        # Advance at commit, even if no page reads the intermediate scope.
        # An in-flight A -> B -> A probe then cannot present a stale receipt.
        self._cache_scope(paths)
        return dict(settings=s,paths=paths)


    def command(self,s,tmp,check=False):
        enabled=self.mods.active()
        if s["polaris"]:
            menu,traffic,npcs=s["pol_menu"],s["pol_traffic_density"],s["pol_npc_density"]
        else:
            menu,traffic,npcs=s["yao_menu"],s["traffic_density"],s["npc_density"]
        density_env={key:value for key,value in zip(DENSITY_ENV,(traffic,npcs))
                     if menu and value!="100"}
        if s["polaris"]:
            try:
                args,env=polaris.prepare(self.root,s,tmp,check=check)
                env.pop("YAO_SQUEEZE_FG_2X", None)
                env.pop("YAO_FG_BLUR", None)
            except polaris.RuntimeComponentError as error:
                self.lines.append(f"Missing or modified runtime component: {error.component}.")
                raise
            if enabled:
                shvi=self.mods.stage(tmp,enabled,s["pol_menu"])
                env.update(VICTORY_SCRIPTHOOK="1",VICTORY_SCRIPTHOOK_DIR=str(shvi.parent))
            env.update(density_env)
            return args,env
        if enabled and s["frame_generation"] not in ("off","2x"):
            raise ValueError("Choose Off or 2x frame generation for ScriptHook mods, or disable mods first.")
        env={k:v for k,v in os.environ.items() if not k.upper().startswith(("YAO_GPU_RECOVERY","YAO_GP62_")) and k.upper() not in DENSITY_ENV}
        env.update(density_env)
        # Experimental category targets are restricted to private benchmark runs.
        env.pop("LARP_ADAPTIVE_FG", None)
        env.pop("LARP_ADAPTIVE_FG_REFRESH", None)
        env.pop("YAO_SQUEEZER", None)
        env.pop("YAO_SQUEEZE_FACTOR", None)
        env.pop("YAO_SQUEEZER_POPULATION", None)
        env.pop("YAO_SQUEEZER_POPULATION_SCALE", None)
        env.pop("YAO_SQUEEZE_FG_2X", None)
        if fixed_fg_enabled(s):
            env["YAO_SQUEEZE_FG_2X"] = "1"
        env.pop("YAO_FG_BLUR", None)
        env.pop("LARP_FRAME_GENERATOR", None)
        if adaptive_enabled(s) and s["fg_blur"] and not s["disable_motion_blur"]:
            env["YAO_FG_BLUR"] = "1"
        if s["frame_generation"]=="squeeze":
            env["YAO_SQUEEZER"]="all" if s["squeeze_all"] else s["squeeze_floor"]
            if s["squeeze_all"]:
                env["YAO_SQUEEZE_FACTOR"]=s["squeeze_factor"]
            if s["squeeze_population"] and s["yao_menu"]:
                env["YAO_SQUEEZER_POPULATION"]="1"
        env.pop("YAO_STREAM_HEADROOM", None)
        env.pop("YAO_AIM_TRANSLATION_MS", None)
        env.pop("YAO_MIP_LANES", None)
        env.pop("YAO_MIP_EARLY", None)
        env.pop("YAO_G3_MODE", None)
        if s["frame_generation"]=="squeeze":
            # The runtime verifies Navi 23 before using its texture reuse path.
            env["YAO_G3_MODE"]="wide"
        # Squeezer can place pending textures without turning on hybrid
        # command translation. Respect the CPU limit and the existing FG modes.
        if (s["frame_generation"] == "squeeze" and not s["lower_cpu"]
                and s["resolution"] == "1080p" and s["fsr"] in DIRECT_FSR
                and self.rx_default(self.hardware)):
            env["YAO_MIP_LANES"] = "2"
            env["YAO_MIP_EARLY"] = "1"
        # Match the city trial on RX 6600 across the six 1080p FSR presets.
        # Leave the user's FG-off preference untouched. Limited threads wins.
        adaptive_hybrid = (s["frame_generation"] == "adaptive30" and not s["lower_cpu"]
                           and s["resolution"] == "1080p" and s["fsr"] in DIRECT_FSR
                           and self.rx_default(self.hardware))
        if adaptive_hybrid or (s.get("hybrid_graphics") and not s["direct_graphics"] and not s["lower_cpu"]
                and direct_active(dict(s, direct_graphics=True))
                and runtime_name(s) == "yao-launcher-Runtime99.exe"):
            env["YAO_AIM_TRANSLATION_MS"] = "1700"
            env["YAO_MIP_LANES"] = "4"
            env["YAO_MIP_EARLY"] = "1"
            env["YAO_G3_MODE"] = "wide"
        script=self.script
        if runtime_name(s) in ("yao-launcher-Runtime99.exe",FG_EXE):
            from runtime99_sidecar_gate import verify as verify_runtime99_sidecars
            verify_runtime99_sidecars(self.bin,script)
        if vendor_prerequisites.enabled() and runtime_name(s)=="yao-launcher-Runtime99.exe":
            try:
                vendor_prerequisites.check_runtime99(self.root,script,self.arguments(s,script))
            except vendor_prerequisites.PrerequisiteBlocked as error:
                self.lines.append(f"Blocked graphics prerequisite: {error.component}.")
                raise
        custom_cache=bool(s["pipeline_path"] or s["shader_path"])
        fallback = universal(s)
        if fallback:
            env = {k:v for k,v in env.items() if not k.upper().startswith(("YAO_Q", "YAO_GP"))}
        anti = not fallback and s["amd_antilag"] and s["frame_generation"] == "off"
        if s["fps"] not in legacy.FRAME_CAPS or runtime_name(s)==FG_EXE or enabled or fallback or recovery(s) or long_memory(s) or profiling(s) or anti or custom_cache or direct_active(s) or s["lower_cpu"] or s["texture"]=="Two levels down":
            custom=adapt(file_text(script),custom_cache=custom_cache)
            if fallback:
                custom=universal_script(custom, recovery(s))
            if anti:
                custom=antilag_script(custom)
            if s["texture"]=="Two levels down":
                custom=two_level_textures(custom)
            if direct_active(s):
                custom=direct_graphics_script(custom)
            if s["lower_cpu"]:
                custom=cpu_mode.apply(custom, self.cpu_mask)
            if long_memory(s):
                marker = "$env:YAO_Q48_CPU = '1'"
                if custom.count(marker) != 1:
                    raise ValueError("Long-session memory requires the Q48 launch script.")
                custom = custom.replace(marker,marker+"""
        $env:LARP_KEPT_MIPS_MB = '48'
        Write-Host "Long-session memory active. Card target $CardBudgetMb MiB. Retained mips up to 48 MiB."
""")
            if buffer_active(s):
                custom = select_runtime(custom, False, buffer=True)
                env["YAO_GP62_BUFFER"]="1"
            if recovery(s):
                if not fallback:
                    custom = select_runtime(custom, True)
                env.update(YAO_GPU_RECOVERY="1", YAO_GPU_RECOVERY_KEY=s["recovery_key"])
                if s["recovery_auto"]:
                    env["YAO_GPU_RECOVERY_AUTO"]="1"
            if profiling(s):
                # Runtime99 already has card timestamps. Keep its executable and shader set.
                use_profile_runtime = runtime_name(s) == "yao-launcher-Runtime53.exe"
                custom = profile_script(custom, use_profile_runtime)
                env["YAO_PROFILE_DIR"] = str(self.root/"logs"/dt.datetime.now().strftime("GPU-%Y%m%d-%H%M%S-%f"))
            if enabled and not s["preload_shaders"]:
                shvi=self.mods.stage(tmp,enabled,s["yao_menu"])
                env["YAO_MOD_PROFILE"]=str(shvi)
                marker="# Keep phone state local"
                if custom.count(marker)!=1:raise ValueError("Unsupported launch script for mods.")
                custom=custom.replace(marker,"$env:LARP_LOAD_DLLS = Join-Path $env:YAO_MOD_PROFILE 'YaoMenuHost.dll'\n"+marker)
            if runtime_name(s)==FG_EXE:
                custom = frame_script(custom, adaptive_enabled(s), fixed=fixed_fg_enabled(s),
                                      hybrid=adaptive_hybrid, limited=s["lower_cpu"], lower_scale=lower_squeeze_scale(s))
            custom = patch_session(custom, {
                "[ValidateSet(30, 40, 60)][int]$BenchmarkCap": "[ValidateRange(1, 1000)][int]$BenchmarkCap"
            })
            script=Path(tmp)/'guided-session.ps1'  
            script.write_text(custom,encoding='utf-8-sig')
            env["YAO_GUIDED_BIN"]=str(self.bin)
            if custom_cache:
                paths=self.paths(s)
                env.update(YAO_GUIDED_ROOT=paths['cache_root'],YAO_GUIDED_PIPELINES=paths["pipeline_path"])
        return self.arguments(s,script),env

    def check_only(self):
        s=self.validate({"runtime_mode":legacy.YAO_MODE},launch=True)
        with tempfile.TemporaryDirectory(prefix="yao-check-") as tmp:
            args,env=self.command(s,tmp,check=True)
            check=[arg for arg in args if arg!="--execute"] if s["polaris"] else [*args,"-CheckOnly"]
            result=sp.run(check,env=env,cwd=self.root,capture_output=True,
                          encoding="utf-8",errors="replace",creationflags=sp.CREATE_NO_WINDOW,timeout=60)
            if result.returncode:
                raise RuntimeError(result.stderr or result.stdout)
            return result.stdout

    def running(self):
        return self.preflight is not None or (self.process is not None and self.process.poll() is None)

    def launch(self,patch):
        if self.running():
            raise ValueError("There is already an active session.")
        self._startup=StartupTiming(time.monotonic(),self.dry)
        try:
            return self._launch_checked(patch)
        except BaseException:
            self._startup.failed(time.monotonic())
            raise

    def _launch_checked(self,patch):
        s=self.validate(patch,launch=True)
        self._startup.set_route(s["polaris"])
        if self.dry:
            self.args=self.arguments(s,self.script)
            self.exit_code=0
            self._startup.note("preflight_ended",time.monotonic(),"success")
            return self.status()
        exe = self.bin/runtime_name(s)
        if not exe.is_file():
            self.lines.append(f"Missing runtime executable: {exe.relative_to(self.root)}")
            family=polaris.NAME if s["polaris"] else "RX 6000"
            raise ValueError(f"The {family} runtime is missing. Place this launcher in your compatible YAO installation.")
        if not self.script.is_file():
            raise ValueError("The launch script is missing. Choose a complete YAO installation.")
        if any((p.info["name"] or "").casefold() in {"yao-polaris.exe","victory.exe","yao-launcher-runtime99.exe",UNIVERSAL_EXE.casefold(),"yao-launcher-runtime78.exe","yao-launcher-runtime76.exe","larp-gp62.exe","larp-gp56.exe","larp-gp53.exe","yao-launcher-runtime53.exe","larp-rx6600-prep.exe","larp-rx6600.exe","larp-yao-menu.exe","larp.exe"}
               for p in psutil.process_iter(["name"])):
            raise ValueError("A game session is active. Close it before starting another.")
        tmp=tempfile.TemporaryDirectory(prefix="yao-session-")
        try:
            args,env=self.command(s,tmp.name)
            self.refresh_path = None
            self.refresh_after = 0.0
            self.refresh_id = 0
            if not s["polaris"] and recovery(s) and not s["preload_shaders"]:
                self.refresh_path = Path(tmp.name).resolve() / "runtime-refresh.txt"
                env["YAO_GPU_RECOVERY_REQUEST"] = str(self.refresh_path)
            self.save(s)
            self.lines.clear()
            self.error=self.exit_code=self.runtime=None
            self.pol_skip=Path(tmp.name)/"skip.txt" if s["polaris"] else None
            self.expected=self.bin/runtime_name(s)
            if s["polaris"]:
                self.prep_cancel.clear()
                self.game_started=None
                self.elapsed=0
                self.started=time.monotonic()
                self.preflight=dict(state="preplay",label="Checking local graphics files",made=0,total=0)
                threading.Thread(target=self.preload_dawn,args=(args,env,tmp,s),daemon=False).start()
                return self.status()
            self._startup.note("preflight_ended",time.monotonic(),"success")
            self.process=sp.Popen(args,cwd=self.root,env=env,
                                 stdout=sp.PIPE,stderr=sp.STDOUT,encoding="utf-8",errors="replace",
                                 creationflags=sp.CREATE_NO_WINDOW)
        except BaseException:
            self.preflight=None
            tmp.cleanup()
            raise
        self.started=time.monotonic()
        self._startup.note("launch_process_started",self.started)
        self.game_started=None
        self.elapsed=0
        profile_dir = Path(env["YAO_PROFILE_DIR"]) if not s["polaris"] and profiling(s) else None
        threading.Thread(target=self.collect,args=(self.process,tmp,profile_dir,s),daemon=False).start()
        return self.status()

    def preload_dawn(self,args,env,tmp,s):
        import preplay

        def show(label,made,total,**detail):
            with self.lock:
                self.preflight=dict(state="preplay",label=label,made=made,total=total,**detail)
        try:
            folder=self.root/"logs"
            folder.mkdir(exist_ok=True)
            with (folder/f"polaris-prep-{time.time_ns()}.txt").open("x",encoding="utf8") as log:
                print(polaris.NAME,"mandatory recorded shader and pipeline preparation",file=log,flush=True)
                jobs=int(env.pop("VICTORY_DAWN_PREPLAY_JOBS","0"))
                if polaris.detect(native.hardware())!="RX 500":
                    raise RuntimeError("PolarisDawn1 requires an RX 500 adapter for preparation and play.")
                if not jobs:
                    raise RuntimeError("No preparation budget is available. Check free RAM, disk space and the driver cache.")
                preplay.prepare(self.root,args[0],env,self.prep_cancel,show,log,jobs,Path(s["game_dir"]))
            with self.lock:
                if self.prep_cancel.is_set():
                    raise RuntimeError("Preparation cancelled. The game was not started.")
                if any((p.info["name"] or "").casefold() in {"yao-polaris.exe","victory.exe","game_scarlett_master.exe"} for p in psutil.process_iter(["name"])):
                    raise RuntimeError("Another session started during preparation.")
                self._startup.note("preflight_ended",time.monotonic(),"success")
                self.process=sp.Popen(args,cwd=self.root,env=env,stdout=sp.PIPE,stderr=sp.STDOUT,
                                      encoding="utf-8",errors="replace",creationflags=sp.CREATE_NO_WINDOW)
                self.preflight=None
                self.started=time.monotonic()
                self._startup.note("launch_process_started",self.started)
        except Exception as error:
            with self.lock:
                self.preflight=None
                self.pol_skip=None
                self.error=str(error)
                self.lines.append(self.error)
                self.exit_code=1
                self._startup.failed(time.monotonic())
            tmp.cleanup()
            return
        self.collect(self.process,tmp,None,s)

    @staticmethod
    def sample_cpu(proc,expected,folder,stop):
        """Capture CPU seconds per wall second only for the selected game child."""
        try:
            parent=psutil.Process(proc.pid)
            child=None
            prior={}
            start=then=time.monotonic()
            folder.mkdir(parents=True,exist_ok=True)
            with (folder/"cpu-threads.csv").open("x",encoding="ascii") as out:
                print("session_s,interval_s,tid,one_core_percent",file=out)
                while not stop.wait(2):
                    if child is None:
                        child=next((p for p in parent.children() if Path(p.exe())==expected),None)
                        if child is None:continue
                    if not child.is_running():break
                    current={t.id:t.user_time+t.system_time for t in child.threads()}
                    now=time.monotonic()
                    for tid,total in current.items():
                        delta=total-prior.get(tid,total)
                        if delta>0:
                            print(f"{now-start:.3f},{now-then:.3f},{tid},{100*delta/(now-then):.2f}",file=out)
                    out.flush()
                    prior,then=current,now
        except (psutil.Error,OSError):
            return

    def collect(self,proc,tmp,profile_dir=None,settings=None):
        stop=threading.Event()
        log=None
        if settings and settings.get("polaris"):
            folder=self.root/"logs"
            try:
                folder.mkdir(exist_ok=True)
                log=(folder/f"polaris-{time.time_ns()}.log").open("x",encoding="utf8")
                print({k:settings[k] for k in polaris.DEFAULTS},file=log,flush=True)
            except OSError:
                self.lines.append("Could not create the RX 500 session log.")
            def report(message):
                with self.lock:
                    if self.process is proc:
                        self.error=message
                        self.lines.append(message)
            threading.Thread(target=polaris.watch,args=(proc,stop,report,settings["pol_guard"],folder),daemon=True).start()
        if profile_dir:
            threading.Thread(target=self.sample_cpu,args=(proc,self.expected,profile_dir,stop),daemon=True).start()
        try:
            with proc.stdout as stream:
                for line in stream:
                    if log:
                        try:
                            log.write(line)
                        except OSError:
                            log=None
                    with self.lock:
                        if self.process is proc:
                            self.lines.append(line.rstrip()[:1000])
                            timing=self._startup
                            if (line.startswith("mapped at      0x") and len(line) < 128 and timing
                                    and timing.has("launch_process_started")
                                    and not timing.has("title_mapping_reported")
                                    and TITLE_IMAGE_MAPPED.fullmatch(line.rstrip("\r\n"))):
                                timing.note("title_mapping_reported",time.monotonic())
            proc.wait()
            stop.set()
            report_status = None
            if profile_dir:
                try:
                    from gpu_report import write_report
                    metadata = {k:settings[k] for k in ("profile","resolution","fsr","fps","texture",
                                "yao_engine","early_texture_placement","frame_generation","direct_graphics")}
                    metadata.update(half_traffic=settings["yao_menu"] and settings["traffic_density"]=="50",
                                    traffic_density=settings["traffic_density"] if settings["yao_menu"] else "100",
                                    npc_density=settings["npc_density"] if settings["yao_menu"] else "100",gpu_recovery=recovery(settings), recovery_key=settings["recovery_key"], recovery_auto=recovery(settings) and settings["recovery_auto"], runtime=runtime_name(settings), exit_code=proc.returncode,
                                    long_session_memory=long_memory(settings),selected_card_budget=settings["card_budget"])
                    (profile_dir/"settings.json").write_bytes(encode(metadata))
                    result = write_report(profile_dir,profile_dir)
                    quality = "verified" if result["complete"] else "legacy timings" if result["legacy"] else "incomplete"
                    report_status = f"GPU report ({quality}) saved in {profile_dir}"
                except Exception as exc:
                    report_status = f"GPU report unavailable ({exc}). Check {profile_dir}"
            with self.lock:
                if report_status and self.process is proc:
                    self.lines.append(report_status)
                if self.process is proc:
                    self.exit_code=proc.returncode
                    if proc.returncode and not self.error:
                        self.error=f"Session exited with code {proc.returncode}. See the log for details."
        finally:
            stop.set()
            if log:
                try:
                    print("Pipeline preparation",polaris.progress(Path(tmp.name)/"skip.txt"),file=log)
                    log.close()
                except OSError:
                    pass
            tmp.cleanup()

    def child(self):
        if self.preflight is not None:return None
        if self.runtime and self.runtime.is_running():
            return self.runtime
        if self.running() and self.expected == self.bin/polaris.EXE:
            try:
                direct=psutil.Process(self.process.pid)
                if Path(direct.exe())==self.expected:
                    self.runtime=direct
                    return direct
            except psutil.Error:
                return None
        if self.running() and self.expected:
            try:
                for child in psutil.Process(self.process.pid).children():
                    if Path(child.exe())==self.expected:
                        self.runtime=child
                        return child
            except psutil.Error:
                pass
        return None

    def refresh(self):
        if not self.running() or not self.refresh_path or not self.child():
            raise ValueError("Start a game with Runtime Refresh enabled.")
        now = time.monotonic()
        if now >= self.refresh_after:
            next_id = self.refresh_id + 1
            atomic_bytes(self.refresh_path, str(next_id).encode("ascii"))
            self.refresh_id = next_id
            self.refresh_after = now + 30
        return self.status()

    def launch_log_location(self):
        import stat

        folder=self.root/"logs"
        try:
            info=folder.lstat()
        except FileNotFoundError:
            state="not_created"
        except OSError:
            state="unavailable"
        else:
            linked=stat.S_ISLNK(info.st_mode) or getattr(info,"st_file_attributes",0)&stat.FILE_ATTRIBUTE_REPARSE_POINT
            state="linked" if linked else "present" if stat.S_ISDIR(info.st_mode) else "not_directory"
        return {"path":str(folder),"state":state}

    def status(self):
        active=self.running()
        child=self.child() if active else None
        now=time.monotonic()
        timing=self._startup
        if child and self.game_started is None:
            if timing and timing.has("launch_process_started"):
                timing.note("runtime_process_identified",now)
            try:
                age=time.time()-child.create_time()
                self.game_started=max(self.started,min(now,now-age))
            except (psutil.Error, TypeError):
                self.game_started=now
        game_ready=active and child is not None
        if game_ready and self.game_started is not None:
            self.elapsed=max(self.elapsed,int(now-self.game_started))
        result=dict(running=active,gameReady=game_ready,elapsed=self.elapsed,
                    pid=child.pid if child else (self.process.pid if game_ready else None),error=self.error,
                    lines=list(self.lines),exit_code=self.exit_code,launchLog=self.launch_log_location())
        if self.preflight is not None:
            result["pipelinePrep"]=self.preflight
        elif active and getattr(self,"pol_skip",None):
            result["pipelinePrep"]=polaris.progress(self.pol_skip)
            if timing and not timing.has("pipeline_prep_observed"):
                prep=result["pipelinePrep"]
                if prep and prep["state"] in WARM_PHASES:
                    timing.note("pipeline_prep_observed",time.monotonic(),prep["state"])
        result["startupTiming"]=timing.report if timing else None
        result["canRefresh"] = bool(game_ready and self.refresh_path)
        result["refreshCooldown"] = max(0, int(self.refresh_after - now + 0.999)) if result["canRefresh"] else 0
        if self.dry:
            result['args']=self.args
        return result

    def stop(self):
        if self.preflight is not None:
            self.prep_cancel.set()
            self.preflight=dict(self.preflight,label="Cancelling preparation. The game will stay closed.")
            return self.status()
        if not self.running():
            return self.status()
        child=self.child()
        if not child:
            raise ValueError("The game window is still starting. Try again once it appears.")
        posted=[]
        u=ctypes.WinDLL('user32')
        u.GetWindowThreadProcessId.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.DWORD)]
        u.IsWindowVisible.argtypes=[wintypes.HWND]
        u.PostMessageW.argtypes=[wintypes.HWND,wintypes.UINT,wintypes.WPARAM,wintypes.LPARAM]
        @ctypes.WINFUNCTYPE(wintypes.BOOL,wintypes.HWND,wintypes.LPARAM)
        def visit(hwnd,_):
            pid=wintypes.DWORD()
            u.GetWindowThreadProcessId(hwnd,ctypes.byref(pid))
            if pid.value==child.pid and child.is_running() and u.IsWindowVisible(hwnd):
                # lifecycle.rs handles a system close request (WM_SYSCOMMAND / SC_CLOSE).
                if u.PostMessageW(hwnd,0x0112,0xF060,0):
                    posted.append(hwnd)
            return True
        u.EnumWindows(visit,0)
        if not posted:
            raise ValueError("Close the session from the game window.")
        return self.status()

    def request(self,method,params):
        if method=="cache_inventory":
            return self.cache_inventory(params)
        if method=="mods_import":
            if self.running():raise ValueError("Close the game before importing mods.")
            path=native.choose("mod")
            with self.lock:
                if self.running():raise ValueError("Close the game before importing mods.")
                return self.mods.add(Path(path)) if path else self.mods.records()
        if method=="mods_change":
            with self.lock:
                if self.running():raise ValueError("Close the game before changing mods.")
                return self.mods.change(params)
        if method=="pick":
            key=params.get("key")
            if key not in ("game_dir","pipeline_path","shader_path"):
                raise ValueError("Unsupported picker.")
            return dict(path=native.choose(key))
        if method=="validate":
            return dict(path=game_folder(params.get("game_dir")))
        if method=="hardware":
            with self.lock:
                self.hardware=native.hardware()
                self.sizing=polaris.plan(self.hardware)
                card=radeon_cards.detect(self.hardware)
                reset=recommended_patch(self.settings,self.profile,self.rx_default(self.hardware),card)
                del reset["graphics_presets"]
                return dict(self.hardware,detectedCard=card,recommended=reset,rx6600=self.rx_default(self.hardware),sizing=self.sizing,polDefaults=polaris.recommended(self.hardware),
                            polPresets=polaris_cards.presets(self.hardware),polDetected=polaris_cards.detect(self.hardware))
        with self.lock:
            if method in ("update_info","update_check","update_toggle"):
                if method=="update_toggle" and not self.dry:
                    self.updater.toggle(params.get("enabled") is True)
                if method!="update_info" and not self.dry:
                    self.updater.start()
                return self.updater.info()
            if method=="set_update_link":
                url = update_url(params.get("url"))
                document = read_json(self.updates)
                if document.get("url", "") != url:
                    atomic_bytes(self.updates, encode({**document, "url": url}))
                return {"url": url}
            if method=="compatibility_shown":
                try:
                    self.notice_seen.parent.mkdir(parents=True, exist_ok=True)
                    self.notice_seen.touch(exist_ok=True)
                except OSError:
                    # Keep Setup usable even on a read-only user profile.
                    return {"saved":False}
                return {"saved":True}
            if method=="init":
                try:
                    link = update_url(read_json(self.updates).get("url",""))
                except (ValueError, OSError):
                    # Keep the game usable even if this optional file was edited.
                    link = ""
                has_hair = HAIR in self.profile
                self.hardware = hardware = native.hardware()
                self.sizing = polaris.plan(hardware)
                optimized = self.rx_default(hardware)
                card = radeon_cards.detect(hardware)
                reset = recommended_patch(self.settings, self.profile, optimized, card)
                del reset["graphics_presets"]
                return dict(mods=self.mods.records(),sizing=self.sizing,polDefaults=polaris.recommended(self.hardware),
                            polPresets=polaris_cards.presets(self.hardware),polDetected=polaris_cards.detect(self.hardware),polName=polaris.NAME,polBindings=polaris.BUTTONS,showCompatibility=not self.notice_seen.is_file(),profileKeys=list(self.profile),settings=self.settings,choices=CHOICES,defaults={**DEFAULTS,**playback_defaults(optimized, card),**polaris.recommended(self.hardware)},recommended=reset,bindings=keys.GAME_BINDS,
                            budgetValues=dict(stream_budget=legacy.STREAM_BUDGETS,card_budget=legacy.GPU_BUDGETS),
                            hotkeys=legacy.HOTKEYS,polHotkeys=polaris.HOTKEYS,keyNames=keys.KEY_NAMES,presets=GRAPHICS_PRESETS,
                            cardSpecs=radeon_cards.CARDS, detectedCard=card,
                            hardware=hardware,rx6600=optimized,session=self.status(),dryRun=self.dry,
                            cpuThreads=self.cpu_mask.bit_count(),
                            updateUrl=link,hasHairSetting=has_hair,**self.info())
            if method=="open":
                self.open_folder(params.get("key"))
                return {}
            if method=="data":
                return self.info(issue_cache_scope=True)
            if method=="save":
                return self.save(self.validate(params.get('settings')))
            if method=="launch":
                return self.launch(params.get('settings'))
            if method=="pol_live":
                if not self.running() or not self.pol_skip:
                    raise ValueError("Start an RX 500 session first.")
                return polaris.live(self.pol_skip,self.settings,params)
            if method=="refresh":
                return self.refresh()
            if method=="stop":
                return self.stop()
            if method=="status":
                return self.status()
            if method=="ping":
                return {}
        raise ValueError("Unknown launcher action.")

