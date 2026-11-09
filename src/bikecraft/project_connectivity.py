"""Host entry point for nominal connectivity of projects and saved studies."""

from typing import Literal

from . import native_runtime
from .core_contract import ConnectivityKind


HostConnectivityKind = Literal[ConnectivityKind, 'beam']


def query_project_connectivity(payload):
    document = payload['document']
    if not isinstance(document, dict) or 'study_document_version' not in document:
        if 'kind' not in payload:
            raise ValueError('Select a connectivity kind for a frame or assembly document')
        if payload['kind'] == 'beam':
            raise ValueError('Beam connectivity requires a saved beam study')
        return native_runtime.run('project.connectivity', payload)

    kind = document.get('kind')
    if 'kind' in payload and payload['kind'] != kind:
        raise ValueError('Requested connectivity kind does not match the saved study')
    if 'configuration' in payload or 'handlebar_deg' in payload:
        raise ValueError('Saved studies already contain their configuration and pose; remove overrides')

    graph_field = 'frame_connectivity'
    if kind == 'bakfiets':
        from .bakfiets_document import load_bakfiets_document
        _, solved = load_bakfiets_document(document)
    elif kind == 'tandem':
        from .tandem_document import load_tandem_document
        _, solved = load_tandem_document(document)
    elif kind == 'power_unit':
        from .power_unit_document import load_power_unit_document
        _, solved = load_power_unit_document(document)
    elif kind == 'beam':
        from .beam_study import load_beam_document
        _, solved = load_beam_document(document)
        graph_field = 'connectivity'
    else:
        raise ValueError('Expected a saved bakfiets, tandem, power_unit or beam study')

    if graph_field not in solved:
        raise ValueError('Study connectivity requires a native core with frame connectivity support')
    graph = solved[graph_field]
    return {'kind': kind, 'state': 'unavailable' if graph is None else 'available', 'graph': graph}
