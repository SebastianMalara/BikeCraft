#!/bin/sh
# Renders BikeCraft's platform icons: icon.svg for 64 px and up, icon-small.svg
# (thicker tubes, no grid) for 16 to 48 px so the frame still reads there.
# Needs rsvg-convert; icns needs iconutil (macOS); ico needs ImageMagick 7 (magick).
#   build-icons.sh icns <file.icns>   macOS bundle icon (build-app.sh)
#   build-icons.sh hicolor <dir>      <dir>/<n>x<n>/apps/bikecraft.png (build-packages.sh)
#   build-icons.sh                    rewrites the committed bikecraft.ico (Windows exe
#                                     resource and installer), bikecraft-window.png
#                                     (runtime window icon), favicon.ico (Online, with
#                                     icon-small.svg as its SVG icon) and apple-touch-icon.png
#                                     (180 px, full-bleed navy: iOS rounds it and fills any
#                                     transparent corner with black); run it after editing an SVG.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"

render() { # <size> <out.png>
  src="$here/icon.svg"
  [ "$1" -gt 48 ] || src="$here/icon-small.svg"
  rsvg-convert -w "$1" -h "$1" "$src" -o "$2"
}

# The 16 px favicon frame: crop to the plate (no shadow margin) so the frame gets the whole 16 px.
render_tight() { # <size> <out.png>
  sed 's/viewBox="0 0 1024 1024"/viewBox="100 100 824 824"/' "$here/icon-small.svg" | rsvg-convert -w "$1" -h "$1" -o "$2"
}

case "$#:${1:-}" in
  2:icns)
    tmp="$(mktemp -d)"
    set_dir="$tmp/BikeCraft.iconset"
    mkdir "$set_dir"
    for s in 16 32 128 256 512; do
      render "$s" "$set_dir/icon_${s}x${s}.png"
      render $((s * 2)) "$set_dir/icon_${s}x${s}@2x.png"
    done
    iconutil -c icns "$set_dir" -o "$2"
    rm -rf "$tmp" ;;
  2:hicolor)
    for s in 16 24 32 48 64 128 256 512; do
      mkdir -p "$2/${s}x${s}/apps"
      render "$s" "$2/${s}x${s}/apps/bikecraft.png"
    done ;;
  0:)
    tmp="$(mktemp -d)"
    for s in 16 24 32 48 64 128 256; do render "$s" "$tmp/$s.png"; done
    # magick writes every entry as 32-bit BMP, which every Windows and NSIS version reads.
    magick "$tmp/16.png" "$tmp/24.png" "$tmp/32.png" "$tmp/48.png" "$tmp/64.png" "$tmp/128.png" "$tmp/256.png" \
      "$here/bikecraft.ico"
    render_tight 16 "$tmp/16-tight.png"
    magick "$tmp/16-tight.png" "$tmp/32.png" "$tmp/48.png" "$here/favicon.ico"
    rsvg-convert -w 64 -h 64 "$here/icon-small.svg" -o "$here/bikecraft-window.png"
    rsvg-convert -w 1024 -h 1024 "$here/icon.svg" -o "$tmp/full.png"
    magick "$tmp/full.png" -crop 824x824+100+100 +repage -resize 180x180 -background '#162a47' -alpha remove -alpha off \
      "$here/apple-touch-icon.png"
    rm -rf "$tmp" ;;
  *) echo "Usage: $0 [icns <file.icns> | hicolor <dir>]" >&2; exit 2 ;;
esac
