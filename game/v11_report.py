# SPDX-License-Identifier: MPL-2.0
"""Check the actual Fabric mod list, tick-level weather, and time-stratified frame costs."""
from pathlib import Path
from itertools import groupby
from collections import Counter
import csv,gzip,json,re
from analyze import write
from flight_report import measure
from v9_report import rows

# Tick at which the next interval starts. Endpoints are expressed in player ticks.
BANDS=(('clear_day',120),('rain_start',260),('rain',621),('rain_end',780),('clear_night',961))
def blocks(folder):
    with gzip.open(folder/'path.csv.gz','rt') as f:
        coords={run:list(r) for run,r in groupby(csv.DictReader(f),lambda r:r['run'])}
    with gzip.open(folder/'frames.csv.gz','rt') as f:
        for run,group in groupby(csv.DictReader(f),lambda r:r['run']):
            spans=[int(x['ns']) for x in group]
            start=0
            for name,t in BANDS:
                stop=int(coords[run][t]['frames']) if t<=960 else len(spans)
                assert stop>start
                values=spans[start:stop]
                yield dict(run=run,band=name,frames=len(values),ns=sum(values),**measure(values))
                start=stop

def validate_climate(entries,steps=960):
    assert len(entries)==steps+1
    for tick,r in enumerate(entries):
        assert int(r['tick'])==tick
        assert int(r['clock'])==6000+tick*25//2
        expected=max(0,min(1,(tick-120)/140,(780-tick)/160))
        assert abs(float(r['rain'])-expected)<1e-5
        assert 0<=float(r['sun'])<1 and 0<=float(r['rain_factor'])<=1 and 0<=float(r['wetness'])<=1
    assert abs(float(entries[0]['sun'])-0.25)<.005
    assert .45<float(entries[480]['sun'])<.48
    if steps==960:
        assert .74<float(entries[960]['sun'])<.76

def modlist(d,content=False):
    log=(d/'stdout.log').read_text()
    manifest=json.loads((d/'pack-mods.json').read_text())
    # Directly compare every mod id to the loader's selected versions.
    found=dict(re.findall(r'^\s*- ([\w.-]+) ([^\n]+)$',log,re.M))
    assert set(manifest)<=set(found),set(manifest)-set(found)
    if content:
        import hashlib,azure
        assert len(manifest)==184 and 'reborncore 6.2.2' in log
        extra=json.loads((d/'content.json').read_text())
        assert len(extra)==9
        for name,h in extra.items():
            p=d/'mods'/name
            key=azure.modid(p)
            assert key not in manifest and key in found
            assert hashlib.sha512(p.read_bytes()).hexdigest()==h
            manifest[key]=h
    assert len(manifest)==(193 if content else 178) and 'plasmovoice' in manifest
    assert found['fabric-api']=='0.170.0+26.3' and found['fabricloader']=='0.20.1'
    assert found['moreculling']=='1.9.2' and found['fusion']=='1.3.20'
    assert ('sodium' in found)==('iris' in found)==d.name.endswith('-iris')
    assert 'LAB high_error' not in log and 'LAB mesh_error' not in log
    return [dict(id=k,version=found[k],sha512=manifest[k]) for k in sorted(manifest)]

def export(dirs,folder,content=False):
    entries=[]; metadata=[]; mods=None; settings=None
    from azure import manifest
    manifest(folder/'pack.csv',compat=content)
    issues=[]
    for d in dirs:
        selected=modlist(d,content)
        if mods is None:mods=selected
        assert mods==selected
        log=(d/'stdout.log').read_text()
        opts={k:v for k,v in (line.split(':',1) for line in (d/'options.txt').read_text().splitlines() if ':' in line)
              if k in {'graphicsPreset','renderDistance','simulationDistance','fov','maxFps','enableVsync','particles','entityDistanceScaling','resourcePacks','preferredGraphicsBackend'}}
        if settings is None:settings=opts
        assert settings==opts,(d,settings,opts)
        assert opts['renderDistance']=='10' and opts['simulationDistance']=='5'
        window=log.split('LAB flight_start',1)[1].split('LAB measurement start_ms=',1)[0]
        if content:
            assert 'LAB environment tick=' not in log and 'LAB queued_capture=' not in window
            assert 'LAB content blocks=208 block_entities=96' in log
            assert 'LAB movie' not in log and 'LAB readback=' not in window
            assert 'Rendersystem called from wrong thread' not in log
            for capture in ('probe','end'):
                data=(d/(capture+'.rgba')).read_bytes()
                assert len(data)==1920*1080*4 and any(data[-1920*4:])
                assert f'LAB readback={capture} ' in log
            from series13 import fixtures
            blocks_in_world=[f'{x} {y} {z} {name}' for _,placed in fixtures(True) for x,y,z,name in placed]
            assert (d/'fixtures.txt').read_text().splitlines()==blocks_in_world
            (folder/'fixtures.txt').write_text((d/'fixtures.txt').read_text())
        errors=Counter()
        for l in log.splitlines():
            if 'ERROR]' not in l:continue
            category=next((k for k in ('No physics model','EMI','vanilla recipe','Amecs','presencefootsteps','frozenlib','entry','item model','Realms','path in','mixin') if k.lower() in l.lower()),'other')
            errors[category]+=1
        issues.extend(dict(run=d.name,category=k,count=n) for k,n in sorted(errors.items()))
        colors=re.findall(r'LAB target=1920x1080 sampled_colors=(\d+)',log)
        assert len(colors)==2 and all(int(x)>=32 for x in colors)
        weather=rows(d/'climate.csv')
        validate_climate(weather)
        entries.extend(dict(run=d.name,**r) for r in weather)
        metadata.append(dict(run=d.name,total_loader=int(re.search(r'Loading (\d+) mods:',log)[1]),
                        **(dict(checked_blocks=208,block_entities=96,
                                queued_before_start=log.split('LAB flight_start',1)[0].count('LAB queued_capture='),
                                queued_in_flight=window.count('LAB queued_capture='),
                                skipped_cosmos_stars=window.count('no Iris shader mapping for pipeline cosmos:pipeline/stars'),
                                render_thread_errors=log.count('Rendersystem called from wrong thread')) if content else {}),
                        common=len(mods),voice=next(r['version'] for r in mods if r['id']=='plasmovoice'),
                        colors_day=colors[0],colors_night=colors[1],
                        mixin_failures=len(re.findall(r'Mixin apply for mod .*? failed',log)),
                        timed_errors=window.count('ERROR]'),
                        log_errors=len(re.findall(r'\bERROR\]',log))))
    (folder/'settings.json').write_text(json.dumps(settings,ensure_ascii=False,indent=2)+'\n')
    if content:
        from analyze import WORK
        ordered=[]
        for d in dirs:
            source=WORK/(d.name.rsplit('-',2)[0]+'-load.csv')
            ordered.extend(r for r in rows(source) if r['instance']==d.name and r['phase']=='flight')
        write(folder/'load.csv',ordered)
    write(folder/'log-issues.csv',issues)
    write(folder/'mods.csv',mods)
    write(folder/'clients.csv',metadata)
    with gzip.open(folder/'climate.csv.gz','wt',newline='') as f:
        w=csv.DictWriter(f,fieldnames=entries[0].keys(),lineterminator='\n')
        w.writeheader();w.writerows(entries)
    write(folder/'bands.csv',list(blocks(folder)))
    verify(folder,content)

def verify(folder,content=False):
    runs=rows(folder/'runs.csv')
    names=[r['run'] for r in runs]
    mods=rows(folder/'mods.csv')
    count=193 if content else 178
    assert len({r['id'] for r in mods})==count
    assert all(re.fullmatch('[a-f0-9]{128}',r['sha512']) for r in mods)
    source=rows(folder/'pack.csv')
    assert len(source)==207
    common={r['id']:r['sha512'] for r in source if r['status']=='common'}
    if content:
        expected={h for rel,url,h in json.loads((Path(__file__).parent/'resources/content13.json').read_text())
                  if rel.startswith('fabric/') and 'RebornCore' not in rel}
        assert len(expected)==9 and expected<={m['sha512'] for m in mods}
        assert {'create','techreborn','farmersdelight','friendsandfoes','mcwdoors','mcwlights',
                'mcwfurnitures','mcwroofs','mcwbridges'}<={m['id'] for m in mods}
        assert common.items()<=dict((m['id'],m['sha512']) for m in mods).items()
    else:
        assert len(common)==176
        assert all(common.get(r['id'])==r['sha512'] for r in mods if r['id'] not in ('moreculling','fusion'))
    clients=rows(folder/'clients.csv')
    assert [r['run'] for r in clients]==names
    assert all(r['common']==str(count) and r['voice']=='2.2.0-beta.4' for r in clients)
    if content:
        from statistics import median
        assert len((folder/'fixtures.txt').read_text().splitlines())==208
        load=rows(folder/'load.csv')
        for r in runs:
            samples=[x for x in load if x['instance']==r['run']]
            assert samples and all(x['phase']=='flight' for x in samples)
            assert round(median(float(x['other_cpu_pct']) for x in samples),2)==float(r['cpu_other'])
            assert round(median(float(x['gpu_pct']) for x in samples),1)==float(r['gpu_pct'])
        assert all(c['checked_blocks']=='208' and c['block_entities']=='96'
                   and c['queued_in_flight']==c['render_thread_errors']=='0' for c in clients)
    grouped={}
    with gzip.open(folder/'climate.csv.gz','rt') as f:
        for run,group in groupby(csv.DictReader(f),lambda r:r['run']):
            grouped[run]=list(group)
            validate_climate(grouped[run])
    assert list(grouped)==names
    bins=list(blocks(folder))
    assert rows(folder/'bands.csv')==[{k:str(v) for k,v in r.items()} for r in bins]
    for r in runs:
        for key in ('frames','ns'):
            assert int(r[key])==sum(x[key] for x in bins if x['run']==r['run'])
    print(f'Pack and day cycle verified for {len(names)} runs, {len(mods)} common mods and {len(bins)} intervals.')

def export_extra(folder,d):
    """Supplementary Unbound smoke run. Kept separate from all FPS summary tables."""
    import hashlib,shutil
    from high_pack import UNBOUND_HASH
    from analyze import frames
    from v9_report import record
    log=(d/'stdout.log').read_text()
    assert hashlib.sha512((d/'pack.zip').read_bytes()).hexdigest()==UNBOUND_HASH
    assert modlist(d)==rows(folder/'mods.csv')
    assert float((d/'high/rotation').read_text())==-40
    assert 'high_profile=HIGH' in log and log.count('LAB high_link=')==15
    f=frames(d/'flight.bin')
    extra=folder/'unbound'
    extra.mkdir(exist_ok=True)
    selected='\n'.join(l for l in log.splitlines() if l.startswith(('LAB high_','LAB v9_','LAB v10_','LAB model_measured')))+'\n'
    (extra/'pipeline.txt').write_text('Pack SHA512 '+UNBOUND_HASH+'\n'+selected)
    for filename in ('report.txt','climate.csv','path.csv'):shutil.copyfile(d/filename,extra/filename)
    with gzip.open(extra/'frames.csv.gz','wt') as out:
        out.write('ns\n')
        out.writelines(str(t)+'\n' for t in f)
    verify_extra(folder)

def verify_extra(folder):
    from v9_report import record
    from high_pack import UNBOUND_HASH
    extra=folder/'unbound'
    if not extra.exists():return
    log=(extra/'pipeline.txt').read_text()
    assert UNBOUND_HASH in log and log.count('LAB high_link=')==15
    gpu,_=record(log,'unbound-v11')
    report=(extra/'report.txt').read_text()
    assert report.endswith('finished\n') and ' ticks=480 ' in report and ' missing=0 ' in report
    validate_climate(rows(extra/'climate.csv'),480)
    with gzip.open(extra/'frames.csv.gz','rt') as f:values=[int(r['ns']) for r in csv.DictReader(f)]
    assert len(values)==gpu['frames'] and min(values)>0
    assert 'frames='+str(len(values))+' draws='+str(len(values))+' ns='+str(sum(values)) in report
    print('Unbound separately validated:',len(values),'frames')
