# BikeCraft desktop

Native desktop application: a window drawn by the program itself (Rust, egui),
with no web view, on the shared Rust core. Guide, architecture, build and
limits: [docs/deploy/desktop.md](../docs/deploy/desktop.md).

| Folder | Contents |
| --- | --- |
| `native/` | The application: editor, host supervisor, export client, `mcp` and `cli` modes. Its own Cargo workspace. |
| `host/` | Launcher that runs the bundled Python host as a background service, the MCP server and the command line. |
| `scripts/` | `build_runtime.py` (bundled runtime), `build_app.py` (application bundle), `smoke_app.py` (end-to-end check). |
| `assets/` | Source of the placeholder application icon. |

Verified on macOS arm64 only. Linux and Windows are an unverified scaffold.
