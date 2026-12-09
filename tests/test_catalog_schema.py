from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest
from bikecraft.catalog import load_catalog, search
from bikecraft.catalog_schema import Catalog, DimensionFilter
from bikecraft.server import catalog_validate, catalog_search
from bikecraft.solidcraft import decode_result


def legacy_frame(catalog):
    return next(row for row in catalog['components'] if row['id'] == 'nordest-albarda3-m')


@pytest.mark.parametrize('mutation', [
    lambda c: c['sources'].append(deepcopy(c['sources'][0])),
    lambda c: legacy_frame(c).update(id=c['tubes'][0]['code']),
    lambda c: c['tubes'][0].update(source_id='missing'),
    lambda c: legacy_frame(c).update(source_ids=['missing']),
    lambda c: legacy_frame(c)['conflicts'][0]['values'][0].update(source_id='seido-mgv410'),
    lambda c: legacy_frame(c).update(geometry_status='exact_asset'),
    lambda c: legacy_frame(c)['dimensions_mm'].update(reach=float('nan')),
    lambda c: c['units'].update(length='in'),
    lambda c: c.update(schema_version=True),
    lambda c: c.update(schema_version=1.0),
    lambda c: legacy_frame(c).update(unknown='typo'),
])
def test_bad_catalog_rejected(mutation):
    data=load_catalog()
    mutation(data)
    with pytest.raises(ValueError): Catalog.model_validate(data)


def test_catalog_validation_no_install():
    before = load_catalog()
    data = load_catalog()
    assert catalog_validate(data) == {
        'valid': True, **{key: len(before[key]) for key in ('components', 'tubes', 'sources')},
    }
    data['components'].clear()
    assert load_catalog() == before


def test_component_sources_name_the_document_and_location():
    catalog = load_catalog()
    sources = {source['id']: source for source in catalog['sources']}
    referenced_sources = {source_id for component in catalog['components'] for source_id in component['source_ids']}
    for source_id in referenced_sources:
        source = sources[source_id]
        assert source['url'].startswith('https://'), source_id
        assert source['title'].strip() and source['page_numbering'].strip(), source_id


def test_dimension_filter_units_missing_and_conjunction():
    exact=DimensionFilter(name='clamp_diameter',unit='mm',minimum=31.8,maximum=31.8)
    assert {r['id'] for r in search(dimensions=[exact])} == {
        'ritchey-comp-beacon-460', 'ritchey-comp-venturemax-420', 'ritchey-comp-venturemax-440',
        'fsa-omega-stem-90', 'fsa-omega-stem-100', 'fsa-omega-stem-110',
        'fsa-omega-compact-400', 'fsa-omega-compact-420',
    }
    assert search(dimensions=[DimensionFilter(name='clamp_diameter',unit='deg',minimum=0)])==[]
    assert search(kind='handlebar',dimensions=[DimensionFilter(name='mass',unit='g',minimum=0)])==[]
    assert search(dimensions=[exact,DimensionFilter(name='nominal_width',unit='mm',maximum=450)])==[]
    assert search(kind='tube',dimensions=[DimensionFilter(name='od',unit='mm',minimum=38)])


@pytest.mark.parametrize('bounds',[{},dict(minimum=2,maximum=1),dict(minimum=float('inf'))])
def test_invalid_range(bounds):
    with pytest.raises(ValueError): DimensionFilter(name='reach',unit='mm',**bounds)


def test_interface_text_search_never_certifies_fit():
    result=catalog_search(interface='BSA 68',geometry_status='published_geometry_only')
    assert [r['id'] for r in result['records']]==['nordest-albarda3-m']
    assert result['compatibility']=='not_evaluated'
    assert search(interface='BSA 68',kind='fork')==[]


def test_sram_crankset_search_keeps_road_and_road_wide_dimensions_separate():
    wide_line = DimensionFilter(name='chainline', unit='mm', minimum=47.5, maximum=47.5)
    result = catalog_search(kind='crankset', interface='DUB Road Wide',
                            geometry_quality='dimensioned', dimensions=[wide_line])
    wide, = result['records']
    assert wide['id'] == 'sram-force-1-wide-fc-frc-1w-d2'
    assert wide['dimensions_mm']['chainring_offset'] == 6.5
    assert len(wide['field_sources']['dimensions_mm.chainline']) == 2
    assert result['compatibility'] == 'not_evaluated'
    road, = search('RED',kind='crankset', interface='2x')
    assert road['dimensions_mm'] == {'chainline': 45, 'chainring_offset': 0}
    assert road['mass_conditions'] == '172.5 mm crank arms and 48/35 chainrings'


@pytest.mark.asyncio
async def test_headset_search_distinguishes_lower_stack_from_bore_depth():
    dimension = {'name': 'lower_insertion_bore_depth_required', 'unit': 'mm', 'minimum': 15, 'maximum': 15}
    filters = {'kind': 'headset', 'interface': 'EC44/40', 'geometry_quality': 'dimensioned',
               'dimensions': [dimension]}
    environment = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = json.loads(subprocess.check_output([
        sys.executable, '-m', 'bikecraft.cli', 'catalog', '--kind', 'headset',
        '--interface', 'EC44/40', '--geometry-quality', 'dimensioned',
        '--dimension', json.dumps(dimension),
    ], env=environment))
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'],
                                                  env=environment)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = decode_result(await session.call_tool('catalog_search', filters))
    assert result['records'] == cli
    assert result['compatibility'] == 'not_evaluated'
    headset, = cli
    assert headset['sku'] == 'BAA1187R'
    assert headset['dimensions_mm']['upper_stack_height'] == 8
    assert headset['dimensions_mm']['lower_stack_height'] == 12
    assert headset['dimensions_mm']['lower_insertion_bore_depth_required'] == 15
    assert headset['field_sources']['dimensions_mm.lower_insertion_bore_depth_required'] == ['cane-creek-ec44-40-bore']


@pytest.mark.asyncio
async def test_cockpit_catalog_references_declare_quality_in_cli_and_mcp():
    dimension = {'name': 'handlebar_mount_outer_diameter', 'unit': 'mm', 'minimum': 26, 'maximum': 26}
    filters = {'query': 'RL726', 'kind': 'brake_lever', 'interface': 'top-mount',
               'geometry_quality': 'metadata', 'dimensions': [dimension]}
    environment = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = json.loads(subprocess.check_output([
        sys.executable, '-m', 'bikecraft.cli', 'catalog', 'RL726', '--kind', 'brake_lever',
        '--interface', 'top-mount', '--geometry-quality', 'metadata', '--dimension', json.dumps(dimension),
    ], env=environment))
    beacon_dimension = {'name':'drop_width', 'unit':'mm', 'minimum':586, 'maximum':586}
    beacon_filters = {'query':'Comp Beacon 46', 'kind':'handlebar', 'geometry_quality':'metadata', 'dimensions':[beacon_dimension]}
    beacon_cli = json.loads(subprocess.check_output([
        sys.executable, '-m', 'bikecraft.cli', 'catalog', 'Comp Beacon 46', '--kind', 'handlebar',
        '--geometry-quality', 'metadata', '--dimension', json.dumps(beacon_dimension),
    ], env=environment))
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=environment)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            result = decode_result(await session.call_tool('catalog_search', filters))
            sources = decode_result(await session.call_tool('catalog_sources', {}))['sources']
            beacon_report = decode_result(await session.call_tool('catalog_search', beacon_filters))
    assert result['compatibility'] == 'not_evaluated'
    assert result['records'] == cli
    lever, = cli
    assert lever['id'] == 'tektro-rl726'
    assert lever['geometry_status'] == 'metadata_only'
    assert lever['dimensions_mm'] == {'handlebar_mount_outer_diameter': 26}
    assert not {'envelope_mm', 'asset', 'mass_g', 'angles_deg'} & lever.keys()
    source, = [source for source in sources if source['id'] in lever['source_ids']]
    assert source['url'].endswith('.pdf#page=50')
    assert source['sha256'] == '8a43e5a513105468fa6663e641bca82af896609de808ba448e7070018f4f7574'
    assert lever['field_sources']['dimensions_mm.handlebar_mount_outer_diameter'] == [source['id']]
    assert search('RL726', kind='handlebar') == []
    assert search('RL726', geometry_quality='exact_asset') == []
    assert search('RL726', dimensions=[DimensionFilter.model_validate({**dimension, 'minimum': 31.8,
                                                                      'maximum': 31.8})]) == []

    assert beacon_report['compatibility'] == 'not_evaluated'
    assert beacon_report['records'] == beacon_cli
    beacon, = beacon_cli
    assert beacon['id'] == 'ritchey-comp-beacon-460'
    assert beacon['geometry_status'] == 'published_dimensions_only'
    assert beacon['geometry_quality'] == 'metadata' and 'asset' not in beacon
    assert beacon['dimensions_mm'] == {'nominal_width':460, 'drop_width':586, 'clamp_diameter':31.8, 'drop':80, 'reach':65}
    expected_fields = {f'{kind}.{key}' for kind in ('dimensions_mm', 'angles_deg') for key in beacon[kind]}
    assert set(beacon['field_sources']) == expected_fields
    assert beacon['field_sources']['dimensions_mm.nominal_width'] == ['ritchey-beacon','ritchey-beacon-drawing']
    assert beacon['field_sources']['dimensions_mm.drop_width'] == ['ritchey-beacon-drawing']
    assert search('Comp Beacon 46', dimensions=[DimensionFilter(name='drop_width',unit='mm',minimum=586,maximum=586)]) == [beacon]
    assert search('Comp Beacon 46', dimensions=[DimensionFilter(name='drop_width',unit='mm',minimum=587)]) == []
    drawing, = [source for source in sources if source['id'] == 'ritchey-beacon-drawing']
    assert drawing['sha256'] == '71a5eff40a33b09d20851a8196cc2f1920b38288c44d2e4c18793bed9308bba1'


@pytest.mark.asyncio
async def test_shimano_rim_brake_dimensions_across_cli_mcp():
    dimension = {'name': 'brake_reach', 'unit': 'mm', 'minimum': 51, 'maximum': 51}
    filters = {'query': 'BR-R', 'kind': 'rim_brake_caliper', 'geometry_quality': 'dimensioned', 'dimensions': [dimension]}
    environment = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = json.loads(subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'catalog', 'BR-R', '--kind', 'rim_brake_caliper', '--geometry-quality', 'dimensioned', '--dimension', json.dumps(dimension)], env=environment))
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=environment)) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            report = decode_result(await session.call_tool('catalog_search', filters))
    assert report['compatibility'] == 'not_evaluated'
    assert report['records'] == cli
    assert {row['name'] for row in cli} == {'BR-R9200', 'BR-R8100'}
    for row in cli:
        assert row['dimensions_mm'] == {'brake_reach': 51, 'rim_width_min': 20.8, 'rim_width_max': 28}
        assert row['geometry_quality'] == 'dimensioned'
        assert 'asset' not in row and 'envelope_mm' not in row
        assert all(ids == ['shimano-road-caliper-specs'] for ids in row['field_sources'].values())
    assert search('BR-R9200', dimensions=[DimensionFilter(name='brake_reach',unit='mm',minimum=52)]) == []


@pytest.mark.asyncio
async def test_growtac_equal_clearance_reference_cli_mcp():
    dim = {'name':'mount_hole_spacing','unit':'mm','minimum':34,'maximum':34}
    filters = {'query':'140 without adapter','kind':'disc_brake_caliper','geometry_quality':'dimensioned','dimensions':[dim]}
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    cli = json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','catalog','140 without adapter','--kind','disc_brake_caliper','--geometry-quality','dimensioned','--dimension',json.dumps(dim)],env=env))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (read, write):
        async with ClientSession(read,write) as session:
            await session.initialize()
            report=decode_result(await session.call_tool('catalog_search',filters))
            sources=decode_result(await session.call_tool('catalog_sources',{}))['sources']
    assert report['compatibility']=='not_evaluated' and report['records']==cli
    row,=cli
    assert row['dimensions_mm']=={'mount_hole_spacing':34}
    assert row['field_sources']=={'dimensions_mm.mount_hole_spacing':['growtac-equal-flat-clearance-20220928']}
    assert 'asset' not in row and 'envelope_mm' not in row
    source,=[x for x in sources if x['id'] in row['source_ids']]
    assert source['url'].endswith('20220928.pdf#page=1')
    assert source['sha256']=='8a803457b36cf8b4b28fd609ddcecf8fc8ad4159b200f17c488b16b96a24723e'
    assert search('EQUAL Flat Mount',dimensions=[DimensionFilter(name='mount_hole_spacing',unit='mm',minimum=35)])==[]


@pytest.mark.asyncio
async def test_growtac_equal_rear_160_adapter_reference_cli_mcp():
    dim = {'name':'mount_hole_spacing','unit':'mm','minimum':34,'maximum':34}
    query = '160 with adapter'
    filters = {'query':query,'kind':'disc_brake_caliper','geometry_quality':'dimensioned','dimensions':[dim]}
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    cli = json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','catalog',query,'--kind','disc_brake_caliper','--geometry-quality','dimensioned','--dimension',json.dumps(dim)],env=env))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (read, write):
        async with ClientSession(read,write) as session:
            await session.initialize()
            report=decode_result(await session.call_tool('catalog_search',filters))
            sources=decode_result(await session.call_tool('catalog_sources',{}))['sources']
    assert report['compatibility']=='not_evaluated' and report['records']==cli
    row,=cli
    assert row['id']=='growtac-equal-flat-rear-160-adapter-2022'
    assert row['dimensions_mm']=={'mount_hole_spacing':34}
    assert row['field_sources']=={'dimensions_mm.mount_hole_spacing':['growtac-equal-flat-clearance-20220928-p2']}
    assert 'asset' not in row and 'envelope_mm' not in row
    source,=[x for x in sources if x['id'] in row['source_ids']]
    assert source['url'].endswith('20220928.pdf#page=2')
    assert source['sha256']=='8a803457b36cf8b4b28fd609ddcecf8fc8ad4159b200f17c488b16b96a24723e'
    # The 140 mm record stays distinct and unchanged.
    both=search('EQUAL Flat Mount',dimensions=[DimensionFilter(name='mount_hole_spacing',unit='mm',minimum=34,maximum=34)])
    assert {x['id'] for x in both}=={'growtac-equal-flat-140-no-adapter-2022','growtac-equal-flat-rear-160-adapter-2022'}


@pytest.mark.asyncio
async def test_hope_pro5_front_spoke_dimensions_cli_mcp():
    dim={'name':'flange_offset_lhs_nds','unit':'mm','minimum':21,'maximum':21}
    filters={'query':'PRO5 Front 100 CL SP','kind':'hub','geometry_quality':'dimensioned','dimensions':[dim]}
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','catalog','PRO5 Front 100 CL SP','--kind','hub','--geometry-quality','dimensioned','--dimension',json.dumps(dim)],env=env))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (read,write):
        async with ClientSession(read,write) as session:
            await session.initialize()
            report=decode_result(await session.call_tool('catalog_search',filters))
            sources=decode_result(await session.call_tool('catalog_sources',{}))['sources']
    assert report['compatibility']=='not_evaluated' and report['records']==cli
    row,=cli
    assert row['dimensions_mm']=={'spoke_hole_pcd_lhs_nds':46,'spoke_hole_pcd_rhs_ds':46,'flange_offset_lhs_nds':21,'flange_offset_rhs_ds':33}
    assert all(ids==['hope-pro5-straight-pull-pcd'] for ids in row['field_sources'].values())
    assert 'asset' not in row and 'envelope_mm' not in row
    source,=[x for x in sources if x['id'] in row['source_ids']]
    assert source['sha256']=='e1b8cbc8b7383e85d47264c5c61aaf9422c24d0676fe2d2813362e7100708b75'
    assert search('PRO5 Front 100 CL SP',dimensions=[DimensionFilter(name='flange_offset_lhs_nds',unit='mm',minimum=22)])==[]

@pytest.mark.asyncio
async def test_hope_pro5_front_110_spoke_dimensions_cli_mcp():
    dim={'name':'flange_offset_lhs_nds','unit':'mm','minimum':26,'maximum':26}
    filters={'query':'PRO5 Front 110 CL SP','kind':'hub','geometry_quality':'dimensioned','dimensions':[dim]}
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','catalog','PRO5 Front 110 CL SP','--kind','hub','--geometry-quality','dimensioned','--dimension',json.dumps(dim)],env=env))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (read,write):
        async with ClientSession(read,write) as session:
            await session.initialize()
            report=decode_result(await session.call_tool('catalog_search',filters))
            sources=decode_result(await session.call_tool('catalog_sources',{}))['sources']
    assert report['compatibility']=='not_evaluated' and report['records']==cli
    row,=cli
    assert row['name']=='PRO5 Front 110 CL SP'
    assert row['dimensions_mm']=={'spoke_hole_pcd_lhs_nds':46,'spoke_hole_pcd_rhs_ds':46,'flange_offset_lhs_nds':26,'flange_offset_rhs_ds':33}
    assert all(ids==['hope-pro5-straight-pull-pcd'] for ids in row['field_sources'].values())
    assert 'asset' not in row and 'envelope_mm' not in row
    source,=[x for x in sources if x['id'] in row['source_ids']]
    assert source['sha256']=='e1b8cbc8b7383e85d47264c5c61aaf9422c24d0676fe2d2813362e7100708b75'
    assert search('PRO5 Front 110 CL SP',dimensions=[DimensionFilter(name='flange_offset_lhs_nds',unit='mm',minimum=27)])==[]

@pytest.mark.asyncio
async def test_paul_duplex_clamp_reference_cli_mcp():
    dim = {'name':'handlebar_mount_outer_diameter','unit':'mm','minimum':22.2,'maximum':22.2}
    filters = {'query':'Duplex','kind':'brake_lever','geometry_quality':'dimensioned','dimensions':[dim]}
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    cli = json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','catalog','Duplex','--kind','brake_lever','--geometry-quality','dimensioned','--dimension',json.dumps(dim)],env=env))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (read, write):
        async with ClientSession(read,write) as session:
            await session.initialize()
            report = decode_result(await session.call_tool('catalog_search',filters))
            sources = decode_result(await session.call_tool('catalog_sources',{}))['sources']
    assert report['compatibility']=='not_evaluated' and report['records']==cli
    row, = cli
    assert row['dimensions_mm']=={'handlebar_mount_outer_diameter':22.2}
    assert row['field_sources']['dimensions_mm.handlebar_mount_outer_diameter']==['paul-duplex-instructions']
    assert 'asset' not in row and 'envelope_mm' not in row
    source, = [x for x in sources if x['id'] in row['source_ids']]
    assert source['url'].endswith('duplex_lever_instructions.pdf#page=2')
    assert source['sha256']=='ae42427ef63c57679dd542a4ca11a034cde9f086bb811f4ee3b1aa64444f4952'
    assert search('Duplex',dimensions=[DimensionFilter(name='handlebar_mount_outer_diameter',unit='mm',minimum=23)])==[]

@pytest.mark.asyncio
async def test_hope_pro5_rear_spoke_dimensions_cli_mcp():
    dim={'name':'spoke_offset_lhs_nds','unit':'mm','minimum':2.3,'maximum':2.3}
    filters={'query':'PRO5 Rear 135 CL SP','kind':'hub','geometry_quality':'dimensioned','dimensions':[dim]}
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','catalog','PRO5 Rear 135 CL SP','--kind','hub','--geometry-quality','dimensioned','--dimension',json.dumps(dim)],env=env))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (read,write):
        async with ClientSession(read,write) as session:
            await session.initialize()
            report=decode_result(await session.call_tool('catalog_search',filters))
            sources=decode_result(await session.call_tool('catalog_sources',{}))['sources']
    assert report['compatibility']=='not_evaluated' and report['records']==cli
    row,=cli
    assert row['dimensions_mm']=={'spoke_hole_pcd_lhs_nds':46,'spoke_hole_pcd_rhs_ds':61,'flange_offset_lhs_nds':31.5,'flange_offset_rhs_ds':17.5,'spoke_offset_lhs_nds':2.3,'spoke_offset_rhs_ds':2}
    assert all(ids==['hope-pro5-straight-pull-pcd'] for ids in row['field_sources'].values())
    assert 'asset' not in row and 'envelope_mm' not in row
    assert 'use for 142 x 12 hubs' in row['notes'][0]
    source,=[x for x in sources if x['id'] in row['source_ids']]
    assert source['sha256']=='e1b8cbc8b7383e85d47264c5c61aaf9422c24d0676fe2d2813362e7100708b75'
    assert search('PRO5 Rear 135 CL SP',dimensions=[DimensionFilter(name='spoke_offset_lhs_nds',unit='mm',minimum=2.4)])==[]


@pytest.mark.asyncio
async def test_paragon_t47_shell_supplied_width_cli_mcp():
    dimension = {'name': 'supplied_width', 'unit': 'mm', 'minimum': 69, 'maximum': 69}
    filters = {'query': 'steel T47 shell', 'kind': 'bb_shell', 'interface': 'T47',
               'geometry_quality': 'dimensioned', 'dimensions': [dimension]}
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = json.loads(subprocess.check_output([
        sys.executable, '-m', 'bikecraft.cli', 'catalog', filters['query'], '--kind', 'bb_shell',
        '--interface', 'T47', '--geometry-quality', 'dimensioned', '--dimension', json.dumps(dimension),
    ], env=env))
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (read, write), ClientSession(read, write) as session:
        await session.initialize()
        report = decode_result(await session.call_tool('catalog_search', filters))
        sources = decode_result(await session.call_tool('catalog_sources', {}))['sources']
    assert report['compatibility'] == 'not_evaluated' and report['records'] == cli
    shell, = cli
    assert shell['sku'] == 'BB2040'
    assert shell['dimensions_mm'] == {
        'supplied_width': 69, 'body_od': 50.8, 'relief_id': 47.75,
        'thread_length': 12.7, 'thread_minor_diameter': 46,
    }
    assert all(ids == ['firsthand-paragon-t47-steel-2in'] for ids in shell['field_sources'].values())
    source, = [row for row in sources if row['id'] in shell['source_ids']]
    assert source['url'].startswith('https://firsthand.bike/')
    assert 'asset' not in shell
    too_narrow = DimensionFilter(name='supplied_width', unit='mm', minimum=68, maximum=68)
    assert not search(filters['query'], kind='bb_shell', dimensions=[too_narrow])
    other_width = DimensionFilter(name='supplied_width', unit='mm', minimum=74, maximum=74)
    other, = search(filters['query'], kind='bb_shell', dimensions=[other_width])
    assert other['sku'] == 'BB2042'

@pytest.mark.asyncio
async def test_shimano_grx_rx820_crankset_dimensions_cli_mcp():
    dim={'name':'q_factor','unit':'mm','minimum':151,'maximum':151}
    filters={'query':'GRX FC-RX820-2','kind':'crankset','geometry_quality':'dimensioned','dimensions':[dim]}
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','catalog','GRX FC-RX820-2','--kind','crankset','--geometry-quality','dimensioned','--dimension',json.dumps(dim)],env=env))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (read,write):
        async with ClientSession(read,write) as session:
            await session.initialize()
            report=decode_result(await session.call_tool('catalog_search',filters))
            sources=decode_result(await session.call_tool('catalog_sources',{}))['sources']
    assert report['compatibility']=='not_evaluated' and report['records']==cli
    row,=cli
    assert row['dimensions_mm']=={'chainline':47,'q_factor':151,'chainring_pcd_listed_first':110,'chainring_pcd_listed_second':80}
    assert row['interfaces']=={'drivetrain_configuration':'2x12','chainring_combination':'48-31T','crank_arm_lengths':'170 / 172.5 / 175 mm','spider_gear_arms':'4'}
    assert all(ids==['shimano-spec-handbook-2024-2025-v032-grx-crank'] for key,ids in row['field_sources'].items() if key!='interfaces.drivetrain_configuration')
    assert row['field_sources']['interfaces.drivetrain_configuration']==['shimano-fc-rx820-2-product']
    assert 'asset' not in row and 'envelope_mm' not in row
    source,=[x for x in sources if x['id']=='shimano-spec-handbook-2024-2025-v032-grx-crank']
    assert source['sha256']=='c55491c105a91d003cdfe9f4bf4b859de738dbf46593b253440f54daa975f61d'
    assert source['url'].endswith('2024-2025_Specifications_v032_en.pdf#page=103')
    assert search('GRX FC-RX820-2',dimensions=[DimensionFilter(name='q_factor',unit='mm',minimum=152)])==[]


@pytest.mark.asyncio
async def test_sram_paceline_x_160_cli_mcp():
    dim={'name':'rotor_diameter','unit':'mm','minimum':160,'maximum':160}
    filters={'query':'Paceline X 160','kind':'brake_rotor','geometry_quality':'dimensioned','dimensions':[dim]}
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','catalog','Paceline X 160','--kind','brake_rotor','--geometry-quality','dimensioned','--dimension',json.dumps(dim)],env=env))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (read,write):
        async with ClientSession(read,write) as session:
            await session.initialize()
            report=decode_result(await session.call_tool('catalog_search',filters))
            sources=decode_result(await session.call_tool('catalog_sources',{}))['sources']
    assert report['compatibility']=='not_evaluated' and report['records']==cli
    row,=cli
    assert row['id']=='sram-paceline-x-160-cl'
    assert row['dimensions_mm']=={
        'rotor_diameter':160,
        'rotor_thickness':1.85,
        'carrier_diameter':115,
        'rotor_outer_face_to_rivet_flange':0.3,
        'rotor_inner_face_to_rivet_flange':2.6,
        'rotor_mounting_face_to_lockring_spline':10.8,
        'spline_diameter':40.3,
    }
    assert row['interfaces']=={'rotor_mount':'CENTER LOCK'}
    assert all(ids==['sram-road-frame-fit-2024'] for ids in row['field_sources'].values())
    assert 'asset' not in row and 'envelope_mm' not in row
    source,=[x for x in sources if x['id']=='sram-road-frame-fit-2024']
    assert source['url'].endswith('2024-road-frame-fit-specifications.pdf#page=92')
    assert source['sha256']=='1a3b44a34032a82c6810bf60acc847e1814964a483197335f211b151d32da00a'
    assert source['page_numbering']=='Printed page 92; PDF page 92 of 132'
    assert search('Paceline X 160',dimensions=[DimensionFilter(name='rotor_diameter',unit='mm',minimum=161)])==[]


def test_studio_component_batch_has_manufacturer_field_provenance():
    catalog = load_catalog()
    sources = {row['id']: row for row in catalog['sources'] if row['id'].startswith('component-134-')}
    rows = [row for row in catalog['components'] if set(row['source_ids']) & sources.keys()]
    assert {row['brand'] for row in rows} == {'Columbus', 'Deda', 'FSA', 'Ritchey', 'Shimano', 'SRAM'}
    assert {row['kind'] for row in rows} == {
        'fork', 'headset', 'stem', 'handlebar', 'seatpost', 'crankset', 'cassette', 'disc_brake_caliper', 'hub',
    }
    assert len({(row['kind'], row['brand'], row['model'], row['variant']) for row in rows}) == len(rows)
    for row in rows:
        assert 'asset' not in row and 'envelope_mm' not in row
        assert row['geometry_status'] == 'published_dimensions_only'
        fields = {f'{group}.{field}' for group in ('dimensions_mm', 'angles_deg', 'interfaces')
                  for field in row.get(group, {})}
        assert row['field_sources'].keys() == fields
        for source_id in row['source_ids']:
            source = sources[source_id]
            assert source['url'].startswith('https://')
            assert source['page_numbering'] and source['reviewed_on']
            if source.get('filename'):
                assert source['sha256'] and '#page=' in source['url']

    fork = search('columbus-futura-cross-52', kind='fork')[0]
    assert fork['dimensions_mm'] == {
        'axle_to_crown': 392, 'offset': 52, 'axle_diameter': 12, 'uncut_steerer': 300, 'tire_clearance': 47,
    }
    assert sources[fork['source_ids'][0]]['sha256'] == '54343d799e0f1d7336a921309872513326bb4b154c158beec78da9c58d7ef0db'
    stem = search('deda-zero100-stem-100', kind='stem')[0]
    assert stem['dimensions_mm']['clamp_diameter'] == 31.7
    assert stem['angles_deg']['included_angle'] == 82
    cassette = search('sram-xg-1251', kind='cassette')[0]
    assert cassette['interfaces']['sprocket_teeth'] == '10,11,13,15,17,19,21,24,28,32,38,44'
