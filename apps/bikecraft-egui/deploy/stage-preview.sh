#!/bin/sh
# Stage the web build for the Cloudflare preview (deploy/wrangler.preview.jsonc).
# Run from apps/bikecraft-egui after build-web.sh:
#   deploy/stage-preview.sh [web-dist] [preview-dist]
# Defaults: ${CARGO_TARGET_DIR:-target}/web-dist and target/preview-dist.
#
# Everything the page loads through the glue goes to a fingerprinted folder,
# a/<hash>/ (hash of its contents): the main module and glue, the wasm-bindgen
# snippets, the export worker and its module (export/), the My parts module
# (parts/, when build-web.sh split it), and the DejaVu faces (fonts/). The component catalogue the page fetches at start is cached on its
# own, at c/<hash>.json (hash of the file), so a new module does not download it
# again; the newest KEEP stay. index.html names that folder, so a new release never mixes files with
# an older one, and the folders of the last KEEP stagings (default 3) stay in the
# destination, so a tab still running an older shell can start its own worker.
# a/ is cached for a year; the page and the language files (i18n/, fetched next
# to the page) revalidate. The preview is marked by a 20-pixel band above the app's
# canvas, not a badge over it: nothing of the app (project tabs, panel buttons)
# can sit under it at any width.
set -e
cd "$(dirname "$0")/.."
src="${1:-${CARGO_TARGET_DIR:-target}/web-dist}"
dst="${2:-target/preview-dist}"
keep="${KEEP:-3}"
mode="${BIKECRAFT_STAGE:-preview}"
case "$mode" in preview|production) ;; *) echo "Invalid stage: $mode" >&2; exit 1 ;; esac
for f in bikecraft.js bikecraft_bg.wasm catalog.json sliding-dropouts-v1.json export-worker.js a11y-bridge.js export/bikecraft_export.js \
  export/bikecraft_export_bg.wasm fonts/DejaVuSans-subset.ttf fonts/DejaVuSans.ttf fonts/DejaVuSansMono.ttf index.html favicon.ico icon.svg apple-touch-icon.png; do
  [ -f "$src/$f" ] || { echo "stage-preview.sh: $src/$f is missing; run build-web.sh" >&2; exit 1; }
done
ls "$src"/parts/drive_config_v1.*.json >/dev/null 2>&1 || { echo "stage-preview.sh: no drivetrain data in $src/parts" >&2; exit 1; }
ls "$src"/snippets/*/*.js >/dev/null 2>&1 || { echo "stage-preview.sh: no snippets in $src" >&2; exit 1; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp "$src/bikecraft.js" "$src/bikecraft_bg.wasm" "$src/export-worker.js" "$src/a11y-bridge.js" "$tmp/"
mkdir -p "$tmp/export" "$tmp/fonts"
cp "$src/export/bikecraft_export.js" "$src/export/bikecraft_export_bg.wasm" "$tmp/export/"
cp "$src/fonts/DejaVuSans-subset.ttf" "$src/fonts/DejaVuSans.ttf" "$src/fonts/DejaVuSansMono.ttf" "$tmp/fonts/"
mkdir -p "$tmp/parts" && cp "$src"/parts/drive_config_v1.*.json "$tmp/parts/"
if ls "$src"/parts/*.wasm >/dev/null 2>&1; then
  cp "$src"/parts/*.wasm "$tmp/parts/"
fi
(cd "$src" && find snippets -name '*.js' -exec sh -c 'mkdir -p "$1/$(dirname "$0")" && cp "$0" "$1/$0"' {} "$tmp" \;)
hash=$(cd "$tmp" && find . -type f | LC_ALL=C sort | xargs shasum -a 256 | shasum -a 256 | cut -c1-12)

mkdir -p "$dst/a"
# Files of the flat layout before U5 (the page now loads everything from a/<hash>/).
rm -rf "$dst/bikecraft.js" "$dst/bikecraft_bg.wasm" "$dst/export-worker.js" "$dst/export" "$dst/fonts" "$dst/snippets"
rm -rf "$dst/a/$hash"
cp -R "$tmp" "$dst/a/$hash"
chmod -R a+rX "$dst/a/$hash"
touch "$dst/a/$hash"
# Keep the newest $keep fingerprinted folders.
ls -t "$dst/a" | tail -n +"$((keep + 1))" | while read -r old; do rm -rf "${dst:?}/a/$old"; done

catalog=$(shasum -a 256 "$src/catalog.json" | cut -c1-12)
mkdir -p "$dst/c"
cp "$src/catalog.json" "$dst/c/$catalog.json"
chmod a+r "$dst/c/$catalog.json"
touch "$dst/c/$catalog.json"
ls -t "$dst/c" | tail -n +"$((keep + 1))" | while read -r old; do rm -f "${dst:?}/c/$old"; done

rm -rf "$dst/i18n" && mkdir -p "$dst/i18n" && cp "$src"/i18n/*.json "$dst/i18n/"
cp "$src/sliding-dropouts-v1.json" "$dst/"
cp "$src/favicon.ico" "$src/icon.svg" "$src/apple-touch-icon.png" "$dst/"
sed -e "s#\"./bikecraft.js\"#\"./a/$hash/bikecraft.js\"#" \
    -e "s#\"./fonts/DejaVuSans-subset.ttf\"#\"./a/$hash/fonts/DejaVuSans-subset.ttf\"#" \
    -e "s#\"./catalog.json\"#\"./c/$catalog.json\"#" \
    "$src/index.html" > "$dst/index.html"
if [ "$mode" = preview ]; then
  sed -e 's#<canvas id="bikecraft_canvas"></canvas>#<div style="height:20px;display:flex;align-items:center;justify-content:center;background:rgb(34,43,53);color:white;font:600 11px system-ui">Anteprima / Preview</div><canvas id="bikecraft_canvas" style="height:calc(100% - 20px)"></canvas>#' \
    "$dst/index.html" > "$tmp/preview.html"
  mv "$tmp/preview.html" "$dst/index.html"
  grep -q "Anteprima / Preview" "$dst/index.html" || { echo "stage-preview.sh: missing preview band" >&2; exit 1; }
fi
grep -q "./a/$hash/bikecraft.js" "$dst/index.html" || { echo "stage-preview.sh: index.html does not import ./bikecraft.js" >&2; exit 1; }
grep -q "./c/$catalog.json" "$dst/index.html" || { echo "stage-preview.sh: index.html does not fetch ./catalog.json" >&2; exit 1; }
python3 ../../scripts/egui_stage_headers.py "$dst/index.html" "$mode" > "$dst/_headers"
printf '/ /index.html 200\n' > "$dst/_redirects"
printf '<!doctype html><meta charset="utf-8"><title>404</title><p>Pagina non trovata / Page not found. <a href="/">BikeCraft</a></p>\n' > "$dst/404.html"
echo "staged $dst (assets in a/$hash)"
