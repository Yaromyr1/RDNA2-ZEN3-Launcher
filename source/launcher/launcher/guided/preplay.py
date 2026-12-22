"""Prepare catalogued shaders on the target adapter before Play."""
import struct,zlib,mmap,json,hashlib,os,re,shutil,subprocess,tempfile,time,psutil
from pathlib import Path

def records(path,donor):
    if not path.is_file():return
    with path.open('rb') as f:
        if donor and f.read(8)!=b'VICPSHD1':raise ValueError('Unrecognized RX 6000 shader catalog')
        width=4 if donor else 37
        while head:=f.read(width):
            n=int.from_bytes(head[-4:],'little')
            if len(head)!=width or not 32<=n<=16<<20:raise ValueError('Incomplete shader record in '+path.name)
            b=f.read(n)
            if len(b)!=n or b[:4]!=b'DXBC' or int.from_bytes(b[24:28],'little')!=n:
                raise ValueError('Invalid shader container in '+path.name)
            yield b

def title_records(path):
    """Read SGD5 records with the same bounds and markers as victory-game."""
    with path.open("rb") as f,mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ) as data:
        if data.find(b"SGD5")>=0:
            for match in re.finditer(b"\xe7\xdc\x0d\x00",data):
                i=match.start()
                if i<6 or i+12>len(data):continue
                n,_,n2,k=struct.unpack_from("<4I",data,i-4)
                if n!=n2 or n<12 or k>16<<20 or i+n>len(data):continue
                inflater=zlib.decompressobj(-15)
                b=inflater.decompress(data[i+12:i+n],k+1)
                if not inflater.eof or len(b)!=k:raise ValueError("Incomplete packed record in "+path.name)
                if b[:4]==b"DXBC" and len(b)>=32 and int.from_bytes(b[24:28],"little")==k:yield b
        for match in re.finditer(b"DXBC",data):
            i=match.start()
            if i+32>len(data):continue
            version,n,parts=struct.unpack_from("<3I",data,i+20)
            if version==1 and 0<parts<=256 and 32+parts*4<=n<=16<<20 and i+n<=len(data):
                yield data[i:i+n]

def batch_input(path,batch):
    # A single multi-record input lets the runtime use its own thread pool.
    with path.open("wb") as f:
        f.write(b"SGD5")
        for b in batch:
            z=zlib.compressobj(1,zlib.DEFLATED,-15)
            packed=z.compress(b)+z.flush()
            n=len(packed)+12
            f.write(b"\x02s\x00\x32"+struct.pack("<4I",n,0xddce7,n,len(b))+packed)

def catalog(native,donor,game=None):
    shaders={}
    if sum(p.stat().st_size for p in (native/'known-shaders.bin',donor/'created-shaders.bin') if p.is_file())>1536<<20:raise ValueError('Catalog exceeds the private memory budget.')
    for path,external in [(native/'known-shaders.bin',False),(donor/'created-shaders.bin',True)]:
        for b in records(path,external):
            shaders.setdefault(hashlib.sha256(b).digest(),b)
            if len(shaders)>250000:raise ValueError('Excessive catalog size')
    if game is not None:
        for name in ("shaders.rpf","game_scarlett_master.exe"):
            path=game/name
            if not path.is_file():raise ValueError("Missing "+name+" in the selected game folder.")
            found=0
            for b in title_records(path):
                found+=1
                shaders.setdefault(hashlib.sha256(b).digest(),b)
                if len(shaders)>250000:raise ValueError("Too many shader records.")
            if not found and name=="shaders.rpf":raise ValueError("No readable shader records in shaders.rpf")
    return list(shaders.values())

def guard(cache,cancel):
    if cancel.is_set():raise RuntimeError('Preparation cancelled. Completed cache entries remain available.')
    if shutil.disk_usage(cache).free < 2048<<20:raise RuntimeError('Preparation stopped to preserve disk space.')
    if psutil.virtual_memory().available < 1536<<20:raise RuntimeError('Preparation stopped to preserve system memory.')

def driver_cap(env):
    cap=int(env.get("VICTORY_DXCACHE_CAP_MB","0"))
    path=Path(os.environ["LOCALAPPDATA"])/"AMD"/"DxcCache"
    if path.is_dir() and cap and sum(f.stat().st_size for f in path.iterdir() if f.is_file())>=cap<<20:
        raise RuntimeError("Driver cache budget reached. Preparation paused. Keep your cache and restart to resume.")

def pack_digest(pack):
    if not pack.is_file() or pack.stat().st_size<=36:return None
    h=hashlib.sha256()
    with pack.open("rb") as f:
        while head:=f.read(36):
            n=int.from_bytes(head[32:36],"little")
            if len(head)!=36 or not 4<=n<=128<<20:raise ValueError("Shader pack record incomplete. Keep the file for diagnosis.")
            data=f.read(n)
            if len(data)!=n or not data.startswith(b"VSH3"):raise ValueError("Shader pack payload incomplete. Keep the file for diagnosis.")
            h.update(head)
            h.update(data)
    return h.hexdigest()

def identity(data,exe,e):
    # Recheck via native tools if the display driver/device cannot be identified.
    try:
        ps=Path(os.environ["SystemRoot"])/"System32/WindowsPowerShell/v1.0/powershell.exe"
        info=subprocess.check_output([str(ps),"-NoProfile","-NonInteractive","-Command",
            "Get-CimInstance Win32_VideoController -ErrorAction Stop | Select-Object PNPDeviceID,DriverVersion | ConvertTo-Json -Compress"],
            timeout=12,creationflags=subprocess.CREATE_NO_WINDOW)
        if not info.strip():return None
    except (OSError,subprocess.SubprocessError):return None
    h=hashlib.sha256(info)
    with open(exe,"rb") as f:h.update(hashlib.file_digest(f,"sha256").digest())
    for name in ("EARLY_DEPTH","EMU_INDEXED","EMU_VS_CULL","MESH_VS","HOST_WAVE","HOST_MAX_WAVE"):
        h.update((name+"="+e.get("VICTORY_"+name,"")+";").encode())
    for key in sorted(hashlib.sha256(b).digest() for b in data):h.update(key)
    return h.hexdigest()

def command(args,env,root,log,cancel,report):
    # Only the preflight process is owned here. Never signal a game process.
    import threading,queue
    q=queue.Queue()
    with subprocess.Popen(args,env=env,cwd=root,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,
        encoding='utf8',errors='replace',creationflags=subprocess.CREATE_NO_WINDOW) as p:
        def pump():
            try:
                for line in p.stdout:q.put(line.strip())
            finally:q.put(None)
        threading.Thread(target=pump,daemon=True).start()
        last=0
        try:
            while True:
                if time.monotonic()-last>1:
                    # Let a packed shader append finish. Pipeline children write separate files.
                    if args[1]=="warm":guard(Path(env["VICTORY_CACHE_DIR"]),cancel)
                    if args[1]=="warm":driver_cap(env)
                    last=time.monotonic()
                try:line=q.get(timeout=.4)
                except queue.Empty:continue
                if line is None:break
                print(line,file=log,flush=True)
                report(line)
            if p.wait()!=0:raise RuntimeError('Preload worker failed. See the preparation log.')
        except BaseException:
            if p.poll() is None:
                try:
                    parent=psutil.Process(p.pid)
                    parent.suspend()
                    children=parent.children(recursive=True)
                    for child in children:
                        try:child.terminate()
                        except psutil.NoSuchProcess:pass
                    psutil.wait_procs(children,timeout=3)
                except psutil.Error:pass
                finally:
                    if p.poll() is None:p.terminate()
            raise

def recipe_keys(folder):
    """Validate the recipe records and the presence of their companion shaders."""
    shader_keys=set()
    shader_file=folder/"known-shaders.bin"
    pipeline_file=folder/"known-pipelines.bin"
    if not shader_file.is_file() or not pipeline_file.is_file():
        raise ValueError("The matching RX 500 pipeline recipe catalog and companion shaders are missing. The game was held before launch.")
    with shader_file.open("rb") as file:
        while head:=file.read(37):
            size=int.from_bytes(head[-4:],"little")
            if len(head)!=37 or head[0]>=8 or not 32<=size<=16<<20:
                raise ValueError("The RX 500 companion shader catalog is incomplete.")
            data=file.read(size)
            if len(data)!=size or data[:4]!=b"DXBC":
                raise ValueError("A recorded RX 500 shader container is incomplete.")
            shader_keys.add((head[0],head[1:33]))
    recipes=set()
    with pipeline_file.open("rb") as file:
        while size_data:=file.read(4):
            size=int.from_bytes(size_data,"little")
            if len(size_data)!=4 or not 17<=size<=16<<20:
                raise ValueError("The RX 500 pipeline recipe catalog is incomplete.")
            entry=file.read(size)
            if len(entry)!=size or not 1<=entry[16]<=8 or 17+33*entry[16]>size:
                raise ValueError("A recorded RX 500 pipeline recipe is malformed.")
            for start in range(17,17+33*entry[16],33):
                if (entry[start],entry[start+1:start+33]) not in shader_keys:
                    raise ValueError("A recorded RX 500 pipeline references a missing shader.")
            recipes.add(entry[:16].hex())
    if not recipes:
        raise ValueError("The RX 500 pipeline recipe catalog is empty.")
    return recipes


def verify_pipelines(root,exe,env,cancel,show,log,recipes,jobs):
    # Old Wolf appends warm-done even for a refused PSO. Require the current
    # result, including zero refused, crashed, skipped or unattempted records.
    plan=None
    completion=None
    label="Loading or compiling recorded pipelines"
    def progress(line):
        nonlocal plan,completion
        header=re.fullmatch(r"(\d+) pipelines known, \d+ made before \([^)]*\), (\d+) bad; (\d+) to make, \d+ processes",line)
        if header:
            plan=tuple(map(int,header.groups()))
            show(label,0,len(recipes))
        count=re.match(r"(\d+) of (\d+),",line)
        if count:
            show(label,int(count[1]),int(count[2]))
        tail=re.match(r"(\d+) made in .*?\((\d+) have no host pipeline, (\d+) ended their process\);",line)
        if tail:
            completion=tuple(map(int,tail.groups()))
    show(label,0,len(recipes))
    command([exe,"warm","--again","--jobs",str(jobs)],env,root,log,cancel,progress)
    expected=(len(recipes),0,len(recipes))
    if plan!=expected or completion!=(len(recipes),0,0):
        raise RuntimeError("Pipeline preparation did not complete successfully for every recorded recipe. See the preparation log.")
    show("Recorded pipelines ready",len(recipes),len(recipes))


def prepare(root,exe,env,cancel,show,log,jobs,game):
    cache=Path(env["VICTORY_CACHE_DIR"])
    native=cache/"pipelines"
    guard(cache,cancel)
    show("Checking RX 500 pipeline coverage",0,0)
    recipes=recipe_keys(native)
    required=set((Path(exe).parent/"rx580"/"early-pipelines.txt").read_text(encoding="utf-8-sig").split())
    missing=required-recipes
    if not required or missing:
        print("Missing startup pipeline recipes:",len(missing),file=log,flush=True)
        raise ValueError(f"The RX 500 catalog lacks {len(missing)} startup recipes. The game was held before launch.")
    show("Reading compatible shaders from the game and local records",0,0)
    data=catalog(native,cache/"unused-catalog",game)
    count=len(data)
    if not count:
        raise ValueError("No compatible shader inputs found.")
    e=dict(env,VICTORY_SCRIPTHOOK="0",VICTORY_SHADER_PACK="1")
    e.pop("VICTORY_SCRIPTHOOK_DIR",None)
    pack=cache/"shaders"/"shaders-pack.bin"
    receipt=cache/"preplay-v1.json"
    stamp=identity(data,exe,e)
    try:
        prior=json.loads(receipt.read_text())
    except (OSError,ValueError):
        prior={}
    digest=pack_digest(pack)
    reuse=bool(stamp and isinstance(prior,dict) and prior.get("scope")==stamp and digest and prior.get("pack")==digest
               and type(prior.get("unsupported")) is int and 0<=prior["unsupported"]<count)
    done=count-prior["unsupported"] if reuse else 0
    unsupported=prior["unsupported"] if reuse else 0
    if reuse:
        show("Restored verified shader cache",count,count)
        print("Reused verified shader pack",file=log,flush=True)
    for start in range(count if reuse else 0,count,256):
        guard(cache,cancel)
        show("Loading or compiling compatible shaders",start,count)
        batch=data[start:start+256]
        with tempfile.TemporaryDirectory(dir=cache,prefix="shader-input-") as scratch:
            batch_input(Path(scratch)/"batch.sgd",batch)
            summary=[]
            rejected=[]
            def report(line):
                success=re.fullmatch(r"(\d+) shaders in the cache, (\d+) do not translate.*",line)
                if success:
                    summary.append(tuple(map(int,success.groups())))
                fixed=re.match(r"(\d+)\s+GFX10 code at 0x0: a container without a vertex, pixel, compute or mesh program is not supported",line)
                if fixed:
                    rejected.append(int(fixed[1]))
            command([exe,"shaders","--jobs",str(jobs),scratch],e,root,log,cancel,report)
            if len(summary)!=1 or sum(summary[0])!=len(batch) or summary[0][1]!=sum(rejected):
                raise RuntimeError("At least one compatible shader failed to prepare. See the preparation log.")
            done+=summary[0][0]
            unsupported+=summary[0][1]
    del data
    guard(cache,cancel)
    digest=digest if reuse else pack_digest(pack)
    if not done or not digest:
        raise RuntimeError("No verified shader pack is available.")
    if not reuse and stamp:
        with tempfile.NamedTemporaryFile(dir=cache,delete=False,mode="w") as file:
            json.dump(dict(scope=stamp,pack=digest,unsupported=unsupported),file)
        os.replace(file.name,receipt)
    print(f"Compatible shaders ready: {done}. Unsupported container types: {unsupported}.",file=log,flush=True)
    def pipeline_progress(label,made,total):
        show(label,made,total,shaders=count,cached=done,unsupported=unsupported)
    verify_pipelines(root,exe,e,cancel,pipeline_progress,log,recipes,jobs)
    guard(cache,cancel)
    if recipe_keys(native)!=recipes:
        raise RuntimeError("The RX 500 pipeline catalog changed during preparation.")
