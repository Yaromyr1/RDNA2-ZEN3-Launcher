"""Stable releases from the fixed project repository. Runs independently of game launch."""
from pathlib import Path
import hashlib,json,os,re,shutil,subprocess,sys,tempfile,threading,time,urllib.request,urllib.error,zipfile
from urllib.parse import urlsplit
import psutil

VERSION="1.2.6"
PROJECT="https://github.com/Yaromyr1/RDNA2-ZEN3-Launcher"
API="https://api.github.com/repos/Yaromyr1/RDNA2-ZEN3-Launcher/releases/latest"
APP="YAO ZEN3 RDNA2 Launcher.exe"
PROFILER="YAO GPU Profiler.exe"
MAX=128<<20
MANIFEST="SHA256SUMS.txt"
def sha(p):
    with p.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()

def require(ok,msg):
    if not ok:raise ValueError(msg)

def select(info):
    tag=info.get("tag_name","")
    require(re.fullmatch(r"v?\d{1,5}\.\d{1,5}\.\d{1,5}",tag) and not info.get("draft") and not info.get("prerelease"),"No compatible stable release.")
    version=tag.removeprefix("v")
    if tuple(map(int,version.split(".")))<=tuple(map(int,VERSION.split("."))):return None
    name=f"YAO-{version}.zip"
    assets=[a for a in info["assets"] if a["name"]==name]
    require(len(assets)==1,"Release needs "+name+".")
    a=assets[0]
    url=PROJECT+"/releases/download/"+tag+"/"+name
    require(a.get("browser_download_url")==url and re.fullmatch("sha256:[a-f0-9]{64}",a.get("digest") or "") and 0<a["size"]<=MAX,"Release verification data unavailable.")
    return version,url,a["digest"][7:],a["size"]

class Redirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,req,fp,code,msg,headers,newurl):
        u=urlsplit(newurl)
        require(u.scheme=="https" and u.netloc in ("github.com","release-assets.githubusercontent.com","objects.githubusercontent.com"),"Unexpected update host.")
        return super().redirect_request(req,fp,code,msg,headers,newurl)

def fetch(url):
    asset = re.fullmatch(re.escape(PROJECT) + r"/releases/download/v?([0-9.]+)/YAO-\1\.zip", url)
    require(url == API or asset, "Unexpected update endpoint.")
    request = urllib.request.Request(url, headers={
        "User-Agent": "YAO-Launcher/" + VERSION,
        "Accept": "application/octet-stream" if asset else "application/vnd.github+json",
    })
    return urllib.request.build_opener(Redirect).open(request, timeout=25)


def latest():
    try:
        with fetch(API) as response:
            return select(json.loads(response.read(2<<20)))
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise


def validate(archive, version):
    prefix = "YAO " + version + "/"
    entries = archive.infolist()
    expected = {prefix + APP, prefix + MANIFEST}
    require(len(entries) == len(expected) and {entry.filename for entry in entries} == expected,
            "Expected a launcher-only release archive.")
    for entry in entries:
        require(not entry.is_dir() and ((entry.external_attr >> 16) & 0o170000) != 0o120000,
                "Invalid package file type.")
    app = archive.getinfo(prefix + APP)
    manifest = archive.getinfo(prefix + MANIFEST)
    require(0 < app.file_size <= MAX and 0 < manifest.file_size <= 512, "Invalid package size.")
    line = archive.read(manifest).decode("utf8").strip()
    expected_hash, separator, name = line.partition("  ")
    require(separator and name == APP and re.fullmatch("[a-f0-9]{64}", expected_hash),
            "Invalid launcher manifest.")
    with archive.open(app) as binary:
        require(hashlib.file_digest(binary, "sha256").hexdigest() == expected_hash,
                "Launcher checksum mismatch.")
    return {APP: app}, {APP: expected_hash}


def idle():
    for proc in psutil.process_iter(["name"]):
        name=(proc.info["name"] or "").lower()
        if proc.pid!=os.getpid() and (name in (APP.lower(),PROFILER.lower(),"yao-polaris.exe","game_scarlett_master.exe") or name.startswith(("larp","yao-launcher-runtime"))):
            return False
    return True

def install(root,package,release,old,replace=os.replace):
    version,url,digest,size=release
    require(package.stat().st_size==size and sha(package)==digest,"Update checksum mismatch.")
    require(sha(root/APP)==old,"Launcher changed. Reopen it to retry.")
    def safe(dst,base):
        require(dst.resolve().is_relative_to(base.resolve()) and dst.resolve()==dst.absolute(),"Unsafe update destination.")
    with zipfile.ZipFile(package) as z, tempfile.TemporaryDirectory(dir=root,prefix=".yao-stage-") as t:
        files,hashes=validate(z,version)
        changes={}
        for name,entry in files.items():
            dst=root/name
            safe(dst,root)
            if dst.exists():
                actual=sha(dst)
                if actual==hashes[name]:continue
                require(actual==old,"Launcher changed. Reopen it to retry.")
            stage=Path(t)/name
            stage.parent.mkdir(parents=True,exist_ok=True)
            with z.open(entry) as src,stage.open("xb") as out:shutil.copyfileobj(src,out)
            require(sha(stage)==hashes[name],"Staged update damaged.")
            changes[dst]=stage
        require(root/APP in changes,"Missing new launcher.")
        for alias in [root/PROFILER]:
            if alias.is_file() and sha(alias)==old:
                safe(alias,root)
                stage=Path(t)/("alias"+str(len(changes)))
                shutil.copyfile(changes[root/APP],stage)
                changes[alias]=stage
        manifest=root/"SHA256SUMS.txt"
        if manifest.exists():
            safe(manifest,root)
            lines=manifest.read_text(encoding="utf-8-sig").splitlines()
            for dst,stage in changes.items():
                if dst.is_relative_to(root):
                    rel=dst.relative_to(root)
                    new=sha(stage)
                    for i,line in enumerate(lines):
                        h,_,name=line.partition("  ")
                        if Path(name)==rel:
                            lines[i]=(new.upper() if h.isupper() else new)+"  "+name
                            break
                    else:lines.append(new+"  "+rel.as_posix())
            stage=Path(t)/"sums"
            stage.write_text("\n".join(lines)+"\n",encoding="utf8")
            changes[manifest]=stage
        changes[root/APP]=changes.pop(root/APP)
        backup=Path(tempfile.mkdtemp(prefix=".yao-backup-"+VERSION+"-",dir=root))
        originals={}
        for i,dst in enumerate(changes):
            orig=backup/str(i) if dst.exists() else None
            if orig:shutil.copy2(dst,orig)
            originals[dst]=orig
        (backup/"restore.json").write_text(json.dumps({str(k):str(v) if v else None for k,v in originals.items()},indent=2))
        done=[]
        try:
            for dst,stage in changes.items():
                dst.parent.mkdir(exist_ok=True,parents=True)
                expected=sha(stage)
                replace(stage,dst)
                done.append(dst)
                require(sha(dst)==expected,"Installed file mismatch.")
        except Exception:
            for dst in reversed(done):
                if originals[dst]:os.replace(originals[dst],dst)
                else:dst.unlink(missing_ok=True)
            raise
    return backup

class Updates:
    def __init__(self,root):
        self.root=root.resolve()
        self.directory=self.root/"data"/"Launcher"/"Updates"
        self.package=self.directory/"release.zip"
        self.disabled=self.directory/"disabled"
        self.ready=None
        self.thread=None
        self.result=self.directory/"last.txt"
        self.status="Ready to check."
        try:
            if self.result.is_file():self.status=self.result.read_text(encoding="utf8")[:240]
        except OSError:pass
    def info(self):
        enabled = not self.disabled.exists()
        return dict(enabled=enabled, status=self.status if enabled else "Automatic updates off.",
                    busy=bool(self.thread and self.thread.is_alive()), version=VERSION,
                    ready=enabled and self.ready is not None)

    def toggle(self,enabled):
        self.directory.mkdir(parents=True,exist_ok=True)
        if enabled:self.disabled.unlink(missing_ok=True)
        else:
            self.disabled.touch()
            self.ready=None
            self.status="Automatic updates off."
    def start(self):
        if self.info()["busy"] or self.disabled.exists():return
        self.status="Checking GitHub releases…"
        self.thread=threading.Thread(target=self.check,daemon=True)
        self.thread.start()
    def check(self):
        try:
            self.ready=None
            release=latest()
            if not release:
                self.status="No newer stable release available."
                return
            version,url,digest,size=release
            self.directory.mkdir(parents=True,exist_ok=True)
            if not self.package.exists() or sha(self.package)!=digest:
                require(shutil.disk_usage(self.directory).free>size+(512<<20),"Insufficient disk space for update.")
                tmp = self.package.with_suffix(".part")
                try:
                    with fetch(url) as response, tmp.open("wb") as out:
                        while chunk := response.read(1<<20):
                            if self.disabled.exists():
                                return
                            require(out.tell()+len(chunk)<=size,"Unexpected download size.")
                            out.write(chunk)
                            self.status=f"Downloading {version} · {out.tell()*100//size}%"
                    require(tmp.stat().st_size==size and sha(tmp)==digest,"Update checksum mismatch.")
                    os.replace(tmp,self.package)
                finally:
                    tmp.unlink(missing_ok=True)
            self.status="Verifying release…"
            with zipfile.ZipFile(self.package) as z:validate(z,version)
            if self.disabled.exists():return
            self.ready=release
            self.status=f"Version {version} verified. Installs after the game and launcher close."
        except ValueError as e:self.status=str(e)
        except Exception:self.status="Could not check or download the update. YAO is still available."
    def finish(self):
        if self.thread and self.thread.is_alive() and self.status.startswith(("Downloading","Verifying")):
            self.thread.join(timeout=5)
        if not self.ready or self.disabled.exists() or not getattr(sys,"frozen",False):return
        stub=self.directory/"YAO-Update.exe"
        shutil.copyfile(sys.executable,stub)
        require(sha(stub)==sha(self.root/APP),"Launcher version changed.")
        subprocess.Popen([str(stub),"--root",str(self.root),"--apply-release",str(os.getpid())],
          cwd=self.directory,env=dict(os.environ,PYINSTALLER_RESET_ENVIRONMENT="1"),creationflags=subprocess.CREATE_NO_WINDOW)
    def apply(self,parent):
        try:
            try:psutil.Process(parent).wait(60)
            except psutil.NoSuchProcess:pass
            for _ in range(120):
                if idle():break
                time.sleep(.5)
            require(idle(),"Launcher running. Retry next launch.")
            release=latest()
            require(release and not self.disabled.exists(),"Update cancelled.")
            install(self.root,self.package,release,sha(Path(sys.executable)))
            self.package.unlink(missing_ok=True)
            message="Installed "+release[0]
        except Exception as exc:message="Update postponed. "+str(exc)[:180]
        self.directory.mkdir(parents=True,exist_ok=True)
        self.result.write_text(message,encoding="utf8")
