import asyncio,json,sys,math
from pathlib import Path
from mcp import ClientSession,StdioServerParameters
from mcp.client.stdio import stdio_client
from bikecraft.solidcraft import decode_result
folder=Path(sys.argv[1]).resolve();p=json.loads((folder/'plan.json').read_text())['geometry']['tubing']['top_tube'];s=p['sections'][0]
a,b=p['path']['points']; center=[(x+y)/2 for x,y in zip(a,b)];axis=s['tangent']
async def main():
 out={}
 async with stdio_client(StdioServerParameters(command='solidcraft-cli',args=['mcp','--headless','--allow-path',str(folder)])) as (r,w):
  async with ClientSession(r,w) as session:
   await session.initialize()
   async def call(name,args): return decode_result(await session.call_tool(name,args))
   for file in ('frame.solidcraft','frame.step'):
    await call('open',{'path':str(folder/file)})
    split=await call('execute',{'command':'solid.split_body','params':{'body':'top_tube','plane':{'origin':center,'normal':axis}}})
    rows=[]
    for body in ['top_tube',*(split.get('created_bodies') or [])]:
     t=await call('body_topology',{'body':body,'faces':'all'}); edges=[]
     for edge in t['edges']:
      if abs(sum((u-v)*x for u,v,x in zip(edge['mid'],center,axis)))>.001:continue
      try: measure=await call('measure',{'items':[{'type':'edge','body':body,'index':edge['index'],'point':edge['mid']}]})
      except Exception as e: measure={'error':str(e)}
      edges.append({'index':edge['index'],'start':edge['start'],'mid':edge['mid'],'end':edge['end'],'measure':measure})
     rows.append({'body':body,'faces':t['faces'],'edges':edges})
    out[file]={'split':split,'bodies':rows}
 Path('build/oval-witness/solidcraft.json').write_text(json.dumps(out,indent=2))
asyncio.run(main())
