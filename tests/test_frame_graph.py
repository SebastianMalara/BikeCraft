"""Frame -> general graph derivation (criterion: a generic graph from a real topology).

The open branched frame is the real topology used: its material members are
straight round tubes and every extra-tube attachment is in the interior of a
host, so the graph needs member anchors with a fraction. The derivation must
reproduce the solver geometry, the frame's own nominal links and a real STEP,
change when the source changes, and refuse what a graph cannot carry.
"""
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.freecad_export import build_freecad, build_freecad_step
from bikecraft.freecad_runtime import run_freecad_script
from bikecraft.frame_graph import FrameGraphError, frame_to_graph
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'examples/open-branched-frame-study.json'
DERIVED = ROOT / 'examples/open-branched-frame-graph.json'
IDS = {'bb_shell': 'bb-shell', 'head_tube': 'head-tube', 'seat_tube': 'seat-tube',
       'extra_tube_montante-ramo': 'montante-ramo', 'extra_tube_trave-principale': 'trave-principale'}
PROXIES = {'chain_left', 'chain_drive', 'seat_left', 'seat_drive'}


def source():
    return json.loads(SOURCE.read_text())


def normalized():
    """The saved file is a legacy flat document; edits are made on its normalized form."""
    return native_runtime.run('document.normalize', {'document': source()})['document']


def graph_report(graph):
    return native_runtime.run('project.connectivity', {'kind': 'graph', 'document': graph})['graph']


def lerp(a, b, t):
    return [x + (y - x) * t for x, y in zip(a, b)]


def test_derivation_is_deterministic_and_leaves_the_source_unchanged():
    before = SOURCE.read_text()
    first, second = frame_to_graph(source()), frame_to_graph(source())
    assert first == second
    assert SOURCE.read_text() == before
    assert first['graph']['kind'] == 'graph' and first['graph']['graph_version'] == 1
    assert [row['graph_id'] for row in first['conversion']['represented']] == [
        'bb-shell', 'head-tube', 'seat-tube', 'montante-ramo', 'trave-principale']
    assert {row['id'] for row in first['conversion']['excluded']} == PROXIES
    assert all('proxy' in row['reason'] for row in first['conversion']['excluded'])


def test_committed_derived_example_is_what_the_derivation_produces_today():
    """A hand-edited or stale file cannot pass: it must equal a fresh derivation of the source."""
    # The source uses a 109.6 mm head tube to level the original fork
    # (docs/verification/quote-telaio-1.0.md). Its lower datum follows that length.
    assert json.loads(DERIVED.read_text()) == frame_to_graph(source())['graph']


def test_geometry_is_the_solvers_geometry_member_by_member():
    document = source()
    resolved = native_runtime.run('frame.solve', {'document': document})
    geometry = native_runtime.run('document.normalize', {'document': document})['document']['geometry']
    report = graph_report(frame_to_graph(document)['graph'])
    members = {row['id']: row for row in report['members']}
    expected = {
        'head-tube': (resolved['points']['head_bottom'], resolved['points']['head_top'],
                      geometry['head_od'], (geometry['head_od'] - geometry['head_id']) / 2),
        'bb-shell': ([0, -geometry['bb_width'] / 2, 0], [0, geometry['bb_width'] / 2, 0],
                     geometry['bb_od'], 2.0),
        'seat-tube': (resolved['seat_curve']['points'][0], resolved['seat_curve']['points'][-1],
                      geometry['seat_od'], geometry['seat_wall']),
    }
    for tube in resolved['extra_tubes']:
        expected[tube['id']] = (tube['start'], tube['end'], tube['diameter_mm'], tube['wall_mm'])
    assert set(members) == set(expected)
    for name, (start, end, od, wall) in expected.items():
        assert members[name]['start_mm'] == pytest.approx(start, abs=1e-6)
        assert members[name]['end_mm'] == pytest.approx(end, abs=1e-6)
        assert members[name]['diameter_mm'] == pytest.approx(od) and members[name]['wall_mm'] == pytest.approx(wall)
    # Interior attachments are member anchors: no host tube is split, so each member keeps its id.
    anchors = {(row['member'], row['endpoint']): row for row in report['anchors']}
    assert anchors[('trave-principale', 'start')]['host'] == 'seat-tube'
    assert anchors[('trave-principale', 'start')]['fraction'] == pytest.approx(.7)
    assert anchors[('trave-principale', 'end')]['host'] == 'head-tube'
    assert anchors[('trave-principale', 'end')]['fraction'] == pytest.approx(.8)
    assert anchors[('montante-ramo', 'end')]['host'] == 'trave-principale'
    assert anchors[('montante-ramo', 'end')]['fraction'] == pytest.approx(.45)
    assert {row['host_kind'] for key, row in anchors.items() if row['host'] in members} == {'member'}


def test_relations_are_the_frames_own_nominal_links_without_the_proxies():
    document = source()
    frame = native_runtime.run('frame.connectivity', {'document': document})
    report = graph_report(frame_to_graph(document)['graph'])
    frame_links = {tuple(sorted((IDS[c['a']], IDS[c['b']]))) for c in frame['connections']
                   if c['a'] in IDS and c['b'] in IDS}
    graph_links = {tuple(sorted((c['a'], c['b']))) for c in report['connections']}
    assert frame_links == graph_links and len(graph_links) == 5
    assert {c['basis'] for c in report['connections']} == {'declared_member_attachment'}
    frame_components = [sorted(IDS[m] for m in component if m in IDS) for component in frame['components']]
    assert [sorted(c) for c in report['components']] == [c for c in frame_components if c]
    assert report['status'] == frame['status'] == 'nominal_connected'
    # The proxies exist only in the frame report and are exactly the excluded ones.
    assert {m['id'] for m in frame['members']} - set(IDS) == PROXIES


def test_changing_the_source_changes_the_derived_graph_and_not_a_cosmetic_copy():
    committed = json.loads(DERIVED.read_text())
    moved = normalized()
    moved['geometry']['topology']['extra_tubes'][0]['end']['fraction'] = .6
    derived = frame_to_graph(moved)
    assert derived['graph'] != committed
    anchors = {(row['member'], row['endpoint']): row for row in graph_report(derived['graph'])['anchors']}
    assert anchors[('montante-ramo', 'end')]['fraction'] == pytest.approx(.6)
    # Geometry follows the solver after the edit.
    resolved = native_runtime.run('frame.solve', {'document': moved})
    tube = next(t for t in resolved['extra_tubes'] if t['id'] == 'montante-ramo')
    assert anchors[('montante-ramo', 'end')]['position_mm'] == pytest.approx(tube['end'], abs=1e-6)
    # A different host changes the relations, in step with the frame's own links.
    rehosted = normalized()
    rehosted['geometry']['topology']['extra_tubes'][0]['end'] = {'tube': 'head_tube', 'fraction': .3}
    links = {tuple(sorted((c['a'], c['b']))) for c in graph_report(frame_to_graph(rehosted)['graph'])['connections']}
    frame_links = {tuple(sorted((IDS[c['a']], IDS[c['b']]))) for c in
                   native_runtime.run('frame.connectivity', {'document': rehosted})['connections']
                   if c['a'] in IDS and c['b'] in IDS}
    assert links == frame_links and ('head-tube', 'montante-ramo') in links
    # A geometry-only edit moves the members.
    longer = normalized()
    longer['geometry']['reach'] += 20
    assert frame_to_graph(longer)['graph']['members'] != committed['members']


def _geometry(document):
    return document['geometry']


def _refusal_cases():
    def rear(doc):
        _geometry(doc)['rear_triangle'] = json.loads((ROOT / 'examples/mixte-rear-stay-study.json').read_text())['rear_triangle']

    def override(doc):
        _geometry(doc)['tube_overrides'] = {'seat_tube': {
            'stock_length_mm': 600, 'trim_start_mm': 0, 'source': 'regression',
            'stations': [{'s_mm': 0, 'kind': 'round', 'width_mm': 28, 'height_mm': 28, 'wall_mm': 1},
                         {'s_mm': 600, 'kind': 'round', 'width_mm': 28, 'height_mm': 28, 'wall_mm': 1}]}}

    def collision(doc):
        _geometry(doc)['topology']['extra_tubes'][0]['id'] = 'head-tube'

    def rear_host(doc):
        _geometry(doc)['topology']['extra_tubes'][0]['end'] = {'tube': 'rear_chain_left', 'fraction': .5}

    def joint(doc):
        _geometry(doc)['topology']['joints'] = [{'id': 'knee', 'position_mm': [100, 0, 100]}]

    return [
        ('rear triangle', rear, 'rear_triangle'),
        ('tube override', override, 'custom tube overrides'),
        ('tapered head', lambda d: _geometry(d).update(head_upper_od=60), 'tapered head tube'),
        ('bent seat tube', lambda d: _geometry(d).update(seat_bend_offset=15), 'bent seat tube'),
        ('legacy yoke', lambda d: _geometry(d).update(chainstay_layout='legacy_yoke'), 'tubular chainstay'),
        ('id collision', collision, 'collides'),
        ('rear host', rear_host, 'which the graph does not represent'),
        ('joints', joint, 'joints are not converted'),
        ('seat sleeve', lambda d: _geometry(d).update(seat_sleeve={'length_mm': 80, 'outer_diameter_mm': 32, 'wall_mm': 1}), 'sleeves'),
    ]


@pytest.mark.parametrize('label,edit,reason', _refusal_cases(), ids=[c[0] for c in _refusal_cases()])
def test_unrepresentable_geometry_is_refused_with_its_reason(label, edit, reason):
    document = copy.deepcopy(normalized())
    edit(document)
    try:
        result = frame_to_graph(document)
    except FrameGraphError as error:
        assert any(reason in text for text in error.reasons), error.reasons
    except native_runtime.NativeCoreError:
        pass  # the frame model itself rejects this edit; nothing is converted
    else:
        pytest.fail(f'{label}: converted instead of refused: {result["conversion"]}')


def test_ordinary_frames_with_butted_catalog_tubes_are_refused():
    road = json.loads((ROOT / 'tests/fixtures/core_contract/v1/road.json').read_text())
    with pytest.raises(FrameGraphError) as error:
        frame_to_graph(road)
    assert len(error.value.reasons) == 2 and all('butted catalog tube' in r for r in error.value.reasons)
    for name in ('step-through-study.json', 'mixte-study.json'):
        with pytest.raises(FrameGraphError):
            frame_to_graph(json.loads((ROOT / 'examples' / name).read_text()))


@pytest.mark.parametrize('name', ['tandem-study-document.json', 'bakfiets-study-document.json',
                                  'power-unit-study-document.json', 'general-graph-study.json'])
def test_other_document_kinds_are_not_frames(name):
    with pytest.raises(FrameGraphError, match='only a saved frame document'):
        frame_to_graph(json.loads((ROOT / 'examples' / name).read_text()))


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_step_of_the_derived_graph_matches_the_frame_bodies(tmp_path):
    document = source()
    graph = frame_to_graph(document)['graph']
    frame_native = tmp_path / 'frame.FCStd'
    frame_bodies = build_freecad(document, frame_native)['bodies']
    native = build_freecad(graph, tmp_path / 'graph.FCStd')
    assert native['profile'] == 'explicit-general-graph-v1' and len(native['bodies']) == 5
    pairs = {'bb-shell': 'bb_shell', 'head-tube': 'head_tube', 'seat-tube': 'seat_tube',
             'montante-ramo': 'extra_montante-ramo', 'trave-principale': 'extra_trave-principale'}
    # The frame export is ground-aligned, but the derived graph describes
    # members in construction axes. Undo the pitch before measuring bounds.
    pitch = native_runtime.run('frame.solve', {'document': document})['ground_pitch_deg']
    probe = tmp_path / 'frame_bounds.py'
    probe.write_text("""import json, sys
import FreeCAD as App
doc = App.openDocument(sys.argv[1])
bounds = {}
for name, object_name in json.loads(sys.argv[2]).items():
    shape = doc.getObject(object_name).Shape.copy()
    shape.rotate(App.Vector(), App.Vector(0, 1, 0), float(sys.argv[3]))
    box = shape.optimalBoundingBox(False, False)
    bounds[name] = [[box.XMin, box.YMin, box.ZMin], [box.XMax, box.YMax, box.ZMax]]
print(json.dumps(bounds))
""")
    objects = {name: frame_bodies[name]['object'] for name in pairs.values()}
    measured = run_freecad_script(probe, [str(frame_native), json.dumps(objects), str(pitch)])
    bounds = json.loads(measured.stdout)
    for graph_name, frame_name in pairs.items():
        mine, theirs = native['bodies'][graph_name], frame_bodies[frame_name]
        assert mine['volume_mm3'] == pytest.approx(theirs['volume_mm3'], rel=1e-6)
        for low_high_mine, low_high_theirs in zip(mine['bbox_mm'], bounds[frame_name], strict=True):
            assert low_high_mine == pytest.approx(low_high_theirs, abs=1e-6)
    step = build_freecad_step(graph, tmp_path / 'graph.step')
    assert step['solid_count'] == step['validated_bodies'] == 5 and step['matching'] == 'geometry_multiset'
    assert step['sha256'] == hashlib.sha256((tmp_path / 'graph.step').read_bytes()).hexdigest()
    # No seat tube is invented beyond the frame's own seat-tube member.
    assert set(native['bodies']) == set(pairs)


@pytest.mark.asyncio
async def test_cli_and_mcp_return_the_same_derivation(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    expected = frame_to_graph(source())
    full = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'frame-graph', str(SOURCE)], env=env, text=True, timeout=60))
    only = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'frame-graph', str(SOURCE), '--graph-only'], env=env, text=True, timeout=60))
    assert full == expected and only == expected['graph']
    saved = tmp_path / 'graph.json'
    saved.write_text(json.dumps(only))
    graph = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'project-connectivity', str(saved)], env=env, text=True, timeout=60))
    assert graph['graph']['status'] == 'nominal_connected'
    refused = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'frame-graph',
                              str(ROOT / 'tests/fixtures/core_contract/v1/road.json')],
                             env=env, text=True, capture_output=True, timeout=60)
    assert refused.returncode == 2 and 'butted catalog tube' in refused.stderr
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('frame_to_graph', {'document': source()})
        assert not reply.isError and decode_result(reply) == expected
        bad = await session.call_tool('frame_to_graph', {'document': json.loads(
            (ROOT / 'tests/fixtures/core_contract/v1/road.json').read_text())})
        assert bad.isError
