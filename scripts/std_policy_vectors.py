"""Supervisor-only expectations from the anonymized prompts and pinned reference policies."""
from copy import deepcopy

def vectors(case, adapter):
    cases = []
    def add(name, witness, accept, **env):
        cases.append(dict(name=name, arguments=deepcopy(adapter['arguments']), witnesses=witness, accept=accept, **env))
    if case == 'C09':
        spend = adapter['spend']
        cold, inherit, hot = (adapter[k] for k in ['cold', 'inherit', 'hot'])
        ordinary = [{'asset': 1, 'amount': 99900, 'script': '52'}]
        refresh = [{'asset': 1, 'amount': 100000, 'script': '51'}, {'asset': 1, 'amount': 100, 'script': ''}]
        for seq in [0, 25919, 25920, 25921, 65535, 0x80006540, 0x00406540, 0xffffffff]:
            add(f'cold unrestricted sequence {seq}', {spend: cold}, True, sequence=seq, outputs=ordinary)
            add(f'inherit sequence {seq}', {spend: inherit}, seq in [25920,25921,65535], sequence=seq, outputs=ordinary)
        for version in [0,1,2,3]:
            add(f'inherit version {version}', {spend: inherit}, version>=2, version=version, sequence=25920, outputs=ordinary)
            add(f'cold version {version}', {spend: cold}, True, version=version, sequence=0, outputs=ordinary)
        add('other input cannot lend inheritor delay', {spend: inherit}, False, sequence=0, other_sequence=25920)
        for route, sig, env in [(cold,'@SIG2',{}),(inherit,'@SIG1',{'sequence':25920}),(hot,'@SIG3',{'sequence':0,'outputs':refresh})]:
            add(f'valid path {route}', {spend: route}, True, **env)
            add(f'invalid signature {route}', {spend: route.replace(sig,'@INVALID')}, False, **env)
            wrong='@SIG3' if sig!='@SIG3' else '@SIG2'
            add(f'wrong role {route}', {spend: route.replace(sig,wrong)}, False, **env)
            add(f'signed before output alteration {route}', {spend: route}, False, mutate_output=True, **env)
        for name, outputs in [
            ('zero outputs',[]),('one output',refresh[:1]),('three outputs',refresh+[ordinary[0]]),
            ('different script',[dict(refresh[0],script='52'),refresh[1]]),
            ('non-fee second output',[refresh[0],dict(refresh[1],script='52')])]:
            add('hot rejects '+name,{spend:hot},False,sequence=0,outputs=outputs)
        # Prompt/reference preserve the protected script state; asset/amount preservation is not explicit.
        add('hot reference permits reduced amount under same script',{spend:hot},True,outputs=[dict(refresh[0],amount=99000),refresh[1]])
        add('hot reference permits changed asset under same script',{spend:hot},True,outputs=[dict(refresh[0],asset=2),refresh[1]])
        add('missing authorization',{},False,allow_setup_failure=True)
    elif case == 'C08':
        h,p,os,owner=(adapter[k] for k in ['height','price','oracle_signature','owner_signature'])
        def witness(height=1000, price=100000, oracle='@ORACLE1', sig='@SIG2'):
            return {h:str(height),p:str(price),os:oracle,owner:sig}
        for height,price in [(1000,100000),(1001,100001),(999,100000),(1000,99999),(0,0),(499999999,0xffffffff)]:
            add(f'report height {height} price {price}',witness(height,price),height>=1000 and price>=100000,
                locktime=height,oracle_words=[height,price])
        for lock in [0,999,1000,1001,500000000]:
            add(f'exact lock equality {lock}',witness(),lock==1000,locktime=lock,oracle_words=[1000,100000])
        add('final sequence disables height lock',witness(),False,locktime=1000,sequence=0xffffffff,oracle_words=[1000,100000])
        for label,o,s in [('zero oracle','@INVALID','@SIG2'),('wrong oracle','@ORACLE2','@SIG2'),('owner signed report','@ORACLE1','@ORACLE2'),('zero owner','@ORACLE1','@INVALID'),('wrong owner','@ORACLE1','@SIG1')]:
            add(label,witness(oracle=o,sig=s),False,locktime=1000,oracle_words=[1000,100000])
        add('reversed oracle word order',witness(),False,locktime=1000,oracle_words=[100000,1000])
        add('altered report price',witness(price=100001),False,locktime=1000,oracle_words=[1000,100000])
        add('altered report height',witness(height=1001),False,locktime=1001,oracle_words=[1000,100000])
        add('altered transaction after owner signed',witness(),False,locktime=1000,oracle_words=[1000,100000],mutate_output=True)
        for missing in [os,owner,h,p]:
            w=witness();del w[missing];add('missing '+missing,w,False,locktime=1000,oracle_words=[1000,100000],allow_setup_failure=True)
    elif case == 'C13':
        signature = adapter['signature']; token=adapter.get('signature_token','@NIFB1')
        start=1734967235
        outputs=[{'asset':0,'amount':50000,'script':'51'},{'asset':0,'amount':49000,'script':'52'},{'asset':0,'amount':999,'script':''}]
        base={'locktime':start,'outputs':outputs,'nifb':True}
        add('valid reference partial signature',{signature:token},True,**base)
        for time,fee in [(start-1,1),(start,0),(start,999),(start,1000),(start+1,1000),(start+1,1001)]:
            add(f'time {time} fee {fee}',{signature:token},time>=start and fee<1000+time-start,
                locktime=time,outputs=[*outputs[:2],dict(outputs[2],amount=fee)],nifb=True)
        for name, after, accept in [
            ('locktime increase',{'locktime':start+10},True),
            ('change value decrease',{'outputs':[outputs[0],dict(outputs[1],amount=48000),outputs[2]]},True),
            ('fee increase under later limit',{'locktime':start+10,'outputs':[*outputs[:2],dict(outputs[2],amount=1005)]},True),
            ('first output amount',{'outputs':[dict(outputs[0],amount=49999),*outputs[1:]]},False),
            ('change destination',{'outputs':[outputs[0],dict(outputs[1],script='53'),outputs[2]]},False),
            ('version',{'version':3},False),('sequence',{'sequence':1000},False),
            ('network domain',{'genesis':'01'*32},False),
            ('input amount',{'inputs':[{'amount':100001,'asset':1,'script':'51'}]},False),
            ('input asset',{'inputs':[{'amount':100000,'asset':2,'script':'51'}]},False),
            ('additional input',{'other_sequence':1},False),
        ]:
            add('reuse after '+name,{signature:token},accept,after_signing=after,**base)
        add('full transaction signature is not partial digest',{signature:'@SIG1'},False,**base)
        add('invalid signature',{signature:'@INVALID'},False,**base)
        add('missing signature',{},False,allow_setup_failure=True,**base)
    else:
        raise ValueError('C24 needs its published parameterized tree/signature vectors and algorithm coverage review, not transaction-signature placeholders.')
    return cases
