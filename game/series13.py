# SPDX-License-Identifier: MPL-2.0
"""Isolated V13 flight with matched, pinned content on both sides."""
import argparse, hashlib, json, math, os, re, shutil, subprocess, time
from pathlib import Path
import run, world, high_pack

BASE=run.WORK/'v13lab'
MACAW=('mcwfurnitures:oak_chair','mcwroofs:oak_planks_roof','mcwbridges:oak_rail_bridge',
       'mcwlights:oak_tiki_torch','mcwdoors:oak_barn_door')
EXTRAS=('farmersdelight:stove','farmersdelight:oak_cabinet','friendsandfoes:birch_beehive',
        'techreborn:advanced_machine_frame','techreborn:advanced_solar_panel',
        'create:andesite_casing','create:cogwheel','create:mechanical_press')
JOBS=['v13','iris','iris','v13','v13','iris']

def fixtures(fabric):
    # On the route, slightly ahead of each 45 degree landmark.
    for i in range(8):
        a=math.pi*i/4
        x=round(192-96*math.cos(a)+16*math.sin(a))
        z=round(32+96*math.sin(a)+16*math.cos(a))
        y=round(114+9*math.sin(2*a))
        blocks=MACAW+(EXTRAS if fabric else ())
        yield (x,y,z),[(x-6+2*(k%7),y,z-3+3*(k//7),b) for k,b in enumerate(blocks*2)]

def prepare_scene(send,srv,fabric):
    layouts=list(fixtures(fabric))
    for (x,y,z),_ in layouts:
        send(f'forceload add {x-7} {z-5} {x+7} {z+8}')
    time.sleep(3)
    for (x,y,z),blocks in layouts:
        send(f'fill {x-7} {y} {z-5} {x+7} {y+4} {z+8} air')
        send(f'fill {x-7} {y-1} {z-5} {x+7} {y-1} {z+8} minecraft:stone_bricks')
        for a,b,c,block in blocks:
            send(f'setblock {a} {b} {c} {block}')
            if block.endswith('_door'):send(f'setblock {a} {b+1} {c} {block}[half=upper]')
    send('forceload remove all\nsave-all flush\nsay staged13')
    deadline=time.monotonic()+45
    while 'staged13' not in (srv/'stdout.log').read_text():
        if time.monotonic()>deadline:raise RuntimeError('fixture setup stalled')
        time.sleep(.2)

class Platform:
    def __init__(self,name):
        self.name=name
        self.fabric=name=='fabric'
        self.key='neo' if name=='neoforge' else name
        self.srv=BASE/('srv' if self.fabric else 'server-'+self.key)
        if not self.fabric:
            import multiloader
            self.version=multiloader.install(self.key)
        self.mods={}
        for rel,url,digest in json.loads((run.GAME/'resources/content13.json').read_text()):
            if not rel.startswith(name+'/') or 'RebornCore' in rel:continue
            p=BASE/rel
            if not p.exists():
                p.parent.mkdir(exist_ok=True,parents=True)
                subprocess.run(['curl','--retry','3','-fsSL',url,'-o',p],check=True)
            if hashlib.sha512(p.read_bytes()).hexdigest()!=digest:raise ValueError(rel)
            self.mods[p]=digest

    def stage(self,path,iris=False):
        dest=path/'mods'
        dest.mkdir(exist_ok=True)
        entries={}
        for p,digest in self.mods.items():
            if p.name.startswith(('iris-','sodium-')) and not iris:continue
            shutil.copyfile(p,dest/p.name)
            entries[p.name]=digest
        (path/'content.json').write_text(json.dumps(entries,sort_keys=True,indent=1))
        if path==self.srv and set(entries)!={p.name for p in dest.glob('*.jar')}:raise RuntimeError('unexpected server mod')

    def stage_client(self,here,arm):
        self.stage(here,arm=='iris')
        with (here/'fixtures.txt').open('w') as out:
            for (x,y,z),blocks in fixtures(self.fabric):
                for row in blocks:print(*row,file=out)

    def serve(self,cp):
        self.srv.mkdir(exist_ok=True,parents=True)
        self.stage(self.srv)
        if not (self.srv/'bench').exists():
            shutil.copytree(run.WORK/'server/bench',self.srv/'bench',ignore=shutil.ignore_patterns('session.lock'))
        args=['java','-Xms512M','-Xmx3G','-XX:ActiveProcessorCount=4']
        if self.fabric:
            return args+['-Dfabric.development=true','-Dfabric.defaultModDistributionNamespace=official',
                         '-Dfabric.defaultMixinRemapType=static','-cp',cp,'net.fabricmc.loader.impl.launch.knot.KnotServer','nogui']
        return args+['@'+str(next(self.srv.glob('libraries/net/*forge*/*forge/*/unix_args.txt')).relative_to(self.srv)),'nogui']

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('loader',choices=['fabric','neoforge','forge'])
    ap.add_argument('prefix')
    ap.add_argument('arms',nargs='*',choices=['v13','iris','series'])
    ap.add_argument('--eula',required=True,type=Path)
    ap.add_argument('--start',type=int,default=1)
    a=ap.parse_args()
    if not re.fullmatch(r'\w+',a.prefix):ap.error('invalid prefix')
    arms=JOBS if a.arms==['series'] else a.arms
    if 'series' in arms or not arms:ap.error('select series or explicit arms')
    if a.loader=='forge' and 'iris' in arms:ap.error('no matched Forge 26.3 Iris jar')
    jobs=[(arm,f'{a.prefix}-{i}-{arm}') for i,arm in enumerate(arms,a.start)]
    if any((run.WORK/name).exists() for _,name in jobs):ap.error('output exists')
    p=Platform(a.loader)
    os.environ.update(LAB_AZURE=str(int(p.fabric)),LAB_COMPAT='1',LAB_CLIMATE='1',LAB_FLIGHT='1',LAB_LAPS='2',
                      LAB_SERIES8='1',LAB_CHECK_IMAGE='1',LAB_CONTENT_PROBE='0',LAB_MOVIE='0',LAB_UNBOUND='0',LAB_EDITS='0',LAB_MOTION='0')
    high_pack.prepare(True)
    subprocess.run(['cargo','build','--release','--locked','--offline'],cwd=run.ROOT/'shader',check=True)
    cp=run.build()
    with world.open_world(p.srv,run.LOOM/'26.3/minecraft-server.jar',a.eula,command=p.serve(cp)) as send:
        prepare_scene(send,p.srv,p.fabric)
        for arm,name in jobs:
            run.launch(cp,arm,name,send,server_dir=p.srv,platform=p)

if __name__=='__main__':main()
