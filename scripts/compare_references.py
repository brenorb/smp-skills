#!/usr/bin/env python3
"""Supervisor-only comparison using frozen upstream sources and unchanged policy vectors."""
import copy,json,subprocess
from pathlib import Path
root=Path(__file__).resolve().parents[1]
out=root/'benchmarks/reference-comparison'
binary=root/'benchmarks/grader/target/debug/simplicityhl-benchmark-grader'
summary=[]
for number in range(1,6):
 case=f'C{number:02}'
 specs=json.loads((root/f'benchmarks/workflow/w1-c{number:02}/vectors.json').read_text())
 transformed=[]
 for spec in specs:
  s=copy.deepcopy(spec);w=s['witnesses'];s['arguments']={}
  if number==1:
   s['arguments']={'ALICE_PUBLIC_KEY':'@PK1'};s['witnesses']={'ALICE_SIGNATURE':w['SIGNATURE']} if 'SIGNATURE' in w else {}
  elif number==2:
   if s['name']=='wrong deployment hash':continue  # upstream hash is an immutable literal
   s['witnesses']={new:w[old] for old,new in [('PUBLIC_KEY','PK'),('SIGNATURE','SIG')] if old in w}
  elif number==3:s['witnesses']={'MAYBE_SIGS':'['+', '.join(w[f'SIGNATURE_{i}'] for i in range(1,4))+']'}
  elif number==4:
   value=w['AUTHORIZATION']
   if value.startswith('Left('):
    sigs=value[len('Left(('):-2].split(', ')
    s['witnesses']={'SENDER_SIG':sigs[0],'TRANSFER_OR_TIMEOUT':f'Some({sigs[1]})'}
   else:s['witnesses']={'SENDER_SIG':value[6:-1],'TRANSFER_OR_TIMEOUT':'None'}
  elif number==5:
   value=w['SPEND']
   if value.startswith('Left(('):value='Left(['+value[len('Left(('):-2]+'])'
   s['witnesses']={'TRANSFER_OR_TIMEOUT':value}
  transformed.append(s)
 vectors=out/f'{case}-vectors.json';vectors.write_text(json.dumps(transformed,indent=2)+'\n')
 result=subprocess.run([str(binary),str(out/f'{case}.simf'),str(vectors)],text=True,capture_output=True)
 (out/f'{case}-execution.json').write_text(result.stdout)
 (out/f'{case}-execution.stderr').write_text(result.stderr)
 data=json.loads(result.stdout)
 summary.append({'case':case,'compiled':data['compiled'],'policy_vectors':len(transformed),'passed':data.get('passed'),
 'differences':[r for r in data.get('cases',[]) if not r['passed']]})
(out/'results.json').write_text(json.dumps(summary,indent=2)+'\n')
print(json.dumps(summary))
