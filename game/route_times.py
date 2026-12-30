# SPDX-License-Identifier: MPL-2.0
"""Group frames by the latest recorded player tick at the *start* of a frame."""
import csv,gzip,sys
from bisect import bisect_right
from itertools import groupby
from pathlib import Path

def compute(folder):
    with gzip.open(folder/'path.csv.gz','rt') as stream:
        tracks={run:list(rows) for run,rows in groupby(csv.DictReader(stream),lambda r:r['run'])}
    with gzip.open(folder/'frames.csv.gz','rt') as stream:
        for run,frames in groupby(csv.DictReader(stream),lambda r:r['run']):
            route=tracks.pop(run)
            ticks=[int(s['ns']) for s in route]
            assert ticks==sorted(ticks) and len(ticks)==961
            buckets=[[] for _ in route]
            now=0
            for frame in frames:
                idx=max(0,bisect_right(ticks,now)-1)
                dt=int(frame['ns'])
                buckets[idx].append((dt,int(frame['frame']),now))
                now+=dt
            for r,group in zip(route,buckets):
                if not group:continue
                longest,index,t=max(group)
                yield dict(run=run,tick=r['tick'],frames=len(group),peak_frame=index,
                           start_ms=round(t/1e6,3),worst_ms=round(longest/1e6,4),
                           over16=sum(dt>16_666_667 for dt,_,_ in group))
        assert not tracks

def export(folder):
    from analyze import write
    write(folder/'route-times.csv',list(compute(folder)))

def verify(folder):
    with (folder/'route-times.csv').open() as f:
        assert list(csv.DictReader(f))==[{k:str(v) for k,v in r.items()} for r in compute(folder)]
if __name__=='__main__':
    export(Path(sys.argv[1]))
