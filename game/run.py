# SPDX-License-Identifier: MPL-2.0
"""Run isolated Minecraft 26.3 Fabric clients against the loopback lab server."""
from pathlib import Path
import argparse, hashlib, json, os, re, shutil, subprocess, time, zipfile
from world import open_world

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / 'build/mc'
GAME = ROOT / 'game'
COMPARE = ['rust','v2','sodium','v2','sodium','rust','sodium','rust','v2']
SERIES = ['base','rust','sodium','rust','sodium','base','sodium','base','rust']
LOOM = Path.home()/'.gradle/caches/fabric-loom'
ARGFILE = ROOT.parent/'cshue-framework/dev/client/build/loom-cache/argFiles/runClient1'
SODIUM_SHA512 = 'd606baea4b347afd1b210e0d27a465946e0ca0a78af61dd25b620c54637e68bdb5bd2075ad9d58b14f859e7ed837babffd746ee3b51fe4e02c00aa09650d0c3b'
IRIS_SHA512 = 'c6c3017eec6cf816bd672389d0332f2d3f99f54131aaf2c0644d2f8adc9251e6391d0a2228905d6b0b021f1dcb84ef532969ec495b258150080cbfb405510b3b'
PACK_SHA512 = '0dd864b05e7682b7321111ffce667b7599bf61f8e99a53790a5fd6911cd16809e4b8f381b5d6b316e930e14eafafe1eb8b6e69a99c51459f931078edb224321e'
IRIS_ARMS = ('iris','irisfx','v5iris')
PACK_ARMS = ('v5pack','sodiumpack')
FX_ARMS = ('v4fx','sodiumfx')

def renderer(arm):
    return 'sodium' if arm in IRIS_ARMS else arm.removesuffix('fx').removesuffix('pack')

def shaders(arm,here,iris_pack=None,*,fabric=True):
    if arm in PACK_ARMS:
        shutil.copyfile(GAME/'results-v4/Forest.zip',here/'Forest.zip')
    if arm in FX_ARMS:
        shutil.copyfile(GAME/'resources/Forest/shaders/forest.glsl',here/'forest.glsl')
    if arm not in IRIS_ARMS:
        return ''
    iris=WORK/'iris-fvZhQOqk.jar'
    if fabric and hashlib.sha512(iris.read_bytes()).hexdigest()!=IRIS_SHA512:
        raise ValueError('Iris 1.12.3 file checksum mismatch')
    dest=here/'shaderpacks'
    dest.mkdir()
    if iris_pack is not None:
        name=iris_pack.name
        shutil.copyfile(iris_pack,dest/name)
    elif arm=='irisfx':
        name='Forest.zip'
        with zipfile.ZipFile(dest/name,'w') as archive:
            for f in sorted((GAME/'resources/Forest/shaders').iterdir()):
                archive.write(f,'shaders/'+f.name)
    else:
        pack=WORK/'ComplementaryReimagined_r5.10.1.zip'
        if hashlib.sha512(pack.read_bytes()).hexdigest()!=PACK_SHA512:
            raise ValueError('Complementary file checksum mismatch')
        name=pack.name
        shutil.copyfile(pack,dest/name)
    (here/'config').mkdir()
    (here/'config/iris.properties').write_text(f'enableShaders=true\nshaderPack={name}\nallowUnknownShaders=true\n')
    return os.pathsep+str(iris) if fabric else ''

OPTIONS = """version:5023
graphicsPreset:"custom"
onboardAccessibility:false
tutorialStep:none
pauseOnLostFocus:false
skipMultiplayerWarning:true
enableVsync:false
maxFps:260
renderDistance:10
simulationDistance:5
preferredGraphicsBackend:"opengl"
overrideWidth:1920
overrideHeight:1080
soundCategory_music:0.0
soundCategory_master:0.0
"""

def build():
    WORK.mkdir(parents=True, exist_ok=True)
    args = Path(os.environ.get('LAB_LOOM_ARGS',ARGFILE)).read_text().splitlines()
    jars = args[args.index('-classpath')+1].split(os.pathsep)
    start = next(i for i,f in enumerate(jars) if Path(f).name.startswith('fabric-loader-'))
    jars = jars[start:]
    assert all(Path(f).is_file() and 'cshue-' not in Path(f).name for f in jars)
    assert any('minecraft-merged' in f and '26.3' in f for f in jars)
    cp = os.pathsep.join(jars)
    dest = WORK/'classes'
    dest.mkdir(exist_ok=True)
    subprocess.run(['cargo','build','--release','--locked','--offline'], cwd=ROOT,check=True)
    subprocess.run(['javac','-proc:none','-cp',cp,'-d',dest,ROOT/'java/vescryl/Bridge.java',
                    *sorted((GAME/'src').rglob('*.java'))],check=True)
    return cp

def mod(arm, dest, profile, platform=None):
    content=arm=='v12' and os.environ.get('LAB_CONTENT_PROBE')=='1'
    sdr=os.environ.get('LAB_COMPAT')=='1' and os.environ.get('LAB_AZURE')=='1'
    mixins = ['ClientHook','RenderHook','MouseHook']
    if os.environ.get('LAB_FLIGHT')=='1':
        mixins = ['FlightHook','PilotHook','StreamHook','RenderHook','MouseHook','TimerHook']
    if sdr:mixins.append('SdrWindowHook')
    if sdr and platform:mixins+=['CaptureHook','PonderTooltipHook']
    if arm=='v12':
        import high_pack
        mixins+=high_pack.overlay_mixins(os.environ.get('LAB_UNBOUND')=='1')
    if arm in FX_ARMS+PACK_ARMS: mixins.append('ForestHook')
    if arm=='v5iris': mixins+=['CompatPoolHook','CompatBudgetHook']
    arm=renderer(arm)
    high=arm in ('v7','v8','v9','v10','v11','v12')
    if arm in ('v8','v9','v10','v11','v12'):
        mixins+=['ModelHook','BlockModelHook','RememberBlockHook','ModelVertexHook','RenderStateAccess','TextureMapAccess','BindingAccess']
    if high:
        mixins+=['HighHook','NativeListHook','NativeGroupHook','SeparateAoHook','SeparateLightHook']
        arm='v4'
    if arm=='v6': mixins.append('ShaderHook')
    if arm in ('v5','v6'): arm='v4'
    mixins += ['SodiumHook'] if arm=='sodium' else ['CompileHook']
    if arm=='rust':
        mixins.append('CullHook')
    if arm in ('v2','v3','v4'):
        mixins += ['ChangeHook','CopyHook','RegionHook','DeltaHook','MeshHook','IndigoHook','WriterHook','SliceHook','LayerHook']
    if arm=='v3' and profile:
        mixins += ['DispatchHook','DestinationHook']
    if arm=='v4':
        mixins += ['PriorityHook','AsyncHook','DispatchHook','DestinationHook','PublishHook']
    if arm in ('v3','v4') and not high:
        mixins.append('DrawHook')
    if profile:
        mixins.append("SodiumProfileHook" if arm=="sodium" else "CompileProfileHook")
    metadata = dict(schemaVersion=1,id='vescryl',name='Vescryl',version='1.0.0',environment='client',icon='vescryl.png',
                    license='MPL-2.0',contact={'sources':'https://github.com/CshueStudio/Vescryl'},
                    mixins=['vescryl.mixins.json'],depends={'minecraft':'26.3.x'})
    if content:metadata['entrypoints']={'main':['vescryl.ContentProbe']}
    config = dict(required=True,package='vescryl.mixin',client=mixins,injectors={'defaultRequire':1})
    fml=platform is not None and not platform.fabric
    with zipfile.ZipFile(dest,'w') as jar:
        if fml:
            import multiloader
            multiloader.configure(platform.key,config)
            recompiled=multiloader.metadata(jar,platform.key,platform.version['cp'],config)
        else:
            jar.writestr('fabric.mod.json',json.dumps(metadata))
        jar.write(ROOT/'docs/brand/vescryl.png',metadata['icon'])
        for name in ('LICENSE','NOTICE'):
            jar.write(ROOT/name,'META-INF/'+name)
        jar.writestr('vescryl.mixins.json',json.dumps(config))
        if sdr:
            for lang in (GAME/'resources/azure-lang').glob('*.json'):
                jar.write(lang,'assets/vescryl/lang/'+lang.name)
        if content:
            for path,model in [('stone','diamond_block'),('diamond_block','gold_block')]:
                jar.writestr('assets/lab_probe/blockstates/'+path+'.json',
                             json.dumps({'variants':{'':{'model':'minecraft:block/'+model}}}))
        for f in (WORK/'classes/vescryl').rglob('*.class'):
            if fml and f.stem in ('ContentProbe','IndigoHook','SeparateAoHook'):continue
            if fml and f.parent.name=='mixin' and f.stem.split('$')[0] not in mixins:continue
            jar.write(recompiled.get(f.stem,f) if fml else f,f.relative_to(WORK/'classes'))

def launch(cp,arm,name,command,check=False,profile=False,iris_pack=None,*,server_dir=None,platform=None):
    v13=platform is not None
    fabric=not v13 or platform.fabric
    # Keep V12's pack interpreter and graphics flags. The platform provides
    # the V13 class list, content pack, readbacks and route checks to both arms.
    if arm=='v13':
        if not v13:raise ValueError('use series13.py for the V13 server and content')
        arm='v12'
    flight=os.environ.get('LAB_FLIGHT')=='1'
    move=os.environ.get('LAB_MOTION')=='1'
    if move and (not check or renderer(arm)!='v4'):
        raise ValueError('camera movement is a standalone v4 validation only')
    here = WORK/name
    here.mkdir()
    (here/'options.txt').write_text(OPTIONS+('inactivityFpsLimit:"minimized"\n' if flight else ''))
    mod(arm,here/'vescryl.jar',profile,platform)
    cp += os.pathsep+str(here/'vescryl.jar')
    cp += shaders(arm,here,iris_pack,fabric=fabric)
    if fabric and renderer(arm)=='sodium':
        sodium = WORK/'sodium.jar'
        if hashlib.sha512(sodium.read_bytes()).hexdigest()!=SODIUM_SHA512:
            raise ValueError('Sodium 0.9.4 file checksum mismatch')
        cp += os.pathsep+str(sodium)
    flags = ['-Dfabric.development=true','-Dfabric.defaultModDistributionNamespace=official',
             '-Dfabric.defaultMixinRemapType=static',f'-Djava.library.path={ROOT}/target/release{os.pathsep}{ROOT}/shader/target/release',
             f'-Dvescryl.check={str(check).lower()}',f'-Dvescryl.profile={str(profile).lower()}','-Xlog:gc:file=gc.log:uptimemillis']
    if arm in IRIS_ARMS:
        flags.append('-Dvescryl.iris='+next((here/'shaderpacks').iterdir()).name)
    if os.environ.get('LAB_EDITS')=='1':
        flags.append('-Dvescryl.edits=true')
    if arm=='v6':
        if flight or not check:
            raise ValueError('v6 is a shader compatibility check')
        flags.append('-Dvescryl.rustShader=true')
        shutil.copyfile(os.environ['LAB_SHADER_ZIP'],here/'pack.zip')
    if os.environ.get('LAB_MOVIE')=='1':flags.append('-Dvescryl.movie=true')
    if os.environ.get('LAB_SERIES8')=='1':
        flags.remove('-Xlog:gc:file=gc.log:uptimemillis')
        flags+=['-Xlog:gc*,safepoint:file=gc.log:uptimenanos','-XX:+UseZGC']
    if arm in ('v8','v9','v10','v11','v12'):
        import high_pack
        alt=os.environ.get('LAB_UNBOUND')=='1'
        if arm in ('v9','v10') and alt:raise ValueError('V9/V10 use Reimagined HIGH noon shadows')
        flags+=['-Dvescryl.v8=true','-Dvescryl.high=true']
        shutil.copytree(WORK/('v8-unbound' if alt else 'v8-high'),here/'high')
        if arm in ('v9','v10','v11','v12'):(here/'high/v9').touch()
        if arm in ('v10','v11','v12'):(here/'high/v10').touch()
        if arm=='v12':
            flags.append('-Dvescryl.v12=true')
            if os.environ.get('LAB_CONTENT_PROBE')=='1':
                flags.append('-Dvescryl.contentProbe=true')
                # The fixture adds a mapping to the test copy of the pack cache only.
                with (here/'high/blocks').open('a') as out:out.write('\nblock.10316=lab_probe:stone\n')
        if arm in ('v11','v12'):(here/'high/v11').touch()
        shutil.copyfile(high_pack.UNBOUND if alt else high_pack.PACK,here/'pack.zip')
    if arm=='v7':
        flags.append('-Dvescryl.high=true')
        shutil.copytree(WORK/'high-cache',here/'high')
        shutil.copyfile(WORK/'ComplementaryReimagined_r5.10.1.zip',here/'pack.zip')
    if arm.startswith('v5') or arm in ('v6','v7','v8','v9','v10','v11','v12'):
        flags.append('-Dvescryl.adaptive=true')
    if arm in PACK_ARMS:
        flags.append('-Dvescryl.finalPack=Forest.zip')
    if flight:
        flags.append('-Dvescryl.laps='+os.environ.get('LAB_LAPS','2'))
    if move:
        flags.append('-Dvescryl.motion=true')
    large=os.environ.get('LAB_AZURE')=='1'
    if large:
        import azure
        compat=os.environ.get('LAB_COMPAT')=='1'
        azure.stage(here,compat)
        if compat and not v13:flags.append('-Dvescryl.compat=true')
        (here/'home').mkdir()
        flags+=['-Duser.home='+str(here/'home'),'-Dvescryl.azure=true']
    if platform:
        platform.stage_client(here,arm)
        flags.append('-Dvescryl.v13=true')
    if os.environ.get('LAB_CLIMATE')=='1':flags+=['-Dvescryl.climate=true']
    cmd = ['java','--enable-native-access=ALL-UNNAMED','-Xms2G','-Xmx8G' if large else '-Xmx4G',*flags,'-cp',cp,
           'net.fabricmc.loader.impl.launch.knot.KnotClient','--username','LabTest','--version','26.3',
           '--assetIndex','26.3-34','--assetsDir',LOOM/'assets','--quickPlayMultiplayer','127.0.0.1:25678',
           '--width','1920','--height','1080','--accessToken','0']
    if platform and not platform.fabric:
        import multiloader
        cmd=multiloader.client(platform.version,here,flags,cmd[cmd.index('--username'):])
    env = dict(os.environ,SDL_VIDEO_DRIVER='x11',SDL_VIDEO_X11_NET_WM_BYPASS_COMPOSITOR='0',
               __GL_SYNC_TO_VBLANK='0',ALSOFT_DRIVERS='null')
    env.pop('WAYLAND_DISPLAY',None)
    print('starting',name,flush=True)
    command('time set noon\nweather clear')
    with ((server_dir or WORK/'server')/'stdout.log').open() as server, (here/'stdout.log').open('w') as log:
        server.seek(0,2)
        p = subprocess.Popen(cmd,stdout=log,stderr=subprocess.STDOUT,env=env,cwd=here)
        try:
            deadline = time.monotonic()+(210 if large else 150)
            walk=None
            moved=restored=False
            while p.poll() is None:
                if platform and not platform.fabric and any((here/'crash-reports').glob('*-client.txt')):
                    raise RuntimeError(f'FML client crashed, see {log.name}')
                if 'LabTest joined the game' in server.read():
                    command('tp LabTest 96.0 122 32.0 0 27' if flight else 'tp LabTest 96.0 105 32.0 0 27')
                if move:
                    if walk is None and 'LAB warmup' in (here/'stdout.log').read_text():
                        walk=time.monotonic()
                    if walk and not moved and time.monotonic()-walk>2:
                        command('tp LabTest 109.0 105 32.0 -32 27')
                        moved=True
                    if walk and not restored and time.monotonic()-walk>4:
                        command('tp LabTest 96.0 105 32.0 0 27')
                        restored=True
                if time.monotonic()>deadline:
                    raise RuntimeError(f'timed out, see {log.name}')
                time.sleep(.2)
        finally:
            if p.poll() is None:
                p.terminate()
                p.wait(timeout=15)
    lines = (here/'stdout.log').read_text().splitlines()
    report = [l.split('LAB ',1)[1] for l in lines if 'LAB ' in l]
    print(*report,sep='\n',flush=True)
    if p.returncode or 'finished' not in report:
        print(*lines[-20:],sep='\n')
        raise RuntimeError(f'client failed, see {here}/stdout.log')

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('arms',nargs='+',choices=['compare','series','base','rust','sodium','v2','v3','v4','v5','v7','v8','v9','v10','v11','v12',*FX_ARMS,*IRIS_ARMS,*PACK_ARMS])
    parser.add_argument('--eula',type=Path,required=True,help='Existing accepted server eula.txt')
    parser.add_argument('--prefix',default='trial')
    extra=parser.add_mutually_exclusive_group()
    extra.add_argument('--check',action='store_true')
    extra.add_argument('--profile',action='store_true')
    args=parser.parse_args()
    if not re.fullmatch(r'[a-zA-Z0-9_-]+',args.prefix):
        parser.error('invalid run prefix')
    arms = SERIES if args.arms==['series'] else args.arms
    if args.arms==['compare'] and not args.check:
        arms=COMPARE
        args.profile=True
        os.environ['LAB_EDITS']='1'
    if 'compare' in arms or 'series' in arms or (args.check and args.arms==['series']):
        parser.error('run series on its own without --check')
    if any(arm.startswith('v5') or arm in PACK_ARMS for arm in arms) and os.environ.get('LAB_FLIGHT')!='1':
        parser.error('flight clients require LAB_FLIGHT=1')
    if os.environ.get('LAB_CONTENT_PROBE')=='1' and arms!=['v12']:
        parser.error('content diagnostics require a dedicated v12 client')
    if 'v12' in arms and any(os.environ.get(k)!='1' for k in ('LAB_AZURE','LAB_COMPAT','LAB_CLIMATE')):
        parser.error('v12 requires LAB_AZURE, LAB_COMPAT and LAB_CLIMATE')
    jobs = [(arm,f'{args.prefix}-{i}-{arm}') for i,arm in enumerate(arms,int(os.environ.get('LAB_START','1')))]
    if any((WORK/name).exists() for arm,name in jobs):
        parser.error('this output exists, choose another --prefix')
    if set(arms)&{'v7','v8','v9','v10','v11','v12'}:
        if os.environ.get('LAB_FLIGHT')!='1':
            parser.error('v7 requires flight')
        import high_pack
        if 'v7' in arms: high_pack.prepare()
        if 'v8' in arms or 'v9' in arms or 'v10' in arms or 'v11' in arms or 'v12' in arms: high_pack.prepare(True,os.environ.get('LAB_UNBOUND')=='1')
        subprocess.run(['cargo','build','--offline','--release','--locked'],cwd=ROOT/'shader',check=True)
    cp=build()
    with open_world(WORK/'server',LOOM/'26.3/minecraft-server.jar',args.eula) as send:
        for arm,name in jobs:
            launch(cp,arm,name,send,args.check,args.profile)
