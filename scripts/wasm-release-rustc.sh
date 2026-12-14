#!/bin/sh
# Cargo 1.100 hashes absolute paths for dependencies outside the egui workspace.
# Keep Cargo's filenames for caching, but give rustc a checkout-independent crate ID.
root=${0%/scripts/*}
case "${CARGO_MANIFEST_DIR:-}" in
  "$root"/crates/* | "$root"/apps/bikecraft-egui/*)
    metadata="${CARGO_MANIFEST_DIR#"$root"/}@$CARGO_PKG_VERSION"
    for arg do
      case "$arg" in
        feature=*) metadata="$metadata,$arg" ;;
      esac
    done
    for arg do
      shift
      case "$arg" in
        metadata=*) arg="metadata=$metadata" ;;
      esac
      set -- "$@" "$arg"
    done
    ;;
esac
if [ -n "${BIKECRAFT_RUSTC_WRAPPER:-}" ]; then
  set -- "$BIKECRAFT_RUSTC_WRAPPER" "$@"
fi
exec "$@"
