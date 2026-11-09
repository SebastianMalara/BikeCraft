"""Common nominal view for reports that do not belong to the core composer.

Beam is a host-level portable study. Its report is a declared material graph
with nominal joint nodes and validated virtual plate references; the composer
keeps those node kinds explicit instead of turning them into physical joints.
"""
from collections import defaultdict


def _beam_body(node, modeled):
    if node == 'head_tube':
        candidates = ('Head_tube_PROXY',)
        basis = 'study_proxy'
    elif node == 'bb_shell':
        candidates = ('BB_shell_PROXY',)
        basis = 'study_proxy'
    elif node.startswith('tube:'):
        candidates = ('extra_tube_' + node.removeprefix('tube:').replace('-', '_'),)
        basis = 'declared_extra_tube'
    elif node.startswith('dropout:'):
        side = node.removeprefix('dropout:')
        candidates = ('rear_dropout_' + side,)
        basis = 'declared_virtual_plate'
    elif node.startswith('joint:'):
        return None, 'declared_nominal_joint', 'nominal_joint'
    else:
        raise ValueError(f'Beam graph contains an unsupported node: {node}')
    body = next((candidate for candidate in candidates if candidate in modeled), None)
    if body is None:
        raise ValueError(f'Beam graph node has no verified CAD body: {node}')
    kind = 'virtual_plate' if node.startswith('dropout:') else 'physical'
    return body, basis, kind


def _components(members, connections):
    adjacency = defaultdict(set)
    for edge in connections:
        adjacency[edge['a']].add(edge['b'])
        adjacency[edge['b']].add(edge['a'])
    todo = set(members)
    result = []
    while todo:
        start = min(todo)
        todo.remove(start)
        stack, component = [start], set()
        while stack:
            node = stack.pop()
            component.add(node)
            for other in sorted(adjacency[node]):
                if other in todo:
                    todo.remove(other)
                    stack.append(other)
        result.append(sorted(component))
    return result


def beam_nominal_graph(beam):
    """Compose the saved beam report without inventing material links."""
    graph = beam.get('connectivity')
    if graph is None:
        return None
    connections = [dict(edge) for edge in graph['connections']]
    path = list(graph['head_to_bb_path'])
    nodes = set(path)
    for edge in connections:
        nodes.update((edge['a'], edge['b']))
    modeled = set(beam.get('modeled_bodies', ()))
    members = []
    for node in sorted(nodes):
        body, basis, kind = _beam_body(node, modeled)
        members.append({
            'id': node,
            'cad_body': body,
            'kind': kind,
            'basis': basis,
            'sources': [{'graph': 'beam', 'id': node, 'basis': basis}],
        })
    components = _components([member['id'] for member in members], connections)
    declared = []
    for member in members:
        if member['kind'] != 'nominal_joint':
            continue
        attached = sorted({edge['a'] if edge['b'] == member['id'] else edge['b']
                           for edge in connections
                           if member['id'] in (edge['a'], edge['b'])})
        declared.append({'id': member['id'], 'basis': 'declared_joint',
                         'members': attached})
    return {
        'schema_version': 1,
        'topology': 'beam',
        'members': members,
        'connections': connections,
        'anchors': [],
        'anchor_groups': [],
        'abstract_datums': ['rear_axle'],
        'shared_cad_bodies': [],
        'non_material_proxies': [],
        'declared_joints': declared,
        'paths': [{'name': 'head_to_bb', 'members': path}],
        'components': components,
        'status': 'nominal_connected' if len(components) == 1 else 'nominal_disconnected',
        'scope': ('Declared beam nominal links only. Joint nodes are nominal meeting points, '
                  'dropout nodes are declared virtual plates, and the rear axle remains an '
                  'abstract datum that does not connect the plates. No physical joint, contact '
                  'or strength is certified.'),
    }
