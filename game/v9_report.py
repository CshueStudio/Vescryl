# SPDX-License-Identifier: MPL-2.0
"""Audit V9 and V10 GPU counters and pass timers without a client or graphics driver."""
from pathlib import Path
from statistics import median
import csv,gzip,itertools,re
from analyze import write

STAGES=('prepare shadow_static shadow_restore shadow_dynamic sky terrain_near occlusion '
        'terrain_far models mc_depth deferred1 water translucent_models composite '
        'composite1 composite4 composite5 composite6 composite7 final').split()

def rows(path):
    with path.open() as f:return list(csv.DictReader(f))

def record(log,run):
    def single(key,prefix='v9'):
        matches=[line for line in log.splitlines() if line.startswith('LAB '+prefix+'_'+key+' ')]
        assert len(matches)==1,(key,len(matches))
        return {k:int(v) for k,v in re.findall(r'(\w+)=(\d+)',matches[0])}
    assert single('enabled')==dict(mdi=1,compute=1,shadow_cache=1,persistent=1,timers=1)
    for name in ('depth_probe','water_probe'):
        assert single(name)==dict(compared=1920*1080,differing=0)
    m=single('measured')
    assert m['frames']>0 and m['scene']==m['tested']==m['kept']+m['frustum']+m['occluded']
    assert m['frames']==m['cache_hits']+m['rebuilds']
    assert 0<m['mdi']<=6*m['frames'] and m['commands']>m['mdi']
    assert 0<m['samples']<=(m['frames']+15)//16
    assert min(m[k] for k in ('frustum','occluded','kept','copies','vertices_bytes','rebuilds','peak'))>0
    if run.endswith(('-v11','-v13')):
        assert m['saved']==m['cache_hits']==0 and m['rebuilds']==m['frames']
    else:
        assert min(m['saved'],m['cache_hits'])>0
    assert m['bytes']==m['vertices_bytes']+32*m['commands']
    assert m['peak']<=768*1024**2
    if run.endswith(('-v10','-v11','-v13')):
        assert single('water','v10')==dict(linked=1,depth_reuse=1,squared_error=1)
        m.update(single('measured','v10'))
        m.update(single('graph','v10'))
        assert m['meshlets']>m['rejected_groups']>=m['backfaces']>0
        assert m['outside']+m['backfaces']==m['frustum']
        assert m['far_quads']>m['lod_quads']>=m['lod_sections']>0
        assert m['shadow_candidates']>m['shadow_skipped'] and m['shadow_lod_quads']>0
        assert (m['shadow_skipped']==0)==run.endswith(('-v11','-v13'))
        assert m['water_calls']==m['frames'] and m['depth_copies']==2*m['frames']
        assert m['hits']>10*m['frames'] and m['sets']>=10
        m['lod_pct']=round(100*m['lod_quads']/m['far_quads'],3)
        m['group_pct']=round(100*m['rejected_groups']/m['meshlets'],3)
    stages=[]
    for name,n,total,maximum in re.findall(r'LAB v9_pass stage=(\w+) samples=(\d+) total_ns=(\d+) max_ns=(\d+)',log):
        assert int(n)==m['samples'] and 0<=int(maximum)<=int(total)
        stages.append(dict(run=run,stage=name,samples=int(n),total_ns=int(total),
                           avg_ms=round(int(total)/int(n)/1e6,6),max_ns=int(maximum)))
    assert [s['stage'] for s in stages]==STAGES
    assert sum(s['total_ns'] for s in stages)>0
    return dict(run=run,**m,cache_pct=round(100*m['cache_hits']/m['frames'],3),
                culled_pct=round(100*(1-m['kept']/m['tested']),3),
                mdi_per_frame=round(m['mdi']/m['frames'],3)),stages

def summary(stages):
    results=[]
    for name in STAGES:
        group=[s for s in stages if s['stage']==name]
        total=sum(s['total_ns'] for s in group)
        n=sum(s['samples'] for s in group)
        results.append(dict(stage=name,samples=n,weighted_mean_ms=round(total/n/1e6,6),
                            median_run_ms=median(s['avg_ms'] for s in group),
                            max_ms=max(s['max_ns'] for s in group)/1e6))
    return results

def slow_frames(folder):
    """Report the closest logged ZGC safepoint interval to each run's 0.1% tail."""
    result=[]
    with gzip.open(folder/'frames.csv.gz','rt') as source:
        for run,items in itertools.groupby(csv.DictReader(source),key=lambda r:r['run']):
            log=(folder/(run+'-gc.txt')).read_text()
            origin=int(re.search(r'start_ms=(\d+)',log)[1])*1_000_000
            stops=[(int(t)-origin-int(dt),int(t)-origin) for t,dt in re.findall(
                r'\[(\d+)ns\] Safepoint .*?Total: (\d+) ns',log)]
            t=0
            intervals=[]
            for r in items:
                dt=int(r['ns'])
                intervals.append((dt,t,int(r['frame'])))
                t+=dt
            k=(len(intervals)+999)//1000
            for dt,start,frame in sorted(intervals,key=lambda x:-x[0])[:k]:
                gap=min((max(0,a-start-dt,start-b) for a,b in stops),default=None)
                result.append(dict(run=run,frame=frame,start_ms=round(start/1e6,3),
                                   duration_ms=round(dt/1e6,4),
                                   nearest_zgc_safepoint_ms='' if gap is None else round(gap/1e6,3)))
    return result

def export_gpu(dirs,out):
    records=[];stages=[]
    for d in dirs:
        log=(d/'stdout.log').read_text()
        assert 'LAB captured=' not in log and not (d/'movie.rgba').exists()
        if not d.name.endswith(('-v9','-v10','-v11','-v13')):
            assert 'LAB v9_enabled' not in log
            continue
        proof='\n'.join(line for line in log.splitlines() if line.startswith(('LAB v9_','LAB v10_')))+'\n'
        (out/(d.name+'-gpu.txt')).write_text(proof)
        m,group=record(proof,d.name)
        records.append(m);stages.extend(group)
    if records:
        write(out/'gpu.csv',records)
        write(out/'passes.csv',stages)
        write(out/'pass-summary.csv',summary(stages))
        write(out/'slow-frames.csv',slow_frames(out))
        verify_gpu(out)

def verify_gpu(folder):
    metrics=[];stages=[]
    for r in rows(folder/'runs.csv'):
        if r['arm'] not in ('v9','v10','v11','v13'):continue
        m,group=record((folder/(r['run']+'-gpu.txt')).read_text(),r['run'])
        assert m['frames']==int(r['frames'])
        assert m['scene']==int(r['terrain_draws'])+int(r['translucent_draws'])
        transfers=m['frames'] if r['arm'] in ('v10','v11','v13') else m['mdi']
        assert m['copies']-transfers==int(r['native_uploads'])
        metrics.append(m);stages.extend(group)
    for name,items in [('gpu',metrics),('passes',stages),('pass-summary',summary(stages)),
                       ('slow-frames',slow_frames(folder))]:
        assert rows(folder/(name+'.csv'))==[{k:str(v) for k,v in r.items()} for r in items]
    print('GPU verified:',sum(m['tested'] for m in metrics),'candidates,',
          sum(m['samples'] for m in metrics),'timed frames,',len(STAGES),'passes')
