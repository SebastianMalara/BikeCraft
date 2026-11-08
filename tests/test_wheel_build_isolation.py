"""Wheel builds must stage their own Cargo outputs despite a shared environment."""
from pathlib import Path
import sys


def test_wheel_build_ignores_shared_cargo_target_and_stages_private_outputs(monkeypatch, tmp_path):
    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[1] / "scripts"))
    import build_macos_wheel as wheel

    shared = tmp_path / "shared"
    foreign_native = shared / wheel.NATIVE_TARGET / "release" / "bikecraft-core-cli"
    foreign_native.parent.mkdir(parents=True)
    foreign_native.write_text("foreign native")
    monkeypatch.setenv("CARGO_TARGET_DIR", str(shared))
    monkeypatch.setenv("BIKECRAFT_WASM_BINDGEN", "test-wasm-bindgen")
    monkeypatch.setattr(wheel.sys, "platform", "darwin")
    monkeypatch.setattr(wheel.platform, "machine", lambda: "arm64")
    monkeypatch.setattr(wheel, "find_spec", lambda _: True)
    monkeypatch.setattr(wheel, "check_native", lambda path: None)
    monkeypatch.setattr(wheel.subprocess, "check_output", lambda *args, **kwargs: "wasm-bindgen 0.2.106")
    targets = []

    def run(command, **kwargs):
        if command[0] == "cargo":
            platform = command[command.index("--target") + 1]
            target = Path(command[command.index("--target-dir") + 1])
            out = target / platform / "release"
            out.mkdir(parents=True)
            if platform == wheel.NATIVE_TARGET:
                targets.append(target)
                (out / "bikecraft-core-cli").write_text(f"native for build {len(targets)}")
            else:
                assert target == targets[-1]
                # Another checkout may rebuild its own shared paths at any time.
                foreign_native.write_text("another revision")
                for name in ("bikecraft_wasm", "bikecraft_sheet_pdf"):
                    (out / f"{name}.wasm").write_text(f"{name} for build {len(targets)}")
        elif command[0] == "test-wasm-bindgen":
            stage = Path(command[command.index("--out-dir") + 1])
            name = command[command.index("--out-name") + 1]
            source = Path(command[-1])
            assert source.is_relative_to(targets[-1])
            (stage / f"{name}_bg.wasm").write_bytes(source.read_bytes())
        else:
            stage = Path(kwargs["env"]["BIKECRAFT_WHEEL_RUNTIME"])
            assert stage != targets[-1]
            assert (stage / "bikecraft-core-cli").read_text() == f"native for build {len(targets)}"
            for name in ("bikecraft_wasm", "bikecraft_sheet_pdf"):
                assert (stage / f"{name}_bg.wasm").read_text() == f"{name} for build {len(targets)}"

    monkeypatch.setattr(wheel.subprocess, "run", run)
    monkeypatch.setattr(sys, "argv", ["build_macos_wheel.py", "--out-dir", str(tmp_path / "dist")])
    wheel.main()
    wheel.main()
    assert targets[0] != targets[1] and all(not target.exists() for target in targets)
    assert foreign_native.read_text() == "another revision"


def test_standalone_wasm_build_still_uses_configured_cargo_output(monkeypatch, tmp_path):
    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[1] / "scripts"))
    import build_wasm as wasm

    monkeypatch.setattr(wasm, "ROOT", tmp_path)
    monkeypatch.setenv("CARGO_TARGET_DIR", "source-target")
    monkeypatch.setenv("BIKECRAFT_WASM_BINDGEN", "test-wasm-bindgen")
    monkeypatch.setattr(wasm.subprocess, "check_output", lambda *args, **kwargs: "wasm-bindgen 0.2.106")
    commands = []
    monkeypatch.setattr(wasm.subprocess, "run", lambda command, **kwargs: commands.append(command))
    wasm.build_wasm(tmp_path / "output")
    assert "--target-dir" not in commands[0]
    assert [Path(command[-1]).parent for command in commands[1:]] == [
        tmp_path / "source-target" / "wasm32-unknown-unknown" / "release",
    ] * 2
