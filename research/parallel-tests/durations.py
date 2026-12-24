import re,sys,collections
prev=None;d=[]
for l in open(sys.argv[1]):
    m=re.match(r'([0-9.]+) (.*)',l)
    if not m: continue
    t=float(m[1]);x=m[2]
    n=re.match(r'test (\S+) \.\.\. ',x)
    if n: d.append((t-prev if prev else 0,n[1]))
    prev=t
tot=sum(x for x,_ in d);print("tests",len(d),"total %.1f"%tot)
g=collections.defaultdict(lambda:[0,0])
for x,n in d:
    k=n.split('/')[0];g[k][0]+=1;g[k][1]+=x
for k,v in sorted(g.items(),key=lambda i:-i[1][1])[:12]: print("%-14s %5d %8.1f"%(k,*v))
s=sorted((x for x,_ in d),reverse=True)
for c in (1,.1,.01,.001): print(">=%s s: %d tests, %.1f s"%(c,sum(x>=c for x in s),sum(x for x in s if x>=c)))
for x,n in sorted(d,reverse=True)[:12]: print("%.2f %s"%(x,n))
