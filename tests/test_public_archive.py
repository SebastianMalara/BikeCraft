"""Public snapshots are opt-in, isolated from encrypted shares, and locally tested."""
import json
import os
from pathlib import Path
import secrets
import sqlite3
import subprocess
import sys
import threading

import pytest
from bikecraft import share_relay_client as client
from bikecraft.private_share import HEADER, NONCE_BYTES, TAG_BYTES
from bikecraft.share_relay import create_share_relay

@pytest.fixture
def relay(tmp_path):
    owner,archive=tmp_path/'owner',tmp_path/'archive';client.generate_token(owner);client.generate_token(archive)
    server=create_share_relay(tmp_path/'relay.sqlite',owner,0,archive,True)
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    try:yield f'http://127.0.0.1:{server.server_port}',owner,archive,server
    finally:server.shutdown();thread.join();server.server_close()


def test_explicit_public_snapshot_private_isolation_and_unpublish(relay,tmp_path):
    origin,owner,archive,server=relay
    source=Path('tests/fixtures/core_contract/v1/road.json')
    ciphertext=tmp_path/'cipher';ciphertext.write_bytes(HEADER+secrets.token_bytes(NONCE_BYTES+TAG_BYTES+40))
    individual=tmp_path/'individual';share=client.publish_share(origin,ciphertext,owner,individual,120)
    grantfile=tmp_path/'grant';client.grant_share(share['url'],owner,grantfile)
    assert client.list_public_projects(origin)=={'snapshots':[]}
    for confirm in (False,1,'yes',None):
        with pytest.raises(ValueError):client.publish_public_project(origin,source,owner,'Pubblica',confirm)
    with pytest.raises(ValueError):client.publish_public_project(origin,source,archive,'Pubblica',True)
    assert client.list_public_projects(origin)=={'snapshots':[]}
    published=client.publish_public_project(origin,source,owner,'Telaio pubblico',True)
    found=client.list_public_projects(origin,'PUBBLICO')['snapshots']
    assert len(found)==1 and found[0]['url']==published['url']
    downloaded=tmp_path/'public.json';client.open_public_project(found[0]['url'],downloaded)
    assert json.loads(downloaded.read_text())['schema_version']==1
    with pytest.raises(FileExistsError):client.open_public_project(found[0]['url'],downloaded)
    with pytest.raises(ValueError):client.open_public_project(share['url'],tmp_path/'private.json')
    assert client.search_shared_archive(origin,archive)=={'shares':[]}
    with pytest.raises(ValueError):client.unpublish_public_project(found[0]['url'],grantfile)
    client.unpublish_public_project(found[0]['url'],owner)
    assert client.list_public_projects(origin)=={'snapshots':[]}
    with pytest.raises(ValueError):client.open_public_project(found[0]['url'],tmp_path/'removed')
    assert downloaded.exists()
    for read in (individual,grantfile):client.fetch_share(share['url'],read,tmp_path/('still-'+read.name))
    with sqlite3.connect(server.database) as db:
        assert db.execute('SELECT count(*) FROM public_snapshots').fetchone()[0]==0
        assert db.execute('SELECT count(*) FROM shares').fetchone()[0]==1


def test_public_disabled_by_default_and_persists_hidden_until_enabled(tmp_path):
    owner=tmp_path/'owner';client.generate_token(owner);db=tmp_path/'db'
    server=create_share_relay(db,owner,0)
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    origin=f'http://127.0.0.1:{server.server_port}'
    try:
        with pytest.raises(ValueError):client.list_public_projects(origin)
        with pytest.raises(ValueError):client.publish_public_project(origin,Path('tests/fixtures/core_contract/v1/road.json'),owner,'Title',True)
    finally:server.shutdown();thread.join();server.server_close()
    with sqlite3.connect(db) as con:assert con.execute('SELECT count(*) FROM public_snapshots').fetchone()[0]==0


def test_invalid_project_oversize_and_capacity(relay,tmp_path,monkeypatch):
    from bikecraft import share_relay
    origin,owner,_,_=relay
    for value in ('[]','{"schema_version":999}', '{bad', ' ' * 512001):
        path=tmp_path/'invalid';path.write_text(value)
        with pytest.raises(ValueError):client.publish_public_project(origin,path,owner,'Title',True)
    monkeypatch.setattr(share_relay,'MAX_PUBLIC_SNAPSHOTS',1)
    source=Path('tests/fixtures/core_contract/v1/road.json')
    p=client.publish_public_project(origin,source,owner,'First',True)
    equivalent = tmp_path/'equivalent.json'
    equivalent.write_text(json.dumps(json.loads(source.read_text()), sort_keys=True, indent=2))
    assert client.publish_public_project(origin,equivalent,owner,'First',True) == p
    assert len(client.list_public_projects(origin)['snapshots']) == 1
    with pytest.raises(ValueError):client.publish_public_project(origin,source,owner,'Second',True)
    client.unpublish_public_project(p['url'],owner)
    client.publish_public_project(origin,source,owner,'Second',True)


@pytest.mark.asyncio
async def test_cli_and_mcp_anonymous_publication(relay,tmp_path):
    from mcp import ClientSession,StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    origin,owner,_,_=relay;source=Path('tests/fixtures/core_contract/v1/road.json')
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    def cli(*args):return subprocess.run([sys.executable,'-m','bikecraft.cli',*map(str,args)],env=env,capture_output=True,text=True)
    denied=cli('public-publish',origin,source,'--owner-token-file',owner,'--title','Bici')
    assert denied.returncode!=0 and client.list_public_projects(origin)=={'snapshots':[]}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,args):
                result=await session.call_tool(name,args);assert not result.isError,result;return decode_result(result)
            denied = await session.call_tool('project_public_publish',{'origin':origin,'project_path':str(source),'owner_token_path':str(owner),'title':'Bici','confirm_public':'true'})
            assert denied.isError and client.list_public_projects(origin)=={'snapshots':[]}
            entry=await call('project_public_publish',{'origin':origin,'project_path':str(source),'owner_token_path':str(owner),'title':'Bici','confirm_public':True})
            assert len(json.loads(cli('public-list',origin).stdout)['snapshots'])==1
            destination=tmp_path/'snapshot.json';result=cli('public-open',entry['url'],destination)
            assert result.returncode==0,result.stderr
            assert destination.is_file()
            mcp_file=tmp_path/'mcp-snapshot.json'
            await call('project_public_open',{'url':entry['url'],'destination':str(mcp_file)})
            assert mcp_file.read_bytes()==destination.read_bytes()
            await call('project_public_unpublish',{'url':entry['url'],'owner_token_path':str(owner)})
            assert (await call('project_public_list',{'origin':origin}))['snapshots']==[]
            cli_publish=cli('public-publish',origin,source,'--owner-token-file',owner,'--title','Altra','--confirm-public')
            assert cli_publish.returncode==0,cli_publish.stderr
            other=json.loads(cli_publish.stdout)
            assert cli('public-unpublish',other['url'],'--owner-token-file',owner).returncode==0


def test_disabling_hides_previously_published_snapshots(tmp_path):
    owner=tmp_path/'owner';client.generate_token(owner);db=tmp_path/'db'
    def start(enabled):
        server=create_share_relay(db,owner,0,allow_public_archive=enabled)
        thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
        return server,thread,f'http://127.0.0.1:{server.server_port}'
    def stop(server,thread):server.shutdown();thread.join();server.server_close()
    server,thread,origin=start(True)
    try: entry=client.publish_public_project(origin,Path('tests/fixtures/core_contract/v1/road.json'),owner,'Visibile',True)
    finally:stop(server,thread)
    server,thread,origin=start(False)
    try:
        with pytest.raises(ValueError):client.list_public_projects(origin)
        with pytest.raises(ValueError):client.open_public_project(origin+'/v1/public/'+entry['url'].rsplit('/',1)[1],tmp_path/'hidden')
    finally:stop(server,thread)
    server,thread,origin=start(True)
    try: assert len(client.list_public_projects(origin)['snapshots'])==1
    finally:stop(server,thread)


def test_public_snapshot_integrity_failure_does_not_create_file(relay,tmp_path):
    origin,owner,_,server=relay
    published=client.publish_public_project(origin,Path('tests/fixtures/core_contract/v1/road.json'),owner,'Test',True)
    with sqlite3.connect(server.database) as db:
        db.execute('UPDATE public_snapshots SET document=? WHERE id=?',(b'{}',published['url'].rsplit('/',1)[1]))
    with pytest.raises(ValueError):client.open_public_project(published['url'],tmp_path/'bad')
    assert not (tmp_path/'bad').exists()


def test_publication_fails_closed_when_native_unavailable(relay,monkeypatch):
    from bikecraft import share_relay
    from bikecraft.native_runtime import NativeCoreUnavailable
    origin,owner,_,_=relay
    def unavailable(_document): raise NativeCoreUnavailable('unavailable')
    monkeypatch.setattr(share_relay,'_normalize',unavailable)
    with pytest.raises(ValueError,match='503'):
        client.publish_public_project(origin,Path('tests/fixtures/core_contract/v1/road.json'),owner,'Test',True)
    assert client.list_public_projects(origin)=={'snapshots':[]}
