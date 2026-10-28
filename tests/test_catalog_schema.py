from copy import deepcopy
import pytest
from bikecraft.catalog import load_catalog, search
from bikecraft.catalog_schema import Catalog, DimensionFilter
from bikecraft.server import catalog_validate, catalog_search


@pytest.mark.parametrize('mutation', [
    lambda c: c['sources'].append(deepcopy(c['sources'][0])),
    lambda c: c['components'][0].update(id=c['tubes'][0]['code']),
    lambda c: c['tubes'][0].update(source_id='missing'),
    lambda c: c['components'][0].update(source_ids=['missing']),
    lambda c: c['components'][0]['conflicts'][0]['values'][0].update(source_id='seido-mgv410'),
    lambda c: c['components'][0].update(geometry_status='exact_asset'),
    lambda c: c['components'][0]['dimensions_mm'].update(reach=float('nan')),
    lambda c: c['units'].update(length='in'),
    lambda c: c.update(schema_version=True),
    lambda c: c.update(schema_version=1.0),
    lambda c: c['components'][0].update(unknown='typo'),
])
def test_bad_catalog_rejected(mutation):
    data=load_catalog()
    mutation(data)
    with pytest.raises(ValueError): Catalog.model_validate(data)


def test_catalog_validation_no_install():
    data=load_catalog()
    assert catalog_validate(data)==dict(valid=True,components=5,tubes=21,sources=7)
    data['components'].clear()
    assert len(load_catalog()['components'])==5


def test_dimension_filter_units_missing_and_conjunction():
    exact=DimensionFilter(name='clamp_diameter',unit='mm',minimum=31.8,maximum=31.8)
    assert [r['id'] for r in search(dimensions=[exact])]==['ritchey-comp-beacon-460']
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
