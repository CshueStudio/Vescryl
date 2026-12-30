# SPDX-License-Identifier: MPL-2.0
"""Pin and stage the common Azure Visuals client pack without changing a user profile."""
import hashlib,json,re,shutil,zipfile,os
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]/'build/mc/v11lab'
PACK=ROOT/'azure-visuals.mrpack'
URL='https://cdn.modrinth.com/data/2BNb3wUw/versions/YJBilDPI/Azure%20Visuals%20v1.6%20MC%2026.3%201.6.mrpack'
SHA='356a4b35b46160e59ff268ac5eb5d15ec2f851422562307eabda36c4411642080e67a06f14798bbedcfe0f05c46df91afcfb77a49dbaf2b5671eeb2e408ceae7'
UPDATES=[{"path": "updates/moreculling-fabric-26.3-1.9.2.jar", "fileSize": 297119, "downloads": ["https://cdn.modrinth.com/data/51shyZVL/versions/loquqFkT/moreculling-fabric-26.3-1.9.2.jar"], "hashes": {"sha512": "af1671ac30eee64bed3ef5eb874e71944ad6c41a084119d8416954bfedd969cfc2a10ae5760054e2f99ff3ad0fd57751f5248b046a20c3d71e49c7edcc03ca8a", "sha1": "4acecf7b1414950c6eb853a8ff2820a7eb2b0069"}},{"path": "updates/fusion-1.3.20-fabric-mc26.3.jar", "fileSize": 959864, "downloads": ["https://cdn.modrinth.com/data/p19vrgc2/versions/YmCCsGx0/fusion-1.3.20-fabric-mc26.3.jar"], "hashes": {"sha1": "ef2775d30789a1a53b69d7ac2830b92215a12ed6", "sha512": "4bc1ab73ebaaa251bed129b4544e0e37d52bf3f2afb4d7e2c7d83d6d1c2bffa0d107a2a8cc7509802613adba7ac496068a38869a8bbdf23150dfb83020af220a"}}]
COMPAT_UPDATES=[
    {
        "path": "updates/better-clouds-1.15.2+26.3-fabric.jar",
        "downloads": [
            "https://cdn.modrinth.com/data/5srFLIaK/versions/naDsko0N/better-clouds-1.15.2%2B26.3-fabric.jar"
        ],
        "fileSize": 1359170,
        "hashes": {
            "sha1": "191662c1040cf181d5bc0d7c43ba14713e39e1ab",
            "sha512": "27bbf2ca11eb23f5038981344740d63d8b3c1bcb46a71efce31e306827a110b5b4a8c534eb21ef7085f779e03d267257e983f0af546208d3ae82728d6d18afee"
        }
    },
    {
        "path": "updates/3.0.0+26.3+fabric.jar",
        "downloads": [
            "https://cdn.modrinth.com/data/TfSvU3a3/versions/fszSA6dU/3.0.0%2B26.3%2Bfabric.jar"
        ],
        "fileSize": 1223311,
        "hashes": {
            "sha1": "299045ff41717c41f6a7c98654a3ad0bc7f258a4",
            "sha512": "87696bbcf08d363574defad16de92f604e773f823afd2abae9424d6a2ea8adea2c4e049369f5cd4a66558193b08af57d98b22582f183c3d539cd1096650296e8"
        }
    },
    {
        "path": "updates/bathymetry-1.0.5+26.3+fabric.jar",
        "downloads": [
            "https://cdn.modrinth.com/data/jn3yCCDl/versions/b9ysPcf9/bathymetry-1.0.5%2B26.3%2Bfabric.jar"
        ],
        "fileSize": 43670,
        "hashes": {
            "sha1": "815192f6b55d396464e85dd84f5f3892a71d04b8",
            "sha512": "65ad0cfb2caabfa7694a0abea1484ece7cc49f64126fef81cf36b4cf3de9d5982750027cbf8ec7fad9a8a7ddbb40b099f6130ec10d1e6e020cc180bcfad2e88a"
        }
    }
]
RESTORED={"mossylib","inventory_interactions","inventory_particles","bathymetry","hdr_mod","betterclouds"}
EXCLUDE={
 'incompatible optional Iris accessor':'betterclouds',
 'startup announcements':'mossylib inventory_interactions inventory_particles bathymetry',
 'no compatible HDR GLX visual':'hdr_mod',
 'Loom Fabric API 0.170.0':'fabric-api',
 'renderer comparison':'sodium iris',
 'renderer add-on':'sodium-extra sodiumextrainformation iris-extension reeses-sodium-options voxy voxyworldgenv3 chunksfadein not-enough-fps sspb fastershadowmapper',
 'no automatic recording':'replaymod flashback flashbackextras pv-addon-replaymod pv-addon-flashback',
 'no account or tunnel tools':'e4mc ias authme',
 'unthrottled benchmark':'dynamic_fps nodynamicfps',
}
def modid(file):
    with zipfile.ZipFile(file) as z:
        return re.search(rb'"id"\s*:\s*"([^"]+)"',z.read('fabric.mod.json'))[1].decode()
def archive():
    assert hashlib.sha512(PACK.read_bytes()).hexdigest()==SHA
    return zipfile.ZipFile(PACK)
def selection(compat):
    skip={k:reason for reason,items in EXCLUDE.items() for k in items.split() if not (compat and k in RESTORED)}
    dest=ROOT/'azure'
    return skip,{modid(dest/x['path']):x for x in UPDATES+(COMPAT_UPDATES if compat else [])}

def compatibility_options(here):
    # These files belong only to an isolated, freshly staged benchmark instance.
    config=here/'config'
    config.mkdir(exist_ok=True)
    (config/'presencefootsteps').mkdir(exist_ok=True)
    frozen=config/'frozenlib/main.json5'
    if not frozen.exists():
        frozen.parent.mkdir(exist_ok=True)
        frozen.write_text(json.dumps({
            'saveItemCooldowns':False,'removeExperimentalWarning':False,
            'fileTransferServer':True,'fileTransferClient':True,
            'packDownloading':'pack_downloading.enabled','cape':'frozenlib:dummy',
            'dataFixer':{'disabledDataFixTypes':['world_gen_settings']}}))
    # The lab uses a standard SDR X11 visual. Do not request a 10-bit GLX window.
    (config/'hdr_mod.toml').write_text('enableHDR = false\n')
    # Fabric's development flag makes MossyLib open informational pages
    # even after they have been seen. Disable the development preview only.
    (config/'mossylib.json5').write_text(json.dumps({'dev':{'announcements_mode':'off'}}))

def stage(here,compat=False):
    z=archive()
    dest=ROOT/'azure'
    index=json.loads(z.read('modrinth.index.json'))
    skip,updates=selection(compat)
    installed={}
    for item in index['files']:
        name=item['path']
        if not name.startswith(('mods/','resourcepacks/')):continue
        f=dest/name
        assert f.resolve().is_relative_to(dest.resolve()) and f.is_file()
        assert hashlib.sha512(f.read_bytes()).hexdigest()==item['hashes']['sha512']
        if name.startswith('mods/'):
            id=modid(f)
            if id in skip:continue
            if id in updates:
                item=updates[id]
                f=dest/item['path']
                name='mods/'+f.name
                assert hashlib.sha512(f.read_bytes()).hexdigest()==item['hashes']['sha512']
            assert id not in installed,id
            installed[id]=item['hashes']['sha512']
        (here/name).parent.mkdir(exist_ok=True,parents=True)
        shutil.copyfile(f,here/name)
    for name in z.namelist():
        if not name.startswith('overrides/configureddefaults/config/') or name.endswith('/') or name.endswith('sodium-options.json'):continue
        p=here/name.removeprefix('overrides/configureddefaults/')
        assert p.resolve().is_relative_to(here.resolve())
        if p.exists():continue
        p.parent.mkdir(exist_ok=True,parents=True)
        p.write_bytes(z.read(name))
    with (here/'options.txt').open('a') as f:
        for line in z.read('overrides/configureddefaults/options.txt').decode().splitlines():
            if not line.startswith('resourcePacks:'):continue
            if compat and 'enderscape' not in installed:
                # Only exclude the optional model with the unavailable Enderscape
                # predicate. Leave the original archive and all other models intact.
                overlay=here/'resourcepacks/vescryl-compat'
                overlay.mkdir()
                (overlay/'pack.mcmeta').write_text(json.dumps({
                    'pack':{'description':'Azure 26.3 compatibility','min_format':75,'max_format':128},
                    'filter':{'block':[{'namespace':'enderscape','path':r'^items/magnia_attractor\.json$'}]}}))
                packs=json.loads(line.split(':',1)[1])+['file/vescryl-compat']
                line='resourcePacks:'+json.dumps(packs,separators=(',',':'))
            print(line,file=f)
    if compat:compatibility_options(here)
    (here/'pack-mods.json').write_text(json.dumps(installed,sort_keys=True,indent=1))
    print('AZURE',len(installed),flush=True)

def manifest(path,compat=False):
    from analyze import write
    skip,changes=selection(compat)
    dest=ROOT/'azure'
    rows=[]
    for item in json.loads(archive().read('modrinth.index.json'))['files']:
        if not item['path'].startswith('mods/'):continue
        key=modid(dest/item['path'])
        rows.append(dict(id=key,source=item['path'][5:],sha512=item['hashes']['sha512'],
                         status=skip.get(key,'updated' if key in changes else 'common'),
                         updated=Path(changes[key]['path']).name if key in changes else ''))
    assert len(rows)==207
    write(path,sorted(rows,key=lambda r:r['id']))
