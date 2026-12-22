"""Session-only processor selection for YAO on uniform, paired SMT cores."""
import ctypes as ct
from ctypes import wintypes
import struct

import psutil


def core_pairs():
    """Read RelationProcessorCore records with one GROUP_AFFINITY on x64."""
    query = ct.WinDLL("kernel32").GetLogicalProcessorInformationEx
    query.argtypes = [wintypes.DWORD, ct.c_void_p, ct.POINTER(wintypes.DWORD)]
    query.restype = wintypes.BOOL
    size = wintypes.DWORD()
    query(0, None, ct.byref(size))
    record = struct.Struct("<IIBB20xHQH6x")
    if not 0 < size.value <= 65536 or ct.sizeof(ct.c_void_p) != 8:
        return []
    data = ct.create_string_buffer(size.value)
    if not query(0, data, ct.byref(size)) or size.value % record.size:
        return []
    cores, classes = [], set()
    for kind, length, _, efficiency, groups, mask, group in record.iter_unpack(data.raw[:size.value]):
        if kind or length != record.size or groups != 1 or group:
            return []
        cores.append(mask)
        classes.add(efficiency)
    return cores if len(classes) == 1 else []


def balanced_mask(cores, allowed):
    """Keep all physical cores, leaving alternate SMT siblings available to Windows."""
    if len(cores) < 8:
        return 0
    used = mask = 0
    for index, pair in enumerate(cores):
        if pair.bit_count() != 2 or pair & used or pair & allowed != pair:
            return 0
        used |= pair
        mask |= (pair & -pair) if index % 2 else pair
    return mask if used == allowed and mask < 1 << 63 else 0


def available_mask():
    try:
        allowed = sum(1 << n for n in psutil.Process().cpu_affinity())
        return balanced_mask(core_pairs(), allowed)
    except (AttributeError, OSError, psutil.Error):
        return 0


def apply(script, mask):
    """Apply only to the runtime child, including each garage relaunch."""
    param = "[switch]$TestWindowed,"
    start = "$null = $p.Handle"
    if not mask or script.count(param) != 1 or script.count(start) != 1:
        raise ValueError("This runtime cannot use the selected CPU mode. Turn off Lower CPU usage.")
    block = """
if ($LowerCpuUsage) {
    try {
        $cpuMask = [long]$env:YAO_GAME_CPU_MASK
        if (($p.ProcessorAffinity.ToInt64() -band $cpuMask) -ne $cpuMask) {
            throw 'The available processors changed.'
        }
        $p.ProcessorAffinity = [IntPtr]$cpuMask
        Write-Host "Lower CPU usage enabled for game process $($p.Id)"
    } catch {
        Write-Warning "Lower CPU usage unavailable. Keeping the current processor assignment. $_"
    }
}
"""
    return (script.replace(param, "[switch]$LowerCpuUsage,\n    " + param)
            .replace(start, start + block.replace("$env:YAO_GAME_CPU_MASK", str(int(mask)))))
