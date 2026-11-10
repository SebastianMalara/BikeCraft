"""Member anchors of the general graph: an endpoint on another member's axis, additive and declared."""
import copy
import json
from pathlib import Path

import pytest

from bikecraft import native_runtime

ROOT = Path(__file__).resolve().parents[1]


def base():
    return {'graph_version': 1, 'kind': 'graph', 'name': 'Member anchors',
            'datums': [{'id': 'origin'}],
            'members': [
                {'id': 'host', 'start': {'datum': 'origin'},
                 'end': {'datum': 'origin', 'offset_mm': [400, 0, 0]}, 'diameter_mm': 30, 'wall_mm': 1},
                {'id': 'branch', 'start': {'member': 'host', 'fraction': .25},
                 'end': {'datum': 'origin', 'offset_mm': [100, 0, 300]}, 'diameter_mm': 20, 'wall_mm': 1}]}


def report(document):
    return native_runtime.run('project.connectivity', {'kind': 'graph', 'document': document})['graph']


def test_interior_attachment_resolves_links_and_keeps_the_host_whole():
    result = report(base())
    members = {row['id']: row for row in result['members']}
    assert members['branch']['start_mm'] == pytest.approx([100, 0, 0])
    assert members['host']['start_mm'] == pytest.approx([0, 0, 0]) and members['host']['end_mm'] == pytest.approx([400, 0, 0])
    assert len(result['members']) == 2  # nothing was split
    assert result['connections'] == [{'a': 'branch', 'b': 'host', 'basis': 'declared_member_attachment'}]
    anchor = next(row for row in result['anchors'] if row['member'] == 'branch' and row['endpoint'] == 'start')
    assert anchor['host'] == 'host' and anchor['host_kind'] == 'member' and anchor['fraction'] == .25
    assert anchor['position_mm'] == pytest.approx([100, 0, 0])
    assert result['status'] == 'nominal_connected' and len(result['components']) == 1


def test_resolution_does_not_depend_on_member_order():
    document = base()
    document['members'].reverse()
    assert report(document) == report(base())


def test_both_ends_on_the_same_host_make_one_connection():
    document = base()
    document['members'][1]['end'] = {'member': 'host', 'fraction': .9}
    assert len(report(document)['connections']) == 1


@pytest.mark.parametrize('edit,message', [
    (lambda d: d['members'][1].update(start={'member': 'ghost', 'fraction': .5}), 'missing member'),
    (lambda d: d['members'][1].update(start={'member': 'branch', 'fraction': .5}), 'itself'),
    (lambda d: d['members'][1].update(start={'member': 'host'}), 'requires a fraction'),
    (lambda d: d['members'][1].update(start={'datum': 'origin', 'fraction': .5}), 'only on a member attachment'),
    (lambda d: d['members'][1].update(start={'member': 'host', 'fraction': 1.5}), 'from 0 to 1'),
    (lambda d: d['members'][1].update(start={'member': 'host', 'fraction': -.1}), 'from 0 to 1'),
    (lambda d: d['members'][1].update(start={'member': 'host', 'fraction': .5, 'offset_mm': [1, 0, 0]}), 'cannot carry an offset'),
    (lambda d: d['members'][1].update(start={'member': 'host', 'datum': 'origin', 'fraction': .5}), 'exactly one'),
    (lambda d: d['members'][0].update(end={'member': 'branch', 'fraction': .5}), 'cycle'),
    (lambda d: d['members'][1].update(start={'member': 'host', 'fraction': 0.}, end={'member': 'host', 'fraction': 0.}), 'identical endpoints'),
])
def test_invalid_member_attachments_are_rejected(edit, message):
    document = base()
    edit(document)
    with pytest.raises(native_runtime.NativeCoreError, match=message):
        report(document)


def test_existing_graph_documents_are_unchanged():
    for name in ('general-graph-study.json', 'general-graph-coaxial-joint-study.json'):
        result = report(json.loads((ROOT / 'examples' / name).read_text()))
        assert all(row['host_kind'] != 'member' for row in result['anchors'])
        assert not any(c['basis'] == 'declared_member_attachment' for c in result['connections'])
