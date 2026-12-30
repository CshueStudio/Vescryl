# SPDX-License-Identifier: MPL-2.0
"""Minecraft 26.3, Linux x86-64. Install into build/mc only, never the user's launcher."""
import hashlib, json, os, shutil, subprocess, zipfile
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from run import GAME,WORK,LOOM

BASE=WORK/'v13lab'
LOADERS={
 'neo':('https://maven.neoforged.net/releases/net/neoforged/neoforge/26.3.0.119/neoforge-26.3.0.119-installer.jar','088eb0a44f7644ad86fd65a35f30e1c9ad27723d'),
 'forge':('https://maven.minecraftforge.net/net/minecraftforge/forge/26.3-66.1.14/forge-26.3-66.1.14-installer.jar','2ae8394564b30e2fa0c7ffeaabf97bc2cbf5b71a')}

def get(url,path,sha1):
    path.parent.mkdir(exist_ok=True,parents=True)
    if not path.exists():
        subprocess.run(['curl','--retry','3','-fsSL',url,'-o',path],check=True)
    if sha1 and hashlib.sha1(path.read_bytes()).hexdigest()!=sha1:raise ValueError(path)
    return path

def install(key):
    home=BASE/'launcher'/key
    server=BASE/('server-'+key)
    url,h=LOADERS[key]
    installer=get(url,BASE/(key+'.jar'),h)
    van=home/'versions/26.3'
    js=van/'26.3.json'
    if not js.exists():
        manifest=get('https://piston-meta.mojang.com/mc/game/version_manifest_v2.json',BASE/'mc.json',None)
        info=next(v for v in json.loads(manifest.read_text())['versions'] if v['id']=='26.3')
        get(info['url'],js,info['sha1'])
    mc=json.loads(js.read_text())
    if not (van/'26.3.jar').exists():shutil.copyfile(LOOM/'26.3/minecraft-client.jar',van/'26.3.jar')
    if hashlib.sha1((van/'26.3.jar').read_bytes()).hexdigest()!=mc['downloads']['client']['sha1']:raise ValueError('26.3.jar')
    install=['java','-Djava.awt.headless=true','-jar',installer]
    if not list(home.glob('versions/*forge*/*.json')):
        (home/'launcher_profiles.json').write_text('{"profiles":{}}')
        subprocess.run(install+['--installClient',home],cwd=home,check=True)
    if not (server/'run.sh').exists():
        server.mkdir(exist_ok=True)
        subprocess.run(install+['--installServer'],cwd=server,check=True)
    metadata=json.loads(next(home.glob('versions/*forge*/*.json')).read_text())
    libs=home/'libraries'
    artifacts={}
    for lib in metadata['libraries']+mc['libraries']:
        parts=lib['name'].split(':')
        if any(r['os']['name']!='linux' for r in lib.get('rules',[])):continue
        if 'natives-' in lib['name'] and parts[-1]!='natives-linux':continue
        info=lib['downloads']['artifact']
        artifacts.setdefault(tuple(parts[:2]+parts[3:]),info)
    def jar(info):
        path=libs/info['path']
        if not path.exists():
            cache=Path.home()/'.gradle/caches/modules-2/files-2.1'
            p=Path(info['path'])
            found=cache/'.'.join(p.parts[:-3])/p.parts[-3]/p.parts[-2]/info['sha1']/p.name
            if found.exists():
                path.parent.mkdir(exist_ok=True,parents=True)
                shutil.copyfile(found,path)
        return get(info['url'],path,info['sha1'])
    with ThreadPoolExecutor(4) as pool:
        cp=list(pool.map(jar,artifacts.values()))
    cp.append(van/'26.3.jar')
    metadata['cp']=os.pathsep.join(map(str,cp))
    metadata['libs']=str(libs)
    return metadata

def configure(key,config):
    mixins=config['client']
    if 'CompileHook' in mixins:
        for f in ('MeshHook','WriterHook','IndigoHook','SeparateAoHook'):mixins.remove(f)
        mixins.append('FmlAoHook')
        # Let FML select sections, including its own custom geometry callbacks.
        for name in ('PriorityHook','PublishHook','DestinationHook','DispatchHook'):mixins.remove(name)
        if key=='neo':
            mixins.remove('CompileHook')
            mixins.remove('DeltaHook')
            mixins.remove('AsyncHook')
            mixins+=['NeoCompileHook','NeoSectionAccess','NeoAsyncHook']
    config.update(minVersion='0.8',compatibilityLevel='JAVA_21')

def metadata(jar,key,cp,config):
    neo=key=='neo'
    filename='neoforge.mods.toml' if neo else 'mods.toml'
    jar.writestr('META-INF/MANIFEST.MF','Manifest-Version: 1.0\r\n'+('' if neo else 'MixinConfigs: vescryl.mixins.json\r\n')+'\r\n')
    jar.writestr('META-INF/'+filename,'''modLoader="javafml"
loaderVersion="[1,)"
license="MPL-2.0"
[[mods]]
modId="vescryl"
version="1.0.0"
displayName="Vescryl"
logoFile="vescryl.png"
description="Client renderer instrumentation"
'''+('[[mixins]]\nconfig="vescryl.mixins.json"\n' if neo else 'displayTest="IGNORE_ALL_VERSION"\n'))
    out=BASE/('entry-'+key)
    out.mkdir(parents=True,exist_ok=True)
    ns='net.neoforged' if neo else 'net.minecraftforge'
    src=out/'Entry.java'
    src.write_text(f'package vescryl; @{ns}.fml.common.Mod("vescryl") public final class Entry {{}}')
    # Forge's Mixin 0.8.7 expects @Redirect.at to be a single annotation.
    # Recompile against its annotation API instead of reusing Fabric's At[].
    redirects=[]
    if not neo:
        for name in config['client']:
            file=GAME/'src/vescryl/mixin'/(name+'.java')
            if '@Redirect' in file.read_text():redirects.append(file)
    subprocess.run(['javac','-proc:none','-cp',cp+os.pathsep+str(WORK/'classes'),
                    '-d',out,src,*redirects],check=True)
    jar.write(out/'vescryl/Entry.class','vescryl/Entry.class')
    return {f.stem:out/'vescryl/mixin'/(f.stem+'.class') for f in redirects}

def client(v,here,flags,options):
    shutil.move(here/'vescryl.jar',here/'mods/vescryl.jar')
    extra=[s.replace('${library_directory}',v['libs']) for s in v['arguments']['jvm']]
    return ['java','--enable-native-access=ALL-UNNAMED','-Xms2G','-Xmx8G','-Dvescryl.fml=true',*extra,
            *[s for s in flags if not s.startswith('-Dfabric.')],'-cp',v['cp'],v['mainClass'],
            *v['arguments']['game'],'--gameDir',str(here),*options]
