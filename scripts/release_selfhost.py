#!/usr/bin/env python3
"""Build and exercise the self-hosted distribution locally. Publication is manual."""
import argparse
import asyncio
from email import message_from_bytes
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import shlex
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib
from urllib.request import urlopen
from uuid import uuid4
from zipfile import ZipFile

from release_online import ROOT, check_clean_tree


def command(*args, **kwargs):
    print('$', shlex.join(map(str, args)), flush=True)
    start = time.monotonic()
    result = subprocess.run(list(map(str, args)), check=True, **kwargs)
    print(f'  {time.monotonic() - start:.2f} s', flush=True)
    return result.stdout


def output(*args, **kwargs):
    return command(*args, stdout=subprocess.PIPE, text=True, **kwargs).strip()


def sha256(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def free_port():
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return sock.getsockname()[1]


async def mcp_check(prefix, env):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    print('$', shlex.join(prefix), '(initialize, tools/list, tools/call)', flush=True)
    server = StdioServerParameters(command=prefix[0], args=prefix[1:], env=env)
    async with asyncio.timeout(90), stdio_client(server) as streams, ClientSession(*streams) as client:
        identity = await client.initialize()
        tools = await client.list_tools()
        if not tools.tools:
            raise ValueError('Empty MCP tool list')

        async def call(tool, **arguments):
            result = await client.call_tool(tool, arguments)
            if result.isError:
                raise ValueError(f'Installed MCP {tool} rejected a saved Studio assembly: {result.content}')
            return json.loads(result.content[0].text)

        def verify_fields(before, after, *fields):
            for field in fields:
                if json.dumps(before[field], sort_keys=True) != json.dumps(after.get(field), sort_keys=True):
                    raise ValueError(f'Installed MCP changed saved field {field}')

        fixtures = ROOT / 'tests/fixtures/core_contract/v1'
        studies = json.loads((fixtures / 'saved_studies_assembly.json').read_text(encoding='utf-8'))
        edited = (await call('project_geometry', document=studies))['document']
        verify_fields(studies['frame'], edited['frame'], 'studies', 'headset_standard')
        # The core writes the kinematics coordinates as floats. The typed tool
        # must match its wire output when run on the same saved assembly.
        native = await call('core_execute', request={
            'contract_version': 1, 'operation': 'project.geometry', 'payload': {'document': studies},
        })
        if not native['ok']:
            raise ValueError(f'Installed core rejected a saved Studio assembly: {native["errors"]}')
        verify_fields(native['result']['document'], edited, 'suspension_kinematics')

        pinned = json.loads((fixtures / 'pinned_tube_assembly.json').read_text(encoding='utf-8'))
        edited = (await call('project_geometry', document=pinned))['document']
        geometry = pinned['frame']['geometry']
        updated_geometry = edited['frame']['geometry']
        verify_fields(geometry, updated_geometry, 'parts_used')
        verify_fields(geometry['down_tube'], updated_geometry['down_tube'], 'code', 'revision')
        solved = await call('assembly_solve', document=edited)
        if solved['geometry']['tubes']['down_tube']['stock']['code'] != geometry['down_tube']['code']:
            raise ValueError('Installed MCP did not resolve the pinned down tube')
        print(f'MCP {identity.serverInfo.name}: {len(tools.tools)} tools, saved studies and pinned tube passed', flush=True)


def installed_tools(prefix, env):
    command(*prefix, 'bikecraft', '--help', env=env, stdout=subprocess.DEVNULL)
    asyncio.run(mcp_check([*prefix, 'bikecraft-mcp'], env))


def browser(source, evidence, url, env):
    command('node', source / 'scripts/selfhost_egui_smoke.cjs', env={
        **env, 'BIKECRAFT_STUDIO_URL': url, 'BIKECRAFT_UX_ARTIFACTS': str(evidence)})
    return json.loads((evidence / 'result.json').read_text())


def native_archive(source, work, artifacts, evidence, env):
    wheels = work / 'wheels'
    command(sys.executable, source / 'scripts/build_selfhost_wheel.py', '--out-dir', wheels,
            '--target-dir', env.get('BIKECRAFT_RELEASE_TARGET_DIR', work / 'target'), env=env)
    wheel, = wheels.glob('*.whl')
    command(sys.executable, source / 'scripts/package_selfhost.py', '--wheel', wheel, '--out-dir', artifacts)
    archive, = artifacts.glob('*.tar.gz')
    install = work / 'install'
    install.mkdir()
    command('tar', '-xzf', archive, '-C', install)
    package, = install.iterdir()
    missing = subprocess.run(['./start.sh'], cwd=package, env={'PATH': str(work / 'empty-path')},
                             capture_output=True, text=True, timeout=10)
    if missing.returncode != 1 or 'was not found. Install CPython' not in missing.stderr:
        raise ValueError(f'Unexpected missing-interpreter result: {missing}')
    print(missing.stderr.strip())
    port = free_port()
    url = f'http://127.0.0.1:{port}'
    launch_env = {**env, 'BIKECRAFT_PYTHON': sys.executable}
    print(f'$ ./start.sh --port {port}', flush=True)
    started = time.monotonic()
    with (work / 'studio.log').open('w') as log, subprocess.Popen(
            ['./start.sh', '--port', str(port)], cwd=package, env=launch_env,
            stdout=log, stderr=subprocess.STDOUT) as studio:
        try:
            while True:
                if studio.poll() is not None or time.monotonic() - started > 180:
                    raise RuntimeError((work / 'studio.log').read_text())
                try:
                    with urlopen(url, timeout=3):
                        break
                except OSError:
                    time.sleep(0.25)
            print(f'First HTTP 200 after {time.monotonic() - started:.2f} s')
            result = browser(source, evidence / 'native', url, env)
            python = Path(output('./start.sh', '--install-only', cwd=package, env=launch_env))
            runtime = python.parent
            installed_env = {**env, 'PATH': str(runtime) + os.pathsep + env['PATH'],
                             'BIKECRAFT_OUTPUT_DIR': str(package / 'data')}
            installed_tools([], installed_env)
            edited = evidence / 'native/edited.json'
            revision = json.loads(output('bikecraft', 'archive', 'save', edited, env=installed_env))['entry']['revision']
            binary, = runtime.parent.glob('lib/python*/site-packages/bikecraft/_native/bikecraft-core-cli')
            command(sys.executable, '-m', 'pytest', '-q', 'tests/test_selfhost.py', cwd=source,
                    env={**env, 'PYTHONPATH': str(source / 'src'), 'BIKECRAFT_CORE_BINARY': str(binary)})
        finally:
            studio.terminate()
            studio.wait(timeout=30)
    # Repeat the documented update/restore into a second clean extraction.
    backup = work / 'data.tar.gz'
    command('tar', '-czf', backup, '-C', package, 'data')
    update = work / 'update'
    update.mkdir()
    command('tar', '-xzf', archive, '-C', update)
    replacement, = update.iterdir()
    command('tar', '-xzf', backup, '-C', replacement)
    command('./start.sh', '--install-only', cwd=replacement, env=launch_env)
    cli, = replacement.glob('.runtime/*/bin/bikecraft')
    document = json.loads(output(cli, 'archive', 'get', revision,
                                 env={**env, 'BIKECRAFT_OUTPUT_DIR': str(replacement / 'data')}))
    if document != json.loads(edited.read_text()):
        raise ValueError('Restored archive revision differs from the edited project')
    restored, = (replacement / 'data').rglob('model.step')
    if sha256(restored) != sha256(evidence / 'native/model.step'):
        raise ValueError('Restored STEP differs from the download')
    print('Restored project revision and STEP match the original installation.')
    return result


# Debian slim retains the package copyrights even when upstream uses prose
# instead of DEP-5 fields. Include the full notice once for each distinct text.
DEBIAN_INVENTORY = """
from collections import defaultdict
from pathlib import Path
import subprocess
groups = defaultdict(list)
rows = subprocess.check_output(['dpkg-query', '-W', '-f', '${Package} ${Version}\\n'], text=True)
for row in rows.splitlines():
    name = row.split()[0]
    path = Path('/usr/share/doc') / name / 'copyright'
    notice = path.read_text(errors='replace') if path.is_file() else 'Copyright file absent: verify with Debian source.'
    groups[notice].append(row)
for notice, packages in groups.items():
    print('\\n'.join(packages), notice, sep='\\n\\n', end='\\n\\n')
"""


def linux_release(arch, source, work, artifacts, evidence, version, head, base_env):
    target = f'linux/{arch}'
    image = f'bikecraft-selfhost:{version}-{head[:12]}-{arch}'
    project = 'bikecraft-qa-' + uuid4().hex[:12]
    port = free_port()
    url = f'http://127.0.0.1:{port}'
    env = {**base_env, 'BIKECRAFT_IMAGE': image, 'DOCKER_DEFAULT_PLATFORM': target,
           'BIKECRAFT_PORT': str(port), 'BIKECRAFT_PUBLIC_ORIGIN': url,
           'BIKECRAFT_BIND_IP': '127.0.0.1', 'BIKECRAFT_ALLOW_INSECURE_HTTP': '0'}
    compose = ['docker', 'compose', '-p', project, '-f', str(source / 'deploy/selfhost/compose.yaml')]
    command(*compose, 'build', env=env)
    info, = json.loads(output('docker', 'image', 'inspect', image))
    if info['Architecture'] != arch:
        raise ValueError(f'Wrong image architecture for {target}')
    inventory = json.loads((source / 'docs/deploy/selfhost-runtime-inputs.json').read_text())
    installed_env = dict(item.split('=', 1) for item in info['Config']['Env'])
    packages = output('docker', 'run', '--rm', '--network', 'none', '--platform', target, image,
                      'dpkg-query', '-W', '-f', '${binary:Package}\t${Version}\t${source:Package}\t${source:Version}\n')
    if (sorted(packages.splitlines()) != inventory['debian'][arch]
            or any(installed_env.get(key) != value for key, value in inventory['image_python'].items())):
        raise ValueError(f'{target}: image packages differ from the audited corresponding sources')
    command('docker', 'buildx', 'build', '--platform', target, '--target', 'archive',
            '--output', f'type=local,dest={artifacts}', '-f', source / 'deploy/selfhost/Dockerfile', source, env=env)
    machine = {'arm64': 'aarch64', 'amd64': 'x86_64'}[arch]
    archive, = artifacts.glob(f'*-linux-{machine}-*.tar.gz')
    # Network disabled, independent venv. Exercise the shipped launcher on Linux.
    command('docker', 'run', '--rm', '--network', 'none', '--platform', target,
            '-v', f'{archive}:/input.tar.gz:ro', image, 'sh', '-ec',
            'cd /tmp && tar -xzf /input.tar.gz && cd bikecraft-selfhost-* && ./start.sh --install-only'
            ' && .runtime/*/bin/bikecraft --help >/dev/null')
    password = work / f'{arch}.password'
    run = [*compose, 'exec', '-T', 'studio']
    try:
        command(*compose, 'up', '--no-build', '--wait', '--wait-timeout', '240', env=env)
        with password.open('xb') as file:
            os.fchmod(file.fileno(), 0o600)
            command(*run, 'cat', '/data/studio.password', stdout=file, env=env)
        result = browser(source, evidence / arch, url, {**env, 'BIKECRAFT_SMOKE_PASSWORD_FILE': str(password)})
        installed_tools(run, env)
        edited = evidence / arch / 'edited.json'
        with edited.open('rb') as stream:
            command(*run, 'sh', '-ec', 'cat > /tmp/edited.json', stdin=stream, env=env)
        revision = json.loads(output(*run, 'bikecraft', 'archive', 'save', '/tmp/edited.json', env=env))['entry']['revision']
        with (artifacts / f'debian-{arch}.txt').open('wb') as inventory:
            command(*run, 'python', '-', input=DEBIAN_INVENTORY.encode(), stdout=inventory, env=env)
        command(*compose, 'down', env=env)
        backup = work / f'{arch}-data.tar'
        with backup.open('wb') as file:
            command(*compose, 'run', '--rm', '-T', '--no-deps', 'studio', 'tar', '-C', '/data', '-cf', '-', '.',
                    stdout=file, env=env)
        # Restart the original volume, then restore into a separate empty project.
        for prefix in (compose, [*compose[:3], project + '-restore', *compose[4:]]):
            try:
                if prefix != compose:
                    with backup.open('rb') as file:
                        command(*prefix, 'run', '--rm', '-T', '--no-deps', 'studio', 'tar', '-C', '/data',
                                '-xf', '-', stdin=file, env=env)
                command(*prefix, 'up', '--no-build', '--wait', '--wait-timeout', '240', env=env)
                hashes = output(*prefix, 'exec', '-T', 'studio', 'sh', '-ec',
                                'sha256sum /data/studio.password /data/step-studio/step-ocp-*/model.step', env=env)
                reopened = output(*prefix, 'exec', '-T', 'studio', 'bikecraft', 'archive', 'get', revision, env=env)
                if json.loads(reopened) != json.loads(edited.read_text()):
                    raise ValueError('Restored project differs from the edited document')
                if {line.split()[0] for line in hashes.splitlines()} != {sha256(password), sha256(evidence / arch / 'model.step')}:
                    raise ValueError('Password or STEP differs after restart/restore')
            finally:
                command(*prefix, 'down', env=env)
    finally:
        # Only the two disposable, randomly named verification projects.
        for name in (project, project + '-restore'):
            command('docker', 'compose', '-p', name, '-f', compose[-1], 'down', '--volumes', env=env)
    print(f'{target}: restored password, STEP and project revision verified.')
    return {'platform': target, 'image': image, 'id': info['Id'], 'bytes': info['Size'], 'smoke': result}


def verify_archive(archive, source, version):
    root = archive.name.removesuffix('.tar.gz')
    with tarfile.open(archive) as tar:
        package = json.load(tar.extractfile(f'{root}/package.json'))
        inventory = json.loads((source / 'docs/deploy/selfhost-runtime-inputs.json').read_text())
        dependencies = {Path(path).name: digest for path, digest in package['sha256'].items()
                        if path.startswith('wheelhouse/') and path != package['wheel']}
        if dependencies != inventory['wheels'].get('-'.join(package['host'])):
            raise ValueError(f'{archive.name}: wheelhouse differs from the audited corresponding sources')
        wheel_data = tar.extractfile(f'{root}/{package["wheel"]}').read()
        with ZipFile(io.BytesIO(wheel_data)) as wheel:
            dist_info, = (name.removesuffix('/METADATA') for name in wheel.namelist()
                          if name.endswith('.dist-info/METADATA'))
            metadata = message_from_bytes(wheel.read(dist_info + '/METADATA'))
            if (package['version'] != version or metadata['Version'] != version
                    or metadata['License-Expression'] != 'MIT OR Apache-2.0'):
                raise ValueError(f'Inconsistent version or license in {archive.name}')
            for name in ('LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE'):
                original = (source / name).read_bytes()
                if (tar.extractfile(f'{root}/{name}').read() != original
                        or wheel.read(f'{dist_info}/licenses/{name}') != original):
                    raise ValueError(f'Incorrect {name} in {archive.name}')
            for name in ('THIRD-PARTY-NOTICES.txt', 'selfhost-sources.tsv', 'licenses.md'):
                original = (source / 'docs/deploy' / name).read_bytes()
                if (tar.extractfile(f'{root}/{name}').read() != original
                        or wheel.read(f'bikecraft/{name}') != original):
                    raise ValueError(f'Incorrect {name} in {archive.name}')
            if (tar.extractfile(f'{root}/README.md').read()
                    != (source / 'docs/deploy/archive-quick-start.md').read_bytes()):
                raise ValueError(f'Incorrect README.md in {archive.name}')
            for name in ('bikecraft/_native/bikecraft-core-cli',
                         'bikecraft/studio_assets/wasm/bikecraft_wasm_bg.wasm',
                         'bikecraft/studio_assets/wasm/bikecraft_sheet_pdf_bg.wasm'):
                binary = wheel.read(name)
                if any(prefix in binary for prefix in (b'/Users/', b'/Volumes/', b'/private/tmp/')):
                    raise ValueError(f'Local builder path in {archive.name}: {name}')
    return package


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--no-publish', action='store_true', help='Local artifacts only (also the default)')
    parser.add_argument('--source-cache', type=Path, default=ROOT / 'build/selfhost-source-cache',
                        help='Verified corresponding-source download cache')
    parser.add_argument('--expect-commit')
    parser.add_argument('--linux', nargs='*', choices=['amd64', 'arm64'], default=['arm64', 'amd64'],
                        help='Linux image/archive architectures; pass no values for the native archive only')
    parser.add_argument('--evidence', type=Path, help='Keep browser screenshots and downloads here')
    args = parser.parse_args()
    head = check_clean_tree(args.expect_commit)
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']
    if (sys.platform, platform.machine()) != ('darwin', 'arm64'):
        parser.error('The full release matrix starts on macOS arm64.')
    destination = ROOT / 'dist' / f'selfhost-{version}-{head[:12]}'
    if destination.exists():
        parser.error(f'Release already exists: {destination}')
    destination.parent.mkdir(parents=True, exist_ok=True)
    evidence = (args.evidence or ROOT / 'build/selfhost-smoke' / head[:12]).resolve()
    env = dict(os.environ)
    for key in ('PYTHONPATH', 'PYTHONHOME', 'BIKECRAFT_CORE_BINARY', 'BIKECRAFT_SMOKE_PASSWORD_FILE'):
        env.pop(key, None)
    tool = env.get('BIKECRAFT_WASM_BINDGEN') or ROOT / 'build/tools/bin/wasm-bindgen'
    if Path(tool).is_file():
        env['BIKECRAFT_WASM_BINDGEN'] = str(Path(tool).resolve())
    with tempfile.TemporaryDirectory(dir=destination.parent, prefix='.selfhost-') as tmp:
        work = Path(tmp)
        source, artifacts = work / 'source', work / 'artifacts'
        source.mkdir()
        artifacts.mkdir()
        snapshot = work / 'source.tar'
        command('git', '-C', ROOT, 'archive', '--output', snapshot, head)
        command('tar', '-xf', snapshot, '-C', source)
        native = native_archive(source, work, artifacts, evidence, env)
        images = [linux_release(arch, source, work, artifacts, evidence, version, head, env)
                  for arch in dict.fromkeys(args.linux)]
        if images:
            config = json.loads(output('docker', 'compose', '-f', source / 'deploy/selfhost/compose.yaml',
                                       'config', '--format', 'json', '--no-interpolate', '--no-normalize', '--no-path-resolution'))
            studio = config['services']['studio']
            del studio['build']
            studio['image'] = '${BIKECRAFT_IMAGE:-ghcr.io/sebastianmalara/bikecraft:' + version + '}'
            (artifacts / 'compose.yaml').write_text(json.dumps(config, indent=2) + '\n')
        archives = {}
        for archive in sorted(artifacts.glob('*.tar.gz')):
            package = verify_archive(archive, source, version)
            archives[archive.name] = {'host': package['host'], 'bytes': archive.stat().st_size,
                                      'wheel': package['wheel'], 'sha256': sha256(archive),
                                      'dependencies': sorted(Path(p).name for p in package['sha256'] if p.endswith('.whl'))}
        source_tar = artifacts / f'bikecraft-corresponding-sources-{head[:12]}.tar'
        command(sys.executable, source / 'scripts/package_selfhost_sources.py',
                '--out', source_tar, '--cache', args.source_cache.resolve())
        manifest = {'corresponding_sources': {'file': source_tar.name, 'sha256': sha256(source_tar),
                                            'bytes': source_tar.stat().st_size},
                    'version': version, 'commit': head, 'archives': archives, 'images': images, 'native_smoke': native,
                    'builder': {key: output(*cmd, env=env) for key, cmd in {
                        'python': [sys.executable, '--version'], 'rust': ['rustc', '--version'],
                        'wasm_bindgen': [env.get('BIKECRAFT_WASM_BINDGEN', 'wasm-bindgen'), '--version']}.items()}}
        (artifacts / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
        sums = ''.join(f'{sha256(path)}  {path.name}\n' for path in sorted(artifacts.iterdir()))
        (artifacts / 'SHA256SUMS').write_text(sums)
        check_clean_tree(head)
        artifacts.rename(destination)
    print(f'Local release: {destination}')


if __name__ == '__main__':
    main()
