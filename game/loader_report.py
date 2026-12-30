# SPDX-License-Identifier: MPL-2.0
"""Preserve and validate real FML client runs separately from the large Fabric pack."""
import argparse, hashlib, json, re, shutil
from pathlib import Path
from analyze import frames, write, GAME, WORK
from flight_report import validate_path,measure
from v11_report import validate_climate
from v9_report import rows
from run import PACK_SHA512

def audit(d):
    report=(d/'report.txt').read_text()
    evidence=(d/'evidence.txt').read_text()
    times=frames(d/'flight.bin')
    raw=dict((k,int(v)) for k,v in re.findall(r'(\w+)=(\d+)',next(l for l in report.splitlines() if l.startswith('flight '))))
    assert report.endswith('finished\n') and 'windowHidden=true' in report
    assert 'size=1920x1080 distance=10 cap=260 vsync=false' in report
    assert len(times)==raw['frames']==raw['draws'] and raw['ns']==sum(times) and min(times)>0
    assert raw['ticks']==960 and raw['missing']==0 and raw['travel_mm']==1216896
    assert min(raw[k] for k in ('loaded','drops','compiled'))>0
    validate_path(rows(d/'path.csv'),960,len(times))
    validate_climate(rows(d/'climate.csv'))
    assert 'LAB content blocks=80 ' in evidence
    assert evidence.count('LAB target=1920x1080')==2 and PACK_SHA512 in evidence
    assert evidence.count('LAB readback=')==2
    loader,arm=d.name.split('-')
    if arm=='v13':
        assert raw['high_frames']==raw['native_draw_frames']==len(times)
        assert 'LAB high_profile=HIGH' in evidence and evidence.count('LAB high_link=')==15
        assert re.search('high_measured frames='+str(len(times))+r' .*missing=0 ',evidence)
        assert raw['validated_pixels']>100000
    else:
        assert arm=='iris' and loader=='neoforge'
        assert evidence.count('LAB iris_pack=ComplementaryReimagined_r5.10.1.zip active=true')==2
        assert 'Profile: HIGH' in evidence
    files=json.loads((d/'content.json').read_text())
    expected={Path(name).name:h for name,url,h in json.loads((GAME/'resources/content13.json').read_text())
              if name.startswith(loader+'/') and (arm=='iris' or '/mcw-' in name)}
    assert files==expected and len(files)==(7 if arm=='iris' else 5)
    return dict(loader=loader,arm=arm,frames=len(times),ns=sum(times),blocks=80,
                missing=raw['missing'],received=raw['loaded'],compiled=raw['compiled'],**measure(times))

def export(root,loader,source):
    arm=source.name.rsplit('-',1)[1]
    target=root/(loader+'-'+arm)
    target.mkdir(parents=True,exist_ok=True)
    for file in ('report.txt','flight.bin','path.csv','climate.csv','content.json','fixtures.txt'):
        shutil.copyfile(source/file,target/file)
    log=(source/'stdout.log').read_text()
    shader=next((source/'shaderpacks').glob('*.zip')) if arm=='iris' else source/'pack.zip'
    assert hashlib.sha512(shader.read_bytes()).hexdigest()==PACK_SHA512
    for name,h in json.loads((source/'content.json').read_text()).items():
        assert hashlib.sha512((source/'mods'/name).read_bytes()).hexdigest()==h
    assert not any(s in log for s in ('LAB high_error','LAB mesh_error','LAB shader_error'))
    lines=['Pack SHA512 '+PACK_SHA512]
    for line in log.splitlines():
        if 'LAB ' in line:lines.append('LAB '+line.split('LAB ',1)[1])
        elif 'Profile: HIGH' in line:lines.append(line[line.index('Profile: HIGH'):])
        elif 'Using graphics device:' in line:lines.append(line[line.index('Using graphics device:'):])
    (target/'evidence.txt').write_text('\n'.join(lines)+'\n')
    return audit(target)

def verify(root):
    data=rows(root/'checks.csv')
    assert data and len({(r['loader'],r['arm']) for r in data})==len(data)
    for r in data:
        m=audit(root/(r['loader']+'-'+r['arm']))
        assert {k:str(v) for k,v in m.items()}==r
    print('Validated',len(data),'FML flights')

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('folder',type=Path)
    p.add_argument('runs',nargs='*',help='loader=run-directory pairs')
    a=p.parse_args()
    if a.runs:
        checks=[export(a.folder,k,WORK/name) for k,name in (x.split('=',1) for x in a.runs)]
        write(a.folder/'checks.csv',checks)
    verify(a.folder)
