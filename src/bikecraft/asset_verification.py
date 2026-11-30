"""Verify declared STEP asset provenance without executing or importing a file.

This checks byte integrity, an unambiguous millimetre declaration and the
structure of supplied provenance. It does not parse CAD geometry, confirm the
identity of a rights holder, or establish that a model matches a vendor part.
"""
import hashlib
import re
from pathlib import Path

from .diagnostics import PublicInputError
from .catalog_schema import AssetProvenance

MAX_ASSET_BYTES = 16 * 1024 * 1024


def _without_comments_and_strings(data: bytes) -> bytes:
    """Strip STEP comments and quoted strings in lexical order, rejecting truncation."""
    out = bytearray()
    i = 0
    while i < len(data):
        if data[i:i+2] == b'/*':
            end = data.find(b'*/', i+2)
            if end < 0:
                raise PublicInputError('Unterminated STEP comment')
            out.extend(b' '); i = end+2
        elif data[i:i+1] == b"'":
            i += 1
            while i < len(data):
                if data[i:i+1] == b"'":
                    if data[i+1:i+2] == b"'":
                        i += 2; continue
                    i += 1; break
                i += 1
            else:
                raise PublicInputError('Unterminated STEP string')
            out.extend(b"''")
        else:
            out.append(data[i]); i += 1
    return bytes(out)


_UNIT_REF = rb'#([1-9]\d*)'
_UNIT_LIST = rb'#[1-9]\d*(?:\s*,\s*#[1-9]\d*)*'
_CONTEXT = re.compile(rb'\bGLOBAL_UNIT_ASSIGNED_CONTEXT\s*\(\s*\(\s*(' + _UNIT_LIST + rb')\s*\)\s*\)')
_LENGTH_UNIT = rb'\bLENGTH_UNIT\s*\('
_SI_METRE = re.compile(rb'\bSI_UNIT\s*\(\s*(\.MILLI\.|\$)\s*,\s*\.METRE\.\s*\)')
_UNIT_TYPE = rb'\b(?:LENGTH_UNIT|PLANE_ANGLE_UNIT|SOLID_ANGLE_UNIT)\s*\('
_REFERENCE = re.compile(rb'#(\d+)')
_CONTEXT_COMPONENT = rb'[A-Z][A-Z0-9_]*\s*\((?:[^()]|\([^()]*\))*\)'
_CONTEXT_ENTITY = re.compile(rb'\(\s*(?:' + _CONTEXT_COMPONENT + rb'\s*)+\)')
_UV_CONTEXT = re.compile(rb"\(\s*GEOMETRIC_REPRESENTATION_CONTEXT\s*\(\s*2\s*\)\s*"
                         rb"PARAMETRIC_REPRESENTATION_CONTEXT\s*\(\s*\)\s*"
                         rb"REPRESENTATION_CONTEXT\s*\(\s*''\s*,\s*''\s*\)\s*\)")
_DEFINITIONAL_REP = re.compile(rb"DEFINITIONAL_REPRESENTATION\s*\(\s*''\s*,\s*\(\s*("
                               + _UNIT_LIST + rb")\s*\)\s*,\s*" + _UNIT_REF + rb"\s*\)")


def _has_millimetre_contexts(entities: dict[bytes, bytes]) -> bool:
    length_units = {key: value for key, value in entities.items() if re.search(_LENGTH_UNIT, value)}
    millimetres = []
    for key, definition in length_units.items():
        match = _SI_METRE.search(definition)
        if (not match or len(re.findall(rb'\bSI_UNIT\s*\(', definition)) != 1
                or len(re.findall(_LENGTH_UNIT, definition)) != 1 or b'CONVERSION_BASED_UNIT' in definition):
            return False
        if match[1] == b'.MILLI.':
            millimetres.append(key)
    if len(millimetres) != 1:
        return False
    millimetre, = millimetres

    found = False
    parametric_contexts = set()
    for key, definition in entities.items():
        if b'GLOBAL_UNIT_ASSIGNED_CONTEXT' not in definition and b'GEOMETRIC_REPRESENTATION_CONTEXT' not in definition:
            continue
        if not _CONTEXT_ENTITY.fullmatch(definition):
            return False
        components = re.findall(_CONTEXT_COMPONENT, definition)
        assignments = [item for item in components if item.startswith(b'GLOBAL_UNIT_ASSIGNED_CONTEXT')]
        geometric = any(item.startswith(b'GEOMETRIC_REPRESENTATION_CONTEXT') for item in components)
        if _UV_CONTEXT.fullmatch(definition):
            parametric_contexts.add(key)
            continue
        if len(assignments) > 1 or (geometric and not assignments):
            return False
        for assignment in assignments:
            match = _CONTEXT.fullmatch(assignment)
            if not match:
                return False
            refs = _REFERENCE.findall(match[1])
            if (len(refs) != len(set(refs)) or set(refs) & length_units.keys() != {millimetre}
                    or any(len(re.findall(_UNIT_TYPE, entities.get(ref, b''))) != 1 for ref in refs)):
                return False
            found = True

    # STEP pcurves use surface parameters in a separate 2D context. Only a
    # definitional representation may reference that unitless context.
    if parametric_contexts:
        for definition in entities.values():
            refs = parametric_contexts.intersection(_REFERENCE.findall(definition))
            if refs:
                rep = _DEFINITIONAL_REP.fullmatch(definition)
                if not rep or refs != {rep[2]} or refs.intersection(_REFERENCE.findall(rep[1])):
                    return False

    # A secondary SI metre can be part of a derived property unit (e.g. kg/m³).
    # It must have no other uses, and the property chain must actually be used.
    extra = length_units.keys() - {millimetre}
    return found and (not extra or _only_derived_measure_units(entities, extra))


def _only_derived_measure_units(entities: dict[bytes, bytes], extra: set[bytes]) -> bool:
    users: dict[bytes, set[bytes]] = {}
    for key, definition in entities.items():
        for ref in _REFERENCE.findall(definition):
            if ref.startswith(b'0'):
                return False
            users.setdefault(ref, set()).add(key)
    real = rb'[+-]?\d+(?:\.\d*)?(?:E[+-]?\d+)?'
    element = re.compile(rb'DERIVED_UNIT_ELEMENT\s*\(\s*' + _UNIT_REF + rb'\s*,\s*' + real + rb'\s*\)')
    derived = re.compile(rb'DERIVED_UNIT\s*\(\s*\(\s*(' + _UNIT_LIST + rb')\s*\)\s*\)')
    measure = re.compile(
        rb"MEASURE_REPRESENTATION_ITEM\s*\(\s*''\s*,\s*POSITIVE_RATIO_MEASURE\s*\(\s*" + real
        + rb'\s*\)\s*,\s*' + _UNIT_REF + rb'\s*\)'
    )
    for unit in extra:
        if unit not in users:
            return False
        for member in users[unit]:
            match = element.fullmatch(entities[member])
            if not match or match[1] != unit or member not in users:
                return False
            for group in users[member]:
                match = derived.fullmatch(entities[group])
                if not match or group not in users:
                    return False
                refs = _REFERENCE.findall(match[1])
                if len(refs) != len(set(refs)) or any(
                    not element.fullmatch(entities.get(ref, b'')) for ref in refs
                ):
                    return False
                for use in users[group]:
                    match = measure.fullmatch(entities[use])
                    if not match or match[1] != group:
                        return False
    return True


def verify_asset_bytes(data: bytes, metadata: dict, *, standalone=False) -> dict:
    asset = AssetProvenance.model_validate(metadata)
    if not isinstance(data, bytes) or not 0 < len(data) <= MAX_ASSET_BYTES:
        raise PublicInputError('STEP file must be nonempty and at most 16 MiB')
    digest = hashlib.sha256(data).hexdigest()
    if digest != asset.sha256:
        raise PublicInputError('STEP file SHA-256 does not match the declared asset')
    normalized = data.upper()
    if not normalized.lstrip().startswith(b'ISO-10303-21;') or b'FILE_SCHEMA' not in normalized or b'END-ISO-10303-21;' not in normalized:
        raise PublicInputError('Expected a STEP Part 21 file with FILE_SCHEMA')
    # Strip comments and quoted labels before examining entity declarations;
    # a unit-looking string is not a unit declaration. This deliberately
    # supports a conservative subset of STEP unit contexts, not conversion units.
    text = _without_comments_and_strings(normalized)
    sections = re.fullmatch(rb'\s*ISO-10303-21;\s*HEADER;(.*?)ENDSEC;\s*DATA;(.*?)ENDSEC;\s*END-ISO-10303-21;\s*', text, flags=re.DOTALL)
    if not sections or not re.search(rb'\bFILE_SCHEMA\s*\(', sections.group(1)):
        raise PublicInputError('STEP header, schema or DATA section is missing or unsupported')
    entities = {}
    for record in sections.group(2).split(b';'):
        if not record.strip():
            continue
        match = re.fullmatch(rb'\s*#(\d+)\s*=\s*(.*?)\s*', record, flags=re.DOTALL)
        if not match:
            raise PublicInputError('Unsupported STEP DATA record')
        identifier, definition = match.groups()
        if identifier in entities:
            raise PublicInputError('STEP contains duplicate entity identifiers')
        if standalone and re.search(
            rb'\b(?:EXTERNAL_SOURCE|EXTERNALLY_DEFINED_\w+|DOCUMENT_FILE|DOCUMENT_REFERENCE)\s*\(',
            definition,
        ):
            raise PublicInputError('An imported STEP must be self-contained.')
        entities[identifier] = definition
    if not _has_millimetre_contexts(entities):
        raise PublicInputError('STEP length unit is missing, ambiguous or not SI millimetres')
    return {'sha256': digest, 'bytes': len(data), 'unit': 'mm',
            'license_id': asset.license_id, 'rights_source_id': asset.rights_source_id,
            'attribution': asset.attribution, 'datum': asset.datum.model_dump(mode='json'),
            'geometry_verified': False, 'rights_verified': False,
            'scope': 'Byte hash, declared metadata and unambiguous STEP unit only; CAD geometry and rights not independently verified.'}


def verify_asset(path: Path, metadata: dict) -> dict:
    """Local CLI helper. The caller supplies and authorizes the path."""
    with Path(path).open('rb') as stream:
        data = stream.read(MAX_ASSET_BYTES + 1)
    return verify_asset_bytes(data, metadata)
