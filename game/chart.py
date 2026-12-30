# SPDX-License-Identifier: MPL-2.0
"""Create the offline range chart for a complete benchmark series."""
import csv, json, sys
from pathlib import Path

root = Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).resolve().parent/'results'
with (root/'runs.csv').open() as f:
    rows = list(csv.DictReader(f))
assert len(rows) in (18,24)
if any(r['arm']=='v2' for r in rows):
    with (root/'profile-summary.csv').open() as f:
        profiles={p['run']:p for p in csv.DictReader(f)}
    assert len(profiles)*2==len(rows)
    for row in rows:
        for field in ['main_heap_kib_per_frame','worker_heap_mib_per_pulse','peak100_ms']:
            row[field]=profiles[row['run']][field]
html = (Path(__file__).resolve().parent/'resources/chart.html').read_text()
(root/'comparison.html').write_text(html.replace('/*DATA*/[]',json.dumps(rows).replace('<','\\u003c')))
