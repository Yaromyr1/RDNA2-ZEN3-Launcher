"""Brand the owned launcher app window without affecting normal browser tabs."""
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import subprocess
import sys
import uuid

user = c.WinDLL("user32", use_last_error=True)
user.LoadImageW.argtypes = [w.HINSTANCE,w.LPCWSTR,w.UINT,c.c_int,c.c_int,w.UINT]
user.LoadImageW.restype = w.HANDLE
user.GetWindowThreadProcessId.argtypes = [w.HWND,c.POINTER(w.DWORD)]
user.SendMessageTimeoutW.argtypes = [w.HWND,w.UINT,w.WPARAM,w.LPARAM,w.UINT,w.UINT,c.POINTER(c.c_size_t)]
user.SendMessageTimeoutW.restype = w.LPARAM
user.DestroyIcon.argtypes = [w.HANDLE]

class Key(c.Structure):
    _fields_ = [('fmtid',c.c_ubyte*16),('pid',w.DWORD)]

class Value(c.Structure):
    _fields_ = [('type',w.WORD),('padding',w.WORD*3),('string',w.LPWSTR),('unused',c.c_void_p)]

def set_taskbar(hwnd, root, icon):
    """Set relaunch properties before assigning the app ID for this HWND."""
    shell = c.WinDLL('shell32')
    iid = uuid.UUID('886d8eeb-8cf2-4446-8d02-cdba1dbdcf99').bytes_le
    store = c.c_void_p()
    get = shell.SHGetPropertyStoreForWindow
    get.argtypes = [w.HWND,c.c_char_p,c.POINTER(c.c_void_p)]
    if get(hwnd,iid,c.byref(store)) < 0 or not store.value:
        return False
    table = c.cast(store,c.POINTER(c.POINTER(c.c_void_p))).contents
    release = c.WINFUNCTYPE(w.ULONG,c.c_void_p)(table[2])
    try:
        put = c.WINFUNCTYPE(c.c_long,c.c_void_p,c.POINTER(Key),c.POINTER(Value))(table[6])
        fmt = (c.c_ubyte*16).from_buffer_copy(uuid.UUID('9f4c2855-9f79-4b39-a8d0-e1d42de1d5f3').bytes_le)
        command = subprocess.list2cmdline([sys.executable,'--root',str(root)])
        for pid,text in [(2,command),(3,str(icon)+',0'),(4,'YAO Launcher'),(5,'YAO.Zen3.RDNA2.Launcher')]:
            key=Key(fmt,pid)
            val=Value(type=31,string=text)
            if put(store,c.byref(key),c.byref(val))<0:
                return False
        return True
    finally:
        release(store)

class WindowIcons:
    def __init__(self, root, bundled):
        self.root=root
        installed=root/'bin'/'yao-satin.ico'
        self.path=installed if installed.is_file() else bundled
        self.handles=[]
        self.bound=None

    def apply(self, hwnd, pid):
        owner=w.DWORD()
        user.GetWindowThreadProcessId(hwnd,c.byref(owner))
        if owner.value!=pid:
            return
        if not self.handles:
            for x,y in [(49,50),(11,12)]:
                handle=user.LoadImageW(None,str(self.path),1,user.GetSystemMetrics(x),user.GetSystemMetrics(y),0x10)
                self.handles.append(handle)
        if self.bound!=hwnd and getattr(sys,'frozen',False):
            set_taskbar(hwnd,self.root,self.path)
            self.bound=hwnd
        for kind,handle in enumerate(self.handles):
            if not handle:
                continue
            current=c.c_size_t()
            # Some browser hosts restore their own icon after page navigation.
            if user.SendMessageTimeoutW(hwnd,0x7f,kind,0,2,50,c.byref(current)) and current.value!=handle:
                user.SendMessageTimeoutW(hwnd,0x80,kind,handle,2,50,c.byref(current))

    def close(self):
        for handle in self.handles:
            if handle:
                user.DestroyIcon(handle)
        self.handles.clear()
