# SPDX-License-Identifier: MPL-2.0
"""Prepare exactly the pinned Complementary ZIP for the lab's Overworld backend.
Outputs are a disposable local compiler cache and must never ship with the lab.
"""
from pathlib import Path
import hashlib, re, subprocess, zipfile
import run

PACK=run.WORK/'ComplementaryReimagined_r5.10.1.zip'
CACHE=run.WORK/'high-cache'
UNBOUND=run.WORK/'ComplementaryUnbound_r5.10.1.zip'
UNBOUND_HASH='a4dd92aad49c96db70c12e5958febb45aea39db9d05705b9e7cab564c3e24c7b41ed39ce900a955747f2505728198b996320117429a26854781ec47264dbad02'
ENTITY_PROGRAMS=['gbuffers_entities','gbuffers_entities_translucent','gbuffers_block']
PROGRAMS=['shadow','gbuffers_skybasic','gbuffers_terrain','deferred1','gbuffers_water',
          'composite','composite1','composite4','composite5','composite6','composite7','final']
DEFINES="""
#define MC_VERSION 260300
#define IS_IRIS
#define IRIS_HAS_TRANSLUCENCY_SORTING
#define IRIS_FEATURE_BLOCK_EMISSION_ATTRIBUTE
#define MC_GL_VENDOR_NVIDIA
#define MC_GL_RENDERER_GEFORCE
#define MC_OS_LINUX
#define MC_RENDER_STAGE_STARS 5
#define MC_RENDER_STAGE_SUN 3
#define MC_RENDER_STAGE_MOON 4
#define MC_RENDER_STAGE_TERRAIN_SOLID 8
#define MC_RENDER_STAGE_TERRAIN_CUTOUT_MIPPED 9
#define MC_RENDER_STAGE_TERRAIN_CUTOUT 10
#define MC_RENDER_STAGE_TERRAIN_TRANSLUCENT 12
"""
def cpp(text):
    cmd=['cpp','-P','-C','-nostdinc','-undef','-x','c','-']
    result=subprocess.run(cmd,input=DEFINES+text,text=True,capture_output=True)
    if result.returncode:raise ValueError(result.stderr[:1000])
    return result.stdout

def overlay_mixins(unbound=False):
    # Both pinned profiles use unconditional pipeline directives. Keep vanilla
    # behavior for missing or conditional options in other packs.
    pack=UNBOUND if unbound else PACK
    if hashlib.sha512(pack.read_bytes()).hexdigest()!=(UNBOUND_HASH if unbound else run.PACK_SHA512):
        raise ValueError('unexpected Complementary ZIP')
    with zipfile.ZipFile(pack) as z:
        props=read_overlay_options(z.read('shaders/shaders.properties').decode('utf-8-sig'))
    return [hook for key,hook in [('vignette','PackVignetteHook'),('underwaterOverlay','PackWaterHook')] if props.get(key)=='false']

def read_overlay_options(text):
    result={}
    depth=0
    for line in text.splitlines():
        line=line.strip()
        if line.startswith('#if'):depth+=1
        if line.startswith('#endif'):depth=max(0,depth-1)
        match=re.fullmatch(r'(vignette|underwaterOverlay)\s*=\s*(true|false)',line)
        if match and not depth:result[match[1]]=match[2]
    return result

def prepare(extended=False,unbound=False):
    pack=UNBOUND if unbound else PACK
    cache=run.WORK/('v8-unbound' if unbound else 'v8-high') if extended else CACHE
    if hashlib.sha512(pack.read_bytes()).hexdigest()!=(UNBOUND_HASH if unbound else run.PACK_SHA512):
        raise ValueError('unexpected Complementary ZIP')
    cache.mkdir(exist_ok=True)
    with zipfile.ZipFile(pack) as z:
        def read(name):return z.read('shaders/'+name).decode('utf-8-sig').replace('\r','')
        props=read('shaders.properties')
        high=re.search(r'profile\.HIGH\s*=\s*(.+)',props)[1].split()
        options=dict(item.split('=') for item in high)
        if options['SHADOW_QUALITY']!='2' or options['COLORED_LIGHTING']!='0':raise ValueError(high)
        def expand(name,stack=()):
            if name in stack or len(stack)>32:raise ValueError(name)
            text=read(name)
            def include(match):
                key=match[1]
                path=key[1:] if key.startswith('/') else (Path(name).parent/key).as_posix()
                return '\n'+expand(path,stack+(name,))+'\n'
            text=re.sub(r'(?m)^\s*#include\s+"([^"]+)"',include,text)
            text=re.sub(r'(?m)^\s*#(?:version|extension)\b.*','',text)
            if name=='lib/common.glsl':
                for key,val in options.items():
                    if key=='shadowDistance':pattern=r'const float shadowDistance\s*=\s*([\d.]+)'
                    else:pattern=r'#define\s+'+key+r'\s+(-?[\d.]+)'
                    if val not in re.findall(pattern,text):raise ValueError((key,val))
            return text
        if extended:
            content=read('entity.properties')
            filtered='\n'.join(l for l in content.splitlines() if not l.lstrip().startswith('#') or re.match(r'^\s*#(if|else|elif|endif)',l))
            (cache/'entities').write_text(cpp(filtered))
        blocks=read('block.properties')
        body='\n'.join(line for line in blocks.splitlines() if not line.lstrip().startswith('#') or re.match(r'^\s*#(if|else|elif|endif)',line))
        (cache/'blocks').write_text(cpp(body))
        for file in ['noise.png','cloud-water.png']:
            (cache/file).write_bytes(z.read('shaders/lib/textures/'+file))
        def active(name,ext):return cpp(expand(f'world0/{name}.{ext}'))
        for i,name in enumerate(PROGRAMS+(ENTITY_PROGRAMS if extended else [])):
            for ext in ['vsh','fsh']:
                source=active(name,ext)
                (cache/f'{name}.{ext}').write_text(source)
                if ext=='fsh':
                    targets=re.findall(r'(?:DRAWBUFFERS|RENDERTARGETS):\s*([\d,]+)',source)
                    print(name,targets,re.findall(r'const bool (colortex\d+)MipmapEnabled\s*=\s*true',source))
        if extended:
            rotation=re.search(r'const float sunPathRotation\s*=\s*([-\d.]+)',(cache/'gbuffers_terrain.vsh').read_text())[1]
            (cache/'rotation').write_text(rotation)
        (cache/'profile').write_text('HIGH '+' '.join(high)+'\n')
if __name__=='__main__':
    import sys
    prepare('--extended' in sys.argv,'--unbound' in sys.argv)
