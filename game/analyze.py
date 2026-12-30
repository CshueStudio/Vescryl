# SPDX-License-Identifier: MPL-2.0
"""Export frametimes, counter checks, per-run statistics and per-arm medians."""
from collections import defaultdict
from pathlib import Path
from statistics import mean, median
from math import ceil
import argparse, csv, gzip, json, re, struct

GAME = Path(__file__).resolve().parent
WORK = GAME.parent/'build/mc'
ARMS = ('base','rust','sodium')
NEW_ARMS = ('rust','v2','sodium')
PHASES = ('static','rebuild')

def frames(path):
    return [value for value, in struct.iter_unpack('>q',path.read_bytes())]

def stats(values):
    times = sorted(values)
    slow = ceil(len(times)*.01)
    return dict(fps=round(1e9/mean(times),2),low1_fps=round(1e9/mean(times[-slow:]),2),
                p50_ms=round(median(times)/1e6,4),p99_ms=round(times[ceil(len(times)*.99)-1]/1e6,4),
                max_ms=round(times[-1]/1e6,4),over_16ms=sum(t>16_666_667 for t in times))

def compare(a,b):
    def load(path):
        return dict(line.split(' ',1) for line in (path/'mesh.txt').read_text().splitlines())
    left,right = load(a),load(b)
    common = left.keys() & right.keys()
    mismatch = sorted(key for key in common if left[key]!=right[key])
    out = dict(base=len(left),rust=len(right),common=len(common),different=mismatch,
               base_only=sorted(left.keys()-right.keys()),rust_only=sorted(right.keys()-left.keys()))
    def edits(path):
        return [line for line in (path/'report.txt').read_text().splitlines() if line.startswith('edit_')]
    changed = edits(a)
    if changed or edits(b):
        assert changed == edits(b) and len(changed)==6
        mesh = [entry.split('=',1)[1] for entry in changed[1:]]
        assert 'null' not in mesh and mesh[0]==mesh[2]==mesh[4] and mesh[1]==mesh[3]!=mesh[0]
        out['edit_steps'] = changed
    if not common or mismatch:
        raise ValueError(out)
    return out

def get_rows(directory,load):
    name = directory.name
    arm = name.rsplit('-',1)[1]
    lines = (directory/'report.txt').read_text().splitlines()
    def find(prefix):
        return next(line for line in lines if line.startswith(prefix))
    def array(key):
        return json.loads(find(key+'=').split('=',1)[1])
    scene = find('scene ')
    assert 'size=1920x1080 cap=260 vsync=false distance=10 pos=(96.0, 105.0, 32.0) yaw=0.0 pitch=27.0' in scene
    assert 'target=1920x1080' in find('target=')
    assert lines[-1]=='finished' and 'windowHidden=true' in lines
    assert 'Using graphics backend OpenGL' in (directory/'stdout.log').read_text()
    assert (arm in ('sodium','sodiumfx','iris','irisfx')) == ('- sodium 0.9.4+mc26.3' in (directory/'stdout.log').read_text())
    for phase in PHASES:
        times = frames(directory/(phase+'.bin'))
        raw = {k:int(v) for k,v in re.findall(r'(\w+)=(\d+)',find(phase+' '))}
        assert sum(times)==raw['ns'] and len(times)==raw['frames']==raw['draws'] and min(times)>0
        assert raw['pulses']==(12 if phase=='rebuild' else 0)
        if arm in ('v2','v3','v4','v4fx'):
            if arm!='v2': assert raw['cmd_reused']>0
            assert raw['calls']+raw['hits']==raw['compiled']
            assert raw['reused']>0
            if phase=='rebuild':
                assert raw['edits']==raw['patches']==64*12
                assert raw['quads']>0 and raw['batches']>0 and raw['hidden']>0
        else:
            assert raw['calls']==(raw['compiled'] if arm=='rust' else 0)
        if phase=='rebuild':
            assert raw['compiled']==sum(array('task_counts')) and min(array('task_counts'))>0
            assert min(array('completion_ns'))>0
            if arm=='rust': assert raw['hidden']>0
        if any(s.startswith('edit_signature=') for s in lines):
            assert phase!='static' or raw['compiled']==0
        raw.setdefault('cmd_reused',0)
        raw.setdefault('cmd_created',0)
        row = dict(run=name,arm=arm,phase=phase,**stats(times),**raw)
        row['last_compile_ms'] = round(median(array('completion_ns'))/1e6,3) if phase=='rebuild' else ''
        samples = load[name,phase]
        for f in ['other_cpu_pct','gpu_pct']:
            row[f] = round(median(float(s[f]) for s in samples),1) if samples else ''
        yield row,times

def write(path,rows):
    with path.open('w',newline='') as out:
        writer=csv.DictWriter(out,fieldnames=rows[0],lineterminator='\n')
        writer.writeheader()
        writer.writerows(rows)

def completed(prefix):
    return sorted((d for d in WORK.glob(prefix+'-*-*') if (d/'report.txt').is_file()),
                  key=lambda d:int(d.name.rsplit('-',2)[1]))

def export(prefix,out,loadfile,partial,arms=ARMS,extra=None):
    load = defaultdict(list)
    if loadfile and loadfile.exists():
        with loadfile.open() as f:
            for record in csv.DictReader(f):
                load[record['instance'],record['phase']].append(record)
    out.mkdir(exist_ok=True,parents=True)
    dirs=completed(prefix)
    if extra:
        dirs+=completed(extra)
        arms=(*arms,'v3')
    if not partial and (len(dirs)!=3*len(arms) or any(sum(d.name.endswith('-'+arm) for d in dirs)!=3 for arm in arms)):
        raise ValueError('Expected three completed runs per arm')
    if 'v2' in arms and dirs:
        signatures=[re.search(r'edit_signature=(-?\d+)',(d/'report.txt').read_text())[1] for d in dirs]
        assert len(set(signatures))==1 and all((d/'profile.csv').exists() for d in dirs)
    rows=[]
    with gzip.open(out/'frames.csv.gz','wt',newline='') as f:
        writer = csv.writer(f,lineterminator='\n')
        writer.writerow(['run','phase','frame','ns'])
        for d in dirs:
            for row,times in get_rows(d,load):
                rows.append(row)
                writer.writerows((d.name,row['phase'],i,t) for i,t in enumerate(times,1))
                print(d.name,row['phase'],row['fps'],row['low1_fps'],row['last_compile_ms'],row['other_cpu_pct'])
            (out/(d.name+'.txt')).write_text('\n'.join(s for s in (d/'report.txt').read_text().splitlines() if not s.startswith('waiting '))+'\n')
    if not rows: return
    write(out/'runs.csv',rows)
    summary=[]
    for phase in PHASES:
        for arm in arms:
            group = [r for r in rows if r['arm']==arm and r['phase']==phase]
            if not group: continue
            result=dict(arm=arm,phase=phase,runs=len(group))
            for field in ['fps','low1_fps','p50_ms','p99_ms','last_compile_ms','other_cpu_pct','gpu_pct']:
                vals = [r[field] for r in group if r[field]!='']
                result[field] = median(vals) if vals else ''
            result.update(min_fps=min(r['fps'] for r in group),max_fps=max(r['fps'] for r in group),
                          gc_count=sum(r['gc_count'] for r in group),gc_ms=sum(r['gc_ms'] for r in group))
            summary.append(result)
    write(out/'summary.csv',summary)

def profile(prefix,out,extra=None,dirs=None):
    out.mkdir(exist_ok=True,parents=True)
    rows,summary=[],[]
    if dirs is None: dirs=completed(prefix)+(completed(extra) if extra else [])
    for d in dirs:
        if not (d/'profile.csv').exists() or not (d/'report.txt').exists(): continue
        arm = d.name.rsplit('-',1)[1]
        with (d/'profile.csv').open() as f:
            data=[{key:int(value) for key,value in row.items()} for row in csv.DictReader(f)]
        assert len(data)==12
        report=(d/'report.txt').read_text()
        tasks=json.loads(re.search(r'task_counts=(.+)',report).group(1))
        assert tasks==[r['tasks'] for r in data] and min(tasks)>0
        # Each profile row records the exact frame count between requests.
        # Include the first interval after each pulse in the early window.
        times = frames(d/'rebuild.bin')
        offset = 0
        for r in data:
            assert r['worker_cpu_ns']>0 and r['worker_heap_bytes']>=0
            segment=times[offset:offset+r['frames']]
            offset+=r['frames']
            peak=max(segment)
            elapsed = 0
            early = []
            for dt in segment:
                if elapsed>=100_000_000: break
                early.append(dt)
                elapsed+=dt
            r.update(first_ms=round(segment[0]/1e6,4),
                     peak100_ms=round(max(early)/1e6,4),
                     peak_ms=round(peak/1e6,4),
                     peak_begin_ms=round(sum(segment[:segment.index(peak)])/1e6,4))
            rows.append(dict(run=d.name,arm=arm,**r))
        assert offset==len(times)
        # CPU/heap means exclude the first four requests. The spike metrics
        # below use all 12 requests, including the very first.
        total={key:sum(r[key] for r in data[4:]) for key in data[0]}
        summary.append(dict(run=d.name,arm=arm,pulses=8,tasks=total['tasks'],
                    peak100_ms=round(median(r['peak100_ms'] for r in data),3),
                    first_ms=round(median(r['first_ms'] for r in data),3),
                    worker_cpu_ms_per_pulse=round(total['worker_cpu_ns']/8e6,3),
                    worker_heap_mib_per_pulse=round(total['worker_heap_bytes']/8/2**20,4),
                    main_cpu_us_per_frame=round(total['main_cpu_ns']/total['frames']/1e3,2),
                    main_heap_kib_per_frame=round(total['main_heap_bytes']/total['frames']/1024,2)))
    if not rows: raise ValueError('No completed profiles')
    write(out/'profiles.csv',rows)
    write(out/'profile-summary.csv',summary)
    medians=[]
    for arm in dict.fromkeys(r['arm'] for r in summary):
        group=[r for r in summary if r['arm']==arm]
        result=dict(arm=arm,runs=len(group))
        for field in list(summary[0])[2:]:
            result[field]=median([item[field] for item in group])
        medians.append(result)
    write(out/'profile-medians.csv',medians)

if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('--prefix',default='render')
    ap.add_argument('--extra-prefix')
    ap.add_argument('--compare',action='store_true')
    ap.add_argument('--profile',action='store_true')
    ap.add_argument('--partial',action='store_true')
    ap.add_argument('--out',type=Path,default=WORK/'export')
    ap.add_argument('--load',type=Path)
    ap.add_argument('--check-mesh',nargs=2,type=Path)
    args=ap.parse_args()
    if args.profile:
        profile(args.prefix,args.out,args.extra_prefix)
    elif args.check_mesh:
        print(json.dumps(compare(*args.check_mesh),indent=2))
    else:
        export(args.prefix,args.out,args.load,args.partial,NEW_ARMS if args.compare else ARMS,args.extra_prefix)
        if args.compare:
            profile(args.prefix,args.out,args.extra_prefix)
