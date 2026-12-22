"""Bounded, read-only cache metadata for the selected My Data view.

Metadata only: never creates, opens contents, moves or deletes cache entries.
Checks stable local paths one component at a time, skipping links/reparse
points. Checks are best-effort metadata observations, not an atomic snapshot.
"""
from contextlib import contextmanager
import os
from pathlib import Path
import re
import stat


DEFAULT_ENTRY_LIMIT = 128
MAX_ENTRY_LIMIT = 512
NOTE = "Recognized names and sizes only. Files may be copied or stale; use, contents, and compilation were not checked."
POLARIS_PIPELINES = ("known-pipelines.bin", "host-pipelines.bin", "host-pipelines.next",
                     "host-pipelines-delta.bin", "host-pipelines-delta.next")
LARP_PIPELINES = ("created-pipelines.bin",)
SHARD = re.compile(r"[0-9a-f]{2}", re.IGNORECASE | re.ASCII)
SHADER_LEAF = re.compile(r"[0-9a-f]{62}", re.IGNORECASE | re.ASCII)
PIPELINE_LEAF = re.compile(r"[0-9a-f]{30}", re.IGNORECASE | re.ASCII)
NATIVE_BLOBS = re.compile(r"blobs-windows-v1-[0-9a-f]{64}-[0-9a-f]{16}-(plain|pix)", re.IGNORECASE | re.ASCII)
FOLDER_LABEL = {
    "missing": "Folder not created",
    "linked": "Linked folder not inspected",
    "unavailable": "Folder unavailable",
    "wrong_type": "Location is not a folder",
    "not_local": "Configured path not inspected",
    "game_location": "Folder inside game installation not inspected",
}


def _metadata(path):
    try:
        item = os.lstat(path)
    except FileNotFoundError:
        return "missing", None
    except NotADirectoryError:
        return "wrong_type", None
    except OSError:
        return "unavailable", None
    if (stat.S_ISLNK(item.st_mode) or
            getattr(item, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
        return "linked", None
    if stat.S_ISDIR(item.st_mode):
        return "directory", None
    if stat.S_ISREG(item.st_mode):
        return "file", item.st_size
    return "wrong_type", None


def _folder(path):
    # No .resolve(), .is_dir(), arbitrary relative paths, UNC/Win32-device
    # namespaces, ADS, or traversal. Check each parent before touching children.
    if (not path.is_absolute() or path.drive.startswith("\\") or len(path.parts) > 64 or
            any(p == ".." or ":" in p or getattr(os.path, "isreserved", lambda _: False)(p)
                for p in path.parts[1:])):
        return "not_local"
    current = Path(path.anchor)
    for part in ("", *path.parts[1:]):
        if part:
            current /= part
        kind, _ = _metadata(current)
        if kind != "directory":
            return "wrong_type" if kind == "file" else kind
    return "directory"


def _artifact(parent, folder_state, name, title):
    path = parent / name
    state, size = _metadata(path) if folder_state == "directory" else (folder_state, None)
    if state == "directory":
        state = "wrong_type"
    if state == "file":
        label = f"{title} present ({size} {'byte' if size == 1 else 'bytes'})"
    elif state == "missing":
        label = f"{title} not found"
    elif state == "linked":
        label = f"{title} link not inspected"
    else:
        label = f"{title} not inspected"
    return {"path": str(path), "state": state, "bytes": size, "label": label}


def _has_bytes(value):
    return value is not None and value["state"] == "file" and value["bytes"] > 0


class _Limited(Exception):
    pass


@contextmanager
def _entries(path, budget):
    with os.scandir(path) as entries:
        def bounded():
            for entry in entries:
                if not budget[0]:
                    raise _Limited
                budget[0] -= 1
                yield entry
        yield bounded()


def _hash_shards(folder, leaf, budget, issues):
    # Exactly one 2-hex directory level and one hash filename. There is no
    # recursion and no enumeration inside a filename that happens to be a dir.
    with _entries(folder, budget) as children:
        for shard in children:
            if not SHARD.fullmatch(shard.name):
                continue
            shard_path = Path(shard.path)
            kind, _ = _metadata(shard_path)
            if kind in ("linked", "unavailable"):
                issues.add(kind)
            if kind != "directory":
                continue
            with _entries(shard_path, budget) as entries:
                for entry in entries:
                    if not leaf.fullmatch(entry.name):
                        continue
                    kind, size = _metadata(Path(entry.path))
                    if kind == "file" and size > 0:
                        return True
                    if kind in ("linked", "unavailable"):
                        issues.add(kind)
    return False


def _look_for_hashed_files(folder, folder_state, limit, *, native_blobs=False):
    if folder_state != "directory":
        return "not_checked"
    issues = set()
    budget = [limit]
    try:
        if native_blobs:
            # Runtime99's Windows native PSO shape. No Wine paths, current
            # adapter/driver matching, or other nesting is inferred.
            with _entries(folder, budget) as candidates:
                for scope in candidates:
                    if not NATIVE_BLOBS.fullmatch(scope.name):
                        continue
                    path = Path(scope.path)
                    kind, _ = _metadata(path)
                    if kind in ("linked", "unavailable"):
                        issues.add(kind)
                    if kind == "directory" and _hash_shards(path, PIPELINE_LEAF, budget, issues):
                        return "present"
        elif _hash_shards(folder, SHADER_LEAF, budget, issues):
            return "present"
    except _Limited:
        return "limited"
    except OSError:
        return "unavailable"
    if "unavailable" in issues:
        return "unavailable"
    if "linked" in issues:
        return "linked"
    return "none_found"


def _pipeline_label(folder_state, artifacts, blobs, starter, catalog):
    if folder_state != "directory":
        return FOLDER_LABEL[folder_state]
    if any(_has_bytes(item) for item in artifacts) or blobs == "present":
        return "Learned pipeline files present"
    checked = (*artifacts, catalog)
    if starter is not None:
        checked += (starter,)
    if blobs not in (None, "none_found") or any(item["state"] not in ("missing", "file") for item in checked):
        return "Pipeline inventory incomplete"
    if _has_bytes(starter):
        if any(item["state"] == "file" for item in (*artifacts, catalog)):
            return "Starter list present; no nonempty pipeline files found in checked locations"
        return "Starter list only"
    if starter is not None and starter["state"] == "file":
        return "Starter list present (0 bytes)"
    return "No nonempty pipeline files found in checked locations"


def _shader_label(folder_state, pack, loose):
    if folder_state != "directory":
        return FOLDER_LABEL[folder_state]
    if _has_bytes(pack) or loose == "present":
        return "Learned shader files present"
    if loose != "none_found" or (pack is not None and pack["state"] not in ("file", "missing")):
        return "Shader inventory incomplete"
    return "No nonempty shader files found in checked locations"


def inspect(launcher_root, family, *, paths, default_cache_root, entry_limit=DEFAULT_ENTRY_LIMIT):
    """Bounded metadata for previously selected paths, never actual cache use."""
    if type(entry_limit) is not int or not 1 <= entry_limit <= MAX_ENTRY_LIMIT:
        raise ValueError("Entry budget must be a small positive integer")
    if family not in ("RX 500", "RX 6000"):
        raise ValueError("Unsupported runtime family")
    polaris = family == "RX 500"
    pipelines, shaders = Path(paths["pipeline_path"]), Path(paths["shader_path"])
    game = Path(paths["game_dir"]) if paths.get("game_dir") else None

    def folder(path, default_name):
        # Open separately resolves and guards destinations; inventory never resolves
        # aliases. Do not even probe a plainly saved game-content path. A portable
        # launcher can still inspect its exact non-linked dedicated default.
        if game is not None and game.is_absolute() and path.is_relative_to(game):
            dedicated = launcher_root.is_relative_to(game) and path == default_cache_root / default_name
            if path == game or not dedicated:
                return "game_location"
        return _folder(path)

    pipe_state, shade_state = folder(pipelines, "pipelines"), folder(shaders, "shaders")
    names = POLARIS_PIPELINES if polaris else LARP_PIPELINES
    pipes = {name: _artifact(pipelines, pipe_state, name, "Pipeline file") for name in names}
    starter = _artifact(pipelines, pipe_state, "early-pipelines.txt", "Starter list") if polaris else None
    pack = _artifact(shaders, shade_state, "shaders-pack.bin", "Shader pack") if polaris else None
    catalog = _artifact(pipelines, pipe_state, "known-shaders.bin" if polaris else "created-shaders.bin",
                        "Shader catalog file")
    blobs = None if polaris else _look_for_hashed_files(pipelines, pipe_state, entry_limit, native_blobs=True)
    loose = _look_for_hashed_files(shaders, shade_state, entry_limit)
    return {
        "family": family,
        "path_authority": "fixed_launcher_layout" if polaris else "configured_location",
        "runtime_use_verified": False,
        "note": NOTE,
        "pipelines": {
            "path": str(pipelines), "folder_state": pipe_state, "files": pipes,
            "label": _pipeline_label(pipe_state, tuple(pipes.values()), blobs, starter, catalog),
            "starter": starter, "native_blob_files": blobs,
            "starter_note": "Priority list, not prepared pipelines; may mix bundled and recorded IDs." if polaris else None,
        },
        "shaders": {
            "path": str(shaders), "folder_state": shade_state,
            "label": _shader_label(shade_state, pack, loose),
            "pack": pack, "loose_files": loose, "catalog": catalog,
        },
    }
