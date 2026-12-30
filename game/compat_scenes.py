# SPDX-License-Identifier: MPL-2.0
"""Offline slider over original RGB captures. Also produces an optional small preview."""
import argparse,json,os,subprocess
from pathlib import Path
from compat_report import ARMS,TICKS,LABELS,raw,WORK,GAME,read

def create(prefix,folder,preview=False):
    rows=read(folder/'scenes.csv')
    assert [int(r['tick']) for r in rows]==list(TICKS)
    root=folder if not preview else Path(os.environ['ORCA_CHAT_SCRATCH_DIR'])
    stem='compat12-a413-' if preview else 'captures/'
    ((root/stem).parent if preview else root/stem).mkdir(parents=True,exist_ok=True)
    images=tabs=''
    size=0
    for i,t in enumerate(TICKS):
        tabs+=f'<button data-i="{i}">{LABELS[i]}</button>'
        shots={}
        for j,arm in enumerate(ARMS,1):
            src=WORK/f'{prefix}-{j}-{arm}'/raw(t)
            name=stem+str(t)+'-'+arm+('.webp' if preview else '.png')
            dest=root/name
            args=['-vf','vflip,scale=1152:648:flags=lanczos','-c:v','libwebp','-q:v','94'] if preview else ['-vf','vflip','-pix_fmt','rgb24','-compression_level','3','-c:v','png']
            if not dest.exists() or src.stat().st_mtime>dest.stat().st_mtime:
                subprocess.run(['ffmpeg','-loglevel','error','-y','-f','rawvideo','-s','1920x1080','-pix_fmt','rgba','-i',src,'-frames:v','1',*args,'-threads','2',dest],check=True)
            size+=dest.stat().st_size
            shots[arm]=f'<img src="{name}" alt="{LABELS[i]} {arm}" data-arm="{arm}">'
        images+='<div class="scene" hidden>'+shots['iris']+'<div class="left">'+shots['v12']+shots['v11']+'</div></div>'
    if preview:assert size<16_000_000
    text=(GAME/'resources/compat.html').read_text()
    text=text.replace('<!--TABS-->',tabs).replace('<!--IMAGES-->',images)
    text=text.replace('/*DATA*/[]',json.dumps(rows,ensure_ascii=False))
    note='정오는 달의 위상이 달랐던 예열 화면입니다.'
    if preview:note+=' 화면은 미리보기용으로 축소했습니다.'
    text=text.replace('<!--FOOT-->',note)
    out=root/('compat12-a413.html' if preview else 'compare.html')
    out.write_text(text)
    print(out,size)
if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('prefix')
    parser.add_argument('folder',type=Path)
    parser.add_argument('--preview',action='store_true')
    args=parser.parse_args()
    create(args.prefix,args.folder,args.preview)
