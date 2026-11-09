import asyncio, json
from pathlib import Path
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import build_frame
stock={'stock_length_mm':900,'trim_start_mm':20,'reverse':False,'roll_deg':0,'source':'Independent study', 'stations':[{'s_mm':s,'kind':'round','width_mm':32,'height_mm':32,'wall_mm':1.1} for s in (0,900)],'bends':[{'fraction':.3,'offset_mm':15,'radius_mm':80},{'fraction':.65,'offset_mm':-10,'radius_mm':80}]}
async def main():
    result=await build_frame(FrameSpec(tube_overrides={'seat_tube':stock}),root=Path('build/curved-witness'))
    print(result['directory'])
asyncio.run(main())
