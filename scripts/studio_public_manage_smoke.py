"""Exercise public archive Studio against a synthetic ephemeral relay."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
from bikecraft import native_runtime,share_relay_client as client
from bikecraft.share_relay import create_share_relay
from bikecraft.studio import make_server

def main():
    with tempfile.TemporaryDirectory(prefix='bikecraft-public-manage-') as folder:
        root=Path(folder);owner=root/'owner';client.generate_token(owner)
        os.environ['BIKECRAFT_OUTPUT_DIR']=str(root/'studio')
        relay=create_share_relay(root/'relay.db',owner,0,allow_public_archive=True)
        rt=threading.Thread(target=relay.serve_forever,daemon=True);rt.start()
        studio=None;st=None
        try:
            origin=f'http://127.0.0.1:{relay.server_port}'
            project=native_runtime.run('project.new',{'preset':'road','name':'Progetto pubblico Alpina'})['document']
            source=root/'source.json';source.write_text(json.dumps(project))
            client.publish_public_project(origin,source,owner,'Alpina',True)
            initial=native_runtime.run('project.new',{'preset':'gravel'})['document']
            studio=make_server(initial,0,origin);st=threading.Thread(target=studio.serve_forever,daemon=True);st.start()
            env={**os.environ,'BIKECRAFT_STUDIO_URL':f'http://127.0.0.1:{studio.server_port}', 'BIKECRAFT_TEST_OWNER_TOKEN':client.read_token(owner)}
            subprocess.run([os.environ.get('BIKECRAFT_NODE','node'),'scripts/studio_public_manage_smoke.cjs'],env=env,check=True,timeout=120)
        finally:
            if studio:studio.shutdown();st.join();studio.server_close()
            relay.shutdown();rt.join();relay.server_close()

if __name__=='__main__':main()
