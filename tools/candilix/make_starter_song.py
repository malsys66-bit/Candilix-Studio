import numpy as np, soundfile as sf, sys, time, pathlib
from scipy.signal import butter, lfilter
sys.path.insert(0,'/tmp'); from rpc import R
D=pathlib.Path('demo'); SR=44100; rng=np.random.default_rng(7)
def bp(x,lo,hi,o=2): b,a=butter(o,[lo/(SR/2),hi/(SR/2)],'band'); return lfilter(b,a,x)
def hp(x,f,o=2): b,a=butter(o,f/(SR/2),'high'); return lfilter(b,a,x)
t=lambda s: np.arange(int(SR*s))/SR
def save(n,x,g=.89): x=x/np.abs(x).max()*g; x[-200:]*=np.linspace(1,0,200); sf.write(D/n,x,SR,subtype='PCM_24'); return str(D/n)
T=t(.42); f=47+150*np.exp(-T*38)+500*np.exp(-T*220); kick=np.tanh(1.7*np.sin(2*np.pi*np.cumsum(f)/SR)*np.exp(-T*7.5))+.12*hp(rng.standard_normal(len(T)),3000)*np.exp(-T*350)
T=t(.32); n=rng.standard_normal(len(T)); e=sum(np.where(T>=d,np.exp(-(T-d)*(260 if i<3 else 19)),0)*(.8 if i<3 else 1) for i,d in enumerate((0,.011,.022,.031))); clap=bp(n,900,5200)*e
T=t(.06); hat=hp(rng.standard_normal(len(T)),8000,4)*np.exp(-T*85)
T=t(.3); ohat=hp(rng.standard_normal(len(T)),7000,4)*np.exp(-T*13)
T=t(.09); shk=bp(rng.standard_normal(len(T)),4500,11000)*np.sin(np.pi*np.minimum(T/.05,1))**2*np.exp(-T*18)
T=t(.12); rim=(np.sin(2*np.pi*820*T)+.6*np.sin(2*np.pi*1730*T))*np.exp(-T*70)
F={k:save(k+'.wav',v) for k,v in dict(Kick=kick,Clap=clap,Hat=hat,**{'Open hat':ohat},Shaker=shk,Rim=rim).items()}
r=R(); st=r('state'); ppq=st['ppq']; S=ppq//4; BAR=ppq*4
r.do(op='set_tempo',bpm=124); r.do(op='set_swing',swing=.22); r.do(op='set_info',title='Candilix House Starter',author='DJ Candilix',genre='House')
mix=[m for m in st['mixer'] if m['number']>0]; ch={}
def track(i,name,vol,col): r.do(op='set_track',track=mix[i]['id'],name=name,volume=vol,color=col); return mix[i]['id']
TR={'Kick':track(0,'Kick',.66,'#ff8c24'),'Drums':track(1,'Drums',.84,'#c4640f'),'Bass':track(2,'Bass',.62,'#6fb1d8'),'Keys':track(3,'Keys',.80,'#b58cff'),'Lead':track(4,'Lead',.70,'#5fd0a0')}
for n,f in F.items():
    ch[n]=r.do(op='add_channel',name=n,sample=f,track=TR['Kick' if n=='Kick' else 'Drums'],color='#ff8c24')['channel']
for c in st['channels']: r.do(op='delete_channel',channel=c['id'])
def synth(name,preset,tr,col):
    c=r.do(op='add_channel',name=name,plugin='Studio Trio',track=TR[tr],color=col)['channel']; time.sleep(.3)
    P={p['name']:p for p in r('params',owner=c)['params']}
    for l in open('crates/os-session/factory-presets/Studio Trio/'+preset+'.ospreset'):
        if ' = ' in l and l[0]!='#':
            k,v=l.rsplit(' = ',1); v=float(v)
            if k in P: p=P[k]; r.do(op='set_param',owner=c,param=p['id'],value=min(1,max(0,v/(p['steps'] or 1))))
    ch[name]=c
synth('Bass',sys.argv[1],'Bass','#6fb1d8'); synth('Chords',sys.argv[2],'Keys','#b58cff'); synth('Lead',sys.argv[3],'Lead','#5fd0a0')
def pat(name,col,bars): p=r.do(op='add_pattern',name=name,color=col)['pattern']; r.do(op='set_pattern',pattern=p,length=bars*16) if 0 else None; return p
note=lambda c,s,l,k=60,v=100: dict(channel=ch[c],position=int(s*S),length=int(l*S),key=k,velocity=v)
drum=[];top=[];perc=[]
for b in range(4):
    o=b*16; drum+=[note('Kick',o+i,1,60,112) for i in (0,4,8,12)]; top+=[note('Clap',o+i,1,60,98) for i in (4,12)]+[note('Open hat',o+i,1,60,84) for i in (2,6,10,14)]
    perc+=[note('Shaker',o+i,1,60,(62,38,54,44)[i%4]) for i in range(16)]+[note('Hat',o+i,1,60,58) for i in (3,7,11,15)]+[note('Rim',o+i,1,60,66) for i in ((3,10) if b%2==0 else (3,6,11))]
drum.append(note('Kick',62,1,60,84))
# Am - F - C - G, with the top note held in common where it can be
CH=[(57,60,64,67),(57,60,65,69),(55,60,64,67),(55,59,62,67)]; RT=[45,41,48,43]
chords=[note('Chords',b*16+s,l,k,82) for b,c in enumerate(CH) for s,l in ((0,2.4),(3,1.6),(6,2.6),(11,1.6),(14,1.4)) for k in c]
bass=[note('Bass',b*16+s,l,q+d-12,104) for b,q in enumerate(RT) for s,l,d in ((0,1.6,0),(2,1.4,0),(5,1,12),(6,1.6,0),(8,1.4,0),(10,1.6,12),(13,1,7),(14,1.4,0))]
lead=[note('Lead',s,l,k,v) for s,l,k,v in ((0,3,76,92),(4,2,74,84),(6,3,72,88),(11,4,69,84),(16,3,72,92),(20,2,74,84),(22,6,76,90),(32,3,79,94),(36,2,76,84),(38,3,74,88),(43,4,72,84),(48,4,74,92),(54,2,71,84),(56,6,74,90))]
P={}
for n,col,notes in (('Kick','#ff8c24',drum),('Claps and hats','#c4640f',top),('Percussion','#8f6a4a',perc),('Bass line','#6fb1d8',bass),('Chords','#b58cff',chords),('Melody','#5fd0a0',lead)):
    P[n]=r.do(op='add_pattern',name=n,color=col)['pattern']; r.do(op='add_notes',pattern=P[n],notes=notes)
plan={'Kick':[0,1,2,3,5,6,7],'Claps and hats':[1,2,3,5,6,7],'Percussion':[0,1,2,3,4,5,6,7],'Bass line':[1,2,3,5,6],'Chords':[2,3,4,5,6,7],'Melody':[3,4,5,6]}
for i,(n,bars) in enumerate(plan.items(),1):
    r.do(op='set_playlist_track',track=i,name=n)
    for b in bars: r.do(op='add_clip',track=i,position=b*4*BAR,length=4*BAR,pattern=P[n])
for i,n in ((0,'Intro'),(1,'Groove'),(4,'Break'),(5,'Drop'),(7,'Out')): r.do(op='add_marker',marker=dict(position=i*4*BAR,name=n))
sl=lambda tr,pl: r.do(op='add_effect',track=TR[tr],plugin=pl)['slot']
rv=sl('Keys','Studio Reverb'); sl('Lead','Studio Delay'); sl('Lead','Studio Reverb'); sl('Bass','Studio Soft Clipper')
r.do(op='add_effect',track=[m for m in st['mixer'] if m['number']==0][0]['id'],plugin='Studio Limiter')
for n in F: r.do(op='set_channel',channel=ch[n],sample_path=n+'.wav')
print(r('save',path=sys.argv[4] if len(sys.argv)>4 else str(D/'Candilix House Starter.candilix')))
