"""Local, opt-in ScriptHook VI plugin library. Never extract archive paths."""
from pathlib import Path
import hashlib,json,os,re,shutil,tempfile,zipfile,struct
COOP="88f6a250c45107bcbbda4b9d673e55c683b670576e7c414109216feff1d9ad07"
LIMIT=64*1024*1024

def digest(data):
    return hashlib.sha256(data).hexdigest()

def valid_name(name):
    return bool(re.fullmatch(r"[A-Za-z0-9_-][A-Za-z0-9_. -]{0,95}\.asi",name,re.I)
        and not re.fullmatch(r"con|aux|nul|prn|com[1-9]|lpt[1-9]",name.split('.')[0].rstrip(),re.I)
        and name.lower()!="trainer.asi")

def plugin(name,data):
    if not valid_name(name): raise ValueError("Unsupported or reserved ASI file name.")
    if not 64<=len(data)<=LIMIT or not data.startswith(b"MZ"):raise ValueError("Expected a Windows x64 ASI plugin.")
    start=int.from_bytes(data[60:64],"little")
    if data[start:start+6]!=b"PE\0\0\x64\x86" or start+24>len(data) or not data[start+23]&32:
        raise ValueError("Only 64-bit Windows ASI libraries are supported.")
    return dict(name=name,sha=digest(data))

def read_plugins(path):
    if path.suffix.lower()==".asi":
        if path.stat().st_size>LIMIT:raise ValueError("Maximum import size is 64 MiB of plugins.")
        yield path.name,path.read_bytes()
    elif path.suffix.lower()==".zip":
        try:
            with zipfile.ZipFile(path) as z:
                entries=[x for x in z.infolist() if x.filename.lower().endswith(".asi")]
                if not entries or len(entries)>32 or sum(x.file_size for x in entries)>LIMIT:
                    raise ValueError("Select a ZIP containing 1–32 ASI plugins, up to 64 MiB total.")
                for item in entries:
                    with z.open(item) as f:
                        yield Path(item.filename).name,f.read(LIMIT+1)
        except (zipfile.BadZipFile,NotImplementedError,RuntimeError) as e:
            raise ValueError("Unreadable, encrypted or unsupported ZIP.") from e
    else:
        raise ValueError("Choose a .zip or .asi file.")

class Library:
    def __init__(self,root):
        self.root=root
        self.folder=root/"ModLibrary"
        self.index=self.folder/"library.json"

    def records(self):
        if not self.index.exists():return []
        rows=json.loads(self.index.read_text(encoding="utf8"))
        for row in rows:
            if not isinstance(row.get("enabled"),bool) or not re.fullmatch("[a-f0-9]{64}",row["id"]):
                raise ValueError("Invalid mod record.")
            for f in row["files"]:
                if not valid_name(f["name"]) or not re.fullmatch("[a-f0-9]{64}",f["sha"]):raise ValueError("Invalid plugin record.")
        return rows

    def save(self,rows):
        self.folder.mkdir(exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=self.folder,delete=False) as f:
            f.write(json.dumps(rows,indent=2).encode())
        os.replace(f.name,self.index)
        return rows

    def add(self,path):
        rows=self.records()
        files=[]
        seen=set()
        self.folder.mkdir(exist_ok=True)
        for name,data in read_plugins(path):
            item=plugin(name,data)
            if name.lower() in seen:raise ValueError("Duplicate plugin name in archive.")
            seen.add(name.lower())
            if any(item['sha']==old['sha'] for r in rows for old in r['files']):
                raise ValueError("This plugin is already in your library.")
            dst=self.folder/item["sha"]
            if not dst.exists():
                with dst.open("xb") as f:f.write(data)
            if digest(dst.read_bytes())!=item["sha"]:raise ValueError("Stored plugin failed verification.")
            files.append(item)
        key=digest(json.dumps(files,sort_keys=True).encode())
        coop=any(x["sha"]==COOP for x in files)
        rows.append(dict(id=key,title="4 Players Co-op" if coop else path.stem,enabled=False,
                         files=files,players=4 if coop else None))
        return self.save(rows)

    def change(self,params):
        rows=self.records()
        row=next((r for r in rows if r["id"]==params["id"]),None)
        if not row:raise ValueError("Refresh the mod library.")
        op=params["op"]
        if op=="remove":
            rows.remove(row)
            self.save(rows)
            for f in row["files"]:
                path=self.folder/f["sha"]
                if path.is_file() and digest(path.read_bytes())==f["sha"]:path.unlink()
            return rows
        if op=="players" and row["players"] and params.get("players") in (2,3,4):
            row["players"]=int(params["players"])
        elif op in ("enable","disable"):row["enabled"]=op=="enable"
        else:raise ValueError("Invalid mod action.")
        self.active(rows)
        return self.save(rows)

    def active(self,rows=None):
        enabled=[r for r in (self.records() if rows is None else rows) if r["enabled"]]
        names=[f["name"].lower() for row in enabled for f in row["files"]]
        if len(names)!=len(set(names)):raise ValueError("Two enabled mods use the same plugin name. Disable one first.")
        return enabled

    def stage(self,tmp,enabled,menu):
        src=self.root/"bin/menu/shvi"
        target=Path(tmp)/"mods/shvi"
        (target/"plugins").mkdir(parents=True)
        for name in ("shvi_core.dll","YaoMenuHost.dll","trainer_vehicle_catalog.txt","natives/1794606036.json"):
            (target/name).parent.mkdir(exist_ok=True)
            shutil.copyfile(src/name,target/name)
        if menu:shutil.copyfile(src/"plugins/trainer.asi",target/"plugins/trainer.asi")
        for row in enabled:
            for f in row["files"]:
                data=(self.folder/f["sha"]).read_bytes()
                if plugin(f["name"],data)!=f:raise ValueError("Mod changed since import. Disable it and reimport from a trusted source.")
                (target/"plugins"/f["name"]).write_bytes(data)
                if f["sha"]==COOP:
                    if row["players"] not in (2,3,4):raise ValueError("Choose 2–4 players.")
                    (target/"coop.ini").write_text("clones = "+str(row["players"]-1)+"\n",encoding="ascii")
        return target
