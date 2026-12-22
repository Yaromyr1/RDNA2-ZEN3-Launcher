"""Private Runtime99 complete sidecar guard; runs before generating a child launch."""
import hashlib
import os
import stat
from pathlib import Path
from recovery_build import SIDECAR_DIR, SIDECARS

EXPECTED_WRAPPER = "357043b21397c4d1f9c4ec4d04dc915841c631b804d371b36aaef39dee8ea898"


def _regular(path, directory=False):
    s=path.lstat()
    if (stat.S_ISLNK(s.st_mode) or getattr(s,"st_file_attributes",0)&1024 or
        not (stat.S_ISDIR(s.st_mode) if directory else stat.S_ISREG(s.st_mode))):
        raise ValueError("The private Runtime99 path is redirected or not an ordinary member.")
    return s


def verify(bin, wrapper):
    try:
        _regular(bin,True)
        _regular(wrapper)
        with wrapper.open("rb") as f:
            if hashlib.file_digest(f,"sha256").hexdigest()!=EXPECTED_WRAPPER:
                raise ValueError("The verified private Runtime99 launch wrapper changed.")
        root=bin/SIDECAR_DIR
        _regular(root,True)
        seen=set()
        for directory,dirs,files in os.walk(root,followlinks=False):
            directory=Path(directory)
            for d in dirs:_regular(directory/d,True)
            for name in files:
                p=directory/name
                rel=p.relative_to(root).as_posix()
                expected=SIDECARS.get(rel)
                if expected is None or not _regular(p).st_size==expected["bytes"]:
                    raise ValueError("The private Runtime99 shader inventory changed.")
                with p.open("rb") as f:
                    if hashlib.file_digest(f,"sha256").hexdigest()!=expected["sha256"]:
                        raise ValueError("A private Runtime99 shader companion changed.")
                seen.add(rel)
        if seen!=set(SIDECARS):
            raise ValueError("Private Runtime99 shader companions are missing.")
    except OSError as exc:
        raise ValueError("Private Runtime99 shader companions or launch wrapper cannot be read.") from exc
