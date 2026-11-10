"""Host entry point for nominal connectivity of projects and saved studies."""

from typing import Literal

from . import native_runtime
from .core_contract import ConnectivityKind


HostConnectivityKind = Literal[ConnectivityKind, 'beam', 'graph']


def query_project_connectivity(payload):
    document = payload['document']
    if isinstance(document, dict) and document.get('graph_version') == 1 and document.get('kind') == 'graph':
        if 'kind' in payload and payload['kind'] != 'graph':
            raise ValueError('Requested connectivity kind does not match the saved graph')
        if 'configuration' in payload or 'handlebar_deg' in payload:
            raise ValueError('Saved graphs already contain their datums and joints; remove overrides')
        from .general_graph import graph_connectivity
        graph = graph_connectivity(document)
        return {'kind': 'graph', 'state': 'available', 'graph': graph,
                'nominal_graph': graph}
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
    result = {'kind': kind, 'state': 'unavailable' if graph is None else 'available', 'graph': graph}
    if kind in ('tandem', 'bakfiets', 'power_unit'):
        # Reuse the core composer that produced the saved study's graph, so
        # the common view has one implementation for native and host channels.
        core_payload = {'document': document['document'], 'kind': kind}
        for key in ('configuration', 'handlebar_deg'):
            if key in document:
                core_payload[key] = document[key]
        projected = native_runtime.run('project.connectivity', core_payload)
        if projected.get('graph') != graph:
            raise ValueError('Common graph does not match the resolved study graph')
        result['nominal_graph'] = projected.get('nominal_graph')
    elif kind == 'beam':
        from .nominal_graph import beam_nominal_graph
        result['nominal_graph'] = beam_nominal_graph(solved)
    return result
