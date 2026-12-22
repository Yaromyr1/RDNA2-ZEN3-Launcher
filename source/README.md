# YAO launcher and Squeezer source

This snapshot covers the launcher 1.2.6 build paired with Runtime99 Squeezer Stress. [Build identities](build.json) records the executable hashes. The existing v1.2.5 downloads have separate build identities.

- [Launcher source](launcher/) contains the guided UI, settings, GPU profiles, launch routing, and updater. [Setup scripts](setup/) contain the Windows launch and configuration entry points.
- [Runtime source](runtime/) contains the Rust compatibility and rendering code. The Squeezer controller is in [squeeze.rs](runtime/crates/larp-gpu/src/squeeze.rs), and the CPU submission change is in [list/thin.rs](runtime/crates/larp-gpu/src/list/thin.rs).
- The runtime preserves [upstream credits](runtime/README.md#credits-contributors--license), the [GPL text](runtime/LICENSE), and component notices. The [launcher package license](LICENSE) is included as shipped.

## Build the launcher

On Windows x64 with Python 3.14, open a terminal in `source` and run the following commands. The installer and runtime payloads are separate from the launcher executable.

```powershell
py -3.14 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements-launcher.txt
.\.venv\Scripts\python.exe -m PyInstaller --noconfirm hybrid.spec
```

The launcher executable is produced in `dist`. To verify an existing matching installation without starting gameplay, run it with `--root` pointing at that directory and `--check-only`.

## Runtime build inputs

The runtime uses the checked-in Rust toolchain, Visual Studio C++ build tools and a Windows SDK with DXC. With the version-matched embedded inputs present, the release build entry point is `cargo build --release --locked -p larp` from `runtime` in an x64 developer terminal.

An exact runtime build from this snapshot is currently incomplete. The BCPack table, six compiled lighting shaders, replacement shader inputs derived from the title, and two embedded web-brand images are absent. [Build identities](build.json) lists the excluded paths. The source and redistribution terms for those inputs still need to be verified. This snapshot does not establish the source mapping for the older runtimes, installer, or optional helper binaries bundled in earlier releases.
