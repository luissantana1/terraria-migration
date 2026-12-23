"""The NPC types and mutant ids for a focused second pass of the mutation check: focus.py <output of NPC_HIT_MUTATE=1 tools/npc-hit-diff.sh>
prints the values for NPC_HIT_TYPES and NPC_HIT_IDS (one per line). Run from the migration root."""
import sys,re,importlib.util
sp=importlib.util.spec_from_file_location('g','tools/gen-npc-hit.py');G=importlib.util.module_from_spec(sp);sp.loader.exec_module(G)
lines,a,b=G.load();st,count=G.sets();out=[];G.branches_of(lines,G.parse(lines,a,b),out)
mut=[l.split() for l in open('reports/npc-hit-diff/mutants.txt')]
surv=[]
for l in open(sys.argv[1]):
    m=re.match(r'SURVIVED (?:unreached )?line (\d+) (\S+)',l)
    if m: surv.append((m[1],m[2]))
S=set(surv);ids=[i for i,x in enumerate(mut) if tuple(x) in S]
T=set()
for ln,_ in S:
    n=int(ln)-1
    for k,x,y,c in out:
        if x<=n<=y:
            T|={t+d for t in range(count) if G.test(c,t,st)!=G.NO for d in ((-1,0,1) if n==x else (0,)) if 0<=t+d<count}
print(','.join(map(str,sorted(T)))); print(','.join(map(str,ids)))
