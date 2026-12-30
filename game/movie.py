# SPDX-License-Identifier: MPL-2.0
"""Synchronize real completed frames by interpolated camera position, with capture FPS.
No interpolation, frame generation or simulated frames. Rendered only after both clients exit.
"""
import argparse,bisect,csv,gzip,itertools,math,os,statistics,subprocess
from pathlib import Path
from analyze import frames,GAME,WORK,write
from flight_report import run
FPS=60
SECONDS=48
SIZE=1920*1080*4
INTERVAL=12
LABELS=['Rust V8','Sodium + Iris']
COLORS=['72EAC1','FFBC8E']  # ASS BGR

class Capture:
    def __init__(self,folder):
        row,times,_,log=run(folder,[])
        assert row['missing']==0 and row['ticks']==960
        assert 'LAB captured=' in (folder/'stdout.log').read_text()
        self.path=folder/'movie.rgba'
        with (folder/'movie.csv').open() as f:
            data=list(csv.DictReader(f))
        assert len(data)*SIZE==self.path.stat().st_size
        total=list(itertools.accumulate(times,initial=0))
        self.times=times
        self.rows=[]
        self.phase=[]
        for idx,r in enumerate(data):
            n=int(r['n'])
            t=int(r['elapsed_ns'])
            assert t==total[n] and idx==int(r['index'])
            pos=tuple(float(r[c]) for c in 'xyz')
            x,_,z=pos
            assert abs(math.hypot(x-192,z-32)-96)<0.05
            a=math.atan2(z-32,192-x)/math.tau
            a+=round(t/24e9-a)
            left=max(0,bisect.bisect_left(total,t-10**9,0,n+1)-1)
            rate=(n-left)*1e9/(t-total[left])
            self.phase.append(a)
            self.rows.append((idx,n,t,pos,rate))
        assert self.phase[-1]>1.98 and abs(self.phase[0])<.02
        assert all(a<=b+0.0001 for a,b in itertools.pairwise(self.phase))
        print(folder.name,len(data),'captures from',len(times),'frames',row['avg'],'FPS')
    def closest(self,index):
        phase=index/(FPS*24)
        hi=min(len(self.phase)-1,bisect.bisect_left(self.phase,phase))
        lo=max(0,hi-1)
        return self.rows[min((lo,hi),key=lambda j:abs(self.phase[j]-phase))]

def synchronize(a,b):
    # Start with the frames nearest the nominal playhead. Refine either side
    # against its peer. A shared hold keeps the views together during a stall.
    pairs=[]
    for i in range(SECONDS*FPS):
        left,right=a.closest(i),b.closest(i)
        def at(cap,row):return cap.phase[row[0]]*FPS*24
        options=[(left,right),(left,b.closest(at(a,left))),(a.closest(at(b,right)),right)]
        def cost(pair):
            x,y=at(a,pair[0]),at(b,pair[1])
            return abs(x-y)+0.2*(abs(x-i)+abs(y-i))
        if pairs:
            options=[p for p in options if all(x[0]>=y[0] for x,y in zip(p,pairs[-1]))]
        pairs.append(min(options,key=cost) if options else pairs[-1])
    return pairs

def timecode(frame):
    cs=round(frame*100/FPS)
    return f'0:00:{cs//100:02d}.{cs%100:02d}'

def captions(path,pairs,wide):
    width,height=(3840,1200) if wide else (1920,1080)
    events=[f"""[Script Info]
ScriptType: v4.00+
PlayResX: {width}
PlayResY: {height}
WrapStyle: 2
ScaledBorderAndShadow: yes
YCbCr Matrix: TV.709

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: UI,DejaVu Sans,44,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,0,0,4,0,0,0,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text"""]
    def emit(x,y,text,size,col='FFFFFF',align=4,start=0,end=len(pairs)):
        tags=rf'{{\an{align}\pos({x},{y})\fs{size}\1c&H{col}&}}'
        events.append(f'Dialogue: 0,{timecode(start)},{timecode(end)},UI,,0,0,0,,{tags}{text}')
    for i,(label,color) in enumerate(zip(LABELS,COLORS)):
        offset=i*width//2
        emit(offset+(64 if wide else 32),60 if wide else 43,label,66 if wide else 47,color)
        if wide:
            emit(offset+830,60,'Complementary   /   HIGH',41,'CDC1AD',5)
        for frame in range(0,len(pairs),INTERVAL):
            end=min(frame+INTERVAL,len(pairs))
            # The first readback has no history. Show the first 0.2 s window there.
            rate=pairs[frame if frame else end-1][i][4]
            emit(offset+width//2-(64 if wide else 32),60 if wide else 43,f'{rate:.0f} FPS',
                 80 if wide else 54,'FFFFFF',6,frame,end)
            if wide:
                emit(offset+1430,60,f'LAP {frame//1440+1}   /   {frame//60:02d} s',38,'CDC1AD',6,frame,end)
    path.write_text('\n'.join(events)+'\n')

def save_trace(pairs,captures,out):
    with gzip.open(out/'video-frames.csv.gz','wt') as f:
        w=csv.writer(f,lineterminator='\n')
        w.writerow(['arm','frame','ns'])
        for cap,name in zip(captures,['v8','iris']):
            w.writerows((name,n,t) for n,t in enumerate(cap.times,1))
    distances=[]
    with gzip.open(out/'video-sync.csv.gz','wt') as f:
        w=csv.writer(f,lineterminator='\n')
        w.writerow(['output_frame','delta_m']+[a+'_'+k for a in ('v8','iris') for k in ('capture','frame','ns','x','y','z','rolling_fps')])
        for idx,pair in enumerate(pairs):
            dist=math.dist(pair[0][3],pair[1][3])
            distances.append(dist)
            w.writerow([idx,round(dist,5)]+[v for j,n,t,pos,rate in pair for v in [j,n,t,*pos,round(rate,3)]])
    stats=dict(frames=len(pairs),seconds=len(pairs)/FPS,mean_delta_m=round(statistics.mean(distances),4),
               median_delta_m=round(statistics.median(distances),4),p95_delta_m=round(sorted(distances)[int(.95*len(pairs))],4),
               worst_delta_m=round(max(distances),4))
    for i,arm in enumerate(['v8','iris']):
        stats[arm+'_unique']=len(set(p[i][0] for p in pairs))
        stats[arm+'_fps']=round(len(captures[i].times)*1e9/sum(captures[i].times),3)
    print(stats)
    write(out/'video.csv',[stats])

def stream_frame(outfd,infd,index):
    offset=index*SIZE
    end=offset+SIZE
    while offset<end:
        try:
            n=os.sendfile(outfd,infd,offset,end-offset)
        except OSError as exc:
            if exc.errno not in [22,38,95]:raise
            n=os.write(outfd,os.pread(infd,end-offset,offset))
        if not n:raise EOFError('missing captured frame')
        offset+=n

def encode(pairs,files,dest,software=False,base='flight-v8'):
    work=WORK/'v8lab'
    work.mkdir(exist_ok=True)
    captions(work/'wide.ass',pairs,True)
    captions(work/'split.ass',pairs,False)
    graph=(
      '[0:v]scale=iw:ih:out_color_matrix=bt709:out_range=tv,format=yuv420p,split=2[a][b];'
      '[a]crop=1920:1080:0:0,vflip,split=2[al][as];'
      '[b]crop=1920:1080:0:1080,vflip,split=2[bl][bs];'
      '[al][bl]hstack,pad=3840:1200:0:120:color=0x101927,'
      'drawbox=0:116:1920:4:0x72EAC1:t=fill,drawbox=1920:116:1920:4:0x8EBCFF:t=fill,'
      'subtitles=wide.ass[wide];'
      '[as]crop=960:1080:0:0[ac];[bs]crop=960:1080:960:0[bc];'
      '[ac][bc]hstack,drawbox=959:0:2:ih:white@0.85:t=fill,'
      'drawbox=0:0:iw:86:0x101927@0.90:t=fill,subtitles=split.ass[split]')
    cmd=['ffmpeg','-y','-hide_banner','-loglevel','warning','-stats','-filter_complex_threads','4',
         '-f','rawvideo','-pixel_format','rgba','-video_size','1920x2160','-framerate',str(FPS),'-i','pipe:0',
         '-filter_complex',graph]
    for name,bps,limit in [('wide','42M','65M'),('split','22M','35M')]:
        enc=['-c:v','libx264','-threads','5','-preset','veryfast','-crf','16'] if software else [
            '-c:v','h264_nvenc','-preset','p4','-rc','vbr','-cq','16','-b:v',bps,'-maxrate',limit,'-bufsize','95M']
        cmd+=['-map',f'[{name}]','-an',*enc,'-pix_fmt','yuv420p','-color_primaries','bt709',
              '-color_trc','bt709','-colorspace','bt709','-movflags','+faststart',str(dest/(base+'-'+name+'.mp4'))]
    with subprocess.Popen(cmd,stdin=subprocess.PIPE,cwd=work,bufsize=0) as proc:
        for pair in pairs:
            for src,row in zip(files,pair):
                stream_frame(proc.stdin.fileno(),src.fileno(),row[0])
        proc.stdin.close()
        if proc.wait():raise RuntimeError('video encoder failed')

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('prefix')
    parser.add_argument('--out',type=Path,default=GAME/'results-v8')
    parser.add_argument('--dest',type=Path,default=Path(os.environ.get('ORCA_CHAT_SCRATCH_DIR',WORK)))
    parser.add_argument('--software',action='store_true')
    parser.add_argument('--preview',action='store_true')
    args=parser.parse_args()
    folders=[WORK/(args.prefix+'-1-v8'),WORK/(args.prefix+'-2-iris')]
    if args.preview:
        with (folders[0]/'probe.rgba').open('rb') as a,(folders[1]/'probe.rgba').open('rb') as b:
            encode([[(0,0,0,None,0)]*2]*24,[a,b],WORK/'v8lab',args.software,'check')
    else:
        args.out.mkdir(exist_ok=True)
        args.dest.mkdir(exist_ok=True)
        captures=[Capture(d) for d in folders]
        pairs=synchronize(*captures)
        save_trace(pairs,captures,args.out)
        with captures[0].path.open('rb') as a,captures[1].path.open('rb') as b:
            encode(pairs,[a,b],args.dest.resolve(),args.software)
