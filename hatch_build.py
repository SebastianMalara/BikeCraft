"""Opt-in wheel hook for local native-platform distribution builders."""
import os
from pathlib import Path
import platform
import sys

from hatchling.builders.hooks.plugin.interface import BuildHookInterface


class CustomBuildHook(BuildHookInterface):
    def initialize(self, version, build_data):
        machine = platform.machine()
        tags = {("darwin", "arm64"): "py3-none-macosx_11_0_arm64",
                ("linux", "aarch64"): "py3-none-linux_aarch64",
                ("linux", "x86_64"): "py3-none-linux_x86_64"}
        tag = tags.get((sys.platform, machine))
        if version != "standard" or tag is None:
            raise ValueError("The BikeCraft runtime wheel requires a standard macOS arm64 or Linux arm64/x86_64 build.")
        runtime = os.environ.get("BIKECRAFT_WHEEL_RUNTIME")
        if not runtime:
            raise ValueError("Run the platform wheel builder to stage the wheel runtime.")

        staging = Path(runtime)
        destinations = {"bikecraft-core-cli": "bikecraft/_native/bikecraft-core-cli"}
        for name in ("bikecraft_wasm", "bikecraft_sheet_pdf"):
            for filename in (f"{name}.js", f"{name}_bg.wasm"):
                destinations[filename] = f"bikecraft/studio_assets/wasm/{filename}"
        if (staging / "runtime_build.json").is_file():
            destinations["runtime_build.json"] = "bikecraft/_native/runtime_build.json"
        for filename, destination in destinations.items():
            source = staging / filename
            if not source.is_file():
                raise ValueError(f"Missing wheel runtime file: {filename}")
            build_data["force_include"][str(source)] = destination
        web = staging / "egui"
        if web.is_dir():
            for filename in ("index.html", "bikecraft_bg.wasm", "export/bikecraft_export_bg.wasm",
                             "selfhost-tools.js", "headers.json"):
                if not (web / filename).is_file():
                    raise ValueError(f"Missing packaged egui asset: {filename}")
            build_data["force_include"][str(web)] = "bikecraft/_egui_studio"
        # Optional pilot files must already be built; ordinary wheel builds do
        # not invoke Cargo or download any additional dependencies.
        pilot = os.environ.get("BIKECRAFT_WHEEL_LEPTOS")
        if pilot:
            pilot_staging = Path(pilot)
            static = Path(__file__).resolve().parent / "pilot" / "leptos" / "assets"
            for filename in ("index.html", "control.html", "control.js", "pilot-app.js",
                             "pilot-bridge.js", "pilot-style.css", "studio-sleeve-experiment.js"):
                source = static / filename
                if not source.is_file():
                    raise ValueError(f"Missing pilot source file: {filename}")
                build_data["force_include"][str(source)] = f"bikecraft/_leptos_pilot/{filename}"
            bridge = static.parent / "host-experiment" / "bridge.mjs"
            if not bridge.is_file():
                raise ValueError("Missing pilot source file: host-experiment/bridge.mjs")
            build_data["force_include"][str(bridge)] = "bikecraft/_leptos_pilot/host-sleeve-bridge.mjs"
            for filename in ("bikecraft_leptos_pilot.js", "bikecraft_leptos_pilot_bg.wasm"):
                source = pilot_staging / filename
                if not source.is_file():
                    raise ValueError(f"Missing staged pilot file: {filename}")
                build_data["force_include"][str(source)] = f"bikecraft/_leptos_pilot/{filename}"
        build_data["pure_python"] = False
        build_data["tag"] = tag
