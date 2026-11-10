"""Host adapter for the Rust general-graph contract; no second validator."""
from . import native_runtime


def graph_connectivity(document):
    envelope = native_runtime.execute({
        'contract_version': 1, 'operation': 'project.connectivity',
        'payload': {'kind': 'graph', 'document': document},
        'request_id': 'general-graph'})
    if not envelope['ok']:
        raise ValueError(envelope['errors'][0]['message'])
    return envelope['result']['graph']
