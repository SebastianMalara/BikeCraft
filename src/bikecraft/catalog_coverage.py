"""Summarize declared catalog and preset evidence without inferring fit."""
from collections import Counter

from . import native_runtime
from .catalog import load_catalog
from .catalog_schema import Catalog


def coverage(catalog=None, library=None):
    """Count current records in their own namespaces; no source bytes are checked."""
    catalog = load_catalog() if catalog is None else catalog
    Catalog.model_validate(catalog)
    library = native_runtime.run('component.library', {}) if library is None else library
    families = []
    for family in sorted(library['families'], key=lambda row: row['family']):
        presets = [row for row in library['presets'] if row['family'] == family['family']]
        levels = Counter(row.get('geometry_level') or 'unspecified' for row in presets)
        evidence = Counter(item.get('basis') or 'unspecified' for row in presets
                           for item in row.get('evidence', {}).values())
        dynamic = {key:family[key] for key in ('slot_pattern', 'study_slot') if key in family}
        families.append({**dynamic, 'family':family['family'], 'slots':sorted(family['slots']),
                         'preset_count':len(presets), 'geometry_levels':dict(sorted(levels.items())),
                         'parameter_evidence':dict(sorted(evidence.items()))})
    groups = []
    for kind in sorted({row['kind'] for row in catalog['components']}):
        components = [row for row in catalog['components'] if row['kind'] == kind]
        quality = Counter(row.get('geometry_quality') or 'unspecified' for row in components)
        groups.append({'kind':kind, 'record_count':len(components),
                       'geometry_quality':dict(sorted(quality.items())),
                       'records_with_conflicts':sum(bool(row.get('conflicts')) for row in components)})
    sources = catalog['sources']
    tubes = Counter(row['family'] for row in catalog['tubes'])
    return {
        'schema_version':1,
        'catalog':{'tube_records':len(catalog['tubes']),
                   'tube_families':[{'family':family, 'record_count':count} for family,count in sorted(tubes.items())],
                   'component_records':len(catalog['components']),
                   'component_kinds':groups,
                   'sources':{'total':len(sources), 'hash_declared':sum(bool(row.get('sha256')) for row in sources),
                              'hash_missing':sum(not row.get('sha256') for row in sources)}},
        'reusable_presets':{'library_version':library['library_version'], 'families':families},
        'scope':{'source_hashes':'presence only; source bytes were not verified',
                 'geometry':'declared levels only; asset bytes, physical fit and compatibility not checked',
                 'classification':'catalog kinds and reusable preset families are separate namespaces',
                 'evidence_counts':'one count per preset parameter evidence entry, not independent measurements'},
    }
