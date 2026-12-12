#!/usr/bin/env python3
"""Generate deterministic Python and native reference cases for comparison with WASM in the browser."""
import base64
import copy
import json
import math
import re
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from bikecraft.assembly import load_project
from bikecraft.catalog import core_resources
from bikecraft.reference_engine import execute
from bikecraft.studio import reference_preview as preview
from bikecraft.projects import geometry_controls
from bikecraft.native_runtime import binary_path, execute as native_execute

FIXTURES = ROOT / 'tests/fixtures/core_contract/v1'
CATALOG = ROOT / 'src/bikecraft/data/catalog.json'


def main():
    manifest = json.loads((FIXTURES / 'manifest.json').read_text())
    documents = {entry['id']: json.loads((FIXTURES / entry['path']).read_text())
                 for entry in manifest['documents']}
    documents['step_through'] = json.loads((ROOT / 'examples/step-through-study.json').read_text())
    documents['chained_reinforcement'] = json.loads((ROOT / 'examples/chained-reinforcement-study.json').read_text())
    documents['mixte_study'] = json.loads((ROOT / 'examples/mixte-study.json').read_text())
    documents['bb_shell_study'] = json.loads((ROOT / 'examples/bb-shell-braced-study.json').read_text())
    documents['no_downtube_study'] = json.loads((ROOT / 'examples/no-downtube-study.json').read_text())
    documents['rear_chain_braced'] = json.loads((ROOT / 'examples/rear-chain-braced-study.json').read_text())
    documents['mixte_rear_stay'] = json.loads((ROOT / 'examples/mixte-rear-stay-study.json').read_text())
    documents['open_branched_study'] = json.loads((ROOT / 'examples/open-branched-frame-study.json').read_text())
    documents['nominal_joint_loop'] = json.loads((ROOT / 'examples/nominal-joint-loop-study.json').read_text())
    documents['relative_joint_loop'] = json.loads((ROOT / 'examples/relative-joint-loop-study.json').read_text())
    documents['custom_joint_frame'] = json.loads((ROOT / 'examples/custom-joint-frame-study.json').read_text())
    documents['datum_joint_single'] = json.loads((ROOT / 'examples/datum-joint-single-member-study.json').read_text())
    seatless = json.loads((ROOT / 'examples/seat-tube-less-connectivity-study.json').read_text())
    independent_fit = json.loads((ROOT / 'examples/independent-seat-fit-study.json').read_text())
    isolated = copy.deepcopy(documents['no_downtube_study'])
    isolated['topology'] = {'omit_top_tube':True,'omit_down_tube':True,'extra_tubes':[]}
    reconnected = copy.deepcopy(isolated)
    reconnected['topology']['extra_tubes'] = [{'id':'link','start':{'tube':'seat_tube','fraction':.8},
        'end':{'tube':'head_tube','fraction':.5},'diameter_mm':20,'wall_mm':1}]
    requests = []
    def add(label, operation, payload):
        requests.append({'label': label, 'request': {'contract_version': 1, 'operation': operation,
                                                      'payload': payload, 'request_id': label}})
    picker_rings = [{'teeth': 40, 'chainline_mm': 47.5}, {'teeth': 24, 'chainline_mm': 42.5}]
    for largest in (36, 37, 40):
        picker_cogs = [
            {'teeth': teeth, 'chainline_mm': 53.5 + 3.95 * index}
            for index, teeth in enumerate((11, 13, 15, 17, 19, 21, 24, 28, 32, largest))
        ]
        add(f'drivetrain-picker-{largest}', 'drivetrain.picker', {
            'slot': 'rear_derailleur',
            'selection': {'chainrings': picker_rings, 'cassette': picker_cogs},
            'candidates': [{'id': 'shimano-rd-rx400'}, {'id': 'shimano-rd-m5130-gs'}],
        })
    lab_input = {'hub':'s7001_belt', 'shifter':'equal', 'drum':'4',
                 'overrides': {'fixing_mm':184, 'target_mm':[None] * 5 + [27.5] + [None] * 5}}
    lab_assembly = json.loads((ROOT / 'examples/gravel-drivetrain.json').read_text())
    add('drive-lab-reference', 'drivetrain.lab.analyze', {})
    add('drive-lab-belt-scenario', 'drivetrain.lab.analyze', {'study':lab_input})
    lab_target = [52.9,47.8,42.6,37.8,32.5,27.7,21.1,15.8,11.1,5.9,0]
    lab_detents = {'shifter':'equal', 'drum':'5', 'overrides':{
        'detent_deg':[(value + 0.5) * 180 / (12 * math.pi) for value in lab_target],
        'engagement_min_mm':[value - 0.15 for value in lab_target],
        'engagement_max_mm':[value + 0.15 for value in lab_target],
        'uncertainty_mm':0.1, 'offset_mm':-0.5}}
    add('drive-lab-detent-fit', 'drivetrain.lab.analyze', {'study':lab_detents})
    add('drive-lab-detent-csv', 'drivetrain.lab.export', {'study':lab_detents,'format':'csv'})
    add('drive-lab-travel-only', 'drivetrain.lab.analyze', {'study':{'shifter':'equal','drum':'5'}})
    add('drive-lab-csv', 'drivetrain.lab.export', {'study':lab_input,'format':'csv'})
    add('drive-lab-save', 'project.drivetrain_lab.save', {'document':lab_assembly,'study':lab_input})
    add('drive-lab-old-assembly', 'document.normalize', {'document':lab_assembly})
    add('drive-lab-invalid-target', 'drivetrain.lab.analyze', {'study':{'overrides':{'target_mm':[0]*11}}})
    bikegeocalc = ROOT / 'tests/fixtures/bikegeocalc'
    for bike in ('road', 'gravel', 'touring'):
        for kind, extension in [('file', 'json'), ('link', 'url')]:
            add(f'bikegeocalc-{bike}-{kind}', 'import.bikegeocalc', {
                'kind': kind, 'source': (bikegeocalc / f'{bike}.{extension}').read_text(encoding='utf-8'),
            })
    add('bikegeocalc-no-state', 'import.bikegeocalc', {'kind': 'link', 'source': 'https://www.bikegeocalc.com/'})
    from bikecraft.special_frames import CATALOG as SPECIAL_CATALOG
    special_documents = {}
    for model in ('road', 'gravel'):
        for op in ('frame.solve', 'frame.interfaces'):
            add(f'{model}-ground-{op}', op, {'document': documents[model], 'space':'ground'})
    for label, options in [
        ('gravel', {'target':'gravel', 'gravel_tires':True}),
        ('touring', {'target':'touring', 'front_fender':True, 'rear_fender':True, 'rear_rack':True}),
        ('keep', {'target':'touring'}),
        ('invalid', {'target':'gravel', 'rear_rack':True}),
    ]:
        add(f'use-variant-{label}', 'project.use_variant', {'document':documents['road'], 'options':options})
    locked_albarda = json.loads((ROOT / 'tests/fixtures/historical/albarda-custom-assembly.json').read_text())
    locked_albarda['frame']['constraints'] = {'locked_fields':['reach']}
    for stack in (605, 607.4):
        add(f'ground-locked-reach-stack-{stack}', 'project.geometry', {
            'document':locked_albarda, 'mode':'reach_stack', 'values':{'reach':382, 'stack':600},
            'ground_targets':{'stack':stack}})
    add('ground-locked-reach-explicit-refusal', 'project.geometry', {
        'document':locked_albarda, 'changes':{'reach':382}, 'ground_targets':{'reach':383}})
    add('special-catalog', 'project.special_frame.catalog', {})
    for family in SPECIAL_CATALOG['families']:
        if not family['apply']:
            add('special-refuse-'+family['id'], 'project.special_frame.apply', {'family':family['id']})
            continue
        for variant in family['variants']:
            label='special-'+family['id']+'-'+variant
            payload={'family':family['id'],'variant':variant}
            add(label, 'project.special_frame.apply', payload)
            doc=native_execute({'contract_version':1,'operation':'project.special_frame.apply','payload':payload})['result']['document']
            special_documents[label]=doc
            add(label+'-reopen','document.normalize',{'document':doc})
            add(label+'-resolve','project.special_frame.resolve',{'document':doc})
            if doc.get('special_frame'):
                add(label+'-no-reference-edit','project.geometry',{'document':doc,'changes':{'reach':420}})
                add(label+'-no-reference-solve','frame.solve',{'document':doc})
                continue
            if family['id'] in ('long_john', 'wheel_deck') and doc['geometry']['front_cargo']['family'] != family['id']:
                raise RuntimeError('Expected a material front cargo frame: ' + label)
            if family['id'] != 'longtail':
                add(label+'-reach-edit','project.geometry',{'document':doc,'changes':{'reach':420}})
            if family['id'] == 'longtail':
                deck = copy.deepcopy(doc['geometry']['longtail'])
                deck['deck_length_mm'] += 12
                changes = {'longtail': deck}
            else:
                topology = copy.deepcopy(doc['geometry']['topology'])
                joint = next(j for j in topology['joints'] if 'position_mm' in j)
                joint['position_mm'][0] += 12
                changes = {'topology': topology}
            add(label+'-frame-edit','project.geometry',{'document':doc,'changes':changes})
            add(label+'-frame-solve','frame.solve',{'document':doc})
        for constraints in [{'frame_locked':True},{'locked_fields':['reach']}]:
            doc=native_execute({'contract_version':1,'operation':'project.new','payload':{'preset':'road'}})['result']['document']
            doc['constraints'].update(constraints)
            add('special-'+family['id']+'-locked-'+str(len(constraints.get('locked_fields',[]))), 'project.special_frame.apply',{'family':family['id'],'document':doc})
        mounted=json.loads((ROOT/'examples/gravel-seating.json').read_text())
        add('special-'+family['id']+'-assembly', 'project.special_frame.apply',{'family':family['id'],'document':mounted})
        add('special-'+family['id']+'-unknown-variant', 'project.special_frame.apply',{'family':family['id'],'variant':'missing'})
    for family,scenario,configuration,geometry in [
        ('tandem','custom',{'boom_x_mm':805,'stoker_bb_z_mm':27},{}),
        ('tandem','legacy',{'boom_x_mm':805,'stoker_bb_z_mm':27,'chain_pitch_mm':12.7},{}),
        ('long_john','custom',{'front_offset_x_mm':800,'bucket_width_mm':520},{}),
        ('longtail','custom',{'deck_top_from_axle_mm':330,'deck_length_mm':900},{'rear_bsd':451})]:
        payload={'family':family,'variant':'mixte','configuration':configuration,'geometry':geometry}
        label='special-'+family+'-'+scenario
        add(label,'project.special_frame.apply',payload)
        doc=native_execute({'contract_version':1,'operation':'project.special_frame.apply','payload':payload})['result']['document']
        special_documents[label]=doc
        if doc.get('special_frame'):
            add(label+'-no-reference-edit','project.geometry',{'document':doc,'changes':{'reach':420}})
            add(label+'-no-reference-solve','frame.solve',{'document':doc})
    for i,payload in enumerate([{'family':'missing'},{'family':'tandem','configuration':{'boom_x_mm':0}},
        {'family':'long_john','configuration':{'unknown':1}},{'family':'longtail','configuration':{'deck_top_from_axle_mm':100}},
        {'family':'long_john','geometry':{'reach':'400'}},{'family':'tandem','unexpected':1}]):
        add('special-malformed-'+str(i),'project.special_frame.apply',payload)
    longtail_frame = json.loads((ROOT / 'examples/longtail-559-406-frame.json').read_text())
    longtail_configuration = json.loads((ROOT / 'examples/longtail-559-406-study.json').read_text())
    for label, options in (
        ('preset-559-406', {}),
        ('deck-overlap', {'deck_top_from_axle_mm': 150}),
        ('reject-long-john', {'deck_front_from_axle_mm': 900, 'deck_length_mm': 1500}),
        ('reject-deck-length', {'deck_length_mm': 100}),
    ):
        add('longtail-' + label, 'project.longtail', {
            'document': longtail_frame, 'configuration': {**longtail_configuration, **options}})
    for label, payload in (
        ('default', {}),
        ('custom', {'geometry': {'rear_bsd': 451}, 'configuration': {'deck_top_from_axle_mm': 330, 'deck_length_mm': 900}}),
        ('reject-overlap', {'configuration': {'deck_top_from_axle_mm': 150}}),
    ):
        add('longtail-project-' + label, 'project.longtail.apply', payload)
    saved_longtail = json.loads((ROOT / 'examples/longtail-wizard-project.json').read_text())
    for label, changes in [('valid', {'reach': 420, 'rear_tire_height': 42}),
                           ('reject-wheel', {'rear_bsd': 622}),
                           ('reject-position', {'chainstay': 480})]:
        add('longtail-edit-' + label, 'project.geometry', {'document': saved_longtail, 'changes': changes})
    add('longtail-workshop', 'frame.workshop', {'document': saved_longtail, 'setup': {'origin': 'rear_axle', 'tilt_deg': 12}})
    add('longtail-project-drawing', 'project.longtail', {'document': saved_longtail, 'configuration': saved_longtail['geometry']['longtail']})
    for name, document in documents.items():
        operation = 'assembly.solve' if name.startswith('assembly_') else 'frame.solve'
        add(name, operation, {'document': document})
        if not name.startswith('assembly_'):
            add(name + '-interfaces', 'frame.interfaces', {'document': document})
            add(name + '-normalize', 'document.normalize', {'document': document})
    axle_anchor = copy.deepcopy(reconnected)
    axle_anchor['topology']['extra_tubes'][0]['start'] = {'tube':'rear_axle','fraction':.5}
    for label, document in {
        'standard': documents['road'],
        'isolated': isolated,
        'reconnected': reconnected,
        'axle-datum': axle_anchor,
        'explicit-rear': json.loads((FIXTURES / 'rear_miters.json').read_text()),
        'open-branched': documents['open_branched_study'],
        'nominal-joint-loop': documents['nominal_joint_loop'],
        'seatless': seatless,
    }.items():
        add('connectivity-' + label, 'frame.connectivity', {'document':document})
    rear_host = documents['rear_chain_braced']
    add('nominal-joint-loop-solve', 'frame.solve', {'document':documents['nominal_joint_loop']})
    add('relative-joint-loop-solve', 'frame.solve', {'document':documents['relative_joint_loop']})
    moved_joint_loop = copy.deepcopy(documents['relative_joint_loop'])
    moved_joint_loop['reach'] += 35
    add('relative-joint-loop-moved', 'frame.solve', {'document':moved_joint_loop})
    add('relative-joint-loop-connectivity', 'frame.connectivity', {'document':documents['relative_joint_loop']})
    add('assembly_independent_fit', 'assembly.solve', {'document':independent_fit})
    independent_mass = copy.deepcopy(independent_fit)
    independent_mass['mass_properties'] = {'components':{'seatpost':{'basis':'measured','source':'fixture scale',
        'mass_g':350,'center_mm':[0,0,400],'center_basis':'measured','center_source':'fixture'}},'loads':[]}
    add('independent-fit-mass', 'assembly.solve', {'document':independent_mass})
    add('independent-fit-move', 'project.geometry', {'document':independent_fit,
        'seating_changes':{'independent_fit_datum':{'origin_mm':[100,30,600],'axis':[-.5,0,1]}}})
    add('connectivity-rear-chain-host', 'frame.connectivity', {'document':rear_host})
    add('connectivity-mixte-rear-stays', 'frame.connectivity', {'document':documents['mixte_rear_stay']})
    hosted_mixte = json.loads((ROOT / 'examples/mixte-hosted-joint-study.json').read_text())
    hosted_beam = json.loads((ROOT / 'examples/beam-hosted-joint-study.json').read_text())
    add('hosted-mixte-solve', 'frame.solve', {'document':hosted_mixte})
    add('hosted-mixte-connectivity', 'frame.connectivity', {'document':hosted_mixte})
    add('hosted-beam-assembly', 'assembly.solve', {'document':hosted_beam['reference_assembly']})
    missing_rear_host = copy.deepcopy(rear_host)
    del missing_rear_host['rear_triangle']
    add('rear-chain-host-missing', 'frame.solve', {'document':missing_rear_host})
    bent_rear_host = copy.deepcopy(rear_host)
    bent_rear_host['rear_triangle']['stays']['chain_left']['bends'] = [
        {'fraction':.5, 'offset_y_mm':10, 'offset_z_mm':0, 'radius_mm':60},
    ]
    add('rear-chain-host-bent', 'frame.solve', {'document':bent_rear_host})
    # Catalogue bent stays (#135): the locked Columbus shape, slid and rolled.
    bend_rows = {r['code']: r for r in json.loads(CATALOG.read_text())['bent_stays']['records']}
    catalog_rear = json.loads((FIXTURES / 'bridge_miters.json').read_text())
    for role, code, cut, plane in (('chain', 'ZON114OV425133', 12.5, 0), ('seat', 'ZON615560133CR', 20, 90)):
        row = bend_rows[code]
        for side in ('left', 'drive'):
            stay = catalog_rear['geometry']['rear_triangle']['stays'][f'{role}_{side}']
            stay['bends'] = []
            stay['catalog_tube'] = {'code':code, 'source':f"{row['source_id']} p. {row['bend_page']}",
                'stock_length_mm':row['length_mm'], 'tip_cut_mm':cut, 'plane_deg':plane,
                'bends':[{k: b[k] for k in ('from_tip_mm', 'radius_mm', 'angle_deg', 'turn', 'angle_label')}
                         for b in row['bends']]}
    add('catalog-bent-stays-solve', 'frame.solve', {'document':catalog_rear})
    add('catalog-bent-stays-workshop', 'frame.workshop', {'document':catalog_rear})
    partial_stays = copy.deepcopy(catalog_rear)
    row = bend_rows['MPV160B207']
    spatial_tube = json.loads((ROOT / 'tests/fixtures/catalog_two_plane_pair_axis.json').read_text())
    for side in ('left', 'drive'):
        stays = partial_stays['geometry']['rear_triangle']['stays']
        stays[f'chain_{side}']['catalog_tube'] = spatial_tube
        stays[f'seat_{side}']['catalog_tube'] = {'code':row['code'], 'source':f"{row['source_id']} p. {row['bend_page']}",
                                              'stock_length_mm':None, 'pair_axis':row['pair_axis']}
    for op in ('frame.solve', 'frame.workshop', 'document.normalize'):
        add('catalog-pair-axis-' + op, op, {'document':partial_stays})
    # Different stays per side (#136, #137): declared flags, a catalogue stay on
    # one side only, different sections, bends, planes and attachment points.
    asymmetric = copy.deepcopy(catalog_rear)
    rear = asymmetric['geometry']['rear_triangle']
    rear['chain_stays_per_side'] = True
    rear['seat_stays_per_side'] = True
    chain_drive = rear['stays']['chain_drive']
    del chain_drive['catalog_tube']
    chain_drive.update(diameter_mm=22, wall_mm=1, bends=[
        {'fraction':.45, 'offset_y_mm':-9, 'offset_z_mm':2, 'radius_mm':90}])
    chain_drive['end_offset_mm'][1] -= 1
    rear['stays']['seat_left'].update(diameter_mm=18, wall_mm=.9)
    rear['stays']['seat_drive']['catalog_tube']['plane_deg'] = 0
    add('asymmetric-stays-solve', 'frame.solve', {'document':asymmetric})
    add('asymmetric-stays-workshop', 'frame.workshop', {'document':asymmetric})
    add('asymmetric-stays-configure', 'project.rear_triangle', {'document':catalog_rear, 'configuration':rear})
    # Dedacciai bent stays (#165) with different stays per side: pair-axis
    # partial rows that differ per side, a rotation on one side only, the
    # synthetic two-plane stay against a Columbus stay with its slide.
    asymmetric_pair_axis = copy.deepcopy(catalog_rear)
    rear_pair = asymmetric_pair_axis['geometry']['rear_triangle']
    rear_pair['chain_stays_per_side'] = True
    rear_pair['seat_stays_per_side'] = True
    pair_stays = rear_pair['stays']
    pair_stays['chain_left']['catalog_tube'] = spatial_tube
    for role, code, plane in (('seat_left', 'MPV160B206', 0), ('seat_drive', 'MPV160B207', 90)):
        row = bend_rows[code]
        pair_stays[role].update(diameter_mm=row['od_mm'], wall_mm=row['wall_mm'], bends=[])
        pair_stays[role]['catalog_tube'] = {'code':code, 'source':f"{row['source_id']} p. {row['bend_page']}",
                                            'stock_length_mm':None, 'pair_axis':row['pair_axis'], 'plane_deg':plane}
    for op in ('frame.solve', 'frame.workshop', 'document.normalize'):
        add('asymmetric-pair-axis-' + op, op, {'document':asymmetric_pair_axis})
    # Non-round stays (#166): the published Dedacciai oval taper on the chain
    # stays and a clocked constant oval on the seat stays.
    from bikecraft.stay_section import published as published_section
    oval_stays = copy.deepcopy(catalog_rear)
    oval_config = oval_stays['geometry']['rear_triangle']['stays']
    nominal, oval_section = published_section(bend_rows['MPO240C2024'])
    for role in ('chain_left', 'chain_drive'):
        oval_config[role].pop('catalog_tube', None)
        oval_config[role].update(diameter_mm=nominal, wall_mm=bend_rows['MPO240C2024']['wall_mm'],
                                 section=oval_section.model_dump(mode='json', exclude_none=True))
    for role, clock in (('seat_left', 15), ('seat_drive', -15)):
        oval_config[role]['section'] = {'stations': [{'from_tip_mm': 0, 'side_mm': 18, 'plan_mm': 13}],
                                        'clock_deg': clock}
    for op in ('frame.solve', 'frame.workshop', 'document.normalize'):
        add('oval-stays-' + op, op, {'document':oval_stays})
    # Local crimps and dimples (#167): a dimple on one round chain stay, a
    # flat crimp on top of both clocked oval seat stays.
    deformed_stays = copy.deepcopy(catalog_rear)
    deformed_config = deformed_stays['geometry']['rear_triangle']['stays']
    deformed_config['chain_left']['deformations'] = [
        {'from_tip_mm': 200, 'length_mm': 80, 'depth_mm': 3, 'shape': 'dimple', 'radius_mm': 20,
         'transition_mm': 20}]
    for role in ('seat_left', 'seat_drive'):
        deformed_config[role]['section'] = copy.deepcopy(oval_config[role]['section'])
        deformed_config[role]['deformations'] = [
            {'from_tip_mm': 250, 'length_mm': 40, 'depth_mm': 2, 'shape': 'flat', 'face_deg': 90,
             'transition_mm': 10}]
    for op in ('frame.solve', 'frame.workshop', 'document.normalize'):
        add('deformed-stays-' + op, op, {'document':deformed_stays})
    add('asymmetric-pair-axis-configure', 'project.rear_triangle',
        {'document':catalog_rear, 'configuration':rear_pair})
    curved_mixte = json.loads((ROOT / 'examples/mixte-curved-host-study.json').read_text())
    add('curved-hosted-mixte-solve', 'frame.solve', {'document':curved_mixte})
    add('curved-hosted-mixte-connectivity', 'frame.connectivity', {'document':curved_mixte})
    declared_dropout_mixte = copy.deepcopy(curved_mixte)
    for role in ('chain_left','seat_left'):
        declared_dropout_mixte['rear_triangle']['stays'][role]['end_on_dropout'] = True
    add('declared-dropout-mixte-connectivity', 'frame.connectivity', {'document':declared_dropout_mixte})
    legacy_road = json.loads((FIXTURES / 'legacy_road.json').read_text())
    add('legacy-road-normalize', 'document.normalize', {'document':legacy_road})
    add('legacy-road-solve', 'frame.solve', {'document':legacy_road})
    add('legacy-road-edit', 'project.geometry', {'document':legacy_road, 'changes':{'reach':390}})
    add('legacy-road-miter-pdf', 'frame.miter', {'document':legacy_road, 'joint':'top_head',
                                                'template_format':'pdf', 'paper':'a4'})
    normalized_legacy = execute({'contract_version':1, 'operation':'document.normalize',
                                 'payload':{'document':legacy_road}})['result']['document']
    layout_document = {**normalized_legacy, 'dimension_layout': {'reach': -3, 'wheelbase': 2}}
    add('dimension-layout-normalize', 'document.normalize', {'document':layout_document})
    add('dimension-layout-bad-step', 'document.normalize',
        {'document':{**layout_document, 'dimension_layout':{'reach': 1.5}}})
    add('legacy-normalized-solve', 'frame.solve', {'document':normalized_legacy})
    add('legacy-normalized-edit', 'project.geometry', {'document':normalized_legacy, 'changes':{'reach':390}})
    add('legacy-normalized-miter-pdf', 'frame.miter', {'document':normalized_legacy, 'joint':'top_head',
                                                      'template_format':'pdf', 'paper':'a4'})
    imported_bcad = execute({'contract_version':1, 'operation':'import.bcad', 'payload':{
        'bcad_text': (FIXTURES/'bcad_geometry.bcad').read_text(), 'preset':'road'}})
    if not imported_bcad['ok']:
        raise RuntimeError('The BCAD fixture must normalize to a native document')
    documents['bcad_import'] = imported_bcad['result']['document']
    add('bcad-frame', 'frame.solve', {'document':documents['bcad_import']})
    add('bcad-normalize', 'document.normalize', {'document':documents['bcad_import']})
    imported_csv = execute({'contract_version':1, 'operation':'import.csv', 'payload':{
        'csv_text':(FIXTURES/'vertical_geometry.csv').read_text(),
        'preset':json.loads((FIXTURES/'vertical_geometry_preset.json').read_text()), 'rows':[0]}})
    if not imported_csv['ok'] or len(imported_csv['result']['results']) != 1:
        raise RuntimeError('The CSV fixture must import exactly one document')
    documents['csv_import'] = imported_csv['result']['results'][0]['document']
    add('csv-frame', 'frame.solve', {'document':documents['csv_import']})
    add('csv-normalize', 'document.normalize', {'document':documents['csv_import']})
    for prefix in ('bcad', 'csv'):
        document = documents[prefix + '_import']
        add(prefix + '-edit', 'project.geometry', {'document':document, 'changes':{'reach':400}})
        add(prefix + '-miter-pdf', 'frame.miter', {'document':document, 'joint':'top_head',
                                                    'template_format':'pdf', 'paper':'a4'})
    road, gravel, assembly = (documents[k] for k in ('road', 'gravel', 'assembly_flat'))
    for wheel in [406, 451]:
        mini = native_execute({'contract_version': 1, 'operation': 'project.new', 'payload': {'preset': f'minivelo_{wheel}'}})['result']['document']
        old = copy.deepcopy(road)
        old['geometry'].update(json.loads((ROOT / 'src/bikecraft/data/minivelo_presets.json').read_text())['presets'][f'minivelo_{wheel}'])
        old['geometry'].update({'stack':580, 'head_angle':71, 'head_length':140, 'bb_drop':70, 'fork_length':400, 'fork_offset':50})
        for label, doc in [('default', mini), ('old-unsafe', old)]:
            add(f'minivelo-{wheel}-sweep-' + label, 'project.crank_sweep', {'document': doc})
        add(f'minivelo-{wheel}-new', 'project.new', {'preset': f'minivelo_{wheel}'})
        mounted = native_execute({'contract_version':1, 'operation':'assembly.drivetrain', 'payload':{'document':mini, 'changes':{'crank_phase_deg':37, 'crank_length_mm':250, 'pedal_thickness_mm':60}}})['result']['document']
        add(f'minivelo-{wheel}-mounted-pedal-overlap', 'project.crank_sweep', {'document':mounted, 'min_clearance_mm':0})
        add(f'minivelo-{wheel}-reject-sweep-floor', 'project.crank_sweep', {'document':mini, 'min_clearance_mm':True})
    add('presets', 'project.presets', {})
    metal_catalog = json.loads((ROOT / 'src/bikecraft/data/metal_starters.json').read_text())
    for family in metal_catalog['families']:
        for size in family['sizes']:
            preset = size['id']
            creation = {'preset': preset}
            document = native_execute({'contract_version': 1, 'operation': 'project.new',
                                       'payload': creation})['result']['document']
            add(preset, 'project.new', creation)
            add(preset + '-solve', 'frame.solve', {'document': document})
            add(preset + '-reopen', 'document.normalize', {'document': document})
    add('evidence-assembly', 'project.evidence', {'document':assembly, 'changes':{
        'reach':{'basis':'measured','reference':'Bench fixture'},
        'stack':{'basis':'catalog','reference':'Catalog fixture','note':'Illustrative only'}}})
    add('evidence-invalid-reference', 'project.evidence', {'document':road, 'changes':{
        'reach':{'basis':'assumed'},'stack':{'basis':'measured'}}})
    long_john = json.loads((ROOT / 'examples/bakfiets-long-john-study.json').read_text())
    for label, document, angle, options in [
        ('cargo-steering-neutral', road, 0, {}),
        ('cargo-steering-step-through', documents['step_through'], 22, {}),
        ('cargo-long-john-study', documents['step_through'], 32, long_john),
        ('cargo-steering-turned', assembly, -43, {'handlebar_arm_mm':66, 'fork_arm_mm':92}),
        ('cargo-steering-unreachable', road, 65, {'handlebar_arm_mm':150, 'fork_arm_mm':25}),
        ('cargo-steering-invalid', road, 71, {}),
    ]:
        add(label, 'project.bakfiets', {'document':document, 'handlebar_deg':angle, 'configuration':options})
    tandem_unsafe_host = copy.deepcopy(documents['step_through'])
    tandem_unsafe_host['topology']['extra_tubes'][0]['end']['tube'] = 'rear_axle'
    for label, document, options in [
        ('tandem-standard', road, {}),
        ('tandem-mounted', assembly, {'stoker_bb_z_mm':26,'timing_captain_teeth':44}),
        ('tandem-step-through', documents['step_through'], {'boom_x_mm':780}),
        ('tandem-step-through-unsupported-host', tandem_unsafe_host, {}),
        ('tandem-off-plane', road, {'timing_stoker_line_mm':49}),
        ('tandem-invalid', road, {'boom_x_mm':0}),
    ]:
        add(label, 'project.tandem', {'document':document, 'configuration':options})
    for label, document, options in [
        ('power-unit-default', road, {}),
        ('power-unit-step-through', documents['step_through'], {'battery_mount':'downtube_outer'}),
        ('power-unit-gearbox', road, {'kind':'gearbox','rotation_deg':31,'battery_mount':'none'}),
        ('power-unit-mount', road, {'mount_pairs':[
            {'unit_mm':[20,0,0],'frame_mm':[20,0,0]}, {'unit_mm':[-20,0,0],'frame_mm':[-18,0,0]}]}),
        ('power-unit-missing-rack', road, {'battery_mount':'rear_rack'}),
    ]:
        add(label, 'project.power_unit', {'document':document, 'configuration':options})
    add('project-connectivity-frame', 'project.connectivity', {'kind':'frame','document':road})
    add('project-connectivity-custom-joint', 'project.connectivity',
        {'kind':'frame','document':documents['custom_joint_frame']})
    add('project-connectivity-datum-joint-single', 'project.connectivity',
        {'kind':'frame','document':documents['datum_joint_single']})
    add('project-connectivity-seatless', 'project.connectivity',
        {'kind':'frame','document':seatless})
    seatless_rear = json.loads((ROOT / 'examples/seat-tube-less-rear-study.json').read_text())
    add('project-connectivity-seatless-rear', 'project.connectivity',
        {'kind':'frame','document':seatless_rear})
    add('frame-connectivity-geometry-seatless-rear', 'frame.connectivity_geometry',
        {'document':seatless_rear})
    add('frame-solve-seatless-rear-rejected', 'frame.solve', {'document':seatless_rear})
    seatless_hosted = json.loads((ROOT / 'examples/seat-tube-less-rear-hosted-study.json').read_text())
    add('project-connectivity-seatless-hosted-stays', 'project.connectivity',
        {'kind':'frame','document':seatless_hosted})
    add('frame-connectivity-geometry-seatless-hosted-stays', 'frame.connectivity_geometry',
        {'document':seatless_hosted})
    seatless_connected = json.loads((ROOT / 'examples/seat-tube-less-rear-connected-study.json').read_text())
    add('project-connectivity-seatless-connected-rear', 'project.connectivity',
        {'kind':'frame','document':seatless_connected})
    add('frame-connectivity-geometry-seatless-connected-rear', 'frame.connectivity_geometry',
        {'document':seatless_connected})
    chain_host_rejected = json.loads(json.dumps(seatless_connected))
    chain_host_rejected['geometry']['rear_triangle']['stays']['chain_left']['start_host'] = {
        'tube':'beam-base','fraction':.5}
    add('frame-connectivity-geometry-seatless-chain-host-rejected', 'frame.connectivity_geometry',
        {'document':chain_host_rejected})
    circular_host = json.loads(json.dumps(seatless_hosted))
    circular_host['geometry']['topology']['extra_tubes'].append(
        {'id':'chain-link','start':{'tube':'rear_chain_left','fraction':.5},
         'end':{'tube':'head_tube','fraction':.5},'diameter_mm':20,'wall_mm':1})
    circular_host['geometry']['rear_triangle']['stays']['seat_left']['start_host'] = {'tube':'chain-link','fraction':.5}
    add('frame-connectivity-geometry-seatless-circular-host-rejected', 'frame.connectivity_geometry',
        {'document':circular_host})
    general_graph = json.loads((ROOT / 'examples/general-graph-study.json').read_text())
    coaxial_graph = json.loads((ROOT / 'examples/general-graph-coaxial-joint-study.json').read_text())
    add('project-connectivity-general-graph', 'project.connectivity',
        {'kind':'graph','document':general_graph})
    add('project-connectivity-general-graph-coaxial', 'project.connectivity',
        {'kind':'graph','document':coaxial_graph})
    derived_graph = json.loads((ROOT / 'examples/open-branched-frame-graph.json').read_text())
    add('project-connectivity-general-graph-member-anchors', 'project.connectivity',
        {'kind':'graph','document':derived_graph})
    cyclic_graph = copy.deepcopy(derived_graph)
    cyclic_graph['members'][4]['start'] = {'member':'montante-ramo','fraction':.5}
    add('project-connectivity-general-graph-member-anchor-cycle-rejected', 'project.connectivity',
        {'kind':'graph','document':cyclic_graph})
    add('project-connectivity-general-graph-empty-config', 'project.connectivity',
        {'kind':'graph','document':general_graph,'configuration':{}})
    add('project-connectivity-general-graph-null-config', 'project.connectivity',
        {'kind':'graph','document':general_graph,'configuration':None})
    add('project-connectivity-general-graph-angle', 'project.connectivity',
        {'kind':'graph','document':general_graph,'handlebar_deg':0})
    overflow_graph = copy.deepcopy(general_graph)
    overflow_graph['datums'][0]['origin_mm'] = [1e308, 0, 0]
    overflow_graph['members'][0]['start']['offset_mm'] = [1e308, 0, 0]
    add('project-connectivity-general-graph-overflow', 'project.connectivity',
        {'kind':'graph','document':overflow_graph})
    invalid_joint = copy.deepcopy(coaxial_graph)
    invalid_joint['members'][1]['diameter_mm'] = 42
    add('project-connectivity-general-graph-joint-mismatch', 'project.connectivity',
        {'kind':'graph','document':invalid_joint})
    for label, operation, payload in (
        ('project-power-unit-seatless', 'project.power_unit',
         {'document':seatless,'configuration':{}}),
        ('project-fit-seatless', 'project.fit', {'document':seatless}),
        ('project-fit-apply-seatless', 'project.fit.apply',
         {'document':seatless,'target':'saddle_height'}),
    ):
        add(label, operation, payload)
    for kind, name in [('bakfiets','bakfiets'), ('tandem','tandem'), ('power_unit','power-unit')]:
        portable = json.loads((ROOT / f'examples/{name}-study-document.json').read_text())
        options = {key:portable[key] for key in ('document','configuration','handlebar_deg') if key in portable}
        add('project-connectivity-' + kind, 'project.connectivity', {'kind':kind, **options})
    add('project-connectivity-unavailable', 'project.connectivity',
        {'kind':'tandem','document':documents['step_through']})
    entry_errors = []
    for label, entry, payload, operation in (
        ('studio-preview-seatless', 'preview',
         {'document':seatless,'view':'side'}, 'studio.preview'),
        ('studio-sheet-seatless', 'sheet',
         {'document':seatless,'view':'side','settings':{}}, 'studio.sheet'),
        ('studio-dxf-seatless', 'dxf', {'document':seatless,'view':'side'}, 'studio.dxf'),
    ):
        native = native_execute({'contract_version':1,'operation':operation,'payload':payload,
                                 'request_id':label})
        assert not native['ok'], native
        entry_errors.append({'label':label,'entry':entry,'payload':payload,'native':native})
    look = json.loads((ROOT / 'examples/appearance-study.json').read_text())
    add('appearance-road', 'project.appearance', {'document':road,'appearance':look})
    add('appearance-assembly', 'project.appearance', {'document':assembly,'appearance':look})
    for label, document, options in [
        ('uci-frame',road,{}),
        ('uci-assembly',assembly,{}),
        ('uci-declared',road,{'measurements':{'bar_width':410,'saddle_tip_x':-5,'rear_rim_height':67}}),
        ('uci-october-spokes',assembly,{'profile':'uci-road-mass-2026-10-19','measurements':{
            'front_spoke_count':12,'rear_spoke_count':11,'front_spoke_section_max':10,'rear_spoke_section_max':10.01}}),
        ('uci-october-invalid-spokes',road,{'profile':'uci-road-mass-2026-10-19',
                                           'measurements':{'front_spoke_count':11.5}}),
        ('uci-invalid',road,{'measurements':{'bar_width':True}}),
    ]:
        add(label, 'project.uci', {'document':document,**options})
    add('new', 'project.new', {'preset': 'road', 'name': 'Parity <bike>'})
    add('new-gravel-lowered', 'project.new', {'preset': 'gravel'})
    dropped = native_execute({'contract_version':1, 'operation':'project.new', 'payload':{'preset':'gravel'}})['result']['document']
    add('seatstay-lowered-ground', 'frame.solve', {'document':dropped, 'space':'ground'})
    add('seatstay-lowered-workshop', 'frame.workshop', {'document':dropped})
    add('seatstay-coincident', 'project.geometry', {'document':dropped, 'changes':{'seat_stay_drop':0}})
    add('seatstay-negative-refused', 'project.geometry', {'document':dropped, 'changes':{'seat_stay_drop':-1}})
    locked_drop = copy.deepcopy(dropped)
    locked_drop['constraints']['locked_fields'] = ['seat_stay_drop']
    add('seatstay-locked-refused', 'project.geometry', {'document':locked_drop, 'changes':{'seat_stay_drop':85}})
    annotation_rows = [{'id':'reach','kind':'horizontal','label':'Reach',
        'anchors':[{'kind':'datum','datum':'bb'},{'kind':'datum','datum':'head_top'}],'offset_mm':100}]
    add('drawing-annotations', 'project.annotations', {'document':road, 'annotations':annotation_rows})
    add('drawing-annotations-assembly', 'project.annotations', {'document':assembly, 'annotations':annotation_rows})
    template_source = copy.deepcopy(assembly)
    template_source['frame']['appearance'] = look
    template_source['frame']['drawing_annotations'] = [*annotation_rows, {
        'id':'note','kind':'note','label':'Controllo','anchors':[{'kind':'datum','datum':'bb'}],'offset_mm':0,
    }]
    template_source['rider'] = {'thigh_mm':475,'torso_deg':46,
        'foot_motion':{'phase_a_deg':60,'pitch_a_deg':-8,'phase_b_deg':250,'pitch_b_deg':12}}
    for kind in ('project','geometry','components','dimensions','notes','appearance','rider'):
        payload = {'document':template_source,'kind':kind}
        add('template-extract-'+kind,'project.template.extract',payload)
        reference = execute({'contract_version':1,'operation':'project.template.extract','payload':payload})
        assert reference['ok'], reference
        add('template-apply-'+kind,'project.template.apply',
            {'document':assembly if kind == 'rider' else road,'template':reference['result']['template']})
    add('template-clear-rider','project.template.apply',
        {'document':template_source,'template':{'template_version':1,'kind':'rider','data':None}})
    machine = json.loads((ROOT / 'src/bikecraft/studio_assets/miter-cnc-example.json').read_text())
    for label, joint, overrides in [
        ('cnc-top','top_head',{}),
        ('cnc-reversed','down_bb',{'a_direction':-1,'x_direction':-1,'x_origin_mm':60}),
        ('cnc-limit','down_bb',{'a_range_deg':[0,90]}),
        ('cnc-incomplete','top_seat',{}),
    ]:
        add(label,'frame.miter_cnc',{'document':road,'joint':joint,'machine':{**machine,**overrides}})
    oval_miter = json.loads((FIXTURES/'oval_miter.json').read_text())
    add('miter-oval-tapered', 'frame.miter', {'document':oval_miter,'joint':'top_head',
        'head_diameters_mm':[55,48],'template_format':'pdf','measure_volume':True})
    add('miter-oval-seat', 'frame.miter', {'document':oval_miter,'joint':'top_seat','template_format':'dxf'})
    add('workshop-oval-tube', 'frame.workshop', {'document':oval_miter})
    rear_miters = json.loads((FIXTURES/'rear_miters.json').read_text())
    add('miter-rear-left-seat', 'frame.miter', {'document':rear_miters,'joint':'seat_left_seat','template_format':'pdf'})
    add('miter-rear-drive-bb', 'frame.miter', {'document':rear_miters,'joint':'chain_drive_bb','template_format':'dxf'})
    add('workshop-rear-miters', 'frame.workshop', {'document':rear_miters})
    bridge_miters = json.loads((FIXTURES/'bridge_miters.json').read_text())
    add('miter-round-bridge', 'frame.miter', {'document':bridge_miters,'joint':'chain_bridge_drive','template_format':'pdf'})
    add('miter-oval-bridge', 'frame.miter', {'document':bridge_miters,'joint':'seat_bridge_left','template_format':'dxf'})
    add('workshop-bridge-miters', 'frame.workshop', {'document':bridge_miters})
    curved_bridges = json.loads((FIXTURES/'bridge_miters.json').read_text())
    curved_bridges['geometry']['rear_triangle']['bridges']['chain_bridge']['rise_mm'] = -8
    curved_bridges['geometry']['rear_triangle']['bridges']['seat_bridge']['rise_mm'] = 8
    add('miter-curved-round-bridge', 'frame.miter', {'document':curved_bridges,
        'joint':'chain_bridge_drive','measure_volume':True})
    add('miter-curved-oval-bridge', 'frame.miter', {'document':curved_bridges,'joint':'seat_bridge_left'})
    add('workshop-curved-bridge-miters', 'frame.workshop', {'document':curved_bridges})
    for rise in (0, 6):
        on_arc = json.loads((FIXTURES/'bridge_miters.json').read_text())
        rear = json.loads((FIXTURES/'stay_arc_miters_rear.json').read_text())
        on_arc['geometry']['rear_triangle'] = rear
        rear['bridges']['seat_bridge']['rise_mm'] = rise
        add(f'miter-bridge-on-stay-arc-{rise}', 'frame.miter', {'document':on_arc,
            'joint':'seat_bridge_left','template_format':'dxf','measure_volume':True})
        on_blend = json.loads(json.dumps(on_arc))
        on_blend['geometry']['rear_triangle']['bridges']['seat_bridge']['from_dropout_mm'] += 18 if rise == 0 else -22
        add(f'miter-bridge-on-stay-blend-{rise}', 'frame.miter', {'document':on_blend,
            'joint':'seat_bridge_left','template_format':'dxf','measure_volume':True})
    dropout_miters = json.loads((FIXTURES/'dropout_miters.json').read_text())
    add('miter-left-dropout', 'frame.miter', {'document':dropout_miters,'joint':'seat_left_dropout','template_format':'pdf'})
    add('miter-drive-dropout', 'frame.miter', {'document':dropout_miters,'joint':'chain_drive_dropout','template_format':'dxf'})
    add('workshop-dropout-miters', 'frame.workshop', {'document':dropout_miters})
    add('cnc-bent-stay-terminal', 'frame.miter_cnc', {'document':dropout_miters,'joint':'seat_left_dropout','machine':machine})
    add('cnc-paired-chainstay', 'frame.miter_cnc', {'document':dropout_miters,'joint':'chain_left_bb',
        'end_joint':'chain_left_dropout','machine':{**machine,'x_range_mm':[-30,500]}})
    drill_document = json.loads((FIXTURES/'cnc_boss_drill.json').read_text())
    drill_machine = json.loads((ROOT/'src/bikecraft/studio_assets/miter-cnc-drill-example.json').read_text())
    add('cnc-boss-drill', 'frame.miter_cnc', {'document':drill_document,'joint':'top_seat',
        'end_joint':'top_head','machine':drill_machine})
    flange_miters = copy.deepcopy(dropout_miters)
    rear = flange_miters['geometry']['rear_triangle']
    cylinder = rear['dropouts']['hoods'].pop('left')
    rear['stays']['chain_left']['dropout_flange'] = dict(cylinder=cylinder,center_angle_deg=-26,sweep_deg=90,wall_mm=2)
    rear['stays']['seat_left']['dropout_flange'] = dict(cylinder=cylinder,center_angle_deg=72,sweep_deg=45)
    add('miter-flange-complete', 'frame.miter', {'document':flange_miters,'joint':'chain_left_dropout',
        'template_format':'pdf','measure_volume':True})
    add('miter-flange-blocked', 'frame.miter', {'document':flange_miters,'joint':'seat_left_dropout','template_format':'dxf'})
    add('workshop-flange-miters', 'frame.workshop', {'document':flange_miters})
    add('frame-flange-wall', 'frame.solve', {'document':flange_miters})
    axial_flange = copy.deepcopy(flange_miters)
    axial_flange['geometry']['rear_triangle']['stays']['chain_left']['dropout_flange']['cylinder']['inward_limit_mm'] = -11.65512699354423
    add('miter-flange-axial-blocked', 'frame.miter', {'document':axial_flange,'joint':'chain_left_dropout','template_format':'pdf'})
    add('workshop-flange-axial-blocked', 'frame.workshop', {'document':axial_flange})
    round_taper = json.loads((FIXTURES/'round_taper_miter.json').read_text())
    add('miter-round-taper', 'frame.miter', {'document':round_taper,'joint':'top_head','template_format':'pdf','measure_volume':True})
    add('workshop-round-taper', 'frame.workshop', {'document':round_taper})
    add('cnc-round-taper-unsupported', 'frame.miter_cnc', {'document':round_taper,'joint':'top_head','machine':machine})
    tapered_head = {**oval_miter, 'geometry':{**oval_miter['geometry'], 'head_upper_od':48}}
    add('edit-tapered-head', 'project.geometry', {'document':oval_miter,'changes':{'head_upper_od':48}})
    add('miter-saved-taper', 'frame.miter', {'document':tapered_head,'joint':'top_head',
        'template_format':'pdf','measure_volume':True})
    add('cnc-oval-unsupported', 'frame.miter_cnc', {'document':oval_miter,'joint':'top_head','machine':machine})
    add('miter-top-tapered', 'frame.miter', {'document':road, 'joint':'top_head', 'head_diameters_mm':[52,44]})
    add('miter-down-head', 'frame.miter', {'document':gravel, 'joint':'down_head', 'measure_volume':True})
    add('miter-down-bb', 'frame.miter', {'document':assembly, 'joint':'down_bb'})
    add('miter-compound-down', 'frame.miter', {'document':documents['bent_seat'],
        'joint':'down_bb_seat','template_format':'dxf','measure_volume':True})
    add('miter-print-letter', 'frame.miter', {'document':road, 'joint':'top_head', 'template_format':'pdf', 'paper':'letter'})
    add('miter-dxf', 'frame.miter', {'document':road, 'joint':'down_head', 'template_format':'dxf'})
    for language, name, formats in [
        ('de', 'german', ('svg', 'pdf', 'dxf')),
        ('es', 'spanish', ('svg', 'pdf', 'dxf')),
        ('fr', 'french', ('svg', 'pdf', 'dxf')),
        ('pt', 'portuguese', ('svg', 'pdf', 'dxf')),
        ('en', 'english', ('dxf',)),
    ]:
        for format in formats:
            payload = {'document':road, 'joint':'top_head', 'template_language':language}
            if format != 'svg': payload['template_format'] = format
            add(f'miter-{name}-{format}', 'frame.miter', payload)
    raised_seat = copy.deepcopy(documents['bent_seat'])
    raised_seat['geometry'].update(seat_joint_inset=25, tube_overrides={'top_tube':{
        'source':'Round workshop witness', 'stock_length_mm':650,
        'stations':[{'s_mm':s,'kind':'round','width_mm':28,'height_mm':28,'wall_mm':.8}
                    for s in (0,650)],
    }})
    add('seat-joint-inset', 'frame.solve', {'document':raised_seat})
    add('seat-joint-inset-edit', 'project.geometry', {'document':raised_seat,
        'changes':{'seat_joint_inset':30},'mode':'effective_top_tube_angle',
        'values':{'effective_top_tube':565,'top_tube_angle':11}})
    add('miter-top-seat', 'frame.miter', {'document':raised_seat, 'joint':'top_seat','template_format':'dxf'})
    add('workshop-top-seat', 'frame.workshop', {'document':raised_seat})
    add('workshop-step-through', 'frame.workshop', {'document':documents['step_through']})
    bent_step = copy.deepcopy(documents['step_through'])
    bent_step['seat_bend_offset'] = 20
    bent_step['topology']['extra_tubes'][0]['start']['fraction'] = .9
    chained = documents['chained_reinforcement']
    add('chained-reinforcement-workshop', 'frame.workshop', {'document':chained})
    bb_shell = documents['bb_shell_study']
    add('bb-shell-study-wider', 'project.geometry', {'document':bb_shell, 'changes':{'bb_width':100}})
    add('bb-shell-study-workshop', 'frame.workshop', {'document':bb_shell})
    open_down = documents['no_downtube_study']
    add('no-down-edit', 'project.geometry', {'document':road, 'changes':{'topology':open_down['topology']}})
    add('no-down-restore', 'project.geometry', {'document':open_down, 'changes':{'topology':None}})
    add('no-down-workshop', 'frame.workshop', {'document':open_down})
    add('no-down-miter-rejected', 'frame.miter', {'document':open_down, 'joint':'down_head'})
    invalid_chain = copy.deepcopy(chained['topology'])
    invalid_chain['extra_tubes'][1]['start']['tube'] = 'rinforzo'
    add('chained-reinforcement-cycle', 'project.geometry', {'document':chained,
        'changes':{'topology':invalid_chain}})
    twin = copy.deepcopy(road)
    twin['geometry']['topology'] = {'step_through': {}}
    add('step-through-twin-default', 'frame.solve', {'document': twin})
    step_bridge = copy.deepcopy(twin)
    step_bridge['geometry']['topology'] = {'step_through': {'spacing_diameters': 1.6,
        'head_offset_mm': 6, 'seat_offset_mm': 9}, 'extra_tubes': [
        {'id': 'step-through-bridge', 'start': {'tube': 'top_tube', 'fraction': .5},
         'end': {'tube': 'down_tube', 'fraction': .55}, 'diameter_mm': 16, 'wall_mm': 1}]}
    add('step-through-twin-workshop', 'frame.workshop', {'document': step_bridge})
    add('step-through-twin-angle-control', 'project.geometry', {'document': step_bridge,
        'mode': 'effective_top_tube_angle', 'values': {'effective_top_tube': 550, 'top_tube_angle': 48}})
    add('step-through-twin-remove', 'project.geometry', {'document': step_bridge,
        'changes': {'topology': {'step_through': {}, 'omit_top_tube': True}}})
    add('step-through-bent-host', 'frame.solve', {'document':bent_step})
    add('step-through-bag', 'assembly.cargo', {'document':documents['step_through'],
        'changes':{'frame_bag':{'outline_mm':[[0,240],[250,240],[250,340],[0,340]]}}})
    add('step-through-bag-needs-outline', 'assembly.cargo', {'document':documents['step_through'],
        'changes':{'frame_bag':{}}})
    add('step-through-edit', 'project.geometry', {'document':road,
        'changes':{'topology':documents['step_through']['topology']}})
    add('step-through-restore', 'project.geometry', {'document':documents['step_through'],
        'changes':{'topology':None}})
    add('workshop-road', 'frame.workshop', {'document':road})
    add('workshop-road-stock', 'frame.workshop', {'document':road, 'stock': {
        'kerf_mm': 3, 'pieces': [{'spec': 'ZONA12750', 'length_mm': 750, 'location': 'rack A'},
                                 {'spec': 'ZONL12670', 'length_mm': 670, 'quantity': 2}]}})
    add('workshop-bent', 'frame.workshop', {'document':documents['bent_seat'],
        'setup':{'origin':'rear_axle','tilt_deg':12,'head_lower_extension_mm':15,'head_upper_extension_mm':7}})
    add('workshop-assembly', 'frame.workshop', {'document':assembly})
    add('workshop-bad-extension', 'frame.workshop', {'document':road,
        'setup':{'head_lower_extension_mm':-80,'head_upper_extension_mm':-80}})
    add('compare', 'document.compare', {'before': road, 'after': gravel})
    add('front-end', 'assembly.front_end', {'document': assembly})
    library = json.loads((ROOT / 'src/bikecraft/data/component_library.json').read_text())
    preset_collection = {'library_version': 1, 'presets': library['presets']}
    slots = {row['family']: (row['slots'][0] if row['slots'] else 'cable_guide:guide-a' if row['family']=='cable_guide' else 'cable_port:port-a' if row['family']=='cable_port' else 'cable_stop:stop-a' if row['family']=='cable_stop' else 'accessory_boss:boss-a' if row['family']=='accessory_boss' else 'accessory_cage:cage-a' if row['family']=='bottle_cage' else 'accessory_mount:bottle-a') for row in library['families']}
    add('library-catalog', 'component.library', {})
    add('library-collection', 'component.validate_library', {'library':preset_collection})
    tire_preset = next(preset for preset in library['presets'] if preset['family'] == 'tire')
    measured_tire = copy.deepcopy(tire_preset)
    measured_tire['id'] = 'tire-measured'
    measured_tire['parameters'].update(tire_width_mm=41,tire_basis='measured',measurement_reference='Caliper sample')
    for field in ('tire_bsd_mm','tire_width_mm','tire_height_mm'):
        measured_tire['evidence']['/parameters/'+field] = {'basis':'measured','reference':'Caliper sample','note':''}
    add('library-tire-only-rear-measured', 'component.apply', {'document':assembly,'slot':'tire_rear','preset':measured_tire})
    wrong_tire = copy.deepcopy(tire_preset)
    wrong_tire['parameters']['tire_bsd_mm'] = 584
    add('library-tire-only-reject-bsd', 'component.apply', {'document':assembly,'slot':'tire_front','preset':wrong_tire})
    suspension_preset = next(preset for preset in library['presets'] if preset['id'] == 'generic-suspension-fork')
    for label, compression in [('preserve',35), ('incompatible',110)]:
        installed = execute({'contract_version':1, 'operation':'assembly.front_end', 'payload':{
            'document':road, 'changes':{'suspension':{'travel_mm':140,'compression_mm':compression}}}})
        if not installed['ok']:
            raise RuntimeError('Suspension fork witness could not be created')
        add('library-suspension-' + label, 'component.apply',
            {'document':installed['result']['document'],'slot':'suspension_fork','preset':suspension_preset})
    add('library-suspension-extract', 'component.extract', {'document':installed['result']['document'],
        'slot':'suspension_fork','id':'suspension-copy','name':'Suspension copy'})
    previous_fork = next(preset for preset in library['presets'] if preset['id'] == 'generic-fork')
    prior_suspension = execute({'contract_version':1, 'operation':'assembly.front_end', 'payload':{
        'document':road, 'changes':{'suspension':{'travel_mm':140,'compression_mm':35}}}})
    if not prior_suspension['ok']:
        raise RuntimeError('Previous suspension witness could not be created')
    previous_binding = execute({'contract_version':1, 'operation':'component.apply', 'payload':{
        'document':prior_suspension['result']['document'], 'slot':'fork', 'preset':previous_fork}})
    if not previous_binding['ok']:
        raise RuntimeError('Previous fork binding witness could not be created')
    add('library-suspension-replace-binding', 'component.apply',
        {'document':previous_binding['result']['document'], 'slot':'suspension_fork', 'preset':suspension_preset})
    front_derailleur_preset = next(preset for preset in library['presets'] if preset['id'] == 'generic-front-derailleur')
    installed_front = execute({'contract_version':1, 'operation':'assembly.drivetrain', 'payload':{
        'document':road,'changes':{'selected_chainring':1,'front_derailleur':{
            'mount_family':'direct','direct_spacing_mm':26,'cage_yaw_deg':5,'show_cage':False}}}})
    if not installed_front['ok']:
        raise RuntimeError('Front derailleur installation witness could not be created')
    add('library-front-derailleur-preserve-pose', 'component.apply',
        {'document':installed_front['result']['document'],'slot':'front_derailleur','preset':front_derailleur_preset})
    invalid_front = copy.deepcopy(front_derailleur_preset)
    invalid_front['parameters']['cage_width_mm'] = 36
    add('library-front-derailleur-invalid-width', 'component.apply',
        {'document':installed_front['result']['document'],'slot':'front_derailleur','preset':invalid_front})
    derailleur_preset = next(preset for preset in library['presets'] if preset['id'] == 'generic-rear-derailleur')
    installed_derailleur = execute({'contract_version':1, 'operation':'assembly.drivetrain', 'payload':{
        'document':road, 'changes':{'chain_pitch_mm':15,'selected_cog':2,'rear_derailleur':{
            'pitch_gap_mm':12,'guide_angle_deg':-15,'cage_angle_deg':48}}}})
    if not installed_derailleur['ok']:
        raise RuntimeError('Rear derailleur installation witness could not be created')
    derailleur_doc = installed_derailleur['result']['document']
    add('library-rear-derailleur-preserve-pose', 'component.apply',
        {'document':derailleur_doc,'slot':'rear_derailleur','preset':derailleur_preset})
    short_derailleur = copy.deepcopy(derailleur_preset)
    short_derailleur['parameters']['cage_length_mm'] = 25
    add('library-rear-derailleur-overlap', 'component.apply',
        {'document':derailleur_doc,'slot':'rear_derailleur','preset':short_derailleur})
    pannier_rack = execute({'contract_version':1, 'operation':'assembly.rack', 'payload':{
        'document':road, 'changes':{}}})
    if not pannier_rack['ok']:
        raise RuntimeError('Pannier rack witness could not be created')
    for preset in library['presets']:
        add('library-validate-' + preset['id'], 'component.validate', {'preset':preset})
        if preset['family'] == 'power_housing':
            invalid_housing = copy.deepcopy(preset)
            invalid_housing['parameters']['housing_length_mm'] = 501
            add('library-invalid-power-housing', 'component.validate', {'preset':invalid_housing})
            continue
        if preset['family'] == 'battery':
            invalid_battery = copy.deepcopy(preset)
            invalid_battery['parameters']['battery_length_mm'] = 651
            add('library-invalid-battery', 'component.validate', {'preset':invalid_battery})
            continue
        slot = 'wheel_rear' if preset['id'] == 'generic-wheel-rear' else 'hub_rear' if preset['id'] == 'generic-hub-rear' else slots[preset['family']]
        if preset['family'] == 'cable_clip':
            slot = 'cable_clip:clip-a'
            target = execute({'contract_version':1,'operation':'assembly.cables','payload':{'document':road,'changes':{
                'guides':[{'id':'clip-a','kind':'clip','opening_mm':2}]}}})['result']['document']
            add('library-clip-extract','component.extract',{'document':target,'slot':slot,'id':'clip-copy','name':'Clip copy'})
        elif preset['family'] == 'cable_stop':
            target = execute({'contract_version':1,'operation':'assembly.cables','payload':{'document':road,'changes':{'guides':[{'id':'stop-a','kind':'stop','width_mm':8}], 'routes':[{'id':'housing','diameter_mm':4,'waypoints':[{'guide':'stop-a','channel':1},[400,-100,400]]}]}}})['result']['document']
            add('library-stop-extract','component.extract',{'document':target,'slot':slot,'id':'stop-copy','name':'Stop copy'})
            add('library-stop-no-target','component.apply',{'document':road,'slot':slot,'preset':preset})
            narrow_stop=copy.deepcopy(preset);narrow_stop['parameters']['width_mm']=2
            add('library-stop-route-incompatible','component.apply',{'document':target,'slot':slot,'preset':narrow_stop})
        elif preset['family'] == 'cable_port':
            target = execute({'contract_version':1,'operation':'assembly.cables','payload':{'document':road,'changes':{'guides':[{'id':'port-a','kind':'port','width_mm':8}], 'routes':[{'id':'brake','diameter_mm':4,'waypoints':[[0,-100,0],{'guide':'port-a','channel':1},[400,-100,400]]}]}}})['result']['document']
            add('library-port-extract','component.extract',{'document':target,'slot':slot,'id':'port-copy','name':'Port copy'})
            add('library-port-no-target','component.apply',{'document':road,'slot':slot,'preset':preset})
            narrow_port=copy.deepcopy(preset);narrow_port['parameters']['width_mm']=2
            add('library-port-route-incompatible','component.apply',{'document':target,'slot':slot,'preset':narrow_port})
        elif preset['family'] == 'cable_guide':
            target = execute({'contract_version':1,'operation':'assembly.cables','payload':{'document':road,'changes':{'guides':[{'id':'guide-a','channels':2,'width_mm':8}], 'routes':[{'id':'brake','diameter_mm':4,'waypoints':[[0,-100,0],{'guide':'guide-a','channel':2},[400,-100,400]]}]}}})['result']['document']
            add('library-guide-extract','component.extract',{'document':target,'slot':slot,'id':'guide-copy','name':'Guide copy'})
            add('library-guide-no-target','component.apply',{'document':road,'slot':slot,'preset':preset})
            narrow_guide=copy.deepcopy(preset);narrow_guide['parameters']['width_mm']=2
            add('library-guide-route-incompatible','component.apply',{'document':target,'slot':slot,'preset':narrow_guide})
        elif preset['family'] == 'chainring_set':
            target = execute({'contract_version':1,'operation':'assembly.drivetrain','payload':{'document':road,'changes':{'selected_chainring':1}}})['result']['document']
            add('library-chainring-set-extract','component.extract',{'document':target,'slot':slot,'id':'ring-copy','name':'Ring copy'})
            add('library-chainring-set-no-drive','component.apply',{'document':road,'slot':slot,'preset':preset})
            one=execute({'contract_version':1,'operation':'assembly.drivetrain','payload':{'document':road,'changes':{'chainrings':[{'teeth':40,'chainline_mm':47.5,'thickness_mm':3}]}}})['result']['document']
            add('library-chainring-set-count','component.apply',{'document':one,'slot':slot,'preset':preset})
        elif preset['family'] == 'crank_arms':
            target = execute({'contract_version':1,'operation':'assembly.drivetrain','payload':{'document':road,'changes':{'crank_phase_deg':35,'selected_chainring':1}}})['result']['document']
            add('library-crank-arms-extract','component.extract',{'document':target,'slot':slot,'id':'crank-copy','name':'Crank copy'})
            add('library-crank-arms-no-drive','component.apply',{'document':road,'slot':slot,'preset':preset})
            invalid=copy.deepcopy(preset);invalid['parameters'].update(q_factor_mm=50,crank_arm_thickness_mm=30)
            add('library-crank-arms-invalid','component.apply',{'document':target,'slot':slot,'preset':invalid})
        elif preset['family'] == 'disc_rotor':
            target = execute({'contract_version':1,'operation':'assembly.brakes','payload':{
                'document':road,'changes':{'front':{'track_width_mm':17,'rotor_inset_mm':15}}}})['result']['document']
            add('library-no-brake-' + preset['id'], 'component.apply', {'document':road,'slot':slot,'preset':preset})
        elif preset['family'] == 'stem' and preset['parameters']['stem_steerer_clamp_diameter_mm'] != 28.6:
            diameter = preset['parameters']['stem_steerer_clamp_diameter_mm']
            target = execute({'contract_version':1,'operation':'assembly.front_end','payload':{
                'document':road,'changes':{'steerer_diameter_mm':diameter,'stem_steerer_clamp_diameter_mm':diameter}}})['result']['document']
        elif preset['family'] == 'disc_caliper':
            target = execute({'contract_version':1,'operation':'assembly.brakes','payload':{'document':road,'changes':{'front':{}}}})['result']['document']
            add('library-caliper-extract', 'component.extract', {'document':target,'slot':slot,'id':'caliper-copy','name':'Caliper copy'})
            add('library-caliper-no-brake', 'component.apply', {'document':road,'slot':slot,'preset':preset})
        elif preset['family'] == 'accessory_boss':
            target = execute({'contract_version':1,'operation':'assembly.accessories','payload':{'document':road,'mounts':[{'id':'boss-a','equipment':'bosses'}]}})['result']['document']
            add('library-boss-extract', 'component.extract', {'document':target,'slot':slot,'id':'boss-copy','name':'Boss copy'})
            add('library-boss-no-target', 'component.apply', {'document':road,'slot':slot,'preset':preset})
            unaligned = execute({'contract_version':1,'operation':'assembly.accessories','payload':{'document':road,'mounts':[{'id':'boss-a','equipment':'cage','count':1}]}})['result']['document']
            add('library-boss-unaligned', 'component.apply', {'document':unaligned,'slot':slot,'preset':preset})
        elif preset['family'] == 'bottle_cage':
            target = execute({'contract_version':1,'operation':'assembly.accessories','payload':{'document':road,'mounts':[{'id':'cage-a','equipment':'cage','bottle_offset_mm':-12}]}})['result']['document']
            add('library-cage-extract', 'component.extract', {'document':target,'slot':slot,'id':'cage-copy','name':'Cage copy'})
            add('library-cage-no-target', 'component.apply', {'document':road,'slot':slot,'preset':preset})
        elif preset['family'] == 'bottle':
            target = execute({'contract_version':1,'operation':'assembly.accessories','payload':{'document':road,'mounts':[{'id':'bottle-a','bottle_offset_mm':-12}]}})['result']['document']
            add('library-bottle-extract', 'component.extract', {'document':target,'slot':slot,'id':'bottle-copy','name':'Bottle copy'})
            add('library-bottle-no-target', 'component.apply', {'document':road,'slot':slot,'preset':preset})
        elif preset['family'] == 'seat_sleeve':
            target = execute({'contract_version':1,'operation':'project.geometry','payload':{'document':road,'changes':{'seat_sleeve':{'length_mm':60,'wall_mm':1}}}})['result']['document']
        elif preset['family'] == 'stay_bridge':
            target = execute({'contract_version':1,'operation':'project.rear_triangle','payload':{'document':road}})['result']['document']
            triangle = copy.deepcopy(target['geometry']['rear_triangle'])
            triangle['bridges'] = {'chain_bridge':{'from_dropout_mm':100,'diameter_mm':14,'wall_mm':1}}
            target = execute({'contract_version':1,'operation':'project.rear_triangle','payload':{'document':target,'configuration':triangle}})['result']['document']
        elif preset['family'] == 'rear_dropout':
            target = execute({'contract_version':1,'operation':'project.rear_triangle','payload':{'document':road}})['result']['document']
        else:
            target = pannier_rack['result']['document'] if preset['family'] in ('pannier','rack_load') else road
        add('library-apply-' + preset['id'], 'component.apply', {'document':target, 'slot':slot, 'preset':preset})
    bb_preset = copy.deepcopy(next(p for p in library['presets'] if p['id']=='generic-bb-shell'))
    bb_preset['parameters'].update(bb_width=73, bb_od=42, bb_bore=38)
    add('library-bb-shell-explicit', 'component.apply', {'document':road,'slot':'bb_shell','preset':bb_preset})
    locked_bb = copy.deepcopy(road)
    locked_bb['constraints']['locked_fields'] = ['bb_width']
    add('library-bb-shell-locked', 'component.apply', {'document':locked_bb,'slot':'bb_shell','preset':bb_preset})
    invalid_bb = copy.deepcopy(bb_preset)
    invalid_bb['parameters']['bb_bore'] = 42
    add('library-bb-shell-invalid-bore', 'component.validate', {'preset':invalid_bb})
    rim = copy.deepcopy(next(p for p in library['presets'] if p['id']=='generic-rim-622'))
    add('library-rim-valid', 'component.apply', {'document':assembly,'slot':'rim_front','preset':rim})
    incompatible_rim = copy.deepcopy(rim)
    incompatible_rim['parameters']['rim_bsd_mm'] = 584
    add('library-rim-incompatible-bsd', 'component.apply', {'document':assembly,'slot':'rim_front','preset':incompatible_rim})
    hub = copy.deepcopy(next(p for p in library['presets'] if p['id']=='generic-hub-rear'))
    mismatched_hub = copy.deepcopy(hub)
    mismatched_hub['parameters']['hub_old_mm'] = 135
    add('library-hub-rear-incompatible-old', 'component.apply', {'document':road,'slot':'hub_rear','preset':mismatched_hub})
    dropout_doc = execute({'contract_version':1,'operation':'project.rear_triangle','payload':{'document':road}})['result']['document']
    bad_axle = copy.deepcopy(hub)
    bad_axle['parameters'].update(hub_diameter_mm=50,axle_diameter_mm=dropout_doc['geometry']['rear_triangle']['dropouts']['axle_diameter_mm']+1)
    add('library-hub-rear-incompatible-axle', 'component.apply', {'document':dropout_doc,'slot':'hub_rear','preset':bad_axle})
    rack_load = copy.deepcopy(next(p for p in library['presets'] if p['id']=='generic-rack-load'))
    add('library-rack-load-no-rack','component.apply',{'document':road,'slot':'rack_load','preset':rack_load})
    oversized = copy.deepcopy(rack_load); oversized['parameters']['length_mm'] = 400
    add('library-rack-load-overhang','component.apply',{'document':pannier_rack['result']['document'],'slot':'rack_load','preset':oversized})
    sleeve_preset = next(p for p in library['presets'] if p['id']=='generic-seat-sleeve')
    sleeve_doc = execute({'contract_version':1,'operation':'project.geometry','payload':{'document':road,'changes':{'seat_sleeve_lower':{'length_mm':60,'wall_mm':1.5,'setback_mm':8,'radial_gap_mm':.2}}}})['result']['document']
    add('library-sleeve-preserve-placement','component.apply',{'document':sleeve_doc,'slot':'seat_sleeve_lower','preset':sleeve_preset})
    add('library-sleeve-extract','component.extract',{'document':sleeve_doc,'slot':'seat_sleeve_lower','id':'sleeve-copy','name':'Sleeve copy'})
    add('library-sleeve-no-host','component.apply',{'document':road,'slot':'seat_sleeve_lower','preset':sleeve_preset})
    bridge_preset = next(p for p in library['presets'] if p['id']=='generic-stay-bridge')
    add('library-bridge-no-host','component.apply',{'document':road,'slot':'seat_bridge','preset':bridge_preset})
    bridge_doc = execute({'contract_version':1,'operation':'project.rear_triangle','payload':{'document':road}})['result']['document']
    bridge_triangle = copy.deepcopy(bridge_doc['geometry']['rear_triangle'])
    bridge_triangle['bridges'] = {'seat_bridge':{'from_dropout_mm':350,'diameter_mm':14,'wall_mm':1.2,'rise_mm':10}}
    bridge_doc = execute({'contract_version':1,'operation':'project.rear_triangle','payload':{'document':bridge_doc,'configuration':bridge_triangle}})['result']['document']
    add('library-bridge-preserve-placement','component.apply',{'document':bridge_doc,'slot':'seat_bridge','preset':bridge_preset})
    add('library-bridge-extract','component.extract',{'document':bridge_doc,'slot':'seat_bridge','id':'bridge-copy','name':'Bridge copy'})
    dropout_preset = next(p for p in library['presets'] if p['id']=='generic-rear-dropout-plate')
    dropout_doc = execute({'contract_version':1,'operation':'project.rear_triangle','payload':{'document':road}})['result']['document']
    add('library-dropout-preserve-references','component.apply',{'document':dropout_doc,'slot':'rear_dropout','preset':dropout_preset})
    add('library-dropout-no-carrier','component.apply',{'document':road,'slot':'rear_dropout','preset':dropout_preset})
    bag_preset = next(p for p in library['presets'] if p['id'] == 'generic-frame-bag')
    installed_bag = execute({'contract_version':1,'operation':'assembly.cargo','payload':{
        'document':road,'changes':{'frame_bag':{'area_percent':75,'offset_x_mm':9}}}})
    if not installed_bag['ok']:
        raise RuntimeError('Frame bag witness could not be created')
    add('library-bag-preserve-placement','component.apply',{'document':installed_bag['result']['document'],
        'slot':'frame_bag','preset':bag_preset})
    add('library-bag-extract','component.extract',{'document':installed_bag['result']['document'],
        'slot':'frame_bag','id':'bag-copy','name':'Bag copy'})
    no_down = json.loads((ROOT / 'examples/no-downtube-study.json').read_text())
    add('library-bag-open-frame-rejected','component.apply',{'document':no_down,'slot':'frame_bag','preset':bag_preset})
    pump_preset = next(preset for preset in library['presets'] if preset['id'] == 'generic-frame-pump')
    pump_installed = execute({'contract_version':1, 'operation':'assembly.pump', 'payload':{
        'document':road, 'changes':{'tube':'down_tube','reference':'end','distance_mm':35,
                                   'clock_deg':20,'compression_mm':25}}})
    if not pump_installed['ok']:
        raise RuntimeError('Pump installation witness could not be created')
    pump_document = pump_installed['result']['document']
    add('library-pump-preserve-installation', 'component.apply',
        {'document':pump_document, 'slot':'frame_pump', 'preset':pump_preset})
    short_pump = copy.deepcopy(pump_preset)
    short_pump['parameters']['travel_mm'] = 10
    add('library-pump-incompatible-compression', 'component.apply',
        {'document':pump_document, 'slot':'frame_pump', 'preset':short_pump})
    pannier_preset = next(preset for preset in library['presets'] if preset['id'] == 'generic-pannier')
    pannier_installed = execute({'contract_version':1, 'operation':'assembly.cargo', 'payload':{
        'document':pannier_rack['result']['document'], 'changes':{'pannier_left':{
            'offset_mm':25,'drop_mm':35,'rail_gap_mm':18},'pannier_right':{'offset_mm':-30}}}})
    if not pannier_installed['ok']:
        raise RuntimeError('Pannier installation witness could not be created')
    add('library-pannier-preserve-installation', 'component.apply',
        {'document':pannier_installed['result']['document'], 'slot':'pannier_left', 'preset':pannier_preset})
    add('library-pannier-requires-rack', 'component.apply',
        {'document':road, 'slot':'pannier_right', 'preset':pannier_preset})
    rim_pad_preset = next(preset for preset in library['presets'] if preset['id'] == 'generic-rim-brake-pads')
    installed_rim = execute({'contract_version':1, 'operation':'assembly.brakes', 'payload':{
        'document':road, 'changes':{'rear':{'kind':'rim','mount_family':'cantilever','angle_deg':75,
                                            'boss_spacing_mm':84,'pad_drop_mm':6,'pad_gap_mm':2}}}})
    if not installed_rim['ok']:
        raise RuntimeError('Rim brake installation witness could not be created')
    add('library-rim-pad-preserve-installation', 'component.apply',
        {'document':installed_rim['result']['document'], 'slot':'rim_pad_rear', 'preset':rim_pad_preset})
    installed_disc = execute({'contract_version':1, 'operation':'assembly.brakes', 'payload':{
        'document':road, 'changes':{'front':{}}}})
    if not installed_disc['ok']:
        raise RuntimeError('Disc brake installation witness could not be created')
    add('library-rim-pad-reject-disc', 'component.apply',
        {'document':installed_disc['result']['document'], 'slot':'rim_pad_front', 'preset':rim_pad_preset})
    rack_preset = next(preset for preset in library['presets'] if preset['id'] == 'generic-rear-rack')
    installed_rack = execute({'contract_version':1, 'operation':'assembly.rack', 'payload':{
        'document':road, 'changes':{'deck_height_mm':400, 'deck_offset_mm':-60, 'deck_pitch_deg':7,
                                   'upper_fraction':.4, 'lower_reference':'axle'}}})
    if not installed_rack['ok']:
        raise RuntimeError('Rack installation witness could not be created')
    add('power-unit-rack-placement', 'project.power_unit',
        {'document':installed_rack['result']['document'],
         'configuration':{'battery_mount':'rear_rack', 'battery_station_pct':67}})
    add('library-rack-preserve-installation', 'component.apply',
        {'document':installed_rack['result']['document'], 'slot':'rear_rack', 'preset':rack_preset})
    invalid_rack = copy.deepcopy(rack_preset)
    invalid_rack['parameters']['deck_width_mm'] = 50
    add('library-rack-invalid-width', 'component.apply',
        {'document':installed_rack['result']['document'], 'slot':'rear_rack', 'preset':invalid_rack})
    fender_preset = next(preset for preset in library['presets'] if preset['id'] == 'generic-fender')
    installed_fender = execute({'contract_version':1, 'operation':'assembly.fenders', 'payload':{
        'document':road, 'changes':{'rear':{'start_deg':-15, 'sweep_deg':90, 'gap_mm':7,
                                           'stay':{'angle_deg':40}}, 'front':{'gap_mm':8}}}})
    if not installed_fender['ok']:
        raise RuntimeError('Fender installation witness could not be created')
    fender_doc = installed_fender['result']['document']
    add('library-fender-preserve-installation', 'component.apply',
        {'document':fender_doc, 'slot':'fender_rear', 'preset':fender_preset})
    short_fender = copy.deepcopy(fender_preset)
    short_fender['parameters']['sweep_deg'] = 20
    add('library-fender-incompatible-stay', 'component.apply',
        {'document':fender_doc, 'slot':'fender_rear', 'preset':short_fender})
    disc_preset = next(preset for preset in library['presets'] if preset['id'] == 'generic-disc-brake-160')
    brake_result = execute({'contract_version':1, 'operation':'assembly.brakes',
                            'payload':{'document':road, 'changes':{'rear':{
                                'mount_family':'post_mount', 'caliper_angle_deg':32,
                                'mount_inset_mm':9, 'rotor_inset_mm':15, 'adapter':True}}}})
    if not brake_result['ok']:
        raise RuntimeError('Disc brake witness could not be created')
    add('library-disc-brake-rear-installation', 'component.apply',
        {'document':brake_result['result']['document'], 'slot':'brake_rear', 'preset':disc_preset})
    rim_result = execute({'contract_version':1, 'operation':'assembly.brakes',
                          'payload':{'document':road, 'changes':{'rear':{'kind':'rim'}}}})
    if not rim_result['ok']:
        raise RuntimeError('Rim brake witness could not be created')
    add('library-disc-brake-rim-refused', 'component.apply',
        {'document':rim_result['result']['document'], 'slot':'brake_rear', 'preset':disc_preset})
    wheel_preset = next(preset for preset in library['presets'] if preset['id'] == 'generic-wheel')
    library_source = {'contract_version':1, 'operation':'component.apply',
                      'payload':{'document':road, 'slot':'wheel_front', 'preset':wheel_preset}}
    library_result = execute(library_source)
    if not library_result['ok']:
        raise RuntimeError('The built-in wheel must apply to the sample frame')
    library_bound = library_result['result']['document']
    documents['library_bound'] = library_bound
    add('library-extract', 'component.extract', {'document':library_bound, 'slot':'wheel_front',
                                                'id':'my-wheel', 'name':'Ruota personale', 'revision':2})
    add('library-inspect', 'component.inspect', {'document':library_bound})
    modified_library_document = copy.deepcopy(library_bound)
    modified_library_document['wheels']['front']['tire_width_mm'] += 1
    add('library-inspect-modified', 'component.inspect', {'document':modified_library_document})
    unsupported_library_document = copy.deepcopy(library_bound)
    unsupported_library_document['component_presets']['wheel_front']['generator_version'] = 'wheels-9.9.9'
    add('library-inspect-unsupported', 'component.inspect', {'document':unsupported_library_document})
    add('library-duplicate', 'component.validate_library',
        {'library':{'library_version':1, 'presets':[wheel_preset, wheel_preset]}})
    add('library-evidence-missing', 'component.validate', {'preset':{**wheel_preset, 'evidence':{}}})
    add('library-wrong-slot', 'component.apply', {'document':road, 'slot':'fork', 'preset':wheel_preset})
    measured_wheel = copy.deepcopy(wheel_preset)
    measurement_source = 'Riferimento pneumatico di prova'
    measured_wheel['parameters'].update(tire_basis='measured', measurement_reference=measurement_source)
    for field in ('tire_bsd_mm', 'tire_height_mm', 'tire_width_mm'):
        measured_wheel['evidence']['/parameters/' + field] = {'basis':'measured', 'reference':measurement_source, 'note':''}
    add('library-measured-wheel', 'component.validate', {'preset':measured_wheel})
    wrong_measurement = copy.deepcopy(measured_wheel)
    wrong_measurement['evidence']['/parameters/tire_width_mm']['reference'] = 'Riferimento diverso'
    add('library-wheel-inconsistent-measurement', 'component.validate', {'preset':wrong_measurement})
    crankset = next(preset for preset in library['presets'] if preset['family'] == 'crankset')
    cassette = next(preset for preset in library['presets'] if preset['family'] == 'cassette')
    library_drive = execute({'contract_version':1, 'operation':'component.apply',
                             'payload':{'document':road, 'slot':'crankset', 'preset':crankset}})
    if not library_drive['ok']:
        raise RuntimeError('The built-in crankset must apply to the sample frame')
    library_drive = library_drive['result']['document']
    for preset in (cassette, crankset):
        different_pitch = copy.deepcopy(preset)
        different_pitch['revision'] += 1
        different_pitch['parameters']['chain_pitch_mm'] = library_drive['drivetrain']['chain_pitch_mm'] + 1
        add('library-incompatible-pitch-' + preset['family'], 'component.apply',
            {'document':library_drive, 'slot':preset['family'], 'preset':different_pitch})
    measured_part = {'basis':'measured', 'reference':'Banco di prova', 'note':''}
    wrong_family = copy.deepcopy(library_drive)
    wrong_family['component_presets']['crankset'] = copy.deepcopy(cassette)
    wrong_family['component_presets']['crankset']['evidence']['/parameters/chain_pitch_mm'] = measured_part
    add('library-extract-wrong-family-evidence', 'component.extract',
        {'document':wrong_family, 'slot':'crankset', 'id':'crank-test', 'name':'Guarnitura prova'})
    bound_cassette = execute({'contract_version':1, 'operation':'component.apply',
                              'payload':{'document':library_drive, 'slot':'cassette', 'preset':cassette}})
    if not bound_cassette['ok']:
        raise RuntimeError('The built-in cassette must apply to a drivetrain with the same pitch')
    bound_cassette = bound_cassette['result']['document']
    for index in (0, 2):
        bound_cassette['component_presets']['cassette']['evidence'][f'/parameters/cassette/{index}/thickness_mm'] = measured_part
    swapped = copy.deepcopy(bound_cassette)
    cogs = swapped['drivetrain']['cassette']
    cogs[0], cogs[1] = cogs[1], cogs[0]
    add('library-extract-reordered-evidence', 'component.extract',
        {'document':swapped, 'slot':'cassette', 'id':'cassette-test', 'name':'Cassetta prova'})
    shortened = copy.deepcopy(bound_cassette)
    shortened['drivetrain']['cassette'].pop()
    add('library-extract-shortened-evidence', 'component.extract',
        {'document':shortened, 'slot':'cassette', 'id':'cassette-test', 'name':'Cassetta prova'})
    remeasured = copy.deepcopy(library_bound)
    remeasured['component_presets']['wheel_front'] = copy.deepcopy(measured_wheel)
    current_measurement = 'Nuovo riferimento pneumatico'
    remeasured['wheels']['front'].update(tire_basis='measured', measurement_reference=current_measurement)
    add('library-extract-current-measurement', 'component.extract',
        {'document':remeasured, 'slot':'wheel_front', 'id':'wheel-test', 'name':'Ruota rimisurata'})
    # Albarda-sized unequal tires: nominal 29x2.2 front and measured 700x48
    # rear. The reference is a fixture claim, not a real-world measurement.
    mixed = copy.deepcopy(assembly)
    mixed['wheels']['front'].update(tire_label='29 x 2.2', tire_bsd_mm=622, rim_bsd_mm=622,
                                     tire_height_mm=55.88, tire_width_mm=55.88,
                                     tire_basis='assumed', measurement_reference=None)
    mixed['wheels']['rear'].update(tire_label='700 x 48', tire_bsd_mm=622, rim_bsd_mm=622,
                                    tire_height_mm=48, tire_width_mm=48,
                                    tire_basis='measured', measurement_reference='inflated fixture measurement')
    # Omitted fork axle in legacy input remains explicitly unknown.
    mixed['front_end'].pop('fork_axle_diameter_mm', None)
    matched = copy.deepcopy(mixed)
    matched['wheels']['front']['axle_diameter_mm'] = 12
    matched['front_end']['fork_axle_diameter_mm'] = 12
    documents['assembly_mixed_unknown'] = mixed
    documents['assembly_mixed_matched'] = matched
    add('mixed-wheels-unknown-axle', 'assembly.solve', {'document':mixed})
    add('mixed-wheels-matched-axle', 'assembly.solve', {'document':matched})
    add('mixed-wheels-mismatch-axle', 'project.geometry', {'document':matched,
        'front_end_changes':{'fork_axle_diameter_mm':15}})
    add('mixed-wheels-measurement-invalidated', 'project.geometry', {'document':mixed,
        'wheel_changes':{'rear':{'tire_height_mm':49}}})
    suspension = copy.deepcopy(matched)
    suspension['frame']['geometry']['fork_length'] = 510
    suspension['front_end']['suspension'] = {'travel_mm': 100, 'compression_mm': 25}
    documents['assembly_suspension'] = suspension
    add('suspension-sag', 'assembly.solve', {'document': suspension})
    add('fork-steering-domain', 'project.fork_steering_envelope', {'document': suspension,
        'from_deg':-20, 'to_deg':20, 'max_step_deg':20, 'max_step_mm':25})
    add('fork-steering-domain-oversized', 'project.fork_steering_envelope', {'document': suspension,
        'from_deg':-110, 'to_deg':110, 'max_step_deg':5, 'max_step_mm':2.5})
    add('fork-travel-full', 'project.fork_travel', {'document': suspension, 'max_step_mm': 11})
    add('fork-travel-at-steer-angle', 'project.fork_travel', {
        'document': suspension, 'max_step_mm': 11, 'steering_angle_deg': 32})
    add('fork-travel-rigid', 'project.fork_travel', {'document': matched})
    add('fork-travel-invalid-step', 'project.fork_travel', {'document': suspension, 'max_step_mm': 0})
    for label, changes in [
        ('extension', {'travel_mm': 100}),
        ('bottom-out', {'travel_mm': 100, 'compression_mm': 100}),
        ('over-travel', {'travel_mm': 100, 'compression_mm': 101}),
        ('short-at-bottom-out', {'travel_mm': 400}),
        ('rigid', None),
    ]:
        add('suspension-' + label, 'project.geometry', {'document': suspension,
            'front_end_changes': {'suspension': changes}})
    from bikecraft.assembly import add_seating
    seated = add_seating(load_project(assembly)).model_dump(mode='json')
    dropper = copy.deepcopy(seated)
    dropper['seating'].update(post_kind='dropper', dropper_travel_mm=150,
                              dropper_compression_mm=150, saddle_tilt_deg=-8,
                              saddle_fore_aft_mm=25, free_insertion_depth_mm=100)
    documents['assembly_seating'] = seated
    documents['assembly_dropper'] = dropper
    add('seating-add', 'assembly.seating', {'document': road})
    add('seating-solve', 'assembly.solve', {'document': seated})
    add('dropper-solve', 'assembly.solve', {'document': dropper})
    add('seating-edit', 'project.geometry', {'document': seated,
        'seating_changes': {'saddle_tilt_deg': 10, 'post_setback_mm': 0}})
    add('seating-invalid', 'project.geometry', {'document': seated,
        'seating_changes': {'insertion_mm': 10}})
    add('seating-dropper-invalid', 'assembly.seating', {'document': seated,
        'changes': {'post_kind': 'dropper', 'dropper_travel_mm': 150, 'dropper_compression_mm': 151}})
    def seat_control_step(label, operation, payload):
        add(label, operation, payload)
        reference = execute({'contract_version':1,'operation':operation,'payload':payload})
        if not reference['ok']:
            raise RuntimeError(f'{label} failed: {reference["errors"]}')
        document = reference['result']['document']
        documents[label] = document
        return document

    seat_height = seat_control_step('saddle-height-driving', 'assembly.seating', {'document': seated,
        'changes':{'position_control':{'mode':'height','height_mm':745}, 'saddle_reference_offset_x_mm':10}})
    seat_compressed = seat_control_step('saddle-height-dropper', 'assembly.seating', {'document':seat_height,
        'changes':{'post_kind':'dropper','dropper_travel_mm':100,'dropper_compression_mm':65,'post_setback_mm':32}})
    seat_xy = seat_control_step('saddle-xy-driving', 'project.geometry', {'document':seat_compressed,
        'changes':{'seat_bend_offset':20},'seating_changes':{'position_control':{'mode':'saddle_xy','x_mm':-230,'z_mm':720}}})
    clamp_xy = seat_control_step('saddle-clamp-driving','assembly.seating',{'document':seat_xy,
        'changes':{'position_control':{'mode':'clamp_xy','x_mm':-215,'z_mm':680}}})
    seat_control_step('saddle-clamp-slide','assembly.seating',{'document':clamp_xy,'changes':{'saddle_fore_aft_mm':13}})
    seat_control_step('saddle-clear-driving','assembly.seating',{'document':clamp_xy,'changes':{'position_control':None}})
    add('saddle-target-impossible','assembly.seating',{'document':seat_height,
        'changes':{'position_control':{'mode':'height','height_mm':150}}})
    add('saddle-target-conflict','assembly.seating',{'document':seat_height,'changes':{'exposed_length_mm':230}})
    locked_saddle = copy.deepcopy(clamp_xy)
    locked_saddle['frame']['constraints']['locked_fields'] = ['seat_angle']
    add('saddle-target-angle-lock','assembly.seating',{'document':locked_saddle,
        'changes':{'position_control':{'mode':'clamp_xy','x_mm':-260,'z_mm':680}}})
    from bikecraft.assembly import add_drivetrain
    driven = add_drivetrain(load_project(seated)).model_dump(mode='json')
    documents['assembly_drivetrain'] = driven
    brake_setup = seat_control_step('assembly_brakes', 'assembly.brakes', {'document':assembly,
        'changes':{'front':{'mount_family':'post_mount','rotor_diameter_mm':180},'rear':{}}})
    seat_control_step('assembly_brakes_edit', 'project.geometry', {'document':brake_setup,
        'changes':{'chainstay':435},'brake_changes':{'rear':{'mount_family':'is_mount','adapter':True}}})
    add('brake-invalid-rear-pattern', 'assembly.brakes', {'document':brake_setup,
        'changes':{'rear':{'mount_family':'flat_thru'}}})
    rim_setup = seat_control_step('assembly_rim_brakes', 'assembly.brakes', {'document': brake_setup,
        'changes': {'front': {'kind': 'rim', 'mount_setback_mm': 8},
                    'rear': {'kind': 'rim', 'mount_family': 'cantilever', 'angle_deg': 65}}})
    seat_control_step('assembly_rim_brakes_wheel_edit', 'project.geometry', {'document': rim_setup,
        'wheel_changes': {'rear': {'rim_bsd_mm': 584, 'tire_bsd_mm': 584, 'rim_width_mm': 30}},
        'brake_changes': {'rear': {'pad_drop_mm': 0}, 'front': {'kind': 'disc'}}})
    add('assembly_rim_brake_invalid', 'assembly.brakes', {'document': rim_setup,
        'changes': {'rear': {'pad_length_mm': True}}})
    add('drivetrain-add', 'assembly.drivetrain', {'document': road})
    add('drivetrain-solve', 'assembly.solve', {'document': driven})
    rear_mech = seat_control_step('rear_derailleur_study', 'assembly.drivetrain', {'document': driven,
        'changes': {'rear_derailleur': {}}})
    seat_control_step('rear_derailleur_selected_gear', 'project.geometry', {'document': rear_mech,
        'drivetrain_changes': {'selected_cog': 9, 'rear_derailleur': {'cage_length_mm': 85}}})
    seat_control_step('rear_derailleur_overlap', 'project.geometry', {'document': rear_mech,
        'drivetrain_changes': {'rear_derailleur': {'cage_length_mm': 25}}})
    add('rear-derailleur-reject-fractional-teeth', 'assembly.drivetrain', {'document': rear_mech,
        'changes': {'rear_derailleur': {'guide_teeth': 12.5}}})

    front_mech = seat_control_step('front_derailleur_clamp', 'assembly.drivetrain', {'document': rear_mech,
        'changes': {'front_derailleur': {'mount_family': 'clamp', 'mount_height_mm': 70}}})
    seat_control_step('front_derailleur_lateral', 'project.geometry', {'document': front_mech,
        'drivetrain_changes': {'selected_chainring': 1, 'front_derailleur': {'mount_family': 'braze_on',
            'swing': 'lateral', 'cage_yaw_deg': 10}}})
    seat_control_step('front_derailleur_mount_only', 'project.geometry', {'document': front_mech,
        'drivetrain_changes': {'selected_chainring': 1, 'front_derailleur': {'mount_family': 'direct',
            'show_cage': False, 'direct_spacing_mm': 27}}})
    add('front-derailleur-reject-number-as-boolean', 'assembly.drivetrain', {'document': front_mech,
        'changes': {'front_derailleur': {'show_cage': 1}}})
    shoes = seat_control_step('pedal_fit_shoes', 'assembly.drivetrain', {'document': driven,
        'changes': {'pedal_fit': {'left': {'mounting': 'platform', 'yaw_deg': 14},
                                 'right': {'pitch_deg': 14, 'yaw_deg': 8, 'lateral_offset_mm': 5}}}})
    seat_control_step('pedal_fit_phase', 'project.geometry', {'document': shoes, 'drivetrain_changes': {
        'crank_phase_deg': 70, 'pedal_width_mm': 84, 'pedal_fit': {'right': {
            'fore_aft_reference': 'heel', 'fore_aft_mm': 175, 'length_mm': 290}}}})
    add('pedal_fit_bad_reference', 'assembly.drivetrain', {'document': shoes,
        'changes': {'pedal_fit': {'right': {'fore_aft_mm': 270}}}})
    rack_doc = seat_control_step('rack-mount', 'assembly.rack', {'document': road, 'changes': {}})
    add('rack-resolve', 'assembly.solve', {'document': rack_doc})
    rack_fender = seat_control_step('rack-fender', 'assembly.fenders', {'document': rack_doc, 'changes': {'rear': {}}})
    rack_low = seat_control_step('rack-deck-low', 'assembly.rack', {'document': rack_fender, 'changes': {'deck_height_mm': 348}})
    add('rack-fender-clearance', 'assembly.solve', {'document': rack_low})
    seat_control_step('rack-remove', 'assembly.rack', {'document': rack_low, 'changes': None})
    pump_doc = seat_control_step('pump-mount', 'assembly.pump', {'document': road, 'changes': {}})
    add('pump-resolve', 'assembly.solve', {'document': pump_doc})
    stroke_pump = seat_control_step('pump-stroke', 'assembly.pump', {'document': pump_doc,
        'changes': {'travel_mm': 80, 'compression_mm': 80, 'tilt_deg': -4, 'offset_mm': 25}})
    add('pump-stroke-resolve', 'assembly.solve', {'document': stroke_pump})
    seat_control_step('pump-remove', 'assembly.pump', {'document': stroke_pump, 'changes': None})
    add('pump-invalid-travel', 'assembly.pump', {'document': road, 'changes': {'compression_mm': 31}})
    fender_doc = seat_control_step('fender-setup', 'assembly.fenders', {'document': road, 'changes': {
        'front': {'start_deg': 24, 'sweep_deg': 143, 'stay': {'eyelet_x_mm': 5}},
        'rear': {'inner_width_mm': 20, 'gap_mm': 3, 'lip_depth_mm': 35, 'fixed_inner_radius_mm': 348}}})
    add('fender-resolve', 'assembly.solve', {'document': fender_doc})
    wider = seat_control_step('fender-tire-change', 'project.geometry', {'document': fender_doc,
        'wheel_changes': {'rear': {'tire_width_mm': 55, 'tire_height_mm': 45}}})
    add('fender-wider-tire-resolve', 'assembly.solve', {'document': wider})
    seat_control_step('fender-remove', 'assembly.fenders', {'document': wider, 'changes': {'rear': None}})
    add('fender-missed-arc', 'assembly.fenders', {'document': wider,
        'changes': {'front': {'stay': {'angle_deg': -80}}}})
    bag = seat_control_step('cargo-generated-bag', 'assembly.cargo', {'document': road, 'changes': {'frame_bag': {}}})
    add('cargo-template-generated', 'project.frame_bag_template', {'document': bag})
    add('cargo-template-missing-bag', 'project.frame_bag_template', {'document': road})
    resized_bag = seat_control_step('cargo-generated-bag-area', 'assembly.cargo', {
        'document':bag, 'changes':{'frame_bag':{'area_percent':75}}})
    add('cargo-generated-bag-area-solve', 'assembly.solve', {'document':resized_bag})
    add('cargo-generated-bag-area-open-frame-rejected', 'project.geometry', {
        'document':resized_bag, 'changes':{'topology':open_down['topology']}})
    seat_control_step('cargo-bag-overlap', 'assembly.cargo', {'document': bag, 'changes': {
        'frame_bag': {'offset_z_mm': -24}}})
    rack_for_load = seat_control_step('cargo-rack-datum', 'assembly.rack', {'document': road, 'changes': {'deck_pitch_deg': 7}})
    seat_control_step('cargo-deck-load', 'assembly.cargo', {'document': rack_for_load, 'changes': {
        'rack_load': {'length_mm': 200, 'offset_mm': 100},
        'frame_bag': {'outline_mm': [[75,145],[145,275],[-10,280]]}}})
    add('cargo-no-rack', 'assembly.cargo', {'document': road, 'changes': {'rack_load': {}}})
    pannier_drivetrain = seat_control_step('cargo-pannier-shoe', 'assembly.drivetrain', {
        'document': rack_for_load, 'changes': {'crank_length_mm': 170, 'q_factor_mm': 150,
            'pedal_fit': {'right': {'length_mm': 280, 'width_mm': 98}}}})
    panniers = seat_control_step('cargo-pannier-pair', 'assembly.cargo', {'document': pannier_drivetrain,
        'changes': {'pannier_left': {}, 'pannier_right': {'offset_mm': 65}}})
    seat_control_step('cargo-pannier-outer', 'assembly.cargo', {'document': panniers,
        'changes': {'pannier_right': {'rail_gap_mm': 120}}})
    add('cargo-pannier-solve', 'assembly.solve', {'document': panniers})
    cables = seat_control_step('cables-guides-routes', 'assembly.cables', {'document': road, 'changes': {
        'guides': [{'id': 'four', 'channels': 4, 'clock_deg': -25},
                   {'id': 'port', 'kind': 'port', 'tube': 'seat_tube', 'reference': 'end', 'distance_mm': 60}],
        'routes': [{'id': 'rear-brake', 'purpose': 'rear_brake', 'bend_radius_mm': 20,
                    'waypoints': [[0,0,0], [100,0,0], [100,70,0]]},
                   {'id': 'front-shift', 'waypoints': [{'guide': 'four', 'channel': 4}, [300,20,200]]}]}})
    seat_control_step('cables-invalid-bend', 'assembly.cables', {'document': cables, 'changes': {
        'routes': [{'id': 'rear-brake', 'bend_radius_mm': 55,
                    'waypoints': [[0,0,0], [100,0,0], [100,25,0]]}]}})
    routing = json.loads((ROOT / 'tests/fixtures/cable-routing.json').read_text())
    routed = seat_control_step('cables-routing-mixed-clip', 'assembly.cables', {'document': road, 'changes': routing})
    add('cables-routing-sections-drillings-inventory', 'assembly.solve', {'document': routed})
    clip_on = json.loads(json.dumps(routing))
    clip_on['routes'][2]['routing'] = 'clip_on'
    clipped = seat_control_step('cables-routing-clip-on', 'assembly.cables', {'document': road, 'changes': clip_on})
    add('cables-routing-clip-on-schedule-inventory', 'assembly.solve', {'document': clipped})
    clip_on['routes'][2]['waypoints'][0] = {'guide': 'port-a', 'channel': 1}
    add('cables-routing-clip-on-refuses-port', 'assembly.cables', {'document': road, 'changes': clip_on})
    cable_sweep = json.loads((ROOT / 'examples/cable-steering-study.json').read_text())['payload']
    add('cable-steering-five-housings', 'project.cable_steering', cable_sweep)
    sweep_bottle_document = seat_control_step('cable-steering-mounted-bottle', 'assembly.accessories', {
        'document': cable_sweep['document'], 'mounts': [
            {'id': 'water', 'tube': 'head_tube', 'distance_mm': 10, 'clock_deg': 0,
             'bottle_diameter_mm': 100, 'bottle_offset_mm': 0}]})
    add('cable-steering-housing-bottle-bounds', 'project.cable_steering', {
        'document': sweep_bottle_document,
        'configuration': {**cable_sweep['configuration'], 'include_frame_bottles': True}})
    bad_cable_sweep = copy.deepcopy(cable_sweep)
    bad_cable_sweep['configuration']['moving_waypoints']['front-brake'] = [3]
    add('cable-steering-fixed-guide', 'project.cable_steering', bad_cable_sweep)
    add('cables-invalid-guide', 'assembly.cables', {'document': road, 'changes': {
        'routes': [{'id': 'missing', 'waypoints': [{'guide': 'not-here'}, [100,0,0]]}]}})
    with_mounts = seat_control_step('accessory-patterns', 'assembly.accessories', {'document': road, 'mounts': [
        {'id': 'water', 'count': 3, 'clock_deg': 90},
        {'id': 'reverse', 'count': 1, 'reference': 'end', 'clock_deg': 180, 'equipment': 'bosses'},
    ]})
    add('accessory-resolve', 'assembly.solve', {'document': with_mounts})
    seat_control_step('accessory-remove', 'assembly.accessories', {'document': with_mounts, 'mounts': []})
    add('accessory-no-fork', 'assembly.accessories', {'document': road, 'mounts': [{'id': 'fork', 'tube': 'fork_left'}]})
    tool = {'tool_radius_mm':5, 'approach_length_mm':100}
    for label, mount in [
        ('boss-tool-overlap', {'equipment':'bottle', 'bottle_height_mm':190, 'bottle_offset_mm':-20}),
        ('boss-tool-separated', {'equipment':'bottle', 'bottle_height_mm':60, 'bottle_offset_mm':120}),
        ('boss-tool-no-bottle', {'equipment':'bosses'}),
    ]:
        equipped = seat_control_step(label+'-assembly', 'assembly.accessories', {'document':road, 'mounts':[
            {'id':'water', 'tube':'down_tube', **mount}]})
        add(label, 'project.boss_access', {'document':equipped, 'configuration':tool})
    ring_mount = seat_control_step('boss-tool-cage-ring-assembly', 'assembly.accessories', {
        'document':road, 'mounts':[{'id':'water', 'tube':'down_tube', 'equipment':'cage',
                                   'bottle_height_mm':190, 'bottle_offset_mm':-41.8}]})
    add('boss-tool-cage-ring-pairs', 'project.boss_access', {'document':ring_mount, 'configuration':{
        'tool_radius_mm':2, 'approach_length_mm':32, 'include_cage_rings':True}})
    rack_mount = seat_control_step('boss-tool-rack-boss', 'assembly.accessories', {
        'document':road, 'mounts':[{'id':'seat', 'tube':'seat_tube', 'count':1, 'distance_mm':460,
                                   'clock_deg':0, 'equipment':'bosses'}]})
    for label, changes in [
        ('deck', {'deck_offset_mm':150, 'deck_height_mm':370, 'deck_thickness_mm':16}),
        ('rod', {'deck_offset_mm':200, 'deck_height_mm':380, 'deck_length_mm':350,
                 'upper_fraction':.08, 'rod_diameter_mm':18}),
    ]:
        rack_tool = seat_control_step(f'boss-tool-rack-{label}-assembly', 'assembly.rack',
                                      {'document':rack_mount, 'changes':changes})
        add(f'boss-tool-rack-{label}-pairs', 'project.boss_access', {'document':rack_tool, 'configuration':{
            'tool_radius_mm':2, 'approach_length_mm':80, 'include_rear_rack':True}})
        if label == 'rod':
            add('boss-tool-rack-declared-direction', 'project.boss_access', {'document':rack_tool, 'configuration':{
                'tool_radius_mm':2, 'approach_length_mm':80, 'include_rear_rack':True,
                'tool_approach':{'mount_id':'seat','boss_index':1,'outward_direction':[math.sqrt(3)/2,.5,0]}}})
    mounted_tool = seat_control_step('boss-tool-frame-assembly', 'assembly.accessories', {
        'document':road, 'mounts':[{'id':'tool','tube':'down_tube','distance_mm':400,
                                  'clock_deg':90,'count':1,'equipment':'bosses'}]})
    add('boss-tool-frame-pairs', 'project.boss_access', {'document':mounted_tool, 'configuration':{
        'tool_radius_mm':10, 'approach_length_mm':250, 'include_frame_tubes':True}})
    seat_tool = {'tool_radius_mm':10, 'approach_length_mm':250, 'include_seat_tube':True}
    for label, bend_offset in [('straight', 0), ('standard-bend', 10)]:
        seat_frame = seat_control_step('boss-tool-seat-' + label + '-assembly', 'project.geometry', {
            'document':mounted_tool, 'changes':{'seat_bend_offset':bend_offset}})
        add('boss-tool-seat-' + label, 'project.boss_access', {
            'document':seat_frame, 'configuration':seat_tool})
    add('boss-tool-invalid-radius', 'project.boss_access', {
        'document':road, 'configuration':{**tool, 'tool_radius_mm':0}})
    add('lean-bare', 'project.lean', {'document': road, 'angle_deg': 25})
    add('lean-lowest', 'project.lean', {'document': driven, 'angle_deg': 38})
    lean_mixed = seat_control_step('lean-mixed-wheels', 'project.geometry', {
        'document': driven, 'wheel_changes': {'front': {'tire_width_mm': 53, 'tire_height_mm': 48}}})
    add('lean-current-mixed', 'project.lean', {
        'document': lean_mixed, 'angle_deg': 59, 'phase': 'current', 'side': 'left'})
    add('lean-out-of-range', 'project.lean', {'document': driven, 'angle_deg': -1})
    add('steering-bare-frame', 'project.steering', {'document': road, 'angle_deg': -30})
    add('steering-with-shoes', 'project.steering', {'document': shoes, 'angle_deg': 20, 'step_deg': 10})
    mounted_steering = seat_control_step('steering-front-mounted', 'assembly.front_end', {'document': road})
    add('steering-front-clearance', 'project.steering', {
        'document': mounted_steering, 'analysis': 'front', 'angle_deg': 97, 'step_deg': 22})
    add('steering-out-of-range', 'project.steering', {'document': shoes, 'step_deg': 0})
    narrow_cockpit = seat_control_step('steering-narrow-cockpit', 'assembly.front_end', {
        'document': road, 'changes': {'handlebar_width_mm': 220}})
    cockpit_with_bottle = seat_control_step('steering-fixed-bottle', 'assembly.accessories', {
        'document': narrow_cockpit, 'mounts': [
            {'id': 'water', 'tube': 'head_tube', 'distance_mm': 10, 'clock_deg': 0,
             'bottle_diameter_mm': 140, 'bottle_offset_mm': -80},
            {'id': 'fork', 'tube': 'fork_left'},
        ]})
    add('steering-mounted-clearance', 'project.steering', {
        'document': cockpit_with_bottle, 'analysis': 'mounted', 'step_deg': 35,
        'mounted_clearance': {'left': {'hand_radius_mm': 70, 'lever': {
            'start_offset_mm': [0, 0, -110], 'end_offset_mm': [0, 0, -190], 'radius_mm': 8}}},
    })
    add('steering-mounted-invalid', 'project.steering', {
        'document': cockpit_with_bottle, 'analysis': 'mounted',
        'mounted_clearance': {'left': {'hand_radius_mm': True}},
    })
    add('steering-mounted-missing-cockpit', 'project.steering', {
        'document': road, 'analysis': 'mounted', 'mounted_clearance': {'left': {'hand_radius_mm': 40}},
    })
    add('steering-mounted-wrong-mode', 'project.steering', {
        'document': cockpit_with_bottle, 'mounted_clearance': {'left': {'hand_radius_mm': 40}},
    })
    add('steering-mounted-frame-tubes', 'project.steering', {
        'document': cockpit_with_bottle, 'analysis': 'mounted', 'step_deg': 35,
        'mounted_clearance': {'include_frame_tubes': True, 'left': {'hand_radius_mm': 70, 'lever': {
            'start_offset_mm': [0, 0, -110], 'end_offset_mm': [0, 0, -190], 'radius_mm': 8}}},
    })
    cockpit_with_bag = seat_control_step('steering-fixed-frame-bag', 'assembly.cargo', {
        'document': cockpit_with_bottle, 'changes': {'frame_bag': {'width_mm': 120}}})
    add('steering-mounted-frame-bag', 'project.steering', {
        'document': cockpit_with_bag, 'analysis': 'mounted', 'step_deg': 35,
        'mounted_clearance': {'include_frame_bag': True, 'left': {'hand_radius_mm': 70, 'lever': {
            'start_offset_mm': [0, 0, -110], 'end_offset_mm': [0, 0, -190], 'radius_mm': 8}}},
    })
    cockpit_with_pump = seat_control_step('steering-fixed-frame-pump', 'assembly.pump', {
        'document': narrow_cockpit, 'changes': {'reference': 'end', 'distance_mm': 10}})
    for label, document in [('frame-pump', cockpit_with_pump), ('without-pump', narrow_cockpit)]:
        add('steering-mounted-' + label, 'project.steering', {
            'document': document, 'analysis': 'mounted', 'angle_deg': 13, 'step_deg': 35,
            'mounted_clearance': {'include_frame_pump': True, 'left': {'hand_radius_mm': 30}},
        })
    step_cockpit = seat_control_step('steering-step-through-cockpit', 'assembly.front_end', {
        'document': documents['step_through']})
    add('steering-mounted-step-through', 'project.steering', {
        'document': step_cockpit, 'analysis': 'mounted', 'step_deg': 35,
        'mounted_clearance': {'include_frame_tubes': True, 'left': {'hand_radius_mm': 40}},
    })
    pedal_driven = seat_control_step('pedal-height-driving', 'project.geometry', {'document':driven,
        'mode':'reach_stack','values':{'reach':driven['frame']['geometry']['reach'],
        'stack':driven['frame']['geometry']['stack'],'pedal_axle_height':120}})
    seat_control_step('pedal-height-components', 'project.geometry', {'document':pedal_driven,
        'drivetrain_changes':{'crank_length_mm':175}, 'wheel_changes':{'rear':{'tire_height_mm':49}}})
    add('pedal-height-without-drivetrain', 'project.geometry', {'document':road,
        'constraints':{'bb_mode':'pedal_axle_height'}})
    bar_driven = seat_control_step('assembly_bar_driven', 'project.geometry', {'document':assembly,
        'mode':'handlebar_xy','values':{'handlebar_x':465.25,'handlebar_z':638.75}})
    seat_control_step('assembly_bar_stem_edit', 'project.geometry', {'document':bar_driven,
        'changes':{'head_angle':71},'front_end_changes':{'stem_length_mm':110,'spacer_stack_mm':24}})
    fitted_bar = seat_control_step('assembly_bar_distances', 'project.geometry', {'document':seated,
        'constraints':{'mode':'handlebar_distances'}})
    seat_control_step('assembly_bar_distances_edit', 'project.geometry', {'document':fitted_bar,
        'seating_changes':{'saddle_reference_offset_x_mm':12, 'position_control':{'mode':'clamp_xy','x_mm':-215,'z_mm':680}},
        'front_end_changes':{'stem_length_mm':105}})
    add('bar-distances-unreachable', 'project.geometry', {'document':fitted_bar,
        'mode':'handlebar_distances','values':{'bb_to_handlebar':1,'saddle_to_handlebar':1}})
    hands = seat_control_step('assembly_hands_driven', 'project.geometry', {'document':seated,
        'mode':'hand_polar','values':{'bb_to_hands':740,'bb_to_hands_angle':58}})
    seat_control_step('assembly_hands_drop_edit', 'project.geometry', {'document':hands,
        'front_end_changes':{'handlebar_kind':'drop','drop_hand_position':'drops','drop_depth_mm':75,
                             'stem_length_mm':65,'hand_offset_x_mm':7,'hand_offset_z_mm':-4},
        'seating_changes':{'position_control':{'mode':'clamp_xy','x_mm':-215,'z_mm':680}}})
    add('hands-invalid-angle', 'project.geometry', {'document':hands, 'mode':'hand_polar',
        'values':{'bb_to_hands':740,'bb_to_hands_angle':181}})
    fit = {'document': seated, 'measurements': {'saddle_height': 740}}
    rider_config = {'torso_deg': 48, 'foot_motion': {'phase_a_deg': 330, 'pitch_a_deg': -10,
                    'phase_b_deg': 30, 'pitch_b_deg': 20}}
    rider_bike = seat_control_step('rider-mount-drive', 'assembly.drivetrain', {'document': seated, 'changes': {
        'crank_phase_deg':30, 'pedal_fit':{'right':{'pitch_deg':12,'yaw_deg':8}}}})
    add('rider-missing', 'project.rider', {'document':road})
    add('rider-pose', 'project.rider', {'document':rider_bike})
    add('rider-variable-pitch', 'project.rider', {'document':rider_bike,'phase_deg':360,'configuration':rider_config})
    add('rider-playback', 'project.rider', {'document':rider_bike,'configuration':rider_config,
        'phase_deg':17.3,'include_frames':True})
    add('rider-invalid-phase', 'project.rider', {'document':rider_bike,'phase_deg':361})
    add('rider-save', 'assembly.rider', {'document':rider_bike,'configuration':rider_config})
    anatomy = {'document':rider_bike,'scheme':'rider-direct',
               'measurements':{'thigh':455,'shank':420,'torso':480,'upper_arm':305,'forearm':290}}
    add('fit-rider-partial', 'project.fit', {**anatomy,'measurements':{'thigh':455}})
    add('fit-rider-report', 'project.fit', anatomy)
    add('fit-rider-apply', 'project.fit.apply', {**anatomy,'target':'rider_anatomy'})
    add('fit-rider-missing', 'project.fit.apply', {**anatomy,'measurements':{},'target':'rider_anatomy'})
    body_profile = {'protocol':'bikecraft-body-v1','provenance':'self_measured','inseam_mm':842,'foot_mm':271}
    body_rider = {**rider_config,'avatar_basis':'example','body_measurements':body_profile,'posture_preference':'endurance'}
    measured = {**body_rider, 'body_measurements': {'protocol': 'bikecraft-body-v2', 'provenance': 'fitter',
        'inseam_mm': 840, 'thigh_mm': 460, 'shank_mm': 402, 'leg_provenance': 'assisted', 'shoulder_width_mm': 390}}
    for operation in ('project.rider', 'assembly.rider'):
        add('v2-' + operation, operation, {'document': rider_bike, 'configuration': measured})
    from bikecraft.rider import estimate_avatar_from_body
    est_profile = {'protocol':'bikecraft-body-v1','provenance':'fitter','height_mm':1780,'inseam_mm':842,'torso_mm':610,'arm_mm':640,'foot_mm':271}
    est_rider = {**rider_config,**estimate_avatar_from_body(est_profile)['values'],'avatar_basis':'profile_estimated','body_measurements':est_profile,'posture_preference':'endurance'}
    add('rider-body-profile-save', 'assembly.rider', {'document':rider_bike,'configuration':body_rider})
    add('rider-profile-estimated-save', 'assembly.rider', {'document':rider_bike,'configuration':est_rider})
    est_bike = native_execute({'contract_version':1,'operation':'assembly.rider','request_id':'est-body',
        'payload':{'document':rider_bike,'configuration':est_rider}})['result']['document']
    add('rider-profile-estimated-study', 'project.rider', {'document':est_bike})
    prefill_profile = {
        'protocol':'bikecraft-body-v1','provenance':'self_measured',
        'height_mm':1756,'inseam_mm':860,'torso_mm':593,'arm_mm':660,'foot_mm':271,
        'reference_group':'male','prefill_method':'ansur2-height-quantile-p50-v1',
        'estimated_fields':['torso_mm','arm_mm','foot_mm'],
    }
    prefill_rider = {**rider_config,**estimate_avatar_from_body(prefill_profile)['values'],
        'avatar_basis':'profile_estimated','body_measurements':prefill_profile}
    add('rider-prefill-save', 'assembly.rider', {'document':rider_bike,'configuration':prefill_rider})
    add('rider-body-profile-frame', 'assembly.rider', {'document':road,'configuration':{'avatar_basis':'example',
        'body_measurements':body_profile}})
    add('rider-body-profile-invalid', 'assembly.rider', {'document':road,'configuration':{
        'body_measurements':{**body_profile,'protocol':'fit-kit'}}})
    body_bike = native_execute({'contract_version':1,'operation':'assembly.rider','request_id':'body',
        'payload':{'document':rider_bike,'configuration':body_rider}})['result']['document']
    add('fit-rider-apply-keeps-body', 'project.fit.apply', {**anatomy,'document':body_bike,'target':'rider_anatomy'})
    add('fit-reference-report', 'project.fit', fit)
    add('fit-apply-saddle-height', 'project.fit.apply', {**fit, 'target': 'saddle_height'})
    add('fit-no-measurements', 'project.fit.apply', {'document': seated, 'target': 'saddle_height'})
    add('fit-custom-estimate', 'project.fit', {'document': seated, 'measurements': {'primary': 800},
        'scheme': {'version': 1, 'name': 'Test estimate', 'inputs': [
            {'id': 'primary', 'label': 'Primary'},
            {'id': 'derived', 'label': 'Derived', 'estimate': {'from': 'primary', 'factor': 0.5}},
        ], 'targets': {'saddle_height': {'distance': {
            'offset_mm': 40, 'terms': {'derived': 1.75},
        }}}}})
    add('bar-without-cockpit', 'project.geometry', {'document':road, 'constraints':{'mode':'handlebar_xy'}})
    belt = seat_control_step('assembly_belt_sizing', 'assembly.drivetrain', {'document':driven, 'changes':{
        'chainrings':[{'teeth':40,'chainline_mm':45,'thickness_mm':3}],
        'cassette':[{'teeth':22,'chainline_mm':45,'thickness_mm':2}], 'selected_cog':0,
        'sizing':{'mode':'belt','belt_teeth':[108,110,112]}}})
    drive_systems = json.loads((ROOT / 'tests/fixtures/drive_systems.json').read_text())
    for case in drive_systems:
        payload = {'document': driven, **case['edits']}
        add(case['name'] + '-select', 'project.geometry', payload)
        request = {'contract_version': 1, 'operation': 'project.geometry', 'payload': payload}
        fitted = native_execute(request)
        if not fitted['ok']:
            raise ValueError(f"{case['name']}: {fitted['errors']}")
        add(case['name'] + '-reopen', 'assembly.solve', {'document': fitted['result']['document']})
    add('belt-sizing-offset', 'project.geometry', {'document':belt, 'drivetrain_changes':{
        'cassette':[{'teeth':22,'chainline_mm':46,'thickness_mm':2}]}})
    add('single-chain-sizing', 'assembly.drivetrain', {'document':belt,
        'changes':{'sizing':{'mode':'single_speed','extra_pairs':0}}})
    add('belt-sizing-duplicate', 'assembly.drivetrain', {'document':belt,
        'changes':{'sizing':{'mode':'belt','belt_teeth':[100,100]}}})
    add('drivetrain-select', 'project.geometry', {'document': driven,
        'drivetrain_changes': {'selected_chainring': 1, 'selected_cog': 9, 'crank_phase_deg': 90, 'cadence_rpm': 100}})
    add('drivetrain-invalid-index', 'project.geometry', {'document': driven,
        'drivetrain_changes': {'selected_cog': 10}})
    add('drivetrain-invalid-teeth', 'assembly.drivetrain', {'document': driven,
        'changes': {'chainrings': [{'teeth': True, 'chainline_mm': 45, 'thickness_mm': 3}]}})
    single = copy.deepcopy(driven)
    single['wheels']['rear'].update(tire_height_mm=48, tire_width_mm=48,
        tire_basis='measured', measurement_reference='fixture: inflated radius 359 mm')
    single['drivetrain'].update(chainrings=[{'teeth':40,'chainline_mm':45,'thickness_mm':3}],
        cassette=[{'teeth':20,'chainline_mm':45,'thickness_mm':2}], selected_chainring=0, selected_cog=0)
    documents['assembly_single_drive'] = single
    add('drivetrain-single-coplanar', 'assembly.solve', {'document':single})
    triple = copy.deepcopy(driven)
    triple['drivetrain'].update(chainrings=[{'teeth':n,'chainline_mm':c,'thickness_mm':3}
        for n,c in [(52,50),(39,45),(30,40)]],
        cassette=[{'teeth':10+i,'chainline_mm':62-3*i,'thickness_mm':2} for i in range(14)],
        selected_chainring=2, selected_cog=13, crank_phase_deg=-35)
    documents['assembly_triple_drive'] = triple
    add('drivetrain-triple-14-cogs', 'assembly.solve', {'document':triple})
    from bikecraft.assembly import add_mass_properties, resolve_assembly
    from bikecraft.project_edits import apply_project_changes
    mass_seed = add_mass_properties(load_project(driven))
    mass_ids = [row['id'] for row in resolve_assembly(mass_seed)['mass_properties']['inventory']]
    mass_records = {identifier:{'basis':'declared','source':'Synthetic WASM fixture',
        'mass_g':1000,'mass_uncertainty_g':10,'center_mm':[10,20,30],
        'center_basis':'assumed','center_source':'Synthetic coordinates','center_uncertainty_mm':[1,2,3]}
        for identifier in mass_ids}
    mass_records['frame'].update(basis='calculated',mass_g=None,mass_uncertainty_g=None,
        volume_mm3=1000000,volume_uncertainty_mm3=1000,volume_source='Synthetic qualified volume',
        volume_basis='qualified_physical',material={'name':'Synthetic material','density_g_cm3':1,
        'density_uncertainty_g_cm3':.01,'source':'Synthetic density, not manufacturer data'})
    mass_doc = apply_project_changes(mass_seed,{}, {},mass_properties_changes={'components':mass_records})
    mass_raw = mass_doc.model_dump(mode='json')
    documents['assembly_mass'] = mass_raw
    add('mass-add', 'assembly.mass_properties', {'document':road})
    add('mass-complete', 'assembly.solve', {'document':mass_raw})
    support_uncertainty = {'front_axle_xz_mm':[3,8], 'rear_axle_xz_mm':[2,5],
        'front_radius_mm':12, 'rear_radius_mm':7, 'source':'Synthetic ground tolerance'}
    bounded_mass = apply_project_changes(mass_doc,{}, {},
        mass_properties_changes={'ground_uncertainty':support_uncertainty})
    add('mass-ground-bounds', 'assembly.solve', {'document':bounded_mass.model_dump(mode='json')})
    invalid_support = apply_project_changes(bounded_mass,{}, {},
        mass_properties_changes={'ground_uncertainty':{**support_uncertainty,'front_radius_mm':500}})
    add('mass-ground-bounds-indeterminate','assembly.solve',{'document':invalid_support.model_dump(mode='json')})
    add('mass-ground-uncertainty-remove','assembly.mass_properties',
        {'document':bounded_mass.model_dump(mode='json'),'changes':{'ground_uncertainty':None}})
    add('mass-ground-uncertainty-reject-boolean','assembly.mass_properties',
        {'document':mass_raw,'changes':{'ground_uncertainty':{**support_uncertainty,'front_radius_mm':True}}})
    no_spacers = apply_project_changes(mass_doc,{}, {},front_end_changes={'spacer_stack_mm':0})
    no_spacers_ids = [row['id'] for row in resolve_assembly(no_spacers)['mass_properties']['inventory']]
    no_spacers = apply_project_changes(no_spacers,{}, {},mass_properties_changes={'reconfirm_components':no_spacers_ids})
    documents['assembly_mass_no_spacers'] = no_spacers.model_dump(mode='json')
    add('mass-no-spacers', 'assembly.solve', {'document':no_spacers.model_dump(mode='json')})
    add('mass-missing', 'project.geometry', {'document':mass_raw,
        'mass_properties_changes':{'components':{'frame':None}}})
    stale = apply_project_changes(mass_doc,{'reach':mass_doc.frame.geometry.reach+5},{})
    stale_raw = stale.model_dump(mode='json')
    documents['assembly_mass_stale'] = stale_raw
    add('mass-stale', 'assembly.solve', {'document':stale_raw})
    add('mass-no-silent-reconfirm', 'assembly.mass_properties', {'document':stale_raw,
        'changes':{'components':{'frame':mass_raw['mass_properties']['components']['frame']}}})
    add('mass-reconfirm', 'assembly.mass_properties', {'document':stale_raw,
        'changes':{'reconfirm_components':mass_ids}})
    add('mass-proxy-rejected', 'assembly.mass_properties', {'document':mass_raw,
        'changes':{'components':{'frame':{**mass_records['frame'],'volume_basis':'proxy'}}}})
    cargo={'id':'bags','label':'Synthetic bags','category':'cargo','record':{
        'basis':'declared','source':'Synthetic baggage example','quantity':2,'variant':'pair',
        'mass_g':5000,'mass_uncertainty_g':100,'center_mm':[-200,0,500],
        'center_basis':'assumed','center_source':'Synthetic placement','center_uncertainty_mm':[10,10,10]}}
    loaded=apply_project_changes(mass_doc,{}, {},mass_properties_changes={'loads':[cargo]})
    documents['assembly_mass_load'] = loaded.model_dump(mode='json')
    add('mass-load', 'assembly.solve', {'document':loaded.model_dump(mode='json')})
    def rear_document(operation, payload):
        response = execute({'contract_version':1, 'operation':operation, 'payload':payload})
        if not response['ok']:
            raise RuntimeError('Rear triangle fixture is invalid: ' + str(response['errors']))
        return response['result']['document']

    seeded_rear = rear_document('project.rear_triangle', {'document':road})
    rack_carrier = seat_control_step('rack-carrier', 'assembly.rack', {'document': seeded_rear,
        'changes': {'lower_radius_mm': 0}})
    add('rack-slot-site', 'assembly.solve', {'document': rack_carrier})
    add('rear-defaults', 'project.rear_triangle', {'document':road})
    close_stay = copy.deepcopy(seeded_rear)
    close_stay['geometry']['rear_triangle']['stays']['chain_left'].update(
        json.loads((FIXTURES/'stay-envelope-close.json').read_text()))
    add('rear-stay-envelope-close','frame.solve',{'document':close_stay})
    rear_config = copy.deepcopy(seeded_rear['geometry']['rear_triangle'])
    rear_config['dropouts'].update(mode='slider', left_reference_y_mm=67.5, drive_reference_y_mm=-67.5,
                                   plate_length_mm=52, slider_min_mm=-12, slider_max_mm=12, slider_position_mm=0)
    for role, stay in rear_config['stays'].items():
        stay['end_offset_mm'][0] = 21
        if role.startswith('chain_'):
            stay['bends'] = [{'fraction':0.5, 'offset_y_mm':18 if role.endswith('_left') else -22,
                              'offset_z_mm':-4, 'radius_mm':70}]
    rear_frame = rear_document('project.rear_triangle', {'document':road, 'configuration':rear_config})
    rear_assembly = rear_document('project.rear_triangle', {'document':driven, 'configuration':rear_config})
    documents['rear_custom'] = rear_frame
    documents['assembly_rear_custom'] = rear_assembly
    add('rear-frame', 'frame.solve', {'document':rear_frame})
    add('rear-assembly', 'assembly.solve', {'document':rear_assembly})
    sprocket_rear = copy.deepcopy(rear_assembly)
    sprocket_rear['drivetrain']['chainrings'][0]['outer_diameter_mm'] = 180
    sprocket_rear['drivetrain']['cassette'][0]['outer_diameter_mm'] = 48
    add('rear-assembly-sprocket-envelope','assembly.solve',{'document':sprocket_rear})
    bolt_rear = copy.deepcopy(sprocket_rear)
    bolt_rear['drivetrain']['chainrings'][1]['bolt_heads'] = {
        'count':5,'bolt_circle_mm':74,'head_diameter_mm':9,'inward_projection_mm':4,'phase_offset_deg':37,
    }
    add('rear-assembly-chainring-bolts','assembly.solve',{'document':bolt_rear})
    documents['assembly_rear_chainring_bolts'] = bolt_rear
    bad_bolts = copy.deepcopy(bolt_rear['drivetrain']['chainrings'])
    bad_bolts[1]['bolt_heads']['bolt_circle_mm'] = 8
    add('rear-assembly-overlapping-chainring-bolts','assembly.drivetrain',
        {'document':bolt_rear,'changes':{'chainrings':bad_bolts}})
    sprocket_rejected = copy.deepcopy(sprocket_rear['drivetrain']['chainrings'])
    sprocket_rejected[0]['outer_diameter_mm'] = 100
    add('rear-assembly-sprocket-diameter-too-small','assembly.drivetrain',
        {'document':sprocket_rear,'changes':{'chainrings':sprocket_rejected}})
    phase_rear = copy.deepcopy(rear_assembly)
    phase_rear['drivetrain']['crank_phase_deg'] = 137
    add('rear-assembly-crank-revolution','assembly.solve',{'document':phase_rear})
    with_bridges = copy.deepcopy(rear_config)
    with_bridges['bridges'] = {
        'chain_bridge': {'from_dropout_mm': 330, 'drive_offset_mm': 5, 'diameter_mm': 13, 'wall_mm': 1},
        'seat_bridge': {'from_dropout_mm': 350, 'diameter_mm': 15, 'wall_mm': 1.2, 'rise_mm': 8},
    }
    bridged = rear_document('project.rear_triangle', {'document': rear_assembly, 'configuration': with_bridges})
    documents['assembly_rear_bridges'] = bridged
    add('rear-bridges', 'assembly.solve', {'document': bridged})
    with_bad_bridge = copy.deepcopy(with_bridges)
    with_bad_bridge['bridges']['chain_bridge']['rise_mm'] = 100
    add('rear-bridge-invalid-rise', 'project.rear_triangle',
        {'document': bridged, 'configuration': with_bad_bridge})
    axle_bridges = copy.deepcopy(with_bridges)
    axle_bridges['bridges']['seat_bridge'].pop('from_dropout_mm')
    axle_bridges['bridges']['seat_bridge']['axle_to_center_xz_mm'] = 330
    axle_bridged = rear_document('project.rear_triangle', {'document': rear_assembly, 'configuration': axle_bridges})
    documents['assembly_rear_axle_bridge'] = axle_bridged
    add('rear-axle-bridge', 'assembly.solve', {'document': axle_bridged})
    locked_axle_bridge = rear_document('project.geometry', {'document': axle_bridged, 'constraints': {'frame_locked': True}})
    axle_bridges['dropouts']['slider_position_mm'] = 7
    slide_bridge = {'document': locked_axle_bridge, 'changes': {'rear_triangle': axle_bridges}}
    add('rear-axle-bridge-slide-locked', 'project.geometry', slide_bridge)
    shifted_bridge = rear_document('project.geometry', slide_bridge)
    add('rear-axle-bridge-slide-solved', 'assembly.solve', {'document': shifted_bridge})
    add('rear-axle-bridge-unlock', 'project.geometry',
        {'document': shifted_bridge, 'constraints': {'frame_locked': False}})
    oval_bridges = copy.deepcopy(with_bridges)
    oval_bridges['bridges']['chain_bridge']['normal_diameter_mm'] = 18
    oval_bridges['bridges']['seat_bridge']['normal_diameter_mm'] = 10
    oval_rear = rear_document('project.rear_triangle', {'document': rear_assembly, 'configuration': oval_bridges})
    documents['assembly_rear_oval_bridges'] = oval_rear
    add('rear-oval-bridges', 'assembly.solve', {'document': oval_rear})
    drilled_bridges = copy.deepcopy(oval_bridges)
    drilled_bridges['bridges']['seat_bridge'].pop('from_dropout_mm')
    drilled_bridges['bridges']['seat_bridge'].update(axle_to_hole_face_xz_mm=330, brake_hole_diameter_mm=6)
    drilled_rear = rear_document('project.rear_triangle', {'document': rear_assembly, 'configuration': drilled_bridges})
    documents['assembly_rear_drilled_bridge'] = drilled_rear
    add('rear-drilled-bridge', 'assembly.solve', {'document': drilled_rear})
    nut_bridges = copy.deepcopy(drilled_bridges)
    nut_bridges['bridges']['seat_bridge'].update(wall_mm=1.5,
        brake_nut_recess={'diameter_mm':8, 'depth_mm':1.2, 'side':'negative'})
    nut_payload = {'document':rear_assembly, 'configuration':nut_bridges}
    nut_rear = rear_document('project.rear_triangle', nut_payload)
    documents['assembly_rear_bridge_nut_seat'] = nut_rear
    add('rear-bridge-nut-seat-edit', 'project.rear_triangle', nut_payload)
    add('rear-bridge-nut-seat', 'assembly.solve', {'document':nut_rear})
    mount_payload = {'document':nut_rear, 'changes':{'rear':{'kind':'rim','bridge_mount':{
        'bridge':'seat_bridge','body_side':'positive','hardware':{
            'stud_diameter_mm':5.5,'stud_length_mm':12,'stud_threaded_length_mm':10,
            'nut_head_diameter_mm':7.9,'nut_barrel_diameter_mm':5.7,'nut_barrel_length_mm':4,
            'nut_thread_depth_mm':9,'min_engagement_mm':6,'nut_bore_depth_mm':10,
        }}}}}
    add('rear-caliper-bridge-edit','assembly.brakes',mount_payload)
    attached_caliper = rear_document('assembly.brakes',mount_payload)
    add('rear-caliper-bridge-solve','assembly.solve',{'document':attached_caliper})
    documents['assembly_rear_caliper_bridge'] = attached_caliper
    nut_mount = copy.deepcopy(mount_payload)
    measured = nut_mount['changes']['rear']['bridge_mount']['hardware']
    measured['nut_shape'] = {'head_height_mm':6.5,'bore_diameter_mm':4.6,'bore_kind':'blind'}
    add('rear-caliper-fasteners-edit','assembly.brakes',nut_mount)
    mounted_fasteners = rear_document('assembly.brakes',nut_mount)
    add('rear-caliper-fasteners-solve','assembly.solve',{'document':mounted_fasteners})
    documents['assembly_rear_caliper_fasteners'] = mounted_fasteners
    rejected_nut = copy.deepcopy(nut_payload)
    rejected_nut['configuration']['bridges']['seat_bridge']['brake_nut_recess']['depth_mm'] = 2
    add('rear-bridge-nut-seat-too-deep', 'project.rear_triangle', rejected_nut)
    moved_rear = copy.deepcopy(rear_config)
    moved_rear['dropouts']['slider_position_mm'] = 4
    unlocked_payload = {'document':rear_assembly, 'changes':{'rear_triangle':moved_rear}}
    add('rear-slider-unlocked', 'project.geometry', unlocked_payload)
    unlocked_rear = rear_document('project.geometry', unlocked_payload)
    locked_rear = rear_document('project.geometry', {'document':unlocked_rear, 'constraints':{'frame_locked':True}})
    add('rear-assembly-carrier-base', 'assembly.solve', {'document':locked_rear})
    moved_again = copy.deepcopy(moved_rear)
    moved_again['dropouts']['slider_position_mm'] = 9
    locked_payload = {'document':locked_rear, 'changes':{'rear_triangle':moved_again}}
    add('rear-slider-locked', 'project.geometry', locked_payload)
    locked_moved_rear = rear_document('project.geometry', locked_payload)
    add('rear-assembly-axle-moved', 'assembly.solve', {'document':locked_moved_rear})
    locked_chainstay = copy.deepcopy(locked_rear)
    locked_chainstay['frame']['constraints']['locked_fields'] = ['chainstay']
    add('rear-slider-chainstay-locked', 'project.geometry',
        {'document':locked_chainstay, 'changes':{'rear_triangle':moved_again}})
    outside_travel = copy.deepcopy(rear_config)
    outside_travel['dropouts']['slider_position_mm'] = 13
    add('rear-slider-outside-travel', 'project.geometry',
        {'document':rear_frame, 'changes':{'rear_triangle':outside_travel}})
    equal_seat_diameter = copy.deepcopy(rear_config)
    equal_seat_diameter['dropouts']['hub_seat_diameter_mm'] = equal_seat_diameter['dropouts']['axle_diameter_mm']
    add('rear-hub-seat-axle-diameter', 'project.geometry',
        {'document':rear_frame, 'changes':{'rear_triangle':equal_seat_diameter}})
    stay_in_recess = copy.deepcopy(seeded_rear['geometry']['rear_triangle'])
    stay_in_recess['dropouts'].update(left_reference_y_mm=67.5, drive_reference_y_mm=-67.5, hub_seat_diameter_mm=25)
    stay_in_recess['stays']['chain_left']['end_offset_mm'] = [10,0,0]
    add('rear-stay-in-hub-seat-recess', 'project.geometry',
        {'document':seeded_rear, 'changes':{'rear_triangle':stay_in_recess}})
    def tubing_stock(kind, sizes, *, stock_length=1000, **extra):
        stations = [
            dict(s_mm=position, kind=kind, width_mm=width, height_mm=height,
                 wall_mm=wall, corner_radius_mm=corner)
            for position, width, height, wall, corner in sizes
        ]
        return {'stock_length_mm':stock_length, 'source':'Synthetic profile for engine parity', 'stations':stations, **extra}

    tubes = {
        'top_tube': tubing_stock('oval', [(0,40,28,1,0), (600,46,34,0.8,0), (1000,50,36,1.4,0)],
                                 reverse=True, trim_start_mm=20, roll_deg=30),
        'down_tube': tubing_stock('rectangular', [(0,44,34,1.2,4), (1000,51,40,1.6,5)]),
        'seat_tube': tubing_stock('round', [(0,30,30,1.4,0), (1000,30,30,1.4,0)], bends=[
            {'fraction':0.3, 'offset_mm':17, 'radius_mm':45},
            {'fraction':0.7, 'offset_mm':-14, 'radius_mm':38},
        ]),
    }
    tubing_document = copy.deepcopy(road)
    tubing_document['geometry']['tube_overrides'] = tubes
    documents['advanced_tubing'] = tubing_document
    add('steering-bounded-tube', 'project.steering', {
        'document': tubing_document, 'analysis': 'front', 'angle_deg': 25, 'step_deg': 30})
    shaped_pump = seat_control_step('pump-bent-host', 'assembly.pump', {'document': tubing_document,
        'changes': {'tube': 'seat_tube', 'reference': 'end', 'distance_mm': 180, 'clock_deg': 45,
                    'head_at_anchor': False, 'head_roll_deg': 90}})
    add('pump-bent-resolve', 'assembly.solve', {'document': shaped_pump})
    shaped_mounts = seat_control_step('accessory-rolled-tubes', 'assembly.accessories', {'document': tubing_document,
        'mounts': [{'id': 'case', 'clock_deg': 45, 'equipment': 'cage'},
                   {'id': 'seat', 'tube': 'seat_tube', 'distance_mm': 120, 'clock_deg': -90}]})
    add('accessory-shaped-resolve', 'assembly.solve', {'document': shaped_mounts})
    shaped_bag = seat_control_step('cargo-shaped-host', 'assembly.cargo', {'document': tubing_document,
                                    'changes': {'frame_bag': {'gap_mm': 10, 'width_mm': 58}}})
    add('cargo-shaped-resolve', 'assembly.solve', {'document': shaped_bag})
    add('tubing-solve', 'frame.solve', {'document':tubing_document})
    round_wall_document = copy.deepcopy(road)
    round_wall_document['geometry']['tube_overrides'] = {'down_tube': tubing_stock('round', [
        (0,28,28,1.4,0), (450,46,46,.7,0), (900,64,64,1.2,0),
    ], stock_length=900, trim_start_mm=40, reverse=True)}
    add('tubing-straight-round-lateral-wall', 'frame.solve', {'document':round_wall_document})
    oval_wall_document = copy.deepcopy(road)
    oval_wall_document['geometry']['tube_overrides'] = {'down_tube': tubing_stock('oval', [
        (0,28,27.95,1,0), (900,190,189.95,1,0),
    ], stock_length=900, trim_start_mm=40, roll_deg=12)}
    add('tubing-straight-oval-lateral-wall-bound', 'frame.solve', {'document':oval_wall_document})
    curved_wall_document = copy.deepcopy(road)
    curved_wall_document['geometry']['tube_overrides'] = {'top_tube': tubing_stock('oval', [
        (0,36,26,.8,0), (900,36,26,.8,0),
    ], stock_length=900, trim_start_mm=12, reverse=True, roll_deg=37,
       bends=[{'fraction':.5, 'offset_mm':25, 'radius_mm':80}])}
    add('tubing-single-fillet-lateral-wall', 'frame.solve', {'document':curved_wall_document})
    s_bend_document = copy.deepcopy(curved_wall_document)
    s_bend_document['geometry']['tube_overrides']['top_tube']['bends'] = [
        {'fraction':.3, 'offset_mm':25, 'radius_mm':80},
        {'fraction':.65, 'offset_mm':-20, 'radius_mm':70},
    ]
    add('tubing-s-bend-lateral-wall', 'frame.solve', {'document':s_bend_document})
    variable_bend_document = copy.deepcopy(s_bend_document)
    variable_bend_document['geometry']['tube_overrides']['top_tube']['stations'][1].update(
        width_mm=50, height_mm=30, wall_mm=.7)
    add('tubing-variable-bend-wall-bound', 'frame.solve', {'document':variable_bend_document})
    aero_wall_document = copy.deepcopy(tubing_document)
    aero_wall_document['geometry']['tube_overrides']['top_tube'] = tubing_stock('aero', [
        (0,28,48,.8,0), (900,32,55,1,0),
    ], stock_length=900, trim_start_mm=20, roll_deg=12,
       bends=[{'fraction':.5, 'offset_mm':18, 'radius_mm':70}])
    add('tubing-aero-lateral-wall-bound', 'frame.solve', {'document':aero_wall_document})
    for reverse in (False, True):
        lost_knot_document = copy.deepcopy(road)
        first = 128. if reverse else 1. + 2*math.ulp(1.)
        thin = math.nextafter(first, math.inf)
        last = math.nextafter(thin, math.inf)
        kind, height = ('round', 36) if reverse else ('oval', 26)
        lost_knot_document['geometry']['tube_overrides'] = {'top_tube': tubing_stock(kind, [
            (0,36,height,1,0), (first,36,height,1,0), (thin,36,height,.25,0),
            (last,36,height,1,0), (800,36,height,1,0),
        ], stock_length=800, trim_start_mm=190 if reverse else math.ulp(1.)/2, reverse=reverse)}
        add('tubing-lost-knot-reverse' if reverse else 'tubing-lost-knot-forward',
            'frame.solve', {'document':lost_knot_document})
    add('tubing-edit', 'project.geometry', {'document':road, 'changes':{'tube_overrides':tubes}})
    sleeve = {'length_mm':60, 'setback_mm':8, 'wall_mm':1.5, 'radial_gap_mm':.2}
    sleeved = rear_document('project.geometry', {'document':tubing_document,
        'changes':{'seat_sleeve':sleeve, 'seat_sleeve_lower':{**sleeve, 'length_mm':40}}})
    documents['seat_sleeve'] = sleeved
    add('seat-sleeve-solve', 'frame.solve', {'document':sleeved})
    add('seat-sleeve-remove', 'project.geometry', {'document':sleeved, 'changes':{'seat_sleeve':None}})
    add('seat-sleeve-lower-remove', 'project.geometry', {'document':sleeved, 'changes':{'seat_sleeve_lower':None}})
    add('seat-sleeve-crosses-bend', 'project.geometry', {
        'document':sleeved, 'changes':{'seat_sleeve':{**sleeve, 'length_mm':300}}})
    round_taper = tubing_stock('round', [(0,28,28,.9,0), (150,33,33,.9,0),
        (260,37,37,.9,0), (600,31,31,.9,0)], stock_length=600, trim_start_mm=40, reverse=True)
    taper_changes = {'seat_length':450, 'seat_bend_offset':0, 'tube_overrides':{'seat_tube':round_taper},
        'seat_sleeve':{'length_mm':100,'setback_mm':25,'wall_mm':1,'radial_gap_mm':.15},
        'seat_sleeve_lower':{'length_mm':100,'setback_mm':25,'wall_mm':1,'radial_gap_mm':.15}}
    tapered_sleeve = rear_document('project.geometry', {'document':road, 'changes':taper_changes})
    documents['seat_sleeve_taper'] = tapered_sleeve
    add('seat-sleeve-tapered', 'frame.solve', {'document':tapered_sleeve})
    aero = tubing_stock('aero', [(0,36,52,1.4,0), (1000,38,56,1.2,0)], trim_start_mm=10, roll_deg=-20)
    aero_document = copy.deepcopy(road)
    aero_document['geometry']['tube_overrides'] = {'down_tube':aero}
    documents['aero_tubing'] = aero_document
    add('tubing-aero', 'frame.solve', {'document':aero_document})
    add('tubing-clear-last', 'project.geometry', {'document':aero_document, 'changes':{'tube_overrides':{}}})
    shallow_aero = tubing_stock('aero', [(0,36,36.1,1.4,0), (1000,36,36.1,1.4,0)])
    add('tubing-aero-chord', 'project.geometry', {'document':road, 'changes':{'tube_overrides':{'down_tube':shallow_aero}}})
    short = tubing_stock('round', [(0,30,30,1,0), (100,30,30,1,0)], stock_length=100)
    add('tubing-short-stock', 'project.geometry', {'document':road, 'changes':{'tube_overrides':{'top_tube':short}}})
    small_bend = {**tubes['seat_tube'], 'bends':[{'fraction':0.5, 'offset_mm':17, 'radius_mm':1}]}
    add('tubing-bend-radius', 'project.geometry', {'document':road, 'changes':{'tube_overrides':{'seat_tube':small_bend}}})
    # The radial maximum of this rounded rectangle falls between displayed vertices.
    rounded_bend = tubing_stock('rectangular', [(0,50,30,1,4), (1000,50,30,1,4)],
                                bends=[{'fraction':0.5, 'offset_mm':50, 'radius_mm':27.7}])
    add('tubing-exact-rounded-radius', 'project.geometry',
        {'document':road, 'changes':{'tube_overrides':{'seat_tube':rounded_bend}}})
    # Authored sections at the tube's nodes (#181): every preset with an extra
    # station, a shape change through a bend, material, and the refusals.
    def node(at, kind, width, height, wall, corner=0):
        return {'at':at, 'kind':kind, 'width_mm':width, 'height_mm':height, 'wall_mm':wall, 'corner_radius_mm':corner}
    authored = {
        'top_tube': {'source':'study', 'roll_deg':10, 'material':'titanium', 'centreline_stations':[
            node(0, 'round', 31.8, 31.8, .9), node(.25, 'rectangular', 32, 32, .8, 5),
            node(.5, 'oval', 36, 28, .7), node(.8, 'aero', 30, 44, .9), node(1, 'aero', 30, 44, 1)]},
        'down_tube': {'source':'study', 'material':'aluminium', 'centreline_stations':[
            node(0, 'round', 38, 38, 1.2), node(.5, 'oval', 40, 34, 1), node(1, 'aero', 32, 50, 1)],
            'bends':[{'fraction':.5, 'offset_mm':14, 'radius_mm':300}]},
    }
    authored_document = copy.deepcopy(road)
    authored_document['geometry']['tube_overrides'] = authored
    for op in ('frame.solve', 'frame.workshop', 'document.normalize'):
        add('authored-sections-' + op, op, {'document':authored_document})
    add('authored-sections-edit', 'project.geometry', {'document':road, 'changes':{'tube_overrides':authored}})
    for label, stations in [
            ('bore', [node(0, 'round', 32, 32, 1), node(.5, 'aero', 32, 48, 16), node(1, 'round', 32, 32, 1)]),
            ('abrupt', [node(0, 'round', 32, 32, 1), node(.49, 'rectangular', 40, 40, 1, 4),
                        node(.5, 'oval', 50, 30, 1), node(1, 'round', 32, 32, 1)]),
            ('nodes', [node(0, 'round', 32, 32, 1), node(.4, 'round', 32, 32, 1), node(1, 'round', 32, 32, 1)])]:
        add('authored-sections-refused-' + label, 'project.geometry', {'document':road, 'changes':{
            'tube_overrides':{'top_tube':{'source':'study', 'centreline_stations':stations}}}})
    add('cut', 'tube.cut', {'code': 'ZONL12670', 'length': 500, 'trim_start': 23, 'reverse': True})
    for label, code in [('reynolds', 'BX2110L'), ('dedacciai', 'MTO349T103'),
                        ('nominal-plain', 'nominal/28.6x0.9x650'),
                        ('nominal-butted', 'nominal/28.6x0.9/0.6/0.9x650')]:
        add(f'cut-{label}', 'tube.cut', {'code': code, 'length': 500, 'trim_start': 23, 'reverse': True})
        add(f'cut-{label}-short', 'tube.cut', {'code': code, 'length': 600, 'trim_start': 100})
    add('place', 'component.place', {'request': {'source': {'name': 'source', 'origin_mm': [3,7,11], 'x_axis':[0,1,0], 'z_axis':[1,0,0], 'basis':'proxy'}, 'target': {'name':'target', 'origin_mm':[70,-5,32], 'x_axis':[1,0,0], 'z_axis':[0,1,0], 'basis':'derived'}, 'facing':'opposed', 'roll_deg':47, 'offset_mm':23}})
    target = copy.deepcopy(road)
    target['geometry']['reach'] += 4
    target['geometry']['stack'] += 4
    controls = geometry_controls(load_project(target))
    for mode, fields in [('reach_stack', ('reach','stack')),
                         ('effective_top_tube_stack', ('effective_top_tube','stack')),
                         ('effective_top_tube_angle', ('effective_top_tube','top_tube_angle')),
                         ('front_center_head_length', ('front_center','head_length'))]:
        add('mode-'+mode, 'project.geometry', {'document':road, 'mode':mode,
                                                'values':{key:controls[key] for key in fields}})
    locked = copy.deepcopy(gravel); locked['constraints']['locked_fields'] = ['reach']
    add('lock-error', 'project.geometry', {'document':locked, 'changes': {'reach':locked['geometry']['reach']+4}})
    add('invalid-mode', 'project.geometry', {'document':road, 'mode':'unknown', 'values':{}})
    # BC-012: the same rear gap operation and rejection paths run in all engines.
    straight_gap = copy.deepcopy(gravel)
    straight_gap['geometry']['seat_bend_offset'] = 0
    documents['rear_gap_straight'] = straight_gap
    documents['rear_gap_curved'] = tubing_document
    gap_values = {'reach':gravel['geometry']['reach'], 'stack':gravel['geometry']['stack'], 'rear_wheel_gap':12}
    for label, document in [('straight', straight_gap), ('legacy', gravel), ('curved', tubing_document)]:
        add('rear-gap-' + label, 'project.geometry', {'document':document, 'mode':'reach_stack',
            'values':{**gap_values, 'reach':document['geometry']['reach'], 'stack':document['geometry']['stack']}})
    oval_gap = copy.deepcopy(straight_gap)
    oval_gap['geometry']['tube_overrides'] = {
        'seat_tube':tubing_stock('oval', [(0,30,46,1,0),(1000,44,36,1,0)], roll_deg=31,
            bends=[{'fraction':.3,'offset_mm':17,'radius_mm':45}])}
    aero_gap = copy.deepcopy(straight_gap)
    aero_gap['geometry']['tube_overrides'] = {
        'seat_tube':tubing_stock('aero', [(0,30,39,1,0),(1000,30,60,1,0)], roll_deg=60,
            bends=[{'fraction':.4,'offset_mm':17,'radius_mm':48}])}
    add('rear-gap-oval-coupled', 'project.geometry', {'document':oval_gap,'mode':'reach_stack',
        'values':{**gap_values,'bb_height':300}})
    add('rear-gap-aero-coupled', 'project.geometry', {'document':aero_gap,'mode':'reach_stack',
        'values':{**gap_values,'bb_height':300}})
    add('rear-gap-overlap', 'project.geometry', {'document':straight_gap, 'mode':'reach_stack', 'values':{**gap_values, 'rear_wheel_gap':-1}})
    for label, extra in [('unreachable', {'rear_wheel_gap':-10000}),
                         ('boolean', {'rear_wheel_gap':True}), ('overconstrained', {'chainstay':430})]:
        add('rear-gap-' + label, 'project.geometry', {'document':straight_gap, 'mode':'reach_stack', 'values':{**gap_values, **extra}})
    gap_locked = copy.deepcopy(straight_gap)
    gap_locked['constraints']['locked_fields'] = ['chainstay']
    add('rear-gap-locked', 'project.geometry', {'document':gap_locked, 'mode':'reach_stack', 'values':gap_values})
    add('rear-gap-mounted', 'project.geometry', {'document':assembly, 'mode':'reach_stack', 'values':gap_values,
        'wheel_changes':{'rear':{'tire_height_mm':60}}})
    native_rear_cases = {'rear-gap-coupled-height': True, 'rear-gap-coupled-pedal': True,
                        'rear-gap-coupled-unreachable': False, 'rear-gap-oval-coupled': True,
                        'rear-gap-aero-coupled': True, 'rear-gap-fixed-persistent': True,
                        'rear-gap-fixed-locked': False, 'rear-axle-seat-direct': True,
                        'rear-axle-seat-horizontal': True, 'rear-axle-seat-saddle-height': True, 'rear-axle-seat-saddle-xy': True}
    add('rear-gap-coupled-height', 'project.geometry', {'document':straight_gap, 'mode':'reach_stack',
        'values':{**gap_values, 'bb_height':300}, 'changes':{'rear_tire_height':53}})
    add('rear-gap-coupled-pedal', 'project.geometry', {'document':driven, 'mode':'reach_stack',
        'values':{**gap_values, 'pedal_axle_height':110}, 'wheel_changes':{'rear':{'tire_height_mm':60}}})
    add('rear-gap-coupled-unreachable', 'project.geometry', {'document':straight_gap, 'mode':'reach_stack',
        'values':{**gap_values, 'bb_height':900}})
    fixed_gap = copy.deepcopy(assembly)
    fixed_gap['frame']['constraints'].update(rear_mode='rear_wheel_gap',bb_mode='bb_drop')
    mounted_edit = {'wheel_changes':{'rear':{'tire_height_mm':54}}, 'changes':{'bb_drop':80}}
    add('rear-gap-fixed-persistent','project.geometry',{'document':fixed_gap,**mounted_edit})
    locked_fixed_gap = copy.deepcopy(fixed_gap)
    locked_fixed_gap['frame']['constraints']['locked_fields'] = ['chainstay']
    add('rear-gap-fixed-locked','project.geometry',{'document':locked_fixed_gap,**mounted_edit})
    axle_base = {key:straight_gap['geometry'][key] for key in ('reach','stack')}
    for label, controls in [('direct',{'chainstay':435,'rear_axle_to_seat_tube':365}),
                            ('horizontal',{'rear_horizontal':410,'rear_axle_to_seat_tube':390})]:
        add('rear-axle-seat-'+label,'project.geometry',{'document':straight_gap,'mode':'reach_stack',
            'values':{**axle_base,**controls}})
    axle_height_geometry = seat_height['frame']['geometry']
    add('rear-axle-seat-saddle-height','project.geometry',{'document':seat_height,'mode':'reach_stack',
        'values':{'reach':axle_height_geometry['reach'],'stack':axle_height_geometry['stack'],
                  'chainstay':axle_height_geometry['chainstay'],'rear_axle_to_seat_tube':365}})
    axle_xy_preview = preview(load_project(seated),'side')
    sx,_,sz = axle_xy_preview['seating']['datums']['extended_saddle_reference']
    axle_xy_values = {key:axle_xy_preview['controls'][key] for key in ('reach','stack','chainstay','rear_axle_to_seat_tube')}
    axle_xy_values['rear_axle_to_seat_tube'] -= 8
    add('rear-axle-seat-saddle-xy','project.geometry',{'document':seated,'mode':'reach_stack',
        'values':axle_xy_values,'seating_changes':{'position_control':{'mode':'saddle_xy','x_mm':sx,'z_mm':sz}}})
    catalog_preset = {'catalog_version': 1, 'id': 'test-stem', 'brand': 'Test',
                      'model': 'Stem', 'variant': '95 mm',
                      'parameters': {'stem_length_mm': 95.0}}
    add('catalog-component-stem-apply', 'component.catalog_apply', {
        'document': documents['assembly_flat'], 'slot': 'stem', 'snapshot': catalog_preset,
    })
    incompatible = {**catalog_preset, 'parameters': {'stem_bar_clamp_diameter_mm': 31.7}}
    add('catalog-component-stem-clamp-rejected', 'component.catalog_apply', {
        'document': documents['assembly_flat'], 'slot': 'stem', 'snapshot': incompatible,
    })
    catalog_drive = json.loads((ROOT / 'examples/gravel-drivetrain.json').read_text())
    add('catalog-component-derailleur-apply', 'component.catalog_apply', {
        'document': catalog_drive, 'slot': 'rear_derailleur', 'snapshot': {'id': 'shimano-rd-r9250'},
    })
    for name, binding in [
        ('pinion', {'internal_drive': {'id': 'pinion-p1.18', 'gear_index': 17},
                    'frame_fit': {'gearbox_mount': 'pinion_classic', 'gearbox_clearance_verified': True,
                                  'drive_line': 'chain', 'gearbox_stock_sprocket': True}}),
        ('alfine', {'internal_drive': {'id': 'shimano-sg-s7001-11', 'gear_index': 8},
                    'frame_fit': {'rear_axle': 'thru_bolt', 'rear_dropout': 'closed_thru'}}),
        ('enviolo', {'internal_drive': {'id': 'enviolo-utility-148-2026'}}),
        ('derailleur', {'front_derailleur_id': 'shimano-fd-r9250', 'front_derailleur_mount': 'braze_on',
                        'rear_derailleur_id': 'sram-rd-gx-e-b1', 'rear_derailleur_mount': 'hanger'}),
    ]:
        bound = copy.deepcopy(catalog_drive)
        bound['drivetrain']['catalog'] = binding
        add(f'drivetrain-catalog-{name}', 'assembly.solve', {'document': bound})
    binary = binary_path()
    data = ''.join(json.dumps(case['request'], allow_nan=False)+'\n' for case in requests)
    result = subprocess.run([str(binary), '--catalog', str(CATALOG)], input=data, capture_output=True, text=True, check=True)
    native = [json.loads(line) for line in result.stdout.splitlines()]
    if len(native) != len(requests): raise RuntimeError('Native engine returned an unexpected number of responses')
    for case, response in zip(requests, native):
        if case['label'] == 'frame-solve-seatless-rear-rejected':
            # The legacy Python solver predates the native seatless guard.
            errors = response.get('errors', [])
            if response['ok'] or not errors or (
                errors[0]['code'], errors[0]['path']
            ) != ('validation_error', '/payload/document/geometry/topology/omit_seat_tube'):
                raise RuntimeError('Seatless rear unexpectedly escaped the native solve guard')
        elif case['label'].startswith('special-'):
            label=case['label']
            refused=any(part in label for part in ('refuse','no-reference','locked','assembly','unknown-variant','malformed'))
            if response['ok']==refused:raise RuntimeError('Unexpected special-frame result: '+label+' '+str(response))
        elif case['label'].startswith('longtail-edit-'):
            if response['ok'] != (case['label'] == 'longtail-edit-valid'):
                raise RuntimeError('Unexpected longtail edit result: ' + case['label'])
        elif case['request']['operation'] == 'import.bikegeocalc':
            if response['ok'] != (case['label'] != 'bikegeocalc-no-state'):
                raise RuntimeError('Unexpected bikegeocalc import result: ' + str(response))
        elif case['request']['operation'] == 'project.use_variant':
            if response['ok'] != (case['label'] != 'use-variant-invalid'):
                raise RuntimeError('Unexpected use variant result: ' + case['label'])
        elif case['request']['operation'] == 'component.catalog_apply':
            if response['ok'] != (case['label'] in ('catalog-component-stem-apply', 'catalog-component-derailleur-apply')):
                raise RuntimeError('Unexpected component catalog result: ' + case['label'])
        elif case['label'] in native_rear_cases:
            if response['ok'] != native_rear_cases[case['label']]:
                raise RuntimeError('Unexpected native rear gap result: ' + case['label'])
        elif case['request']['operation'] not in ('frame.connectivity', 'frame.connectivity_geometry', 'project.connectivity', 'frame.miter', 'frame.miter_cnc', 'frame.workshop', 'project.bakfiets', 'project.tandem', 'project.longtail', 'project.longtail.apply', 'project.power_unit', 'project.uci', 'project.fit', 'project.fit.apply', 'project.rider', 'assembly.rider', 'project.fork_travel', 'project.fork_steering_envelope', 'project.frame_bag_template'):
            case['python'] = execute(case['request'])
        case['native'] = response
    legacy_cases = {case['label']:case['native'] for case in requests if case['label'].startswith('legacy-road-')}
    if not all(response['ok'] for response in legacy_cases.values()):
        raise RuntimeError('A legacy-road workflow failed in the native engine')
    if legacy_cases['legacy-road-edit']['result']['document']['geometry']['reach'] != 390:
        raise RuntimeError('The legacy edit did not retain the requested reach')
    if not legacy_cases['legacy-road-miter-pdf']['result']['template_export']['content_base64']:
        raise RuntimeError('The legacy miter PDF is empty')
    by_label = {case['label']:case['native'] for case in requests}
    bent = by_label['bent_seat']['result']
    fit = bent['seat_fit_datum']
    if fit['basis'] != 'seat_parameters' or fit['origin_mm'] != bent['points']['seat_top']:
        raise RuntimeError('The seat fit datum is missing or misplaced')
    upper = [a-b for a,b in zip(bent['seat_path'][-1], bent['seat_path'][-2])]
    length = sum(x*x for x in upper)**.5
    if any(abs(a-b/length)>1e-9 for a,b in zip(fit['axis'],upper)):
        raise RuntimeError('The seat fit datum does not follow the upper tangent')
    detached = by_label['assembly_independent_fit']['result']['seating']
    if detached['metrics']['available_insertion'] != 'unavailable' or detached['metrics']['nominal_seat_bore_mm'] is not None or detached['metrics']['total_length_mm'] is not None or any(p['id'].startswith('seatpost_') for p in detached['primitives']):
        raise RuntimeError('Independent seat fit must not claim a mounted seatpost')
    mass = by_label['independent-fit-mass']['result']['mass_properties']
    if any(row['id'] == 'seatpost' for row in mass['inventory']) or not any(row['id'] == 'seatpost' for row in mass['orphan_components']):
        raise RuntimeError('Independent seat fit must retain unmounted seatpost mass as an orphan')
    lateral = by_label['tubing-straight-round-lateral-wall']['result']['tubing']['down_tube']['minimum_lateral_wall_mm']
    if abs(lateral - .7 / (1 + .02**2)**.5) > 1e-9:
        raise RuntimeError('The global lateral wall differs from the independent cone distance')
    oval = by_label['tubing-straight-oval-lateral-wall-bound']['result']['tubing']['down_tube']
    if (oval['minimum_lateral_wall_mm'] is not None
            or abs(oval['minimum_lateral_wall_bound_mm'] - (35.15 / 35.2) / (1 + .09**2)**.5) > 1e-9):
        raise RuntimeError('The straight oval bound differs from the stock witness')
    curved = by_label['tubing-single-fillet-lateral-wall']['result']['tubing']['top_tube']
    if (curved['minimum_lateral_wall_mm'] != curved['minimum_section_wall_exact_mm']
            or abs(curved['minimum_lateral_wall_mm'] - .7889515769) > 1e-9):
        raise RuntimeError('The single-fillet oval distance differs from the independent section minimum')
    s_bend = by_label['tubing-s-bend-lateral-wall']['result']['tubing']['top_tube']
    if (s_bend['continuous_envelope']['status'] != 'separated'
            or abs(s_bend['minimum_lateral_wall_mm'] - .7889515769) > 1e-9):
        raise RuntimeError('The planar S-bend distance differs from the independent section minimum')
    variable_bend = by_label['tubing-variable-bend-wall-bound']['result']['tubing']['top_tube']
    if (variable_bend['minimum_lateral_wall_mm'] is not None
            or not 0 < variable_bend['minimum_lateral_wall_bound_mm'] < variable_bend['minimum_section_wall_bound_mm']):
        raise RuntimeError('The variable S-bend must retain a distinct conservative lateral wall bound')
    for label, tube_name in [('tubing-solve', 'down_tube'), ('tubing-aero-lateral-wall-bound', 'top_tube')]:
        profile = by_label[label]['result']['tubing'][tube_name]
        if (profile['minimum_lateral_wall_mm'] is not None
                or not 0 < profile['minimum_lateral_wall_bound_mm'] < profile['minimum_section_wall_bound_mm']):
            raise RuntimeError('The non-elliptic profile must retain a distinct conservative wall bound')
    for label in ('tubing-lost-knot-forward', 'tubing-lost-knot-reverse'):
        profile = by_label[label]['result']['tubing']['top_tube']
        if (profile['minimum_lateral_wall_mm'] is not None or profile['minimum_section_wall_exact_mm'] is not None
                or not 0 < profile['minimum_lateral_wall_bound_mm'] < 1e-12
                or not 0 < profile['minimum_section_wall_bound_mm'] <= .25):
            raise RuntimeError('Rounded cut stations cannot establish an exact lateral wall distance')
    if (not by_label['no-down-edit']['ok'] or not by_label['no-down-restore']['ok']
            or not by_label['no-down-workshop']['ok'] or by_label['no-down-miter-rejected']['ok']):
        raise RuntimeError('No-downtube edit, restore, workshop or miter rejection failed')
    if any(row['id'] == 'down_tube' for row in by_label['no-down-workshop']['result']['cutlist']['members']):
        raise RuntimeError('No-downtube workshop contains removed material')
    connectivity_statuses = {
        'standard': 'nominal_connected',
        'isolated': 'nominal_disconnected',
        'reconnected': 'nominal_connected',
        'axle-datum': 'nominal_disconnected',
        'explicit-rear': 'nominal_disconnected',
        'open-branched': 'nominal_connected',
        'nominal-joint-loop': 'nominal_connected',
    }
    for label, expected in connectivity_statuses.items():
        result = by_label['connectivity-' + label]
        if not result['ok'] or result['result']['status'] != expected:
            raise RuntimeError('Connectivity witness failed: ' + label)
    rear_host_links = by_label['connectivity-rear-chain-host']['result']['connections']
    joint_loop = by_label['nominal-joint-loop-solve']
    if not joint_loop['ok'] or joint_loop['result']['extra_tubes'][0]['end'] != [300,80,250]:
        raise RuntimeError('Nominal joint loop did not preserve its 3D endpoint')
    loop_links = by_label['connectivity-nominal-joint-loop']['result']['connections']
    if not any({link['a'], link['b']} == {'extra_tube_ab','extra_tube_bc'} for link in loop_links):
        raise RuntimeError('The shared nominal joint is absent from the graph')
    before = by_label['relative-joint-loop-solve']['result']
    after = by_label['relative-joint-loop-moved']['result']
    if abs((after['extra_tubes'][0]['start'][0] - before['extra_tubes'][0]['start'][0]) - 35) > 1e-6:
        raise RuntimeError('The datum-relative joint did not follow the head datum')
    relative = by_label['relative-joint-loop-connectivity']['result']
    if not any(row.get('host') == 'joint:a' and row.get('joint_reference') == 'head_top' for row in relative['anchors']):
        raise RuntimeError('The nominal joint reference is missing from the graph')
    if not any({link['a'], link['b']} == {'extra_tube_rinforzo-carro', 'rear_chain_left'}
               for link in rear_host_links):
        raise RuntimeError('The declared rear-chain host is missing from the nominal graph')
    mixte_links = by_label['connectivity-mixte-rear-stays']['result']['connections']
    hosted_links = by_label['hosted-mixte-connectivity']['result']['connections']
    if not any({link['a'],link['b']} == {'extra_tube_cross-left','rear_chain_left'}
               and link['basis'] == 'declared_hosted_joint:joint:mixte-left' for link in hosted_links):
        raise RuntimeError('The hosted joint is missing its modeled host connection')
    for side in ('left', 'drive'):
        expected_link = {f'extra_tube_longherone-{side}', f'rear_chain_{side}'}
        if not any({link['a'], link['b']} == expected_link for link in mixte_links):
            raise RuntimeError('The mixte is missing its declared rear host on the ' + side + ' side')
    dropout_graph = by_label['declared-dropout-mixte-connectivity']['result']
    plate_links = [{edge['a'], edge['b']} for edge in dropout_graph['connections']
                   if edge['basis'] == 'declared_dropout_endpoint']
    if plate_links != [{'rear_chain_left','rear_dropout_left'}, {'rear_seat_left','rear_dropout_left'}]:
        raise RuntimeError('Declared stay ends must connect only to the corresponding dropout')
    if by_label['rear-chain-host-missing']['ok'] or not by_label['rear-chain-host-bent']['ok']:
        raise RuntimeError('Rear-chain host must reject missing geometry and follow declared bends')
    if by_label['cargo-generated-bag-area-open-frame-rejected']['ok']:
        raise RuntimeError('Removing the down tube accepted an automatic frame bag')
    for label in ('library-suspension-preserve', 'library-suspension-extract', 'library-suspension-replace-binding'):
        if not by_label[label]['ok']:
            raise RuntimeError('Suspension preset witness failed: ' + label)
    if by_label['library-suspension-incompatible']['ok']:
        raise RuntimeError('Suspension preset accepted excessive installed compression')
    for suffix in ('solve', 'edit', 'miter-pdf'):
        normalized = by_label['legacy-normalized-' + suffix]
        if not normalized['ok'] or normalized['result'] != legacy_cases['legacy-road-' + suffix]['result']:
            raise RuntimeError('Legacy and normalized workflow results differ: ' + suffix)
    for prefix in ('bcad', 'csv'):
        for suffix in ('frame', 'normalize', 'edit', 'miter-pdf'):
            if not by_label[prefix + '-' + suffix]['ok']:
                raise RuntimeError('Imported project workflow failed: ' + prefix + '-' + suffix)
        edited = by_label[prefix + '-edit']['result']['document']
        if (edited['geometry']['reach'] != 400 or
            edited['evidence']['seat_angle'] != documents[prefix + '_import']['evidence']['seat_angle']):
            raise RuntimeError('Imported project edit lost its target or seat-angle provenance: ' + prefix)
    miter_labels = {
        'german': 'Oberrohr',
        'spanish': 'Tubo superior → tubo de dirección',
        'french': 'Tube supérieur → douille de direction',
        'portuguese': 'Tubo superior → tubo de direção',
    }
    miter_prefixes = tuple(f'miter-{name}-' for name in (*miter_labels, 'english'))
    miter_exports = {case['label']: case['native'] for case in requests
                     if case['label'].startswith(miter_prefixes)}
    for name, label in miter_labels.items():
        svg = miter_exports[f'miter-{name}-svg']
        if not svg['ok'] or label not in svg['result']['template_svg']:
            raise RuntimeError(f'{name} miter template did not contain the expected label')
        for format in ('pdf', 'dxf'):
            response = miter_exports[f'miter-{name}-{format}']
            if not response['ok'] or not response['result'].get('template_export'):
                raise RuntimeError(f'{name} miter export unavailable: {format}')

    canonical_miter = miter_exports['miter-english-dxf']['result']
    geometry = {key:value for key,value in canonical_miter.items()
                if key not in ('template_svg', 'template_export')}
    for name in ('spanish', 'french', 'portuguese'):
        for format in ('svg', 'pdf', 'dxf'):
            result = miter_exports[f'miter-{name}-{format}']['result']
            assert {key:value for key,value in result.items()
                    if key not in ('template_svg', 'template_export')} == geometry, (name, format)
        dxf_export = miter_exports[f'miter-{name}-dxf']['result']['template_export']
        assert dxf_export == canonical_miter['template_export'], f'{name} canonical miter DXF changed'
        pdf_export = miter_exports[f'miter-{name}-pdf']['result']['template_export']
        caption = miter_labels[name].replace('→', '/').encode('cp1252').hex().upper().encode('ascii')
        pdf_bytes = base64.b64decode(pdf_export['content_base64'])
        assert b'<' + caption + b'> Tj' in pdf_bytes, f'{name} miter PDF caption missing'
    rider_results = {case['label']:case['native'] for case in requests
                     if case['request']['operation'] in ('project.rider', 'assembly.rider')}
    for label, expected in [('rider-missing', True), ('rider-pose', True), ('rider-variable-pitch', True),
                            ('rider-invalid-phase', False), ('rider-save', True), ('rider-playback', True)]:
        if rider_results[label]['ok'] != expected:
            raise RuntimeError('Unexpected native rider result: ' + label)
    fit_results = {case['label']:case['native'] for case in requests
                   if case['request']['operation'] in ('project.fit', 'project.fit.apply')}
    for label, expected in [('fit-reference-report', True), ('fit-apply-saddle-height', True),
                            ('fit-custom-estimate', True), ('fit-no-measurements', False),
                            ('fit-rider-partial', True), ('fit-rider-report', True),
                            ('fit-rider-apply', True), ('fit-rider-missing', False)]:
        if fit_results[label]['ok'] != expected:
            raise RuntimeError('Unexpected native fit result: ' + label)
    by_label = {case['label']:case['python'] for case in requests if 'python' in case}
    if any(by_label[label]['ok'] for label in ('saddle-target-impossible','saddle-target-conflict','saddle-target-angle-lock')):
        raise RuntimeError('Invalid saddle target was accepted')
    for label in ('straight', 'legacy', 'curved', 'overlap', 'mounted'):
        if not by_label['rear-gap-' + label]['ok']:
            raise RuntimeError('A supported rear gap fixture failed: ' + label)
    for label in ('unreachable', 'boolean', 'overconstrained', 'locked'):
        if by_label['rear-gap-' + label]['ok']:
            raise RuntimeError('An unsupported rear gap request was accepted: ' + label)
    for label, status in [('library-inspect','matching'), ('library-inspect-modified','modified'),
                          ('library-inspect-unsupported','unsupported_generator')]:
        if by_label[label]['result']['bindings'][0]['status'] != status:
            raise RuntimeError('Unexpected bound component state: ' + label)
    if any(by_label[label]['ok'] for label in ('library-duplicate','library-evidence-missing','library-wrong-slot')):
        raise RuntimeError('The library accepted an invalid preset, collection, or destination')
    if not by_label['library-measured-wheel']['ok'] or by_label['library-wheel-inconsistent-measurement']['ok']:
        raise RuntimeError('Measured wheel provenance was not verified')
    for family in ('cassette', 'crankset'):
        mismatch = by_label['library-incompatible-pitch-' + family]
        if mismatch['ok'] or 'chain pitch differs' not in mismatch['errors'][0]['message']:
            raise RuntimeError('The library accepted a different chain pitch on an existing drivetrain')
    wrong_family_evidence = by_label['library-extract-wrong-family-evidence']['result']['preset']['evidence']
    if wrong_family_evidence['/parameters/chain_pitch_mm']['basis'] != 'assumed':
        raise RuntimeError('Extraction must ignore evidence from a different family')
    reordered_evidence = by_label['library-extract-reordered-evidence']['result']['preset']['evidence']
    shortened_evidence = by_label['library-extract-shortened-evidence']['result']['preset']['evidence']
    if (reordered_evidence['/parameters/cassette/0/thickness_mm']['basis'] != 'assumed'
            or reordered_evidence['/parameters/cassette/2/thickness_mm'] != measured_part
            or shortened_evidence['/parameters/cassette/2/thickness_mm']['basis'] != 'assumed'):
        raise RuntimeError('Extraction must tie evidence to the unchanged object at the same array position')
    measured_evidence = by_label['library-extract-current-measurement']['result']['preset']['evidence']
    if any(measured_evidence['/parameters/' + field]['basis'] != 'measured' or
           measured_evidence['/parameters/' + field]['reference'] != current_measurement
           for field in ('tire_bsd_mm', 'tire_height_mm', 'tire_width_mm')):
        raise RuntimeError('Extraction must use the current tire measurement reference')
    if (by_label['mixed-wheels-unknown-axle'].get('result',{}).get('front_hub_fit') != 'matched_old_only'
            or by_label['mixed-wheels-matched-axle'].get('result',{}).get('front_hub_fit') != 'matched_old_and_axle'
            or by_label['mixed-wheels-mismatch-axle']['ok']):
        raise RuntimeError('Mixed-wheel fork-axle witnesses did not produce the expected states')
    sag = by_label['suspension-sag']['result']
    axis = sag['geometry']['steering_axis']
    axle = sag['geometry']['points']['front_axle']
    crown = sag['geometry']['points']['fork_crown']
    offset = suspension['frame']['geometry']['fork_offset']
    if (abs(sum((c - a) * u for a, c, u in zip(axle, crown, axis)) -
            (math.sqrt(510**2 - offset**2) - 25)) > 1e-7
            or sag['front_end']['suspension']['compression_percent'] != 25
            or abs(sag['ground']['contacts_xz_mm']['front'][1]) > 1e-7
            or by_label['suspension-over-travel']['ok'] or by_label['suspension-short-at-bottom-out']['ok']):
        raise RuntimeError('Suspension axial compression, ground contact or validation witness failed')
    for label, compression in [('extension', 0), ('bottom-out', 100)]:
        edited_suspension = by_label['suspension-' + label]['result']['document']
        if (edited_suspension['frame'] != load_project(suspension).model_dump(mode='json')['frame']
                or edited_suspension['front_end']['suspension']['compression_mm'] != compression):
            raise RuntimeError('Suspension endpoint edits must preserve the extended frame')
    if 'suspension' in by_label['suspension-rigid']['result']['document']['front_end']:
        raise RuntimeError('Returning to a rigid fork must remove the suspension object')
    travel_results = {case['label']:case['native'] for case in requests
                      if case['request']['operation'] == 'project.fork_travel'}
    sweep = travel_results['fork-travel-full']['result']
    if (sweep['samples'][sweep['configured_sample_index']]['front_axle_mm'] != axle
            or sweep['samples'][-1]['compression_mm'] != 100
            or travel_results['fork-travel-rigid']['ok'] or travel_results['fork-travel-invalid-step']['ok']):
        raise RuntimeError('Full fork travel did not include the saved pose or reject invalid input')
    edited = by_label['mixed-wheels-measurement-invalidated'].get('result',{}).get('document',{})
    tire = edited.get('wheels',{}).get('rear',{})
    if tire.get('tire_basis') != 'assumed' or tire.get('measurement_reference') is not None:
        raise RuntimeError('A dimension edit must invalidate measured tire provenance')
    metrics = by_label['drivetrain-single-coplanar']['result']['drivetrain']['metrics']
    if abs(metrics['selected']['rollout_mm'] - 4511.327050554943) > 1e-6 or metrics['selected']['ratio'] != 2:
        raise RuntimeError('Single drivetrain independent 40/20, radius359 witness failed')
    if metrics['ideal_loop_length_mm'] is None or by_label['drivetrain-invalid-index']['ok'] or by_label['drivetrain-invalid-teeth']['ok']:
        raise RuntimeError('Drivetrain validity or coplanarity witnesses failed')
    report=by_label['mass-complete']['result']['mass_properties']
    group=report['groups']['combined']
    if len(report['inventory']) != 14 or group['mass_g'] != 14000 or group['center_of_mass_mm'] != [10,20,30]:
        raise RuntimeError('Mass inventory arithmetic witness failed')
    no_spacers_report = by_label['mass-no-spacers']['result']['mass_properties']
    if (len(no_spacers_report['inventory']) != 13 or
            no_spacers_report['groups']['bike']['mass_g'] != 13000 or
            [row['id'] for row in no_spacers_report['orphan_components']] != ['spacers']):
        raise RuntimeError('Zero spacer stack incorrectly counted as a missing physical component')
    if by_label['mass-stale']['result']['mass_properties']['groups']['combined']['mass_g'] is not None or by_label['mass-proxy-rejected']['ok']:
        raise RuntimeError('Stale or proxy mass incorrectly treated as valid')
    rear = by_label['rear-assembly']['result']['geometry']['rear_triangle']
    if (rear['dropouts']['old_mm'] != 142 or rear['dropouts']['reference_spacing_mm'] != 135 or
            len([segment for segment in rear['stays']['chain_drive']['segments'] if segment['kind'] == 'arc']) != 1):
        raise RuntimeError('Separate OLD, reference spacing and stay bend witness failed')
    carrier_base = by_label['rear-assembly-carrier-base']['result']
    moved_axle = by_label['rear-assembly-axle-moved']['result']
    base_dropouts = carrier_base['geometry']['rear_triangle']['dropouts']
    moved_dropouts = moved_axle['geometry']['rear_triangle']['dropouts']
    if (abs(base_dropouts['carrier_origin_mm'][0] - rear['dropouts']['carrier_origin_mm'][0] - 4) > 1e-7 or
            abs(base_dropouts['carrier_origin_mm'][0] - moved_dropouts['carrier_origin_mm'][0]) > 1e-7 or
            abs(base_dropouts['rear_axle_mm'][0] - moved_dropouts['rear_axle_mm'][0] - 5) > 1e-7 or
            abs(carrier_base['wheels']['rear']['center_mm'][0] - moved_axle['wheels']['rear']['center_mm'][0] - 5) > 1e-7 or
            abs(carrier_base['drivetrain']['datums']['cog_centers'][0][0] - moved_axle['drivetrain']['datums']['cog_centers'][0][0] - 5) > 1e-7):
        raise RuntimeError('Slider carrier, axle, wheel and cassette motion witness failed')
    if any(by_label[label]['ok'] for label in ('rear-slider-chainstay-locked', 'rear-slider-outside-travel')):
        raise RuntimeError('Rear slider bypassed a lock or exceeded its travel')
    for label, message in (
        ('rear-hub-seat-axle-diameter', 'Hub seat diameter must exceed axle diameter'),
        ('rear-stay-in-hub-seat-recess', 'chain_left: Stay endpoint falls within the declared hub seat recess'),
    ):
        result = by_label[label]
        if result['ok'] or message not in result['errors'][0]['message']:
            raise RuntimeError('Rear hub seat validity witness failed: ' + label)
    tubing = by_label['tubing-solve']['result']['tubing']
    if (tubing['top_tube']['stations'][0]['stock_s_mm'] != 980 or
            len([s for s in tubing['seat_tube']['path']['segments'] if s['kind'] == 'arc']) != 2 or
            by_label['tubing-aero-chord']['ok'] or by_label['tubing-short-stock']['ok'] or by_label['tubing-bend-radius']['ok']):
        raise RuntimeError('Reversed material, multi-bend, or rejection witness failed')
    cleared = by_label['tubing-clear-last']
    if not cleared['ok'] or 'tube_overrides' in cleared['result']['document']['geometry']:
        raise RuntimeError('Clearing the last override must restore the legacy document representation')
    radius = by_label['tubing-exact-rounded-radius']
    if radius['ok'] or 'radius' not in radius['errors'][0]['message'].lower():
        raise RuntimeError('A rounded section must reject a bend radius below its exact radial maximum')
    from bikecraft.native_runtime import preview as native_preview
    previews = []
    for name, document in documents.items():
        model = load_project(document)
        views = ['side', 'top', 'cockpit']
        if name in ('assembly_brakes', 'assembly_drivetrain', 'assembly_rim_brakes'):
            views.append('seat_plan')
        for view in views:
            if view == 'cockpit' and not name.startswith('assembly_'): continue
            # The Python reference checks the sleeve in frame.solve. Its older rear-gap
            # solver does not support a tapered seat tube in the full preview.
            # The mixte's two lateral tubes use the production SVG projection.
            native = name in ('seat_sleeve_taper', 'mixte_study')
            production = native_preview(document, view)
            expected = production if native else preview(model, view)
            reference_engine = 'rust-native' if native else 'python-reference + rust-native metadata'
            if not native:
                # These features use the native placement and projection. Keep the
                # independent Python comparison for the rest of the preview.
                native_projection = False
                cables = production.get('cables') or {}
                if cables.get('guides') or cables.get('routes'):
                    expected['cables'] = cables
                    native_projection = True
                accessories = production.get('accessories') or {}
                if accessories.get('mounts'):
                    expected['accessories'] = accessories
                    native_projection = True
                drive_loop = (production.get('drivetrain') or {}).get('drive_loop')
                if drive_loop:
                    expected['drivetrain']['drive_loop'] = drive_loop
                    native_projection = True
                if native_projection:
                    expected['svg'] = production['svg']
                    reference_engine = 'python-reference + rust-native feature projection'
                else:
                    # Check the native SVG and the frozen Python projection, whose
                    # renderer does not include tube centerlines.
                    expected['native_svg'] = production['svg']
                for key in ('drawing_nodes', 'editable_parts', 'tube_details', 'tube_editor', 'project_review',
                            'gussets', 'seat_slot', 'venting'):
                    expected[key] = production[key]
                # Per-side stay state and brake gaps (#136/#137) are presenter metadata too.
                for key in ('stay_sides', 'stay_brake_clearance'):
                    if key in production:
                        expected[key] = production[key]
                if view == 'top':
                    for key in ('chain_bends_matched', 'chain_out_of_plane'):
                        expected[key] = production[key]
                if view == 'seat_plan':
                    for key in ('seat_bends_matched','seat_out_of_plane','seat_brake_clearance'):
                        expected[key] = production[key]
            previews.append({'label':name+'-'+view, 'document':document, 'view':view,
                             'reference':expected, 'reference_engine':reference_engine})
    for view in ('side', 'top', 'seat_plan'):
        previews.append({'label':'step-through-twin-'+view, 'document':step_bridge, 'view':view,
                         'reference':native_preview(step_bridge, view), 'reference_engine':'rust-native'})
    for view in ('side', 'seat_plan'):
        previews.append({'label':'gravel-lowered-'+view, 'document':dropped, 'view':view,
                         'reference':native_preview(dropped,view),'reference_engine':'rust-native'})
    fitted = json.loads((ROOT / 'examples/braced-diamond-study.json').read_text())
    fitted['topology']['extra_tubes'][0]['material'] = 'steel'
    for view in ('side', 'top'):
        previews.append({'label':'drawing-fitted-tube-'+view,'document':fitted,'view':view,
                         'reference':native_preview(fitted,view),'reference_engine':'rust-native'})
    for view in ('side', 'top', 'seat_plan'):
        previews.append({'label':'asymmetric-pair-axis-'+view, 'document':asymmetric_pair_axis, 'view':view,
                         'reference':native_preview(asymmetric_pair_axis, view), 'reference_engine':'rust-native'})
        previews.append({'label':'oval-stays-'+view, 'document':oval_stays, 'view':view,
                         'reference':native_preview(oval_stays, view), 'reference_engine':'rust-native'})
        previews.append({'label':'deformed-stays-'+view, 'document':deformed_stays, 'view':view,
                         'reference':native_preview(deformed_stays, view), 'reference_engine':'rust-native'})
    for label,document in special_documents.items():
        previews.append({'label':label+'-side','document':document,'view':'side',
                         'reference':native_preview(document,'side'),'reference_engine':'rust-native'})
    # SVG annotations share the production renderer. Independent geometric
    # witnesses live in test_drawing_annotations.py.
    for label, document in [('oval',oval_gap),('aero',aero_gap)]:
        previews.append({'label':f'rear-gap-{label}-side','document':document,'view':'side',
                         'reference':native_preview(document,'side'), 'reference_engine':'rust-native'})
    annotated = by_label['drawing-annotations']['result']['document']
    review_document = copy.deepcopy(documents['assembly_flat'])
    review_document['fenders'] = {'rear':{'fixed_inner_radius_mm':320}}
    review_document['rack'] = {'deck_height_mm':315}
    review_document['accessories'] = [{'id':'cage','count':1,'equipment':'cage'}]
    review_document['cargo'] = {'frame_bag':{'offset_z_mm':-24}}
    previews.append({'label':'project-review-side','document':review_document,'view':'side',
                     'reference':native_preview(review_document,'side'), 'reference_engine':'rust-native'})
    previews.append({'label':'dimension-layout-side','document':layout_document,'view':'side',
                     'reference':native_preview(layout_document,'side'), 'reference_engine':'rust-native'})
    previews.append({'label':'annotated-side','document':annotated,'view':'side',
                     'reference':native_preview(annotated,'side'), 'reference_engine':'rust-native'})
    painted = by_label['appearance-assembly']['result']['document']
    for view in ('side', 'top'):
        previews.append({'label':'painted-'+view,'document':painted,'view':view,
                         'reference':native_preview(painted,view), 'reference_engine':'rust-native'})
    for view in ('side', 'top'):
        previews.append({'label':'rider-profile-estimated-'+view,'document':est_bike,'view':view,
                         'reference':native_preview(est_bike,view), 'reference_engine':'rust-native'})
    sheets = []
    for label, document, view, settings in [
        ('annotated-side-inches', annotated, 'side', {'paper':'a4','scale':10,'units':'in'}),
        ('mounted-cockpit', assembly, 'cockpit', {'paper':'letter','orientation':'portrait','grid':True}),
        ('english-cockpit', assembly, 'cockpit', {'language':'en'}),
        ('german-cockpit', assembly, 'cockpit', {'language':'de'}),
        ('spanish-cockpit', assembly, 'cockpit', {'language':'es'}),
        ('french-cockpit', assembly, 'cockpit', {'language':'fr'}),
        ('portuguese-cockpit', assembly, 'cockpit', {'language':'pt'}),
        ('painted-side', painted, 'side', {}),
        ('monospaced-english', annotated, 'side', {'font':'mono','language':'en','scale':10}),
        ('fixed-scale-overflow', road, 'side', {'scale':1}),
        ('sheet-template', assembly, 'top', {'template_version':1,'kind':'sheet','data':{
            'paper':'a3','orientation':'portrait','scale':10,'units':'in','title':'',
            'subtitle':'Officina A&B','grid':True,'font':'mono','language':'en',
        }}),
    ]:
        payload = {'document':document,'view':view,'settings':settings}
        sheets.append({'label':label,'payload':payload,'native':native_execute({
            'contract_version':1,'operation':'studio.sheet','payload':payload,
        })})
    for label, selection in [('component-sheet-stem', ['stem']),
                             ('component-sheet-groups', ['group:wheels', 'group:front']),
                             ('component-sheet-empty-selection', [])]:
        payload = {'document':assembly, 'view':'side', 'settings':{'scale':12,'units':'in'}, 'components':selection}
        native = native_execute({'contract_version':1,'operation':'studio.sheet','payload':payload})
        assert native['ok'] == bool(selection), native
        sheets.append({'label':label,'payload':payload,'native':native})
    payload = {'document':painted, 'view':'top', 'centerlines':True}
    with_axes = native_execute({'contract_version':1,'operation':'studio.sheet','payload':payload})
    assert with_axes['ok'] and 'data-tube-centerline' in with_axes['result']['svg']
    sheets.append({'label':'centerlines-sheet', 'payload':payload, 'native':with_axes})
    german_sheet = next(case['native'] for case in sheets if case['label'] == 'german-cockpit')
    if not german_sheet['ok'] or 'Technische Zeichnung' not in german_sheet['result']['svg']:
        raise RuntimeError('German sheet did not contain the expected label')
    english_sheet = next(case['native'] for case in sheets if case['label'] == 'english-cockpit')
    assert english_sheet['ok'], english_sheet
    for name, language, captions in [
        ('spanish', 'es', ('Dibujo técnico', '50 mm en la hoja', 'Alcance de potencia')),
        ('french', 'fr', ('Plan technique', '50 mm sur la feuille', 'Avancée potence')),
        ('portuguese', 'pt', ('Desenho técnico', '50 mm na folha', 'Alcance do avanço')),
    ]:
        sheet = next(case['native'] for case in sheets if case['label'] == f'{name}-cockpit')
        assert sheet['ok'], sheet
        for caption in captions:
            assert caption in sheet['result']['svg'], caption
        assert sheet['result']['sheet'] == {**english_sheet['result']['sheet'], 'language':language}
    pdf_cases = [case for case in sheets if case['label'] not in {'fixed-scale-overflow', 'component-sheet-empty-selection'}]
    pdf_pages = [case['payload'] for case in pdf_cases]
    pdf_result = native_execute({'contract_version':1,'operation':'studio.pdf','payload':{'pages':pdf_pages}})
    assert pdf_result['ok'], pdf_result
    pdf = {
        'sheets':[{'svg':case['native']['result']['svg'],'page_mm':case['native']['result']['sheet']['page_mm']}
                  for case in pdf_cases],
        'base64':pdf_result['result']['content_base64'],
    }
    batch_pages = [
        {**next(case['payload'] for case in sheets if case['label'] == sheet), 'label': label}
        for sheet, label in [('annotated-side-inches', 'Strada'), ('mounted-cockpit', 'Cockpit')]
    ]
    standalone_pages = [{key:value for key,value in page.items() if key != 'label'} for page in batch_pages]
    standalone_pdf = native_execute({'contract_version':1,'operation':'studio.pdf',
                                     'payload':{'pages':standalone_pages}})
    assert standalone_pdf['ok'], standalone_pdf
    pdf['standalone'] = {
        'labels':['annotated-side-inches','mounted-cockpit'],
        'pages':standalone_pages,
        'page_mm':[page['page_mm'] for page in standalone_pdf['result']['pages']],
        'base64':standalone_pdf['result']['content_base64'],
    }
    batches = []
    for format in ('svg', 'pdf'):
        native = native_execute({'contract_version':1,'operation':'studio.batch',
                                 'payload':{'pages':batch_pages,'format':format}})
        assert native['ok'], native
        manifest = native['result']['manifest']
        assert len(manifest['files']) == len(batch_pages)
        batches.append({'format':format,'pages':batch_pages,'base64':native['result']['content_base64']})
    empty_batch = native_execute({'contract_version':1,'operation':'studio.batch',
                                  'payload':{'pages':[],'format':'svg'}})
    assert not empty_batch['ok'] and empty_batch['errors'][0]['path'] == '/payload/pages'
    dxf = []
    for document, view, options in [(annotated, 'side', {}), (assembly, 'top', {}),
                                    (assembly, 'cockpit', {'language':'en'}),
                                    (assembly, 'cockpit', {'language':'de'}),
                                    (assembly, 'cockpit', {'language':'es'}),
                                    (assembly, 'cockpit', {'language':'fr'}),
                                    (assembly, 'cockpit', {'language':'pt'})]:
        payload = {'document':document,'view':view,**options}
        native = native_execute({'contract_version':1,'operation':'studio.dxf','payload':payload})
        assert native['ok'], native
        dxf.append({'payload':payload,'native':native['result']})
    localized_dxfs = {case['payload']['language']: case['native']['dxf']
                      for case in dxf if 'language' in case['payload']}
    if len(set(localized_dxfs.values())) != len(localized_dxfs):
        raise RuntimeError('Localized cockpit DXFs should contain distinct labels')
    # Drawing DXF stores captions as outline polylines on LABELS. All other
    # entities, layers, units and the revision comment should remain identical.
    label_polylines = re.compile(r'^0\nLWPOLYLINE\n100\nAcDbEntity\n8\nLABELS\n.*?(?=^0\n(?:LWPOLYLINE|ENDSEC)\n)',
                                 re.MULTILINE | re.DOTALL)
    english_linework = label_polylines.sub('', localized_dxfs['en'])
    for language in ('es', 'fr', 'pt'):
        assert label_polylines.sub('', localized_dxfs[language]) == english_linework, (
            f'{language} drawing DXF changed geometry or metadata')
    images = []
    for label, document, format, width in [
        ('annotated-side-png', annotated, 'png', 640), ('annotated-side-jpg', annotated, 'jpg', 320),
        ('annotated-side-bmp', annotated, 'bmp', 260), ('painted-side-png', painted, 'png', 640),
    ]:
        payload = {'document': document, 'view': 'side', 'format': format, 'width_px': width}
        native = native_execute({'contract_version':1,'operation':'studio.raster','payload':payload})
        assert native['ok'], native
        images.append({
            'label':label,
            'drawing':{'document':document,'view':payload['view']},
            'svg':native_preview(document,'side')['svg'],
            'settings':{'format':format,'size':{'kind':'width','width_px':width}},
            'dimensions_px':[native['result']['width_px'],native['result']['height_px']],
            'content_type':native['result']['content_type'],
            'base64':native['result']['content_base64'],
        })
    mono = next(case for case in sheets if case['label'] == 'monospaced-english')
    raster_payload = {**mono['payload'], 'format':'png', 'dpi':72}
    raster = native_execute({'contract_version':1,'operation':'studio.raster','payload':raster_payload})
    assert raster['ok'], raster
    images.append({
        'label':'monospaced-english-sheet-png',
        'drawing':mono['payload'],
        'svg':mono['native']['result']['svg'],
        'dimensions_px':[raster['result']['width_px'],raster['result']['height_px']],
        'content_type':raster['result']['content_type'],
        'settings':{'format':'png','size':{'kind':'paper','dpi':72,'page_mm':mono['native']['result']['sheet']['page_mm']}},
        'base64':raster['result']['content_base64'],
    })
    construction = {
        'documents':[road, gravel, assembly],
        'fields':['bb_drop_mm', 'reach_mm', 'wheelbase_frame_mm', 'wheelbase_ground_mm', 'head_angle_ground_deg'],
    }
    construction = {'payload':construction, 'native':native_execute({
        'contract_version':1,'operation':'studio.construction','payload':construction,
    }), 'catalog':native_execute({
        'contract_version':1,'operation':'studio.construction_fields','payload':{},
    })['result']}
    assert construction['native']['ok'], construction['native']
    comparison_current = copy.deepcopy(gravel)
    measured_reach = {'basis':'measured', 'reference':'Workshop comparison fixture', 'note':''}
    comparison_current.setdefault('evidence', {})['reach'] = measured_reach
    comparison = {'current':comparison_current,'reference':road,'anchor':'rear_axle'}
    comparison = {'payload':comparison,'native':native_execute({
        'contract_version':1,'operation':'studio.compare','payload':comparison,
    })}
    calibration = {'image_size_px':[1200,800],'source_points_px':[[250,180],[695,284]],
                   'target_points_mm':[[-100,550],[280,380]]}
    calibration = {'payload':calibration,'native':native_execute({
        'contract_version':1,'operation':'studio.calibrate_photo','payload':calibration,
    })}
    assert comparison['native']['ok'], comparison['native']
    assert calibration['native']['ok'], calibration['native']
    assert any(row['field'] == 'reach' and row['after'] == measured_reach
               for row in comparison['native']['result']['evidence_changes'])
    morph = {'from':road,'to':gravel,'frame_count':3,'alignment':'rear_wheel'}
    gif_settings = {'width_px':240,'delay_ms':110,'repeat':True,'boomerang':True}
    gif_result = native_execute({'contract_version':1,'operation':'studio.morph_gif',
                                 'payload':{'morph':morph,'gif':gif_settings}})
    morph_result = native_execute({'contract_version':1,'operation':'studio.morph','payload':morph})
    assert gif_result['ok'] and morph_result['ok']
    animation = {'payload':morph,'settings':gif_settings,'native':morph_result,
                 'base64':gif_result['result']['content_base64']}
    steering_payload = {'document':gravel,'from_deg':-25,'to_deg':25,'frame_count':3,'analysis':'front'}
    steering_settings = {'width_px':240,'delay_ms':120,'repeat':False,'boomerang':False}
    steering_gif = native_execute({'contract_version':1,'operation':'studio.steering_gif',
                                   'payload':{'steering':steering_payload,'gif':steering_settings}})
    steering_sequence = native_execute({'contract_version':1,'operation':'studio.steering_animation','payload':steering_payload})
    assert steering_gif['ok'] and steering_sequence['ok']
    steering_animation = {'payload':steering_payload,'settings':steering_settings,'native':steering_sequence,
                          'base64':steering_gif['result']['content_base64']}
    rider_payload = {'document':rider_bike,'configuration':rider_config,'phase_deg':17.3,'frame_count':7}
    rider_settings = {'width_px':240,'delay_ms':140,'repeat':True}
    rider_gif = native_execute({'contract_version':1,'operation':'studio.rider_gif',
                               'payload':{'rider':rider_payload,'gif':rider_settings}})
    rider_sequence = native_execute({'contract_version':1,'operation':'studio.rider_animation','payload':rider_payload})
    assert rider_gif['ok'] and rider_sequence['ok']
    rider_animation = {'payload':rider_payload,'settings':rider_settings,'native':rider_sequence,
                       'base64':rider_gif['result']['content_base64']}
    print(json.dumps({'cases': requests, 'entry_errors': entry_errors, 'previews':previews, 'sheets':sheets, 'pdf':pdf, 'batches':batches, 'images':images, 'dxf':dxf, 'construction':construction, 'comparison':comparison, 'calibration':calibration, 'animation':animation, 'steering_animation':steering_animation, 'rider_animation':rider_animation, 'resources':core_resources(json.loads(CATALOG.read_text()))}, allow_nan=False))

if __name__ == '__main__': main()
