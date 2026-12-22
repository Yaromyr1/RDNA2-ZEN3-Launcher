"""Direct Series S launch for Polaris. GPL-3.0-or-later, derived from VIctory / Old Wolf."""
from pathlib import Path
import os, json, shutil, psutil, ctypes, hashlib
from polaris_hash import HASHES
import vendor_prerequisites
import polaris_cards


# Map the launcher's shared actions to Series S controller outputs.
BUTTONS = dict(move_up="MoveUp",move_down="MoveDown",move_left="MoveLeft",move_right="MoveRight",
    sprint="A",confirm="A",reload="B",cancel="B",jump="X",enter_vehicle="Y",weapon_wheel="LB",
    cover="RB",crouch="LS",look_behind="RS",view="View",menu="Menu",pause="Menu",
    aim_key="LT",shoot_key="RT",dpad_up="DpadUp",dpad_down="DpadDown",dpad_left="DpadLeft",dpad_right="DpadRight")
def bindings(s):
    import input_settings as keys
    lines=["Sensitivity = 0.135"]
    for action,button in BUTTONS.items():
        value=s["controls"][action]
        for raw in value.split(","):
            key=raw.strip().upper()
            if key in ("NONE","UNBOUND",""):continue
            if not (len(key)==1 and key.isascii() and key.isalnum()) and key not in ("SHIFT","ENTER","CTRL","ESC","SPACE","TAB","UP","DOWN","LEFT","RIGHT","BACKSPACE","ALT"):
                key=f"0x{keys.runtime_vk(key):02X}"
            lines.append(f"{button} = {key}")
    for axis,name in [("LT","pol_aim"),("RT","pol_fire"),("RS","pol_stick")]:
        if s[name]!="Off":lines.append(axis+" = "+s[name])
    return "\n".join(lines)+"\n"


EXE = "polaris/YAO-Polaris.exe"
NAME = "PolarisDawn1"
HOST_UPSCALER_DLL = "fidelityfx/amd_fidelityfx_upscaler_dx12.dll"
AMD_FRAMEGEN_DLL = "fidelityfx/amd_fidelityfx_framegeneration_dx12.dll"


AGILITY_CORE = "D3D12/D3D12Core.dll"
AGILITY_SDK_PACKAGE = "https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2"
# A reviewed non-standalone release may set both exact official x64 file and
# vendor provenance receipt digests. Historical packaged bytes are not proof.
# Keep this disabled until that independent comparison and UX are qualified.
AGILITY_USER_PROVISION = None


class RuntimeComponentError(ValueError):
    def __init__(self, component, guidance=None):
        super().__init__(guidance or "A PolarisDawn1 component is missing or modified. Extract the complete private package.")
        self.component = component


def canonical_sha(value):
    return (type(value) is str and len(value)==64 and value!="0"*64
            and all(c in "0123456789abcdef" for c in value))


def missing_agility_guidance(path,digest):
    proof=AGILITY_USER_PROVISION
    if (type(proof) is not dict or set(proof)!={"file_sha256","vendor_receipt_sha256"}
            or not canonical_sha(digest) or proof["file_sha256"]!=digest
            or not canonical_sha(proof["vendor_receipt_sha256"])):
        return None
    try:
        path.lstat()
    except FileNotFoundError:
        return ("RX 500 needs Microsoft Direct3D 12 Agility SDK 1.620.2. "
                f"Review the license and get the official x64 package at {AGILITY_SDK_PACKAGE}. "
                "Copy only build/native/bin/x64/D3D12Core.dll to bin/polaris/D3D12/D3D12Core.dll "
                "in this YAO installation. The launcher verifies the file before starting.")
    except OSError:
        pass
    return None


HOTKEYS = {
    "performance": ("Performance tracker", "F3"),
    "fullscreen": ("Toggle fullscreen", "F11"),
    "camera": ("Vehicle camera auto-center", "F8"),
    "capture": ("Toggle mouse capture", "F9"),
    "sensitivity_down": ("Lower mouse sensitivity", "0xDB"),
    "sensitivity_up": ("Raise mouse sensitivity", "0xDD"),
}

FSR_SCALES = {
    "FSR Native AA": "1.0",
    "FSR Ultra Quality": "0.77",
    "FSR Quality": "0.666667",
    "FSR Balanced": "0.58",
    "FSR Performance": "0.5",
}


CHOICES = dict(
    pol_output=("1280x720","1664x936","1920x1080"),
    pol_scale=("Title 2/3","Title 50%","Title 75%","Title native",*FSR_SCALES),
    pol_card=("Auto", *polaris_cards.CARDS),
    pol_fg=("Off","2x","Adaptive","Squeezer"),
    pol_assistance=("Real Frames Only","Adaptive","2x"),
    pol_target=("30","20","24","25","40","45","50","60"),
    pol_squeeze_factor=("120","105","110","115","125","130","135"),
    pol_cpu_mode=("Auto","Standard","Direct","Hybrid","Limited"),
    pol_cap=("30","20","24","25","40","45","50","60","Uncapped"),
    pol_aim=("Mouse2","Mouse1","Mouse3","Mouse4","Mouse5","Off"),
    pol_fire=("Mouse1","Mouse2","Mouse3","Mouse4","Mouse5","Off"),
    pol_stick=("Mouse3","Mouse1","Mouse2","Mouse4","Mouse5","Off"),
    pol_texture=("Adaptive","256","512","1024","2048","Unrestricted"),
    pol_filter=("Default","2","4","8","16"), pol_bias=("0","-0.75","-0.5","-0.25","0.25","0.5"),
    pol_sharp=("Off","0.15","0.30","0.45","0.60","0.75","0.90"),
    pol_floor=("Off","10","15","20","24","30"),
    pol_lighting=("Auto","0.1","0.25","0.5","1","1.5","2"),
    pol_workers=("Auto","1","2","4","6","8"),
    pol_stage=("Auto","32","64","128","256"), pol_vram=("Auto","2560","3072","3584","4096","5120","5632","6144","6656","7168","7680","10240","12288"),
    pol_stream=("Auto","1024","1536","2048","2560","3072","3584","3977","4096","4608","5120","6144"),
    gpu_choice=("Auto","RX 500","RX 6000"),
    pol_storage=("SSD","HDD"),
    pol_placement=("Standard","B · GPU windows","C · GPU windows and smaller buffers"),
    pol_memory=("Auto","Conservative","Standard"))
DEFAULTS = {k:v[0] for k,v in CHOICES.items()}
DEFAULTS.update({f"pol_hotkey_{action}": key for action, (_,key) in HOTKEYS.items()})
DEFAULTS.update(polaris=False,pol_sun=False,pol_bias="0.5",pol_reuse=True,pol_relay2=False,pol_half_shadow=False,pol_texture="256",pol_scale="Title 50%",pol_cap="Uncapped",pol_warm=True,pol_boost=True,pol_wait_known=False,
                pol_full=False,pol_invert=False,pol_clip=True,pol_native=True,pol_lookup=True,
                pol_detail=True,pol_menu=True,pol_squeeze_population=False,pol_traffic=True,pol_guard=True,pol_isolated_one=False,pol_full_book=False)

def detect(hw):
    import re
    gpu=hw.get("gpu","")
    if re.search(r"\bRX\s*5\d{2}(?!\d)",gpu,re.I):return "RX 500"
    if re.search(r"\bRX\s*6\d{3}(?!\d)",gpu,re.I):return "RX 6000"
    return "Universal"

def plan(hw):
    threads=max(1,hw.get("usable",hw.get("threads",1)))
    cores=min(threads,hw.get("cores",threads))
    ram=hw.get("ramMB",16384)
    vram=hw.get("vramMB",0)
    gpu=max(2048,(vram+63)//64*64-512) if vram else 0
    if detect(hw) == "RX 500" and 0 < vram < 2560:
        gpu=min(vram,max(1024,vram//64*64-512))
    stream=min(5120 if ram>24576 else 3977 if ram>=14000 else 2048,
               max(1024,gpu-2560) if gpu else 2048)
    small=gpu and gpu<5000
    return dict(gpu=gpu,stream=stream,workers=max(1,min(8,cores-1,threads//2,4 if ram<=18432 else 8)),
                preload=min(32,cores,max(1,threads-1)),cores=cores,threads=threads,
                low=ram<=18432,small=bool(small),family=detect(hw))

def recommended(hw, selected="Auto"):
    return {**DEFAULTS, **polaris_cards.preset(hw, selected), "polaris": detect(hw) == "RX 500"}

def assistance(s):
    return s["pol_assistance"] if s["pol_fg"] == "Squeezer" else s["pol_fg"]


def cpu_plan(s, hw, info):
    if not hw.get("zen3"):
        return None
    cores, threads = info["cores"], info["threads"]
    mode = s["pol_cpu_mode"]
    if mode == "Auto":
        if not s["pol_boost"]:
            mode = "Standard"
        else:
            mode = "Hybrid" if cores >= 8 and threads >= 12 and not info["low"] else "Direct"
    available = max(1, threads - (max(2, cores // 3) if mode == "Limited" else 1))
    if assistance(s) in ("Adaptive", "2x"):
        available = max(1, available - 1)
    graphics = min(available, cores, 10)
    if mode in ("Direct", "Limited"):
        graphics = max(1, graphics // 2)
    background = max(1, min(available // (3 if mode == "Hybrid" else 4), 6))
    pipeline = max(1, min(info["workers"], background))
    if mode == "Limited":
        pipeline = min(pipeline, 2)
    return dict(mode=mode, graphics=graphics, background=background, pipeline=pipeline)


def budgets(s,plan):
    gpu=plan["gpu"] if s["pol_vram"]=="Auto" else int(s["pol_vram"])
    if plan["gpu"]:gpu=min(gpu,plan["gpu"])
    stream=plan["stream"] if s["pol_stream"]=="Auto" else int(s["pol_stream"])
    return gpu,min(stream,max(1024,gpu-1536)) if gpu else stream

def hotkey_codes(settings):
    from input_settings import key_label, runtime_vk
    owners = {}
    result = {}
    for action, (label, _) in HOTKEYS.items():
        value = settings[f"pol_hotkey_{action}"]
        code = 0 if value.lower() == "none" else runtime_vk(value)
        if code:
            if code in owners:
                raise ValueError(f"{key_label(value)} is assigned to both {owners[code]} and {label}.")
            owners[code] = label
        result[action] = code
    return result


def arguments(root,s):
    for k,values in CHOICES.items():
        if s[k] not in values:
            raise ValueError("Unknown RX 500 setting: "+k)
    import input_settings as keys
    if s["input_mode"] not in keys.INPUT_MODES:raise ValueError("Unknown input mode")
    for k,(label,_,lo,hi,_) in keys.STICK_SETTINGS.items(): keys.number(s[k],label,lo,hi)
    keys.number(s["controls"]["sensitivity"],"Mouse sensitivity",0.01,100)
    bindings(s)
    hotkey_codes(s)
    return [str(root/"bin"/EXE),"run","--execute","--console","series-s",
            str(Path(s["game_dir"])/"game_scarlett_master.exe")]

def warm_limits(current,free,available,gpu,workers):
    # MiB. Keep space for Windows and paging. Shared driver files predate this run.
    growth=max(0,min(free-2048,(available-1536)//4,(gpu or 4096)//6,1536))
    jobs=min(workers,3,max(1,(available-1536)//2048),max(1,gpu//3072))
    return max(1,current+growth),jobs if growth>=64 else 0

def warm_policy(gpu,workers):
    local=Path(os.environ["LOCALAPPDATA"])
    try:
        cache=local/"AMD"/"DxcCache"
        size=sum(f.stat().st_size for f in cache.iterdir() if f.is_file()) if cache.is_dir() else 0
        return warm_limits(size>>20,shutil.disk_usage(local).free>>20,
                           psutil.virtual_memory().available>>20,gpu,workers)
    except OSError:
        return 1,0

def cache_root(root):
    # Polaris's shader, sampler and warm workers require one root with sibling folders.
    return Path(root)/"cache-polaris-oldwolf035"

def prepare(root,s,tmp,check=False):
    args=arguments(root,s)
    p=root/"bin/polaris"
    scale=s["pol_scale"]
    host_fsr=scale in FSR_SCALES
    fg=assistance(s)
    squeezing=s["pol_fg"]=="Squeezer"
    if not canonical_sha(HASHES.get(AGILITY_CORE)):
        raise RuntimeComponentError(AGILITY_CORE)
    try:
        checked=vendor_prerequisites.check_polaris(root,HASHES,host_fsr)
    except vendor_prerequisites.PrerequisiteBlocked as error:
        raise RuntimeComponentError(error.component.removeprefix('bin/polaris/'),str(error)) from None
    for name,digest in HASHES.items():
        if name in checked or name == AMD_FRAMEGEN_DLL or (name == HOST_UPSCALER_DLL and not host_fsr):
            continue
        f=p/name
        if not f.is_file():
            guidance=missing_agility_guidance(f,digest) if name==AGILITY_CORE else None
            raise RuntimeComponentError(name,guidance)
        if hashlib.sha256(f.read_bytes()).hexdigest()!=digest:
            raise RuntimeComponentError(name)
    profile=json.loads((p/"profile.json").read_text())
    v=profile["base"]
    cache=cache_root(tmp if check else root)
    pipelines=cache/"pipelines"
    pipelines.mkdir(parents=True,exist_ok=True)
    seed=pipelines/"early-pipelines.txt"
    # Keep learned keys. A copied or empty cache can lack the bundled list.
    bundled=(p/"rx580"/seed.name).read_text(encoding="utf-8-sig").splitlines()
    existing=seed.read_text(encoding="utf-8-sig").splitlines() if seed.exists() else []
    combined=list(dict.fromkeys(existing+bundled))
    if existing!=combined or (seed.exists() and seed.read_bytes().startswith(b"\xef\xbb\xbf")):
        pending=seed.with_suffix(".yao-tmp")
        pending.write_text("\n".join(combined)+"\n",encoding="ascii")
        pending.replace(seed)
    skip=Path(tmp)/"skip.txt"
    skip.write_text("".join("%0\n"+(p/"rx580/skip"/("skip_"+group+".txt")).read_text(encoding="utf-8-sig")+"\n"
                            for group in profile["groups"]),encoding="utf-8")
    if s["pol_lighting"]!="Auto":
        with skip.open("a",encoding="utf8") as f:f.write("@ambient="+s["pol_lighting"]+"\n")
    bind=Path(tmp)/"bindings.ini"
    bind.write_text(bindings(s),encoding="ascii")
    import native, input_settings as keys
    hw=native.hardware()
    info=plan(hw)
    gpu,stream=budgets(s,info)
    mem=psutil.virtual_memory().total
    low=s["pol_memory"]=="Conservative" or (s["pol_memory"]=="Auto" and mem<=18*2**30)
    v.update(WINDOW_TITLE=f"YAO | {NAME}",DATA_DIR=(Path(tmp) if check else root)/"data",CACHE_DIR=cache,
             SKIP_FILE=skip, PATCH=",".join(x for group in profile["patches"][:3 if s["pol_sun"] else 4] for x in group),
             XMA_PRIORITY=1,XMA_REFILL=1,BOOT_WARM=0,RECOMP=0,
             EARLY_PIPELINES=0,BOOT_WAIT_CREATED=0,BOOT_QUIET_MS=20000,
             OUTPUT=s["pol_output"],
             FRAME_INTERVAL_MS="0" if s["pol_cap"]=="Uncapped" else "%.6f"%(1000/int(s["pol_cap"])))
    if s["pol_boost"]:
        v.update(WRITE_SITES=p/"rx580/write-sites.txt",FPS_WAVE=1,TEXPAR=1,KEEP_REF_LOCAL=1,FLIGHT_PACE=1)
        if info["threads"]>=12:
            v["TITLE_PRIORITY_MAX"]=1
    else:
        v.update(FPS_WAVE=0)
    hdd=s["pol_storage"]=="HDD"
    v.update(DSTORAGE_IO="one" if hdd else "handles",DSTORAGE_WORKERS=1 if hdd else 4,
             DSTORAGE_STAGING_MB=128 if low or hdd else 256)
    if low:
        v.update(DYNAMIC_SLOTS=262144,TEXTURE_STAGE_MB=64,CARD_BUFFERS_MB=128,
                 WINDOW_IDLE_MS=1500,SEND_SPARE_MB=16,L0_MAX_MB=2048)
    c,t=info["cores"],info["threads"]
    if s["pol_boost"]:
        v.update(THIN_THREADS=min(c,10),LAND_THREADS=max(1,min(c//3,4)),
            MAP_THREADS=max(1,min(t//3,8)),WIDE_THREADS=max(1,min(t//4,6)),
            UNDER_THREADS=max(1,min(t//3,8)),VIEW_THREADS=max(1,min(t//4,6)),
            RECORD_THREADS=max(1,min(t//3,8)),UPLOAD_THREADS=max(1,min(c//3,3)),
            PIPELINE_SCREEN_WORKERS=max(1,min(c//3,3)),DSTORAGE_WORKERS=1 if hdd else max(1,min(t//3,8)))
    v.update(PIPELINE_WORKERS=info["workers"],TEXTURE_BUDGET_MB=stream)
    cpu=cpu_plan(s,hw,info)
    if cpu:
        mode=cpu["mode"]
        g,b=cpu["graphics"],cpu["background"]
        v.update(FPS_WAVE_CPU=int(mode in ("Direct","Hybrid")),
                 FPS_WAVE_GPU=int(mode == "Hybrid"),
                 THIN_THREADS=g,LAND_THREADS=min(g,b),MAP_THREADS=b,WIDE_THREADS=b,
                 UNDER_THREADS=b,VIEW_THREADS=b,RECORD_THREADS=b,UPLOAD_THREADS=min(b,3),
                 PIPELINE_WORKERS=cpu["pipeline"],PIPELINE_SCREEN_WORKERS=min(b,3),
                 DSTORAGE_WORKERS=1 if hdd else min(b,4))
        if mode=="Limited":
            v.pop("TITLE_PRIORITY_MAX",None)
    if gpu:v["VRAM_BUDGET_MB"]=gpu
    if info["small"]:v.update(CARD_BUFFERS_MB=128,TEXTURE_STAGE_MB=64)
    # Reuse only covering buffer ranges. Leave transfer ordering independent.
    v["WINDOW_REUSE"]=int(s["pol_reuse"])
    v["HALF_SHADOW"]=int(s["pol_half_shadow"])
    if s["pol_relay2"]:
        v.update(RELAY=2,CARD_STEPS=2,FILL_TITLE=1)
    if s["pol_placement"]!="Standard":
        if info["family"]!="RX 500" or gpu<7000:
            raise ValueError("Experimental GPU memory modes need an RX 500 with a 7 GB or larger budget. Select Standard.")
        v["CARD_WINDOWS_MB"]=512
        if s["pol_placement"].startswith("C"):
            v["CARD_BUFFERS_MIN_KB"]=256
            v["CARD_BUFFERS_MB"]=min(512,int(v["CARD_BUFFERS_MB"]))
    env={k:x for k,x in os.environ.items() if not k.upper().startswith(("VICTORY_","LARP_","YAO_"))}
    v.update(MNK_BINDINGS=bind,CONTROLS=keys.INPUT_MODES[s["input_mode"]] or "auto",
             NATIVE_MOUSE=int(s["pol_native"]),MOUSE_INVERT_Y=int(s["pol_invert"]),MOUSE_CLIP=int(s["pol_clip"]),
             MOUSE_SENS=float(s["controls"]["sensitivity"])*(0.0015 if s["pol_native"] else 1.0),
             SHADOW_MRU=int(s["pol_lookup"]),MIP_BIAS=s["pol_bias"])
    for k in keys.STICK_SETTINGS:env["YAO_"+k.upper()]=s[k]
    if not s["pol_detail"]:
        v["PATCH"]=",".join(profile["patches"][0]+([] if s["pol_sun"] else profile["patches"][3]))
    for field,option in (("texture","TEXTURE_MAX"),("filter","ANISO"),("sharp","SHARPEN"),
                         ("workers","PIPELINE_WORKERS"),("stage","TEXTURE_STAGE_MB")):
        value=s["pol_"+field]
        if squeezing and field=="texture":
            continue
        if value not in ("Adaptive","Auto","Default","Off"):
            v[option]="0" if value=="Unrestricted" else value
    cap, jobs = warm_policy(gpu,int(v["PIPELINE_WORKERS"]))
    v["DXCACHE_CAP_MB"]=cap
    v["DAWN_PREPLAY_JOBS"]=jobs
    if host_fsr:
        v.update(OUTPUT="1920x1080",UPSCALER=7,FFX_SCALE=FSR_SCALES[scale],FIDELITYFX_DIR=p/"fidelityfx")
        env["YAO_POLARIS_FSR_HOST"]="1"
    elif scale != "Title 2/3":
        v["RENDER_SCALE"]={"Title 50%":"0.5","Title 75%":"0.75","Title native":"1.0"}[scale]
    if v["OUTPUT"]=="1280x720":
        v["UI_PLANE_720"]=1
    if fg in ("2x","Adaptive"):
        v.update(IGPU_FG=2,IGPU_FG_DEVICE="same",IGPU_FG_MIN_FPS="0" if s["pol_floor"]=="Off" else s["pol_floor"])
    if squeezing or fg=="Adaptive":
        target=int(s["pol_target"])
        if s["pol_cap"]!="Uncapped":
            target=min(target,int(s["pol_cap"]))
        v.update(DAWN_TARGET=target,DAWN_SQUEEZER=int(squeezing),DAWN_ADAPTIVE_FG=int(fg=="Adaptive"))
    if squeezing:
        env.update(YAO_SQUEEZER="all",YAO_SQUEEZE_FACTOR=s["pol_squeeze_factor"])
        if s["pol_squeeze_population"] and s["pol_menu"]:
            env["YAO_SQUEEZER_POPULATION"]="1"
    if s["pol_menu"]:
        menu=root/"bin/menu"
        for name in ("shvi/shvi_core.dll","shvi/plugins/trainer.asi"):
            if not (menu/name).is_file():
                raise ValueError("Incomplete YAO menu package")
        v.update(SCRIPTHOOK=1,SCRIPTHOOK_DIR=menu)
    v.update({"DAWN_KEY_"+action.upper(): code for action,code in hotkey_codes(s).items()})
    env.update({"VICTORY_"+k:str(x) for k,x in v.items()})
    return args,env

def watch(proc,stop,report,guard,folder):
    # Watch the launched process only. Low free RAM alone is common with disk paging.
    try:
        game=psutil.Process(proc.pid)
        pressure=0
        while not stop.wait(2) and proc.poll() is None:
            status=(ctypes.c_ulonglong*8)()
            status[0]=ctypes.sizeof(status)
            if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
                return
            pressure=pressure+1 if status[4]<1024**3 or status[2]<384*1024**2 else 0
            memory=game.memory_info()
            try:
                with (folder/f"polaris-{proc.pid}-memory.csv").open("a",encoding="ascii") as out:
                    if not out.tell():
                        print("unix_s,working_set_bytes,private_commit_bytes,available_ram_bytes,available_commit_bytes",file=out)
                    print(int(__import__("time").time()),memory.rss,memory.private,status[2],status[4],sep=",",file=out)
            except OSError:
                pass
            if guard and (pressure>=3 or memory.private>27*1024**3):
                report("The RX 500 runtime stopped due to memory pressure.")
                if proc.poll() is None:
                    proc.terminate()
                return
    except (OSError,psutil.Error):
        return
def live(path, settings, params):
    choices={"fg":("","1","2"),"texmax":("","256","512","1024","2048"),
             "ambient":("","0.1","0.25","0.5","1","1.5","2")}
    if set(params)!=set(choices) or any(params[k] not in v for k,v in choices.items()):
        raise ValueError("Invalid live RX 500 setting.")
    if settings["pol_fg"]=="Squeezer" and params["texmax"]:
        raise ValueError("Squeezer is managing streamed texture detail in this session.")
    if params["fg"]=="2" and assistance(settings) not in ("2x","Adaptive"):
        raise ValueError("Start with the higher FG multiplier first.")
    original=path.read_text(encoding="utf8")
    lines=[l for l in original.splitlines() if l.partition("=")[0] not in {"@"+k for k in choices}]
    if not params["ambient"] and settings["pol_lighting"]!="Auto":
        params={**params,"ambient":settings["pol_lighting"]}
    lines.extend("@"+k+"="+v for k,v in params.items() if v)
    pending=path.with_suffix(".pending")
    pending.write_text("\n".join(lines)+"\n",encoding="utf8")
    pending.replace(path)
    return {"ok":True}

def progress(path):
    if path.with_name("isolated-warm.txt").exists():
        return dict(state="isolated",made=0,total=0,pending=0,capped=False)
    try:
        raw=path.with_name("pipeprep.txt").read_text(encoding="utf8")
        data=dict(row.split("=",1) for row in raw.splitlines() if "=" in row)
        if data.get("state") not in ("waiting","background","done","idle"):return None
        return dict(state=data["state"],made=int(data["made"]),total=int(data["total"]),
                    pending=int(data["pending"]),capped=data.get("capped")=="1")
    except (OSError,ValueError,KeyError):
        return None
