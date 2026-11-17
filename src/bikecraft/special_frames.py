"""Shared catalog of special frame families and their reference topologies."""
from copy import deepcopy
from importlib.resources import files
import json

CATALOG = json.loads(files('bikecraft').joinpath('data/special_frames.json').read_text())
FAMILIES = {row['id']: row for row in CATALOG['families']}
VARIANTS = {row['id']: row for row in CATALOG['variants']}
APPLICABLE = tuple(k for k,v in FAMILIES.items() if v['apply'])
STUDY_ONLY = tuple(k for k,v in FAMILIES.items() if not v['apply'])


def variant_topology(family, variant):
    definition = FAMILIES[family]
    if not definition['apply']:
        raise ValueError('This family is study-only')
    if variant not in definition['variants']:
        raise ValueError('Unknown special frame variant')
    return deepcopy(definition.get('topology_overrides', {}).get(variant, VARIANTS[variant]['topology']))


def catalog_data():
    return deepcopy(CATALOG)
