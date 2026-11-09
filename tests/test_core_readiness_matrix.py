"""The matrix summarizes evidence and never upgrades missing proof to parity."""
import copy
import importlib.util
import json
from pathlib import Path
import subprocess
import sys

import pytest

ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('core_readiness_matrix',ROOT/'scripts/core_readiness_matrix.py')
module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)


def inventory():
    return {'proof_suite':'suite.py','comparison':{'exact':['ids']},'operations':[
        {'id':'project.new','boundary':'core-target','comparison':['exact'],'fixtures':['road.json']},
        {'id':'frame.solve','boundary':'core-target','fixtures':['legacy.json']},
        {'id':'import.csv','boundary':'host-compatibility','proof_suite':'csv.py'}]}


def parity():
    return {'version':1,'revision':{'head':'a'*40,'dirty':False},
            'asset_sha256':{'/wasm/bikecraft_wasm.js':'same','/wasm/bikecraft_wasm_bg.wasm':'old'},
            'coverage':{'core':[{'operation':'project.new','witnesses':[
                {'label':'new','outcome':'success','compared_with':['rust-native','python-reference']},
                {'label':'bad','outcome':'rejection','compared_with':['rust-native'],'first_error':{'code':'invalid','path':'preset'}}]}],
                'project_compatibility':{'legacy_normalize_witnesses':['legacy']},
                'host_compatibility':[{'operation':'import.csv','status':'not_compared'}]}}


def installed():
    return {'schema_version':1,'comparison_scope':{'limits':['only named fixtures']},
            'runtime_sha256':{'bikecraft_wasm.js':'same','bikecraft_wasm_bg.wasm':'new'},
            'legacy_browser_reopens':[{'fixture':'legacy.json'}]}


def test_distinguishes_partial_coverage_and_provenance():
    result=module.build_matrix(inventory(),parity(),installed(),expected_revision='a'*40)
    assert result['revision_assessment']=='matches_expected'
    new,missing,host=result['operations']
    assert new['wasm_status']=='reported_witnesses' and new['python_reference_witness_count']==1
    assert new['witnesses'][1]['first_error']=={'code':'invalid','path':'preset'}
    assert missing['wasm_status']=='not_reported' and missing['inventory_fixtures']==['legacy.json']
    assert host['boundary']=='host-compatibility' and host['wasm_status']=='not_reported'
    assert [a['comparison'] for a in result['wasm_assets']]==['equal','different']
    assert result['installed_wheel']['revision']=='not_recorded_in_report'
    assert 'not prove common provenance' in result['limits'][1]
    assert result['legacy_and_import_workflows']['legacy_normalize_witnesses']==['legacy']


def test_installed_runtime_build_identity_remains_separate_from_gate():
    wheel = installed()
    wheel['runtime_build'] = {'source_commit': 'b' * 40, 'build_id': 'f' * 64}
    result = module.build_matrix(inventory(), parity(), wheel, expected_revision='a' * 40)
    assert result['revision_assessment'] == 'matches_expected'
    assert result['installed_wheel']['revision'] == 'b' * 40
    assert result['installed_wheel']['build_id'] == 'f' * 64


def test_missing_dirty_mismatched_and_malformed_reports():
    absent=module.build_matrix(inventory())
    assert absent['revision_assessment']=='not_provided' and absent['installed_wheel'] is None
    assert all(x['wasm_status']=='not_reported' for x in absent['operations'])
    p=parity();assert module.build_matrix(inventory(),p,expected_revision='b'*40)['revision_assessment']=='revision_mismatch'
    p['revision']['dirty']=True
    assert module.build_matrix(inventory(),p,expected_revision='a'*40)['revision_assessment']=='dirty_or_unknown'
    p=parity();p['coverage']['core'].append(copy.deepcopy(p['coverage']['core'][0]))
    with pytest.raises(ValueError,match='Invalid operation coverage'):module.build_matrix(inventory(),p)
    with pytest.raises(ValueError):module.build_matrix(inventory(),{'version':2})
    with pytest.raises(ValueError):module.build_matrix(inventory(),installed={'schema_version':2})


def test_cli_is_deterministic_and_records_input_hashes(tmp_path):
    paths=[]
    for name,value in [('inventory',inventory()),('parity',parity()),('installed',installed())]:
        p=tmp_path/(name+'.json');p.write_text(json.dumps(value));paths.append(p)
    command=[sys.executable,str(ROOT/'scripts/core_readiness_matrix.py'),'--inventory',str(paths[0]),'--parity',str(paths[1]),'--installed',str(paths[2]),'--expected-revision','a'*40]
    first=subprocess.check_output(command);assert first==subprocess.check_output(command)
    result=json.loads(first);assert all(len(x)==64 for x in result['input_sha256'].values())
    assert all((ROOT/row['path']).is_file() for row in result['python_host_paths'])



def test_worker_proof_is_separate_and_does_not_upgrade_parity():
    scenarios = [
        {'name':'legacyProjectReplay','passed':True,'fixtures':['legacy.json']},
        {'name':'legacyAssemblyEditReplay','passed':False},
        {'name':'hostImportReplay','passed':True,'fixtures':[{'format':'bcad','sha256':'a'*64}]},
    ]
    report = {'browser':'Chrome test','scenarios':scenarios,'pageErrors':['error'],'forbiddenPosts':[]}
    result = module.build_matrix(inventory(), parity(), worker=report, expected_revision='a'*40)
    assert result['revision_assessment'] == 'matches_expected'
    assert result['studio_worker_recovery']['revision'] == 'not_recorded_in_report'
    assert result['studio_worker_recovery']['scenarios'] == scenarios
    assert result['studio_worker_recovery']['page_errors'] == ['error']
    assert result['legacy_and_import_workflows'] == {'legacy_normalize_witnesses':['legacy']}
    assert result['host_compatibility'][0]['status'] == 'not_compared'
    scenarios.append(scenarios[0])
    with pytest.raises(ValueError, match='Duplicate Worker'):
        module.build_matrix(inventory(), worker=report)
