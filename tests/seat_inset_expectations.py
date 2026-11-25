"""Expected normalization of the legacy fixtures that omit the seat collar allowance."""
from copy import deepcopy


def with_default_seat_inset(frame):
    # docs/specs/miter-templates.md reserves 40 mm above the joint when the
    # document omits the field. Only that value and its assumed evidence are added.
    expected = deepcopy(frame)
    assert 'seat_joint_inset' not in expected['geometry']
    assert 'seat_joint_inset' not in expected['evidence']
    expected['geometry']['seat_joint_inset'] = 40
    expected['evidence']['seat_joint_inset'] = {
        'basis': 'assumed',
        'note': 'Demonstration default; not a measured dimension.',
        'reference': None,
    }
    return expected


def with_study_seat_inset(study):
    if 'document' in study:
        return {**study, 'document': with_default_seat_inset(study['document'])}
    assembly = study['reference_assembly']
    return {**study, 'reference_assembly': {**assembly, 'frame': with_default_seat_inset(assembly['frame'])}}
