#!/bin/sh
set -eu
package_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -n "${BIKECRAFT_PYTHON:-}" ]; then
    exec "$BIKECRAFT_PYTHON" "$package_dir/start.py" "$@"
fi
# Match the Python minor used to collect the offline dependency wheels.
version=$(cat "$package_dir/PYTHON_VERSION")
if command -v "python$version" >/dev/null 2>&1; then
    exec "python$version" "$package_dir/start.py" "$@"
fi
echo "Installa Python $version, oppure imposta BIKECRAFT_PYTHON al suo eseguibile." >&2
exit 1
