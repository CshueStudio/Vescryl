# SPDX-License-Identifier: MPL-2.0
"""Optional 1 Hz process and GPU sampling for a nine-client series (requires psutil and nvidia-smi)."""
import argparse, csv, subprocess, sys, time
from pathlib import Path
import psutil

WORK = Path(__file__).resolve().parents[1]/'build/mc'
MARKERS = [('LAB finished','done'),('LAB flight_start','flight'),('LAB static frames=','rebuild'),
           ('LAB scene size=','static'),('LAB warmup','warmup')]

def cpu_seconds(directory):
    for proc in psutil.process_iter(['name']):
        if proc.info['name']!='java':
            continue
        try:
            if Path(proc.cwd())==directory:
                return sum(proc.cpu_times()[:2])
        except psutil.Error:
            continue
    return 0

def observe(prefix,runs):
    writer=csv.writer(sys.stdout,lineterminator='\n')
    writer.writerow(['time','instance','phase','total_cpu_pct','other_cpu_pct','gpu_pct','power_w'])
    psutil.cpu_percent()
    prev=time.monotonic()
    until=prev+max(900,165*runs)
    last=0
    while time.monotonic()<until:
        time.sleep(1)
        cpu=psutil.cpu_percent()
        logs=list(WORK.glob(prefix+'-*-*/stdout.log'))
        if not logs: continue
        log=max(logs,key=lambda file:file.stat().st_mtime)
        lines=log.read_text()
        phase=next((label for marker,label in MARKERS if marker in lines),'starting')
        if log.parent.name.startswith(prefix+f'-{runs}-') and phase=='done':
            break
        now=time.monotonic()
        own=cpu_seconds(log.parent)
        gpu=subprocess.run(['nvidia-smi','--query-gpu=utilization.gpu,power.draw',
                            '--format=csv,noheader,nounits'],capture_output=True,text=True,check=True)
        bg=round(cpu-(own-last)*100/((now-prev)*psutil.cpu_count()),2)
        if 0<=bg<=100 and last and own:
            writer.writerow([time.strftime('%H:%M:%S'),log.parent.name,phase,cpu,bg,
                             *gpu.stdout.strip().split(', ')])
            sys.stdout.flush()
        last,prev=own,now

if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('--prefix',default='render')
    ap.add_argument('--runs',type=int,default=9)
    args=ap.parse_args()
    observe(args.prefix,args.runs)
