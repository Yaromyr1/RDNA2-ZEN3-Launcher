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
                    if args[1]=="warm":guard(root,cancel)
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

def pipeline_scope(native, donor, env, stamp, digest, full):
    """Exact inputs for a completed pass, independent of transient job paths."""
    if not stamp or not digest:return None
    h=hashlib.sha256()
    def feed(value):
        h.update(len(value).to_bytes(8,'little'))
        h.update(value)
    feed(stamp.encode())
    feed(digest.encode())
    feed(str(full).encode())
    for key in ('PREP_BUILD','MESH_VS','EMU_INDEXED','EMU_VS_CULL','EARLY_DEPTH','UPSCALER','RENDER_SCALE','OUTPUT','PATCH','FPS_WAVE'):
        feed(env.get('VICTORY_'+key,'').encode())
    def file(path):
        feed(path.name.encode())
        if not path.is_file():feed(b'missing');return
        with path.open('rb') as f:feed(hashlib.file_digest(f,'sha256').digest())
    for name in ('known-pipelines.bin','known-shaders.bin','warm-done.txt','warm-bad.txt','early-pipelines.txt'):
        file(native/name)
    if env.get("VICTORY_SKIP_FILE"):file(Path(env['VICTORY_SKIP_FILE']))
    if 'VICTORY_RX_SOURCE' in env:
        for name in ('created-pipelines.bin','created-shaders.bin','drawn-pipelines.txt'):file(donor/name)
        file(native/'rx-source-failures.txt')
    if not full:
        # Weights affect ordering only. New keys affect eligibility.
        for name in ('polaris-sessions.txt','slow-pipelines.txt'):
            path=native/name
            if path.is_file():
                keys=set()
                for line in path.read_text(encoding='utf8',errors='replace').splitlines():
                    parts=line.split()
                    if len(parts)>=2 and parts[1].isdigit():keys.add(parts[0])
                for key in sorted(keys):feed(key.encode())
    return h.hexdigest()

def prepare(root,exe,env,cancel,show,log,all_pipelines=False,game=None):
    cache=Path(env['VICTORY_CACHE_DIR'])
    native=cache/'pipelines'
    donor=root/'cache-v1.3.0-amd'/'pipelines'
    guard(cache,cancel)
    show('Reading local shader records',0,0)
    try:data=catalog(native,donor,game)
    except (OSError,ValueError) as exc:
        if not (donor/'created-shaders.bin').is_file():raise
        print("Optional catalog unavailable",exc,file=log)
        data=catalog(native,cache/'unused-catalog',game)
        env=dict(env)
        env.pop("VICTORY_RX_SOURCE",None)
    count=len(data)
    print('Unique shader inputs',count,file=log,flush=True)
    if not count:
        show('First run • no shader records yet. The game will build its catalog.',0,0)
        print('Discovery run only. No shader inputs available.',file=log,flush=True)
        return
    e=dict(env,VICTORY_SCRIPTHOOK='0',VICTORY_SHADER_PACK='1')
    for k in ('VICTORY_AUTO_WARM','VICTORY_ISOLATED_JOBS','VICTORY_SCRIPTHOOK_DIR'):
        e.pop(k,None)
    pack=cache/'shaders'/'shaders-pack.bin'
    digest_before=pack_digest(pack)
    receipt=cache/'preplay-v1.json'
    stamp=identity(data,exe,e)
    try: prior=json.loads(receipt.read_text())
    except (OSError,ValueError):prior={}
    reuse=bool(stamp and isinstance(prior,dict) and prior.get("scope")==stamp and prior.get("pack") and prior["pack"]==digest_before)
    reuse=reuse and type(prior.get("unsupported")) is int and 0<=prior["unsupported"]<count
    failed=prior["unsupported"] if reuse else 0
    done=count-failed if reuse else 0
    fixed_rejections=0
    if reuse:print("Exact shader receipt and pack verified",file=log,flush=True)
    for start in range(count if reuse else 0,count,256):
        guard(cache,cancel)
        show(f'Checking shaders • {done} cached, {failed} unsupported',start,count)
        batch=data[start:start+256]
        with tempfile.TemporaryDirectory(dir=cache,prefix='shader-input-') as scratch:
            batch_input(Path(scratch)/"batch.sgd",batch)
            summary=[]
            def report(line):
                nonlocal fixed_rejections
                reason=re.match(r"(\d+)\s+GFX10 code at 0x0: a container without a vertex, pixel, compute or mesh program is not supported",line)
                if reason:fixed_rejections+=int(reason[1])
                m=re.match(r'(\d+) shaders in the cache, (\d+) do not translate',line)
                if m:summary.append(tuple(map(int,m.groups())))
            command([exe,'shaders','--jobs',str(min(8,max(1,psutil.cpu_count(logical=False) or 2))),scratch],e,root,log,cancel,report)
            if len(summary)!=1 or sum(summary[0])!=len(batch):
                raise RuntimeError('Incomplete shader scan. Check the preparation log.')
            guard(cache,cancel)
            done+=summary[0][0]
            failed+=summary[0][1]
    del data
    print(f'Shader scan finished: cached={done} unsupported={failed} total={count}',file=log,flush=True)
    if not done or not (cache/'shaders'/'shaders-pack.bin').is_file():raise RuntimeError('No packed shader cache available.')
    digest=digest_before if reuse else pack_digest(pack)
    if not digest:raise RuntimeError("Missing packed translations.")
    if not reuse and failed==fixed_rejections and stamp:
        with tempfile.NamedTemporaryFile(dir=cache,delete=False,mode="w") as f:
            json.dump(dict(scope=stamp,pack=digest,unsupported=failed),f)
        os.replace(f.name,receipt)
    show(f'{done} shaders cached • {failed} unsupported',count,count)
    guard(cache,cancel)
    if not (native/'known-pipelines.bin').is_file() and 'VICTORY_RX_SOURCE' not in e:
        print("No pipeline catalog. The first run will record new pipelines.",file=log)
        return
    marker=cache/('pipeline-full-v1.txt' if all_pipelines else 'pipeline-priority-v1.txt')
    scope=pipeline_scope(native,donor,e,stamp,digest,all_pipelines)
    if reuse and scope and marker.is_file() and marker.read_bytes()==scope.encode():
        print('Unchanged pipeline inputs. Reusing completed preparation pass.',file=log)
        show('Verified previous shader and pipeline preparation',count,count)
        return
    jobs=env.get('VICTORY_ISOLATED_JOBS')
    if not jobs or int(env.get('VICTORY_DXCACHE_CAP_MB','0'))<=1:
        raise RuntimeError('No warmup budget. Check RAM, disk space and the driver cache.')
    guard(cache,cancel)
    label="All recorded pipelines" if all_pipelines else "Priority pipelines"
    old_show=show
    def show(label,made,total):
        old_show(label,made,total,shaders=count,cached=done,unsupported=failed)
    show(label,0,0)
    driver_cap(e)
    reusable=False
    diagnostics=False
    total=None
    finished=False
    import_failed=False
    def progress(line):
        nonlocal total,finished,diagnostics,reusable,import_failed
        if 'catalog unavailable' in line.lower():import_failed=True
        if "isolated warm diagnostics:" in line:
            info=dict(re.findall(r"(\w+)=(\d+)",line))
            diagnostics=all(info.get(k)=="0" for k in ("retryable_input","unavailable_indexes","outcome_unknown"))
            reusable=diagnostics and info.get("host_make_no_pso")=="0" and info.get("invalid_recipe")=="0" and info.get("shader_too_large")=="0"
            if not diagnostics:raise RuntimeError("Unresolved pipeline records. Check the preparation log.")
        m=re.search(r'(\d+) to make,',line)
        if m:
            total=int(m[1])
            show(label,0,total)
        m=re.match(r'(\d+) of (\d+),',line)
        if m:show(label,int(m[1]),int(m[2]))
        m=re.match(r'(\d+) made in .*?\((\d+) have no host pipeline, (\d+) ended their process',line)
        if m:
            made,skip,crash=map(int,m.groups())
            finished=total is not None and made+crash==total and not crash
            print('Host pipelines returned',made-skip,'skipped or unavailable',skip,'crashes',crash,file=log)
    command([exe,'warm',*([] if all_pipelines else ['--used']),'--jobs',jobs],e,root,log,cancel,progress)
    guard(cache,cancel)
    if not (finished and diagnostics):raise RuntimeError('Pipeline checks interrupted. See the preparation log before retrying.')
    if scope and reusable and total is not None and not import_failed:
        # warm-done and slow lists are append-only outputs. Bind to their finished state.
        after=pipeline_scope(native,donor,e,stamp,digest,all_pipelines)
        with tempfile.NamedTemporaryFile(dir=cache,delete=False,mode='w') as f:
            f.write(after)
        os.replace(f.name,marker)
