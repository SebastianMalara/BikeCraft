"""Native CAD boundary and STEP round-trip checks without a CAD installation."""
import copy
import pytest
from bikecraft import native_runtime
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import compile_frame, validate_step_roundtrip


def test_cad_plan_uses_native_resolved_geometry(monkeypatch):
    calls = []
    from bikecraft.geometry import solve
    geometry = solve(FrameSpec())  # independent fixture only; never called by compiler
    geometry['study_proxies']['seatstays']['Left']['start'][0] += 7
    def native(request):
        calls.append(request)
        return {'contract_version':1, 'ok':True, 'result':geometry, 'engine':{'id':'rust-native','version':'0.1.0'},
                'generator_versions':{'geometry':'rust-0.1.0'}, 'host_adapter':{'catalog_sha256':'fixture'}}
    monkeypatch.setattr(native_runtime, 'execute', native)
    monkeypatch.setattr('bikecraft.solidcraft._binary_identity', lambda: 'a'*64)
    plan = compile_frame(FrameSpec())
    assert calls[0]['operation'] == 'frame.solve'
    assert plan['engine_metadata']['engine']['id'] == 'rust-native'
    profile = next(c for c in plan['commands'] if c['command'] == 'sketch.create' and c['params']['name'] == 'Left_seatstay_PROXY_wall_profile')
    assert profile['params']['plane']['origin'] == geometry['study_proxies']['seatstays']['Left']['start']


def test_native_errors_are_not_replaced_by_python(monkeypatch):
    response = {'ok':False, 'errors':[{'code':'geometry_error','path':'/payload','message':'bad geometry'}]}
    monkeypatch.setattr(native_runtime, 'execute', lambda request: response)
    monkeypatch.setattr('bikecraft.solidcraft._binary_identity', lambda: 'a'*64)
    with pytest.raises(native_runtime.NativeCoreError, match='bad geometry'):
        compile_frame(FrameSpec())


def test_step_roundtrip_checks_closure_dimensions_and_count():
    body = {'name':'tube', 'bbox':{'min':[0,0,0], 'max':[100,20,20]}, 'volume_mm3':5000, 'closed':True}
    imported = copy.deepcopy(body); imported['name'] = 'renamed'
    assert validate_step_roundtrip({'bodies':[body]}, {'bodies':[imported]})['body_checks'][0]['passed']
    for mutation in ('open', 'bounds', 'volume', 'missing', 'empty_bounds', 'short_bounds', 'zero', 'negative', 'nan', 'inverted', 'degenerate'):
        candidate = copy.deepcopy(imported)
        if mutation == 'open': candidate['closed'] = False
        if mutation == 'bounds': candidate['bbox']['max'][0] += 1
        if mutation == 'volume': candidate['volume_mm3'] *= 1.1
        if mutation == 'empty_bounds': candidate['bbox']['min'] = []
        if mutation == 'short_bounds': candidate['bbox']['max'] = [100, 20]
        if mutation == 'zero': candidate['volume_mm3'] = 0
        if mutation == 'negative': candidate['volume_mm3'] = -1
        if mutation == 'nan': candidate['bbox']['min'][0] = float('nan')
        if mutation == 'inverted': candidate['bbox']['min'][0] = 101
        if mutation == 'degenerate': candidate['bbox']['min'][0] = 100
        with pytest.raises(RuntimeError):
            validate_step_roundtrip({'bodies':[body]}, {'bodies':[] if mutation == 'missing' else [candidate]})


def test_native_binary_change_during_solve_is_rejected(monkeypatch):
    from bikecraft.geometry import solve
    identity = iter(['a'*64, 'b'*64])
    monkeypatch.setattr('bikecraft.solidcraft._binary_identity', lambda: next(identity))
    monkeypatch.setattr(native_runtime, 'execute', lambda request: {'ok': True, 'result':solve(FrameSpec())})
    with pytest.raises(native_runtime.NativeCoreUnavailable, match='cambiato'):
        compile_frame(FrameSpec())
