# SPDX-License-Identifier: MPL-2.0
"""Verify secondary shader / model tests independently from the performance chart."""
from pathlib import Path
import sys,re,hashlib,csv,math
from analyze import GAME,WORK,frames,write
from high_pack import ENTITY_PROGRAMS, PROGRAMS, UNBOUND_HASH
from run import PACK_SHA512

def check(name,alt,out):
    folder=WORK/(name+'-1-v8')
    log=(folder/'stdout.log').read_text()
    report=(folder/'report.txt').read_text()
    assert report.endswith('finished\n') and 'high_error' not in log
    assert re.findall(r'LAB high_link=(\w+) ',log)==PROGRAMS+ENTITY_PROGRAMS
    assert not re.search(r'^\s*- (iris|sodium) ',log,re.M)
    sha=hashlib.sha512((folder/'pack.zip').read_bytes()).hexdigest()
    assert sha==(UNBOUND_HASH if alt else PACK_SHA512)
    rotation=float((folder/'high/rotation').read_text())
    assert rotation==(-40 if alt else 0)
    trace=frames(folder/'flight.bin')
    assert min(trace)>0
    def stats(label):
        line=next(line for line in log.splitlines() if ('LAB '+label+' ') in line)
        return dict((k,int(v)) for k,v in re.findall(r'(\w+)=(\d+)',line))
    r=stats('flight')
    scene=stats('high_measured')
    models=stats('model_measured')
    assert r['ns']==sum(trace) and r['ticks']==480 and r['travel_mm']==608448
    assert r['frames']==scene['frames']==len(trace)==r['draws']
    assert r['missing']==scene['missing']==r['uploaded']==r['upload_bytes']==0
    assert scene['solid']>=len(trace) and r['bypassed']>0
    assert models['shadows']==models['opaque']+models['translucent']+models['block']>0
    if not alt:assert min(models.values())>0
    with (folder/'path.csv').open() as f:
        route=list(csv.DictReader(f))
    assert len(route)==481
    for i,p in enumerate(route):
        a=i*math.tau/480
        assert math.dist(tuple(float(p[k]) for k in 'xyz'),(192-96*math.cos(a),122+9*math.sin(2*a),32+96*math.sin(a)))<1e-5
    lines=[l.split('LAB ',1)[1] for l in log.splitlines() if re.search('LAB (model_measured|high_|material_states|target=)',l)]
    (out/(name+'-validation.txt')).write_text('Pack SHA512 '+sha+'\n'+'\n'.join(lines)+'\n'+report)
    return dict(run=name,pack='Unbound' if alt else 'Reimagined',fixture=int(not alt),rotation=rotation,frames=len(trace),
                ticks=r['ticks'],missing=scene['missing'],fallback=r['model_fallback'],**models)

if __name__=='__main__':
    out=GAME/'results-v8'
    out.mkdir(exist_ok=True)
    results=[check(n,i==0,out) for i,n in enumerate(sys.argv[1:])]
    for r in results:print(r)
    write(out/'compatibility.csv',results)
