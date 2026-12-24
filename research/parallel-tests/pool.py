"""N worker processes take tests one at a time; output per test is kept apart; optional machine-wide slots."""
import os,sys,threading,subprocess,time,tempfile,fcntl,json
binary,jobs,out=sys.argv[1],int(sys.argv[2]),sys.argv[3]
opts=dict(a.split('=',1) for a in sys.argv[4:])
slots=int(opts.get('slots',0)); slotdir=opts.get('slotdir',''); alone=[a for a in opts.get('alone','').split(',') if a]
per_test=opts.get('per_test')=='1'; only=opts.get('only')
names=[l.split(' ',1)[1].strip() for l in subprocess.run([binary],env={**os.environ,'PROTO_MODE':'list'},capture_output=True,text=True).stdout.splitlines()]
order=[i for i,n in enumerate(names) if not only or only in n]
is_alone=lambda i:any(a in names[i] for a in alone)
shared=[i for i in order if not is_alone(i)]; single=[i for i in order if is_alone(i)]
lock=threading.Lock(); res={}; began=time.time(); wait_total=[0.0]
class Worker:
    def __init__(s): s.p=None
    def start(s):
        r1,w1=os.pipe(); r2,w2=os.pipe()
        s.f=tempfile.TemporaryFile(); s.off=0
        s.p=subprocess.Popen([binary],env={**os.environ,'PROTO_MODE':'worker','PROTO_IN':str(r1),'PROTO_OUT':str(w2)},pass_fds=(r1,w2),stdout=s.f,stderr=s.f,stdin=subprocess.DEVNULL)
        os.close(r1); os.close(w2); s.w=os.fdopen(w1,'w'); s.r=os.fdopen(r2)
    def run(s,i):
        if s.p is None: s.start()
        a=time.time()-began; s.w.write(f"{i}\n"); s.w.flush(); rec=s.r.readline()
        if not rec: rec=f"CRASH {s.p.wait()}"; s.p=None
        size=os.fstat(s.f.fileno()).st_size; s.f.seek(s.off); text=s.f.read(size-s.off).decode(errors='replace'); s.off=size
        if per_test: s.stop()
        return names[i],rec.strip(),a,time.time()-began,text
    def stop(s):
        if s.p: s.w.close(); s.p.wait(); s.p=None
def take_slot():
    t=time.time(); 
    while True:
        for k in range(slots):
            fd=os.open(f"{slotdir}/{k}",os.O_RDWR|os.O_CREAT)
            try: fcntl.flock(fd,fcntl.LOCK_EX|fcntl.LOCK_NB); wait_total[0]+=time.time()-t; return fd
            except BlockingIOError: os.close(fd)
        if not queue: return None
        time.sleep(0.02)
queue=list(shared)
if 'shuffle' in opts:
    import random; random.Random(int(opts['shuffle'])).shuffle(queue)
shown=[0]
def render():
    while shown[0]<len(order) and order[shown[0]] in res:
        n,rec,_,_,text=res[order[shown[0]]]; shown[0]+=1
        print(f"test {n} ... "+(text+('' if text.endswith('\n') else '\n') if text else '')+('ok' if rec=='ok' else 'FAIL'))
        if rec!='ok':
            import re
            p=[x.encode().decode('unicode_escape') for x in re.findall(r'"((?:[^"\\]|\\.)*)"',rec)]
            print(f"FAIL {n} ({p[0]})")
            rows=[p[1]]+([f"left:  {p[2]}",f"right: {p[3]}"]+p[4:] if rec.startswith('fail-equal') else p[2:])
            for r in rows: print("    "+r)
def loop(k):
    w=Worker()
    while queue:
        fd=take_slot() if slots and k else None
        with lock: i=queue.pop(0) if queue else None
        if i is not None: r=w.run(i); res[i]=r
        if 'render' in opts:
            with lock: render()
        if fd is not None: os.close(fd)
        if i is None: break
    w.stop()
ts=[threading.Thread(target=loop,args=(k,)) for k in range(jobs)]
load=[]; stop=threading.Event()
def sample():
    def stat():
        v=list(map(int,open('/proc/stat').readline().split()[1:8])); return sum(v),v[3]+v[4]
    a=stat()
    while not stop.wait(1):
        b=stat(); load.append((float(open('/proc/loadavg').read().split()[0]),int(open('/proc/loadavg').read().split()[3].split('/')[0]),100*(1-(b[1]-a[1])/max(1,b[0]-a[0])))); a=b
sm=threading.Thread(target=sample); sm.start()
u0=os.times(); [t.start() for t in ts]; [t.join() for t in ts]
w=Worker(); [res.__setitem__(i,w.run(i)) for i in single]; w.stop()
wall=time.time()-began; stop.set(); sm.join(); u1=os.times()
bad=[res[i] for i in order if res[i][1]!='ok']
avg=lambda k:sum(l[k] for l in load)/max(1,len(load))
json.dump([res[i] for i in order],open(out,'w'))
print(f"{os.path.basename(binary)} jobs={jobs} {opts} wall={wall:.1f}s cpu={u1.children_user-u0.children_user+u1.children_system-u0.children_system:.0f}s tests={len(order)} failed={len(bad)} | load1 {avg(0):.1f} (max {max([l[0] for l in load],default=0):.1f}) running {avg(1):.0f} busy {avg(2):.0f}% slotwait={wait_total[0]:.0f}")
for b in bad[:int(opts.get('show',12))]: print("  ",b[0],b[1][:230])
