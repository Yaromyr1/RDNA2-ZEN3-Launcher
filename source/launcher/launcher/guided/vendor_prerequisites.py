"""Opt-in first-launch prerequisites for exact Polaris and Runtime99 routes.

Pinned vendor-origin facts are not redistribution approval or enablement.
No downloader, replacement, installer, or fallback is implemented here.
"""
import hashlib
import stat

OFFICIAL_RECEIPT_SHA256 = "178527db3d682d22a99619859360cae851dcdf1c7f0f06cb83ba67cb8a31c632"
# Set only following successful protected, reviewed first-launch qualification
# and a separate decision that this exact update-only policy is appropriate.
ACTIVE_RECEIPT = None
WRAPPER_SHA256 = "357043b21397c4d1f9c4ec4d04dc915841c631b804d371b36aaef39dee8ea898"
MS_URL = "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg"
AMD_URL = "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/archive/refs/tags/v2.4.0.zip"
AMD_ROOT = "FidelityFX-SDK-2.4.0/Kits/FidelityFX/signedbin/"
PC = "bin/polaris/D3D12/D3D12Core.dll"
PU = "bin/polaris/fidelityfx/amd_fidelityfx_upscaler_dx12.dll"
RC = "bin/D3D12/D3D12Core.dll"
RL = "bin/fsr/amd_fidelityfx_loader_dx12.dll"
RU = "bin/fsr/amd_fidelityfx_upscaler_dx12.dll"
CORE = dict(sha256="70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0",
            bytes=4874024, label="Microsoft Agility SDK 1.620.2 x64",
            member="build/native/bin/x64/D3D12Core.dll", url=MS_URL)
UP = dict(sha256="aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
          bytes=57664272,label="AMD FidelityFX SDK v2.4.0",
          member=AMD_ROOT+"amd_fidelityfx_upscaler_dx12.dll",url=AMD_URL)
FILES = {
    PC:CORE, RC:CORE, PU:UP, RU:UP,
    RL:dict(sha256="e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
            bytes=39184,label="AMD FidelityFX SDK v2.4.0",
            member=AMD_ROOT+"amd_fidelityfx_loader_dx12.dll",url=AMD_URL),
}
FSR_MODES = {"native","ultra-quality","quality","balanced","performance","ultra-performance"}


class PrerequisiteBlocked(ValueError):
    def __init__(self,component,message):
        super().__init__(message)
        self.component=component


def enabled():
    if ACTIVE_RECEIPT is None:
        return False
    if ACTIVE_RECEIPT!=OFFICIAL_RECEIPT_SHA256:
        raise ValueError("This release's graphics prerequisite provenance is not pinned. Launch stopped.")
    return True


def _match(root,relative,family):
    row=FILES[relative]
    path=root/relative
    try:
        meta=path.lstat()
    except FileNotFoundError:
        why="is missing"
    except OSError:
        why="cannot be inspected"
    else:
        why="does not match this release"
        if (stat.S_ISREG(meta.st_mode) and not
                (getattr(meta,"st_file_attributes",0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)
                and meta.st_size==row["bytes"]):
            try:
                with path.open("rb") as f:
                    if hashlib.file_digest(f,"sha256").hexdigest()==row["sha256"]:
                        return
            except OSError:
                why="cannot be read"
    raise PrerequisiteBlocked(relative,
        f"Cannot start {family}: {relative} {why}. Review the vendor license before using "
        f"the official {row['label']} at {row['url']}. Its exact member is {row['member']}. "
        f"The verified file belongs at {relative} inside this YAO install. "
        "No graphics files were changed.")


def check_polaris(root,manifest,host_fsr):
    if not enabled():
        return ()
    paths=(PC,PU) if host_fsr else (PC,)
    for p in paths:
        member=p.removeprefix("bin/polaris/")
        if manifest.get(member)!=FILES[p]["sha256"]:
            raise PrerequisiteBlocked(p,
                f"Cannot start RX 500: the approved component is not pinned for {member}.")
        _match(root,p,"RX 500")
    return tuple(p.removeprefix("bin/polaris/") for p in paths)


def check_runtime99(root,wrapper,argv):
    if not enabled():
        return ()
    # Require the one audited base wrapper; new versions/roots need review,
    # not a guessed mapping from the user's selected GPU or raw settings.
    try:
        with wrapper.open("rb") as f:
            wrapper_sha=hashlib.file_digest(f,"sha256").hexdigest()
    except OSError:
        wrapper_sha=None
    if wrapper_sha!=WRAPPER_SHA256:
        raise PrerequisiteBlocked("bin/launch.ps1","Cannot start RX 6000: unverified Runtime99 launch wrapper.")
    try:
        switches=argv[argv.index("-File")+2:]
        picks=tuple(i for i,v in enumerate(switches) if v=="-FsrMode")
        title=switches.count("-TestWithoutFsr")
        family=(switches.count("-QualityCandidate")==1 and argv.count("-File")==1
                and not any(s in switches for s in ("-TestFullRenderScale","-FrameGeneration","-FgMode")))
        host_fsr=len(picks)==1 and title==0 and switches[picks[0]+1] in FSR_MODES
        if not family or not (host_fsr or (not picks and title==1)):
            raise ValueError
    except (ValueError,IndexError):
        raise PrerequisiteBlocked("bin/launch.ps1",
            "Cannot start RX 6000: this Runtime99 graphics route has not been verified.") from None
    paths=(RC,RL,RU) if host_fsr else (RC,)
    for relative in paths:
        _match(root,relative,"RX 6000")
    return paths
