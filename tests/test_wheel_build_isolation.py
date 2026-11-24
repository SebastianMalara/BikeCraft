"""Wheel builds must stage their own Cargo outputs despite a shared environment."""
from pathlib import Path
import sys

import pytest


@pytest.mark.parametrize("include_leptos", [False, True])
def test_wheel_build_ignores_shared_cargo_target_and_stages_private_outputs(monkeypatch, tmp_path, include_leptos):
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
    pilot_targets = []
    monkeypatch.setenv("BIKECRAFT_WHEEL_LEPTOS", str(shared))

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
        elif command[1] == str(wheel.ROOT / "pilot/leptos/build.py"):
            assert include_leptos and kwargs["cwd"] == wheel.ROOT
            target = Path(command[command.index("--target-dir") + 1])
            stage = Path(command[command.index("--out-dir") + 1])
            assert target.parent == targets[-1].parent == stage.parent
            assert target != targets[-1] and stage != shared
            pilot_targets.append(target)
            stage.mkdir()
            (stage / "bikecraft_leptos_pilot.js").write_text(f"pilot for build {len(targets)}")
        else:
            stage = Path(kwargs["env"]["BIKECRAFT_WHEEL_RUNTIME"])
            if include_leptos:
                pilot = Path(kwargs["env"]["BIKECRAFT_WHEEL_LEPTOS"])
                assert pilot.parent == stage.parent
                assert (pilot / "bikecraft_leptos_pilot.js").read_text() == f"pilot for build {len(targets)}"
            else:
                assert "BIKECRAFT_WHEEL_LEPTOS" not in kwargs["env"]
            assert stage != targets[-1]
            assert (stage / "bikecraft-core-cli").read_text() == f"native for build {len(targets)}"
            for name in ("bikecraft_wasm", "bikecraft_sheet_pdf"):
                assert (stage / f"{name}_bg.wasm").read_text() == f"{name} for build {len(targets)}"

    monkeypatch.setattr(wheel.subprocess, "run", run)
    argv = ["build_macos_wheel.py", "--out-dir", str(tmp_path / "dist")]
    if include_leptos:
        argv.append("--with-leptos")
    monkeypatch.setattr(sys, "argv", argv)
    wheel.main()
    wheel.main()
    assert targets[0] != targets[1] and all(not target.exists() for target in targets)
    assert foreign_native.read_text() == "another revision"
    assert len(set(pilot_targets)) == (2 if include_leptos else 0)
    assert all(not target.exists() for target in pilot_targets)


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


def test_linux_elf_guard_rejects_wrong_arch_and_malformed(tmp_path, monkeypatch):
    import pytest
    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[1] / 'scripts'))
    import build_linux_arm64_wheel as linux
    binary=tmp_path/'core'
    header=bytearray(20);header[:7]=b'\x7fELF\x02\x01\x01';header[16:18]=(3).to_bytes(2,'little');header[18:20]=(183).to_bytes(2,'little')
    binary.write_bytes(header);linux.check_native(binary)
    for change in (lambda h: h.__setitem__(4,1), lambda h: h.__setitem__(5,2),
                   lambda h: h.__setitem__(slice(18,20),(62).to_bytes(2,'little')),
                   lambda h: h.__setitem__(slice(16,18),(1).to_bytes(2,'little'))):
        wrong=header.copy();change(wrong);binary.write_bytes(wrong)
        with pytest.raises(SystemExit,match='AArch64'): linux.check_native(binary)
    binary.write_bytes(b'\x7fELF')
    with pytest.raises(SystemExit,match='AArch64'): linux.check_native(binary)


def test_linux_wheel_private_stage_and_revision_guard(monkeypatch, tmp_path):
    import pytest
    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[1] / 'scripts'))
    import build_linux_arm64_wheel as linux
    monkeypatch.setattr(linux.sys,'platform','linux')
    monkeypatch.setattr(linux.platform,'machine',lambda:'aarch64')
    monkeypatch.setattr(linux,'find_spec',lambda _:True)
    monkeypatch.setattr(linux,'check_native',lambda _:None)
    monkeypatch.setattr(linux,'source_revision',lambda:'revision-a')
    monkeypatch.setattr(sys,'argv',['build_linux_arm64_wheel.py','--out-dir',str(tmp_path/'dist')])
    monkeypatch.setenv('CARGO_TARGET_DIR',str(tmp_path/'foreign'))
    targets=[]
    def run(command,**kwargs):
        if command[0]=='cargo':
            target=Path(command[command.index('--target-dir')+1]);targets.append(target)
            binary=target/linux.NATIVE_TARGET/'release/bikecraft-core-cli';binary.parent.mkdir(parents=True);binary.write_text('native')
        else:
            stage=Path(kwargs['env']['BIKECRAFT_WHEEL_RUNTIME']);assert (stage/'bikecraft-core-cli').read_text()=='native'
            assert (stage/'bikecraft_wasm_bg.wasm').read_text()=='matching wasm'
            out=Path(command[command.index('-d')+1]); (out/'bikecraft-test.whl').write_text('new wheel')
    def wasm(stage,*,target_dir):
        assert target_dir==targets[-1] and target_dir != tmp_path/'foreign'
        (stage/'bikecraft_wasm_bg.wasm').write_text('matching wasm')
    monkeypatch.setattr(linux.subprocess,'run',run);monkeypatch.setattr(linux,'build_wasm',wasm)
    linux.main();assert not targets[0].exists()
    artifact=tmp_path/'dist/bikecraft-test.whl';assert artifact.read_text()=='new wheel'
    artifact.write_text('existing wheel')
    revisions=iter(['revision-a','revision-a','revision-b']);monkeypatch.setattr(linux,'source_revision',lambda:next(revisions))
    with pytest.raises(SystemExit,match='revision changed'):linux.main()
    assert artifact.read_text()=='existing wheel'
    calls=0
    def dirty_after_hatch():
        nonlocal calls
        calls+=1
        if calls==3: raise SystemExit('Linux wheel requires a clean source tree (including untracked files)')
        return 'revision-a'
    monkeypatch.setattr(linux,'source_revision',dirty_after_hatch)
    with pytest.raises(SystemExit,match='clean source tree'):linux.main()
    assert artifact.read_text()=='existing wheel'
    revisions=iter(['revision-a','revision-b']);monkeypatch.setattr(linux,'source_revision',lambda:next(revisions))
    with pytest.raises(SystemExit,match='revision changed'):linux.main()
    assert artifact.read_text()=='existing wheel'
    monkeypatch.setattr(linux.platform,'machine',lambda:'x86_64')
    with pytest.raises(SystemExit):linux.main()


def test_wheel_hook_platform_tags_and_required_staging(monkeypatch, tmp_path):
    import pytest
    import importlib.util
    import types
    stub=types.ModuleType('hatchling.builders.hooks.plugin.interface')
    stub.BuildHookInterface=object
    monkeypatch.setitem(sys.modules, stub.__name__, stub)
    spec=importlib.util.spec_from_file_location('bikecraft_test_hook', Path(__file__).resolve().parents[1]/'hatch_build.py')
    hatch_build=importlib.util.module_from_spec(spec);spec.loader.exec_module(hatch_build)
    CustomBuildHook=hatch_build.CustomBuildHook
    stage=tmp_path/'stage';stage.mkdir()
    for filename in ('bikecraft-core-cli','bikecraft_wasm.js','bikecraft_wasm_bg.wasm',
                     'bikecraft_sheet_pdf.js','bikecraft_sheet_pdf_bg.wasm'):
        (stage/filename).write_text('fixture')
    monkeypatch.setenv('BIKECRAFT_WHEEL_RUNTIME',str(stage))
    hook=object.__new__(CustomBuildHook)
    for system,machine,expected in [('darwin','arm64','py3-none-macosx_11_0_arm64'),('linux','aarch64','py3-none-linux_aarch64'),('linux','x86_64','py3-none-linux_x86_64')]:
        monkeypatch.setattr(hatch_build.sys,'platform',system);monkeypatch.setattr(hatch_build.platform,'machine',lambda:machine)
        data={'force_include':{}};hook.initialize('standard',data)
        assert data['tag']==expected and data['pure_python'] is False and len(data['force_include'])==5
        with pytest.raises(ValueError):hook.initialize('editable',{'force_include':{}})
    monkeypatch.setattr(hatch_build.platform,'machine',lambda:'unsupported')
    with pytest.raises(ValueError):hook.initialize('standard',{'force_include':{}})
    monkeypatch.setattr(hatch_build.platform,'machine',lambda:'aarch64');(stage/'bikecraft_wasm.js').unlink()
    with pytest.raises(ValueError,match='Missing wheel runtime'):hook.initialize('standard',{'force_include':{}})


def test_linux_source_revision_requires_clean_tracked_tree(monkeypatch):
    import pytest
    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[1] / 'scripts'))
    import build_linux_arm64_wheel as linux
    def clean(command, **kwargs):
        return '' if command[1] == 'status' else 'a' * 40
    monkeypatch.setattr(linux.subprocess, 'check_output', clean)
    assert linux.source_revision() == 'a' * 40
    for dirty in (' M source.rs', '?? src/extra.py'):
        monkeypatch.setattr(linux.subprocess, 'check_output', lambda *args, **kwargs: dirty)
        with pytest.raises(SystemExit, match='clean source tree'): linux.source_revision()


def test_runtime_only_snapshot_excludes_later_checkout_edits(monkeypatch, tmp_path):
    import subprocess
    import pytest

    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[1] / 'scripts'))
    from runtime_only_wheel import source_snapshot

    root = tmp_path / 'repo'
    root.mkdir()
    def git(*args):
        return subprocess.check_output(['git', *args], cwd=root, text=True).strip()

    git('init')
    git('config', 'user.email', 'test@example.invalid')
    git('config', 'user.name', 'BikeCraft test')
    file = root / 'Cargo.lock'
    file.write_text('committed')
    git('add', 'Cargo.lock')
    git('commit', '-m', 'Fixture')
    revision = git('rev-parse', 'HEAD')
    snapshot = tmp_path / 'snapshot'
    snapshot.mkdir()
    assert source_snapshot(root, snapshot) == revision
    file.write_text('edited after snapshot')
    assert (snapshot / 'Cargo.lock').read_text() == 'committed'
    assert not (snapshot / '.git').exists()
    with pytest.raises(SystemExit, match='clean source tree'):
        source_snapshot(root, snapshot)


def test_runtime_only_build_id_artifact_validation_and_no_overwrite(monkeypatch, tmp_path):
    import hashlib
    import json
    from zipfile import ZipFile

    import pytest

    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[1] / 'scripts'))
    import runtime_only_wheel as pilot

    staged = tmp_path / 'runtime'
    staged.mkdir()
    for name in pilot.ASSETS:
        (staged / name).write_text(name)
    revision = 'a' * 40
    hashes = {name:'b'*64 for name in pilot.ORACLE_FILES}
    manifest = pilot.write_manifest(staged, revision, '0.1.0', 'aarch64-apple-darwin', hashes)
    data = (staged / pilot.MANIFEST).read_bytes()
    inputs = {key:value for key,value in json.loads(data).items() if key != 'build_id'}
    encoded = json.dumps(inputs, sort_keys=True, separators=(',', ':')).encode()
    assert manifest['build_id'] == hashlib.sha256(encoded).hexdigest()
    assert manifest == pilot.write_manifest(staged, revision, '0.1.0', 'aarch64-apple-darwin', hashes)
    assert data == (staged / pilot.MANIFEST).read_bytes()
    assert manifest['build_id'] != pilot.write_manifest(
        staged, 'c'*40, '0.1.0', 'aarch64-apple-darwin', hashes)['build_id']
    (staged / pilot.MANIFEST).write_bytes(data)

    wheel = tmp_path / 'pilot.whl'
    def archive(*, oracle=None, changed=False):
        with ZipFile(wheel, 'w') as package:
            for name, path in pilot.ASSETS.items():
                package.writestr('bikecraft/' + path,
                                 b'wrong' if changed and name == 'bikecraft_wasm.js' else (staged / name).read_bytes())
            package.writestr('bikecraft/_native/' + pilot.MANIFEST, data)
            if oracle is not None:
                package.writestr(f'bikecraft/{oracle}', 'excluded code')

    archive()
    pilot.validate_wheel(wheel, manifest, staged)
    out = tmp_path / 'out'
    pilot.publish(wheel, out)
    original = (out / wheel.name).read_bytes()
    archive(changed=True)
    with pytest.raises(ValueError, match='asset differs'):
        pilot.validate_wheel(wheel, manifest, staged)
    with pytest.raises(FileExistsError):
        pilot.publish(wheel, out)
    assert (out / wheel.name).read_bytes() == original
    assert list(out.iterdir()) == [out / wheel.name]
    for name in ('_reference_assembly.py', '_reference_geometry.py', 'reference_engine.py'):
        archive(oracle=name)
        with pytest.raises(ValueError, match='includes the Python oracle'):
            pilot.validate_wheel(wheel, manifest, staged)


def test_runtime_only_build_uses_same_snapshot_for_all_artifacts(monkeypatch, tmp_path):
    import hashlib
    import json
    from zipfile import ZipFile
    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[1] / 'scripts'))
    import runtime_only_wheel as pilot

    root = tmp_path / 'repo'
    output = tmp_path / 'output'
    captured = {}

    def snapshot(repo, destination):
        assert repo == root
        captured['source'] = destination
        package = destination / 'src/bikecraft'
        package.mkdir(parents=True)
        for name in pilot.ORACLE_FILES:
            (package / name).write_text(name)
        (destination / 'Cargo.toml').write_text('[workspace.package]\nversion = "0.1.0"\n')
        return 'a' * 40

    def run(command, *, cwd, check, env):
        assert cwd == captured['source'] and check
        assert all(not (cwd / 'src/bikecraft' / name).exists() for name in pilot.ORACLE_FILES)
        if command[0] == 'cargo':
            target = Path(command[command.index('--target-dir') + 1])
            captured['target'] = target
            binary = target / 'aarch64-apple-darwin/release/bikecraft-core-cli'
            binary.parent.mkdir(parents=True)
            binary.write_text('native')
        else:
            staging = Path(env['BIKECRAFT_WHEEL_RUNTIME'])
            destination = Path(command[command.index('-d') + 1])
            destination.mkdir()
            with ZipFile(destination / 'pilot.whl', 'w') as package:
                for name, path in pilot.ASSETS.items():
                    package.write(staging / name, 'bikecraft/' + path)
                package.write(staging / pilot.MANIFEST, 'bikecraft/_native/' + pilot.MANIFEST)

    def wasm(staging, *, target_dir, source_root):
        assert source_root == captured['source'] and target_dir == captured['target']
        for name in pilot.ASSETS:
            if name != 'bikecraft-core-cli':
                (staging / name).write_text(name)

    monkeypatch.setattr(pilot, 'source_snapshot', snapshot)
    monkeypatch.setattr(pilot.subprocess, 'run', run)
    monkeypatch.setattr(pilot, 'build_wasm', wasm)
    pilot.build_runtime_only(root, output, 'aarch64-apple-darwin', lambda path: path.stat())
    with ZipFile(output / 'pilot.whl') as wheel:
        manifest = json.loads(wheel.read('bikecraft/_native/' + pilot.MANIFEST))
    assert manifest['reference_source_sha256'] == {
        name: hashlib.sha256(name.encode()).hexdigest()
        for name in ('_reference_assembly.py', '_reference_geometry.py', 'reference_engine.py')
    }
    assert not captured['source'].exists()
