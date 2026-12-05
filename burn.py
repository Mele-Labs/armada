import json,os,glob,time,collections,sys
since=time.time()-3*86400
root=os.path.expanduser('~/.claude/projects')
W=dict(inp=1,cw=1.6,cr=0.1,out=5)  # relative to input price
by=collections.defaultdict(lambda: collections.Counter())
model=collections.Counter()
seen=set()
for f in glob.glob(root+'/**/*.jsonl',recursive=True):
    if os.path.getmtime(f)<since: continue
    parts=f[len(root)+1:].split('/')
    sess=parts[1] if len(parts)>2 else parts[-1][:-6]
    sub='subagents' in f or len(parts)>2
    try:
        for line in open(f,errors='ignore'):
            if '"usage"' not in line: continue
            try: d=json.loads(line)
            except: continue
            ts=d.get('timestamp')
            if ts:
                t=time.mktime(time.strptime(ts[:19],'%Y-%m-%dT%H:%M:%S'))
                if t<since: continue
            m=d.get('message') or {}
            u=m.get('usage')
            if not u: continue
            mid=(m.get('id'),d.get('requestId'))
            if mid in seen: continue
            seen.add(mid)
            c=u.get('input_tokens',0)*W['inp']+u.get('cache_creation_input_tokens',0)*W['cw']+u.get('cache_read_input_tokens',0)*W['cr']+u.get('output_tokens',0)*W['out']
            k='sub' if sub else 'main'
            by[sess][k]+=c; by[sess]['turns_'+k]+=1
            by[sess]['cr']+=u.get('cache_read_input_tokens',0)
            model[m.get('model','?')]+=c
    except Exception as e: pass
tot=sum(v['main']+v['sub'] for v in by.values())
print('total units(M):',round(tot/1e6,1))
for mname,c in model.most_common(6): print(' model',mname,round(100*c/tot,1),'%')
rows=sorted(by.items(),key=lambda kv:-(kv[1]['main']+kv[1]['sub']))[:20]
for s,v in rows:
    t=v['main']+v['sub']
    print(f"{s[:8]} {100*t/tot:5.1f}%  main {100*v['main']/tot:4.1f}% ({v['turns_main']} req)  sub {100*v['sub']/tot:4.1f}% ({v['turns_sub']} req)  cache-read share {100*v['cr']*0.1/t:3.0f}%")
