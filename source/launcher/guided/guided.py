"""Local-only YAO guided UI. The native API requires the private session capability."""
from __future__ import annotations

import argparse
from contextlib import contextmanager
import ctypes
from ctypes import wintypes as w
import hashlib
import http.server
import json
import mmap
import os
from pathlib import Path
import psutil
import secrets
import subprocess as sp
import sys
import threading
import time
import webbrowser

from backend import Backend
from window_icons import WindowIcons

APP = "YAO Launcher 1.1"
UI = Path(__file__).resolve().parent/"ui"
BRIDGE = br"""(() => {
 const key='yao-session', capability=location.hash.slice(1)||sessionStorage.getItem(key);
 if (location.hash) {
   sessionStorage.setItem(key,capability);
   history.replaceState(null,'',location.pathname);
 }
 window.yao=async(method,params={})=>{
   const r=await fetch('/api',{method:'POST',cache:'no-store',credentials:'omit',
      headers:{'Content-Type':'application/json','X-YAO-Token':capability||''},
      keepalive:method==='depart',body:JSON.stringify({method,params})});
   const data=await r.json();
   if(!r.ok||data.error) throw Error(data.error||'Connection failed. Reopen YAO.');
   return data.result;
 };
 // A refresh immediately reattaches. Closing a tab releases only its server.
 const page=crypto.randomUUID();
 const signal=method=>window.yao(method,{page}).catch(()=>{});
 signal('attach');
 addEventListener('pagehide',()=>signal('depart'));
 addEventListener('pageshow',()=>signal('attach'));
 setInterval(()=>signal('ping'),45000);
})();"""


class Server(http.server.ThreadingHTTPServer):
    allow_reuse_address=False
    daemon_threads=True

    def __init__(self,backend,port=0):
        super().__init__(('127.0.0.1',port), Handler)
        self.backend=backend
        self.token=secrets.token_urlsafe(32)
        self.host='127.0.0.1:'+str(self.server_port)
        self.origin="http://"+self.host
        self.url=self.origin+"/#"+self.token
        self.last=time.monotonic()
        self.closing=threading.Event()
        self.page=None
        self.departed=None


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self,*args):
        pass

    def setup(self):
        super().setup()
        self.connection.settimeout(10)

    def send(self,status,body,mime="application/json"):
        if isinstance(body,dict):
            body=json.dumps(body,ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header('Content-Type',mime+'; charset=utf-8')
        self.send_header('Content-Length',str(len(body)))
        self.send_header('Cache-Control','no-store')
        self.send_header('Referrer-Policy','no-referrer')
        self.send_header('X-Content-Type-Options','nosniff')
        self.send_header('X-Frame-Options','DENY')
        self.send_header('Cross-Origin-Resource-Policy','same-origin')
        self.send_header('Content-Security-Policy',
            "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; "
            "script-src 'self'; connect-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.headers.get_all("Host")!=[self.server.host]:
            return self.send(403,{"error":"Local access only."})
        route=self.path.partition('?')[0]
        if route=='/bridge.js':
            return self.send(200,BRIDGE,"text/javascript")
        if route=="/":
            route="/index.html"
        mime={"/guide.css":"text/css","/help.js":"text/javascript","/index.html":"text/html",
              "/launcher.js":"text/javascript","/squeezer-curve.js":"text/javascript","/style.css":"text/css","/yao.png":"image/png",
              "/favicon.ico":"image/x-icon","/setup-banner.png":"image/png","/vice-sunset.png":"image/png"}.get(route)
        if not mime:
            return self.send(404,{"error":"File not found."})
        try:
            body=(UI/("yao.ico" if route=="/favicon.ico" else route[1:])).read_bytes()
        except OSError:
            return self.send(404,{"error":"Launcher UI is missing."})
        self.send(200,body,mime)

    def do_POST(self):
        server=self.server
        if (self.path!='/api' or self.headers.get_all('Host')!=[server.host] or
            self.headers.get_all('Origin')!=[server.origin] or self.headers.get_content_type()!='application/json'
            or not secrets.compare_digest(self.headers.get('X-YAO-Token','').encode(),server.token.encode())):
            return self.send(403,{"error":"Reopen YAO to start a new session."})
        try:
            count=int(self.headers.get('Content-Length','0'))
            if not 0<count<=65536:
                return self.send(413,{'error':'Invalid request size.'})
            payload=json.loads(self.rfile.read(count))
            if not isinstance(payload,dict) or not isinstance(payload.get('params',{}),dict):
                raise ValueError('Invalid request.')
            method=payload.get('method')
            server.last=time.monotonic()
            if method in {"attach","depart"}:
                ident=payload.get("params",{}).get("page")
                if not isinstance(ident,str):
                    raise ValueError("Missing window ID.")
                if method=="attach":
                    server.page=ident
                    server.departed=None
                elif ident==server.page:
                    server.departed=time.monotonic()
                return self.send(200,{"result":{}})
            if method=="close":
                self.send(200,{'result':{}})
                server.closing.set()
                return
            response=server.backend.request(method,payload.get('params',{}))
            self.send(200,{'result':response})
        except (ValueError,TypeError,KeyError,OSError,RuntimeError) as err:
            self.send(400,{"error":str(err) or "Invalid request."})


def default_root():
    if os.getenv('YAO_RUNTIME_ROOT'):
        return Path(os.environ['YAO_RUNTIME_ROOT'])
    adjacent=Path(sys.executable if getattr(sys,"frozen",False) else __file__).resolve().parent
    if getattr(sys,"frozen",False) or (adjacent/"bin/launch.ps1").is_file():
        return adjacent
    return Path(os.environ["LOCALAPPDATA"])/"Programs/YAO Launcher 1.1"


def browser(url,root):
    for install in ("ProgramFiles(x86)","ProgramFiles"):
        folder=os.getenv(install)
        if not folder:
            continue
        for browser_name in ("Microsoft/Edge/Application/msedge.exe","Google/Chrome/Application/chrome.exe"):
            exe=Path(folder)/browser_name
            if exe.is_file():
                profile=root/"data"/"Launcher"/"Browser"
                return sp.Popen([str(exe),"--app="+url,"--user-data-dir="+str(profile),
                     "--disable-gpu","--no-first-run","--disable-background-mode","--no-default-browser-check",
                     "--disable-extensions","--window-size=1320,900"])
    if not webbrowser.open(url):
        raise RuntimeError("Install Microsoft Edge or configure a default browser.")


def relaunched_browser(url,root):
    # Edge can restart itself after startup. Match only the isolated app instance
    # with the exact launch capability, never a regular browser window.
    profile = root/"data"/"Launcher"/"Browser"
    for p in psutil.process_iter(["name"]):
        if (p.info["name"] or "").lower() not in ("msedge.exe", "chrome.exe"):
            continue
        try:
            args = p.cmdline()
            if "--app="+url in args and "--user-data-dir="+str(profile) in args:
                return p.pid
        except psutil.Error:
            pass
    return None


def app_window(pid):
    """Watch the owned app window independently of browser idle processes.
    A minimized window remains visible to Windows. No other process is closed.
    """
    user=ctypes.WinDLL("user32")
    user.GetWindowThreadProcessId.argtypes=[w.HWND,ctypes.POINTER(w.DWORD)]
    user.GetWindowTextW.argtypes=[w.HWND,w.LPWSTR,ctypes.c_int]
    user.IsWindowVisible.argtypes=[w.HWND]
    found=[]
    @ctypes.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
    def visit(hwnd,_):
        owner=w.DWORD()
        user.GetWindowThreadProcessId(hwnd,ctypes.byref(owner))
        if owner.value==pid and user.IsWindowVisible(hwnd):
            title=ctypes.create_unicode_buffer(256)
            user.GetWindowTextW(hwnd,title,len(title))
            if 'YAO' in title.value.upper():
                found.append(hwnd)
                return False
        return True
    user.EnumWindows(visit,0)
    return found[0] if found else None


def instance_name():
    # Local\ isolates Windows sessions. Hashing the per-user profile also
    # separates accounts started with Run As on the same desktop.
    identity = os.path.normcase(os.path.abspath(os.environ["LOCALAPPDATA"]))
    return "Local\\YAO.Guided.V11." + hashlib.sha256(identity.encode("utf-8")).hexdigest()[:24]


@contextmanager
def instance(name):
    """Only the owning process opens a browser. No capability or URL is shared."""
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.CreateMutexW.argtypes = [w.LPVOID, w.BOOL, w.LPCWSTR]
    kernel.CreateMutexW.restype = w.HANDLE
    kernel.CreateEventW.argtypes = [w.LPVOID, w.BOOL, w.BOOL, w.LPCWSTR]
    kernel.CreateEventW.restype = w.HANDLE
    kernel.SetEvent.argtypes = kernel.CloseHandle.argtypes = [w.HANDLE]
    kernel.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
    kernel.WaitForSingleObject.restype = w.DWORD
    # Create the auto-reset event before the mutex. A second click while
    # the first host is still starting then leaves a pending activation.
    wake = kernel.CreateEventW(None, False, False, name + ".activate")
    if not wake:
        raise ctypes.WinError(ctypes.get_last_error())
    mutex = None
    try:
        with mmap.mmap(-1, 4, tagname=name + ".pid") as owner:
            ctypes.set_last_error(0)
            mutex = kernel.CreateMutexW(None, False, name + ".host")
            status = ctypes.get_last_error()
            if not mutex:
                raise ctypes.WinError(status)
            if status == 183:  # ERROR_ALREADY_EXISTS
                pid = int.from_bytes(owner[:], "little")
                if pid:
                    try:
                        if Path(psutil.Process(pid).exe()) == Path(sys.executable):
                            ctypes.WinDLL("user32").AllowSetForegroundWindow(w.DWORD(pid))
                    except psutil.Error:
                        pass
                if not kernel.SetEvent(wake):
                    raise ctypes.WinError(ctypes.get_last_error())
                yield None
                return
            owner[:] = os.getpid().to_bytes(4, "little")
            def activated(ms=0):
                result = kernel.WaitForSingleObject(wake, ms)
                if result == 0xFFFFFFFF:
                    raise ctypes.WinError(ctypes.get_last_error())
                return result == 0
            yield activated
    finally:
        if mutex:
            kernel.CloseHandle(mutex)
        kernel.CloseHandle(wake)


def bring_forward(hwnd):
    user = ctypes.WinDLL("user32")
    hwnd = w.HWND(hwnd)
    if user.IsIconic(hwnd):
        user.ShowWindowAsync(hwnd, 9)  # SW_RESTORE
    if not user.SetForegroundWindow(hwnd):
        user.FlashWindow(hwnd, True)  # Windows may restrict foreground activation.


def main():
    p=argparse.ArgumentParser()
    p.add_argument("--root",type=Path,default=default_root())
    p.add_argument("--port",type=int,default=0)
    p.add_argument("--no-browser",action="store_true")
    p.add_argument("--dry-run",action="store_true")
    p.add_argument("--check-only",action="store_true")
    p.add_argument("--ready-file",type=Path)
    p.add_argument("--apply-release",type=int,help=argparse.SUPPRESS)
    a=p.parse_args()
    if a.apply_release:
        from updates import Updates
        Updates(a.root).apply(a.apply_release)
        return
    if a.no_browser or a.dry_run or a.check_only:
        return serve(a)
    with instance(instance_name()) as activated:
        if activated is not None:
            serve(a,activated)


def serve(a,activated=None):
    backend=Backend(a.root,dry=a.dry_run)
    if a.check_only:
        log=backend.check_only()
        if sys.stdout:
            print(log)
        return
    if not (a.no_browser or a.dry_run):
        backend.updater.start()
    try:
        serve_sessions(a,backend,activated)
    finally:
        if not (a.no_browser or a.dry_run or backend.running()):
            try:backend.updater.finish()
            except (ValueError,OSError):pass


def serve_sessions(a,backend,activated):
    while True:
        serve_window(a,backend,activated)
        # The launch script continues waiting for the game after closing
        # the UI. Reopen that same session only when the user clicks again.
        proc=backend.process
        if proc is None:
            return
        if activated is None:
            proc.wait()
            return
        while proc.poll() is None:
            if activated(400):
                break
        else:
            return


def serve_window(a,backend,activated):
    ready=False
    icons = WindowIcons(a.root.resolve(),UI/"yao.ico")
    with Server(backend,a.port) as server:
        server.timeout=.4
        try:
            if a.ready_file:
                with a.ready_file.open('x',encoding='ascii') as f:
                    f.write(server.url)
                ready=True
            if a.no_browser and sys.stdout:
                print(server.url,flush=True)
            app=None if a.no_browser else browser(server.url,backend.root)
            watched=None
            owner=None
            check_at=0
            alive=ctypes.WinDLL("user32").IsWindow
            alive.argtypes=[w.HWND]
            while not server.closing.is_set():
                server.handle_request()
                now=time.monotonic()
                if not a.no_browser and now>=check_at:
                    check_at=now+1
                    if server.departed and now-server.departed>4:
                        break
                    if watched:
                        if not alive(watched):
                            break
                    elif app:
                        owner = app.pid if app.poll() is None else relaunched_browser(server.url,backend.root)
                        if owner:
                            watched=app_window(owner)
                    if watched:
                        try:
                            icons.apply(watched,owner)
                        except (OSError,AttributeError):
                            pass
                    if watched and activated and activated():
                        if app_window(owner)==watched:
                            bring_forward(watched)
                    if not watched and now-server.last>210:
                        break
        finally:
            backend.prep_cancel.set()
            icons.close()
            if ready and a.ready_file.is_file() and a.ready_file.read_text('ascii')==server.url:
                a.ready_file.unlink()


if __name__=="__main__":
    try:
        main()
    except Exception as exc:
        if sys.stderr:
            print(exc,file=sys.stderr)
        elif '--no-browser' not in sys.argv and '--check-only' not in sys.argv:
            ctypes.windll.user32.MessageBoxW(None,str(exc),APP,16)
        sys.exit(1)

