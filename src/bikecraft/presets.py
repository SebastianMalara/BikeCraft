"""Portable CSV import recipes, explicit conversions and content-addressed storage."""
import csv
import hashlib
import io
import json
import math
import os
from pathlib import Path
import re
import tempfile
from typing import Annotated, Literal
from pydantic import Field, field_validator, model_validator
from .models import FrameSpec, StrictModel
from .specifications import FieldEvidence, from_geometry
from .importers import REQUIRED_GEOMETRY

ANGLE_FIELDS={'head_angle','seat_angle'}
LENGTH_FIELDS=set('reach stack head_length seat_length chainstay bb_drop rear_old bb_width bb_od bb_bore head_od head_id seat_od seat_wall seat_bend_height seat_bend_offset top_joint_inset down_joint_inset fork_length fork_offset lower_headset_stack front_bsd front_tire_height rear_bsd rear_tire_height rear_tire_width'.split())
UNIT_FACTORS={'mm':1.,'cm':10.,'m':1000.,'in':25.4,'deg':1.,'rad':180/math.pi}
RowIndex=Annotated[int, Field(strict=True, ge=0)]
MAX_BATCH_ROWS=100


class ColumnBinding(StrictModel):
    field: str
    unit: Literal['mm','cm','m','in','deg','rad']

    @model_validator(mode='after')
    def valid_dimension(self):
        if self.field in ANGLE_FIELDS:
            allowed={'deg','rad'}
        elif self.field in LENGTH_FIELDS:
            allowed={'mm','cm','m','in'}
        else:
            raise ValueError(f'Unsupported numeric geometry field: {self.field}')
        if self.unit not in allowed:
            raise ValueError(f'Unit {self.unit} is not valid for {self.field}')
        return self


class CSVImportPreset(StrictModel):
    schema_version: Literal[1]
    name: str = Field(min_length=1,max_length=120)
    delimiter: Literal[',',';','\t'] = ','
    decimal_mark: Literal['.',','] = '.'
    # Required: BikeCAD's upper-tangent seat angle must not be silently read as this chord.
    seat_angle_reference: Literal['bb_to_seat_top_chord']
    columns: dict[str,ColumnBinding]
    name_column: str | None = None

    @field_validator('schema_version', mode='before')
    @classmethod
    def strict_version(cls,value):
        if type(value) is not int or value != 1: raise ValueError('Preset schema_version must be integer 1')
        return value

    @model_validator(mode='after')
    def valid_mapping(self):
        if not self.name.strip(): raise ValueError('Preset name must not be blank')
        if any(not col.strip() for col in self.columns): raise ValueError('Column names must not be blank')
        targets=[binding.field for binding in self.columns.values()]
        if len(set(targets))!=len(targets): raise ValueError('Multiple input columns target the same field')
        missing=REQUIRED_GEOMETRY-set(targets)
        if missing: raise ValueError(f'Missing core geometry mappings: {sorted(missing)}')
        if self.name_column is not None and (not self.name_column.strip() or self.name_column in self.columns):
            raise ValueError('name_column must name a separate, nonblank text column')
        return self


def preset_json(preset: CSVImportPreset):
    return json.dumps(preset.model_dump(mode='json'),sort_keys=True,separators=(',',':'),ensure_ascii=False)


def preset_id(preset: CSVImportPreset):
    return hashlib.sha256(preset_json(preset).encode('utf-8')).hexdigest()


def preset_root():
    if os.environ.get('BIKECRAFT_PRESET_DIR'):
        return Path(os.environ['BIKECRAFT_PRESET_DIR']).expanduser().resolve()
    return Path(os.environ.get('BIKECRAFT_OUTPUT_DIR','build/bikecraft')).expanduser().resolve()/'presets'


def load_preset(identifier: str, *, root: Path | None = None):
    if not re.fullmatch(r'[0-9a-f]{64}',identifier): raise ValueError('Preset ID must be a SHA-256 hex string')
    root=(root or preset_root()).resolve()
    path=root/(identifier+'.json')
    if path.is_symlink(): raise ValueError('Preset symlinks are not supported')
    try: payload=json.loads(path.read_text())
    except FileNotFoundError as exc: raise ValueError(f'Preset not found: {identifier}') from exc
    preset=CSVImportPreset.model_validate(payload)
    if preset_id(preset)!=identifier: raise ValueError('Preset content does not match its ID')
    return preset


def save_preset(preset: CSVImportPreset, *, root: Path | None = None):
    root=(root or preset_root()).resolve(); root.mkdir(parents=True,exist_ok=True)
    identifier=preset_id(preset); destination=root/(identifier+'.json')
    # Publish an already-written file atomically; never overwrite a conflicting preset.
    with tempfile.NamedTemporaryFile(mode='w',encoding='utf-8',dir=root,delete=False,prefix='.preset-') as stream:
        temporary=Path(stream.name)
        try: stream.write(preset_json(preset)+'\n')
        except BaseException:
            temporary.unlink(missing_ok=True)
            raise
    created=True
    try:
        try: os.link(temporary,destination)
        except FileExistsError:
            created=False
            load_preset(identifier,root=root)
    finally:
        temporary.unlink(missing_ok=True)
    return {'id':identifier,'name':preset.name,'created':created,'path':str(destination)}


def list_presets(*, root: Path | None = None):
    root=(root or preset_root()).resolve(); presets=[]; errors=[]
    for path in sorted(root.glob('*.json')):
        try:
            preset=load_preset(path.stem,root=root)
            presets.append({'id':path.stem,'name':preset.name,'preset':preset.model_dump()})
        except (ValueError,OSError) as exc:
            errors.append({'file':path.name,'error':str(exc)})
    return {'presets':presets,'errors':errors}


def parse_number(text: str, decimal_mark: str):
    text=text.strip()
    mark=re.escape(decimal_mark)
    if not re.fullmatch(rf'[+-]?(?:[0-9]+(?:{mark}[0-9]*)?|{mark}[0-9]+)(?:[eE][+-]?[0-9]+)?',text):
        raise ValueError('Expected a bare decimal number; unit suffixes and thousands separators are unsupported')
    number=float(text.replace(decimal_mark,'.'))
    if not math.isfinite(number): raise ValueError('Value must be finite')
    return number


def import_with_preset(csv_text: str, preset: CSVImportPreset, rows: list[RowIndex] | None = None):
    if len(csv_text.encode('utf-8'))>1_000_000: raise ValueError('CSV exceeds 1 MB limit')
    if rows is not None:
        if not rows or len(rows)>MAX_BATCH_ROWS: raise ValueError('Select between 1 and 100 rows')
        if any(type(row) is not int or row<0 for row in rows): raise ValueError('Row indices must be nonnegative integers')
        if len(set(rows))!=len(rows): raise ValueError('Duplicate row selections are not supported')
    text=csv_text.removeprefix('\ufeff')
    reader=csv.DictReader(io.StringIO(text),delimiter=preset.delimiter,strict=True)
    try:
        headers=reader.fieldnames or []
        if len(set(headers))!=len(headers): raise ValueError('Duplicate CSV column names')
        required=set(preset.columns)
        if preset.name_column: required.add(preset.name_column)
        missing=required-set(headers)
        if missing: raise ValueError(f'Mapped columns absent from CSV: {sorted(missing)}')
        selected={}; requested=set(rows) if rows is not None else None
        for row,record in enumerate(reader):
            if requested is not None and row not in requested: continue
            if len(selected)>=MAX_BATCH_ROWS: raise ValueError('More than 100 rows; select a smaller batch')
            if None in record or any(value is None for value in record.values()):
                raise ValueError(f'Row {row}: cell count does not match header')
            selected[row]=record
            if requested is not None and len(selected)==len(requested): break
    except csv.Error as exc:
        raise ValueError(f'Malformed CSV: {exc}') from exc
    if requested is not None and requested-set(selected):
        raise ValueError(f'Selected rows do not exist: {sorted(requested-set(selected))}')
    if not selected: raise ValueError('CSV contains no selected data rows')
    digest=hashlib.sha256(csv_text.encode('utf-8')).hexdigest(); identifier=preset_id(preset)
    results=[]
    for row in rows if rows is not None else selected:
        record=selected[row]; values={}; evidence={}
        for column,binding in preset.columns.items():
            try: number=parse_number(record[column],preset.decimal_mark)*UNIT_FACTORS[binding.unit]
            except ValueError as exc: raise ValueError(f'Row {row}, column {column}: {exc}') from exc
            values[binding.field]=number
            target_unit='deg' if binding.field in ANGLE_FIELDS else 'mm'
            evidence[binding.field]=FieldEvidence(basis='imported',
                reference=f'csv-sha256:{digest};row={row};column={column};preset-sha256:{identifier}',
                note=f'Input {record[column]!r} in {binding.unit}; normalized to {target_unit}.')
        values['source_id']='user-csv'
        values['name']=record[preset.name_column].strip() if preset.name_column else f'Imported CSV geometry — row {row}'
        if not values['name']: raise ValueError(f'Row {row}: name is empty')
        if preset.name_column:
            evidence['name']=FieldEvidence(basis='imported',reference=f'csv-sha256:{digest};row={row};column={preset.name_column};preset-sha256:{identifier}')
        try: geometry=FrameSpec.model_validate(values)
        except ValueError as exc: raise ValueError(f'Row {row}: invalid frame geometry: {exc}') from exc
        document=from_geometry(geometry,origin_format='tabular_csv',evidence=evidence)
        results.append({'row':row,'document':document.model_dump(),
                        'assumed_fields':sorted(k for k,v in document.evidence.items() if v.basis=='assumed')})
    return {'preset_id':identifier,'csv_sha256':digest,'results':results,
            'ignored_columns':sorted(set(headers)-required),'units':{'length':'mm','angle':'deg'},
            'warnings':['Tabular import only; this is not a BCAD parser.',
                        'Seat angle mapping must represent the BB-to-seat-top chord, not the upper tangent.',
                        'Assumed fields remain demonstration defaults and require review.']}
