# Gridshift

[![Build Windows EXE](https://github.com/Itsnoklol/trailmakers-bp-editor/actions/workflows/windows.yml/badge.svg)](https://github.com/Itsnoklol/trailmakers-bp-editor/actions/workflows/windows.yml)

Gridshift is an unofficial Windows editor for Trailmakers blueprint PNGs. Browse blueprints, inspect blocks in 3D, edit positions and settings, and export a copy.

## Download the Windows build

1. Open [Build Windows EXE](https://github.com/Itsnoklol/trailmakers-bp-editor/actions/workflows/windows.yml) while signed in to GitHub.
2. Select a successful run on main. Under **Artifacts**, download **Gridshift-Windows-x64**.
3. Extract the ZIP and run **gridshift.exe** on Windows x64 with WebView2 installed.

The editor scans `Documents\TrailMakers\Blueprints`. For detailed block geometry it reads an optional local model cache at `%LOCALAPPDATA%\Gridshift\models`. Blocks without cached models appear as boxes. No game models are distributed here.

See the [editor guide](README.txt) for controls, export options and experimental features.

## Build locally

Install stable Rust with the Windows x64 MSVC toolchain and Visual Studio Build Tools with Desktop development with C++. From the repository root run

```powershell
cargo test --locked --release
cargo build --locked --release --bin gridshift
```

The executable is written to `target\release\gridshift.exe`. The UI and block catalog are compiled into the executable.

GitHub Actions runs the same tests and build on pushes, pull requests and manual runs. Each successful run uploads the executable as a workflow artifact.

## Credits

Includes data and components from Trailwright. See [LICENSE](LICENSE) and [third-party notices](THIRD-PARTY-NOTICES.md). Trailmakers is developed by Flashbulb Games. This project is independent of Flashbulb Games.
