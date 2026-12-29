"""Mass reports retain domain data and treat user text safely in CSV."""
import csv
import io
import json

from bikecraft.solidcraft import MASS_CSV_COLUMNS, mass_bom_csv


def test_mass_bom_csv_quotes_and_escapes_formula_text_without_losing_unknowns():
    record={'basis':'declared','source':'https://example.invalid/source','note':'=unsafe, "quoted"'}
    row={'id':'=HYPERLINK("bad")','label':'  +malicious','category':'rider','variant':'−1','quantity':2,
         'status':'current','unit_mass_g':None,'known_mass_g':0,'mass_interval_g':None,'center_mm':None,'record':record}
    stale={'id':'old','label':'\tcmd','category':'bike','variant':None,'quantity':1,'status':'stale',
           'unit_mass_g':123,'known_mass_g':0,'mass_interval_g':[120,130],'center_mm':[1,-2,3],'record':record}
    report={'inventory':[row],'orphan_components':[stale],'loads':[]}
    text=mass_bom_csv(report)
    rows=list(csv.DictReader(io.StringIO(text)))
    assert list(rows[0])==list(MASS_CSV_COLUMNS)
    assert rows[0]['id'].startswith("'=") and rows[0]['label'].startswith("'  +") and rows[0]['variant'].startswith("'−")
    assert rows[0]['unit_mass_g']=='' and rows[0]['known_mass_g']=='0' and rows[0]['center_x_mm']==''
    assert json.loads(rows[0]['record_json'])==record
    assert rows[1]['row_type']=='orphan' and rows[1]['status']=='stale' and rows[1]['label'].startswith("'\t")
    stale['label']='  \tcmd'
    assert list(csv.DictReader(io.StringIO(mass_bom_csv(report))))[1]['label'].startswith("'  \t")
    assert rows[1]['mass_min_g']=='120' and rows[1]['center_y_mm']=='-2'
    assert all(line.startswith('"') for line in text.splitlines())


def test_native_and_reference_preview_expose_same_mass_analysis():
    import json
    from pathlib import Path
    from bikecraft import native_runtime
    from bikecraft.assembly import load_project
    from bikecraft.reference_preview import reference_preview
    doc=load_project(json.loads(Path('examples/albarda-custom-assembly.json').read_text()))
    expected=reference_preview(doc)['mass_properties']
    actual=native_runtime.preview(doc.model_dump(mode='json'))['mass_properties']
    assert actual==expected
    assert actual['groups']['bike']['mass_g'] is None
    assert actual['groups']['bike']['missing_count'] == 3
