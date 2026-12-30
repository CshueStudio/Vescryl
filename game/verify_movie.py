# SPDX-License-Identifier: MPL-2.0
"""Recompute the HUD rates and camera separation using exported timing traces."""
from pathlib import Path
import bisect,csv,gzip,itertools,json,math,statistics,subprocess,sys
from analyze import GAME,write
from movie import FPS,SECONDS

def verify(folder,dest):
    times={'v8':[],'iris':[]}
    with gzip.open(folder/'video-frames.csv.gz','rt') as f:
        for r in csv.DictReader(f):
            t=times[r['arm']]
            t.append(int(r['ns']))
            assert t[-1]>0 and int(r['frame'])==len(t)
    stamp={key:list(itertools.accumulate(value,initial=0)) for key,value in times.items()}
    delta=[]
    with gzip.open(folder/'video-sync.csv.gz','rt') as f:
        for index,row in enumerate(csv.DictReader(f)):
            assert index==int(row['output_frame'])
            points=[]
            for name in times:
                n=int(row[name+'_frame'])
                end=stamp[name][n]
                assert end==int(row[name+'_ns'])
                start=bisect.bisect_left(stamp[name],end-10**9)
                start=max(0,start-1)
                assert round(1e9*(n-start)/(end-stamp[name][start]),3)==float(row[name+'_rolling_fps'])
                points.append(tuple(float(row[name+'_'+axis]) for axis in 'xyz'))
            d=math.dist(*points)
            assert round(d,5)==float(row['delta_m'])
            delta.append(d)
    assert len(delta)==FPS*SECONDS
    with (folder/'video.csv').open() as f:summary=next(csv.DictReader(f))
    assert float(summary['median_delta_m'])==round(statistics.median(delta),4)
    assert float(summary['p95_delta_m'])==round(sorted(delta)[int(len(delta)*.95)],4)
    print('Checked',len(delta),'synchronized frames and',sum(map(len,times.values())),'game frames')
    if dest is None:return
    stats=[]
    for name,width,height in [('split',1920,1080),('wide',3840,1200)]:
        path=dest/f'flight-v8-{name}.mp4'
        streams=json.loads(subprocess.check_output(['ffprobe','-loglevel','error','-show_streams','-of','json',str(path)]))['streams']
        assert len(streams)==1
        video=streams[0]
        assert video['codec_name']=='h264' and video['pix_fmt']=='yuv420p'
        assert video['width']==width and video['height']==height and float(video['duration'])==SECONDS
        assert int(video['nb_frames'])==len(delta) and video['r_frame_rate']==f'{FPS}/1'
        stats.append(dict(file=path.name,bytes=path.stat().st_size,**{k:video[k] for k in ['codec_name','pix_fmt','width','height','nb_frames','r_frame_rate','duration']}))
        print(stats[-1])
    write(folder/'video-files.csv',stats)
if __name__=='__main__':
    verify(GAME/'results-v8', Path(sys.argv[1]) if len(sys.argv)>1 else None)
