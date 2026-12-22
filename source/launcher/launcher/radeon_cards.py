"""RX 6000 setup choices. These values never enable adapter-specific code."""
import re

# Relative raster throughput, output, FSR quality and object range.
# Rounded desktop weights primarily follow Tom's Hardware's 2022-24
# raster hierarchy relative to RX 6600. Mobile, OEM and GRE weights
# are conservative approximations, not measurements of this runtime.
_DESKTOP = {
    "6300": (.22, "720p", "ultra-performance", 0),
    "6400": (.37, "720p", "performance", 0),
    "6500": (.40, "720p", "performance", 0),
    "6500 XT": (.47, "720p", "balanced", 0),
    "6600": (1., "1080p", "quality", 0),
    "6600 XT": (1.15, "1080p", "quality", 1),
    "6650 XT": (1.19, "1080p", "quality", 1),
    "6700": (1.32, "1080p", "ultra-quality", 1),
    "6700 XT": (1.52, "1440p", "balanced", 1),
    "6750 GRE 10 GB": (1.32, "1080p", "ultra-quality", 1),
    "6750 GRE 12 GB": (1.48, "1440p", "balanced", 1),
    "6750 XT": (1.58, "1440p", "balanced", 2),
    "6800": (1.76, "1440p", "quality", 2),
    "6800 XT": (1.88, "1440p", "quality", 3),
    "6900 XT": (1.91, "1440p", "quality", 3),
    "6950 XT": (2.00, "1440p", "ultra-quality", 3),
}
_MOBILE = {
    "6300M": (.20, "720p", "ultra-performance", 0),
    "6450M": (.32, "720p", "performance", 0),
    "6500M": (.39, "720p", "performance", 0),
    "6550M": (.44, "720p", "balanced", 0),
    "6600M": (.87, "1080p", "balanced", 0),
    "6650M": (.94, "1080p", "balanced", 0),
    "6650M XT": (1.03, "1080p", "quality", 0),
    "6700M": (1.14, "1080p", "quality", 1),
    "6800M": (1.36, "1080p", "ultra-quality", 1),
    "6850M XT": (1.48, "1440p", "balanced", 1),
    "6550S": (.41, "720p", "performance", 0),
    "6600S": (.72, "936p", "balanced", 0),
    "6700S": (.91, "1080p", "balanced", 0),
    "6800S": (1.05, "1080p", "quality", 0),
}
CARDS = {"RX " + sku: dict(speed=speed, mobile=sku in _MOBILE,
                            resolution=res, fsr=fsr, distance=distance)
         for sku, (speed, res, fsr, distance) in (_DESKTOP | _MOBILE).items()}


def detect(hw):
    text = str(hw.get("gpu") or "").upper()
    match = re.search(r"\bRX\s*(6\d{3}[MS]?)\s*(XT|GRE)?\b", text)
    if not match:
        return ""
    key = "RX " + match[1] + (" " + match[2] if match[2] else "")
    if key == "RX 6750 GRE":
        mb = hw.get("vramMB") or 0
        if not mb:
            return ""
        key += " 12 GB" if mb >= 11264 else " 10 GB"
    return key if key in CARDS else ""


def presets(stock, distances):
    labels = {v: k for k, v in distances.items()}
    return {name: dict(stock, profile="Series S", resolution=spec["resolution"],
                       fsr=spec["fsr"], sharpening="0.6",
                       object_detail=labels[("0.25", "0.5", "0.75", "1")[spec["distance"]]])
            for name, spec in CARDS.items()}

