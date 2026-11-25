"""Native identity and isolated-update regression tests."""
import json
from pathlib import Path

import pytest

from bikecraft.cad_updates import CadUpdateError, verify_source
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import build_frame


def test_incomplete_revision_bundle_is_rejected(tmp_path):
    with pytest.raises(CadUpdateError, match='incomplete or invalid'):
        verify_source(tmp_path, {}, {})


@pytest.mark.asyncio
@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_frame_revision_reopen_repeat_and_topology_transition(tmp_path):
    # Start beyond the last stock transition so reach changes keep the
    # topology of the top-tube producer while moving its stations.
    original = await build_frame(FrameSpec(reach=395), root=tmp_path)
    def mapping(result):
        return json.loads((Path(result['directory']) / 'semantic-map.json').read_text())['bodies']
    before = mapping(original)
    changed = await build_frame(FrameSpec(reach=402), root=tmp_path, source_bundle=Path(original['directory']))
    repeated = await build_frame(FrameSpec(reach=410), root=tmp_path, source_bundle=Path(changed['directory']))
    for result in (changed, repeated):
        current = mapping(result)
        assert all(current[n]['producer_id'] == before[n]['producer_id'] for n in before)
        assert set(result['update_summary']['preserved']) == set(before)
    transition = await build_frame(FrameSpec(chainstay_layout='tubular', seat_bend_offset=0), root=tmp_path, source_bundle=Path(repeated['directory']))
    after = mapping(transition)
    summary = transition['update_summary']
    assert 'Drive_yoke_ENVELOPE_ONLY' in summary['removed']
    assert 'Bent_seat_tube_PROXY' in summary['replaced']
    assert after['Bent_seat_tube_PROXY']['producer_id'] != before['Bent_seat_tube_PROXY']['producer_id']
    assert after['BB_shell_PROXY']['producer_id'] == before['BB_shell_PROXY']['producer_id']
    revised = await build_frame(FrameSpec(chainstay_layout='tubular', chainstay=430, seat_bend_offset=0),
                                root=tmp_path, source_bundle=Path(transition['directory']))
    revised_bodies = mapping(revised)
    for name in ('Left_chainstay_PROXY', 'Drive_chainstay_PROXY'):
        assert name in revised['update_summary']['preserved']
        assert revised_bodies[name]['producer_id'] == after[name]['producer_id']


@pytest.mark.asyncio
@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_backend_edit_failure_does_not_modify_source(tmp_path):
    import hashlib
    from bikecraft.solidcraft import build_plan, compile_frame
    from bikecraft.specifications import from_geometry
    original = await build_frame(FrameSpec(), root=tmp_path)
    source = Path(original['directory'])
    digest = lambda: {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in source.iterdir() if p.is_file()}
    before = digest()
    spec = FrameSpec(reach=402)
    doc = from_geometry(spec)
    plan = compile_frame(spec, document=doc)
    cylinder = next(step for step in plan['commands'] if step['command'] == 'solid.cylinder')
    cylinder['params']['radius'] = -1  # Invalid backend command, not a domain input.
    with pytest.raises(Exception):
        await build_plan(spec, plan, doc, root=tmp_path, source_bundle=source)
    assert digest() == before


integration = pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')


@pytest.mark.asyncio
@integration
async def test_butting_station_change_replaces_native_producer(tmp_path):
    a = await build_frame(FrameSpec(top_tube={'code': 'ZONL12670', 'trim_start': 0}), root=tmp_path)
    # This trim brings an additional butt transition inside the finished tube.
    b = await build_frame(FrameSpec(top_tube={'code': 'ZONL12670', 'trim_start': 45}), root=tmp_path, source_bundle=Path(a['directory']))
    assert 'top_tube' in b['update_summary']['replaced']
    evidence = b['update_summary']['identity_evidence']['top_tube']
    assert evidence['before_producer_id'] != evidence['after_producer_id']


@pytest.mark.asyncio
@integration
async def test_frontend_wheel_and_topology_revisions(tmp_path):
    from bikecraft.assembly import AssemblyDocument, add_front_end
    from bikecraft.solidcraft import build_assembly
    doc = add_front_end(AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text()))
    a = await build_assembly(doc, root=tmp_path)
    raw = doc.model_dump(mode='json')
    raw['front_end'].update(handlebar_kind='drop', spacer_stack_mm=0, fork_blade_diameter_mm=23)
    raw['wheels']['front']['tire_width_mm'] += 3
    raw['wheels']['front']['tire_height_mm'] += 3
    b = await build_assembly(AssemblyDocument.model_validate(raw), root=tmp_path, source_bundle=Path(a['directory']))
    report = b['update_summary']
    assert {'front_end_handlebar_left', 'front_end_handlebar_right', 'front_end_spacers'} <= set(report['removed'])
    assert 'front_end_handlebar_left_00' in report['added']
    assert 'wheel_front_tire' in report['preserved']
    tire = report['identity_evidence']['wheel_front_tire']
    assert tire['before_producer_id'] == tire['after_producer_id']


@pytest.mark.asyncio
@integration
async def test_seating_drivetrain_and_indexed_topology_revisions(tmp_path):
    from bikecraft import native_runtime
    from bikecraft.assembly import AssemblyDocument
    from bikecraft.seating import SeatingSpec
    from bikecraft.solidcraft import build_assembly
    doc = AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    doc = doc.model_copy(update={'seating': SeatingSpec(post_kind='dropper', dropper_travel_mm=80, dropper_compression_mm=30)})
    raw = native_runtime.run('assembly.drivetrain', {'document': doc.model_dump(mode='json')})['document']
    a = await build_assembly(AssemblyDocument.model_validate(raw), root=tmp_path)
    raw['seating'].update(saddle_tilt_deg=10, dropper_compression_mm=80)
    raw['drivetrain']['crank_phase_deg'] = 20
    raw['drivetrain']['chainrings'][0]['teeth'] = 42
    b = await build_assembly(AssemblyDocument.model_validate(raw), root=tmp_path, source_bundle=Path(a['directory']))
    report = b['update_summary']
    assert 'seating_seatpost_sliding' in report['removed']
    assert {'seating_saddle', 'drivetrain_crank_left', 'drivetrain_chainring_0'} <= set(report['preserved'])
    for name in ('seating_saddle', 'drivetrain_crank_left', 'drivetrain_chainring_0'):
        evidence = report['identity_evidence'][name]
        assert evidence['before_producer_id'] == evidence['after_producer_id']
    raw['drivetrain']['chainrings'].reverse()
    raw['drivetrain']['cassette'].pop()
    c = await build_assembly(AssemblyDocument.model_validate(raw), root=tmp_path, source_bundle=Path(b['directory']))
    report = c['update_summary']
    assert {'drivetrain_chainring_0', 'drivetrain_chainring_1', 'drivetrain_cog_0'} <= set(report['replaced'])
    assert 'drivetrain_cog_9' in report['removed']
    for name in ('drivetrain_chainring_0', 'drivetrain_chainring_1', 'drivetrain_cog_0'):
        evidence = report['identity_evidence'][name]
        assert evidence['before_producer_id'] != evidence['after_producer_id']
