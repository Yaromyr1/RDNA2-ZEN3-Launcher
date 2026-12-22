"""Stream YAO cardzones tracing output into session and five-minute summaries."""
from collections import Counter, defaultdict
from datetime import datetime
from pathlib import Path
import json
import re

CARD = "the card's time by what ran"
HEADER = re.compile(r"over (\d+) frames: graphics queue ([\d.]+) ms in (\d+) kinds, compute queue ([\d.]+) ms in (\d+) kinds, ([\d.]+) marks not taken")
PART = re.compile(r"(.+) ([\d.]+) \(([\d.]+), ([\d.]+)\)")
ERRORS = ("missed_marks", "invalid_lists", "allocation_failures", "clock_failures")


def category(name):
    if name.startswith("draws"):
        return "Depth-only draws" if "depth only" in name else "Other draws"
    if name.startswith("compute "):
        return "Compute dispatches"
    if name.startswith("layer: title "):
        return "Title copies, resolves and clears"
    if "FSR" in name:
        return "FSR"
    if "ray-tracing structure" in name:
        return "Ray-tracing structure builds"
    return "Other marked work"


def lines(path):
    with path.open("rb") as f:
        header = f.read(256)
    encoding = "utf-16" if header.startswith((b"\xff\xfe", b"\xfe\xff")) else "utf-16-le" if b"\0" in header else "utf-8-sig"
    with path.open(encoding=encoding, errors="replace") as f:
        for line in f:
            if CARD in line or "YAO GPU timestamps" in line or " fps, " in line or "present interval batch" in line or "card memory, the system" in line or "memory on the host device, MB" in line:
                yield re.sub(r"\x1b\[[\d;]*m", "", line.strip())


def memory_snapshot(line):
    """Track free capacity separately. Allocator free bytes are still resident allocations."""
    pools = re.search(r"on the card (\d+): (.*?); free in the layer's heaps there (\d+) \(of it in the streamed textures' heaps (\d+)",line)
    if not pools:
        return None
    free, textures = map(int,pools.group(3,4))
    sample = dict(tracked_mib=int(pools[1]), texture_free_mib=textures, buffer_free_mib=max(0,free-textures))
    for name, key in (("streamed textures","streamed"), ("kept mip textures","kept"), ("texture objects","objects"),
                      ("title memory copies","copies"), ("geometry pieces","geometry"), ("ray tracing","rt"), ("bind scratch, tables","bind")):
        match = re.search(re.escape(name)+r" (\d+)",pools[2])
        sample[key+"_mib"] = int(match[1]) if match else 0
    residual = re.search(r"descriptor heaps\): (-?\d+)", line)
    if residual:
        sample["untracked_mib"] = int(residual[1])
    return sample


def parse(line, diag):
    match = HEADER.search(line.replace("queue -0.00 ms", "queue 0.00 ms"))
    if not match:
        raise ValueError("Malformed GPU timing header")
    n, graphics, ng, compute, nc, missed = match.groups()
    n = int(n)
    if n <= 0:
        raise ValueError("No frames in timing window")
    parts = line.split("stretch in ms): ", 1)[-1].split("; the draws", 1)
    zones, gaps, groups = {}, {}, Counter()
    valid = len(parts) == 2 and bool(diag) and diag.get("frames") == n and float(missed) == 0
    valid &= all(diag.get(k) == 0 for k in ERRORS)
    for queue, count in (("graphics", ng), ("compute", nc)):
        if int(count):
            valid &= diag.get(queue+"_hz", 0) > 0 and diag.get(queue+"_lists", 0) > 0
    for part in parts[0].split("; "):
        item = PART.fullmatch(part)
        if not item:
            valid = False
            continue
        name, ms, stretches, longest = item.groups()
        if name.startswith("between lists"):
            gaps[name] = float(ms)
            continue
        zones[name] = (float(ms), float(longest))
        queue = "compute" if name.endswith(" (compute queue)") else "graphics"
        groups[queue+" / "+category(name)] += float(ms)
    valid &= len(zones) == int(ng)+int(nc) and len(zones) > 0
    return dict(frames=n, graphics_ms=float(graphics), compute_ms=float(compute),
                graphics_gap_ms=gaps.get("between lists", 0), categories_ms=dict(groups),
                diagnostics=diag, complete=valid), zones, gaps


def pacing(intervals):
    values = sorted(intervals, reverse=True)
    n = len(values)
    if not n:
        return None
    worst = values[:(n+99)//100]
    return dict(frames=n, fps=round(1e6*n/sum(values), 2),
                low_1pct_fps=round(1e6*len(worst)/sum(worst), 2),
                p99_ms=values[n//100]/1000, over_50_ms=sum(x > 50000 for x in values),
                max_ms=values[0]/1000)


def summary(rows):
    frames = sum(r["frames"] for r in rows)
    def mean(key):
        return round(sum(r["frames"]*r[key] for r in rows)/frames, 3)
    def average(key):
        measured = [r for r in rows if key in r]
        if measured:
            return round(sum(r["frames"]*r[key] for r in measured)/sum(r["frames"] for r in measured), 2)
    fps = [r for r in rows if r["host_fps"]]
    duration = sum(r["frames"]/r["host_fps"] for r in fps)
    groups = Counter()
    for r in rows:
        for k, v in r["categories_ms"].items():
            groups[k] += v*r["frames"]
    return dict(present=pacing(x for r in rows for x in r["_intervals"]), windows=len(rows), frames=frames,
                host_fps=round(sum(r["frames"] for r in fps)/duration, 2) if duration else None,
                graphics_ms=mean("graphics_ms"), compute_ms=mean("compute_ms"),
                graphics_gap_ms=mean("graphics_gap_ms"),
                preparing_ms=average("preparing_ms"), busy_pct=average("busy_pct"),
                local_mib=average("local_mib"), shared_mib=average("shared_mib"), budget_mib=average("budget_mib"),
                categories_ms={k:round(v/frames,3) for k,v in groups.most_common()})


def write_report(log_dir, output_dir, *, epoch=None, window=None):
    """Read a single session. Window bounds select consecutive complete reporting intervals."""
    source = Path(log_dir)
    files = sorted(source.glob("*.log*"), key=lambda p:p.stat().st_mtime) if source.is_dir() else [source]
    rows, buckets = [], defaultdict(list)
    costs, longest, gaps = Counter(), Counter(), Counter()
    diag, fps, previous = {}, None, None
    intervals = []
    telemetry = {}
    samples = []
    malformed = 0
    for path in files:
        previous, diag, fps, intervals, telemetry = None, {}, None, [], {}
        for line in lines(path):
            if "memory on the host device, MB" in line:
                snap = memory_snapshot(line)
                if snap is not None:
                    try:
                        stamp = datetime.fromisoformat(line.split()[0].replace("Z","+00:00")).timestamp()
                        samples.append((stamp,snap))
                    except (ValueError, OverflowError):
                        pass
                continue
            if "YAO GPU timestamps" in line:
                diag = {k:int(v) for k,v in re.findall(r"(\w+)=(\d+)", line)}
                continue
            if "present interval batch" in line:
                batch = re.search(r"intervals_us=\[([0-9, ]+)\]", line)
                if batch:
                    intervals.extend(int(x) for x in batch[1].split(",") if x.strip() and int(x)>0)
                continue
            if "card memory, the system" in line:
                memory = re.search(r"own in use (\d+) MB of a budget of (\d+) MB, .*card in use (\d+) MB", line)
                if memory:
                    telemetry.update(zip(("local_mib","budget_mib","shared_mib"),map(int,memory.groups())))
                continue
            if CARD not in line:
                telemetry = {}
                cpu = re.search(r"([\d.]+) ms preparing", line)
                busy = re.search(r"card about (\d+)% busy", line)
                if cpu:
                    telemetry["preparing_ms"] = float(cpu[1])
                if busy:
                    telemetry["busy_pct"] = int(busy[1])
                m = re.search(r"([\d.]+) fps,", line)
                fps = float(m[1]) if m else None
                continue
            batch, intervals = intervals, []
            try:
                when = datetime.fromisoformat(line.split()[0].replace("Z","+00:00")).timestamp()
                row, zones, waits = parse(line, diag)
            except (ValueError, OverflowError):
                malformed += 1
                previous = None
                continue
            finally:
                diag = {}
            if epoch is None:
                epoch = when
            age = round(when-epoch, 3)
            start, previous = previous, age
            row.update(end_s=age, host_fps=fps, **telemetry)
            telemetry = {}
            fps = None
            if window and (start is None or start < window[0] or age > window[1]):
                continue
            row["top_zones_ms"] = dict(sorted(((k,v[0]) for k,v in zones.items()),key=lambda kv:kv[1],reverse=True)[:10])
            row["present"] = pacing(batch)
            row["_intervals"] = batch
            rows.append(row)
            buckets[int(age//300)].append(row)
            for name, (ms, peak) in zones.items():
                costs[name] += ms*row["frames"]
                longest[name] = max(longest[name], peak)
            for name, ms in waits.items():
                gaps[name] += ms*row["frames"]
    if not rows:
        raise ValueError("No readable GPU timing windows. Check CardTimes, tracing and capture duration.")
    totals = summary(rows)
    frames = totals["frames"]
    ranked = [dict(name=k, mean_ms=round(v/frames,3), max_stretch_ms=longest[k]) for k,v in costs.most_common()]
    trend = [dict(bucket_start_s=300*k, **summary(batch)) for k,batch in sorted(buckets.items())]
    for row in rows:
        del row["_intervals"]
    legacy = not any(row["diagnostics"] for row in rows)
    complete = malformed == 0 and all(r["complete"] for r in rows)
    snapshots = [dict(time_s=round(t-epoch,2), **snap) for t,snap in samples if not window or window[0] <= t-epoch <= window[1]]
    result = dict(memory_samples=snapshots,complete=complete, legacy=legacy, malformed=malformed, summary=totals, zones=ranked,
                  gap_details_ms={k:round(v/frames,3) for k,v in gaps.most_common()},
                  trend=trend, windows=rows, files=[str(p) for p in files])
    lines_out = ["YAO GPU profiler", f"{frames:,} frames in {len(rows)} windows",
                 "Legacy runtime: exact timing diagnostics unavailable" if legacy else
                 "Timestamp checks passed" if complete else "INCOMPLETE - see window diagnostics in JSON",
                 "", "Frame-weighted milliseconds per frame",
                 f"Graphics {totals['graphics_ms']:.3f}    Compute {totals['compute_ms']:.3f}    Graphics gaps {totals['graphics_gap_ms']:.3f}",
                 "Queues may overlap. Gaps include waits and submission delays.",
                 "Each marker covers work until the next timestamp. Profiling adds overhead.", ""]
    present = totals["present"]
    if present:
        lines_out.extend(["Application Present intervals in the selected GPU batches",
                          f"{present['fps']} FPS    1% low {present['low_1pct_fps']} FPS    p99 {present['p99_ms']} ms    Over 50 ms {present['over_50_ms']}",
                          "1% low uses the slowest 1% of intervals. Loading screens count when captured.", ""])
    lines_out.extend(f"{v:8.3f}  {k}" for k,v in totals["categories_ms"].items())
    lines_out.extend(["", "Top markers", "Mean ms   Peak stretch ms   Marker"])
    lines_out.extend(f"{z['mean_ms']:7.3f}   {z['max_stretch_ms']:15.3f}   {z['name']}" for z in ranked[:25])
    lines_out.extend(["", "Five-minute groups by window end", "Start min   Host FPS   Graphics ms   Compute ms   Graphics gap ms    Present FPS    1% low FPS"])
    lines_out.extend(f"{b['bucket_start_s']//60:9}   {str(b['host_fps'] or '-'):>8}   {b['graphics_ms']:11.3f}   {b['compute_ms']:10.3f}   {b['graphics_gap_ms']:15.3f}    {str((b['present'] or {}).get('fps','-')):>11}    {str((b['present'] or {}).get('low_1pct_fps','-')):>10}" for b in trend)
    lines_out.extend(["", "Frame-weighted host samples. Preparing covers only part of CPU work.",
                      "Start min   Preparing ms   Busy %   Local MiB   Budget MiB   Shared MiB"])
    for b in trend:
        fields = ("preparing_ms","busy_pct","local_mib","budget_mib","shared_mib")
        values = [str(b[k]) if b[k] is not None else "-" for k in fields]
        lines_out.append(f"{b['bucket_start_s']//60:9}   " + "   ".join(v.rjust(n) for v,n in zip(values,(12,6,9,10,10))))
    if snapshots:
        lines_out.extend(["", "GPU memory samples in MiB. Free space inside allocated heaps still counts toward usage.",
                          "Seconds  Streamed   Kept*   Texture free  Buffer free  Geometry    RT   Copies  Untracked",
                          "* Kept textures are included in streamed textures. Untracked includes driver and pipeline allocations."])
        for b in snapshots:
            lines_out.append(f"{b['time_s']:7.1f}  {b['streamed_mib']:8}  {b['kept_mib']:6}  {b['texture_free_mib']:13}  {b['buffer_free_mib']:11}  {b['geometry_mib']:8}  {b['rt_mib']:4}  {b['copies_mib']:7}  {b.get('untracked_mib','-'):>9}")
    out = Path(output_dir)
    out.mkdir(exist_ok=True, parents=True)
    (out/"gpu-report.json").write_text(json.dumps(result, indent=2), encoding="utf8")
    if (out/"cpu-threads.csv").is_file():
        lines_out.extend(["","CPU activity by thread is in cpu-threads.csv. Each interval covers about two seconds.",
                          "100% means one logical CPU for the whole interval. Loading and menus are included."])
    (out/"gpu-report.txt").write_text("\n".join(lines_out)+"\n", encoding="utf8")
    return result


if __name__ == "__main__":
    import sys
    print(write_report(*sys.argv[1:])["summary"])
