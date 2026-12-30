# SPDX-License-Identifier: MPL-2.0
"""Extract unscaled stills from the same source frames as the comparison."""
import csv,gzip,os,subprocess,sys
from pathlib import Path
from analyze import WORK,GAME
from movie import SIZE,FPS

def extract(folder,frame,path):
    with (folder/'movie.rgba').open('rb') as f:
        f.seek(frame*SIZE)
        src=f.read(SIZE)
    assert len(src)==SIZE
    subprocess.run(['ffmpeg','-loglevel','error','-y','-f','rawvideo','-s','1920x1080','-pix_fmt','rgba','-i','pipe:0',
                    '-frames:v','1','-vf','vflip','-pix_fmt','rgb24','-compression_level','4',str(path)],input=src,check=True)

if __name__=='__main__':
    prefix=sys.argv[1]
    folder=Path(os.environ['ORCA_CHAT_SCRATCH_DIR'])
    with gzip.open(GAME/'results-v8/video-sync.csv.gz','rt') as f:
        rows=list(csv.DictReader(f))
    tabs=images=''
    total=0
    for i,second in enumerate(map(int,sys.argv[2:])):
        # Pick the nearest pair in a 400 ms interval around this scene.
        k=second*FPS
        row=min(rows[max(0,k-12):k+13],key=lambda r:float(r['delta_m']))
        frame=int(row['output_frame'])
        t=frame/FPS
        print(i,t,row['delta_m'])
        info=f"{t:.2f}초 지점 · 카메라 위치 차이 {float(row['delta_m'])*100:.1f}cm"
        tabs+=f'<button data-index="{i}" data-info="{info}">{t:.1f}초</button>'
        shots=[]
        for j,arm in enumerate(['v8','iris'],1):
            path=folder/f'vescryl-v8-{arm}-{frame:04d}.png'
            extract(WORK/(prefix+f'-{j}-{arm}'),int(row[arm+'_capture']),path)
            total+=path.stat().st_size
            shots.append(f'<img src="{path.name}" alt="{arm} 비행 화면">')
        images+=f'<div class="scene">{shots[1]}<div class="left">{shots[0]}</div></div>'
    assert total<16*1024**2,total
    html=(GAME/'resources/compare-scenes.html').read_text().replace('<!--TABS-->',tabs).replace('<!--IMAGES-->',images)
    (folder/'v8-scenes-c813.html').write_text(html)
    print('Images in bytes',total)
