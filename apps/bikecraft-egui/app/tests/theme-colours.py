"""Audit production colours in the egui app and kit.

The theme owns paint colours. White SVG icon pixels are texture masks, tinted
by kit::icons at draw time. The transparent GPU clear preserves the viewport
under the mesh. Black and white in the photo marker XML are source values
that are replaced with accent tokens from the marker's data-theme role.
"""

import re
from pathlib import Path


WORKSPACE = Path(__file__).resolve().parents[2]
HEX = re.compile(r"(?<![\w/])#([0-9a-f]{3,8})(?!\w)", re.I)
COLOUR = re.compile(
    r"\b(?:Color32|ColorU8|Color|Rgba)::(?:(?:from_\w+|new)\s*\(\s*(?=[\d.-])|(?-i:[A-Z_]{3,})\b)"
    r"|\b(?:rgb|rgba)\(\s*[\d.]"
    r"|(?:fill|stroke|stop-color|flood-color)\s*=\s*[\x22\x27](?:white|black|red|green|blue)\b",
    re.I,
)

failures = []
for folder in ("app/src", "kit/src", "export-wasm/src", "web"):
    for file in (WORKSPACE / folder).rglob("*"):
        if file.suffix not in {".rs", ".html", ".js"} or file.name == "theme.rs":
            continue
        path = file.relative_to(WORKSPACE).as_posix()
        source = re.split(r"#\[cfg\(test\)\]\s*mod tests", file.read_text(), maxsplit=1)[0]
        for number, line in enumerate(source.splitlines(), 1):
            if line.lstrip().startswith("//"):
                continue
            if path == "app/src/model3d/gpu.rs" and "wgpu::Color::TRANSPARENT" in line:
                continue
            if path == "app/src/forms/confronta.rs" and 'data-theme="marker' in line:
                continue
            if HEX.search(line) or COLOUR.search(line):
                failures.append(f"{path}:{number}: {line.strip()}")

for file in (WORKSPACE / "kit/assets/icons").glob("*.svg"):
    for swatch in HEX.findall(file.read_text()):
        if swatch.lower() not in {"fff", "ffffff"}:
            failures.append(f"{file.relative_to(WORKSPACE)}: coloured icon mask #{swatch}")

if failures:
    raise SystemExit("\n".join(failures))
print("Colour audit passed. Remaining literals are white icon masks, a transparent GPU clear, and recoloured SVG marker inputs.")
