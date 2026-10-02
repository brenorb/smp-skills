#!/usr/bin/env python3
"""Execute independently specified vectors against a run and its explicit ABI adapter."""
import argparse
import copy
import json
from pathlib import Path
import subprocess

p=argparse.ArgumentParser()
p.add_argument('run')
p.add_argument('--workflow',action='store_true')
p.add_argument('--record-dir')
p.add_argument('--source',default='simf/contract.simf')
a=p.parse_args()
root=Path(__file__).resolve().parents[1]
out=root/(a.record_dir or ('benchmarks/workflow' if a.workflow else 'benchmarks/runs'))/a.run
metadata=json.loads((out/'metadata.json').read_text())
adapter=json.loads((out/'adapter.json').read_text())
args=adapter['arguments']
vectors=[]

def add(name, witnesses, accept, **env):
    vectors.append({'name':name,'arguments':copy.deepcopy(args),'witnesses':witnesses,'accept':accept,**env})

case=metadata['case']
if case=='C01':
    w=adapter['signature']
    add('authorized transaction',{w:'@SIG1'},True)
    add('different key',{w:'@SIG2'},False)
    add('zero signature',{w:'@INVALID'},False)
    add('missing signature',{},False)
    add('changed output after signing',{w:'@SIG1'},False,mutate_output=True)
elif case=='C02':
    pk,sig=adapter['public_key'],adapter['signature']
    add('matching hash and valid signature',{pk:'@PK1',sig:'@SIG1'},True)
    add('wrong revealed key with its valid signature',{pk:'@PK2',sig:'@SIG2'},False)
    add('matching key but wrong signer',{pk:'@PK1',sig:'@SIG2'},False)
    add('matching key and invalid signature',{pk:'@PK1',sig:'@INVALID'},False)
    add('matching key but missing signature',{pk:'@PK1'},False)
    add('changed transaction',{pk:'@PK1',sig:'@SIG1'},False,mutate_output=True)
    wrong=copy.deepcopy(vectors[0])
    wrong['name']='wrong deployment hash'
    wrong['arguments'][adapter['hash_parameter']]='0x'+'00'*32
    wrong['accept']=False
    vectors.append(wrong)
elif case=='C03':
    def wit(sigs):
        if 'signature_array' in adapter:
            return {adapter['signature_array']:'['+', '.join(sigs)+']'}
        return dict(zip(adapter['signature_slots'],sigs))
    for mask in range(8):
        slots=[f'Some(@SIG{i+1})' if mask&(1<<i) else 'None' for i in range(3)]
        add(f'presence mask {mask:03b}',wit(slots),mask.bit_count()==2)
    for i in range(3):
        slots=[f'Some(@SIG{j+1})' for j in range(3)]
        slots[i]='Some(@INVALID)'
        add(f'two valid plus invalid slot {i+1}',wit(slots),False)
    add('valid pair signed before output mutation',wit(['Some(@SIG1)','Some(@SIG2)','None']),False,mutate_output=True)
    add('signature in wrong key slot',wit(['Some(@SIG2)','Some(@SIG1)','None']),False)
elif case=='C04':
    w=adapter['spend']
    coop=adapter.get('cooperative','Left((@SIG1, @SIG2))')
    refund=adapter.get('refund','Right(@SIG1)')
    for height in [0,999,1000,1001]:
        add(f'cooperative at transaction lock {height}',{w:coop},True,locktime=height)
        add(f'refund at transaction lock {height}',{w:refund},height>=1000,locktime=height)
    add('cooperative invalid recipient',{w:coop.replace('@SIG2','@INVALID')},False)
    add('recipient cannot refund',{w:refund.replace('@SIG1','@SIG2')},False,locktime=1000)
    add('refund invalid sender',{w:refund.replace('@SIG1','@INVALID')},False,locktime=1000)
    add('refund lock disabled by final sequence',{w:refund},False,locktime=1000,sequence=0xffffffff)
    add('time-based lock is not a height lock',{w:refund},False,locktime=500000000)
    add('cooperative changed transaction',{w:coop},False,mutate_output=True)
elif case=='C05':
    w=adapter['spend']
    refund=adapter.get('refund','Right(@SIG1)')
    pairs=adapter['agreement_pairs']
    for i,pair in enumerate(pairs):
        for sequence in [0,999,1000,1001]:
            add(f'agreement pair {i+1} sequence {sequence}',{w:pair},True,sequence=sequence)
        add(f'agreement pair {i+1} zero first signature',{w:pair.replace('@SIG'+str([1,1,2][i]),'@INVALID')},False,sequence=0)
        add(f'agreement pair {i+1} mutated transaction',{w:pair},False,sequence=0,mutate_output=True)
    for seq in [0,999,1000,1001,0x800003e8,0x004003e8,0xffffffff]:
        add(f'refund sequence {seq}',{w:refund},seq in [1000,1001],sequence=seq)
    add('version 1 disables relative lock',{w:refund},False,sequence=1000,version=1)
    add('unrelated delayed input cannot satisfy this input',{w:refund},False,sequence=0,other_sequence=1000)
    add('escrow alone cannot refund',{w:refund.replace('@SIG1','@SIG3')},False,sequence=1000)
    add('recipient alone cannot refund',{w:refund.replace('@SIG1','@SIG2')},False,sequence=1000)
    add('invalid sender refund',{w:refund.replace('@SIG1','@INVALID')},False,sequence=1000)
    add('refund changed transaction',{w:refund},False,sequence=1000,mutate_output=True)
    for malformed in adapter.get('malformed_agreements',[]):
        add('agreement shape does not permit one or three signatures: '+malformed,{w:malformed},False)
    if adapter.get('optional_tuple'):
        for mask in range(8):
            values=[f'Some(@SIG{i+1})' if mask&(1<<i) else 'None' for i in range(3)]
            add(f'agreement presence mask {mask:03b}',{w:'Left(('+', '.join(values)+'))'},mask.bit_count()==2,sequence=0)
        for i in range(3):
            values=[f'Some(@SIG{j+1})' for j in range(3)]
            values[i]='Some(@INVALID)'
            add(f'agreement two valid plus invalid extra slot {i+1}',{w:'Left(('+', '.join(values)+'))'},False,sequence=0)

(out/'vectors.json').write_text(json.dumps(vectors,indent=2)+'\n')
binary=root/'benchmarks/grader/target/debug/simplicityhl-benchmark-grader'
command=[str(binary),str(out/'project'/a.source),str(out/'vectors.json')]
result=subprocess.run(command,text=True,capture_output=True)
(out/'execution.json').write_text(result.stdout)
(out/'execution.stderr').write_text(result.stderr)
data=json.loads(result.stdout)
print(json.dumps({'run':a.run,'compiled':data['compiled'],'passed':data.get('passed'),
                  'cases':len(data.get('cases',[])), 'failed':[r['name'] for r in data.get('cases',[]) if not r['passed']],
                  'error':data.get('error')}))
raise SystemExit(result.returncode)
