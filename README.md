# Gridshift

[![Build Windows EXE](https://github.com/Itsnoklol/trailmakers-bp-editor/actions/workflows/windows.yml/badge.svg)](https://github.com/Itsnoklol/trailmakers-bp-editor/actions/workflows/windows.yml)

Gridshift is an unofficial Windows editor for Trailmakers blueprint PNGs. Browse blueprints, inspect blocks in 3D, edit positions and settings, and export a copy.

## Download the Windows build

[Download gridshift.exe for Windows x64](https://github.com/Itsnoklol/trailmakers-bp-editor/releases/latest/download/gridshift.exe). Run it with WebView2 installed.

## Make blueprints with ChatGPT

1. In the Gridshift library select **MCP → Start local server**. Keep the editor open.
2. Follow [OpenAI's Secure MCP Tunnel guide](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels) to pair a tunnel client on this PC with your workspace. Set the upstream MCP endpoint to `http://127.0.0.1:47681/mcp`. The server is loopback-only and has no authentication. Keep the port private.
3. In a workspace with [custom MCP apps and write tools enabled](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt), create an app using that tunnel. Select it in ChatGPT.
4. Try “Use Gridshift to make a blue seat on a 2×4 platform. Look up the blocks, validate the build and save it once as Starter.” Approve the save on this PC and click **Refresh** in the library. Stop the server from the MCP dialog when done.

### Local MCP clients

For a trusted stdio client, use this configuration with your actual executable path. Stdio can save without a desktop prompt. No tunnel or open editor is needed.

```json
{"mcpServers":{"gridshift":{"command":"C:\\Tools\\gridshift.exe","args":["--mcp"]}}}
```

Use `search_blocks` with a name fragment to see bounds, palette and ports. Send the complete design to `validate_build`, then to `create_build` to write a new PNG. Existing files are never replaced.

```json
{
  "name": "Starter",
  "blocks": [
    {"block": "Seat", "position": [0,0,0], "primary": 5},
    {"block": "Block 2x4", "position": [0,-1,1], "rotation": [0,90,0], "primary": 5}
  ]
}
```

Positions use studs with Y up. Rotation uses 90-degree increments. Validation checks matching attachment ports, a 700 complexity limit and bounding boxes. It can reject tight fits on curved parts. Preview images show approximate block shapes. Controls use catalog defaults. Test handling and physics in Trailmakers.

## Using the editor

The editor scans `Documents\TrailMakers\Blueprints`. For detailed block geometry it reads an optional local model cache at `%LOCALAPPDATA%\Gridshift\models`. Blocks without cached models appear as boxes. No game models are distributed here.

See the [editor guide](README.txt) for controls, export options and experimental features.

## Build locally

Install stable Rust with the Windows x64 MSVC toolchain and Visual Studio Build Tools with Desktop development with C++. From the repository root run

```powershell
cargo test --locked --release
cargo build --locked --release --bin gridshift
```

The executable is written to `target\release\gridshift.exe`. The UI and block catalog are compiled into the executable.

GitHub Actions runs the same tests and build on pushes, pull requests and manual runs. Each successful run uploads the executable as a workflow artifact. Successful main pushes also publish the EXE to GitHub Releases. Repeated package versions get a build number suffix.

## Credits

Includes data and components from Trailwright. See [LICENSE](LICENSE) and [third-party notices](THIRD-PARTY-NOTICES.md). Trailmakers is developed by Flashbulb Games. This project is independent of Flashbulb Games.
