import asyncio, json, sys
from pathlib import Path
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import build_frame
stock={'stock_length_mm':900,'trim_start_mm':20,'reverse':False,'roll_deg':0,'source':'Independent study', 'stations':[{'s_mm':s,'kind':'round','width_mm':32,'height_mm':32,'wall_mm':1.1} for s in (0,900)],'bends':[{'fraction':.3,'offset_mm':15,'radius_mm':80},{'fraction':.65,'offset_mm':-10,'radius_mm':80}]}
role = 'seat_tube'
root = Path('build/curved-witness')
if '--oval' in sys.argv:
    role = 'top_tube'
    root = Path('build/oval-witness')
    stock = {'stock_length_mm':900,'trim_start_mm':20,'reverse':False,'roll_deg':15,
             'source':'Independent study', 'stations':[{'s_mm':s,'kind':'oval','width_mm':36,
             'height_mm':26,'wall_mm':0.8} for s in (0,900)]}
if {'--curved-oval', '--curved-oval-variable'}.intersection(sys.argv):
    root = Path('build/curved-oval-witness')
    stock['roll_deg'] = 15
    stock['stations'] = [
        {'s_mm': s, 'kind': 'oval', 'width_mm': 36, 'height_mm': 26, 'wall_mm': .8}
        for s in (0, 900)
    ]
    if '--curved-oval-variable' in sys.argv:
        root = Path('build/curved-variable-witness')
        dimensions = [(0, 36, 26, .9), (300, 37.5, 27, .75),
                      (550, 36, 26, .85), (900, 36, 26, .85)]
        stock['stations'] = [
            {'s_mm': s, 'kind': 'oval', 'width_mm': width, 'height_mm': height, 'wall_mm': wall}
            for s, width, height, wall in dimensions
        ]


async def main():
    result=await build_frame(FrameSpec(tube_overrides={role:stock}),root=root)
    print(result['directory'])
asyncio.run(main())
