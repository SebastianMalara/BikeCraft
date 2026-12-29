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
        if (staging / "runtime_build.json").is_file():
            destinations["runtime_build.json"] = "bikecraft/_native/runtime_build.json"
        for filename, destination in destinations.items():
            source = staging / filename
            if not source.is_file():
                raise ValueError(f"Missing wheel runtime file: {filename}")
            build_data["force_include"][str(source)] = destination
        build_data["pure_python"] = False
        build_data["tag"] = tag
