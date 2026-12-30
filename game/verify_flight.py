# SPDX-License-Identifier: MPL-2.0
"""Recompute the flight numbers from the exported files. Needs only Python."""
from pathlib import Path
import sys, csv, gzip, math, re
from collections import Counter
from itertools import groupby
from statistics import median

def check(folder,extra=False,independent=False):
    def read(name):
        with (folder/name).open() as f: return list(csv.DictReader(f))
    rows=read('runs.csv')
    version='v13' if any(r['arm']=='v13' for r in rows) else 'v11' if any(r['arm']=='v11' for r in rows) else 'v10' if any(r['arm']=='v10' for r in rows) else 'v9' if any(r['arm']=='v9' for r in rows) else 'v8' if any(r['arm']=='v8' for r in rows) else 'v7'
    expected=(version,'iris') if independent else ('v5','sodium','v5pack','sodiumpack','v5iris','iris')
    repeat=version=='v13' and len(rows)==8
    if independent:
        order=[version,'iris'] if extra else [version,'iris','iris',version,version,'iris']
        if repeat:order.extend([version,'iris'])
        assert [r['arm'] for r in rows]==order
        evidence=(folder/'renderers.txt').read_text()
    assert Counter(r['arm'] for r in rows)==Counter(dict.fromkeys(expected,1 if extra else 4 if repeat else 3))
    index={r['run']:r for r in rows}
    assert len(index)==len(rows)
    pooled={key:[] for key in expected}
    if version in ('v11','v13'):
        laps={(r['run'],int(r['lap'])):r for r in read('laps.csv')}
        assert len(laps)==len(rows)*2
        with gzip.open(folder/'path.csv.gz','rt') as route:
            # Tick 480 is rendered in the next frame, which completes lap 1.
            ends={p['run']:int(p['frames'])+1 for p in csv.DictReader(route) if p['tick']=='480'}
    if version in ('v10','v11','v13'):
        trace={key:list(intervals) for key,intervals in groupby(read('seconds.csv'),key=lambda r:r['run'])}
        assert set(trace)==set(index)
    validated=set()
    count=0
    with gzip.open(folder/'frames.csv.gz','rt') as source:
        for key,items in groupby(csv.DictReader(source),lambda d:d['run']):
            assert key not in validated
            validated.add(key)
            row=index[key]
            times=[]
            for i,sample in enumerate(items,1):
                assert i==int(sample['frame'])
                times.append(int(sample['ns']))
            if version in ('v10','v11','v13'):
                at=elapsed=0
                for sec,item in enumerate(trace[key],1):
                    assert int(item['second'])==sec
                    end=at+int(item['frames'])
                    section=times[at:end]
                    assert sum(section)==int(item['ns']) and round(max(section)/1e6,4)==float(item['worst'])
                    elapsed+=sum(section)
                    assert elapsed-section[-1]<sec*10**9 and (end==len(times) or elapsed>=sec*10**9)
                    at=end
                assert at==len(times)
            if version in ('v11','v13'):
                boundary=ends[key]
                for lap,interval in enumerate((times[:boundary],times[boundary:]),1):
                    item=laps[key,lap]
                    assert len(interval)==int(item['frames']) and sum(interval)==int(item['ns'])
                    slow=sorted(interval,reverse=True)
                    for divisor,field in [(1,'avg'),(100,'low1'),(1000,'low01')]:
                        k=math.ceil(len(interval)/divisor)
                        assert float(item[field])==round(1e9*k/sum(slow[:k]),3)
            pooled[row['arm']].extend(times)
            times.sort()
            n=len(times);count+=n
            assert n==int(row['frames'])==int(row['draws']) and min(times)>0
            assert sum(times)==int(row['ns'])
            assert round(n*1e9/sum(times),3)==float(row['avg'])
            for factor,field,sz in [(100,'low1','slow1'),(1000,'low01','slow01')]:
                k=math.ceil(n/factor)
                assert k==int(row[sz])
                assert round(1e9*k/sum(times[-k:]),3)==float(row[field])
            assert sum(t>16_666_667 for t in times)==int(row['over16'])
            assert sum(t>33_333_333 for t in times)==int(row['over33'])
            if row['arm'].endswith('pack'): assert int(row['post_draws'])==n
            if row['arm'].startswith('v5'): assert 0<int(row['recycled'])<=int(row['leases'])
            if row['arm']=='v5iris': assert int(row['compat_calls'])>0
            report=(folder/(key+'.txt')).read_text()
            assert report.endswith('finished\n')
            if independent:
                assert row['missing']=='0' and row['ticks']=='960'
                assert int(row['loaded'])>0 and int(row['drops'])>0 and int(row['compiled'])>0
                assert math.isclose(int(row['travel_mm'])/1000,1216.896)
                assert int(row['camera_mm'])>=1150000 and int(row['max_step_mm'])<=1500
                assert 'scene size=1920x1080 distance=10 cap=260 vsync=false' in report
                section=evidence.split('['+key+']\n')[1].split('\n\n')[0]
                if version in ('v8','v9','v10','v11','v13'):
                    lines=(folder/(key+'-gc.txt')).read_text()
                    events=[float(t) for t in re.findall(r'Pause [^\n]+? ([\d.]+)ms$',lines,re.M)]
                    points=[int(t)/1e6 for t in re.findall(r'Total: (\d+) ns',lines)]
                    assert len(events)==int(row['pause_events'])
                    assert max(events,default=0)==float(row['pause_max_ms'])
                    assert round(sum(events),4)==float(row['pause_total_ms'])
                    assert max(points,default=0)==float(row['gc_safepoint_max_ms'])
                if row['arm']==version:
                    assert 'sodium 0.9' not in section and 'iris 1.12' not in section
                    assert section.count('high_link=')==(15 if version in ('v8','v9','v10','v11','v13') else 12) and 'high_profile=HIGH ' in section
                    if version in ('v8','v9','v10','v11','v13'):
                        assert int(row['bypassed'])>0 and int(row['upload_bytes'])==int(row['copied'])==0
                        assert int(row['model_shadows'])==sum(int(row['model_'+key]) for key in ('opaque','translucent','block'))
                    assert 'high_measured frames='+str(n)+' ' in section
                    assert int(row['high_frames'])==int(row['native_draw_frames'])==n
                    assert int(row['missing_meshes'])==0 and int(row['high_heap_bytes'])>=0
                    assert all(int(row[col])>=n for col in ['terrain_draws','shadow_draws'])
                    assert all(int(row[col])>0 for col in ['depth_pixels','normal_pixels','material_pixels','shadow_pixels','translucent_draws','native_uploads'])
                else:
                    assert 'sodium 0.9.4' in section and 'iris 1.12.3' in section
                    assert 'Profile: HIGH (+0 options changed by user)' in section
                    assert section.count('iris_pack=ComplementaryReimagined_r5.10.1.zip active=true')==2
    assert validated==set(index)
    with gzip.open(folder/'path.csv.gz','rt') as source:
        for key,items in groupby(csv.DictReader(source),lambda d:d['run']):
            validated.remove(key)
            route=list(items)
            assert len(route)==961
            length=0
            for tick,v in enumerate(route):
                assert tick==int(v['tick'])
                x,y,z=map(float,[v['x'],v['y'],v['z']])
                theta=math.radians(0.75*tick)
                assert abs(x-192+96*math.cos(theta))<.00001
                assert abs(y-122-9*math.sin(2*theta))<.00001
                assert abs(z-32-96*math.sin(theta))<.00001
                if tick: length+=math.dist(prev,(x,y,z))
                prev=x,y,z
            assert round(length*1000)==int(index[key]['travel_mm'])
    assert not validated
    if version in ('v9','v10','v11','v13'):
        from v9_report import verify_gpu
        verify_gpu(folder)
        if version in ('v10','v11','v13'):
            import route_times
            route_times.verify(folder)
    if version in ('v8','v9','v10','v11','v13') and not extra:
        for row in read('pooled.csv'):
            samples=sorted(pooled[row['arm']],reverse=True)
            n=len(samples)
            assert n==int(row['frames'])
            for divisor,key in [(1,'avg'),(100,'low1'),(1000,'low01')]:
                k=math.ceil(n/divisor)
                assert float(row[key])==round(1e9*k/sum(samples[:k]),3)
    if version in ('v11','v13'):
        import v11_report
        v11_report.verify(folder,content=version=='v13')
        if version=='v11':v11_report.verify_extra(folder)
    summary=read('summary.csv')
    assert len(summary)==len(expected)
    for group in summary:
        arm=group['arm']
        matches=[r for r in rows if r['arm']==arm]
        for k in ['avg','low1','low01','worst','gpu_pct','cpu_other']:
            assert float(group[k])==median(float(r[k]) for r in matches)
        for k in ['frames','gc_ms','over16','missing']:
            assert int(group[k])==sum(int(r[k]) for r in matches)
    print(f'Validated {count:,} frames, {len(index)*960:,} flight ticks and {len(summary)} summaries.')

if __name__=='__main__':
    target=Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).resolve().parent/'results-flight'
    check(target,independent=(target/'pairs.csv').is_file())
    if (target/'final').exists(): check(target/'final',extra=True,independent=True)
    if (target/'extra').exists(): check(target/'extra',True)
