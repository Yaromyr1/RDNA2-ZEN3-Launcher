# Build YAO Launcher 1.2.7

The launcher, Runtime99 Squeezer, PolarisDawn1, and menu source are laid out
for local development. Both Rust runtimes refer to the same
`runtime/shared-squeezer` crate. Their Cargo locks pin the two dependency graphs.

## Launcher

Use Python 3.14 x64 on Windows. From `launcher`, install the dependencies
listed in `requirements-launcher.txt` and run
`python -m PyInstaller --noconfirm hybrid.spec`. The packaged app is in `dist`.

## Runtimes and menu

Use the toolchains and dependencies pinned in the source, Visual Studio
2022 Build Tools, and Windows SDK 10.0.26100.0. From `runtime/rdna2` run
`cargo build --release --locked -p larp --bin larp`. From
`runtime/polaris` run
`cargo build --release --locked --target x86_64-pc-windows-msvc -p victory --bin victory`.
Run `cargo test --locked --manifest-path runtime/shared-squeezer/Cargo.toml` from
the archive root to exercise the switching, distance, and population policy.

The Rust builds can require separately sourced binary inputs. Private shader
replacement inputs and their digests are also listed in `build-inputs.json`. Supply the version-matched inputs in
their listed locations to build the runtime. Existing replacement shader
sidecars are carried by the full installer. Use the paired runtime
binaries and update the launcher pins if rebuilding your own package.

The menu CMake project uses the ScriptHook VI SDK and trainer API.
Set `SHVI_SOURCE` to a compatible ScriptHook VI tree at
`57b1946d1a72ef055766ac76f2145151ee53feb6`. Build `yao-menu` in Release
using Visual Studio 2022 x64. The launcher installs its output as `trainer.asi`.

The setup recipe uses Inno Setup 6. Set `AppStage` to the prepared payload
and `InstallerOutput` to the desired output folder. The existing full
installation supplies commercial redistributables and the established
compatibility files. Runtime artwork and upstream licenses retain their original notices.
