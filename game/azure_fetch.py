# SPDX-License-Identifier: MPL-2.0
from pathlib import Path
import hashlib,json,zipfile,urllib.request,concurrent.futures,time
from urllib.parse import urlsplit
import azure
root=azure.ROOT
def get(item):
 path=root/'azure'/item['path']
 assert path.resolve().is_relative_to((root/'azure').resolve())
 url=item['downloads'][0]
 assert urlsplit(url).hostname=='cdn.modrinth.com' and url.startswith('https://')
 path.parent.mkdir(parents=True,exist_ok=True)
 for i in range(4):
  try:
   if path.exists() and hashlib.sha512(path.read_bytes()).hexdigest()==item['hashes']['sha512']:return
   data=urllib.request.urlopen(urllib.request.Request(url,headers={'User-Agent':'Vescryl/1.0'}),timeout=40).read()
   assert len(data)==item['fileSize'] and hashlib.sha512(data).hexdigest()==item['hashes']['sha512']
   path.write_bytes(data)
   return
  except Exception as e:
   if i==3:print(item['path'],e,flush=True);raise
   time.sleep(1+i)
def prepare(compat=False):
    updates=azure.UPDATES+(azure.COMPAT_UPDATES if compat else [])
    root.mkdir(parents=True,exist_ok=True)
    if not azure.PACK.exists():
        request=urllib.request.Request(azure.URL,headers={'User-Agent':'Vescryl/1.0'})
        data=urllib.request.urlopen(request,timeout=60).read()
        assert hashlib.sha512(data).hexdigest()==azure.SHA
        azure.PACK.write_bytes(data)
    with azure.archive() as z:
        index=json.loads(z.read('modrinth.index.json'))
    assert index['dependencies']=={'minecraft':'26.3','fabric-loader':'0.20.1'}
    files=[x for x in index['files'] if x['path'].startswith(('mods/','resourcepacks/'))]
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        list(pool.map(get,files+updates))
    print(len(files),'pack files and',len(updates),'compatible versions verified')

if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser()
    parser.add_argument('--compat',action='store_true')
    prepare(parser.parse_args().compat)
