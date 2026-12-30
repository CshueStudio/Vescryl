# SPDX-License-Identifier: MPL-2.0
"""Verify published measurements offline, without Minecraft or a GPU."""
import csv
import gzip
import sys
import math
import zipfile
from itertools import groupby
from pathlib import Path
from statistics import median

def check(root):
    def rows(name):
        with (root/name).open() as f:
            return list(csv.DictReader(f))
    results=rows('runs.csv')
    summary=rows('summary.csv')
    by_id={(r['run'],r['phase']):r for r in results}
    assert len(results)==len(by_id)==50
    total=0
    with gzip.open(root/'frames.csv.gz','rt') as f:
        for key,group in groupby(csv.DictReader(f),lambda r:(r['run'],r['phase'])):
            r=by_id.pop(key)
            samples=[]
            for n,item in enumerate(group,1):
                assert n==int(item['frame'])
                samples.append(int(item['ns']))
            assert min(samples)>0 and sum(samples)==int(r['ns'])
            assert len(samples)==int(r['frames'])==int(r['draws'])
            total+=len(samples)
            tail=math.ceil(len(samples)/100)
            samples.sort(reverse=True)
            assert round(1e9*tail/sum(samples[:tail]),2)==float(r['low1_fps'])
            assert round(1e9*len(samples)/sum(samples),2)==float(r['fps'])
            assert sum(t>16_666_667 for t in samples)==int(r['over_16ms'])
            if r['arm'] in ('v4fx','sodiumfx'):
                assert r['post_draws']==r['draws']
            if r['arm'] in ('v4','v4fx') and key[1]=='rebuild':
                assert r['queued']==r['compiled']==r['scheduled']==r['uploaded']
                assert int(r['dropped'])==int(r['oversized'])==0
    assert not by_id
    assert len(summary)==len({(r['arm'],r['phase']) for r in summary})==14
    for s in summary:
        matching=[r for r in results if r['phase']==s['phase'] and r['arm']==s['arm']]
        assert len(matching)==int(s['runs'])==(5 if s['arm'] in ('sodiumfx','v4fx') else 3)
        for field in ['low1_fps','fps','p99_ms','max_ms']:
            assert median(float(r[field]) for r in matching)==float(s[field])
        for field in ['gc_count','gc_ms','frames']:
            assert sum(int(r[field]) for r in matching)==int(s[field])
    with zipfile.ZipFile(root/'Forest.zip') as z:
        for name in z.namelist():
            assert z.read(name)==(root.parent/'resources/Forest'/name).read_bytes()
    print(f'Verified {total:,} frame intervals in {len(results)//2} clients and all 14 medians.')

if __name__=='__main__':
    check(Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).resolve().parent/'results-v4')
