"""What ``end_on_dropout`` alone connects on a seat-tube-less frame.

Without a chain stay ``start_host`` the chain stays are linked only to their
dropout plates, so the graph becomes one component only through the plates and
the seat stays. The chain stay attachment to ``bb_shell`` is declared by the
connected fixture (``test_freecad_seatless_rear_connected.py``). No joint is
inferred from contact or from the abstract ``bb`` datum.
"""
import copy
import hashlib
import json
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime
from bikecraft.freecad_export import build_freecad_step
from bikecraft.models import FrameSpec

ROOT = Path(__file__).resolve().parents[1]
HOSTED = ROOT / 'examples/seat-tube-less-rear-hosted-study.json'
CHAINS = ('rear_chain_left', 'rear_chain_drive')


def probe(roles=('chain_left', 'chain_drive', 'seat_left', 'seat_drive')):
    """The hosted fixture with end_on_dropout set; generated, not a committed fixture."""
    document = json.loads(HOSTED.read_text())
    for role in roles:
        document['geometry']['rear_triangle']['stays'][role]['end_on_dropout'] = True
    return document


def links_of(report, member):
    return sorted((c['basis'], c['b'] if c['a'] == member else c['a'])
                  for c in report['connections'] if member in (c['a'], c['b']))


def test_fixture_keeps_end_on_dropout_absent_and_the_graph_disconnected():
    document = json.loads(HOSTED.read_text())
    assert all('end_on_dropout' not in stay for stay in document['geometry']['rear_triangle']['stays'].values())
    assert native_runtime.run('frame.connectivity', {'document': document})['status'] == 'nominal_disconnected'


def test_existing_flags_connect_the_chain_stays_only_through_the_dropout_plates():
    report = native_runtime.run('frame.connectivity', {'document': probe()})
    assert report['status'] == 'nominal_connected' and len(report['components']) == 1
    for chain in CHAINS:
        side = 'left' if chain.endswith('left') else 'drive'
        # The only link of a chain stay is its plate; nothing reaches bb_shell or any frame member.
        assert links_of(report, chain) == [('declared_dropout_endpoint', 'rear_dropout_' + side)]
        start = next(a for a in report['anchors'] if a['member'] == chain and a['endpoint'] == 'start')
        assert start['host'] == 'bb' and start['host_kind'] == 'abstract_datum'
    # Without the seat stays' own flags the chain stays and plates fall out of the frame component.
    chain_only = native_runtime.run('frame.connectivity', {'document': probe(('chain_left', 'chain_drive'))})
    assert chain_only['status'] == 'nominal_disconnected'
    frame = next(c for c in chain_only['components'] if 'bb_shell' in c)
    assert not set(CHAINS) & set(frame)
    assert ['rear_chain_left', 'rear_dropout_left'] in [sorted(c) for c in chain_only['components']]


def test_a_chain_stay_host_must_be_the_bottom_bracket_shell():
    for tube in ('beam-base', 'head_tube', 'down_tube'):
        document = probe()
        stay = document['geometry']['rear_triangle']['stays']['chain_left']
        stay.update(start_host={'tube': tube, 'fraction': .5}, start_offset_mm=[0, 0, 0])
        message = 'only on bb_shell'
        with pytest.raises(native_runtime.NativeCoreError, match=message):
            native_runtime.run('frame.connectivity', {'document': document})
        with pytest.raises(ValueError, match=message):
            FrameSpec(**document['geometry'])
    document = probe()
    document['geometry']['rear_triangle']['stays']['chain_left'].update(
        start_host={'tube': 'bb_shell', 'fraction': .85}, start_offset_mm=[0, 0, 0])
    report = native_runtime.run('frame.connectivity', {'document': document})
    assert ('declared_stay_start_host', 'bb_shell') in links_of(report, 'rear_chain_left')


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_step_of_the_connected_probe_has_eleven_solids_and_no_seat_tube(tmp_path):
    document = probe()
    step = build_freecad_step(document, tmp_path / 'probe.step')
    assert step['solid_count'] == step['validated_bodies'] == 11
    assert step['matching'] == 'geometry_multiset'
    assert step['sha256'] == hashlib.sha256((tmp_path / 'probe.step').read_bytes()).hexdigest()
    assert 'seat_tube' not in json.dumps(step)
