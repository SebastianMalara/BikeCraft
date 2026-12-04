"""Independent geometric and arithmetic witnesses for the generic drivetrain."""
import copy
import math
import os
import subprocess
import sys
from pathlib import Path
from xml.etree import ElementTree
import json
import pytest
from pydantic import ValidationError
from stay_plane_expectations import chainstay_pitch, rotate_in_xz
from bikecraft.assembly import add_drivetrain, add_front_end, add_seating, load_project, resolve_assembly
from bikecraft.drawing import draw_assembly
from bikecraft.drivetrain import DrivetrainSpec
from bikecraft.project_edits import apply_project_changes


def sample():
    return load_project(json.loads(Path('examples/albarda-custom-assembly.json').read_text()))


def test_drivetrain_gearing_and_datums():
    assembly = add_drivetrain(sample())
    result = resolve_assembly(assembly); drive = result['drivetrain']; spec=assembly.drivetrain
    assert len(spec.chainrings)==2 and len(spec.cassette)==10
    assert len(drive['metrics']['combinations']) == 20
    rear=result['geometry']['points']['rear_axle']
    assert drive['datums']['bb_origin'] == [0,0,0]
    assert drive['datums']['rear_axle'] == pytest.approx(rear)
    assert drive['datums']['chainring_centers'][0] == [0,-47.5,0]
    assert drive['datums']['cog_centers'][4] == pytest.approx([rear[0],-42,rear[2]])
    assert drive['datums']['pedal_mount_right'] == pytest.approx([170,-75,0])
    assert drive['datums']['pedal_mount_left'] == pytest.approx([-170,75,0])
    assert abs(drive['datums']['pedal_mount_left'][1]-drive['datums']['pedal_mount_right'][1]) == spec.q_factor_mm
    ring=drive['primitives'][1]
    assert ring['outer_radius_mm'] == pytest.approx(12.7/(2*math.sin(math.pi/40)))
    assert drive['metrics']['chainline_offset_mm'] == pytest.approx(5.5)
    assert drive['metrics']['ideal_loop_length_mm'] is None
    selected=drive['metrics']['selected']; radius=assembly.wheels.rear.tire_bsd_mm/2+assembly.wheels.rear.tire_height_mm
    assert selected['ratio'] == pytest.approx(40/19)
    assert selected['rollout_mm'] == pytest.approx(2*math.pi*radius*40/19)
    assert selected['gear_inches'] == pytest.approx(2*radius/25.4*40/19)
    assert selected['gain_ratio'] == pytest.approx(radius/170*40/19)
    assert selected['speed_kph'] == pytest.approx(selected['rollout_mm']*90*60/1e6)
    assert drive['metrics']['front_chainline_mean_mm'] == pytest.approx(45)
    assert drive['metrics']['rear_chainline_mean_mm'] == pytest.approx(40)
    bodies={p['id']:p for p in drive['primitives']}
    spindle=bodies['spindle']; left=bodies['crank_left'];right=bodies['crank_right']
    assert spindle['end_mm'][1] == pytest.approx(left['center_mm'][1])
    assert spindle['start_mm'][1] == pytest.approx(right['center_mm'][1])


def test_plan_chainline_projects_lateral_distances_at_axles():
    assembly = add_drivetrain(sample())
    edited = apply_project_changes(assembly, {}, {}, drivetrain_changes={"selected_cog": 0})
    geometry = resolve_assembly(assembly)["geometry"]
    rear_x, _, _ = rotate_in_xz(geometry["points"]["rear_axle"], chainstay_pitch(geometry))
    for model, rear_distance, offset in ((assembly, 42.0, "+5.5"), (edited, 58.0, "-10.5")):
        top = ElementTree.fromstring(draw_assembly(model, "top"))
        active = top.find('.//*[@data-plan-chainline="active"]')
        mean = top.find('.//*[@data-plan-chainline="mean"]')
        assert active.attrib["display"] == "none"
        assert mean.attrib["display"] == "none"
        assert f"Δ {offset} mm" in "".join(active.itertext())
        for group, distances in ((active, (rear_distance, 47.5)), (mean, (40.0, 45.0))):
            points = [(float(node.attrib["cx"]), float(node.attrib["cy"]))
                      for node in group.findall(".//{http://www.w3.org/2000/svg}circle")]
            assert points[0] == pytest.approx((rear_x, distances[0]), abs=0.001)
            assert points[1] == (0.0, distances[1])
        assert 'data-plan-chainline' not in draw_assembly(model, "side")
    assert 'data-plan-chainline' not in draw_assembly(sample(), "top")


@pytest.mark.asyncio
async def test_plan_chainline_cli_and_mcp_select_only_the_requested_layer(tmp_path):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft import native_runtime
    from bikecraft.solidcraft import decode_result

    assembly = add_drivetrain(sample())
    document = assembly.model_dump(mode="json")
    project = tmp_path / "drivetrain.json"
    project.write_text(assembly.model_dump_json())
    cli = [sys.executable, "-m", "bikecraft.cli", "draw", str(project), "--view", "top"]
    env = {**os.environ, "PYTHONPATH": str(Path("src").resolve())}
    server = StdioServerParameters(command=sys.executable, args=["-m", "bikecraft.server"], env=env)
    async with stdio_client(server) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            for mode, offset in (("active", "+5.5"), ("mean", "+5.0")):
                svg = subprocess.check_output([*cli, "--chainline", mode], text=True, env=env).strip()
                result = await session.call_tool("project_drawing", {
                    "document": document, "view": "top", "chainline": mode,
                })
                assert not result.isError
                assert svg == decode_result(result)["svg"]
                groups = ElementTree.fromstring(svg).findall(".//*[@data-plan-chainline]")
                assert len(groups) == 1
                assert groups[0].attrib == {"data-plan-chainline": mode}
                assert f"Δ {offset} mm" in "".join(groups[0].itertext())

    assert 'data-plan-chainline' not in native_runtime.drawing_sheet(document, "top")["svg"]
    with pytest.raises(native_runtime.NativeCoreError, match="require the top view"):
        native_runtime.preview(document, "side", chainline="mean")
    with pytest.raises(native_runtime.NativeCoreError, match="require a mounted drivetrain"):
        native_runtime.preview(sample().model_dump(mode="json"), "top", chainline="active")


def test_drivetrain_coplanar_loop_and_wheel_following():
    initial=add_drivetrain(sample())
    params={'chainrings':[{'teeth':40,'chainline_mm':45,'thickness_mm':3}],
            'cassette':[{'teeth':20,'chainline_mm':45,'thickness_mm':2}],
            'selected_chainring':0,'selected_cog':0,'crank_phase_deg':90}
    doc=apply_project_changes(initial,{}, {},drivetrain_changes=params)
    solved=resolve_assembly(doc); drive=solved['drivetrain']; rear=solved['geometry']['points']['rear_axle']
    r1=12.7/(2*math.sin(math.pi/40));r2=12.7/(2*math.sin(math.pi/20));c=math.hypot(rear[0],rear[2]);diff=r1-r2
    expected=2*math.sqrt(c*c-diff*diff)+math.pi*(r1+r2)+2*diff*math.asin(diff/c)
    assert drive['metrics']['ideal_loop_length_mm'] == pytest.approx(expected)
    assert drive['datums']['pedal_mount_right'] == pytest.approx([0,-75,170],abs=1e-10)
    moved=apply_project_changes(doc,{'chainstay':doc.frame.geometry.chainstay+10},{'rear':{'tire_height_mm':48}})
    revised=resolve_assembly(moved)['drivetrain']
    assert revised['datums']['rear_axle'] != pytest.approx(drive['datums']['rear_axle'])
    assert revised['datums']['cog_centers'][0][0] == pytest.approx(revised['datums']['rear_axle'][0])
    assert revised['metrics']['selected']['rollout_mm'] == pytest.approx(2*math.pi*359*2)
    assert revised['metrics']['ideal_loop_length_mm'] != pytest.approx(expected)


def test_drivetrain_validation_and_atomic_edits():
    assembly=add_seating(add_front_end(add_drivetrain(sample())))
    saved=copy.deepcopy(assembly.model_dump(mode='json'))
    for edits in ({'selected_cog':10}, {'cadence_rpm':True}, {'crank_phase_deg':'nan'},
                  {'chainrings':[{'teeth':40,'chainline_mm':45,'thickness_mm':3}, {'teeth':24,'chainline_mm':46,'thickness_mm':3}]},
                  {'cassette':[]}, {'chainrings':[{'teeth':True,'chainline_mm':45,'thickness_mm':3}]}):
        with pytest.raises(ValidationError): apply_project_changes(assembly,{}, {},drivetrain_changes=edits)
        assert assembly.model_dump(mode='json') == saved
    revised=apply_project_changes(assembly,{}, {},drivetrain_changes={'crank_phase_deg':37})
    assert revised.seating == assembly.seating and revised.front_end == assembly.front_end
    assert revised.drivetrain.crank_phase_deg == 37
    with pytest.raises(ValidationError): DrivetrainSpec(q_factor_mm=50,crank_arm_thickness_mm=25)


def test_drivetrain_three_by_fourteen_and_legacy_roundtrip():
    doc=sample().model_dump(mode='json'); doc.pop('drivetrain', None)
    restored=load_project(doc); assert restored.drivetrain is None
    assembly=add_drivetrain(restored)
    rings=[{'teeth':x,'chainline_mm':45+4*i,'thickness_mm':3} for i,x in enumerate((24,34,44))]
    cogs=[{'teeth':10+i,'chainline_mm':20+3*i,'thickness_mm':2} for i in range(14)]
    updated=apply_project_changes(assembly,{}, {},drivetrain_changes={'chainrings':rings,'cassette':cogs,'selected_chainring':2,'selected_cog':13})
    assert load_project(updated.model_dump(mode='json')) == updated
    result=resolve_assembly(updated)['drivetrain']
    assert len(result['metrics']['combinations']) == 42
    assert result['metrics']['selected']['ratio'] == pytest.approx(44/23)


def test_previous_drivetrain_survives_geometry_and_tooth_edits():
    from bikecraft import native_runtime

    document = add_drivetrain(sample()).model_dump(mode='json')
    document['previous_drivetrain'] = {'drivetrain': copy.deepcopy(document['drivetrain'])}
    edits = {'selected_cog': 0}
    original = load_project(document)
    geometry = {'name': 'Another project name'}
    reference = apply_project_changes(original, geometry, {}, drivetrain_changes=edits)
    native = native_runtime.run('project.geometry', {
        'document': document, 'changes': geometry, 'drivetrain_changes': edits,
    })['document']
    assert reference.previous_drivetrain == original.previous_drivetrain
    assert native['previous_drivetrain'] == document['previous_drivetrain']
    assert reference.drivetrain.selected_cog == native['drivetrain']['selected_cog'] == 0
    assert reference.frame.geometry.name == native['frame']['geometry']['name'] == geometry['name']
