#!/bin/sh
# Print CARGO_ENCODED_RUSTFLAGS for the Rust toolchain selected in the caller's cwd.
set -ef
root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd -P)
cargo_home=${CARGO_HOME:-$HOME/.cargo}
registry=${cargo_home%/}/registry
case "$registry" in
  /*) ;;
  *) registry="$PWD/$registry" ;;
esac
sysroot=$("${RUSTC:-rustc}" --print sysroot)
separator=$(printf '\037')
flags=${CARGO_ENCODED_RUSTFLAGS-}
if [ "${CARGO_ENCODED_RUSTFLAGS+x}" != x ]; then
  for flag in ${RUSTFLAGS:-}; do
    flags="${flags:+$flags$separator}$flag"
  done
fi

set -- "--remap-path-prefix=$root=/src" \
  "--remap-path-prefix=$registry=/cargo" \
  "--remap-path-prefix=$sysroot/lib/rustlib/src/rust=/rust"
# Cargo can report either spelling when its registry is symlinked.
if physical=$(CDPATH= cd -P -- "$registry" 2>/dev/null && pwd -P) && [ "$physical" != "$registry" ]; then
  set -- "$@" "--remap-path-prefix=$physical=/cargo"
fi
for flag do
  flags="${flags:+$flags$separator}$flag"
done
printf '%s' "$flags"
