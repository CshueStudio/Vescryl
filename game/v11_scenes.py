# SPDX-License-Identifier: MPL-2.0
"""Offline slider for actual pre- and post-benchmark framebuffer captures."""
import base64,subprocess,sys
from analyze import WORK,GAME

def encode(raw):
    assert raw.stat().st_size==1920*1080*4
    # OpenGL returns scanlines starting from the bottom of the frame.
    data=subprocess.check_output(['ffmpeg','-loglevel','error','-f','rawvideo','-s','1920x1080',
         '-pix_fmt','rgba','-i',str(raw),'-frames:v','1','-vf','vflip','-pix_fmt','rgb24',
         '-c:v','png','-compression_level','5','-f','image2pipe','-'])
    return 'data:image/png;base64,'+base64.b64encode(data).decode()

if __name__=='__main__':
    prefix=sys.argv[1]
    version=sys.argv[2] if len(sys.argv)>2 else 'v11'
    assert version in ('v11','v13')
    tabs=images=''
    for i,(name,label,info) in enumerate([('probe','정오','첫 비교의 비행 직전 화면입니다.'),
                                          ('end','자정','첫 비교의 960틱 종료 직후 화면입니다.')]):
        tabs+=f'<button data-index="{i}" data-info="{info}">{label}</button>'
        shots=[]
        for j,arm in enumerate((version,'iris'),1):
            url=encode(WORK/f'{prefix}-{j}-{arm}'/(name+'.rgba'))
            shots.append(f'<img src="{url}" alt="{label} {arm}">')
        images+=f'<div class="scene">{shots[1]}<div class="left">{shots[0]}</div></div>'
    html=(GAME/'resources/compare-scenes.html').read_text().replace('V8',version.upper())
    html=html.replace('<!--TABS-->',tabs).replace('<!--IMAGES-->',images)
    output=GAME/'results-v13/scenes.html' if version=='v13' else WORK/'v11-scenes.html'
    output.parent.mkdir(exist_ok=True,parents=True)
    output.write_text(html)
