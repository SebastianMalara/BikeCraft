"""The Studio proxy has one operator-selected origin and never receives a key."""
import base64
import http.client
import json
import threading

import pytest
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from bikecraft.studio import make_server
from bikecraft import share_relay_client as client
from bikecraft.share_relay import create_share_relay
from bikecraft.private_share import HEADER, NONCE_BYTES, TAG_BYTES


def test_fixed_archive_origin_and_session_boundaries(tmp_path):
    owner,archive=tmp_path/'owner',tmp_path/'archive'
    client.generate_token(owner);client.generate_token(archive)
    relay=create_share_relay(tmp_path/'relay.db',owner,0,archive)
    relay_thread=threading.Thread(target=relay.serve_forever,daemon=True);relay_thread.start()
    origin=f'http://127.0.0.1:{relay.server_port}'
    studio=make_server(from_geometry(FrameSpec()),0,origin)
    studio_thread=threading.Thread(target=studio.serve_forever,daemon=True);studio_thread.start()
    def request(method,path,body=None,token=None,request_origin=None):
        c=http.client.HTTPConnection('127.0.0.1',studio.server_port,timeout=10)
        h={}
        if token: h['X-BikeCraft-Token']=token
        if request_origin: h['Origin']=request_origin
        if body is not None: h['Content-Type']='application/json';body=json.dumps(body).encode()
        c.request(method,path,body=body,headers=h);r=c.getresponse(); data=r.read(); c.close()
        return r.status,json.loads(data)
    try:
        source=tmp_path/'copy';source.write_bytes(HEADER+b'x'*(NONCE_BYTES+TAG_BYTES+10))
        share=client.publish_share(origin,source,owner,tmp_path/'read',120)
        client.index_share(share['url'],owner,'Viaggio')
        status,bootstrap=request('GET','/api/project')
        assert status==200 and bootstrap['shared_archive_enabled'] is True
        token=bootstrap['token']; archive_token=client.read_token(archive)
        body={'token':archive_token,'query':'viag'}
        assert request('POST','/api/shared-archive/search',body)[0]==403
        assert request('POST','/api/shared-archive/search',body,token,'https://evil.example')[0]==403
        local=f'http://127.0.0.1:{studio.server_port}'
        assert request('POST','/api/shared-archive/search',{**body,'origin':'https://evil.example'},token,local)[0]==422
        status,result=request('POST','/api/shared-archive/search',body,token,local)
        assert status==200 and result['shares'][0]['title']=='Viaggio'
        selected=result['shares'][0]['id']
        status,result=request('POST','/api/shared-archive/fetch',{'token':archive_token,'id':selected},token,local)
        assert status==200 and base64.b64decode(result['envelope'])==source.read_bytes()
        assert request('POST','/api/shared-archive/fetch',{'token':archive_token,'id':'http://evil'},token,local)[0]==422
        client.unindex_share(share['url'],owner)
        assert request('POST','/api/shared-archive/fetch',{'token':archive_token,'id':selected},token,local)[0]==422
    finally:
        studio.shutdown();studio_thread.join();studio.server_close()
        relay.shutdown();relay_thread.join();relay.server_close()
    with pytest.raises(ValueError): make_server(from_geometry(FrameSpec()),0,'http://example.com')


def test_studio_remote_archive_disabled_by_default():
    studio=make_server(from_geometry(FrameSpec()),0)
    thread=threading.Thread(target=studio.serve_forever,daemon=True);thread.start()
    try:
        conn=http.client.HTTPConnection('127.0.0.1',studio.server_port,timeout=5)
        conn.request('GET','/api/project');response=conn.getresponse();bootstrap=json.loads(response.read());conn.close()
        assert bootstrap['shared_archive_enabled'] is False
        conn=http.client.HTTPConnection('127.0.0.1',studio.server_port,timeout=5)
        payload=json.dumps({'token':'x'*43,'query':''})
        conn.request('POST','/api/shared-archive/search',body=payload,headers={
            'X-BikeCraft-Token':bootstrap['token'], 'Content-Type':'application/json',
            'Origin':f'http://127.0.0.1:{studio.server_port}'})
        response=conn.getresponse();response.read();conn.close()
        assert response.status==404
    finally:
        studio.shutdown();thread.join();studio.server_close()
