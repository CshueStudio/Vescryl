# SPDX-License-Identifier: MPL-2.0
"""Isolated diagnostic scene. Never modifies the benchmark world or enters benchmark summaries."""
import argparse,os,re,shutil,subprocess
from pathlib import Path
import run,world,high_pack

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('prefix')
    parser.add_argument('--eula',type=Path,required=True)
    args=parser.parse_args()
    if not re.fullmatch('[a-zA-Z0-9_]+',args.prefix):raise ValueError('simple prefix required')
    name=args.prefix+'-1-v8'
    if (run.WORK/name).exists():raise FileExistsError(name)
    server=run.WORK/'server'
    clone='labModels_'+args.prefix
    os.environ.update(LAB_FLIGHT='1',LAB_LAPS='1',LAB_SERIES8='1',LAB_CHECK_IMAGE='1',LAB_UNBOUND='0',LAB_MOVIE='0')
    high_pack.prepare(True)
    subprocess.run(['cargo','build','--release','--locked','--offline'],check=True,cwd=run.ROOT/'shader')
    cp=run.build()
    shutil.copytree(server/'bench',server/clone,ignore=shutil.ignore_patterns('session.lock'))
    world.PROPERTIES=world.PROPERTIES.replace('level-name=bench','level-name='+clone).replace('difficulty=peaceful','difficulty=normal')
    settings=server/'server.properties'
    old=settings.read_bytes()
    try:
        with world.open_world(server,run.LOOM/'26.3/minecraft-server.jar',args.eula) as send:
            def command(line):
                send(line)
                if line.startswith('tp '):
                    for cmd in [
                        'fill 90 115 44 102 115 48 minecraft:stone',
                        'setblock 92 116 46 minecraft:chest[facing=north]',
                        'setblock 94 116 46 minecraft:ender_chest[facing=north]',
                        'setblock 96 116 46 minecraft:blue_shulker_box',
                        'summon minecraft:slime 98.5 116 46.5 {Size:2,NoAI:1b,NoGravity:1b,PersistenceRequired:1b}',
                        'summon minecraft:sheep 100.5 116 46.5 {NoAI:1b,NoGravity:1b,PersistenceRequired:1b}']:
                        send(cmd)
            run.launch(cp,'v8',name,command)
    finally:
        settings.write_bytes(old)
    log=(run.WORK/name/'stdout.log').read_text()
    counts=re.search('LAB model_measured opaque=(\\d+) translucent=(\\d+) block=(\\d+) shadows=(\\d+)',log)
    assert counts and min(map(int,counts.groups()))>0
    print(counts[0])
if __name__=='__main__':main()
