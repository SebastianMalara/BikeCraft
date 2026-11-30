#!/bin/sh
set -eu
case $0 in
    */*) package_dir=${0%/*} ;;
    *) package_dir=. ;;
esac
package_dir=$(CDPATH= cd -- "$package_dir" && pwd)
if [ ! -r "$package_dir/PYTHON_VERSION" ] ||
    ! IFS= read -r version < "$package_dir/PYTHON_VERSION"; then
    echo "BikeCraft package is incomplete. Verify the archive checksum and extract it again into a new directory." >&2
    exit 1
fi
case $version in
    3.[0-9]|3.[0-9][0-9]) ;;
    *)
        echo "BikeCraft package has an invalid PYTHON_VERSION. Verify the archive checksum and extract it again." >&2
        exit 1
        ;;
esac
if [ ! -r "$package_dir/start.py" ]; then
    echo "BikeCraft package is missing start.py. Verify the archive checksum and extract it again." >&2
    exit 1
fi
if [ -n "${BIKECRAFT_PYTHON:-}" ]; then
    if ! command -v "$BIKECRAFT_PYTHON" >/dev/null 2>&1; then
        echo "Cannot run BIKECRAFT_PYTHON=$BIKECRAFT_PYTHON. Set it to an executable CPython $version or unset it." >&2
        exit 1
    fi
    exec "$BIKECRAFT_PYTHON" "$package_dir/start.py" "$@"
fi
# Match the Python minor used to collect the offline dependency wheels.
if ! command -v "python$version" >/dev/null 2>&1; then
    echo "Python $version was not found. Install CPython $version with venv and pip, or set BIKECRAFT_PYTHON to its executable." >&2
    exit 1
fi
exec "python$version" "$package_dir/start.py" "$@"
