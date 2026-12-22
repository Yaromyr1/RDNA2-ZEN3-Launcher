"""Conservative starting profiles for PolarisDawn1, without FPS predictions."""
import re

CARDS = (
    "RX 540", "RX 540X", "RX 550", "RX 550X", "RX 560D", "RX 560", "RX 560X",
    "RX 570", "RX 570X", "RX 580 2048SP", "RX 580", "RX 580X", "RX 590 GME", "RX 590",
)

_FULL = {"RX 580", "RX 580X", "RX 590 GME", "RX 590"}


def detect(hw):
    name = str(hw.get("gpu") or "").upper()
    match = re.search(r"\bRX\s*(5\d\d)([DX])?\s*(2048\s*SP|GME)?\b", name)
    if not match or re.search(r"\d\s*/\s*(?:RX\s*)?5\d\d", name):
        return ""
    sku, suffix, variant = match.groups()
    key = "RX " + sku + (suffix or "")
    if variant:
        key += " " + variant.replace(" ", "")
    return key if key in CARDS else ""


def preset(hw, selected="Auto"):
    detected = detect(hw)
    model = detected if selected == "Auto" else selected
    # Treat ambiguous or unmeasured memory variants conservatively.
    vram = (hw.get("vramMB") or 0) if model and model == detected else 0
    ample = vram >= 6144 or (not vram and model in {"RX 590 GME", "RX 590"})
    texture = "512" if ample and model in _FULL else "256"
    scale = "Title 2/3" if ample and model in _FULL else "Title 50%"
    return dict(pol_scale=scale, pol_output="1280x720", pol_texture=texture,
                pol_cap="Uncapped", pol_sun=False,
                pol_detail=True, pol_sharp="Off", pol_bias="0.5")


def presets(hw):
    return {name: preset(hw, name) for name in ("Auto", *CARDS)}
