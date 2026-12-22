"""Windows hardware identification and COM file chooser. Called by guided.py."""
import ctypes as c
from ctypes import wintypes as w
import os
import platform
import uuid
import winreg

import psutil

GUID = c.c_ubyte * 16

def guid(value):
    return GUID.from_buffer_copy(uuid.UUID(value).bytes_le)


def invoke(interface, slot, *types, result=c.c_long):
    address = c.cast(interface, c.POINTER(c.POINTER(c.c_void_p))).contents[slot]
    method = c.WINFUNCTYPE(result, c.c_void_p, *types)(address)
    return lambda *args: method(interface, *args)


def release(ptr):
    if ptr:
        invoke(ptr, 2, result=w.ULONG)()


def check(hr):
    if hr < 0:
        raise OSError(f'Windows returned HRESULT 0x{hr & 0xffffffff:08x}')


def choose(key):
    """IFileOpenDialog on a fresh request thread, initialized as an STA."""
    ole = c.WinDLL("ole32")
    check(ole.CoInitializeEx(None, 2))
    dialog, item, path = c.c_void_p(), c.c_void_p(), c.c_void_p()
    titles = {
        "mod": "Import a ScriptHook VI plugin (.zip or .asi)",
        "game_dir": "Choose the folder containing game_scarlett_master.exe",
        "pipeline_path": "Choose a pipeline cache folder",
        "shader_path": "Choose a cache root for the shaders subfolder",
    }
    try:
        check(ole.CoCreateInstance(guid("DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7"), None, 1,
                                   guid("D57C7288-D4AD-4768-BE02-9D969532D960"), c.byref(dialog)))
        flags = w.DWORD()
        check(invoke(dialog, 10, c.POINTER(w.DWORD))(c.byref(flags)))
        # Filesystem only, existing paths, no change of current directory.
        flags.value |= 0x40 | 0x800 | 0x8
        if key!="mod":flags.value |= 0x20
        check(invoke(dialog, 9, w.DWORD)(flags))
        check(invoke(dialog, 17, w.LPCWSTR)(titles[key]))
        owner = c.WinDLL("user32").GetForegroundWindow
        owner.restype = w.HWND
        hr = invoke(dialog, 3, w.HWND)(owner())
        if hr & 0xffffffff == 0x800704c7:
            return None
        check(hr)
        check(invoke(dialog, 20, c.POINTER(c.c_void_p))(c.byref(item)))
        check(invoke(item, 5, w.DWORD, c.POINTER(c.c_void_p))(0x80058000, c.byref(path)))
        return c.wstring_at(path)
    finally:
        if path:
            ole.CoTaskMemFree(path)
        release(item)
        release(dialog)
        ole.CoUninitialize()


class AdapterDesc(c.Structure):
    _fields_ = [('name', w.WCHAR * 128), ('vendor', w.UINT), ('device', w.UINT),
                ('subsys', w.UINT), ('revision', w.UINT), ('video', c.c_size_t),
                ('system', c.c_size_t), ('shared', c.c_size_t), ('luid', w.DWORD * 2),
                ('flags', w.UINT)]


def adapters():
    """Use the DXGI 64-bit dedicated memory count, not AdapterRAM's 32-bit field."""
    factory = c.c_void_p()
    dxgi = c.WinDLL("dxgi")
    check(dxgi.CreateDXGIFactory1(guid("770AAE78-F26F-4DBA-A829-253C83D1B387"), c.byref(factory)))
    devices = []
    try:
        for i in range(64):
            adapter = c.c_void_p()
            hr = invoke(factory, 12, w.UINT, c.POINTER(c.c_void_p))(i, c.byref(adapter))
            if hr & 0xffffffff == 0x887a0002:
                break
            check(hr)
            try:
                d = AdapterDesc()
                check(invoke(adapter, 10, c.POINTER(AdapterDesc))(c.byref(d)))
                if d.flags & 2 == 0:
                    devices.append((d.video, d.name.strip()))
            finally:
                release(adapter)
    finally:
        release(factory)
    return devices


def is_zen3(vendor, identifier):
    import re
    match = re.search(r"\bFamily (\d+) Model (\d+)\b", identifier, re.I)
    if vendor != "AuthenticAMD" or not match:
        return False
    family, model = (int(value) for value in match.groups())
    # AMD Family 19h: Milan, Vermeer, Chagall, Cezanne and Barcelo.
    return family == 0x19 and any(
        first <= model <= last
        for first, last in ((0x00, 0x0F), (0x20, 0x2F), (0x30, 0x3F), (0x50, 0x5F))
    )


def hardware():
    cpu = platform.processor()
    zen3 = False
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r'HARDWARE\DESCRIPTION\System\CentralProcessor\0') as key:
            cpu = winreg.QueryValueEx(key, 'ProcessorNameString')[0].strip()
            zen3 = is_zen3(winreg.QueryValueEx(key, 'VendorIdentifier')[0],
                           winreg.QueryValueEx(key, 'Identifier')[0])
    except OSError:
        pass
    try:
        devices = adapters()
    except OSError:
        devices = []
    dedicated, name = max(devices, key=lambda d: d[0], default=(None, 'Unavailable'))
    u = c.WinDLL('user32')
    awareness = getattr(u, 'SetThreadDpiAwarenessContext', None)
    previous = None
    if awareness:
        awareness.restype, awareness.argtypes = c.c_void_p, [c.c_void_p]
        previous = awareness(-4)
    try:
        width, height = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
    finally:
        if previous:
            awareness(previous)
    size = c.c_uint64()
    ram = (size.value * 1024 if c.WinDLL("kernel32").GetPhysicallyInstalledSystemMemory(c.byref(size))
           else psutil.virtual_memory().total)
    try:
        usable=len(psutil.Process().cpu_affinity())
    except (AttributeError,psutil.Error,OSError):
        usable=os.cpu_count() or 1
    return dict(cpu=cpu, zen3=zen3, threads=os.cpu_count() or 1, gpu=name,
                cores=psutil.cpu_count(logical=False) or usable, usable=usable,
                ramMB=psutil.virtual_memory().total//2**20,vramMB=(dedicated or 0)//2**20,
                vram=f"{dedicated / 2**20:,.0f} MiB" if dedicated is not None else 'Unavailable',
                ram=f'{ram / 2**30:g} GiB', display=f"{width} × {height}",
                os=f"Windows {platform.release()} ({platform.version()})")

