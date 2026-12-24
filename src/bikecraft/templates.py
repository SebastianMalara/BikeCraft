"""Independent reference implementation of project template composition."""
from typing import Literal, get_args

from .appearance import Appearance
from .assembly import AssemblyDocument, load_project, resolve_assembly
from .core_contract import ContractModel
from .geometry import solve
from .rider import RiderConfiguration

TemplateKind = Literal['project', 'geometry', 'components', 'dimensions', 'notes', 'appearance', 'rider']
TEMPLATE_KINDS = get_args(TemplateKind)
IDENTITY = {'name', 'source_id'}
ASSEMBLY_CONTEXT = {'assembly_version', 'frame', 'mass_properties'}


class Template(ContractModel):
    template_version: Literal[1]
    kind: TemplateKind
    data: object


def drawing_group(frame, notes):
    return [row for row in frame.get('drawing_annotations', []) if (row['kind'] == 'note') == notes]


def extract(document, kind):
    document = load_project(document).model_dump(mode='json')
    frame = document.get('frame', document)
    if kind == 'project':
        data = document
    elif kind == 'geometry':
        data = {field: {key: value for key, value in frame[field].items() if key not in IDENTITY}
                for field in ('geometry', 'evidence')}
    elif kind == 'components':
        if 'assembly_version' not in document:
            raise ValueError('Component templates require an assembly')
        data = {key: value for key, value in document.items() if key not in ASSEMBLY_CONTEXT}
    elif kind == 'appearance':
        data = frame.get('appearance', {})
    elif kind == 'rider':
        if 'assembly_version' not in document:
            raise ValueError('Rider templates require an assembly')
        data = document.get('rider')
    else:
        data = drawing_group(frame, kind == 'notes')
    return {'template': {'template_version': 1, 'kind': kind, 'data': data}}


def apply(document, raw):
    template = Template.model_validate(raw)
    data, kind = template.data, template.kind
    document = load_project(document).model_dump(mode='json')
    frame = document.get('frame', document)
    if kind == 'project':
        if not isinstance(data, dict) or not data.keys() & {'schema_version', 'assembly_version'}:
            raise ValueError('Expected a versioned project template')
        document = data
    elif kind == 'geometry':
        if not isinstance(data, dict) or data.keys() != {'geometry', 'evidence'}:
            raise ValueError('Invalid geometry template')
        previous = frame['geometry']
        for field, values in data.items():
            if not isinstance(values, dict) or values.keys() & IDENTITY:
                raise ValueError('Geometry templates preserve project identity')
            frame[field] = {**values, **{key: value for key, value in frame[field].items() if key in IDENTITY}}
        candidate = load_project(frame).model_dump(mode='json')['geometry']
        if candidate.keys() - IDENTITY != data['geometry'].keys():
            raise ValueError('Expected a complete geometry template')
        constraints = frame['constraints']
        if ((constraints['frame_locked']
                and {**previous, 'member_materials': None} != {**candidate, 'member_materials': None})
                or any(previous[key] != candidate[key] for key in constraints['locked_fields'])):
            raise ValueError('Geometry template changes locked dimensions')
    elif kind == 'components':
        if not isinstance(data, dict) or 'wheels' not in data or data.keys() & ASSEMBLY_CONTEXT:
            raise ValueError('Invalid component template')
        document = {**data, 'assembly_version': 1, 'frame': frame,
                    'mass_properties': document.get('mass_properties')}
    elif kind == 'appearance':
        frame['appearance'] = Appearance.model_validate(data).model_dump(mode='json')
    elif kind == 'rider':
        if 'assembly_version' not in document:
            raise ValueError('Rider templates require an assembly')
        if data is None:
            document.pop('rider', None)
        else:
            document['rider'] = RiderConfiguration.model_validate(data).model_dump(mode='json')
    else:
        notes = kind == 'notes'
        if not isinstance(data, list) or any(
                not isinstance(row, dict) or (row.get('kind') == 'note') != notes for row in data):
            raise ValueError('Wrong annotation type for template')
        frame['drawing_annotations'] = drawing_group(frame, not notes) + data
    model = load_project(document)
    if kind in {'project', 'geometry', 'components'}:
        if isinstance(model, AssemblyDocument):
            resolve_assembly(model)
        else:
            solve(model.geometry)
    return {'document': model.model_dump(mode='json')}
