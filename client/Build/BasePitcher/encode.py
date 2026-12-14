"""Encode the current GPU capture only, rejecting missing frames or angles."""
from pathlib import Path
import re,sys,subprocess as sp
def collect(root,stamp):
    shots={a:{} for a in ['side','front','back','top']}
    for p in Path(root).glob('pitchstrip_*.png'):
        m=re.fullmatch(r'pitchstrip_(side|front|back|top)_(\d+)_([mp])(\d+)ms.png',p.name)
        if not m or p.stat().st_mtime_ns<stamp:continue
        a,n,sign,ms=m.groups()
        t=int(ms)*(-1 if sign=='m' else 1)
        if t in shots[a] or not p.stat().st_size:raise RuntimeError(str(p))
        shots[a][t]=p
    times=sorted(shots['side'])
    if not times or times[0] not in [-2300,-1400] or times[-1]<590 or times!=list(range(times[0],times[-1]+1,10)):
        raise RuntimeError('Incomplete delivery time range')
    if any(sorted(s)!=times for s in shots.values()): raise RuntimeError('Missing angle')
    return shots,times
if __name__=='__main__':
    marker,folder,out=sys.argv[1:]
    shots,times=collect(folder,Path(marker).stat().st_mtime_ns)
    with sp.Popen(['ffmpeg','-loglevel','error','-nostdin','-n','-f','image2pipe','-framerate','30','-vcodec','png','-i','-','-c:v','libx264','-pix_fmt','yuv420p','-crf','16','-movflags','+faststart',out],stdin=sp.PIPE) as enc:
        for angle in ['side','front','back','top']:
            for t in times:enc.stdin.write(shots[angle][t].read_bytes())
        enc.stdin.close()
        if enc.wait():raise SystemExit('Encoding failed')
    print(out)
