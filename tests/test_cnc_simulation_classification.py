"""Every CNC output channel must keep the simulation-only classification.

Scope: the classification travels with the artefact (G-code header, file name,
report scope) on the CLI and MCP channels, the generator refuses profile fields
that could claim otherwise, and the Studio download labels say "simulation".
This does not claim any controller, machine or standards verification.
"""
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result

FIXTURES = Path('tests/fixtures/core_contract/v1')
ASSETS = Path('src/bikecraft/studio_assets')
MITER_DOCUMENT = FIXTURES / 'dropout_miters.json'
DRILL_DOCUMENT = FIXTURES / 'cnc_boss_drill.json'
MITER_PROFILE = ASSETS / 'miter-cnc-example.json'
DRILL_PROFILE = ASSETS / 'miter-cnc-drill-example.json'
ENV = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
HEADER = re.compile(r'\A\(BIKECRAFT (?:X/A|BOSS DRILL) (?:SIMULATION ONLY)')
PRODUCTION_CLAIMS = re.compile(r'production[ _-]?ready|certified|approved|machine[ _-]verified', re.I)


@pytest.fixture(scope='module')
def wide_profile(tmp_path_factory):
    machine = {**json.loads(MITER_PROFILE.read_text()), 'x_range_mm': [-30, 500]}
    path = tmp_path_factory.mktemp('profile') / 'machine.json'
    path.write_text(json.dumps(machine))
    return path


def cli(*args):
    return subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'miter-cnc', *args],
                                   env=ENV, text=True)


def assert_program(text, name=None):
    assert HEADER.match(text), text.splitlines()[:1]
    assert text.splitlines()[0].count('SIMULATION ONLY') == 1
    assert not PRODUCTION_CLAIMS.search(text)
    # A program pauses at M0 before any motion and ends with M2.
    assert 'M0\n' in text and text.rstrip().endswith('M2')
    if name:
        assert name.endswith('-sim.ngc')


def assert_report(report):
    assert report['scope'] == 'simulation_only'
    assert not PRODUCTION_CLAIMS.search(json.dumps(report))


def assert_programs(report):
    """The single-end, both pair programs and the optional drill program."""
    programs = report.get('programs') or [report]
    for program in programs:
        assert_report(program)
        assert program['filename'].endswith('-sim.ngc')
        assert_program(program['gcode'], program['filename'])
        assert any('prima di produrre' in note for note in program['limitations'])
    if report.get('drill'):
        assert_report(report['drill'])
        assert report['drill']['filename'].endswith('-sim.ngc')
        assert_program(report['drill']['gcode'])
        assert report['drill']['limitations']


def test_every_cli_format_stays_classified_as_simulation(wide_profile):
    pair = [str(MITER_DOCUMENT), 'chain_left_bb', '--end-joint', 'chain_left_dropout',
            '--machine', str(wide_profile)]
    for form in ('gcode', 'end-gcode'):
        assert_program(cli(*pair, '--format', form))
    assert_programs(json.loads(cli(*pair)))
    single = [str(FIXTURES / 'road.json'), 'top_head', '--machine', str(MITER_PROFILE)]
    assert_program(cli(*single, '--format', 'gcode'))
    assert_programs(json.loads(cli(*single)))
    drill = [str(DRILL_DOCUMENT), 'top_seat', '--end-joint', 'top_head', '--machine', str(DRILL_PROFILE)]
    assert_program(cli(*drill, '--format', 'drill-gcode'))
    report = json.loads(cli(*drill))
    assert report['drill'] and report['programs']
    assert_programs(report)


@pytest.mark.asyncio
async def test_mcp_reports_and_programs_stay_classified_as_simulation(wide_profile):
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=ENV)
    requests = [
        {'document': json.loads((FIXTURES / 'road.json').read_text()), 'joint': 'top_head',
         'machine': json.loads(MITER_PROFILE.read_text())},
        {'document': json.loads(MITER_DOCUMENT.read_text()), 'joint': 'chain_left_bb',
         'end_joint': 'chain_left_dropout', 'machine': json.loads(wide_profile.read_text())},
        {'document': json.loads(DRILL_DOCUMENT.read_text()), 'joint': 'top_seat',
         'end_joint': 'top_head', 'machine': json.loads(DRILL_PROFILE.read_text())},
    ]
    async with stdio_client(parameters) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        tools = {tool.name: tool for tool in (await session.list_tools()).tools}
        assert 'imulate' in tools['frame_miter_cnc'].description
        assert not PRODUCTION_CLAIMS.search(tools['frame_miter_cnc'].description)
        reports = [decode_result(await session.call_tool('frame_miter_cnc', request))
                   for request in requests]
    assert reports[2]['drill']
    for report in reports:
        assert_programs(report)


@pytest.mark.parametrize('claim', [
    {'scope': 'production'}, {'simulation_only': False}, {'production_ready': True},
    {'postprocessor': 'verified'},
])
def test_machine_profiles_cannot_declare_a_productive_scope(claim):
    request = {'document': json.loads((FIXTURES / 'road.json').read_text()), 'joint': 'top_head',
               'machine': {**json.loads(MITER_PROFILE.read_text()), **claim}}
    with pytest.raises(native_runtime.NativeCoreError):
        native_runtime.run('frame.miter_cnc', request)


@pytest.mark.parametrize('claim', [{'scope': 'production'}, {'production_ready': True}])
def test_drill_profiles_cannot_declare_a_productive_scope(claim):
    machine = json.loads(DRILL_PROFILE.read_text())
    request = {'document': json.loads(DRILL_DOCUMENT.read_text()), 'joint': 'top_seat',
               'end_joint': 'top_head', 'machine': {**machine, 'drill': {**machine['drill'], **claim}}}
    with pytest.raises(native_runtime.NativeCoreError):
        native_runtime.run('frame.miter_cnc', request)


def test_studio_download_labels_keep_saying_simulation():
    """Both G-code download buttons must say 'simulation' in every shipped language."""
    index = (ASSETS / 'index.html').read_text()
    for control in ('cnc-gcode', 'cnc-drill-gcode'):
        button = re.search(rf'<button id="{control}"[^>]*>([^<]*)</button>', index)
        assert button and 'imulazione' in button.group(1), control
    stem = {'messages-fr.js': 'simulation', 'messages-pt.js': 'simula', 'messages-es.js': 'simula',
            'messages-de.js': 'imulation'}
    for filename, word in stem.items():
        text = (ASSETS / filename).read_text()
        for key in ('cnc.gcode', 'cnc.drillGcode'):
            label = re.search(rf'"{re.escape(key)}": "([^"]*)"', text).group(1)
            assert word in label, (filename, key, label)
    text = (ASSETS / 'messages.js').read_text()
    for key in ('cnc.gcode', 'cnc.drillGcode'):
        label = re.search(rf'"{re.escape(key)}": \{{"it": "([^"]*)", "en": "([^"]*)"', text)
        assert 'imulazione' in label.group(1) and 'imulation' in label.group(2), key
