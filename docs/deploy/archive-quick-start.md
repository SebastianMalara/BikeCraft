# BikeCraft Self-hosted archive

This archive includes Studio, the BikeCraft CLI, the stdio MCP server and the
OCP STEP exporter. The first run installs the bundled wheels in `.runtime/`
without downloading anything.

## Install and open Studio

Choose the archive for your system (`darwin-arm64` for Apple Silicon,
`linux-aarch64` or `linux-x86_64` for Linux) and the CPython minor version shown
by `pyX.Y` in its name and by `PYTHON_VERSION` after extraction. CPython needs
`venv` and `ensurepip`. On Debian or Ubuntu, install `python3-venv` for the
matching Python version and the runtime libraries `libgl1`, `libglu1-mesa`
and `libgomp1`. Linux archives require a compatible distribution (the
distributed Linux archives are built on Debian 12).

Keep the archive and its matching `.tar.gz.sha256` file in the same directory.
Substitute the actual filename below, then verify and extract it.

```sh
archive=bikecraft-selfhost-VERSION-PLATFORM-pyX.Y.tar.gz
shasum -a 256 -c "$archive.sha256"  # On Linux: sha256sum -c "$archive.sha256"
mkdir bikecraft-install
tar -xzf "$archive" -C bikecraft-install
cd "bikecraft-install/${archive%.tar.gz}"
./start.sh
```

Open <http://127.0.0.1:8769> and press Ctrl+C in the terminal to stop Studio.
If the port is busy, run `./start.sh --port 8879` and use that port in the URL.
If Python is installed under another name or outside your PATH, run
`BIKECRAFT_PYTHON=/absolute/path/to/python ./start.sh` with matching CPython.
If the launcher reports damaged or missing files, verify the checksum and
extract the archive into a new directory. Studio listens on this computer only.

## Run the installed CLI and MCP server

Run these commands from the extracted package, in a separate terminal if
Studio is running. `--install-only` verifies the package, sets it up if needed
and prints the absolute path to its Python without starting Studio.

```sh
runtime_python=$(./start.sh --install-only)
export BIKECRAFT_OUTPUT_DIR="$PWD/data"
"${runtime_python%/*}/bikecraft" --help
```

To run the MCP server directly, use the same shell variables:

```sh
"${runtime_python%/*}/bikecraft-mcp"
```

The MCP process waits for JSON-RPC on stdio. In your MCP client, use the
absolute path printed by `printf '%s\n' "${runtime_python%/*}/bikecraft-mcp"`
as the command, with no arguments. Set the client's `BIKECRAFT_OUTPUT_DIR`
environment variable to the absolute `data/` path so it shares Studio's archive.

## Keep your projects when updating

Stop Studio and any CLI or MCP writers. Back up `data/` from the extracted
package and keep any project JSON files you downloaded from the browser.
Verify and extract the new archive in a separate directory. Copy the backed-up
`data/` into it before starting the new version. Open a saved revision and
check any STEP files under `data/step-studio/` before retiring the old package.
