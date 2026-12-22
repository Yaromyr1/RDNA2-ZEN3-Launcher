# -*- mode: python ; coding: utf-8 -*-


from pathlib import Path

tools = Path(SPECPATH) / 'launcher'
guided = tools / 'guided'
a = Analysis(
    [str(guided / 'guided.py')],
    pathex=[str(tools)],
    binaries=[],
    datas=[(str(guided / 'ui'), 'ui')],
    hiddenimports=[],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[],
    noarchive=False,
    optimize=0,
)
pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.datas,
    [],
    name='YAO ZEN3 RDNA2 Launcher',
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=[str(guided / 'ui' / 'yao.ico')],
)

