# POSTAL 2 Vita Port 0.1.3 Public Beta source

This directory contains the Vita runtime and native code for Public Beta 0.1.3, dated 31 December 2026. The port uses P2Reimplemented 0.5.1 as its base and records upstream commit `6c3d38584ab0e6106b3fe227c3396921df6b0bab`. The Vita changes include the ARM runtime, renderer and controls, save handling, and reading achievements from game packages. See the [engine license](../LICENSE) and the separate notices for third-party code and bundled port assets.

## Build the Public VPK on Windows

Use PowerShell 7, Node.js, VitaSDK with `psp2rela` (the release used the 2026-12-13 SDK snapshot), and Rust 1.99.1 for Windows GNU with the `rust-src` component. If needed, put the MinGW tools on PATH or pass `-MingwBin`. The build uses the locked Cargo dependencies and seven SHA-256-pinned MIT libvita2d shader objects. To use a local checkout of the pinned libvita2d version instead, pass its root with `-LibVita2dSource`.

From the repository root, run:

Use ASCII-only paths for the source checkout, toolchains and build directory. The Windows GNU linker can fail to open object files under paths with non-ASCII characters.

```powershell
pwsh -File ./vita/scripts/build-public.ps1 -VitaSdk D:/vitasdk -BuildDir D:/postal2-vita-build -RustToolchain D:/rust/1.99.1-x86_64-pc-windows-gnu
```

The script compiles the native objects and Rust runtime, links the ARM ELF and packages `postal2-vita-0.1.3-public.vpk` in the build directory. Use `-Offline` with a populated Cargo cache and a local libvita2d checkout. The build uses the port's launcher artwork and UI resources. It requires no POSTAL 2 installation.

The [asset generators](assets/source) provide the editable forms of the control diagrams and font atlases. The C# generators use Windows System.Drawing and the installed Arial font. The Python generator uses Pillow and the PT font files listed in its source. The VPK build uses the bundled outputs.

## Release reference

- Vita Title ID: `PVRT00020`
- Vita application version: `00.13`
- Original Public VPK SHA-256: `7B0A4B182550339692C8D49FBCC0CF5D78BF1FD3A51F0667E0BF37DAB88E68D9`

The original executable can also be repackaged using `scripts/pack-public.ps1` with the release ELF. In the release check, all 12 repackaged entries matched, including `eboot.bin` and `param.sfo`. The archive differed only in ZIP timestamps. The [payload manifest](public-vpk-payload.sha256) records the SHA-256 of every entry in the original Public VPK.

A full rebuild from this checkout also produced a VPK. Its application metadata and 10 packaged assets matched the published VPK. The newly linked `eboot.bin` had a different hash, so the full build is not byte-for-byte reproducible in the verified environment.
