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
