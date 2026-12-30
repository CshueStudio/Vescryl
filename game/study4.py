# SPDX-License-Identifier: MPL-2.0
"""Check and export comparable MC 26.3 runs, keeping every recorded frame."""
import argparse
import csv
import gzip
import json
import zipfile
import hashlib
import re
from collections import defaultdict
from statistics import median
from pathlib import Path
from analyze import GAME,WORK,PHASES,completed,get_rows,profile,write

def verify(d,row):
    name,arm,phase=row['run'],row['arm'],row['phase']
    report=(d/'report.txt').read_text()
    def array(key):
        return json.loads(re.search('^'+key+'=(.*)',report,re.M)[1])
    assert 'edit_signature=-1653799359' in report and (d/'profile.csv').is_file()
    assert row['ns']>=(10 if phase=='static' else 12)*10**9
    row.setdefault('post_draws',0)
    row['submit_ms']=''
    row['tasks_per_pulse']=''
    dispatcher=arm in ('v3','v4','v4fx')
    row['main_lock_us']=round(row['worst_lock_ns']/1000,2) if dispatcher else ''
    row['worker_lock_ms']=round(row['worker_lock_ns']/1e6,3) if dispatcher else ''
    row['upload_ms_per_pulse']=''
    row['queued_ms_per_task']=''
    if phase=='rebuild':
        row['tasks_per_pulse']=median(array('task_counts'))
    iris=arm in ('iris','irisfx')
    custom=arm in ('v4fx','sodiumfx')
    assert ('- iris 1.12.3' in (d/'stdout.log').read_text())==iris
    if iris:
        pack='Forest.zip' if arm=='irisfx' else 'ComplementaryReimagined_r5.10.1.zip'
        assert report.count('iris_pack='+pack+' active=true')==2
        if arm=='iris':
            assert 'Profile: HIGH (+0 options changed by user)' in (d/'stdout.log').read_text()
        if arm=='irisfx':
            with zipfile.ZipFile(d/'shaderpacks'/pack) as archive:
                assert archive.read('shaders/forest.glsl')==(GAME/'resources/Forest/shaders/forest.glsl').read_bytes()
    assert row['post_draws']==(row['frames'] if custom else 0)
    if custom:
        assert int(re.search(r'changed_rgb=(\d+)',report)[1])>=100
        assert (d/'forest.glsl').read_bytes()==(GAME/'resources/Forest/shaders/forest.glsl').read_bytes()
    if arm in ('v4','v4fx') and phase=='rebuild':
        times=array('submission_ns')
        assert len(times)==12 and 0<min(times)<=max(times)<1e9
        assert row['scheduled']==row['uploaded']==row['compiled']==row['queued']
        assert row['oversized']==row['dropped']==row['stale']==0
        assert 0<row['peak_bytes']<=1048576 and 0<row['peak_batch']<=6
        assert 0<row['scheduled']<=2*row['schedule_frames']
        row['submit_ms']=round(median(times)/1e6,3)
        row['upload_ms_per_pulse']=round(row['submit_ns']/12e6,3)
        row['queued_ms_per_task']=round(row['queue_wait_ns']/row['queued']/1e6,3)

def export(prefixes,out,partial=False):
    out.mkdir(exist_ok=True,parents=True)
    load=defaultdict(list)
    directories=[]
    for prefix in prefixes:
        directories+=completed(prefix)
        with (WORK/(prefix+'-load.csv')).open() as f:
            for record in csv.DictReader(f):
                load[record['instance'],record['phase']].append(record)
    if not partial:
        for prefix in prefixes:
            paths=[p for p in WORK.glob(prefix+'-*-*') if p.is_dir() and (p/'stdout.log').exists()]
            if len(paths)!=len(completed(prefix)): raise ValueError(f'Unfinished clients for {prefix}')
    if not directories or len(set(directories))!=len(directories): raise ValueError('Missing or duplicate clients')
    rows=[]
    evidence=[]
    with gzip.open(out/'frames.csv.gz','wt',newline='') as f:
        writer=csv.writer(f,lineterminator='\n')
        writer.writerow(['run','phase','frame','ns'])
        for d in directories:
            for row,times in get_rows(d,load):
                verify(d,row)
                rows.append(row)
                writer.writerows((d.name,row['phase'],i,t) for i,t in enumerate(times,1))
            lines=(d/'report.txt').read_text().splitlines()
            evidence.append('['+d.name+']')
            log=(d/'stdout.log').read_text().splitlines()
            for line in log:
                line=line.strip().split(']: ',1)[-1]
                if line.startswith(('- sodium ','- iris ','- minecraft ','- fabric-api ','- fabricloader ',
                                    'Profile: HIGH','Using shaderpack: ','Using graphics device: ',
                                    'Using graphics backend OpenGL','[Indigo] Different rendering')):
                    evidence.append(line)
            evidence.extend(s for s in lines if s.startswith(('iris_pack=','target=')))
            if (d/'forest.glsl').exists():
                evidence.append('forest.glsl sha256='+hashlib.sha256((d/'forest.glsl').read_bytes()).hexdigest())
            if (d/'shaderpacks/Forest.zip').exists():
                with zipfile.ZipFile(d/'shaderpacks/Forest.zip') as pack:
                    evidence.append('forest.glsl sha256='+hashlib.sha256(pack.read('shaders/forest.glsl')).hexdigest())
            evidence.append('')
            (out/(d.name+'.txt')).write_text('\n'.join(s for s in lines if not s.startswith('waiting '))+'\n')
    (out/'renderers.txt').write_text('\n'.join(evidence))
    write(out/'runs.csv',rows)
    write(out/'load.csv',[r for group in load.values() for r in group if r['phase'] in PHASES])
    profile(None,out,dirs=directories)
    profile_rows={r['run']:r for r in csv.DictReader((out/'profile-summary.csv').open())}
    arms=list(dict.fromkeys(r['arm'] for r in rows))
    summary=[]
    for phase in PHASES:
        for arm in arms:
            group=[r for r in rows if r['arm']==arm and r['phase']==phase]
            if not partial: assert len(group)==(5 if arm in ('sodiumfx','v4fx') else 3),(arm,len(group))
            result=dict(arm=arm,phase=phase,runs=len(group))
            for key in ['fps','low1_fps','p99_ms','max_ms','tasks_per_pulse','last_compile_ms','submit_ms',
                        'main_lock_us','worker_lock_ms','upload_ms_per_pulse','queued_ms_per_task',
                        'other_cpu_pct','gpu_pct']:
                values=[r[key] for r in group if r[key]!='']
                result[key]=median(values) if values else ''
            for key in ['peak100_ms','first_ms','main_heap_kib_per_frame','worker_cpu_ms_per_pulse','worker_heap_mib_per_pulse']:
                result[key]=median(float(profile_rows[r['run']][key]) for r in group) if phase=='rebuild' else ''
            result['low_min']=min(r['low1_fps'] for r in group)
            result['low_max']=max(r['low1_fps'] for r in group)
            for key in ['gc_count','gc_ms','over_16ms','frames']:
                result[key]=sum(r[key] for r in group)
            summary.append(result)
            print(phase,arm,*[result[k] for k in ('fps','low1_fps','low_min','low_max','last_compile_ms','submit_ms','peak100_ms','gc_ms','gpu_pct')])
    write(out/'summary.csv',summary)
    print(sum(r['frames'] for r in rows),'frames verified')

if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('prefixes',nargs='+')
    ap.add_argument('--partial',action='store_true')
    ap.add_argument('--out',type=Path,default=GAME/'results-v4')
    args=ap.parse_args()
    export(args.prefixes,args.out,args.partial)
