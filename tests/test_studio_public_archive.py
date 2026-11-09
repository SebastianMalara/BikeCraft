"""Anonymous public browsing is constrained to the operator's fixed relay."""
import http.client
import json
from pathlib import Path
import threading

from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from bikecraft.studio import make_server
from bikecraft import share_relay_client as client
from bikecraft.share_relay import create_share_relay


def test_public_archive_guarded_fixed_origin_and_unpublish(tmp_path):
    owner=tmp_path/'owner';client.generate_token(owner)
    relay=create_share_relay(tmp_path/'relay.db',owner,0,allow_public_archive=True)
    relay_thread=threading.Thread(target=relay.serve_forever,daemon=True);relay_thread.start()
    origin=f'http://127.0.0.1:{relay.server_port}'
    studio=make_server(from_geometry(FrameSpec()),0,origin)
    studio_thread=threading.Thread(target=studio.serve_forever,daemon=True);studio_thread.start()
    def request(method,path,body=None,token=None,request_origin=None):
        c=http.client.HTTPConnection('127.0.0.1',studio.server_port,timeout=10);h={}
        if token:h['X-BikeCraft-Token']=token
        if request_origin:h['Origin']=request_origin
        if body is not None:h['Content-Type']='application/json';body=json.dumps(body).encode()
        c.request(method,path,body=body,headers=h);r=c.getresponse();data=r.read();c.close()
        return r.status,json.loads(data)
    try:
        entry=client.publish_public_project(origin,Path('tests/fixtures/core_contract/v1/road.json'),owner,'Alpina',True)
        _,bootstrap=request('GET','/api/project');token=bootstrap['token'];local=f'http://127.0.0.1:{studio.server_port}'
        assert request('POST','/api/public-archive/search',{'query':''})[0]==403
        assert request('POST','/api/public-archive/search',{'query':''},token,'https://evil.example')[0]==403
        assert request('POST','/api/public-archive/search',{'query':'','url':'https://evil.example'},token,local)[0]==422
        status,result=request('POST','/api/public-archive/search',{'query':'alp'},token,local)
        assert status==200 and len(result['snapshots'])==1 and result['snapshots'][0]['title']=='Alpina'
        selected=result['snapshots'][0]['id']
        status,result=request('POST','/api/public-archive/fetch',{'id':selected},token,local)
        assert status==200 and json.loads(result['documentJson'])['schema_version']==1
        assert request('POST','/api/public-archive/fetch',{'id':'http://evil'},token,local)[0]==422
        client.unpublish_public_project(entry['url'],owner)
        assert request('POST','/api/public-archive/fetch',{'id':selected},token,local)[0]==422
    finally:
        studio.shutdown();studio_thread.join();studio.server_close()
        relay.shutdown();relay_thread.join();relay.server_close()


def test_public_archive_disabled_without_launch_option():
    studio=make_server(from_geometry(FrameSpec()),0)
    thread=threading.Thread(target=studio.serve_forever,daemon=True);thread.start()
    try:
        c=http.client.HTTPConnection('127.0.0.1',studio.server_port);c.request('GET','/api/project');r=c.getresponse();boot=json.loads(r.read());c.close()
        c=http.client.HTTPConnection('127.0.0.1',studio.server_port);c.request('POST','/api/public-archive/search',json.dumps({'query':''}),{'X-BikeCraft-Token':boot['token'],'Origin':f'http://127.0.0.1:{studio.server_port}','Content-Type':'application/json'});r=c.getresponse();r.read();c.close()
        assert r.status==404 and boot['shared_archive_enabled'] is False
    finally:studio.shutdown();thread.join();studio.server_close()


def test_owner_operations_require_confirmation_and_preserve_snapshot(tmp_path):
    from bikecraft import native_runtime,share_relay
    owner=tmp_path/'owner';client.generate_token(owner)
    relay=create_share_relay(tmp_path/'relay.db',owner,0,allow_public_archive=True)
    rt=threading.Thread(target=relay.serve_forever,daemon=True);rt.start()
    studio=make_server(from_geometry(FrameSpec()),0,f'http://127.0.0.1:{relay.server_port}')
    st=threading.Thread(target=studio.serve_forever,daemon=True);st.start()
    local=f'http://127.0.0.1:{studio.server_port}';origin=f'http://127.0.0.1:{relay.server_port}'
    def post(path,body,token,request_origin):
        c=http.client.HTTPConnection('127.0.0.1',studio.server_port,timeout=10)
        c.request('POST',path,json.dumps(body),{'X-BikeCraft-Token':token,'Origin':request_origin,'Content-Type':'application/json'})
        r=c.getresponse();data=json.loads(r.read());c.close();return r.status,data
    try:
        c=http.client.HTTPConnection('127.0.0.1',studio.server_port);c.request('GET','/api/project');r=c.getresponse();boot=json.loads(r.read());c.close()
        token=boot['token'];owner_token=client.read_token(owner)
        document=native_runtime.run('project.new',{'preset':'road'})['document']
        body={'document':document,'token':owner_token,'title':'Test','confirmation':'PUBLIC'}
        assert post('/api/public-archive/publish',body,token,'https://evil.example')[0]==403
        assert post('/api/public-archive/publish',{**body,'confirmation':'public'},token,local)[0]==422
        assert client.list_public_projects(origin)=={'snapshots':[]}
        status,result=post('/api/public-archive/publish',body,token,local)
        assert status==200 and result['published'] is True and owner_token not in json.dumps(result)
        row=client.list_public_projects(origin)['snapshots'][0];snap=tmp_path/'download.json';client.open_public_project(row['url'],snap)
        assert json.loads(snap.read_text())==document
        assert owner_token not in snap.read_text()
        selected=row['url'].rsplit('/',1)[1]
        assert post('/api/public-archive/unpublish',{'id':selected,'token':owner_token},token,local)[0]==200
        assert client.list_public_projects(origin)=={'snapshots':[]}
    finally:
        studio.shutdown();st.join();studio.server_close();relay.shutdown();rt.join();relay.server_close()


def test_exact_relay_rejects_normalization_changes(tmp_path,monkeypatch):
    from bikecraft import native_runtime,share_relay
    owner=tmp_path/'owner';client.generate_token(owner)
    relay=create_share_relay(tmp_path/'relay.db',owner,0,allow_public_archive=True)
    rt=threading.Thread(target=relay.serve_forever,daemon=True);rt.start()
    origin=f'http://127.0.0.1:{relay.server_port}'
    try:
        document=native_runtime.run('project.new',{'preset':'road'})['document']
        monkeypatch.setattr(share_relay,'_normalize',lambda value:{**value,'extra':'different'})
        import pytest
        with pytest.raises(ValueError):client.publish_public_document(origin,document,client.read_token(owner),'Test',True,require_exact=True)
        assert client.list_public_projects(origin)=={'snapshots':[]}
    finally:relay.shutdown();rt.join();relay.server_close()
