"""Read .bcad Java properties files as data and reconstruct supported frame controls."""
import hashlib
import math
import re
from xml.etree import ElementTree as ET

from .diagnostics import PublicInputError
from . import native_runtime
from .specifications import FieldEvidence

MAX_BYTES = 500_000
JAVA_DTD = re.compile(r"""<!DOCTYPE\s+properties\s+SYSTEM\s+(?:"http://java\.sun\.com/dtd/properties\.dtd"|'http://java\.sun\.com/dtd/properties\.dtd')\s*>""")
FORBIDDEN = re.compile(r'<!\s*(?:DOCTYPE|ENTITY)\b', re.I)
ENCODING = re.compile(r"""^<\?xml\b[^?]*\bencoding\s*=\s*["']([^"']+)["']""", re.I)
NUMBER = re.compile(r'[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[Ee][+-]?[0-9]+)?', re.ASCII)
FRONT_STYLE = 'Top tube front center measure style'
HEAD_TUBE = 'Head tube length textfield'
FRONT_PAIR_WARNING = 'La coppia di quote anteriori è incompleta o non supportata. Si usano reach e stack del preset.'
FRONT_MODES = {
    0: ('effective_top_tube_angle', (('FCD textfield', 'effective_top_tube', 'mm'),
                                     ('Top tube angle textfield', 'top_tube_angle', 'deg'))),
    1: ('front_center_head_length', (('FCD textfield', 'front_center', 'mm'),
                                     ('Head tube length textfield', 'head_length', 'mm'))),
    3: ('reach_stack', (('FCD textfield', 'reach', 'mm'), ('Stack', 'stack', 'mm'))),
}


def read_properties(text):
    if not isinstance(text, str):
        raise PublicInputError('Seleziona un file .bcad di testo.')
    encoded = text.encode('utf-8')
    if not 0 < len(encoded) <= MAX_BYTES:
        raise PublicInputError('Il file .bcad deve avere una dimensione fra 1 byte e 500 kB.')
    text = text.removeprefix('\ufeff')
    encoding = ENCODING.match(text)
    if encoding and encoding[1].lower() not in {'utf-8', 'utf8'}:
        raise PublicInputError('Il file .bcad deve essere codificato in UTF-8.')
    without_dtd = JAVA_DTD.sub('', text, count=1)
    if FORBIDDEN.search(without_dtd) or '\x00' in text:
        raise PublicInputError('Dichiarazione XML .bcad non supportata.')
    try:
        root = ET.fromstring(without_dtd)
    except (ET.ParseError, RecursionError) as exc:
        raise PublicInputError('File .bcad XML non valido.') from exc
    if root.tag != 'properties' or set(root.attrib) - {'version'} or (root.text or '').strip():
        raise PublicInputError('Il file .bcad deve contenere proprietà Java XML.')
    properties = {}
    comment = False
    for child in root:
        if len(child) or (child.tail or '').strip():
            raise PublicInputError('Proprietà XML .bcad non valida.')
        if child.tag == 'comment' and not child.attrib and not comment and not properties:
            comment = True
            continue
        if child.tag != 'entry' or set(child.attrib) != {'key'}:
            raise PublicInputError('Proprietà XML .bcad non valida.')
        key = child.attrib['key']
        if not key or key in properties:
            raise PublicInputError('Il file .bcad contiene proprietà vuote o duplicate.')
        properties[key] = (child.text or '').strip()
    return properties, hashlib.sha256(encoded).hexdigest()


def numeric(properties, key):
    text = properties[key]
    if len(text) > 50 or not NUMBER.fullmatch(text) or not math.isfinite(value := float(text)):
        raise PublicInputError(f'Valore numerico .bcad non valido per «{key}».')
    return value


def import_bcad(text, preset, name=None, *, run=native_runtime.run):
    properties, digest = read_properties(text)
    base = run('project.new', {'preset': preset, 'name': 'Progetto .bcad' if name is None else name})['document']
    geometry = base['geometry']
    changes = {}
    values = {}
    mapped = []
    warnings = []
    evidence = dict(base['evidence'])
    reference = f'bcad-sha256:{digest}'

    def take(key, field, unit='mm', *, destination=changes, selector=None, transform=None, label=None,
             computed=None):
        if key not in properties:
            return
        source_value = numeric(properties, key) if computed is None else computed
        mapped.append({'key':key, 'field':label or field, 'value':source_value, 'unit':unit})
        destination[field] = source_value if transform is None else transform(source_value)
        target = field if field in geometry else None
        if target:
            source = reference + ';property=' + key
            if selector:
                source += ';selector=' + selector
            basis = 'imported' if transform is None else 'assumed'
            note = '' if transform is None else 'Calculated from source outer diameter and assumed preset bead-seat diameter.'
            evidence[target] = FieldEvidence(basis=basis, reference=source, note=note).model_dump(mode='json')

    take('Head angle', 'head_angle', 'deg')
    if properties.get('CS measure style') == '0':
        take('CS textfield', 'chainstay', selector='CS measure style=0')
    elif 'CS textfield' in properties:
        warnings.append('La modalità del carro nel file non è convertita. Si usa la lunghezza del preset.')
    if properties.get('ST measure style') == '1':
        take('Seat tube length', 'seat_length', selector='ST measure style=1')
        if 'Seat tube length' in properties:
            warnings.append('La quota del piantone indica la sommità fisica. Il risalto sopra il giunto viene dal preset BikeCraft.')
    elif 'Seat tube length' in properties:
        warnings.append('La quota del piantone nel file non è centro–sommità. Si usa la lunghezza del preset.')
    if 'Seat angle' in properties:
        warnings.append('L’angolo del piantone resta quello del preset. Il file può riferirlo al reggisella anziché alla corda.')

    for side in ('front', 'rear'):
        key = f'Wheel diameter {side}'
        if key in properties:
            bsd = geometry[f'{side}_bsd']
            take(key, f'{side}_tire_height', transform=lambda diameter: (diameter-bsd)/2,
                 label=f'{side}_outer_diameter')
    take('Wheel width rear', 'rear_tire_width')
    if any(key in properties for key in ('Wheel diameter front','Wheel diameter rear')):
        warnings.append('Il diametro esterno delle ruote viene dal file. Il diametro del cerchio viene dal preset.')

    # The parts that set the front axle. What the file does not give, or gives outside
    # the solver's limits, stays the preset's.
    def optional(key):
        try:
            return numeric(properties, key) if key in properties else None
        except PublicInputError:
            return None

    mode_value = properties.get(FRONT_STYLE, '')
    front = FRONT_MODES.get(int(mode_value)) if mode_value in {'0','1','3'} else None
    if front and not all(key in properties for key, _, _ in front[1]):
        front = None
    front_centre = front is not None and mode_value == '1'
    # Front centre mode already reads the head tube, and refuses one that is no number.
    head = numeric(properties, HEAD_TUBE) if front_centre else optional(HEAD_TUBE)
    if head is not None and not (30 < head < 400
                                 and head > geometry['top_joint_inset'] + geometry['down_joint_inset']):
        head = None
    if head is not None and not front_centre:
        take(HEAD_TUBE, 'head_length')
    lower = optional('Lower stack height')
    if lower is not None and not 0 <= lower < 50:
        lower = None
    if lower is not None:
        take('Lower stack height', 'lower_headset_stack')
    # BikeCAD keeps one pair per fork type: L along the steerer, R the rake.
    fork_type = properties.get('Fork type', '')
    fork = None
    if fork_type in {'0','1','2'} and properties.get(f'ForkLengthMeasurement{fork_type}') == '1':
        along, rake = optional(f'FORK{fork_type}L'), optional(f'FORK{fork_type}R')
        if along is not None and rake is not None and along > 0:
            length = math.sqrt(along*along + rake*rake)
            if 200 < length < 700 and 0 <= rake < 100 and rake < length:
                fork = (along, rake)
                selector = f'Fork type={fork_type}'
                take(f'FORK{fork_type}L', 'fork_length', selector=selector, computed=length)
                take(f'FORK{fork_type}R', 'fork_offset', selector=selector)

    mode = 'reach_stack'
    if front:
        mode, fields = front
        for key, field, unit in fields:
            if key == HEAD_TUBE and head is None:
                values[field] = geometry[field]
                continue
            take(key, field, unit, destination=values, selector=f'{FRONT_STYLE}={mode_value}')
    else:
        values.update(reach=geometry['reach'], stack=geometry['stack'])
        if FRONT_STYLE in properties or 'FCD textfield' in properties:
            warnings.append(FRONT_PAIR_WARNING)

    bb_style = properties.get('BB measure style')
    if bb_style == '0':
        take('BB textfield', 'bb_drop', destination=values, selector='BB measure style=0')
    elif bb_style == '1':
        take('BB textfield', 'bb_height', destination=values, selector='BB measure style=1')
    elif 'BB textfield' in properties:
        warnings.append('La modalità del movimento centrale nel file non è convertita. Si usa il BB drop del preset.')

    if not mapped:
        raise PublicInputError('Il file .bcad non contiene quote telaio riconosciute.')

    # Front centre mode names no stack: with the file's own parts, equal wheels and a
    # known drop, the stack that keeps the bike level follows from them.
    parts_read = head is not None and lower is not None and fork is not None
    stack_computed = False
    if mode == 'front_center_head_length':
        radius = {side: geometry[f'{side}_bsd']/2 + changes.get(f'{side}_tire_height', geometry[f'{side}_tire_height'])
                  for side in ('front', 'rear')}
        drop = values.get('bb_drop')
        if drop is None and 'bb_height' in values:
            drop = radius['rear'] - values['bb_height']
        if not abs(radius['front'] - radius['rear']) < 1e-6:
            drop = None
        # BikeCAD's front centre is the straight line to the front hub (it names the
        # horizontal one apart); BikeCraft holds the horizontal one.
        straight = values['front_center']
        if drop is not None and straight > abs(drop):
            values['front_center'] = math.sqrt(straight*straight - drop*drop)
            next(row for row in mapped if row['field'] == 'front_center')['value'] = values['front_center']
        else:
            drop = None  # nothing further is derived from a front centre that was not converted
            warnings.append('L’avancentro del file è misurato in linea retta e qui non si può convertire in orizzontale: '
                            'controlla Reach e avancentro.')
            next(row for row in mapped if row['field'] == 'front_center')['field'] = 'front_center_straight'
        if drop is not None and parts_read:
            angle = math.radians(changes.get('head_angle', geometry['head_angle']))
            stack = drop + (head + lower + fork[0])*math.sin(angle) - fork[1]*math.cos(angle)
            if 200 < stack < 1000:
                changes['stack'] = stack
                stack_computed = True
    if fork is not None and fork_type == '1':
        warnings.append('Forcella ammortizzata: lunghezza presa dal file, senza togliere il sag.')
    if not parts_read:
        warnings.append('Forcella, serie sterzo o tubo sterzo del file non sono stati letti del tutto. '
                        'Si usano i valori del preset: controllali.')
    if mode == 'front_center_head_length' and not stack_computed:
        warnings.append('Lo stack non si può ricavare da questo file: si usa quello del preset, controllalo.')

    document = run('project.geometry', {'document':base, 'changes':changes, 'mode':mode, 'values':values})['document']
    document['origin_format'] = 'bikecad_bcad'
    document['geometry']['source_id'] = 'user-bcad'
    document['evidence'].update(evidence)
    document['evidence']['source_id'] = FieldEvidence(basis='imported', reference=reference).model_dump(mode='json')
    version = properties.get('Version', '')
    if not re.fullmatch(r'[0-9]{1,3}(?:\.[0-9]{1,4}){0,2}', version):
        version = None
    derived = {'effective_top_tube_angle':['reach','stack'],
               'front_center_head_length':['reach']}.get(mode, [])
    if stack_computed:
        derived = [*derived, 'stack']
    if 'bb_height' in values:
        derived = [*derived, 'bb_drop']
    for field in derived:
        document['evidence'][field] = FieldEvidence(basis='assumed', reference=reference,
            note='Solved from source controls and preset assumptions.').model_dump(mode='json')
    warnings.append('Tubi sagomati, componenti e dettagli grafici del file restano fuori da questa importazione.')
    if derived:
        warnings.append('Alcune quote vengono ricalcolate dalle modalità importate usando il preset.')
    return {'document':document, 'source_version':version, 'bcad_sha256':digest, 'preset':preset, 'mapped_fields':mapped,
            'assumed_fields':sorted(key for key,item in document['evidence'].items() if item['basis']=='assumed'),
            'ignored_count':len(properties) - len({item['key'] for item in mapped}),
            'warnings':warnings}
