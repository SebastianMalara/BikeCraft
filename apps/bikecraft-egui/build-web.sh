#!/bin/sh
# Builds the same shell for the browser into $CARGO_TARGET_DIR/web-dist.
# Needs wasm-bindgen-cli at the version in Cargo.lock (0.2.130); runs wasm-opt
# (binaryen) when it is installed and writes .gz/.br copies for a static host.
# Without wasm-opt the module is much larger: it warns, and fails when
# BIKECRAFT_REQUIRE_WASM_OPT=1 (the release gate, scripts/verify-local.sh); the
# same goes for wasm-split, which takes My parts out of the startup module.
# BIKECRAFT_NO_WASM_OPT=1 skips wasm-opt (to compare sizes).
# U5: the file encoders build as a second module (export-wasm) that
# export-worker.js loads on the first export, into export/; the DejaVu faces
# they and the Disegno sheet display share go to fonts/.
# My parts (#311) loads on first use too: wasm-split (binaryen) moves every
# function whose name holds `my_parts` into parts/bikecraft_parts_bg.<hash>.wasm, and
# its texts go to i18n/parts.<code>.json (app/src/forms/componenti/deferred.rs).
# The panel drawings (app/src/forms/panel_diagram.rs, behind forms/diagram.rs) load with it too:
# their functions go to the same module, their texts into parts.<code>.json.
# The chainstay plan view (#269, `chainstay_plan`) moves to the same module and
# loads when the view first opens (app/src/workspace/plan_door.rs).
# Comparison panels and the drivetrain configurator share this module; their
# doors wait for it, and shared helpers stay in primary.
# The workshop, miter, CNC and frame-bag panels (forms/lazy_officina.rs, behind
# forms/officina_door.rs) share it too (dt3 headroom); the Disegno tree group,
# the pack run and the shared helpers stay in primary.
# One build per target folder at a time: web-dist and the patched copies have no lock.
set -e
cd "$(dirname "$0")"
for tool in wasm-opt wasm-split; do
  if [ -z "$BIKECRAFT_NO_WASM_OPT" ] && ! command -v "$tool" >/dev/null; then
    echo "build-web.sh: WARNING: $tool (binaryen) is not installed; the startup module is much larger. Do not publish this build." >&2
    [ -z "$BIKECRAFT_REQUIRE_WASM_OPT" ] || { echo "build-web.sh: BIKECRAFT_REQUIRE_WASM_OPT is set; stopping." >&2; exit 1; }
  fi
done
CARGO_ENCODED_RUSTFLAGS=$(sh ../../scripts/rust-remap-flags.sh)
# Give Cargo a distinct cache entry for builds using the stable crate metadata.
CARGO_ENCODED_RUSTFLAGS="$CARGO_ENCODED_RUSTFLAGS$(printf '\037')--cfg=bikecraft_release_metadata"
BIKECRAFT_RUSTC_WRAPPER=${RUSTC_WRAPPER-${CARGO_BUILD_RUSTC_WRAPPER-}}
RUSTC_WRAPPER="$(CDPATH= cd ../.. && pwd -P)/scripts/wasm-release-rustc.sh"
export CARGO_ENCODED_RUSTFLAGS BIKECRAFT_RUSTC_WRAPPER RUSTC_WRAPPER
: "${CARGO_TARGET_DIR:=target}"
out="$CARGO_TARGET_DIR/web-dist"
mkdir -p "$CARGO_TARGET_DIR"
target=$(cd "$CARGO_TARGET_DIR" && pwd -P)
if command -v sha256sum >/dev/null; then sum=sha256sum; else sum="shasum -a 256"; fi
# patched_copy <crate> <version> <file> <patch>: a private copy of a locked crate with
# one file changed by tools/<patch>.patch, in $target/<patch>; sets $copy. The copy is
# made beside its place and moved there whole. Its stamp, written last, says what it was
# made from: a copy with the right stamp stays untouched, so Cargo does not rebuild it,
# and any other one is made again.
# The version is pinned: an upgrade must change the call, the patch and its checks
# together, and make sure Cargo.lock holds no second version of the crate.
patched_copy() {
  src=$(cargo metadata --locked --format-version 1 --filter-platform wasm32-unknown-unknown |
    python3 -c 'import json, pathlib, sys
p, = (p for p in json.load(sys.stdin)["packages"] if [p["name"], p["version"]] == sys.argv[1:])
print(pathlib.Path(p["manifest_path"]).parent)' "$1" "$2")
  copy="$target/$4"
  CARGO_ENCODED_RUSTFLAGS="$CARGO_ENCODED_RUSTFLAGS$(printf '\037')--remap-path-prefix=$copy=/cargo/$1-$2"
  stamp="$src $(cat "$src/$3" "tools/$4.patch" | $sum)"
  if [ "$(cat "$copy/bikecraft-stamp" 2>/dev/null)" = "$stamp" ]; then return; fi
  rm -rf "$copy.new" "$copy.old"
  cp -R "$src" "$copy.new"
  chmod u+w "$copy.new" "$copy.new/$3"
  patch -s -o "$copy.new/$3" "$src/$3" "tools/$4.patch"
  echo "$stamp" > "$copy.new/bikecraft-stamp"
  if [ -e "$copy" ]; then mv "$copy" "$copy.old"; fi
  mv "$copy.new" "$copy"
  rm -rf "$copy.old"
}
# Web input fixes, until upstream provides them. Native builds use eframe as released.
patched_copy eframe 0.38.0 src/web/events.rs eframe-0.38-web-input
eframe_patch=$copy
# The app draws only PNG pictures inside its SVGs (tests/test_egui_release_gate.py keeps
# it so), but the PDF crates switch on resvg's JPEG, GIF and WebP decoders too. Keep them
# out of the app. The export module below uses resvg as released.
patched_copy resvg 0.47.0 src/image.rs resvg-0.47-web-images
resvg_patch=$copy

# Cargo's JSON messages name the build script's OUT_DIR, where build.rs writes the
# language files fetched on demand (web-i18n/lang.<code>.json).
msgs=$(mktemp)
# BIKECRAFT_EXPORT_SMOKE=1 links the browser export smoke driver (?export_smoke=1,
# app/tests/export-web.cjs); the release build leaves it out.
smoke_feature=""
[ "$BIKECRAFT_EXPORT_SMOKE" = "1" ] && smoke_feature="--features export-smoke"
cargo build --config "paths = ['$eframe_patch', '$resvg_patch']" --locked -p bikecraft-egui --bin bikecraft --profile release-wasm --target wasm32-unknown-unknown \
  $smoke_feature \
  --message-format=json-render-diagnostics > "$msgs"
gen=$(sed -n 's/.*"reason":"build-script-executed".*#bikecraft-egui@[^"]*".*"out_dir":"\([^"]*\)".*/\1/p' "$msgs" | tail -1)
rm -f "$msgs"
# Built on its own so its features (no embedded fonts) stay apart from the app's.
cargo build --locked -p bikecraft-export-wasm --lib --profile release-wasm --target wasm32-unknown-unknown
[ -d "$gen/web-i18n" ] || { echo "build-web.sh: no web-i18n in the build output ($gen)" >&2; exit 1; }
rm -rf "$out" && mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
  --out-name bikecraft "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release-wasm/bikecraft.wasm"
wasm-bindgen --target web --no-typescript --out-dir "$out/export" \
  --out-name bikecraft_export "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release-wasm/bikecraft_export_wasm.wasm"
cp web/index.html web/export-worker.js web/a11y-bridge.js "$out/"
# The tab icon, fetched by the page rather than the module (packaging/icon/build-icons.sh).
cp packaging/icon/favicon.ico packaging/icon/apple-touch-icon.png "$out/"
cp packaging/icon/icon-small.svg "$out/icon.svg"
# The component catalogue stays out of the startup module: index.html fetches it
# beside the module while the module downloads (app/src/engine.rs).
cp ../../src/bikecraft/data/catalog.json "$out/"
cp ../../src/bikecraft/data/sliding_dropouts.json "$out/sliding-dropouts-v1.json"
mkdir -p "$out/fonts"
cp app/assets/fonts/DejaVuSans-subset.ttf ../../crates/bikecraft-sheet-pdf/assets/DejaVuSans.ttf ../../crates/bikecraft-sheet-pdf/assets/DejaVuSansMono.ttf "$out/fonts/"
# One file per language, i18n/lang.<code>.json (merged shell table and Studio's
# table): the page fetches the active one at start, the others on demand. See
# app/src/i18n.rs.
mkdir -p "$out/i18n"
cp "$gen"/web-i18n/lang.*.json "$gen"/web-i18n/parts.*.json "$out/i18n/"
wasm="$out/bikecraft_bg.wasm"
export_wasm="$out/export/bikecraft_export_bg.wasm"
parts_wasm="$out/parts/bikecraft_parts_bg.wasm"
# The features rustc enables by default for wasm32-unknown-unknown.
features="--enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue"
if [ -z "$BIKECRAFT_NO_WASM_OPT" ] && command -v wasm-opt >/dev/null && command -v wasm-split >/dev/null; then
  # Split before optimising, while the functions still have their names. Guard
  # calls to My parts and the plan view, and select comparison and drivetrain
  # functions only when their outside callers go through the guarded doors.
  graph="$out/call-graph.dot"
  # The workshop (lazy_officina) is selected below, with the other pruned families.
  lazy='my_parts|chainstay_plan|panel_diagram'
  # shellcheck disable=SC2086
  wasm-opt -q "$wasm" $features --print-call-graph > "$graph"
  sed -En 's/^  "([^"]*('"$lazy"')[^"]*)" \[style="filled", fillcolor="white"\];$/\1/p' "$graph" | sort -u > "$out/parts.txt"
  calls=$(grep -E '" -> "[^"]*('"$lazy"')' "$graph" |
    grep -v -E '^  "[^"]*('"$lazy"'|componenti::deferred::|workspace::plan_door::|forms::diagram::|forms::officina_door::)[^"]*" ->' || true)
  if [ -n "$calls" ] || ! grep -q my_parts "$out/parts.txt" || ! grep -q chainstay_plan "$out/parts.txt" || ! grep -q panel_diagram "$out/parts.txt"; then
    echo "build-web.sh: My parts, the plan view and the panel drawings must be called only from app/src/forms/componenti/deferred.rs, app/src/workspace/plan_door.rs and app/src/forms/diagram.rs:" >&2
    echo "${calls:-no my_parts, chainstay_plan or panel_diagram functions found}" >&2
    exit 1
  fi
  # LLVM can merge a deferred helper with an unrelated function. Leave shared
  # helpers in primary, along with everything they call, until every remaining
  # call comes from a guarded door or another moved function.
  sh tools/parts-doors-test.sh
  awk -f tools/parts-doors.awk "$graph" >> "$out/parts.txt"
  if ! grep -q 'lazy_compare::' "$out/parts.txt" || ! grep -q 'lazy_drive::window$' "$out/parts.txt"; then
    echo "build-web.sh: guarded comparison or drivetrain functions are missing" >&2
    exit 1
  fi
  if ! grep -q 'lazy_member_mass::report$' "$out/parts.txt"; then
    echo "build-web.sh: guarded member_mass report is missing from the deferred module" >&2
    exit 1
  fi
  if ! grep -q 'lazy_ispezione::build$' "$out/parts.txt"; then
    echo "build-web.sh: guarded ispezione build is missing from the deferred module (called past forms::ispezione_door, or inlined into a startup caller?)" >&2
    exit 1
  fi
  if ! grep -q 'lazy_tavola::paper$' "$out/parts.txt"; then
    echo "build-web.sh: guarded tavola paper is missing from the deferred module (called past forms::tavola_door, or inlined into a startup caller?)" >&2
    exit 1
  fi
  for entry in build action control legend; do
    if ! grep -q "::my_parts_slider::${entry}$" "$out/parts.txt"; then
      echo "build-web.sh: slider $entry missing from the deferred module (inlined into startup?)" >&2
      exit 1
    fi
  done
  for entry in library library_action catalog_details; do
    if ! grep -q "::lazy_parts_shapes::${entry}$" "$out/parts.txt"; then
      echo "build-web.sh: Parts $entry missing from the deferred module" >&2
      exit 1
    fi
  done
  # wasm-split moves named functions only. Include their private callees,
  # including specializations whose symbols have no panel or picker name.
  if ! awk -f tools/parts-helpers.awk "$out/parts.txt" "$graph" > "$out/split.txt"; then
    echo "build-web.sh: cannot identify exports and indirect targets in the WASM call graph" >&2
    exit 1
  fi
  mv "$out/split.txt" "$out/parts.txt"
  # On the list the splitter gets, so no later pass can drop an entry point unseen.
  for entry in workshop miter cnc bag joint_table workshop_action miter_action cnc_action bag_action miter_instant; do
    if ! grep -q "lazy_officina::${entry}\$" "$out/parts.txt"; then
      echo "build-web.sh: guarded officina $entry is missing from the deferred module (called past forms::officina_door, or inlined into a startup caller?)" >&2
      exit 1
    fi
  done
  for entry in build save action; do
    if ! grep -q "lazy_ispezione::${entry}\$" "$out/parts.txt"; then
      echo "build-web.sh: guarded ispezione $entry is missing from the deferred module (called past forms::ispezione_door, or inlined into a startup caller?)" >&2
      exit 1
    fi
  done
  for entry in paper title collection apply_settings collection_action; do
    if ! grep -q "lazy_tavola::${entry}\$" "$out/parts.txt"; then
      echo "build-web.sh: guarded tavola $entry is missing from the deferred module (called past forms::tavola_door, or inlined into a startup caller?)" >&2
      exit 1
    fi
  done
  mkdir -p "$out/parts"
  # shellcheck disable=SC2086
  wasm-split $features --no-placeholders --split-funcs=@"$out/parts.txt" --export-prefix=% --import-namespace=primary \
    -o1 "$out/primary.wasm" -o2 "$parts_wasm" "$wasm"
  mv "$out/primary.wasm" "$wasm"
  rm -f "$graph" "$out/parts.txt"
fi
if [ -z "$BIKECRAFT_NO_WASM_OPT" ] && command -v wasm-opt >/dev/null; then
  optimize() {
    module="$1"
    shift
    # shellcheck disable=SC2086
    wasm-opt -Oz "$@" --strip-debug --strip-producers $features -o "$out/opt.wasm" "$module"
    mv "$out/opt.wasm" "$module"
  }
  # Iterate the size passes on the module downloaded at startup.
  optimize "$wasm" --converge
  optimize "$export_wasm"
  [ ! -f "$parts_wasm" ] || optimize "$parts_wasm"
fi
# The drivetrain configurator's data stays out of the startup module too: the snippet
# fetches it with the late module, by its hash, as it does the module (below).
mkdir -p "$out/parts"
data=../../crates/bikecraft-core/src/drive_config_v1.json
hash=$($sum < "$data" | cut -c1-12)
drive_data="$out/parts/drive_config_v1.$hash.json"
cp "$data" "$drive_data"
snippet=$(grep -l 'parts/drive_config_v1.json' "$out"/snippets/*/*.js || true)
[ -n "$snippet" ] || { echo "build-web.sh: no snippet loads parts/drive_config_v1.json" >&2; exit 1; }
# The snippet also gets the whole digest, which the fetch demands (subresource integrity).
digest=$(sh tools/drive-data-digest.sh "$data")
sed -e "s#parts/drive_config_v1.json#parts/drive_config_v1.$hash.json#" -e "s#DRIVE_DATA_DIGEST#$digest#" "$snippet" > "$snippet.tmp"
mv "$snippet.tmp" "$snippet"
grep -qF "sha256-$digest" "$snippet" || { echo "build-web.sh: the drivetrain data's digest is not in $snippet" >&2; exit 1; }
if [ -f "$parts_wasm" ]; then
  # The module's hash goes into its name and into the snippet that loads it: a tab
  # still running an older startup module then fails to find it (Try again)
  # rather than linking a module made for another build.
  hash=$($sum < "$parts_wasm" | cut -c1-12)
  snippet=$(grep -l 'parts/bikecraft_parts_bg.wasm' "$out"/snippets/*/*.js || true)
  [ -n "$snippet" ] || { echo "build-web.sh: no snippet loads parts/bikecraft_parts_bg.wasm" >&2; exit 1; }
  sed "s#parts/bikecraft_parts_bg.wasm#parts/bikecraft_parts_bg.$hash.wasm#" "$snippet" > "$snippet.tmp"
  mv "$snippet.tmp" "$snippet"
  mv "$parts_wasm" "$out/parts/bikecraft_parts_bg.$hash.wasm"
  parts_wasm="$out/parts/bikecraft_parts_bg.$hash.wasm"
fi
for f in "$wasm" "$out/bikecraft.js" "$out/catalog.json" "$out/sliding-dropouts-v1.json" "$out"/i18n/*.json "$export_wasm" "$out/export/bikecraft_export.js" "$parts_wasm" "$drive_data" \
  "$out/export-worker.js" "$out/a11y-bridge.js" "$out"/fonts/*.ttf "$out"/snippets/*/*.js; do
  [ -f "$f" ] || continue
  gzip -9 -n -k -f "$f"  # -n: no name or timestamp, so builds compare byte for byte
  if command -v brotli >/dev/null; then brotli -f -q 11 -k "$f"; fi
done
raw=$(wc -c < "$wasm"); gz=$(wc -c < "$wasm.gz")
br=$( [ -f "$wasm.br" ] && wc -c < "$wasm.br" || echo -)
echo "wasm: $raw bytes, gzip $gz, brotli $br"
size() { [ -f "$1.br" ] && wc -c < "$1.br" || echo -; }
echo "export wasm: $(wc -c < "$export_wasm") bytes, brotli $(size "$export_wasm")"
[ ! -f "$parts_wasm" ] || echo "My parts wasm: $(wc -c < "$parts_wasm") bytes, brotli $(size "$parts_wasm"); texts: brotli $(size "$out/i18n/parts.it.json")"
echo "drive config data: brotli $(size "$drive_data")"
echo "fonts: brotli $(size "$out/fonts/DejaVuSans.ttf") + $(size "$out/fonts/DejaVuSansMono.ttf")"
echo "catalog: brotli $(size "$out/catalog.json"); English texts: brotli $(size "$out/i18n/lang.en.json")"
