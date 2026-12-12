"""Sourced selection, fit and catalog exports across the drivetrain entry points."""
import copy
import csv
import io
import json
from pathlib import Path
import sqlite3

import pytest

from bikecraft import native_runtime
from bikecraft.assembly import load_project
from bikecraft.catalog import catalog_manifest, load_catalog, search
from bikecraft.catalog_schema import Catalog
from bikecraft.drivetrain_catalog import export_evidence, UNOFFICIAL_VALUE_LABELS
from bikecraft._reference_assembly import resolve_assembly
from bikecraft.solidcraft import mass_bom_csv


@pytest.mark.parametrize(('kind', 'model'), [
    ('front_derailleur', 'FD-R9250'), ('rear_derailleur', 'RD-R9250'),
    ('front_derailleur', 'FD-RED-E-E1'), ('rear_derailleur', 'RD-GX-E-B1'),
    ('front_derailleur', 'FD26-13W'), ('rear_derailleur', 'RD25-EK13'),
    ('front_derailleur', 'FD03-IRE13WRL'), ('rear_derailleur', 'RD-APX-152-D1'),
    ('internal_drive', 'SG-8C45'), ('internal_drive', 'IG-ATM-CB-A1'),
    ('internal_drive', 'SG-4R31'), ('internal_drive', 'SG-C6061-8CD'),
])
def test_drivetrain_provenance_matches_both_sqlite_exports(kind, model):
    records = search(model, kind)
    record = next(row for row in records if row['model'] == model)
    sources = {source['id']: source for source in load_catalog()['sources']}
    for ref in record['field_sources']['drivetrain']:
        assert sources[ref]['url'].startswith('https://')
        assert sources[ref]['title'] and sources[ref]['page_numbering']
        source = sources[ref]
        assert (source.get('catalog_year') or 'year not stated' in source['page_numbering']
                or source.get('official') is False and source.get('reviewed_on'))
    for path in sorted(Path('data').glob('components-v0.*.sqlite')):
        with sqlite3.connect(path) as db:
            assert json.loads(db.execute('SELECT data FROM components WHERE id = ?', (record['id'],)).fetchone()[0]) == record
            assert json.loads(db.execute('SELECT value FROM manifest WHERE key = ?', ('catalog',)).fetchone()[0]) == catalog_manifest()


def test_manufacturer_fit_drawings_preserve_distinct_variants_and_datums():
    long_cage = search('campagnolo-veloce-10s-rear-derailleur-triple-long-2013', 'rear_derailleur')[0]
    medium_cage = search('campagnolo-veloce-10s-rear-derailleur-medium-2013', 'rear_derailleur')[0]
    assert long_cage['dimensions_mm']['pulley_axle_spacing'] == 89
    assert medium_cage['dimensions_mm']['pulley_axle_spacing'] == 72.5

    platform = search('campagnolo-rd03-ire13dhwrl', 'rear_derailleur')[0]
    assert platform['dimensions_mm']['hanger_to_first_sprocket_max'] == 13.8
    assert platform['dimensions_mm']['direct_mount_section_aa_sprocket_clearance_max'] == 20.8
    assert platform['field_sources']['dimensions_mm.direct_mount_section_aa_sprocket_clearance_max'] == ['camp-platform-13-2026-p7']

    red = search('sram-fd-red-e-e1', 'front_derailleur')[0]
    wide = search('sram-fd-frc-ew-d2', 'front_derailleur')[0]
    assert red['dimensions_mm']['braze_on_lower_mount_b_red_two_hole_56_43t'] == 154.5
    assert red['dimensions_mm']['chainline'] == 45
    assert wide['dimensions_mm']['chainline'] == 47.5
    assert wide['dimensions_mm']['clamp_adapter_height_e_43_30t'] == 121.5
    assert 'braze_on_lower_mount_b_red_two_hole_56_43t' not in wide['dimensions_mm']


def test_derailleur_selection_and_fit_round_trip():
    original = json.loads(Path('examples/gravel-drivetrain.json').read_text())
    payload = {'document': original, 'slot': 'rear_derailleur', 'snapshot': {'id': 'shimano-rd-r9250'}}
    result = native_runtime.run('component.catalog_apply', payload)
    drive = result['document']['drivetrain']
    assert drive['rear_derailleur']['guide_teeth'] == 11
    assert result['fit']['checks']['mount']['status'] == 'unknown'
    assert result['fit']['manufacturer_geometry_status'] == 'unknown'
    document = copy.deepcopy(result['document'])
    document['drivetrain']['catalog']['rear_derailleur_mount'] = 'full_mount_udh'
    solved = native_runtime.run('assembly.solve', {'document': document})['drivetrain']['catalog']
    assert solved['rear_derailleur']['checks']['mount']['status'] == 'incompatible'
    assert solved['rear_derailleur']['checks']['rear_speeds']['status'] == 'warning'
    reopened = load_project(json.loads(json.dumps(document)))
    assert reopened.drivetrain.catalog.rear_derailleur_id == 'shimano-rd-r9250'
    assert resolve_assembly(reopened)['drivetrain']['catalog'] == solved


@pytest.mark.parametrize(('smallest', 'status'), [(10, 'compatible'), (11, 'compatible'), (9, 'incompatible')])
def test_smallest_cog_is_a_minimum_in_python_and_rust(smallest, status):
    from types import SimpleNamespace
    from bikecraft.drivetrain_catalog import derailleur
    record = next(r for r in load_catalog()['components'] if r['id'] == 'shimano-rd-rx822-sgs')
    teeth = [smallest, 13, 15, 18, 21, 24, 28, 33, 39, 45, 51]
    rings = [SimpleNamespace(teeth=40, chainline_mm=45.)]
    cogs = [SimpleNamespace(teeth=t, chainline_mm=42.) for t in teeth]
    python = derailleur(record, None, None, rings, cogs)['checks']
    assert python['smallest_cog']['status'] == status
    assert python['smallest_cog']['component'] == {'min': 10, 'max': None}
    assert python['rear_speeds'] == {
        'status': 'warning', 'reason': 'check_cable_pull', 'required': 11, 'component': [12],
    }
    rust = native_runtime.run('drivetrain.picker', {
        'slot': 'rear_derailleur', 'candidates': [{'id': record['id']}],
        'selection': {'chainrings': [{'teeth': 40, 'chainline_mm': 45.}],
                      'cassette': [{'teeth': t, 'chainline_mm': 42.} for t in teeth]},
    })['problems'][0]
    assert rust.get('smallest_cog') == (None if status == 'compatible' else python['smallest_cog'])
    assert rust['rear_speeds'] == python['rear_speeds']


def test_saved_retired_cassette_keeps_the_project_gearing():
    cassette_id = 'sram-xg-1099-11-32'
    assert search(cassette_id, 'cassette') == []
    original = json.loads(Path('tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    document = native_runtime.run('assembly.drivetrain', {'document': original})['document']
    teeth = [11, 12, 14, 16, 18, 20, 22, 25, 28, 32]
    document['drivetrain']['cassette'] = [
        {'teeth': tooth, 'chainline_mm': 45 - index * 3.95, 'thickness_mm': 2}
        for index, tooth in enumerate(teeth)
    ]
    document['drivetrain']['catalog'] = {'cassette_id': cassette_id}
    reopened = load_project(json.loads(json.dumps(document)))
    assert reopened.drivetrain.catalog.cassette_id == cassette_id
    for drive in (native_runtime.run('assembly.solve', {'document': document})['drivetrain'],
                  resolve_assembly(reopened)['drivetrain']):
        assert drive['catalog']['cassette'] == {'id': cassette_id}
        assert [row['teeth'] for row in drive['parameters']['cassette']] == teeth


def single_drive(component_id, old=135, gear=None, fit=None):
    document = json.loads(Path('examples/gravel-drivetrain.json').read_text())
    document['frame']['geometry']['rear_old'] = old
    document['wheels']['rear']['hub_old_mm'] = old
    drive = document['drivetrain']
    drive['chainrings'] = [dict(teeth=40, chainline_mm=54, thickness_mm=3)]
    drive['cassette'] = [dict(teeth=20, chainline_mm=54, thickness_mm=2)]
    drive['selected_cog'] = drive['selected_chainring'] = 0
    drive['catalog'] = {'internal_drive': {'id': component_id}}
    if gear is not None:
        drive['catalog']['internal_drive']['gear_index'] = gear
    if fit is not None:
        drive['catalog']['frame_fit'] = fit
    return document


@pytest.mark.parametrize(('component_id', 'index', 'ratio', 'count'), [
    ('pinion-p1.18', 0, 1 / 1.82, 18),
    ('pinion-c1.9xr', 8, 1 / .32, 9),
    ('shimano-sg-s7001-11', 10, 2.153, 11),
    ('shimano-sg-c3001-7r', 0, .632, 7),
    ('shimano-sg-c7002-5cd', 4, 2.63, 5),
    ('rohloff-speedhub-135-cc-oem2', 13, 1.467, 14),
    ('kindernay-vii-142-integrated', 5, 1.623, 7),
    ('kindernay-xiv', 13, 1.478, 14),
    ('effigear-mimic-evo-9', 8, 4, 9),
    ('shimano-sg-8c45', 7, 1.615, 8),
    ('sturmey-archer-x-rf8w-120-mm-old', 7, 3.25, 8),
    ('sram-ig-atm-cb-a1', 1, 1.37, 2),
])
def test_internal_ratio_metrics_native_and_reference(component_id, index, ratio, count):
    document = single_drive(component_id, gear=index)
    native = native_runtime.run('assembly.solve', {'document': document})['drivetrain']
    reopened = load_project(json.loads(json.dumps(document)))
    reference = resolve_assembly(reopened)['drivetrain']
    assert reopened.drivetrain.catalog.internal_drive.id == component_id
    assert native['catalog'] == reference['catalog']
    for drive in (reference, native):
        selected = drive['metrics']['selected']
        assert len(drive['metrics']['combinations']) == count
        assert selected['internal_gear_index'] == index
        assert selected['internal_ratio'] == pytest.approx(ratio)
        assert selected['ratio'] == pytest.approx(2 * ratio)


def test_partial_pinion_values_expose_provenance_without_creating_selectable_gears():
    ci = search('pinion-c1.12i', 'internal_drive')[0]
    assert ci['drivetrain']['first_gear_ratio'] == 1.82
    assert ci['drivetrain']['last_gear_ratio'] == .30
    assert ci['drivetrain']['gear_step_percent'] == 17.7
    assert ci['drivetrain']['ratio_convention'] == 'input_over_output'
    assert ci['field_sources']['drivetrain.first_gear_ratio'] == ['pinion-classic-2024-p22']

    mgu = search('pinion-e1.9s', 'internal_drive')[0]
    assert mgu['drivetrain']['ratio_range_percent'] == 568
    assert mgu['dimensions_mm']['beltline'] == 58.2
    for row in (ci, mgu):
        document = single_drive(row['id'])
        drive = native_runtime.run('assembly.solve', {'document': document})['drivetrain']
        assert 'ratios' not in row['drivetrain']
        assert drive['catalog']['internal_drive']['gearing_status'] == 'unknown'
        assert drive['metrics']['combinations'] == []


@pytest.mark.parametrize(('component_id', 'index', 'ratio', 'status'), [
    ('shimano-sg-4r35', 3, 1.843, 'unofficial'),
    ('sram-automatix-disc', 1, 1.36, 'unofficial'),
    ('sram-automatix-roller', 1, 1.36, 'unofficial'),
    ('sram-automatix-without-brake', 1, 1.36, 'unofficial'),
    ('sram-ig-atm-cb-a1', 1, 1.37, 'published'),
    ('sturmey-archer-am', 2, 1.1555, 'unofficial'),
    ('sturmey-archer-aw', 2, 1.33, 'published'),
    ('shimano-sg-c6000-8cd', 7, 1.615, 'published'),
])
def test_official_precedence_and_unofficial_gear_annotations(component_id, index, ratio, status):
    document = single_drive(component_id, gear=index)
    drive = native_runtime.run('assembly.solve', {'document': document})['drivetrain']
    reference = resolve_assembly(load_project(document))['drivetrain']
    assert drive['catalog'] == reference['catalog']
    fit = drive['catalog']['internal_drive']
    evidence = fit['unofficial_values']['drivetrain.ratios']
    assert fit['gearing_status'] == status
    assert evidence['note_only'] == (status == 'published')
    citation = evidence['citations'][0]
    assert citation['source']['official'] is False
    assert citation['source']['publisher'] == 'SheldonBrown.com'
    assert citation['source']['reviewed_on'] and citation['printed']
    metrics = drive['metrics']['selected']
    assert metrics['internal_ratio'] == pytest.approx(ratio)
    assert metrics.get('internal_ratio_provenance') == ('third_party' if status == 'unofficial' else None)
    assert 'ratio_range_percent' not in search('sram-ig-atm-cb-a1', 'internal_drive')[0]['drivetrain']


def test_unofficial_fit_and_catalog_exports_keep_original_citations():
    document = single_drive('sram-automatix-without-brake-36h-130', old=130, gear=1)
    document['drivetrain']['catalog']['rear_derailleur_id'] = 'sram-rival-mechanical-unidentified'
    result = native_runtime.run('assembly.solve', {'document': document})
    catalog = result['drivetrain']['catalog']
    assert catalog['internal_drive']['checks']['rear_old'] == {
        'status': 'compatible', 'reason': 'matches_unofficial_requirement', 'provenance': 'third_party',
    }
    assert catalog['rear_derailleur']['unofficial_values']['dimensions_mm.pulley_axle_spacing']['note_only']
    for locale, notice in UNOFFICIAL_VALUE_LABELS.items():
        evidence = export_evidence(catalog, locale)
        rows = list(csv.DictReader(io.StringIO(mass_bom_csv(result['mass_properties'], evidence))))
        catalogs = {row['catalog_field']: row for row in rows if row['row_type'] == 'catalog'}
        assert {row['catalog_notice'] for row in catalogs.values()} == {notice}
        assert catalogs['dimensions_mm.old']['catalog_value'] == '130 old'
        assert catalogs['dimensions_mm.axle_length']['catalog_value'] == '178 axle'
        assert catalogs['dimensions_mm.pulley_axle_spacing']['status'] == 'reference_only'
        citations = json.loads(catalogs['dimensions_mm.pulley_axle_spacing']['catalog_citations_json'])
        assert citations[0]['printed'] == 'about 75 mm center to center'
        assert citations[0]['source']['publisher'] == 'Reddit / r/bicycling'


def test_pinion_press_figures_have_exact_precision_and_do_not_create_full_tables():
    for component_id, highest, step in [('pinion-e1.9', '0.32', 'about 24%'), ('pinion-e1.12', '0.30', 'about 17.7%')]:
        record = next(row for row in search(component_id, 'internal_drive') if row['id'] == component_id)
        assert record['drivetrain']['first_gear_ratio'] == 1.82
        assert 'ratios' not in record['drivetrain']
        evidence = record['unofficial_values']
        assert evidence['drivetrain.last_gear_ratio']['citations'][0]['printed'] == highest
        assert evidence['drivetrain.gear_step_percent']['citations'][0]['printed'] == step


def test_unofficial_catalog_evidence_requires_the_exact_active_value():
    data = load_catalog()
    record = next(row for row in data['components'] if row['id'] == 'shimano-sg-4r35')
    record['unofficial_values']['drivetrain.ratios']['value'] = [1, 1.2, 1.4, 1.8]
    with pytest.raises(ValueError, match='Unofficial value must match the active field'):
        Catalog.model_validate(data)


def test_matching_old_cannot_mask_incompatible_dropouts():
    fit = {'rear_axle': 'thru_bolt', 'rear_dropout': 'closed_thru', 'rear_torque_reaction': 'none'}
    document = single_drive('shimano-sg-s7001-11', fit=fit)
    selected = native_runtime.run('assembly.solve', {'document': document})['drivetrain']['catalog']['internal_drive']
    assert selected['status'] == 'incompatible'
    assert selected['checks']['rear_old']['status'] == 'compatible'
    for field in ('rear_axle', 'rear_dropout', 'rear_torque_reaction'):
        assert selected['checks'][field]['status'] == 'incompatible'
    assert selected['checks']['rear_axle_diameter']['status'] == 'unknown'


@pytest.mark.parametrize(('mount', 'verified', 'status'), [
    ('pinion_classic', True, 'compatible'),
    ('pinion_mgu', True, 'incompatible'),
    ('pinion_classic', None, 'unknown'),
])
def test_gearbox_mount_and_clearance_fit(mount, verified, status):
    fit = {'gearbox_mount': mount, 'gearbox_clearance_verified': verified,
           'drive_line': 'chain', 'gearbox_stock_sprocket': True}
    document = single_drive('pinion-p1.18', fit=fit)
    selected = native_runtime.run('assembly.solve', {'document': document})['drivetrain']['catalog']['internal_drive']
    assert selected['status'] == status
    assert selected['checks']['drive_line']['status'] == 'compatible'


def test_continuously_variable_uses_published_range_without_synthetic_gears():
    row = search('enviolo-utility-148', 'internal_drive')[0]
    document = single_drive(row['id'], old=148)
    drive = native_runtime.run('assembly.solve', {'document': document})['drivetrain']
    assert row['drivetrain']['ratio_range_percent'] == 400
    assert drive['catalog']['internal_drive']['gearing_status'] == 'unknown'
    assert drive['metrics']['selected'] is None
    assert drive['metrics']['combinations'] == []
    document['drivetrain']['catalog']['internal_drive']['gear_index'] = 0
    with pytest.raises(native_runtime.NativeCoreError, match='internal gear index is out of range'):
        native_runtime.run('assembly.solve', {'document': document})


@pytest.mark.asyncio
async def test_mcp_lists_and_binds_an_internal_drive():
    import os
    import sys
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=dict(os.environ))
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            response = await session.call_tool('catalog_search', {'query': 'SG-C7000-5D', 'kind': 'internal_drive'})
            assert not response.isError
            row = decode_result(response)['records'][0]
            assert row['drivetrain']['ratios'] == [1, 1.277, 1.622, 2.07, 2.63]
            document = single_drive(row['id'])
            binding = document['drivetrain'].pop('catalog')
            result = await session.call_tool('project_geometry', {
                'document': document, 'drivetrain_changes': {'catalog': binding},
            })
            assert not result.isError
            assert decode_result(result)['document']['drivetrain']['catalog'] == binding


@pytest.mark.parametrize(('largest', 'status'), [(36, 'compatible'), (37, 'warning'), (40, 'incompatible')])
def test_picker_and_saved_fit_agree_without_blocking(largest, status):
    original = json.loads(Path('tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    document = native_runtime.run('assembly.drivetrain', {'document': original})['document']
    document['drivetrain']['cassette'][-1]['teeth'] = largest
    selection = {
        slot: [{key: row[key] for key in ('teeth', 'chainline_mm')} for row in document['drivetrain'][slot]]
        for slot in ('chainrings', 'cassette')
    }
    candidate = {'id': 'shimano-rd-rx400'}
    result = native_runtime.run('drivetrain.picker', {
        'slot': 'rear_derailleur', 'selection': selection, 'candidates': [candidate],
    })
    applied = native_runtime.run('component.catalog_apply', {
        'document': document, 'slot': 'rear_derailleur', 'snapshot': candidate,
    })
    checks = applied['fit']['checks']
    assert checks['largest_cog']['status'] == status
    assert checks['largest_cog']['required'] == largest
    assert checks['largest_cog']['component'] == {'min': 32, 'max': 36}
    assert result['problems'][0].get('largest_cog') == (None if status == 'compatible' else checks['largest_cog'])
    reopened = load_project(json.loads(json.dumps(applied['document'])))
    assert resolve_assembly(reopened)['drivetrain']['catalog']['rear_derailleur']['checks'] == checks


def test_chain_family_check_survives_apply_and_reopen():
    source = json.loads(Path('tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    applied = native_runtime.run('assembly.drivetrain', {'document': source, 'changes': {
        'catalog': {'rear_derailleur_id': 'shimano-rd-rx400', 'chain_id': 'shimano-cn-lg500'},
    }})
    reopened = load_project(json.loads(json.dumps(applied['document'])))
    assert reopened.drivetrain.catalog.chain_id == 'shimano-cn-lg500'
    catalog = native_runtime.run('assembly.solve', applied)['drivetrain']['catalog']
    assert catalog['chain']['checks']['chain_speeds']['status'] == 'compatible'
    assert catalog['chain']['checks']['rear_derailleur_chain'] == {
        'required': ['HG-X 10-speed'], 'component': ['LINKGLIDE', 'HG 11-speed'],
        'status': 'incompatible', 'reason': 'differs_from_published_requirement',
    }
    assert resolve_assembly(reopened)['drivetrain']['catalog'] == catalog
