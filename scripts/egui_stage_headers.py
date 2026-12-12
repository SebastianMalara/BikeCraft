"""Generate the egui response policy from the staged HTML."""
import argparse
import base64
import hashlib
from pathlib import Path
import re

from build_static_bundle import RESPONSE_HEADERS, RUNTIME_CACHE


def response_headers(html: str) -> dict[str, str]:
    headers = dict(RESPONSE_HEADERS)
    # Both inline bootstraps are fixed at staging time. Hash after rewriting
    # their asset paths so neither script requires the unsafe-inline exception.
    scripts = re.findall(r"<script(?:\s[^>]*)?>(.*?)</script>", html, re.DOTALL)
    hashes = [
        "'sha256-" + base64.b64encode(hashlib.sha256(script.encode()).digest()).decode() + "'"
        for script in scripts if script
    ]
    name = "Content-Security-Policy"
    script_src = "script-src 'self' 'wasm-unsafe-eval'"
    headers[name] = headers[name].replace(script_src, " ".join([script_src, *hashes]))
    return headers


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("index", type=Path)
    parser.add_argument("mode", choices=["preview", "production"])
    args = parser.parse_args()
    headers = response_headers(args.index.read_text(encoding="utf-8"))
    if args.mode == "preview":
        headers["X-Robots-Tag"] = "noindex"
    print("/*")
    for name, value in headers.items():
        print(f"  {name}: {value}")
    for prefix in ("a", "c"):
        print(f"/{prefix}/*\n  ! Cache-Control\n  Cache-Control: {RUNTIME_CACHE}")
