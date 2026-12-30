# SPDX-License-Identifier: MPL-2.0
"""Build the self-contained 1% low explorer from verified runs."""
import csv,json,sys
from pathlib import Path

game=Path(__file__).resolve().parent
root=Path(sys.argv[1]) if len(sys.argv)>1 else game/'results-v4'
def read(name):
    with (root/(name+'.csv')).open() as f: return list(csv.DictReader(f))
def compact(rows,fields):
    return [{key:row[key] for key in fields.split()} for row in rows]
data=dict(summary=compact(read('summary'),'arm phase runs fps low1_fps p99_ms peak100_ms last_compile_ms submit_ms low_min low_max gc_ms over_16ms'),
          runs=compact(read('runs'),'arm phase run fps low1_fps p99_ms max_ms gc_ms last_compile_ms gpu_pct other_cpu_pct'))
template=(game/'resources/chart4.html').read_text()
(root/'comparison.html').write_text(template.replace('/*DATA*/{}',json.dumps(data,separators=(',',':')).replace('<','\\u003c')))
