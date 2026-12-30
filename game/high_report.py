# SPDX-License-Identifier: MPL-2.0
"""Validate the independent renderer and the reference using the same raw flight methodology."""
from pathlib import Path
import argparse, csv, hashlib, re
from analyze import WORK,GAME,completed,write
from high_pack import PROGRAMS,PACK
from run import PACK_SHA512
from high_pack import ENTITY_PROGRAMS
import flight_report

def collect_gc(d,row,out):
    window=re.search(r'measurement start_ms=(\d+) end_ms=(\d+)',(d/'report.txt').read_text())
    start,end=[int(v)*1000000 for v in window.groups()]
    assert abs((end-start)-row['ns'])<5000000
    log=(d/'gc.log').read_text()
    assert 'Using The Z Garbage Collector' in log or 'Using The Z' in log
    pauses=[]; safepoints=[]; events=[]
    for line in log.splitlines():
        match=re.match(r'\[(\d+)ns\]',line)
        if not match or not start<=int(match[1])<=end:continue
        pause=re.search(r'GC\(\d+\) [YOyo]: Pause .+ ([\d.]+)ms$',line)
        point=re.search(r'Safepoint "Z[^"]+".*Total: (\d+) ns',line)
        if pause:pauses.append(float(pause[1]))
        if point:safepoints.append(int(point[1])/1e6)
        if pause or point:events.append(line)
    (out/(d.name+'-gc.txt')).write_text(window[0]+'\n'+'\n'.join(events)+'\n')
    row.update(pause_events=len(pauses),pause_max_ms=max(pauses,default=0),pause_total_ms=round(sum(pauses),4),
               gc_safepoint_max_ms=max(safepoints,default=0))
    if row['arm']=='iris':row.update(dict.fromkeys(['bypassed','model_fallback','model_opaque','model_translucent','model_block','model_shadows','model_quads'],''))

EXTRA=('high_frames','native_draw_frames','validated_pixels','high_heap_bytes',
       'terrain_draws','shadow_draws','translucent_draws','missing_meshes','native_uploads',
       'depth_pixels','material_pixels','normal_pixels','shadow_pixels','mapped_states')

def verify_high(d,row,evidence):
    log=(d/'stdout.log').read_text()
    assert row['missing']==0 and row['ticks']==960
    assert row['cpu_other']!='' and row['gpu_pct']!=''
    assert 'shader_error=' not in log and 'high_error=' not in log
    pack=d/'shaderpacks'/PACK.name if row['arm']=='iris' else d/'pack.zip'
    assert hashlib.sha512(pack.read_bytes()).hexdigest()==PACK_SHA512
    evidence.append('Pack SHA512 '+PACK_SHA512)
    if row['arm']=='iris':
        assert 'high_link=' not in log
        row.update(dict.fromkeys(EXTRA,''))
        return
    assert row['arm'] in ('v7','v8','v9','v10','v11','v13')
    assert not re.search(r'^\s*- (iris|sodium) ',log,re.M)
    assert 'LAB high_profile=HIGH ' in log
    assert re.findall(r'LAB high_link=(\w+) ',log)==PROGRAMS+(ENTITY_PROGRAMS if row['arm'] in ('v8','v9','v10','v11','v13') else [])
    assert 'high_link=shadow mrt=[0, 1]' in log
    assert 'high_link=gbuffers_terrain mrt=[0, 6, 4]' in log
    assert 'high_link=deferred1 mrt=[0, 5, 4]' in log
    assert row['frames']==row['high_frames']==row['native_draw_frames']
    assert row['cmd_created']==row['cmd_reused']==0
    def parse(label):
        items=[s for s in log.splitlines() if 'LAB '+label+' ' in s]
        assert len(items)==1
        return {k:int(v) for k,v in re.findall(r'(\w+)=(\d+)',items[0])}
    if row['arm'] in ('v8','v9','v10','v11','v13'):
        models=parse('model_measured')
        row.update({'model_'+key:v for key,v in models.items()})
        assert models['opaque']+models['translucent']+models['block']==models['shadows']
        evidence.append(next(l for l in log.splitlines() if 'LAB model_measured' in l))
    probe=parse('high_probe')
    for k in ('depth','material','normal','shadow'):
        assert probe[k]>0
        row[k+'_pixels']=probe[k]
    assert probe['depth']==row['validated_pixels']
    stats=parse('high_measured')
    assert stats['frames']==row['frames']
    assert stats['solid']>=stats['frames'] and stats['shadow']>=stats['frames']
    assert stats['translucent']>0 and stats['uploads']>0
    row.update(terrain_draws=stats['solid'],shadow_draws=stats['shadow'],
               translucent_draws=stats['translucent'],missing_meshes=stats['missing'],
               native_uploads=stats['uploads'],mapped_states=int(re.search(r'LAB material_states=(\d+)',log)[1]))
    assert row['mapped_states']>1000 and row['missing_meshes']==0
    evidence.extend(l.split('LAB ',1)[1] for l in log.splitlines() if 'LAB high_' in l or 'LAB material_states=' in l)

def compare_probes(dirs,out,filename='scene.csv',capture='probe.rgba'):
    from PIL import Image,ImageChops,ImageStat
    pairs=[]
    def read(path):
        data=(path/capture).read_bytes()
        assert len(data)==1920*1080*4
        return Image.frombytes('RGBA',(1920,1080),data).convert('RGB')
    for i in range(0,len(dirs)-1,2):
        first,second=dirs[i:i+2]
        if first.name.endswith('iris'):first,second=second,first
        a,b=read(first),read(second)
        diff=ImageStat.Stat(ImageChops.difference(a,b))
        level=lambda im:round(ImageStat.Stat(im.convert('L')).mean[0],3)
        pairs.append(dict(pair=i//2+1,independent=first.name,reference=second.name,
                          mean_abs_rgb=round(sum(diff.mean)/3,3),mean_luma_independent=level(a),
                          mean_luma_reference=level(b)))
    if pairs: write(out/filename,pairs)

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('prefix')
    parser.add_argument('--out',type=Path,default=GAME/'results-high')
    parser.add_argument('--partial',action='store_true')
    parser.add_argument('--repeat-pair',help='Append a separate V13 and Iris pair in that order')
    parser.add_argument('--prior',help='Optional prefix of a completed V9 series for start-pose RGB comparison')
    args=parser.parse_args()
    prefixes=[args.prefix]+([args.repeat_pair] if args.repeat_pair else [])
    dirs=[d for pref in prefixes for d in completed(pref)]
    version='v13' if any(d.name.endswith('-v13') for d in dirs) else 'v11' if any(d.name.endswith('-v11') for d in dirs) else 'v10' if any(d.name.endswith('-v10') for d in dirs) else 'v9' if any(d.name.endswith('-v9') for d in dirs) else 'v8' if any(d.name.endswith('-v8') for d in dirs) else 'v7'
    if not args.partial:
        expected=[version,'iris','iris',version,version,'iris']
        if args.repeat_pair:
            assert version=='v13' and len(completed(args.prefix))==6
            expected.extend([version,'iris'])
        assert [d.name.rsplit('-',1)[-1] for d in dirs]==expected
    flight_report.export(prefixes,args.out,args.partial,(version,'iris'),repetitions=4 if args.repeat_pair else 3)
    if version in ('v9','v10','v11','v13'):
        from v9_report import export_gpu
        export_gpu(dirs,args.out)
        if version in ('v10','v11','v13'):
            import route_times
            route_times.export(args.out)
    if version in ('v11','v13'):
        import v11_report
        v11_report.export(dirs,args.out,content=version=='v13')
    if dirs and all((d/'probe.rgba').is_file() for d in dirs):compare_probes(dirs,args.out)
    if version in ('v11','v13'):compare_probes(dirs,args.out,'scene-night.csv','end.rgba')
    if args.prior:
        assert version=='v10' and not args.partial
        current=[d for d in dirs if d.name.endswith('-v10')]
        prior=[d for d in completed(args.prior) if d.name.endswith('-v9')]
        assert len(current)==len(prior)==3
        compare_probes([p for pair in zip(current,prior) for p in pair],args.out,'scene-v9.csv')
    if not args.partial:
        with (args.out/'runs.csv').open() as f:rows=list(csv.DictReader(f))
        pairs=[]
        for i in range(len(rows)//2):
            a,b=rows[2*i:2*i+2]
            if a['arm']=='iris':a,b=b,a
            pairs.append(dict(pair=i+1,independent=a['run'],reference=b['run'],
                              **{k+'_pct':round(100*(float(a[k])/float(b[k])-1),3) for k in ['avg','low1','low01']},
                              cpu_other_gap_pp=round(float(a['cpu_other'])-float(b['cpu_other']),2)))
        write(args.out/'pairs.csv',pairs)
        if version in ('v8','v9','v10','v11','v13'):
            from analyze import frames
            grouped=[]
            for arm in (version,'iris'):
                samples=[ns for d in dirs if d.name.endswith('-'+arm) for ns in frames(d/'flight.bin')]
                grouped.append(dict(arm=arm,frames=len(samples),**flight_report.measure(samples)))
            write(args.out/'pooled.csv',grouped)

if __name__=='__main__': main()
