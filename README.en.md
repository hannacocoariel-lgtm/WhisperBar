# WhisperBar

An offline dictation app for Windows 11, written in Rust. This repository is an early development snapshot, not a finished dictation app. It currently contains the workspace foundation, IPC framing, and a minimal GUI smoke-test window using `rust-glass`.

## Requirements

- Rust 1.90 or newer, Edition 2024.
- Windows GNU target `x86_64-pc-windows-gnu` with MSYS2 UCRT64/MinGW-w64. MSVC is not the project target.
- A Vulkan- or DirectX-12-capable GPU for `rust-glass`.

## Run the development snapshot

From an MSYS2 UCRT64 shell in the project directory, after Cargo dependencies are present in `vendor/`:

```powershell
rustup target add x86_64-pc-windows-gnu
./scripts/test.ps1
./scripts/build.ps1
./start.bat
```

For reproducible offline builds, mirror Cargo dependencies to `vendor/` once from a network-enabled development environment:

```bash
cargo vendor vendor
```

The build/test scripts pass the vendor source configuration directly through Cargo's CLI and use `--offline`; no additional top-level config directory is created.

The build targets GNU, not MSVC. The current execution environment was Linux ARM64. The Windows build and hardware run are not verified here.

## Structure

The workspace has real App, Core, and IPC crates. Planned crates for audio, Win32 input, SQLite, ASR, and LLM will be added with working functionality rather than placeholder binaries.

## Privacy

The goal is network-free runtime operation. This snapshot does not yet implement dictation and has not passed a complete network/dependency audit. Models and runtime engines are not included.

## Languages

- [Deutsch](README.md)
- [English](README.en.md)
- [Español](README.es.md)

See `docs/PROGRESS.md`, `docs/FEATURES.md`, and `docs/ARCHITEKTUR.md` for status and limitations.
