"""Independently revocable reader credentials on an ephemeral relay."""
import hashlib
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
from bikecraft.private_share import HEADER,NONCE_BYTES,TAG_BYTES
from bikecraft.share_relay import create_share_relay

@pytest.fixture
def relay(tmp_path):
    owner,archive=tmp_path/'owner',tmp_path/'archive';client.generate_token(owner);client.generate_token(archive)
    server=create_share_relay(tmp_path/'relay.db',owner,0,archive)
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    try: yield f'http://127.0.0.1:{server.server_port}',owner,archive,server
    finally: server.shutdown();thread.join();server.server_close()

def setup_share(origin,owner,tmp_path,name):
    source=tmp_path/(name+'-envelope');source.write_bytes(HEADER+secrets.token_bytes(NONCE_BYTES+TAG_BYTES+40))
    read=tmp_path/(name+'-original');info=client.publish_share(origin,source,owner,read,120)
    return source,read,info

def test_independent_grants_expiry_revocation_and_hashes(relay,tmp_path):
    origin,owner,archive,server=relay
    source,original,info=setup_share(origin,owner,tmp_path,'a')
    _,_,other=setup_share(origin,owner,tmp_path,'b')
    one,two=tmp_path/'one',tmp_path/'two'
    g1=client.grant_share(info['url'],owner,one);g2=client.grant_share(info['url'],owner,two)
    assert g1['grant_id'] != g2['grant_id'] and g1['expires_at']==info['expires_at']
    rows=client.list_share_grants(info['url'],owner)['grants'];assert {r['id'] for r in rows}=={g1['grant_id'],g2['grant_id']}
    for token in (one,two,original):
        dest=tmp_path/('got-'+token.name);client.fetch_share(info['url'],token,dest);assert dest.read_bytes()==source.read_bytes()
    with pytest.raises(ValueError): client.fetch_share(other['url'],one,tmp_path/'wrong-share')
    with pytest.raises(ValueError): client.grant_share(info['url'],archive,tmp_path/'unauthorized')
    with pytest.raises(ValueError): client.list_share_grants(info['url'],one)
    with pytest.raises(ValueError): client.revoke_share_grant(info['url'],one,g2['grant_id'])
    with sqlite3.connect(server.database) as db:
        digests=[r[0] for r in db.execute('SELECT token_hash FROM grants')]
        assert hashlib.sha256(client.read_token(one).encode()).digest() in digests
        assert client.read_token(one).encode() not in db.execute('SELECT envelope FROM shares WHERE id=?',(info['url'].split('/')[-1],)).fetchone()[0]
    client.index_share(info['url'],owner,'Indicizzata')
    client.revoke_share_grant(info['url'],owner,g1['grant_id'])
    client.fetch_share(info['url'],archive,tmp_path/'archive-still-allowed')
    client.unindex_share(info['url'],owner)
    with pytest.raises(ValueError): client.fetch_share(info['url'],archive,tmp_path/'archive-unindexed')
    with pytest.raises(ValueError): client.fetch_share(info['url'],one,tmp_path/'revoked-one')
    client.fetch_share(info['url'],two,tmp_path/'still-two')
    client.fetch_share(info['url'],original,tmp_path/'still-original')
    assert len(client.list_share_grants(info['url'],owner)['grants'])==1
    with sqlite3.connect(server.database) as db:
        db.execute('UPDATE shares SET expires_at=? WHERE id=?',(int(time.time())-1,info['url'].split('/')[-1]))
    with pytest.raises(ValueError): client.fetch_share(info['url'],two,tmp_path/'expired')
    with pytest.raises(ValueError): client.grant_share(info['url'],owner,tmp_path/'expired-token')
    assert not (tmp_path/'unauthorized').exists() and not (tmp_path/'expired-token').exists()

def test_revoke_share_removes_grants_and_credential_collisions(relay,tmp_path):
    origin,owner,archive,server=relay
    _,_,info=setup_share(origin,owner,tmp_path,'a');token=tmp_path/'grant';client.grant_share(info['url'],owner,token)
    with pytest.raises(ValueError,match='existing grant credentials'):
        create_share_relay(server.database,owner,0,token)
    with pytest.raises(ValueError,match='Owner credential'):
        create_share_relay(server.database,token,0,archive)
    client.revoke_share(info['url'],owner)
    with sqlite3.connect(server.database) as db:
        assert db.execute('SELECT count(*) FROM grants').fetchone()[0]==0
    with pytest.raises(ValueError): client.fetch_share(info['url'],token,tmp_path/'denied')

@pytest.mark.asyncio
async def test_cli_and_named_mcp_grants(relay,tmp_path):
    from mcp import ClientSession,StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    origin,owner,_,_=relay;_,_,info=setup_share(origin,owner,tmp_path,'a')
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    def cli(*args): return subprocess.run([sys.executable,'-m','bikecraft.cli',*map(str,args)],env=env,capture_output=True,text=True)
    token=tmp_path/'mcp-token'
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,args):
                r=await session.call_tool(name,args);assert not r.isError,r;return decode_result(r)
            grant=await call('project_share_grant',{'url':info['url'],'owner_token_path':str(owner),'read_token_path':str(token)})
            out=tmp_path/'download'
            await call('project_share_fetch',{'url':info['url'],'read_token_path':str(token),'destination':str(out)})
            listed=cli('share-grants',info['url'],'--owner-token-file',owner)
            assert listed.returncode==0 and json.loads(listed.stdout)['grants'][0]['id']==grant['grant_id']
            rev=cli('share-revoke-grant',info['url'],grant['grant_id'],'--owner-token-file',owner)
            assert rev.returncode==0
            assert (await call('project_share_grants',{'url':info['url'],'owner_token_path':str(owner)}))['grants']==[]
            with pytest.raises(ValueError):client.fetch_share(info['url'],token,tmp_path/'nope')


def test_grant_capacity_exclusive_file_and_cli_issue(relay,tmp_path,monkeypatch):
    from bikecraft import share_relay
    origin,owner,_,_=relay;_,_,info=setup_share(origin,owner,tmp_path,'a')
    monkeypatch.setattr(share_relay,'MAX_GRANTS_PER_SHARE',2)
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    dest=tmp_path/'cli-reader'
    result=subprocess.run([sys.executable,'-m','bikecraft.cli','share-grant',info['url'],
                           '--owner-token-file',str(owner),'--read-token-file',str(dest)],env=env,capture_output=True,text=True)
    assert result.returncode==0,result.stderr
    grant=json.loads(result.stdout)
    assert 'grant_id' in grant and client.read_token(dest) not in result.stdout
    before=dest.read_bytes()
    with pytest.raises(FileExistsError): client.grant_share(info['url'],owner,dest)
    assert dest.read_bytes()==before and len(client.list_share_grants(info['url'],owner)['grants'])==1
    client.grant_share(info['url'],owner,tmp_path/'second')
    with pytest.raises(ValueError): client.grant_share(info['url'],owner,tmp_path/'over-limit')
    assert not (tmp_path/'over-limit').exists()
    client.revoke_share_grant(info['url'],owner,grant['grant_id'])
    client.grant_share(info['url'],owner,tmp_path/'new-after-revocation')
