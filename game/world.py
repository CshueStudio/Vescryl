# SPDX-License-Identifier: MPL-2.0
"""Local-only, whitelisted world for the renderer benchmark."""
from contextlib import contextmanager
from pathlib import Path
import json
import shutil
import subprocess
import time

PROPERTIES = """server-ip=127.0.0.1
server-port=25678
max-players=1
online-mode=false
enforce-secure-profile=false
white-list=true
gamemode=spectator
difficulty=peaceful
allow-flight=true
spawn-protection=0
view-distance=12
simulation-distance=5
level-name=bench
level-seed=777
motd=Vescryl render test
"""
LAB_PLAYER = {"name":"LabTest","uuid":"0033f2ca-bfa1-384f-ad28-63e117283f4d"}

@contextmanager
def open_world(server_dir: Path, jar: Path, eula: Path, *, command=None):
    if not any(s.strip()=='eula=true' for s in eula.read_text().splitlines()):
        raise ValueError('An already accepted local server eula.txt is required')
    if not jar.is_file():
        raise FileNotFoundError(jar)
    server_dir.mkdir(parents=True,exist_ok=True)
    shutil.copyfile(eula,server_dir/'eula.txt')
    (server_dir/'server.properties').write_text(PROPERTIES)
    (server_dir/'whitelist.json').write_text(json.dumps([LAB_PLAYER]))
    log = server_dir/'stdout.log'
    args=command or ['java','-Xms512M','-Xmx2400M','-XX:ActiveProcessorCount=4','-jar',jar,'nogui']
    with log.open('w') as out:
        server = subprocess.Popen(args,cwd=server_dir,stdin=subprocess.PIPE,
                                  stdout=out,stderr=subprocess.STDOUT,text=True)
        def send(line):
            print(line,file=server.stdin,flush=True)
        try:
            limit = time.monotonic()+90
            while 'Done (' not in log.read_text():
                if server.poll() is not None or time.monotonic()>limit:
                    raise RuntimeError(f'Server failed to start. See {log}')
                time.sleep(.2)
            send('time set noon\nweather clear\ntick freeze')
            yield send
        finally:
            if server.poll() is None:
                send('stop')
                try:
                    server.wait(timeout=60)
                except subprocess.TimeoutExpired:
                    server.terminate()
                    server.wait(timeout=20)
            server.stdin.close()
