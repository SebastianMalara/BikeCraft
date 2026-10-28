"""Read-only curated catalog. Unknown dimensions remain absent, never zero-filled."""
from importlib.resources import files
import json
import math
import sqlite3
from pathlib import Path
from .models import Tube
from .catalog_schema import Catalog, DimensionFilter


def load_catalog():
    data = json.loads(files("bikecraft").joinpath("data/catalog.json").read_text())
    Catalog.model_validate(data)
    return data


def get_tube(code: str) -> Tube:
    for row in load_catalog()["tubes"]:
        if row["code"] == code: return Tube.model_validate(row)
    raise ValueError(f"Unknown tube code: {code}")


def search(query="", kind=None, dimensions: list[DimensionFilter] | None = None,
           interface: str | None = None, geometry_status: str | None = None):
    c = load_catalog()
    rows = [{"kind":"tube", "id":t["code"], **t} for t in c['tubes']] + c['components']
    def matches(row):
        if kind and row['kind'] != kind: return False
        if query.casefold() not in json.dumps(row).casefold(): return False
        if geometry_status and row.get('geometry_status') != geometry_status: return False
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


def export_sqlite(path: Path):
    """Export JSON source of truth to indexed SQLite, preserving source relationships."""
    catalog=load_catalog()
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
                'CREATE TABLE sources(id TEXT PRIMARY KEY, data TEXT NOT NULL);'
                'CREATE TABLE components(id TEXT PRIMARY KEY, kind TEXT NOT NULL, data TEXT NOT NULL);'
                'CREATE INDEX components_by_kind ON components(kind);'
                'CREATE TABLE component_sources(component_id TEXT REFERENCES components(id), '
                'source_id TEXT REFERENCES sources(id), PRIMARY KEY(component_id, source_id));'
                'CREATE TABLE dimensions(component_id TEXT REFERENCES components(id), '
                'name TEXT, value REAL NOT NULL, unit TEXT NOT NULL, PRIMARY KEY(component_id,name));'
            )
            db.executemany('INSERT INTO sources VALUES (?,?)',[(s["id"],json.dumps(s)) for s in catalog["sources"]])
            rows=search()
            db.executemany('INSERT INTO components VALUES (?,?,?)',[(r["id"],r["kind"],json.dumps(r)) for r in rows])
            for row in rows:
                ids=[row['source_id']] if row['kind']=='tube' else row['source_ids']
                db.executemany('INSERT INTO component_sources VALUES (?,?)',[(row['id'],id) for id in ids])
                dims=[]
                if row['kind']=='tube':
                    dims=[('od',row['od'],'mm'),('stock_length',row['length'],'mm')]
                    dims += [(name,value,'mm') for name,value in zip(['R1','RC','R2'],row['thickness'])]
                    dims += [(name,value,'mm') for name,value in zip(['L1','T1','LC','T2','L2'],row['lengths'])]
                else:
                    for group,unit in [('dimensions_mm','mm'),('angles_deg','deg')]:
                        dims += [(key,value,unit) for key,value in row.get(group,{}).items()]
                    if 'mass_g' in row: dims.append(('mass',row['mass_g'],'g'))
                db.executemany('INSERT INTO dimensions VALUES (?,?,?,?)',[(row['id'],key,value,unit) for key,value,unit in dims])
        return {"path":str(path),"components":len(rows),"sources":len(catalog["sources"])}
    except BaseException:
        path.unlink(missing_ok=True)
        raise
