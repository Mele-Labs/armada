import json,os,glob,time,collections
since=time.time()-3*86400
root=os.path.expanduser('~/.claude/projects')
W=dict(inp=1,cw=1.6,cr=0.1,out=5)
agg=collections.Counter(); ctx=collections.defaultdict(list); seen=set()
for f in glob.glob(root+'/**/*.jsonl',recursive=True):
    if os.path.getmtime(f)<since: continue
    sub='subagents' in f or len(f[len(root)+1:].split('/'))>2
    for line in open(f,errors='ignore'):
        if '"usage"' not in line: continue
        try: d=json.loads(line)
        except: continue
        ts=d.get('timestamp')
        if ts and time.mktime(time.strptime(ts[:19],'%Y-%m-%dT%H:%M:%S'))<since: continue
        m=d.get('message') or {}; u=m.get('usage')
        if not u: continue
        mid=(m.get('id'),d.get('requestId'))
        if mid in seen: continue
        seen.add(mid)
        mo=(m.get('model') or '?').replace('claude-','')
        k=('sub' if sub else 'main')+':'+mo
        c=u.get('input_tokens',0)*W['inp']+u.get('cache_creation_input_tokens',0)*W['cw']+u.get('cache_read_input_tokens',0)*W['cr']+u.get('output_tokens',0)*W['out']
        agg[k]+=c; agg[k+':cw']+=u.get('cache_creation_input_tokens',0)*W['cw']; agg[k+':out']+=u.get('output_tokens',0)*W['out']
        ctx[k].append(u.get('input_tokens',0)+u.get('cache_creation_input_tokens',0)+u.get('cache_read_input_tokens',0))
tot=sum(v for k,v in agg.items() if k.count(':')==1)
for k in sorted([k for k in agg if k.count(':')==1],key=lambda k:-agg[k]):
    xs=sorted(ctx[k]); n=len(xs)
    print(f"{k:22} {100*agg[k]/tot:5.1f}%  req {n:6}  median ctx {xs[n//2]//1000}k  p90 {xs[int(n*.9)]//1000}k  cache-write {100*agg[k+':cw']/agg[k]:3.0f}%  output {100*agg[k+':out']/agg[k]:3.0f}%")
