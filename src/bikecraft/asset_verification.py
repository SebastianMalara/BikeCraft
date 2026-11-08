"""Verify declared STEP asset provenance without executing or importing a file.

This checks byte integrity, an unambiguous millimetre declaration and the
structure of supplied provenance. It does not parse CAD geometry, confirm the
identity of a rights holder, or establish that a model matches a vendor part.
"""
import hashlib
import re
from pathlib import Path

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
                raise ValueError('Unterminated STEP comment')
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
                raise ValueError('Unterminated STEP string')
            out.extend(b"''")
        else:
            out.append(data[i]); i += 1
    return bytes(out)


def verify_asset_bytes(data: bytes, metadata: dict, *, standalone=False) -> dict:
    asset = AssetProvenance.model_validate(metadata)
    if not isinstance(data, bytes) or not 0 < len(data) <= MAX_ASSET_BYTES:
        raise ValueError('STEP file must be nonempty and at most 16 MiB')
    digest = hashlib.sha256(data).hexdigest()
    if digest != asset.sha256:
        raise ValueError('STEP file SHA-256 does not match the declared asset')
    normalized = data.upper()
    if not normalized.lstrip().startswith(b'ISO-10303-21;') or b'FILE_SCHEMA' not in normalized or b'END-ISO-10303-21;' not in normalized:
        raise ValueError('Expected a STEP Part 21 file with FILE_SCHEMA')
    # Strip comments and quoted labels before examining entity declarations;
    # a unit-looking string is not a unit declaration. This deliberately
    # supports a conservative subset of STEP unit contexts, not conversion units.
    text = _without_comments_and_strings(normalized)
    sections = re.fullmatch(rb'\s*ISO-10303-21;\s*HEADER;(.*?)ENDSEC;\s*DATA;(.*?)ENDSEC;\s*END-ISO-10303-21;\s*', text, flags=re.DOTALL)
    if not sections or not re.search(rb'\bFILE_SCHEMA\s*\(', sections.group(1)):
        raise ValueError('STEP header, schema or DATA section is missing or unsupported')
    entities = {}
    for record in sections.group(2).split(b';'):
        if not record.strip():
            continue
        match = re.fullmatch(rb'\s*#(\d+)\s*=\s*(.*?)\s*', record, flags=re.DOTALL)
        if not match:
            raise ValueError('Unsupported STEP DATA record')
        identifier, definition = match.groups()
        if identifier in entities:
            raise ValueError('STEP contains duplicate entity identifiers')
        if standalone and re.search(
            rb'\b(?:EXTERNAL_SOURCE|EXTERNALLY_DEFINED_\w+|DOCUMENT_FILE|DOCUMENT_REFERENCE)\s*\(',
            definition,
        ):
            raise ValueError('An imported STEP must be self-contained.')
        entities[identifier] = definition
    length_units = [(identifier, definition) for identifier, definition in entities.items()
                    if re.search(rb'\bLENGTH_UNIT\s*\(', definition)]
    contexts = [m.group(1) for definition in entities.values()
                for m in re.finditer(rb'\bGLOBAL_UNIT_ASSIGNED_CONTEXT\s*\(\s*\(([^)]*)\)\s*\)', definition)]
    if (len(length_units) != 1 or not contexts or
        (len(re.findall(rb'\bSI_UNIT\s*\(', length_units[0][1])) != 1 or
         b'CONVERSION_BASED_UNIT' in length_units[0][1] or
         not re.search(rb'SI_UNIT\s*\(\s*\.MILLI\.\s*,\s*\.METRE\.\s*\)', length_units[0][1])) or
        any(length_units[0][0] not in re.findall(rb'#(\d+)', context) or
            any(ref not in entities or not re.search(rb'\b(?:LENGTH_UNIT|PLANE_ANGLE_UNIT|SOLID_ANGLE_UNIT)\s*\(', entities[ref])
                for ref in re.findall(rb'#(\d+)', context)) for context in contexts)):
        raise ValueError('STEP length unit is missing, ambiguous or not SI millimetres')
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
