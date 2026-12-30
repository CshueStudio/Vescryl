# SPDX-License-Identifier: MPL-2.0
"""Create an offline comparison from validated measurements only."""
from pathlib import Path
import csv,json,sys
game=Path(__file__).resolve().parent
root=Path(sys.argv[1]) if len(sys.argv)>1 else game/'results-high'
def read(name):
    with (root/name).open() as file:
        return list(csv.DictReader(file))
def trim(values,columns):
    return [{k:(v if k=='arm' else float(v)) for k,v in r.items() if k in columns.split()} for r in values]
version=read('runs.csv')[0]['arm']
runs=trim(read('runs.csv'),'arm avg low1 low01 slow1 slow01 frames cpu_other gpu_pct gc_count gc_ms worst main_kib over33 pause_max_ms gc_safepoint_max_ms')
assert len(runs)==6 or (version=='v13' and len(runs)==8)
groups=trim(read('summary.csv'),'arm avg low1 low01')
report=dict(runs=runs,groups=groups)
if version in ('v9','v10','v11','v13'):
    report['pooled']=trim(read('pooled.csv'),'arm avg low1 low01')
    report['passes']={p['stage']:float(p['weighted_mean_ms']) for p in read('pass-summary.csv')}
    stats=read('gpu.csv')
    report['counts']={k:sum(int(row[k]) for row in stats) for k in ['frames','tested','frustum','occluded','mdi','cache_hits','samples']}
    if version in ('v10','v11','v13'):
        trace=read('seconds.csv')
        report['trace']=[[float(point['worst']) for point in trace if point['run']==run['run']]
                         for run in read('runs.csv')]
        keys='meshlets rejected_groups far_quads lod_quads shadow_skipped shadow_candidates'.split()
        report['counts'].update({key:sum(int(row[key]) for row in stats) for key in keys})
if version in ('v11','v13'):
    from statistics import median
    laps=read('laps.csv')
    report['laps']=[[median(float(r[k]) for r in laps if r['run'].endswith('-'+arm) and r['lap']==lap)
                    for k in ('avg','low1','low01')] for lap in ('1','2') for arm in (version,'iris')]
    bands=read('bands.csv')
    report['climate']=[{arm:[median(float(b[k]) for b in bands if b['run'].endswith('-'+arm) and b['band']==period)
                       for k in ('avg','low1')] for arm in (version,'iris')}
                       for period in dict.fromkeys(b['band'] for b in bands)]
data=json.dumps(report,separators=(',',':'))
template=(game/'resources/high.html').read_text()
if version in ('v8','v9','v10','v11','v13'):
    template=template.replace("'v7'",repr(version)).replace('Rust 독립판','Rust '+version.upper())
    template=template.replace('GC 합계','GC 최대 정지').replace("r.gc_count+'회 · '+r.gc_ms+'ms", "r.pause_max_ms.toFixed(3)+'ms")
    template=template.replace('두 값은 1초 간격 표본의 중앙값입니다.', '두 값은 1초 간격 표본의 중앙값입니다. GC 최대 정지는 비행 중 ZGC 로그에 기록된 가장 긴 정지입니다.')
if version in ('v10','v11','v13'):
    template=template.replace('V9의 GPU',version.upper()+'의 GPU').replace("show('low1');","show('avg');")
if version=='v13':
    template=template.replace('V11','V13').replace('r.v11','r.v13')
    template=template.replace('46px 60px','46px 60px 58px').replace('37px 56px','37px 56px 49px')
    template=template.replace('장</small></div>',"장</small><small>'+format(r.cpu_other)+'%</small></div>")
    template=template.replace('오른쪽은 계산에 사용한 프레임 수입니다.', '오른쪽은 표본 수와 게임 외 CPU 점유율입니다.')
    if len(runs)==8:
        template=template.replace('3회 중앙값','4회 중앙값').replace('3회 범위','4회 범위').replace('세 번의','네 번의')
        template=template.replace('[0,1,2].map(p=>','[0,1,2,3].map(p=>').replace('3회</option>','3회</option><option value="3">4회</option>')
        template=template.replace('<main>','<main><footer>공통 모드 193개 · 정오부터 자정까지 2바퀴<br>게임 외 CPU 점유율이 실행마다 달라 수치에 영향을 줬을 수 있습니다.</footer>')
(root/'comparison.html').write_text(template.replace('/*DATA*/{}',data))
