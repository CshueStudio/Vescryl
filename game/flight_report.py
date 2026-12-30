# SPDX-License-Identifier: MPL-2.0
"""Check real spectator trajectories, CPU/GPU samples, frame times and shader state."""
from pathlib import Path
from statistics import median
from collections import defaultdict,Counter
from math import cos,sin,pi,dist
import argparse,csv,gzip,re,hashlib
from analyze import frames,write,completed,WORK,GAME

ARMS=('v5','sodium','v5pack','sodiumpack','v5iris','iris')
def measure(t):
    # Integer ceil avoids rounding differences even for exact multiples.
    n=len(t)
    a=(n+99)//100; b=(n+999)//1000
    desc=sorted(t,reverse=True)
    return dict(avg=round(n*1e9/sum(t),3),low1=round(a*1e9/sum(desc[:a]),3),
            low01=round(b*1e9/sum(desc[:b]),3),slow1=a,slow01=b,
            p99=round(desc[n//100]/1e6,4),p999=round(desc[n//1000]/1e6,4),
            worst=round(desc[0]/1e6,4),over16=sum(v>16_666_667 for v in desc),
            over33=sum(v>33_333_333 for v in desc))

def validate_path(path,ticks,n):
    assert len(path)==ticks+1 and ticks==960
    last=-1
    for j,r in enumerate(path):
        a=j*2*pi/480
        xyz=tuple(map(float,[r[k] for k in 'xyz']))
        assert int(r['tick'])==j and dist(xyz,(192-96*cos(a),122+9*sin(2*a),32+96*sin(a)))<1e-5
        assert 0<=int(r['frames'])<=n and int(r['ns'])>last
        last=int(r['ns'])

def run(d,samples):
    arm=d.name.rsplit('-',1)[1]
    assert arm in ARMS or arm in ("v7","v8","v9","v10","v11","v13")
    report=(d/'report.txt').read_text()
    log=(d/'stdout.log').read_text()
    assert report.endswith('finished\n') and 'windowHidden=true' in report and 'flight_start' in report
    assert 'scene size=1920x1080 distance=10 cap=260 vsync=false yaw=0.0 pitch=27.0' in report
    assert 'inactivityFpsLimit:"minimized"' in (d/'options.txt').read_text()
    assert 'LAB target=1920x1080' in log and 'Using graphics backend OpenGL' in log
    assert ('- sodium 0.9.4+mc26.3' in log)==(arm not in ('v5','v5pack','v7','v8','v9','v10','v11','v13'))
    assert ('- iris 1.12.3+mc26.3' in log)==arm.endswith('iris')
    assert '- minecraft 26.3' in log and 'NVIDIA GeForce RTX 3060 Ti' in log
    t=frames(d/'flight.bin')
    raw={k:int(v) for k,v in re.findall(r'(\w+)=(\d+)',next(s for s in report.splitlines() if s.startswith('flight ')))}
    assert min(t)>0 and sum(t)==raw['ns'] and raw['frames']==raw['draws']==len(t)
    assert raw['travel_mm']==1216896 and raw['max_step_mm']<=1500 and raw['camera_mm']>1150000
    assert raw['loaded']>0 and raw['drops']>0 and raw['compiled']>0 and raw['gpu_samples']>0
    assert raw['budget_frames']>0 and raw['budget_changes']>0 and 1<=raw['min_budget']<=raw['max_budget']<=6
    if arm.startswith('v5') or arm=='v7':
        assert raw['leases']>0 and raw['recycled']>0 and raw['idle_bytes']<=64*1024**2
    else:
        assert raw['leases']==raw['recycled']==0
    if arm in ('v8','v9','v10','v11','v13'):
        assert raw['bypassed']>0 and raw['motion']>0 and raw['queued']>0 and raw['quads']>0 and raw['calls']>0
        assert raw['copied']==raw['uploaded']==raw['upload_bytes']==0
    elif arm in ('v5','v5pack','v7'):
        assert raw['motion']>0 and raw['queued']>=raw['uploaded']>0 and raw['quads']>0 and raw['calls']>0
    else:
        assert raw['calls']==raw['uploaded']==0
    assert (raw['compat_calls']>0)==(arm=='v5iris')
    evidence=[s.strip().split(']: ',1)[-1] for s in log.splitlines()
        if any(k in s for k in ['Using graphics device:', 'Using graphics backend OpenGL','- sodium 0.9.4','- iris 1.12.3',
        'Using shaderpack:', 'Profile: HIGH', 'LAB iris_pack=', 'LAB final_pack=', 'LAB target=', 'LAB finished',
        'not applying Indigo','Failed to resolve uniform inIceCaves','has no property with the name variant'])]
    if arm.endswith('pack'):
        assert 'LAB final_pack=Forest.zip linked=true' in log
        assert int(re.search(r'changed_rgb=(\d+)',log)[1])>100
        assert raw['post_draws']==raw['draws']
        pack=(d/'Forest.zip').read_bytes()
        assert pack==(GAME/'results-v4/Forest.zip').read_bytes()
        evidence.append('Forest.zip sha256='+hashlib.sha256(pack).hexdigest())
    else:
        assert raw['post_draws']==0
    if arm.endswith('iris'):
        assert 'Profile: HIGH (+0 options changed by user)' in log
        assert log.count('LAB iris_pack=ComplementaryReimagined_r5.10.1.zip active=true')==2
    with (d/'path.csv').open() as f:
        trajectory=list(csv.DictReader(f))
    validate_path(trajectory,raw['ticks'],len(t))
    assert int(trajectory[-1]['ns'])<=raw['ns']
    row=dict(run=d.name,arm=arm,**measure(t),**raw)
    row['main_kib']=round(raw['main_bytes']/raw['frames']/1024,2)
    row['reuse_pct']=round(100*raw['recycled']/raw['leases'],2) if raw['leases'] else ''
    row['gpu_span_ms']=round(raw['gpu_total_ns']/raw['gpu_samples']/1e6,3)
    row['cpu_other']=round(median(float(s['other_cpu_pct']) for s in samples),2) if samples else ''
    row['gpu_pct']=round(median(float(s['gpu_pct']) for s in samples),1) if samples else ''
    return row,t,trajectory,evidence

def export(prefixes,out,partial,arms=ARMS,repetitions=3):
    out.mkdir(parents=True,exist_ok=True)
    samples=defaultdict(list)
    dirs=[]
    for p in prefixes:
        dirs+=completed(p)
        with (WORK/(p+'-load.csv')).open() as f:
            for r in csv.DictReader(f):
                if r['phase']=='flight': samples[r['instance']].append(r)
    assert len({d.name for d in dirs})==len(dirs)
    if not partial:
        assert Counter(d.name.rsplit('-',1)[1] for d in dirs)==Counter({arm:repetitions for arm in arms})
    results=[]; evidence=[]; traces=[]; laps=[]
    with gzip.open(out/'frames.csv.gz','wt',newline='') as ts, gzip.open(out/'path.csv.gz','wt',newline='') as route:
        times=csv.writer(ts,lineterminator='\n'); times.writerow(['run','frame','ns'])
        poses=csv.writer(route,lineterminator='\n')
        poses.writerow(['run','tick','x','y','z','ns','frames','received','evicted','compiled'])
        for d in dirs:
            row,t,path,log=run(d,samples[d.name])
            if set(arms)&{'v8','v9','v10','v11','v13'}:
                from high_report import collect_gc
                collect_gc(d,row,out)
            if set(arms)&{'v7','v8','v9','v10','v11','v13'}:
                from high_report import verify_high
                verify_high(d,row,log)
            results.append(row)
            print(d.name,*(row[k] for k in ['avg','low1','low01','slow01','cpu_other','gpu_pct','missing']))
            times.writerows((d.name,i,x) for i,x in enumerate(t,1))
            poses.writerows((d.name,*item.values()) for item in path)
            evidence.extend(['['+d.name+']',*log,''])
            (out/(d.name+'.txt')).write_text((d/'report.txt').read_text())
            boundary=int(path[480]['frames'])+1
            for i,lap in enumerate((t[:boundary],t[boundary:]),1):
                laps.append(dict(run=d.name,lap=i,frames=len(lap),ns=sum(lap),**measure(lap)))
            elapsed=0; second=1; part=[]
            for idx,value in enumerate(t):
                elapsed+=value
                part.append(value)
                if elapsed>=second*10**9 or idx==len(t)-1:
                    traces.append(dict(run=d.name,second=second,frames=len(part),ns=sum(part),**measure(part)))
                    part=[];second+=1
    if not results: return
    write(out/'runs.csv',results); write(out/'laps.csv',laps); write(out/'seconds.csv',traces)
    write(out/'load.csv',[r for d in dirs for r in samples[d.name]])
    (out/'renderers.txt').write_text('\n'.join(evidence))
    summary=[]
    for arm in arms:
        items=[r for r in results if r['arm']==arm]
        if not items: continue
        row=dict(arm=arm,runs=len(items))
        for key in ['avg','low1','low01','p99','p999','worst','cpu_other','gpu_pct','main_kib','loaded',
                    'compiled','reuse_pct','gpu_span_ms','motion','uploaded','budget_changes']:
            vals=[r[key] for r in items if r[key]!='']
            row[key]=median(vals) if vals else ''
        for key in ['avg','low1','low01','slow01']:
            vals=[r[key] for r in items]
            row[key+'_min']=min(vals);row[key+'_max']=max(vals)
        for key in ['frames','over16','over33','gc_ms','gc_count','missing','dropped','oversized','leases','recycled']:
            row[key]=sum(r[key] for r in items)
        if set(arms)&{'v8','v9','v10','v11','v13'}:
            for key in ['pause_max_ms','gc_safepoint_max_ms']:
                row[key]=max(r[key] for r in items)
            row['pause_total_ms']=round(sum(r['pause_total_ms'] for r in items),4)
            row['pause_events']=sum(r['pause_events'] for r in items)
        summary.append(row)
    write(out/'summary.csv',summary)
    print(sum(r['frames'] for r in results),'verified frames')

if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('prefixes',nargs='+')
    ap.add_argument('--out',type=Path,default=GAME/'results-flight')
    ap.add_argument('--partial',action='store_true')
    args=ap.parse_args()
    export(args.prefixes,args.out,args.partial)
