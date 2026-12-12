"""Keep partial-model warnings with both STEP backends, before readback."""
import re


def mark_partial_step(path, omitted):
    if not omitted:
        return
    if not isinstance(omitted, list) or not all(isinstance(key, str) and re.fullmatch('[a-z0-9_]+', key) for key in omitted):
        raise ValueError('Invalid STEP omission identifiers.')
    data = path.read_bytes()
    header = b'HEADER;'
    at = data.index(header) + len(header)
    note = b'\n/* Partial model. Omitted: ' + ', '.join(omitted).encode('ascii') + b' */'
    path.write_bytes(data[:at] + note + data[at:])
