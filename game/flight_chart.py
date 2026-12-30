# SPDX-License-Identifier: MPL-2.0
"""Offline flight results. Aggregate the plot by wall-clock second, never trim tails."""
from pathlib import Path
import json,csv,sys
from statistics import median

game=Path(__file__).resolve().parent
data=Path(sys.argv[1]) if len(sys.argv)>1 else game/'results-flight'
def take(records,fields):
    return [{k:(v if k in ['run','arm'] else float(v)) for k,v in item.items() if k in fields.split()} for item in records]

def extract(root):
    def read(name):
        with (root/(name+'.csv')).open() as f: return list(csv.DictReader(f))
    summary=take(read('summary'),'arm avg low1 low01 low1_min low1_max low01_min low01_max slow01_min slow01_max avg_min avg_max cpu_other gpu_pct')
    runs=take(read('runs'),'run arm avg low1 low01 slow01 cpu_other gpu_pct gc_ms frames')
    parts=read('seconds')
    for item in summary:
        clients=[r['run'] for r in runs if r['arm']==item['arm']]
        samples=[r for r in parts if r['run'] in clients]
        item['series']=[round(median(float(r['avg']) for r in samples if int(r['second'])==i),1) for i in range(1,49)]
    return dict(runs=runs,groups=summary)
payload=extract(data)
if (data/'extra').exists():
    payload['extra']=extract(data/'extra')
chart=(game/'resources/flight.html').read_text().replace('/*DATA*/{}',
    json.dumps(payload,separators=(',',':')).replace('<','\\u003c'))
(data/'comparison.html').write_text(chart)
