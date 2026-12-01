import json,sys
for r in sys.argv[2:]:
    print('####',r)
    for l in open(f'{r}/stream.jsonl'):
        try: e=json.loads(l)
        except ValueError: continue
        if e.get('type')!='assistant': continue
        for c in e['message']['content']:
            if c['type']=='text': print('-',c['text'][:int(sys.argv[1])].replace('\n',' '))
            elif c['type']=='thinking' and c.get('thinking'): print('  ~',c['thinking'][:int(sys.argv[1])].replace('\n',' '))
            elif c['type']=='tool_use':
                i=c['input']; print('   >',c['name'][-5:],i.get('action') or i.get('argv'),str(i.get('path',''))[-45:],str(i.get('text',''))[:60].replace('\n',' '))
