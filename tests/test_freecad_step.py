"""Verified STEP export through local FreeCAD; no SolidCraft process."""

import copy
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from types import SimpleNamespace

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import freecad_export
from bikecraft.solidcraft import decode_result


def fixture(path):
    return json.loads(Path(path).read_text())


def test_geometric_multiset_allows_duplicates_and_reassigns_ambiguous_matches():
    from bikecraft.freecad_step_match import matches_multiset

    def shape(volume):
        return {
            'volume_mm3': volume,
            'center_mm': [0, 0, 0],
            'bbox_mm': [[0, 0, 0], [1, 1, 1]],
        }

    assert matches_multiset([shape(100), shape(100)], [shape(100), shape(100)])
    assert matches_multiset(
        [shape(100), shape(100.000015)], [shape(100.000008), shape(99.999992)]
    )
    assert not matches_multiset([shape(100), shape(100)], [shape(100)])
    assert not matches_multiset([shape(100), shape(101)], [shape(100), shape(100)])


def test_step_output_is_atomic_and_requires_verified_worker(tmp_path, monkeypatch):
    target = tmp_path / 'model.step'
    target.write_bytes(b'keep')
    with pytest.raises(FileExistsError):
        freecad_export.build_freecad_step({}, target)
    assert target.read_bytes() == b'keep'
    with pytest.raises(ValueError, match='ending in'):
        freecad_export.build_freecad_step({}, tmp_path / 'bad.fcstd')
    target.unlink()

    def source(_document, path):
        path.write_bytes(b'native')
        return {
            'sha256': 'abc',
            'profile': 'frame',
            'document_sha256': 'xyz',
            'bodies': {'tube': {}},
        }

    def unverified(_worker, args, *, timeout_seconds):
        assert timeout_seconds == freecad_export._EXPORT_WORKER_TIMEOUT_SECONDS
        Path(args[2]).write_bytes(b'unverified step')
        return SimpleNamespace(
            stdout=json.dumps(
                {
                    'units': 'mm',
                    'solid_count': 0,
                    'validated_bodies': 0,
                    'source_fcstd_sha256': 'abc',
                }
            )
        )

    monkeypatch.setattr(freecad_export, 'build_freecad', source)
    monkeypatch.setattr(freecad_export, 'run_freecad_script', unverified)
    with pytest.raises(ValueError, match='verification report'):
        freecad_export.build_freecad_step({}, target)
    assert not target.exists() and list(tmp_path.iterdir()) == []


def test_bucket_step_plan_uses_the_hollow_body_contract():
    from bikecraft.freecad_plan import make_freecad_plan
    document = fixture('examples/bakfiets-bucket-study-document.json')
    snapshot = copy.deepcopy(document)
    plan = make_freecad_plan(document)
    assert plan['profile'] == 'nominal-long-john-bucket-v1'
    assert len(plan['bodies']) == 17
    bucket = next(body for body in plan['bodies'] if body['name'] == 'bakfiets_bucket')
    assert bucket['kind'] == 'open_bucket' and bucket['wall_mm'] == 5
    assert document == snapshot


@pytest.mark.asyncio
@pytest.mark.skipif(
    os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
    reason='Requires a local FreeCAD Python runtime',
)
async def test_real_step_frame_and_long_john_cli_mcp(tmp_path, monkeypatch):
    # FreeCAD is found by its absolute bundle path; no SolidCraft executable on PATH.
    monkeypatch.setenv('PATH', '/usr/bin:/bin')
    assert shutil.which('solidcraft-cli') is None
    for label, source, count, profile in [
        ('road', 'tests/fixtures/core_contract/v1/road.json', 9, 'frame'),
        ('cargo', 'examples/bakfiets-study-document.json', 16, 'nominal-long-john-v1'),
        ('cargo-bucket', 'examples/bakfiets-bucket-study-document.json', 17,
         'nominal-long-john-bucket-v1'),
    ]:
        document = fixture(source)
        target = tmp_path / (label + '.step')
        report = json.loads(
            subprocess.check_output(
                [
                    sys.executable,
                    '-m',
                    'bikecraft.cli',
                    'freecad-step',
                    source,
                    str(target),
                ],
                text=True,
                timeout=180,
            )
        )
        assert (
            report['profile'] == profile
            and report['solid_count'] == report['validated_bodies'] == count
        )
        assert report['units'] == 'mm' and report['matching'] == 'geometry_multiset'
        assert report['scope'] == 'solid_geometry_only'
        assert report['sha256'] == hashlib.sha256(target.read_bytes()).hexdigest()
        data = target.read_bytes()
        assert data.startswith(b'ISO-10303-21;') and b'SI_UNIT(.MILLI.,.METRE.)' in data
        assert (
            b'Datum_' not in data and b'BBOuter' not in data and b'BBBore' not in data
        )
        assert not list(tmp_path.glob('*.FCStd'))
        env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path / 'mcp')}
        async with stdio_client(
            StdioServerParameters(
                command=sys.executable, args=['-m', 'bikecraft.server'], env=env
            )
        ) as (reader, writer):
            async with ClientSession(reader, writer) as session:
                await session.initialize()
                response = await session.call_tool(
                    'freecad_step', {'document': document}
                )
                assert not response.isError
                mcp = decode_result(response)
        assert mcp['profile'] == profile and mcp['solid_count'] == count
        assert mcp['document_sha256'] == report['document_sha256']
        assert (
            hashlib.sha256(Path(mcp['path']).read_bytes()).hexdigest() == mcp['sha256']
        )


@pytest.mark.parametrize(
    'source,count,profile',
    [
        (
            'tests/fixtures/core_contract/v1/assembly_flat.json',
            27,
            'frame_wheels_and_front_end',
        ),
        ('examples/tandem-study-document.json', 11, 'nominal-planar-tandem-v1'),
        ('examples/step-through-study.json', 9, 'frame'),
        ('examples/custom-joint-frame-study.json', 11, 'frame'),
    ],
)
@pytest.mark.skipif(
    os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
    reason='Requires a local FreeCAD Python runtime',
)
def test_real_step_other_supported_profiles(tmp_path, source, count, profile):
    result = freecad_export.build_freecad_step(fixture(source), tmp_path / 'model.step')
    assert (
        result['profile'] == profile
        and result['solid_count'] == result['validated_bodies'] == count
    )
    assert result['units'] == 'mm' and result['matching'] == 'geometry_multiset'


@pytest.mark.parametrize('factory', ['_custom_profile_frame', '_constant_fillet_frame'])
@pytest.mark.skipif(
    os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
    reason='Requires a local FreeCAD Python runtime',
)
def test_real_step_existing_custom_tube_profiles(tmp_path, factory):
    import runpy

    document = runpy.run_path('tests/test_freecad_export.py')[factory]()
    result = freecad_export.build_freecad_step(document, tmp_path / 'custom.step')
    assert result['profile'] == 'frame' and result['solid_count'] == 9
    assert result['units'] == 'mm' and result['matching'] == 'geometry_multiset'
