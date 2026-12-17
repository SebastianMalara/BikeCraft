"""Asset checks validate declarations and bytes, never vendor geometry or rights."""
from copy import deepcopy
import hashlib
import math
import os
import shutil

import pytest

from bikecraft.asset_verification import verify_asset_bytes
from bikecraft.catalog import catalog_manifest, load_catalog
from bikecraft.catalog_schema import AssetProvenance, Catalog


STEP = (b"ISO-10303-21;HEADER;FILE_SCHEMA(('AP242'));ENDSEC;DATA;"
        b"#1=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));"
        b"#2=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#1))"
        b"REPRESENTATION_CONTEXT('',''));ENDSEC;END-ISO-10303-21;")


def metadata(data=STEP):
    return {'sha256': hashlib.sha256(data).hexdigest(), 'unit': 'mm', 'license_id': 'CC0-1.0',
            'rights_source_id': 'fixture', 'attribution': 'BikeCraft generic test fixture',
            'datum': {'origin_mm': [0, 0, 0], 'x_axis': [1, 0, 0],
                      'y_axis': [0, 1, 0], 'z_axis': [0, 0, 1]}}


def test_legacy_catalog_is_not_promoted_or_mutated():
    before = load_catalog()
    parsed = Catalog.model_validate(before)
    declared = {component.id:component.geometry_quality for component in parsed.components
                if component.drivetrain is None and component.geometry_quality is not None}
    sliders = [row for row in parsed.components if any(s.startswith('slider-') for s in row.source_ids)]
    assert len(sliders) == 31
    for slider in sliders:
        assert declared.pop(slider.id) == ('dimensioned' if slider.dimensions_mm else 'metadata')
    # Studio presets from #134 declare their own quality; only four are metadata.
    presets = {component.id for component in parsed.components
               if any(source.startswith('component-134-') for source in component.source_ids)}
    preset_metadata = {'sram-apex-hydraulic-caliper', 'sram-xg-1251', 'shimano-br-rx820', 'shimano-cs-hg710-12'}
    assert len(presets) == 34 and preset_metadata <= presets
    assert {key: declared.pop(key) for key in presets} == {
        key: 'metadata' if key in preset_metadata else 'dimensioned' for key in presets}
    assert declared == {'openframe-dl0009-v02':'exact_asset', 'tektro-rl726':'metadata', 'paul-duplex-lever':'dimensioned',
                        'seido-mgv410':'dimensioned', 'paragon-dr0079':'dimensioned',
                        'paragon-bb2040':'dimensioned', 'paragon-bb2042':'dimensioned',
                        'bfs-jbypm3019':'dimensioned',
                        'cane-creek-hellbender-70-baa1187r':'dimensioned',
                        'shimano-fc-rx820-2':'dimensioned', 'sram-force-1-wide-fc-frc-1w-d2':'dimensioned', 'sram-red-fc-red-e1':'dimensioned',
                        'hope-pro5-front-100-cl-sp':'dimensioned', 'hope-pro5-front-110-cl-sp':'dimensioned', 'hope-pro5-rear-135-cl-sp':'dimensioned', 'growtac-equal-flat-140-no-adapter-2022':'dimensioned', 'growtac-equal-flat-rear-160-adapter-2022':'dimensioned', 'ritchey-comp-beacon-460':'metadata', 'shimano-br-r8100':'dimensioned', 'shimano-br-r9200':'dimensioned',
                        **{f'shimano-rt-{model}-{diameter}':'dimensioned'
                           for model in ('6b750','cl750') for diameter in (200,220)},
                        'sram-paceline-x-160-cl':'dimensioned'}
    assert load_catalog() == before


def test_seido_fork_dimensions_reference_the_published_manual():
    catalog = Catalog.model_validate(load_catalog())
    fork = next(component for component in catalog.components if component.id == 'seido-mgv410')
    manual = next(source for source in catalog.sources if source.id == 'seido-mgv410-manual')
    assert manual.url.endswith('#page=14')
    assert manual.sha256 is not None
    assert fork.geometry_quality == 'dimensioned'
    assert fork.asset is None
    assert fork.dimensions_mm == {
        'axle_to_crown': 410, 'offset': 53, 'steerer_upper': 28.6, 'crown_race_seat': 40,
        'uncut_steerer': 300, 'crown_width': 57, 'hub_spacing': 100, 'axle_diameter': 12,
    }
    assert all(manual.id in fork.field_sources[f'dimensions_mm.{key}'] for key in fork.dimensions_mm)
    assert manual.id in fork.field_sources['mass_g']


def test_paragon_dropout_keeps_direct_and_adapted_rotor_dimensions_separate():
    catalog = Catalog.model_validate(load_catalog())
    dropout = next(component for component in catalog.components if component.id == 'paragon-dr0079')
    source = next(source for source in catalog.sources if source.id == 'firsthand-paragon-dr0079')
    assert dropout.sku == 'DR0079'
    assert dropout.geometry_quality == 'dimensioned'
    assert dropout.asset is None
    assert dropout.dimensions_mm == {
        'body_od': 44.45, 'flange_width': 29.972, 'caliper_mount_thickness': 10,
        'direct_rotor_diameter': 140, 'adapted_rotor_diameter': 160,
    }
    assert all(dropout.field_sources[f'dimensions_mm.{key}'] == [source.id] for key in dropout.dimensions_mm)
    assert 'separate adapter' in dropout.compatibility_conditions[0]


def test_bfs_yoke_records_fit_limits_and_bend_tolerance():
    catalog = Catalog.model_validate(load_catalog())
    yoke = next(component for component in catalog.components if component.id == 'bfs-jbypm3019')
    assert yoke.geometry_quality == 'dimensioned' and yoke.asset is None
    assert yoke.dimensions_mm == {
        'plate_thickness': 4.7625, 'bridge_thickness': 3.175, 'stay_od': 19, 'stay_wall': 0.9,
        'reference_bb_width': 73, 'reference_bb_od': 38, 'chainline_min': 52, 'q_factor_min': 162,
    }
    assert yoke.angles_deg == {'plate_bend': 30, 'plate_bend_tolerance': 0.5}
    assert set(yoke.field_sources['compatibility_conditions']) == {'bfs-jbypm3019'}


def test_quality_evidence_and_field_sources():
    data = load_catalog()
    item = next(row for row in data['components'] if row['id'] == 'nordest-albarda3-m')
    item['geometry_quality'] = 'dimensioned'
    with pytest.raises(ValueError): Catalog.model_validate(data)
    item['field_sources'] = {f'dimensions_mm.{key}': [item['source_ids'][0]] for key in item['dimensions_mm']}
    item['field_sources'].update({f'angles_deg.{key}': [item['source_ids'][0]] for key in item['angles_deg']})
    parsed = next(row for row in Catalog.model_validate(data).components if row.id == item['id'])
    assert parsed.geometry_quality == 'dimensioned'
    item['field_sources'][next(iter(item['field_sources']))] = ['unknown-source']
    with pytest.raises(ValueError): Catalog.model_validate(data)


def test_declared_asset_integrity_and_limits():
    result = verify_asset_bytes(STEP, metadata())
    assert result['sha256'] == hashlib.sha256(STEP).hexdigest()
    assert result['unit'] == 'mm' and result['geometry_verified'] is False and result['rights_verified'] is False
    with pytest.raises(ValueError, match='SHA-256'): verify_asset_bytes(STEP + b'x', metadata())
    with pytest.raises(ValueError): verify_asset_bytes(STEP, {**metadata(), 'unit': 'unknown'})
    with pytest.raises(ValueError): verify_asset_bytes(STEP, {**metadata(), 'license_id': '  '})
    assert verify_asset_bytes(STEP, {**metadata(), 'license_id': 'GPL-3.0-only'})['rights_verified'] is False
    invalid = metadata(); invalid['datum']['x_axis'] = [2, 0, 0]
    with pytest.raises(ValueError): AssetProvenance.model_validate(invalid)
    invalid = metadata(); invalid['datum']['z_axis'] = [0, 0, -1]
    with pytest.raises(ValueError): AssetProvenance.model_validate(invalid)


@pytest.mark.parametrize('data', [
    STEP.replace(b'.MILLI.', b'$'),
    STEP.replace(b'#1))', b'#42))'),
    STEP.replace(b"#1=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));", b"/* LENGTH_UNIT() SI_UNIT(.MILLI.,.METRE.) */"),
    STEP.replace(b'#2=', b'#3=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT($,.METRE.));#2='),
    STEP.replace(b'#2=', b'#1=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT($,.METRE.));#2='),
])
def test_unknown_or_ambiguous_step_units_rejected(data):
    with pytest.raises(ValueError): verify_asset_bytes(data, metadata(data))


def test_step_parametric_coordinates_do_not_set_the_model_unit():
    context = (b"#3=(GEOMETRIC_REPRESENTATION_CONTEXT(2)PARAMETRIC_REPRESENTATION_CONTEXT()"
               b"REPRESENTATION_CONTEXT('2D SPACE',''));"
               b"#4=DEFINITIONAL_REPRESENTATION('',(#5),#3);"
               b"#5=CARTESIAN_POINT('',(0.,0.));")
    data = STEP.replace(b'ENDSEC;END-ISO', context + b'ENDSEC;END-ISO')
    assert verify_asset_bytes(data, metadata(data))['unit'] == 'mm'
    for invalid in (
        data.replace(b'GEOMETRIC_REPRESENTATION_CONTEXT(2)', b'GEOMETRIC_REPRESENTATION_CONTEXT(3)'),
        data.replace(b'DEFINITIONAL_REPRESENTATION', b'SHAPE_REPRESENTATION'),
        data.replace(b'GLOBAL_UNIT_ASSIGNED_CONTEXT((#1))', b''),
        data.replace(b'(#5),#3', b'(#3),#3'),
    ):
        with pytest.raises(ValueError, match='length unit'):
            verify_asset_bytes(invalid, metadata(invalid))


_DERIVED_DENSITY = (
    b'#3=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT($,.METRE.));'
    b'#4=(MASS_UNIT()NAMED_UNIT(*)SI_UNIT(.KILO.,.GRAM.));'
    b'#5=DERIVED_UNIT_ELEMENT(#3,-3.);'
    b'#6=DERIVED_UNIT_ELEMENT(#4,1.);'
    b'#7=DERIVED_UNIT((#5,#6));'
    b"#8=MEASURE_REPRESENTATION_ITEM('density measure',POSITIVE_RATIO_MEASURE(7850.),#7);"
)
_STEP_WITH_DENSITY = STEP.replace(b'#2=', _DERIVED_DENSITY + b'#2=')


def test_step_accepts_si_metre_used_only_in_derived_property_unit():
    result = verify_asset_bytes(_STEP_WITH_DENSITY, metadata(_STEP_WITH_DENSITY), standalone=True)
    assert result['unit'] == 'mm'
    assert result['sha256'] == hashlib.sha256(_STEP_WITH_DENSITY).hexdigest()


@pytest.mark.parametrize('data', [
    # Separate metre geometry and mixed geometry both invalidate the whole file.
    _STEP_WITH_DENSITY.replace(b'#2=', b"#9=(GEOMETRIC_REPRESENTATION_CONTEXT(3)"
                               b"GLOBAL_UNIT_ASSIGNED_CONTEXT((#3))REPRESENTATION_CONTEXT('',''));#2="),
    _STEP_WITH_DENSITY.replace(b'CONTEXT((#1))', b'CONTEXT((#1,#3))'),
    _STEP_WITH_DENSITY.replace(b'GLOBAL_UNIT_ASSIGNED_CONTEXT((#1))', b''),
    _STEP_WITH_DENSITY.replace(b'CONTEXT((#1))', b'CONTEXT((#1,#1))'),
    _STEP_WITH_DENSITY.replace(b'CONTEXT((#1))', b'CONTEXT((#1))GLOBAL_UNIT_ASSIGNED_CONTEXT((#1))'),
    _STEP_WITH_DENSITY.replace(b'CONTEXT((#1))', b'CONTEXT((#1 #1))'),
    _STEP_WITH_DENSITY.replace(b'.MILLI.,.METRE.', b'$,.METRE.'),
    _STEP_WITH_DENSITY.replace(b'#2=', b'#9=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));#2='),
    _STEP_WITH_DENSITY.replace(b'#2=', b'#9=OTHER(GLOBAL_UNIT_ASSIGNED_CONTEXT((#1)));#2='),
    _STEP_WITH_DENSITY.replace(b'(#5,#6)', b'(#6)'),
    _STEP_WITH_DENSITY.replace(b'#7);', b'#6);'),
    _STEP_WITH_DENSITY.replace(b'#2=', b'#9=MEASURE_WITH_UNIT(LENGTH_MEASURE(1.),#3);#2='),
    _STEP_WITH_DENSITY.replace(b'#2=', b'#9=MEASURE_WITH_UNIT(LENGTH_MEASURE(1.),#03);#2='),
])
def test_step_rejects_metre_used_outside_declared_derived_property_unit(data):
    with pytest.raises(ValueError, match='STEP length unit'):
        verify_asset_bytes(data, metadata(data), standalone=True)


def test_manifest_is_reproducible_and_detects_changes():
    data = load_catalog()
    manifest = catalog_manifest(data)
    assert manifest == catalog_manifest(deepcopy(data))
    assert manifest['source_hashes_verified'] is False
    data['components'][0]['name'] += ' changed'
    assert catalog_manifest(data)['catalog_sha256'] != manifest['catalog_sha256']


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_generic_step_generated_reopened_and_measured(tmp_path):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.asset_verification import verify_asset
    from bikecraft.solidcraft import decode_result
    path = tmp_path / 'generic-cylinder.step'
    server = StdioServerParameters(command=shutil.which('solidcraft-cli'),
                                   args=['mcp', '--headless', '--allow-path', str(tmp_path)])
    async with stdio_client(server) as (rx, tx):
        async with ClientSession(rx, tx) as session:
            await session.initialize()
            async def call(tool, args): return decode_result(await session.call_tool(tool, args))
            await call('new_design', {'name': 'Generic fixture; no vendor affiliation'})
            await call('execute', {'command': 'solid.cylinder', 'params': {'name': 'fixture', 'body_name': 'fixture',
                                                                           'radius': 5, 'height': 10, 'operation': 'new'}})
            await call('export', {'path': str(path)})
            raw = path.read_bytes()
            result = verify_asset(path, metadata(raw))
            assert result['geometry_verified'] is False and result['rights_verified'] is False
            await call('open', {'path': str(path)})
            measured = await call('measure', {})
            assert measured['body_count'] == 1 and measured['bodies'][0]['closed']
            assert measured['total']['volume_mm3'] == pytest.approx(math.pi * 5**2 * 10, rel=0.001)


def test_sqlite_export_uses_deterministic_snapshot_and_manifest(tmp_path):
    import json
    import sqlite3
    from bikecraft.catalog import export_sqlite
    a, b = tmp_path / 'a.sqlite', tmp_path / 'b.sqlite'
    first, second = export_sqlite(a), export_sqlite(b)
    assert first['manifest'] == second['manifest'] == catalog_manifest()
    assert a.read_bytes() == b.read_bytes()
    with sqlite3.connect(a) as db:
        stored = json.loads(db.execute("SELECT value FROM manifest WHERE key='catalog'").fetchone()[0])
    assert stored == first['manifest']


def test_source_byte_checks_require_recorded_digest_and_detect_changes():
    from bikecraft.catalog import verify_source_bytes
    data = load_catalog()
    source = data['sources'][0]
    source['sha256'] = hashlib.sha256(b'fixture').hexdigest()
    assert verify_source_bytes(source['id'], b'fixture', data)['verified']
    with pytest.raises(ValueError, match='SHA-256'): verify_source_bytes(source['id'], b'changed', data)
    with pytest.raises(ValueError, match='no recorded digest'): verify_source_bytes(data['sources'][1]['id'], b'fixture', data)


def test_step_lexing_ignores_comments_inside_strings_and_rejects_invalid_units():
    label = STEP.replace(b"REPRESENTATION_CONTEXT('','')", b"REPRESENTATION_CONTEXT('literal /* not comment */','')")
    assert verify_asset_bytes(label, metadata(label))['unit'] == 'mm'
    bad = STEP.replace(b'SI_UNIT(.MILLI.,.METRE.)', b'SI_UNIT(.MILLI.,.METRE.)SI_UNIT($,.METRE.)')
    with pytest.raises(ValueError): verify_asset_bytes(bad, metadata(bad))
    bad = STEP.replace(b'SI_UNIT(.MILLI.,.METRE.)', b'CONVERSION_BASED_UNIT()SI_UNIT(.MILLI.,.METRE.)')
    with pytest.raises(ValueError): verify_asset_bytes(bad, metadata(bad))
    bad = STEP.replace(b'((#1))', b'((#1,#999))')
    with pytest.raises(ValueError): verify_asset_bytes(bad, metadata(bad))
    for bad in (STEP + b"/*", STEP + b"'unterminated"):
        with pytest.raises(ValueError): verify_asset_bytes(bad, metadata(bad))


def test_quality_filter_is_explicit_and_legacy_is_not_promoted(monkeypatch):
    import bikecraft.catalog as catalog
    data = load_catalog()
    legacy = next(row for row in data['components'] if row['id'] == 'nordest-albarda3-m')
    legacy['geometry_quality'] = 'metadata'
    monkeypatch.setattr(catalog, 'load_catalog', lambda: data)
    metadata = catalog.search(geometry_quality='metadata')
    assert {item['id'] for item in metadata if 'drivetrain' not in item and item['kind'] != 'dropout'} == {
        legacy['id'], 'tektro-rl726', 'ritchey-comp-beacon-460',
        'sram-apex-hydraulic-caliper', 'sram-xg-1251', 'shimano-br-rx820', 'shimano-cs-hg710-12'}
    assert {item['id'] for item in metadata if 'drivetrain' in item} == {
        item['id'] for item in data['components']
        if 'drivetrain' in item and item.get('geometry_quality') == 'metadata'}
    assert [item['id'] for item in catalog.search(geometry_quality='exact_asset')] == ['openframe-dl0009-v02']


def test_exact_asset_metadata_requires_source_and_never_asserts_file_verified():
    data = load_catalog()
    component = next(row for row in data['components'] if row['id'] == 'nordest-albarda3-m')
    component['geometry_quality'] = 'exact_asset'
    with pytest.raises(ValueError): Catalog.model_validate(data)
    asset = metadata()
    asset['rights_source_id'] = component['source_ids'][0]
    component['asset'] = asset
    parsed = next(row for row in Catalog.model_validate(data).components if row.id == component['id'])
    assert parsed.geometry_quality == 'exact_asset'
    assert 'verified' not in parsed.asset.model_dump()
    component['asset']['rights_source_id'] = 'not-in-sources'
    with pytest.raises(ValueError): Catalog.model_validate(data)


def test_context_cannot_reference_a_nonunit_or_hide_unit_inside_string():
    bad = STEP.replace(b'#2=', b"#3=PRODUCT('fake','','',());#2=").replace(b'((#1))', b'((#1,#3))')
    with pytest.raises(ValueError): verify_asset_bytes(bad, metadata(bad))
    bad = STEP.replace(b'#1=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));',
                       b"#1=PRODUCT('LENGTH_UNIT() SI_UNIT(.MILLI.,.METRE.)','','',());")
    with pytest.raises(ValueError): verify_asset_bytes(bad, metadata(bad))


def test_asset_verification_rejects_oversized_content_and_non_step_header():
    from bikecraft.asset_verification import MAX_ASSET_BYTES
    too_large = b'x' * (MAX_ASSET_BYTES + 1)
    with pytest.raises(ValueError, match='16 MiB'):
        verify_asset_bytes(too_large, metadata(too_large))
    bad = STEP.replace(b'HEADER;', b'NO_HEADER;', 1)
    with pytest.raises(ValueError): verify_asset_bytes(bad, metadata(bad))
