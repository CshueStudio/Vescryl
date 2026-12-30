# SPDX-License-Identifier: MPL-2.0
"""Recompute the stored V12 screen metrics without modpack, GPU or Java."""
import re,sys,math
from pathlib import Path
from statistics import mean
from PIL import Image
from compat_report import ARMS,TICKS,compare,read,frames,camera,validate_climate

def verify(root):
    clients=read(root/'clients.csv')
    assert [r['arm'] for r in clients]==[*ARMS,'unbound']
    versions={r['id']:r for r in read(root/'mods.csv')}
    config=read(root/'pack.csv')
    assert len(versions)==184 and len(config)==207
    assert {m['id'] for m in config if m['status'] in ('updated','common')}==set(versions)
    changes={m['id'] for m in config if m['status']=='updated'}
    assert changes=={'moreculling','fusion','emi','betterclouds','bathymetry'}
    assert all(versions[m['id']]['sha512']==m['sha512'] for m in config if m['status']=='common')
    assert all(re.fullmatch('[0-9a-f]{128}',v['sha512']) for v in versions.values())
    issues=read(root/'log-issues.csv')
    poses={}
    for client in clients:
        arm=client['arm']
        folder=root/arm
        n=480 if arm=='unbound' else 960
        assert client['common']=='184' and int(client['ticks'])==n
        assert client['emi_errors']==client['mixin_failures']==client['flight_errors']=='0'
        assert sum(int(x['count']) for x in issues if x['arm']==arm)==int(client['errors'])
        report=(folder/'report.txt').read_text()
        ts=frames(folder/'flight.bin')
        assert len(ts)==int(client['frames']) and min(ts)>0 and report.endswith('finished\n')
        assert f'flight frames={len(ts)} draws={len(ts)} ns={sum(ts)} ticks={n} ' in report
        assert ' missing=0 ' in report
        evidence=(folder/'evidence.txt').read_text()
        assert 'Baked '+client['recipes']+' recipes' in evidence
        assert 'environment tick=0 ' in evidence
        if arm in ('unbound','v12'):
            assert 'pack_vignette=shader_only' in evidence
            assert re.search(r'high_measured .*?missing=0 ',evidence)
        if arm=='unbound':
            assert 'content_probe blocks=24 vanilla=10080 mapped=10316 fallback=0' in evidence
            assert Image.open(folder/'blocks.png').size==(1920,1080)
        validate_climate(read(folder/'climate.csv'),n)
        positions=read(folder/'path.csv')
        assert len(positions)==n+1
        for i,row in enumerate(positions):
            a=i*math.pi/240
            assert int(row['tick'])==i and math.dist([float(row[k]) for k in ('x','y','z')],
                [192-96*math.cos(a),122+9*math.sin(2*a),32+96*math.sin(a)])<1e-5
        if arm in ARMS:
            poses[arm]=camera('LAB '+evidence.replace('\n','\nLAB '))
            assert set(poses[arm])==set(TICKS)
            assert all('moon=FULL_MOON' in l for l in evidence.splitlines() if l.startswith('environment tick=') and not l.startswith('environment tick=0 '))
    rows=read(root/'scenes.csv')
    assert len(rows)==len(TICKS)
    for t,row in zip(TICKS,rows):
        assert all(math.dist(poses['iris'][t],poses[arm][t])<0.0001 for arm in ARMS)
        pictures={arm:Image.open(root/'captures'/f'{t}-{arm}.png').convert('RGB') for arm in ARMS}
        assert all(p.size==(1920,1080) for p in pictures.values())
        assert {k:str(x) for k,x in compare(pictures,t).items()}==row
    for block in (rows[1:],rows):
        before,after=[mean(float(r[arm+'_mae']) for r in block) for arm in ('v11','v12')]
        print(f'{len(block)} views: {before:.4f} -> {after:.4f}, decrease {(1-after/before)*100:.2f}%')
    print('Verified 24 flight captures, 4 clients, 184 common mods and local block fixture.')

if __name__=='__main__':
    verify(Path(sys.argv[1]))
