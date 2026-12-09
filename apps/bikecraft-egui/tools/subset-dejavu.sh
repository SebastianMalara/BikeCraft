#!/bin/sh
# Writes app/assets/fonts/DejaVuSans-subset.ttf: DejaVu Sans cut to the Unicode blocks the
# app draws (Latin, Greek, punctuation, arrows, maths, technical symbols such as ⌘ ⇧ ⌃,
# boxes and shapes). It renders the drawing's text and backs up IBM Plex for symbols.
# The PDF exporter (crates/bikecraft-sheet-pdf) keeps the full font. Needs fonttools.
set -e
cd "$(dirname "$0")/.."
pyftsubset ../../crates/bikecraft-sheet-pdf/assets/DejaVuSans.ttf \
  --unicodes="U+0020-007E,U+00A0-024F,U+0370-03FF,U+2000-206F,U+20A0-20CF,U+2100-214F,U+2190-21FF,U+2200-22FF,U+2300-23FF,U+2460-24FF,U+2500-25FF,U+2600-26FF,U+2700-27BF" \
  --layout-features='*' --glyph-names --symbol-cmap --legacy-cmap --notdef-glyph --notdef-outline \
  --name-IDs='*' --name-legacy --name-languages='*' --no-hinting \
  --output-file=app/assets/fonts/DejaVuSans-subset.ttf
