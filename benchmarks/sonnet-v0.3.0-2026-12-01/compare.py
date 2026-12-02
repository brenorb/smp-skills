import json,glob,collections,sys,re
D=set('F1 F2 C05 C09 C20 C23'.split()); arms=sys.argv[1:] or ['v3','v4']
for c in sorted(D):
    for a in arms:
        for f in sorted(glob.glob(f'runs/{a}/{c.lower()}-r*/metrics.json')):
            m=json.load(open(f)); u=m['usage']; reads=collections.Counter()
            for l in open(f.replace('metrics.json','file-access.jsonl')):
                e=json.loads(l); x=e['arguments']
                if x.get('action')=='read' and '/skill/' in x.get('path','') and not e['blocked']: reads[x['path'].split('/skill/')[1].split('/')[-1]]+=1
            fails=0;n=0
            for l in open(f.replace('metrics.json','commands.jsonl')): e=json.loads(l); n+=1; fails+=e.get('exit_code',1)!=0
            print(c,a,m['run'],f"${m['total_cost_usd']:.3f} {m['seconds']:.0f}s turns {m['num_turns']} out {u['output_tokens']} cread {u['cache_read_input_tokens']//1000}k ccreate {u['cache_creation_input_tokens']//1000}k cmds {n} failed {fails}",dict(reads))
