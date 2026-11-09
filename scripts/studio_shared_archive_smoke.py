"""Run the Studio archive witness against an ephemeral local relay only."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading

from bikecraft import native_runtime, share_relay_client as client
from bikecraft.private_share import export_share
from bikecraft.share_relay import create_share_relay
from bikecraft.studio import make_server


def main():
    with tempfile.TemporaryDirectory(prefix='bikecraft-shared-archive-') as name:
        root=Path(name); owner=root/'owner'; reader=root/'archive'
        client.generate_token(owner); client.generate_token(reader)
        relay=create_share_relay(root/'shares.sqlite',owner,0,reader)
        relay_thread=threading.Thread(target=relay.serve_forever,daemon=True);relay_thread.start()
        studio=None; studio_thread=None
        try:
            origin=f'http://127.0.0.1:{relay.server_port}'
            project=native_runtime.run('project.new',{'preset':'road','name':'Archivio Alpina'})['document']
            encrypted,key=export_share(project)
            source=root/'copy';source.write_bytes(encrypted)
            share=client.publish_share(origin,source,owner,root/'individual',120)
            client.index_share(share['url'],owner,'Alpina')
            initial=native_runtime.run('project.new',{'preset':'gravel'})['document']
            studio=make_server(initial,0,origin)
            studio_thread=threading.Thread(target=studio.serve_forever,daemon=True);studio_thread.start()
            env={**os.environ,'BIKECRAFT_STUDIO_URL':f'http://127.0.0.1:{studio.server_port}',
                 'BIKECRAFT_TEST_ARCHIVE_TOKEN':client.read_token(reader),'BIKECRAFT_TEST_SHARE_KEY':key}
            node=os.environ.get('BIKECRAFT_NODE','node')
            subprocess.run([node,'scripts/studio_shared_archive_smoke.cjs'],env=env,check=True,timeout=120)
        finally:
            if studio:
                studio.shutdown();studio_thread.join();studio.server_close()
            relay.shutdown();relay_thread.join();relay.server_close()


if __name__=='__main__': main()
