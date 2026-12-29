# Sourced by build-app.sh. A bundle carries its static-linking materials in Resources.
stage_occt_source() {
  kit="$1"
  mkdir -p "$kit"
  # Both macOS slices use the same complete, patched source tree.
  if [ ! -f "$kit/OCCT-source.tar.gz" ]; then
    set -- "$OCCT_ROOT"/OCCT-*
    [ "$#" -eq 1 ] && [ -d "$1" ] && [ -f "$1/CMakeLists.txt" ] || {
      echo "Missing complete patched OCCT source at $OCCT_ROOT" >&2
      return 1
    }
    source_tree="$1"
    cp "$source_tree/LICENSE_LGPL_21.txt" "$source_tree/OCCT_LGPL_EXCEPTION.txt" "$kit/"
    cp "$repo/vendor/cadrum/LICENSE" "$kit/cadrum-LICENSE.txt"
    cp "$here/occt-source.sha256" "$kit/OCCT-source-upstream.sha256"
    COPYFILE_DISABLE=1 tar -czf "$kit/OCCT-source.tar.gz" -C "$OCCT_ROOT" "${source_tree##*/}"
  fi
  install -m 644 "$build_inputs" "$kit/build-inputs-$target.txt"
}

stage_application_source() (
  kit="$1"
  revision="$2"
  # Ship the exact project sources and all locked registry crates, with
  # their notices and Cargo's source replacement config for offline relinking.
  work="$(mktemp -d "$CARGO_TARGET_DIR/macos/relink.XXXXXX")"
  trap 'rm -rf "$work"' EXIT
  trap 'exit 1' HUP INT TERM
  git -C "$repo" archive --format=tar --output="$work/project.tar" "$revision"
  mkdir -p "$work/project"
  tar -xf "$work/project.tar" -C "$work/project"
  cd "$work/project"
  mkdir -p .cargo
  cargo vendor --locked --sync apps/bikecraft-egui/Cargo.toml --versioned-dirs vendor/registry > .cargo/config.toml
  COPYFILE_DISABLE=1 tar -czf "$kit/BikeCraft-source.tar.gz" -C "$work/project" .
  printf '%s\n' "$revision" > "$kit/BikeCraft-revision.txt"
)

stage_notices() {
  resources="$1"
  cp "$here/RELINK.md" "$resources/OCCT/"
  cp "$repo/LICENSE-MIT" "$repo/LICENSE-APACHE" \
    "$repo/docs/deploy/THIRD-PARTY-NOTICES.txt" \
    "$repo/src/bikecraft/data/licenses/DejaVuSans.txt" \
    "$repo/apps/bikecraft-egui/kit/assets/icons/LICENSE-lucide.txt" \
    "$repo/apps/bikecraft-egui/kit/assets/fonts/OFL-IBMPlexSans.txt" "$resources/"
  { cat "$here/OCCT-NOTICE.txt"; printf '\n'; cat "$repo/NOTICE"; } > "$resources/NOTICE.txt"
}
