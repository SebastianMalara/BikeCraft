"""Read-only curated catalog. Unknown dimensions remain absent, never zero-filled."""
from importlib.resources import files
import json
import math
import sqlite3
from pathlib import Path
from .diagnostics import PublicInputError
from .models import Tube
from .catalog_schema import Catalog, DimensionFilter


def load_catalog():
    data = json.loads(files("bikecraft").joinpath("data/catalog.json").read_text())
    sliders = json.loads(files("bikecraft").joinpath("data/sliding_dropouts.json").read_text())
    for key in ("sources", "components"):
        data[key].extend(sliders[key])
    Catalog.model_validate(data)
    return data


def core_resources(catalog):
    return {'tubes': catalog['tubes'],
            'components': [row for row in catalog['components'] if 'drivetrain' in row or row.get('kind') in ('cassette', 'crankset')],
            'sources': [source for source in catalog['sources'] if source.get('official') is False]}


def get_tube(code: str) -> Tube:
    for row in load_catalog()["tubes"]:
        if row["code"] == code: return Tube.model_validate(row)
    raise ValueError(f"Unknown tube code: {code}")


def search(query="", kind=None, dimensions: list[DimensionFilter] | None = None,
           interface: str | None = None, geometry_status: str | None = None, geometry_quality: str | None = None):
    c = load_catalog()
    rows = [{"kind":"tube", "id":t["code"], **t} for t in c['tubes']] + c['components']
    def matches(row):
        if kind and row['kind'] != kind: return False
        if query.casefold() not in json.dumps(row).casefold(): return False
        if geometry_status and row.get('geometry_status') != geometry_status: return False
        if geometry_quality and row.get('geometry_quality') != geometry_quality: return False
        # Text discovery only: neither dimensional fit nor mating compatibility.
        if interface and interface.casefold() not in json.dumps(row.get('interfaces', {})).casefold():
            return False
        for constraint in dimensions or []:
            groups = {'mm': row.get('dimensions_mm', {}), 'deg': row.get('angles_deg', {}),
                      'g': {'mass': row['mass_g']} if 'mass_g' in row else {}}
            if row['kind'] == 'tube':
                groups['mm'] = {'od': row['od'], 'stock_length': row['length']}
            value = groups[constraint.unit].get(constraint.name)
            if value is None: return False
            if constraint.minimum is not None and value < constraint.minimum: return False
            if constraint.maximum is not None and value > constraint.maximum: return False
        return True
    return [r for r in rows if matches(r)]


def stock_stations(tube: Tube):
    l1,t1,lc,t2,l2=tube.lengths
    a,b,c=tube.thickness
    return [(0,a),(l1,a),(l1+t1,b),(l1+t1+lc,b),(l1+t1+lc+t2,c),(tube.length,c)]


def trimmed_profile(tube: Tube, length: float, trim_start=0., reverse=False):
    """Clip stock; never stretch butting. Returns axial station and wall thickness."""
    if not all(math.isfinite(x) for x in [length,trim_start]) or length <= 0 or trim_start < 0:
        raise ValueError("Invalid cut length/trim")
    if trim_start+length > tube.length+1e-8: raise ValueError("Tube stock is too short for this cut")
    stations = stock_stations(tube)
    if reverse: stations = sorted((tube.length-x,t) for x,t in stations)
    def at(x):
        for (a,ta),(b,tb) in zip(stations,stations[1:]):
            if a <= x <= b and b>a: return ta+(tb-ta)*(x-a)/(b-a)
        return stations[-1][1]
    end=trim_start+length
    result=[(0.,at(trim_start))]+[(x-trim_start,t) for x,t in stations if trim_start<x<end]+[(length,at(end))]
    return result


def tube_volume(tube: Tube, profile):
    """Exact integration for the explicitly assumed linear thickness transitions."""
    r=tube.od/2
    return sum(math.pi*(r*r-((r-a)**2+(r-a)*(r-b)+(r-b)**2)/3)*(y-x)
               for (x,a),(y,b) in zip(profile,profile[1:]))


def export_sqlite(path: Path, catalog=None):
    """Export JSON source of truth to indexed SQLite, preserving source relationships."""
    catalog=load_catalog() if catalog is None else catalog
    Catalog.model_validate(catalog)
    path=Path(path)
    path.parent.mkdir(parents=True,exist_ok=True)
    # Exclusive creation also refuses a concurrent export or an existing symlink.
    try:
        with path.open("xb"):
            pass
    except FileExistsError as exc:
        raise ValueError("Refusing to overwrite an existing database") from exc
    try:
        with sqlite3.connect(path) as db:
            db.execute("PRAGMA foreign_keys=ON")
            db.executescript(
                'CREATE TABLE manifest(key TEXT PRIMARY KEY, value TEXT NOT NULL);'
                'CREATE TABLE sources(id TEXT PRIMARY KEY, data TEXT NOT NULL);'
                'CREATE TABLE components(id TEXT PRIMARY KEY, kind TEXT NOT NULL, data TEXT NOT NULL);'
                'CREATE INDEX components_by_kind ON components(kind);'
                'CREATE TABLE component_sources(component_id TEXT REFERENCES components(id), '
                'source_id TEXT REFERENCES sources(id), PRIMARY KEY(component_id, source_id));'
                'CREATE TABLE dimensions(component_id TEXT REFERENCES components(id), '
                'name TEXT, value REAL NOT NULL, unit TEXT NOT NULL, PRIMARY KEY(component_id,name));'
            )
            manifest=catalog_manifest(catalog)
            canonical=lambda value: json.dumps(value,sort_keys=True,separators=(',', ':'),ensure_ascii=False,allow_nan=False)
            db.execute('INSERT INTO manifest VALUES (?,?)',('catalog',canonical(manifest)))
            db.executemany('INSERT INTO sources VALUES (?,?)',[(s['id'],canonical(s)) for s in sorted(catalog['sources'],key=lambda source:source['id'])])
            rows=sorted([{'kind':'tube','id':t['code'],**t} for t in catalog['tubes']] + catalog['components'],key=lambda row:row['id'])
            db.executemany('INSERT INTO components VALUES (?,?,?)',[(r['id'],r['kind'],canonical(r)) for r in rows])
            for row in rows:
                ids=[row['source_id']] if row['kind']=='tube' else row['source_ids']
                db.executemany('INSERT INTO component_sources VALUES (?,?)',[(row['id'],source_id) for source_id in sorted(ids)])
                dims=[]
                if row['kind']=='tube':
                    dims=[('od',row['od'],'mm'),('stock_length',row['length'],'mm')]
                    dims += [(name,value,'mm') for name,value in zip(['R1','RC','R2'],row['thickness'])]
                    dims += [(name,value,'mm') for name,value in zip(['L1','T1','LC','T2','L2'],row['lengths'])]
                else:
                    for group,unit in [('dimensions_mm','mm'),('angles_deg','deg')]:
                        dims += [(key,value,unit) for key,value in row.get(group,{}).items()]
                    if 'mass_g' in row: dims.append(('mass',row['mass_g'],'g'))
                db.executemany('INSERT INTO dimensions VALUES (?,?,?,?)',[(row['id'],key,value,unit) for key,value,unit in sorted(dims)])
        return {"path":str(path),"components":len(rows),"sources":len(catalog["sources"]),"manifest":manifest}
    except BaseException:
        path.unlink(missing_ok=True)
        raise


def catalog_manifest(catalog=None):
    """Deterministic content fingerprint; this does not check live source URLs."""
    import hashlib
    data = load_catalog() if catalog is None else catalog
    Catalog.model_validate(data)
    encoded = json.dumps(data, sort_keys=True, separators=(',', ':'), ensure_ascii=False, allow_nan=False).encode('utf-8')
    return {'schema_version': 1, 'catalog_sha256': hashlib.sha256(encoded).hexdigest(),
            'sources': sorted(({'id': source['id'], 'sha256': source.get('sha256')}
                               for source in data['sources']), key=lambda source: source['id']),
            'source_hashes_verified': False}


def verify_source_bytes(source_id: str, data: bytes, catalog=None):
    """Compare supplied source bytes to a recorded digest; no network access."""
    import hashlib
    document = load_catalog() if catalog is None else catalog
    Catalog.model_validate(document)
    source = next((entry for entry in document['sources'] if entry['id'] == source_id), None)
    if source is None:
        raise PublicInputError('Unknown catalog source')
    expected = source.get('sha256')
    if not expected:
        raise PublicInputError('Source has no recorded digest to verify')
    if not isinstance(data, bytes):
        raise PublicInputError('Source must be supplied as bytes')
    digest = hashlib.sha256(data).hexdigest()
    if digest != expected:
        raise PublicInputError('Source SHA-256 does not match catalog')
    return {'source_id': source_id, 'sha256': digest, 'bytes': len(data), 'verified': True,
            'scope': 'Supplied bytes only; no live URL or rights verification.'}


def update_catalog_sqlite(path: Path, catalog, source_files, require_all_sources=False):
    """Validate a candidate and supplied source files before creating a snapshot.

    Missing proofs are reported explicitly. Hash comparisons do not establish
    source accuracy, current web content, or redistribution rights.
    """
    from .asset_verification import MAX_ASSET_BYTES
    Catalog.model_validate(catalog)
    verified = []
    for source_id, source_path in sorted(source_files.items()):
        with Path(source_path).open('rb') as stream:
            data = stream.read(MAX_ASSET_BYTES + 1)
        if len(data) > MAX_ASSET_BYTES:
            raise ValueError('Source exceeds the supported size limit')
        verified.append(verify_source_bytes(source_id, data, catalog))
    checked = set(source_files)
    unchecked = sorted(source['id'] for source in catalog['sources'] if source['id'] not in checked)
    if require_all_sources and unchecked:
        raise ValueError('Sources without verified bytes: ' + ', '.join(unchecked))
    result = export_sqlite(path, catalog)
    result['source_check'] = {'verified': verified, 'unchecked': unchecked,
                              'scope': 'Supplied bytes only; no live URL or rights verification.'}
    return result
