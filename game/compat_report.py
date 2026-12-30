# SPDX-License-Identifier: MPL-2.0
"""Audit V12 captures independently of performance comparisons."""
import argparse,csv,hashlib,json,math,re,shutil,subprocess
from collections import Counter
from pathlib import Path
from PIL import Image,ImageChops,ImageStat
from analyze import WORK,frames,write
from azure import manifest
from flight_report import validate_path
from high_pack import UNBOUND_HASH
from run import PACK_SHA512
from v11_report import validate_climate

TICKS=(0,240,360,480,600,720,840,960)
LABELS=('정오','비 시작','비','해 질 무렵','일몰 후','비 그침','맑은 밤','자정')
ARMS=('iris','v11','v12')
def raw(t):
    return ('probe' if t==0 else 'end' if t==960 else 'at'+str(t))+'.rgba'
def read(p):
    with p.open() as f:return list(csv.DictReader(f))
def camera(log):
    return {int(m[1]):tuple(float(x) for x in m[2].split(',')) for m in
            re.finditer(r'LAB environment tick=(\d+).*? camera=\(([^)]+)\)',log)}
def issue(line):
    for name,part in [('emi','[EMI'),('recipe','parsing vanilla recipe'),('clouds','betterclouds'),
            ('chatplus','ChatPlusMicrophoneThread'),('amecs','Amecs API'),('frozenlib','frozenlib:'),
            ('realms','Realms'),('asset_path','Invalid path'),('updates','checking versions'),
            ('modernfix','perf.dynamic_resources'),('inventory','Inventory Interactions')]:
        if part in line:return name
    return 'other'
def inspect(d,arm,out,content=False):
    log=(d/'stdout.log').read_text()
    report=(d/'report.txt').read_text()
    tick=480 if content else 960
    assert 'windowHidden=true' in report and report.endswith('finished\n')
    assert 'scene size=1920x1080 distance=10 cap=260 vsync=false' in report
    assert 'Using graphics device:' in log and 'Using graphics backend OpenGL' in log
    assert 'Failed to create backend OpenGL' not in log
    assert 'enableHDR = false' in (d/'config/hdr_mod.toml').read_text()
    assert 'LAB high_error' not in log and 'LAB mesh_error' not in log
    assert 'Mixin apply for mod' not in log and 'Chunk build failed' not in log
    assert 'LAB startup_screen=class net.lopymine.mossylib.announcement' not in log
    mods=json.loads((d/'pack-mods.json').read_text())
    versions=dict(re.findall(r'^\s*- ([\w.-]+) ([^\n]+)$',log,re.M))
    assert len(mods)==184 and set(mods)<=versions.keys()
    assert ('iris' in versions)==('sodium' in versions)==(arm=='iris')
    assert versions['plasmovoice']=='2.2.0-beta.4'
    assert versions['emi'].startswith('3.0.0') and versions['betterclouds'].startswith('1.15.2')
    assert versions['bathymetry'].startswith('1.0.5')
    assert {'inventory_particles','inventory_interactions','hdr_mod','mossylib'}<=mods.keys()
    assert 'file/vescryl-compat' in (d/'options.txt').read_text()
    files=[dict(id=k,version=versions[k],sha512=mods[k]) for k in sorted(mods)]
    assert Counter(hashlib.sha512(p.read_bytes()).hexdigest() for p in (d/'mods').glob('*.jar'))==Counter(mods.values())
    pack=d/'shaderpacks/ComplementaryReimagined_r5.10.1.zip' if arm=='iris' else d/'pack.zip'
    assert hashlib.sha512(pack.read_bytes()).hexdigest()==(UNBOUND_HASH if content else PACK_SHA512)
    if arm=='iris':
        assert versions['sodium'].startswith('0.9.4') and versions['iris'].startswith('1.12.3')
        assert 'Profile: HIGH (+0 options changed by user)' in log
        assert log.count('iris_pack=ComplementaryReimagined_r5.10.1.zip active=true')==2
    else:
        assert 'LAB high_profile=HIGH ' in log and log.count('LAB high_link=')==15
        assert re.search(r'LAB high_measured .*?missing=0 ',log)
    if arm=='v12':
        assert 'LAB pack_vignette=shader_only' in log
        assert 'LAB uniforms tick=0 ' in log
    if content:
        assert 'LAB content_probe blocks=24 vanilla=10080 mapped=10316 fallback=0' in log
    values=frames(d/'flight.bin')
    assert f'flight frames={len(values)} draws={len(values)} ns={sum(values)} ticks={tick} ' in report
    assert min(values)>0 and ' missing=0 ' in report and f'travel_mm={tick*608448//480} ' in report
    if arm!='iris':assert f'native_draw_frames={len(values)} ' in report
    path=read(d/'path.csv')
    if not content:validate_path(path,tick,len(values))
    else:
        assert len(path)==481
        for i,r in enumerate(path):
            a=i*math.pi/240
            assert int(r['tick'])==i and math.dist([float(r[k]) for k in ('x','y','z')],
                [192-96*math.cos(a),122+9*math.sin(2*a),32+96*math.sin(a)])<1e-5
    validate_climate(read(d/'climate.csv'),tick)
    views=camera(log)
    assert sorted(views)==[t for t in TICKS if t<=tick]
    for t,pos in views.items():
        xyz=[float(path[t][k]) for k in ('x','y','z')]
        xyz[1]+=1.62
        assert math.dist(pos,xyz)<0.0001,(d.name,t,pos,xyz)
    window=log.split('LAB flight_start',1)[1].split('LAB measurement start_ms=',1)[0]
    problems=Counter(issue(l) for l in log.splitlines() if 'ERROR]' in l)
    assert not problems['emi'] and not problems['recipe']
    assert 'Exception loading plugin provided by emi' not in log
    assert 'ERROR]' not in window
    total=int(re.search(r'Loading (\d+) mods:',log)[1])
    recipes=int(re.search(r'\[EMI\] Baked (\d+) recipes',log)[1])
    label=arm if not content else 'unbound'
    folder=out/label
    folder.mkdir(exist_ok=True)
    for name in ('report.txt','path.csv','climate.csv','flight.bin'):
        shutil.copyfile(d/name,folder/name)
    evidence=[s.split('LAB ',1)[-1] for s in log.splitlines() if 'LAB ' in s and
             any('LAB '+k in s for k in ('environment ','window_retry','content_probe','high_measured','high_profile','pack_vignette','material_states','high_probe','iris_pack'))]
    # Only V12 has the full-screen program filter in the original diagnostic series.
    if arm=='v12':evidence.extend(s.split('LAB ',1)[1] for s in log.splitlines() if 'LAB uniforms ' in s)
    evidence.extend([line.split('[EMI] ',1)[1] for line in log.splitlines() if '[EMI] Baked ' in line])
    (folder/'evidence.txt').write_text('\n'.join(evidence)+'\n')
    print(label,total,len(values),recipes,problems)
    return dict(arm=label,common=len(files),loaded=total,recipes=recipes,frames=len(values),
        ticks=tick,errors=sum(problems.values()),flight_errors=window.count('ERROR]'),
        mixin_failures=log.count('Mixin apply for mod'),emi_errors=problems['emi']+problems['recipe']),files,problems

def pixels(source):
    data=source.read_bytes()
    assert len(data)==1920*1080*4
    return Image.frombytes('RGBA',(1920,1080),data).convert('RGB')
def compare(pics,tick):
    ref=pics['iris']
    row={'tick':tick,'name':LABELS[TICKS.index(tick)]}
    for arm,im in pics.items():
        row[arm+'_luma']=round(ImageStat.Stat(im.convert('L')).mean[0],4)
        if arm!='iris':
            row[arm+'_mae']=round(sum(ImageStat.Stat(ImageChops.difference(im,ref)).mean)/3,4)
    return row

def export(prefix,out,content=True):
    out.mkdir(exist_ok=True,parents=True)
    manifest(out/'pack.csv',compat=True)
    mods=None
    records=[];issues=[]
    dirs={arm:WORK/f'{prefix}-{i}-{arm}' for i,arm in enumerate(ARMS,1)}
    tests=list(dirs.items())
    if content:tests.append(('v12',WORK/f'{prefix}content-1-v12'))
    for i,(arm,d) in enumerate(tests):
        record,selected,problems=inspect(d,arm,out,i==3)
        if mods is None:mods=selected
        assert mods==selected
        records.append(record)
        issues.extend(dict(arm=record['arm'],category=k,count=v) for k,v in sorted(problems.items()))
    write(out/'clients.csv',records)
    write(out/'mods.csv',mods)
    write(out/'log-issues.csv',issues)
    result=[]
    for tick in TICKS:
        pics={arm:pixels(d/raw(tick)) for arm,d in dirs.items()}
        res=compare(pics,tick)
        print(res)
        result.append(res)
    write(out/'scenes.csv',result)
    if content:
        subprocess.run(['ffmpeg','-loglevel','error','-y','-f','rawvideo','-s','1920x1080','-pix_fmt','rgba',
            '-i',tests[-1][1]/'probe.rgba','-frames:v','1','-vf','vflip','-pix_fmt','rgb24','-c:v','png',
            out/'unbound'/'blocks.png'],check=True)
if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('prefix')
    parser.add_argument('out',type=Path)
    parser.add_argument('--main-only',action='store_true')
    args=parser.parse_args()
    export(args.prefix,args.out,not args.main_only)
