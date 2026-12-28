import socket,json
class R:
    def __init__(s,p='/tmp/cs.sock'):
        s.s=socket.socket(socket.AF_UNIX); s.s.connect(p); s.f=s.s.makefile('rw'); s.n=0; s('hello',name='Claude')
    def __call__(s,m,**k):
        s.n+=1; s.f.write(json.dumps(dict(jsonrpc='2.0',id=s.n,method=m,params=k))+'\n'); s.f.flush()
        r=json.loads(s.f.readline())
        if 'error' in r: raise Exception(r['error'])
        return r['result']
    def do(s,**c): return s('apply',commands=[c])['results'][0]
