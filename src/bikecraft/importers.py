"""Explicit mapping for tabular CSV exports; no proprietary .bcad parser."""
import hashlib
import csv
import io
from .diagnostics import PublicInputError
from .models import FrameSpec
from .specifications import FieldEvidence, from_geometry

REQUIRED_GEOMETRY={'reach','stack','head_angle','head_length','seat_angle','seat_length','chainstay','bb_drop'}
NUMERIC_FIELDS=set(FrameSpec.model_fields)-{'name','top_tube','down_tube','source_id','seat_sleeve','seat_sleeve_lower','seat_slot','gussets','parts_used','member_materials'}


def import_geometry_csv(csv_text: str, column_map: dict[str,str], row: int = 0, delimiter: str = ',') -> dict:
    """Each mapped column must contain bare mm/degree numbers. No unit guessing."""
    if len(csv_text)>1_000_000: raise PublicInputError('CSV exceeds 1 MB limit')
    if delimiter not in [',',';','\t']: raise PublicInputError('Use comma, semicolon or tab delimiter')
    if row<0: raise PublicInputError('row must be nonnegative')
    reader=csv.DictReader(io.StringIO(csv_text),delimiter=delimiter)
    fields=reader.fieldnames or []
    if len(set(fields))!=len(fields): raise PublicInputError('Duplicate CSV column names')
    if not set(column_map)<=set(fields): raise PublicInputError('Mapped columns absent from CSV')
    targets=list(column_map.values())
    if len(set(targets))!=len(targets): raise PublicInputError('Two columns map to the same field')
    if not set(targets)<=NUMERIC_FIELDS: raise PublicInputError('Map only numeric FrameSpec fields')
    if not REQUIRED_GEOMETRY<=set(targets):
        raise PublicInputError(f'Missing core geometry mappings: {sorted(REQUIRED_GEOMETRY-set(targets))}')
    selected=None
    for index,record in enumerate(reader):
        if index==row: selected=record; break
    if selected is None: raise PublicInputError('Selected CSV row does not exist')
    if None in selected: raise PublicInputError('CSV row has more cells than headers')
    values={}
    for column,field in column_map.items():
        value=selected[column]
        if value is None or not value.strip(): raise PublicInputError('A mapped CSV column is missing a numeric value')
        try: values[field]=float(value.strip())
        except ValueError as exc: raise PublicInputError('A mapped CSV column must contain a bare number in mm/degrees with a decimal point') from exc
    values.update(name='Imported CSV geometry',source_id='user-csv')
    spec=FrameSpec.model_validate(values)
    digest=hashlib.sha256(csv_text.encode('utf-8')).hexdigest()
    evidence={field:FieldEvidence(basis='imported',reference=f'csv-sha256:{digest};row={row};column={column}',
                                 note='CSV row is zero-based after the header; numeric values require mm/degrees.')
              for column,field in column_map.items()}
    document=from_geometry(spec,origin_format='tabular_csv',evidence=evidence)
    return {'document':document.model_dump(),'spec':spec.model_dump(),'imported_fields':sorted(targets),
            'defaulted_fields':sorted(set(FrameSpec.model_fields)-set(values)),
            'ignored_columns':sorted(set(fields)-set(column_map)),
            'units':'mm / degrees, explicitly required; no conversion',
            'warning':'Defaults for tubing, bend and interfaces are demonstration choices. Review before building. This imports tabular geometry only, not a complete .bcad file. seat_angle must be the BB-to-seat-top chord, not the upper tangent.'}
