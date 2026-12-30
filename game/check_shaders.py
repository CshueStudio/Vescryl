# SPDX-License-Identifier: MPL-2.0
"""Run the 26.3 Fabric post-processing fixtures in isolated client JVMs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import zipfile
import run
from world import open_world

OUT = run.GAME/'results-shader'
LAB = run.WORK/'shader-lab'
DEPTH = OUT/'DepthField.zip'
FILTER = LAB/'filterlite-shaders.zip'
SAT = LAB/'saturation-test3.zip'
FOREST = run.GAME/'results-v4/Forest.zip'
EXTERNAL = {
    FILTER:'9e27ca068f22b2a127b6280b0126fce86d1910707bf030f57550e55fbba88269f3340cf3d707dd735566cfc1d3c3bc38871d23ce704711e9d5b47efee08ff1d9',
    SAT:'0e8abc4214812de70f249c8ae79791210c7e82c6ee0ff56bdb3c90bcb8ce8149cd451ef8b7f27e12b962544eee6144f2e2a91cd338b8d2d3b65a8938197ddc03',
}
PACKS = {DEPTH:['composite','composite1','final'],FILTER:['final'],SAT:['composite'],FOREST:['final']}

def prepare():
    OUT.mkdir(exist_ok=True)
    base = run.ROOT/'shader/example'
    with zipfile.ZipFile(DEPTH,'w') as z:
        for f in sorted(base.rglob('*')):
            if f.is_file():
                z.writestr(zipfile.ZipInfo(f.relative_to(base).as_posix()),f.read_bytes())

def check_sources():
    for pack,expected in EXTERNAL.items():
        if hashlib.sha512(pack.read_bytes()).hexdigest()!=expected:
            raise ValueError('Unexpected shader ZIP '+pack.name)


def require(condition,reason):
    if not condition:
        raise ValueError(reason)

def metrics(line):
    return {k:int(v) for k,v in re.findall(r'\b(\w+)=(\d+)\b',line)}

def verify_client(pack,arm,here):
    report=(here/'report.txt').read_text().splitlines()
    log=(here/'stdout.log').read_text()
    require(report[-1]=='finished' and 'shader_error=' not in log,'incomplete client')
    require('Using graphics backend OpenGL' in log,'OpenGL backend required')
    require(any(row.startswith('target=1920x1080 ') and metrics(row)['sampled_colors']>=32 for row in report),'empty or resized output')
    iris=arm=='iris'
    copy=here/'shaderpacks'/pack.name if iris else here/'pack.zip'
    require(copy.read_bytes()==pack.read_bytes(),'pack changed')
    result=dict(pack=pack.name,sha512=hashlib.sha512(copy.read_bytes()).hexdigest(),
                backend='Sodium + Iris' if iris else 'Rust',phases={})
    for phase in ('static','rebuild'):
        lines=[r for r in report if r.startswith(phase+' ')]
        require(len(lines)==1,'missing phase '+phase)
        fields=metrics(lines[0])
        require(fields['frames']==fields['draws']>0,'missing draws')
        keys=['frames','draws','compiled','gc_count','gc_ms']
        if phase=='rebuild':
            require(fields['compiled']>0 and fields['pulses']==4,'no section updates')
        if not iris:
            require(fields['shader_frames']==fields['draws'],'missing shader frames')
            if phase=='rebuild':
                require(fields['quads']>0 and fields['compiled']==fields['uploaded'],'mesh pipeline incomplete')
            keys+=['shader_frames','shader_heap_bytes','quads','uploaded']
        result['phases'][phase]={k:fields[k] for k in keys}
    result['end_of_frame_warning']='Requested post effect does not exist: minecraft:end_of_frame' in log
    if iris:
        require(report.count(f'iris_pack={pack.name} active=true')==2,'Iris disabled or wrong ZIP')
        result['iris_api_checks']=2
        return result
    require(not re.search(r'^\s*- (iris|sodium) ',log,re.M),'unexpected mod')
    hardware=re.search(r'LAB shader_device=(.+) gl=(.+)',log)
    result['device'],result['gl']=hardware.groups()
    linked=re.findall(r'LAB shader_linked=(\w+) uniforms=(\d+) depth=(\w+)',log)
    require([t[0] for t in linked]==PACKS[pack],'unexpected pass order')
    diffs=re.findall(r'LAB shader_stage=(\d+) changed_rgb=(\d+)',log)
    require([int(t[0]) for t in diffs]==list(range(len(linked))),'pass probe missing')
    result['stages']=[dict(name=n,inputs=int(count),uses_depth=d=='true',changed_rgb=int(px))
                      for (n,count,d),(_,px) in zip(linked,diffs)]
    require(all(0<s['changed_rgb']<=1920*1080 for s in result['stages']),'unchanged stage')
    require(result['stages'][0]['uses_depth']==(pack==DEPTH),'unexpected depth sampler')
    probes=re.findall(r'LAB shader_probe passes=(\d+) changed_rgb=(\d+) pixels=(\d+) depth_min=(\S+) depth_max=(\S+)',log)
    require(len(probes)==1,'expected exactly one probe')
    (count,changed,total,near,far),=probes
    require(int(count)==len(linked) and 0<int(changed)<=int(total)==1920*1080,'bad output')
    require(0<=float(near)<float(far)<=1,'bad depth')
    result.update(changed_rgb=int(changed),pixels=int(total),depth_range=[float(near),float(far)])
    return result

def verify(jobs,names,prefix):
    results=[verify_client(pack,arm,run.WORK/name) for (pack,arm),name in zip(jobs,names)]
    phases=[p for row in results if row['backend']=='Rust' for p in row['phases'].values()]
    sums={k:sum(p[k] for p in phases) for k in ('frames','shader_frames','shader_heap_bytes','gc_count','gc_ms')}
    dest=run.WORK/f'{prefix}-verified.json'
    dest.write_text(json.dumps(dict(rust_totals=sums,runs=results),indent=2)+'\n')
    print(dest,sums)

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('--eula',type=Path)
    parser.add_argument('--verify-only',action='store_true')
    parser.add_argument('--prefix',required=True)
    parser.add_argument('--iris',action='store_true',help='Also load DepthField in stock Sodium and Iris')
    args=parser.parse_args()
    if not re.fullmatch(r'[a-zA-Z0-9_-]+',args.prefix):
        parser.error('Invalid run prefix')
    for flag in ('LAB_EDITS','LAB_FLIGHT','LAB_MOTION'):
        os.environ.pop(flag,None)
    check_sources()
    jobs=[(pack,'v6') for pack in PACKS]
    if args.iris:
        jobs.append((DEPTH,'iris'))
    names=[f'{args.prefix}-{i}-{arm}' for i,(_,arm) in enumerate(jobs,1)]
    if args.verify_only:
        verify(jobs,names,args.prefix)
        return
    if not args.eula:
        parser.error('An accepted --eula file is required for client runs')
    if any((run.WORK/name).exists() for name in names):
        parser.error('Output exists, choose a new prefix')
    prepare()
    subprocess.run(['cargo','build','--release','--offline','--locked'],cwd=run.ROOT/'shader',check=True)
    cp=run.build()
    with open_world(run.WORK/'server',run.LOOM/'26.3/minecraft-server.jar',args.eula) as send:
        for name,(pack,arm) in zip(names,jobs):
            os.environ['LAB_SHADER_ZIP']=str(pack)
            run.launch(cp,arm,name,send,check=True,iris_pack=pack if arm=='iris' else None)
    verify(jobs,names,args.prefix)

if __name__=='__main__':
    main()
