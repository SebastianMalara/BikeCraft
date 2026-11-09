"""A private, explicitly indexed archive over a real ephemeral loopback relay."""
import json
import os
from pathlib import Path
import secrets
import sqlite3
import subprocess
import sys
import threading
import time

import pytest

from bikecraft import share_relay_client as client
from bikecraft.private_share import HEADER, NONCE_BYTES, TAG_BYTES
from bikecraft.share_relay import create_share_relay


@pytest.fixture
def archive_relay(tmp_path):
    owner, archive = tmp_path/'owner', tmp_path/'archive'
    client.generate_token(owner); client.generate_token(archive)
    server = create_share_relay(tmp_path/'shares.sqlite',owner,0,archive)
    thread = threading.Thread(target=server.serve_forever,daemon=True); thread.start()
    try:
        yield f'http://127.0.0.1:{server.server_port}', owner, archive, server
    finally:
        server.shutdown(); thread.join(); server.server_close()


def test_opt_in_scopes_search_expiry_and_revocation(archive_relay,tmp_path):
    origin, owner, archive, server = archive_relay
    source=tmp_path/'source'; source.write_bytes(HEADER+secrets.token_bytes(NONCE_BYTES+TAG_BYTES+50))
    read1,read2=tmp_path/'read1',tmp_path/'read2'
    first=client.publish_share(origin,source,owner,read1,120)
    second=client.publish_share(origin,source,owner,read2,120)
    assert client.search_shared_archive(origin,archive)=={'shares':[]}
    with pytest.raises(ValueError): client.fetch_share(first['url'],archive,tmp_path/'hidden')
    with pytest.raises(ValueError): client.search_shared_archive(origin,owner)
    with pytest.raises(ValueError): client.search_shared_archive(origin,read1)
    with pytest.raises(ValueError): client.index_share(first['url'],archive,'Unauthorized')
    client.index_share(first['url'],owner,'Bici città')
    rows=client.search_shared_archive(origin,archive,'CITTÀ')['shares']
    assert len(rows)==1 and rows[0]['url']==first['url'] and rows[0]['title']=='Bici città'
    assert client.search_shared_archive(origin,archive,'other')=={'shares':[]}
    client.fetch_share(first['url'],archive,tmp_path/'found')
    assert (tmp_path/'found').read_bytes()==source.read_bytes()
    with pytest.raises(ValueError): client.fetch_share(second['url'],archive,tmp_path/'not-indexed')
    client.unindex_share(first['url'],owner)
    assert client.search_shared_archive(origin,archive)=={'shares':[]}
    with pytest.raises(ValueError): client.fetch_share(first['url'],archive,tmp_path/'unindexed')
    client.fetch_share(first['url'],read1,tmp_path/'individual')
    client.index_share(first['url'],owner,'Bici città')
    with sqlite3.connect(server.database) as db:
        db.execute('UPDATE shares SET expires_at=? WHERE id=?',(int(time.time())-1,first['url'].rsplit('/',1)[1]))
    assert client.search_shared_archive(origin,archive)=={'shares':[]}
    with pytest.raises(ValueError): client.fetch_share(first['url'],archive,tmp_path/'expired')
    with pytest.raises(ValueError): client.index_share(first['url'],owner,'Expired')
    client.index_share(second['url'],owner,'Seconda')
    client.revoke_share(second['url'],owner)
    assert client.search_shared_archive(origin,archive)=={'shares':[]}
    with pytest.raises(ValueError): client.fetch_share(second['url'],archive,tmp_path/'revoked')
    assert not any(path.exists() for path in [tmp_path/'hidden',tmp_path/'not-indexed',tmp_path/'unindexed',tmp_path/'expired',tmp_path/'revoked'])


def test_disabled_default_distinct_credentials_and_validation(tmp_path):
    owner=tmp_path/'owner'; client.generate_token(owner)
    with pytest.raises(ValueError,match='different'):
        create_share_relay(tmp_path/'same.sqlite',owner,0,owner)
    server=create_share_relay(tmp_path/'default.sqlite',owner,0)
    thread=threading.Thread(target=server.serve_forever,daemon=True); thread.start()
    try:
        origin=f'http://127.0.0.1:{server.server_port}'
        source=tmp_path/'source'; source.write_bytes(HEADER+secrets.token_bytes(NONCE_BYTES+TAG_BYTES+50))
        info=client.publish_share(origin,source,owner,tmp_path/'read',60)
        with pytest.raises(ValueError): client.index_share(info['url'],owner,'Title')
        for title in ('', ' ', 'a'*121, 'line\nbreak', '\ud800'):
            with pytest.raises(ValueError): client.index_share(info['url'],owner,title)
    finally:
        server.shutdown(); thread.join(); server.server_close()


def test_cli_and_mcp_archive_flow(archive_relay,tmp_path):
    from bikecraft import server as mcp
    origin, owner, archive, _ = archive_relay
    source=tmp_path/'source'; source.write_bytes(HEADER+secrets.token_bytes(NONCE_BYTES+TAG_BYTES+50))
    read=tmp_path/'read'; info=client.publish_share(origin,source,owner,read,120)
    def cli(*args):
        return subprocess.run([sys.executable,'-m','bikecraft.cli',*map(str,args)],capture_output=True,text=True,env={**os.environ,'PYTHONPATH':str(Path('src').resolve())})
    result=cli('share-index',info['url'],'--owner-token-file',owner,'--title','Ciclo urbano')
    assert result.returncode==0,result.stderr
    rows=mcp.project_share_search(origin,str(archive),'URBANO')['shares']
    assert len(rows)==1 and rows[0]['url']==info['url']
    output=tmp_path/'fetched'
    result=cli('share-fetch',rows[0]['url'],output,'--read-token-file',archive)
    assert result.returncode==0 and output.read_bytes()==source.read_bytes()
    assert mcp.project_share_unindex(info['url'],str(owner))=={'indexed':False}
    assert json.loads(cli('share-search',origin,'--archive-token-file',archive).stdout)=={'shares':[]}

@pytest.mark.asyncio
async def test_named_mcp_archive_discovery_and_removal(archive_relay,tmp_path):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    origin, owner, archive, _ = archive_relay
    source=tmp_path/'source'; source.write_bytes(HEADER+secrets.token_bytes(NONCE_BYTES+TAG_BYTES+50))
    info=client.publish_share(origin,source,owner,tmp_path/'read',120)
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,arguments):
                result=await session.call_tool(name,arguments)
                assert not result.isError,result
                return decode_result(result)
            await call('project_share_index',{'url':info['url'],'owner_token_path':str(owner),'title':'Telaio alpino'})
            found=await call('project_share_search',{'origin':origin,'archive_token_path':str(archive),'query':'ALPINO'})
            assert found['shares'][0]['url']==info['url']
            destination=tmp_path/'mcp-fetch'
            await call('project_share_fetch',{'url':info['url'],'read_token_path':str(archive),'destination':str(destination)})
            assert destination.read_bytes()==source.read_bytes()
            await call('project_share_unindex',{'url':info['url'],'owner_token_path':str(owner)})
            assert (await call('project_share_search',{'origin':origin,'archive_token_path':str(archive)}))['shares']==[]


def test_real_encrypted_project_through_shared_archive(archive_relay,tmp_path):
    origin, owner, archive, _ = archive_relay
    def cli(*args):
        result=subprocess.run([sys.executable,'-m','bikecraft.cli',*map(str,args)],capture_output=True,text=True,env={**os.environ,'PYTHONPATH':str(Path('src').resolve())})
        assert result.returncode==0,result.stderr
        return result.stdout
    source=Path('tests/fixtures/core_contract/v1/assembly_flat.json')
    encrypted,key,read=tmp_path/'encrypted',tmp_path/'key',tmp_path/'read'
    cli('share-export',source,encrypted,'--key-file',key)
    info=client.publish_share(origin,encrypted,owner,read,120)
    cli('share-index',info['url'],'--owner-token-file',owner,'--title','Alpina')
    entry=json.loads(cli('share-search',origin,'--archive-token-file',archive,'--query','ALP'))['shares'][0]
    received,opened=tmp_path/'received',tmp_path/'opened.json'
    cli('share-fetch',entry['url'],received,'--read-token-file',archive)
    cli('share-open',received,'--key-file',key,'--output',opened)
    assert json.loads(opened.read_text())['assembly_version']==1
    assert key.read_text().strip() not in json.dumps(entry)
    assert client.read_token(owner) not in json.dumps(entry)
    assert client.read_token(archive) not in json.dumps(entry)


def test_archive_token_cannot_reuse_existing_individual_token(tmp_path):
    owner,read=tmp_path/'owner',tmp_path/'read'; client.generate_token(owner)
    database=tmp_path/'relay.sqlite'
    server=create_share_relay(database,owner,0)
    thread=threading.Thread(target=server.serve_forever,daemon=True); thread.start()
    try:
        origin=f'http://127.0.0.1:{server.server_port}'
        source=tmp_path/'source'; source.write_bytes(HEADER+secrets.token_bytes(NONCE_BYTES+TAG_BYTES+50))
        client.publish_share(origin,source,owner,read,120)
    finally:
        server.shutdown(); thread.join(); server.server_close()
    with pytest.raises(ValueError,match='existing read credentials'):
        create_share_relay(database,owner,0,read)
