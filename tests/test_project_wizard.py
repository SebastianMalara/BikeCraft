import json
import os
from pathlib import Path
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.native_runtime import NativeCoreError, run
from bikecraft.project_wizard import wizard_action
from bikecraft.solidcraft import decode_result


def test_wizard_defaults_back_and_resume_leave_a_portable_draft():
    initial = wizard_action('start')
    assert initial['draft'] == {'wizard_version': 1, 'step': 'preset', 'answers': {}}
    assert initial['next_step'] == 'wheels' and initial['previous_step'] is None
    assert 'document' not in initial
    chosen = wizard_action('update', initial['draft'], {'preset': 'gravel'}, 'next')
    assert chosen['summary']['reach_mm'] == 395
    assert chosen['summary']['front_bsd_mm'] == 622
    wheel = wizard_action('update', chosen['draft'], {'wheel_format': '650b'}, 'next')
    back = wizard_action('update', wheel['draft'], move='back')
    assert back['draft']['step'] == 'wheels'
    assert back['draft']['answers']['wheel_format'] == '650b'
    assert wizard_action('resume', json.loads(json.dumps(back['draft']))) == back
    reset = wizard_action('update', back['draft'], {'wheel_format': None})
    assert reset['summary']['front_bsd_mm'] == 622
    assert 'wheel_format' not in reset['draft']['answers']


def test_wizard_refuses_invalid_geometry_and_premature_confirmation():
    draft = wizard_action('start')['draft']
    with pytest.raises(ValueError, match='review|Review'):
        wizard_action('confirm', draft)
    with pytest.raises(ValueError, match='Wizard version'):
        wizard_action('resume', {**draft, 'wizard_version': True})
    with pytest.raises(NativeCoreError):
        wizard_action('update', draft, {'reach_mm': 900}, 'next')
    assert wizard_action('resume', draft) == wizard_action('start')


@pytest.mark.asyncio
async def test_wizard_draft_crosses_mcp_boundary_and_confirms_same_document():
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'],
                                       env={**os.environ, 'PYTHONPATH': str(Path('src').resolve())})
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()

            async def call(action, **options):
                result = await session.call_tool('project_wizard', {'action': action, **options})
                assert not result.isError
                return decode_result(result)

            created = await call('start')
            from_studio = wizard_action('update', created['draft'], {'preset': 'gravel', 'name': 'Studio'},
                                        'next')
            resumed = await call('resume', draft=from_studio['draft'])
            assert resumed == from_studio
            wheels = await call('update', draft=resumed['draft'], answers={'wheel_format': '650b'},
                                move='next')
            reviewed = wizard_action('update', wheels['draft'], {'reach_mm': 405, 'stack_mm': 600}, 'next')
            confirmed = await call('confirm', draft=reviewed['draft'])
    assert confirmed == wizard_action('confirm', reviewed['draft'])
    project = run('document.normalize', {'document': json.loads(json.dumps(confirmed['document']))})['document']
    geometry = project['geometry']
    assert [geometry[key] for key in ('name', 'front_bsd', 'rear_bsd', 'reach', 'stack')] == [
        'Studio', 584, 584, 405, 600,
    ]
