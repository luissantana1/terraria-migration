#!/usr/bin/env python3
"""Plan 72 10b-9c: translates pristine WorldGen.PlaceTile (59953-60906) and KillTile_PlaySounds (67079-67227) into rust/crates/terraria_rs/src/tile_place/{place,sounds}.rs
and the helper dispatcher csharp/common/PortDiag/TilePlaceHelpers.cs. Usage: tools/gen-tile-place.py [--check]. The hand-written parts (mod.rs, ffi.rs, TilePlaceBridge.cs) are not touched."""
import re,sys,json
HELPER_SIG={ # name -> (param types, ret)  ret: v void, b bool, i int, y byte, p Point
'SquareTileFrame':(['int','int','bool'],'v'),'SquareWallFrame':(['int','int','bool'],'v'),'SolidTile':(['int','int','bool'],'b'),'IsTreeType':(['int'],'b'),
'Place2xX':(['int','int','ushort','int'],'v'),'Place2x2':(['int','int','ushort','int'],'v'),'Place3x3Wall':(['int','int','ushort','int'],'v'),'Place3x2':(['int','int','ushort','int'],'v'),
'CheckAndAdjustMultiDirectionalTile':(['int','int','int','out'],'b'),'PlaceJunglePlant':(['int','int','ushort','int','int','bool'],'v'),'PlaceDoor':(['int','int','int','int'],'b'),
'PlaceCatTail':(['int','int'],'p'),'Place2x2Style':(['int','int','ushort','int'],'v'),'Place2x2Horizontal':(['int','int','ushort','int'],'b'),'Place1x2':(['int','int','ushort','int'],'v'),
'TopEdgeCanBeAttachedTo':(['int','int'],'b'),'PlantSeaOat':(['int','int'],'bP'),'PlaceXmasTree':(['int','int','ushort'],'v'),'PlaceWoman':(['int','int','int'],'v'),
'PlaceUnderwaterPlant':(['ushort','int','int'],'v'),'PlaceTight':(['int','int','bool'],'v'),'PlaceSunflower':(['int','int','ushort'],'v'),'PlaceSign':(['int','int','ushort','int'],'b'),
'PlacePot':(['int','int','ushort','int'],'b'),'PlaceOnTable1x1':(['int','int','int','int'],'v'),'PlaceObject':(['int','int','int','bool','int'],'b'),'PlaceMB':(['int','int','ushort','int'],'v'),
'PlaceMan':(['int','int','int'],'v'),'PlaceLogicTiles':(['int','int','int','int'],'v'),'PlaceLilyPad':(['int','int'],'b'),'PlaceGnome':(['int','int','int'],'v'),'PlaceDye':(['int','int','int'],'v'),
'PlaceChest':(['int','int','ushort','bool','int'],'i'),'PlaceChand':(['int','int','ushort','int'],'v'),'PlaceCannon':(['int','int','ushort','int'],'v'),'PlaceBanner':(['int','int','ushort','int'],'v'),
'PlaceBamboo':(['int','int'],'bP'),'PlaceAlch':(['int','int','int'],'b'),'Place6x4Wall':(['int','int','ushort','int'],'v'),'Place6x3':(['int','int','ushort'],'v'),'Place5x4':(['int','int','ushort','int'],'v'),
'Place4x3Wall':(['int','int','ushort','int'],'v'),'Place4x2':(['int','int','ushort','int','int'],'v'),'Place3x4':(['int','int','ushort','int'],'v'),'Place3x3':(['int','int','ushort','int'],'v'),
'Place3x2Wall':(['int','int','ushort','int'],'v'),'Place3x1':(['int','int','ushort'],'v'),'Place2x3Wall':(['int','int','ushort','int'],'v'),'Place2x1':(['int','int','ushort','int'],'v'),
'Place1xX':(['int','int','ushort','int'],'v'),'Place1x2Top':(['int','int','ushort','int'],'v'),'Place1x1':(['int','int','int','int'],'v'),'IsFitToPlaceFlowerIn':(['int','int','int'],'b'),
'InWorld':(['int','int'],'b'),'HasValidGroundForGlowTulipBelowSpot':(['int','int'],'bP'),'HasValidGroundForAbigailsFlowerBelowSpot':(['int','int'],'bP'),'GrowCatTail':(['int','int'],'v'),
'GetRainbowPaintIDForPosition':(['int','int','bool'],'y'),'EmptyTile':(['int','int'],'bC'),
}
FIELDS={'type':1,'active':2,'nactive':3,'wall':4,'liquid':5,'frameX':6,'frameY':7,'halfBrick':8,'slope':9,'bottomSlope':10,'checkingLiquid':11}
SETS={'Main.tileSolid':1,'Main.tileCut':2,'Main.tileFrameImportant':3,'Main.tileSolidTop':4,'TileID.Sets.IsADripTile':5,'TileID.Sets.Torches':6,'TileID.Sets.ResetsHalfBrickPlacementAttempt':7,
'TileID.Sets.BreakableWhenPlacing':8,'TileID.Sets.NotReallySolid':9,'TileID.Sets.IsBeam':10,'TileID.Sets.Platforms':11,'TileID.Sets.tileMossBrick':12,'TileID.Sets.BasicChest':13,
'TileID.Sets.TruncatesWalls':14,'WallID.Sets.AllowsPlantsToGrow':15,'Main.tileMoss':16,'Main.tileAlch':17}
FLAGS={'isGeneratingOrLoadingWorld':1,'Main.remixWorld':2,'remixWorldGen':3,'Main.notTheBeesWorld':4,'Main.dontStarveWorld':5,'Main.tenthAnniversaryWorld':6,'SpecialSeedFeatures.RainbowSandAndBlackSandWalls':7,'Main.maxTilesX':8,'Main.maxTilesY':9}
ALIAS={'tile':('i','j'),'tile2':('i - 1','j'),'tile3':('i + 1','j'),'tile4':('i','j + 1'),'tile5':('i - 1','j + 1'),'tile6':('i + 1','j + 1'),'tile7':('i - 1','j - 1'),'tile8':('i + 1','j - 1')}
SOUNDS={}  # style name -> id
used_helpers={}  # (name,nargs) -> id
def helper_id(name,n):
    k=(name,n)
    if k not in used_helpers: used_helpers[k]=100+len(used_helpers)
    return used_helpers[k]
def hname(name,n):
    helper_id(name,n)
    return 'h::'+re.sub(r'(?<!^)(?=[A-Z])','_',name).upper().replace('2_X','2X').replace('_X_','X_')+'_'+str(n)
def sound_id(name):
    if name not in SOUNDS: SOUNDS[name]=len(SOUNDS)+1
    return SOUNDS[name]
def split_top(s,ch):
    d=0
    for k,c in enumerate(s):
        if c in '([{': d+=1
        elif c in ')]}': d-=1
        elif c==ch and d==0: return k
    return -1
def split_args(s):
    out=[];d=0;cur=''
    for c in s:
        if c in '([{<' and c!='<': d+=1
        if c in ')]}': d-=1
        if c==',' and d==0: out.append(cur.strip()); cur=''
        else: cur+=c
    if cur.strip(): out.append(cur.strip())
    return out
def wrapped(s):
    if not(s.startswith('(') and s.endswith(')')): return False
    d=0
    for k,c in enumerate(s):
        if c=='(': d+=1
        elif c==')':
            d-=1
            if d==0 and k<len(s)-1: return False
    return True
tmp_counter=[0]
def cx(s,hoist=None):
    s=s.strip()
    while wrapped(s) and split_top(s[1:-1],'?')<0: s=s[1:-1].strip()
    q=split_top(s,'?')
    if q>=0:
        rest=s[q+1:]; c=split_top(rest,':')
        return '(if %s { %s } else { %s })'%(cx(s[:q],hoist),cx(rest[:c],hoist),cx(rest[c+1:],hoist))
    # null checks
    s=s.replace('tile == null','(env.call(op::TILE_EXISTS, &[i, j]) == 0)')
    s=re.sub(r'Main\.tile\[([^,\]]+), ([^\]]+)\] == null',r'(env.call(op::TILE_EXISTS, &[\1, \2]) == 0)',s)
    s=re.sub(r'Main\.tile\[([^,\]]+), ([^\]]+)\] != null',r'(env.call(op::TILE_EXISTS, &[\1, \2]) != 0)',s)
    s=s.replace('(int)','')
    # tile reads
    def tile_read(m):
        if m.group(1).startswith('Main.tile'):
            a,b=m.group(2),m.group(3)
        else:
            a,b=ALIAS[m.group(1)]
        f=m.group(4)
        return 'env.call(op::TILE_GET, &[%s, %s, %d])'%(a,b,FIELDS[f])
    pat=re.compile(r'(?:(Main\.tile)\[([^,\[\]]+), ([^\[\]]+)\]|\b(tile[2-8]?))\.(type|active|nactive|wall|liquid|frameX|frameY|halfBrick|slope|bottomSlope|checkingLiquid)(?:\(\))?')
    def tr(m):
        if m.group(1): a,b=m.group(2),m.group(3)
        else: a,b=ALIAS[m.group(4)]
        return 'env.call(op::TILE_GET, &[%s, %s, %d])'%(a,b,FIELDS[m.group(5)])
    for _ in range(6):
        t=pat.sub(tr,s)
        if t==s: break
        s=t
    # bool-valued reads used as conditions: active/nactive/halfBrick/bottomSlope/checkingLiquid
    for f in ('active','nactive','halfBrick','bottomSlope','checkingLiquid'):
        s=re.sub(r'env\.call\(op::TILE_GET, &\[([^\]]*), '+str(FIELDS[f])+r'\]\)(?! [<>=!+\-*%])',lambda m:'(env.call(op::TILE_GET, &[%s, %d]) != 0)'%(m.group(1),FIELDS[f]),s)
    # sets
    for name,sid in SETS.items():
        while True:
            k=s.find(name+'[')
            if k<0: break
            j0=k+len(name)+1; d=1; j1=j0
            while d:
                c=s[j1]
                if c=='[': d+=1
                elif c==']': d-=1
                j1+=1
            s=s[:k]+'(env.call(op::SET, &[%d, %s]) != 0)'%(sid,s[j0:j1-1])+s[j1:]
    for name,fid in FLAGS.items():
        s=re.sub(r'(?<![\w.])'+re.escape(name)+r'(?![\w\[])',lambda m:'env.call(op::FLAG, &[%d])'%fid if fid>=8 else '(env.call(op::FLAG, &[%d]) != 0)'%fid,s)
    s=re.sub(r'Main\.player\[plr\]\.direction','env.call(op::PLAYER_DIR, &[plr])',s)
    s=re.sub(r'\(double\)j > Main\.rockLayer','(env.call(op::J_GT, &[1, j]) != 0)',s)
    s=re.sub(r'\(double\)j > Main\.worldSurface','(env.call(op::J_GT, &[2, j]) != 0)',s)
    s=re.sub(r'Collision\.EmptyTile\((\w+), (\w+)\)',r'(env.call(op::EMPTY_TILE, &[\1, \2]) != 0)',s)
    s=re.sub(r'genRand\.NextFromList<int>\(([^)]*)\)',lambda m:'nfl(env, &[%s])'%m.group(1),s)
    s=re.sub(r'(?:genRand|Main\.rand)\.Next\(([^,()]+),\s*([^()]+)\)',r'env.rand_range(\1, \2)',s)
    s=re.sub(r'(?:genRand|Main\.rand)\.Next\(([^()]+)\)',r'env.rand_next(\1)',s)
    s=s.replace('tileCache.type','tile_type').replace('tileCache.frameX','frame_x')
    s=re.sub(r'\btype\b','type_',s)
    s=s.replace('TileID.Count','TILE_COUNT').replace('WallID.Count','WALL_COUNT')
    s=re.sub(r'\(ushort\)(\w+)',r'\1',s); s=re.sub(r'\(short\)',r'',s)
    s=re.sub(r'\bnum switch$','',s)
    # helper calls in expressions
    def hc(m):
        name=m.group(1); args=split_args(m.group(2))
        if name not in HELPER_SIG: return m.group(0)
        sig,ret=HELPER_SIG[name]
        args=[a for a in args if not a.startswith('out ')]
        args=[a.replace('wiggly: ','') for a in args]
        args=[('1' if a=='true' else '0' if a=='false' else a) for a in args]
        hid=helper_id(name,len(args))
        txt='env.call(%s, &[%s])'%(hname(name,len(args)),', '.join(args))
        if ret.startswith('b'): txt='(%s != 0)'%txt
        return txt
    for _ in range(3):
        s=re.sub(r'\b([A-Z][A-Za-z0-9]*)\(((?:[^()]|\([^()]*\))*)\)',hc,s)
    return s
def fix_num_names(t): return t

L=[]
pos=0
lab=[0]
def peek(): return L[pos][1] if pos<len(L) else None
def args_hoist(args):
    pre=[];out=[]
    for a in args:
        c=cx(a)
        if 'env.rand' in c or 'nfl(' in c:
            tmp_counter[0]+=1; t='t%d'%tmp_counter[0]
            pre.append('let %s: i32 = %s;'%(t,c)); out.append(t)
        else: out.append(c)
    return pre,out
def stmt(l):
    # tile writes
    TP=r'(?:Main\.tile\[([^,\[\]]+), ([^\[\]]+)\]|(tile[2-8]?))'
    def pos_of(m,g=1):
        if m.group(g): return m.group(g),m.group(g+1)
        return ALIAS[m.group(g+2)]
    m=re.match(r'^'+TP+r'\.active\(active: (true|false)\);$',l)
    if m: a,b=pos_of(m); return 'env.call(op::TILE_SET, &[%s, %s, 2, %d]);'%(a,b,1 if m.group(4)=='true' else 0)
    m=re.match(r'^'+TP+r'\.halfBrick\(halfBrick: (true|false)\);$',l)
    if m: a,b=pos_of(m); return 'env.call(op::TILE_SET, &[%s, %s, 8, %d]);'%(a,b,1 if m.group(4)=='true' else 0)
    m=re.match(r'^'+TP+r'\.slope\((.*)\);$',l)
    if m: a,b=pos_of(m); return 'env.call(op::TILE_SET, &[%s, %s, 9, %s]);'%(a,b,cx(m.group(4)))
    m=re.match(r'^'+TP+r'\.color\((.*)\);$',l)
    if m: a,b=pos_of(m); return 'let cv: i32 = %s; env.call(op::TILE_SET, &[%s, %s, 12, cv]);'%(cx(m.group(4)),a,b)
    m=re.match(r'^'+TP+r'\.Clear\(.*\);$',l)
    if m: a,b=pos_of(m); return 'env.call(op::TILE_CLEAR, &[%s, %s]);'%(a,b)
    m=re.match(r'^'+TP+r'\.(type|frameX|frameY) = (.*);$',l)
    if m: a,b=pos_of(m); return 'let wv: i32 = %s; env.call(op::TILE_SET, &[%s, %s, %d, wv]);'%(cx(m.group(5)),a,b,FIELDS[m.group(4)])
    m=re.match(r'^Main\.tile\[([^,\]]+), ([^\]]+)\] = new Tile\(\);$',l)
    if m: return 'env.call(op::NEW_TILE, &[%s, %s]);'%(m.group(1),m.group(2))
    m=re.match(r'^Tile tile\d? = .*;$',l)
    if m: return ''
    m=re.match(r'^Minecart\.PlaceTrack\(tile, style\);$',l)
    if m: return 'env.call(op::PLACE_TRACK, &[i, j, style]);'
    m=re.match(r'^SoundEngine\.PlaySound\(SoundID\.(\w+), i \* 16, j \* 16\);$',l)
    if m: return 'env.call(op::SOUND_STYLE, &[%d, i * 16, j * 16]);'%sound_id(m.group(1))
    m=re.match(r'^SoundEngine\.PlaySound\((\d+), i \* 16, j \* 16(?:, (\d+))?\);$',l)
    if m: return 'env.call(op::SOUND_INT, &[%s, i * 16, j * 16, %s]);'%(m.group(1),m.group(2) or '1')
    if l=='tile = new Tile();': return 'env.call(op::NEW_TILE, &[i, j]);'
    if l=='Main.tile[i, j] = tile;': return ''
    if l=='Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, 14);': return 'env.call(op::DUST14, &[i, j]);'
    m=re.match(r'^(int|bool) (\w+) = (.*);$',l)
    if m:
        if m.group(2).startswith('newFrameDirection'): return ''
        nm=m.group(2)
        return 'let mut %s: %s = %s;'%(nm,'i32' if m.group(1)=='int' else 'bool',cx(m.group(3)))
    if l=='return;': return 'return;'
    m=re.match(r'^return (true|false|result);$',l)
    if m: return 'return %s;'%m.group(1)
    m=re.match(r'^result = true;$',l)
    if m: return 'result = true;'
    m=re.match(r'^(\w+) (=|\+=) (.*);$',l)
    if m and not m.group(1).startswith('tile'):
        return '%s %s %s;'%(m.group(1),m.group(2),cx(m.group(3)))
    m=re.match(r'^(\w+)\((.*)\);$',l)
    if m and m.group(1) in HELPER_SIG:
        name=m.group(1); args=[a for a in split_args(m.group(2)) if not a.startswith('out ')]
        args=[a.replace('wiggly: ','').replace('inheritPaint: ','').replace('notNearOtherChests: ','').replace('spiders: ','') for a in args]
        args=[('1' if a=='true' else '0' if a=='false' else a) for a in args]
        pre,out=args_hoist(args)
        return '\n'.join(pre+['env.call(%s, &[%s]);'%(hname(name,len(out)),', '.join(out))])
    return None
def parse_block(arm,label):
    global pos
    out=[]
    while pos<len(L):
        sl,l=L[pos]
        if l=='}': pos+=1; return out,False
        if l=='break;':
            pos+=1
            if arm: return out,True
            out.append("break 'sw%d;"%label); continue
        if l=='{':
            pos+=1; b,br=parse_block(arm,label); out+=b
            if br:
                if peek()=='}': pos+=1
                return out,True
            continue
        m=re.match(r'^(?:else )?if \((.*)\)$',l)
        if m and not l.startswith('else'):
            pos+=1; assert peek()=='{'; pos+=1
            body,_=parse_block(False,label)
            txt=['if %s {'%cx(m.group(1))]+body
            while True:
                n=peek()
                if n=='else':
                    pos+=1; assert peek()=='{'; pos+=1
                    b2,_=parse_block(False,label); txt+=['} else {']+b2; break
                m2=re.match(r'^else if \((.*)\)$',n or '')
                if m2:
                    pos+=1; assert peek()=='{'; pos+=1
                    b2,_=parse_block(False,label); txt+=['} else if %s {'%cx(m2.group(1))]+b2; continue
                break
            txt.append('}'); out+=txt; continue
        m=re.match(r'^switch \((.*)\)$',l)
        if m:
            pos+=1; assert peek()=='{'; pos+=1
            lab[0]+=1; me=lab[0]
            arms=parse_switch(me)
            out+=render(me,cx(m.group(1)),arms); continue
        m=re.match(r'^num = num switch$',l)
        if m:
            pos+=1; assert peek()=='{'; pos+=1
            t=['num = match num {']
            while peek()!='};':
                a=L[pos][1]; pos+=1
                mm=re.match(r'^(\d+|_) => (.*?),?$',a); t.append('%s => %s,'%(mm.group(1),cx(mm.group(2))))
            pos+=1; t.append('};'); out+=t; continue
        m=re.match(r'^for \(int (\w+) = 0; \1 < ([^;]+); \1\+\+\)$',l)
        if m:
            pos+=1; assert peek()=='{'; pos+=1
            body,_=parse_block(False,label)
            out+=['for %s in 0..%s {'%(m.group(1),cx(m.group(2)))]+body+['}']; continue
        s=stmt(l)
        if s is None: print('UNHANDLED',sl,l,file=sys.stderr); pos+=1; continue
        pos+=1
        if s: out.append(s)
    return out,False
def parse_switch(me):
    global pos
    arms=[]; pats=[]; first=None
    while True:
        sl,l=L[pos]
        if l=='}': pos+=1; break
        m=re.match(r'^case (\d+):$',l)
        if m: pats.append(m.group(1)); first=first or sl; pos+=1; continue
        if l=='default:': pats.append('_'); first=first or sl; pos+=1; continue
        body,_=parse_block(True,me)
        arms.append((first,pats,body)); pats=[]; first=None
    return arms
def render(me,expr,arms):
    arms=sorted(arms,key=lambda a:('_' in a[1]))
    t=["'sw%d: {"%me,'match %s {'%expr]
    for sl,p,b in arms:
        t.append(' | '.join(p)+' => {'); t+=b; t.append('}')
    if not any('_' in a[1] for a in arms): t.append('_ => {}')
    t+=['}','}']
    return t


PATCH_PLACE=[
 ("let mut num: i32 = Type;","let mut num: i32 = ty;"),
 ("if tileData != null && tileData.WaterPlacement != LiquidPlacement.Allowed {","if env.call(op::WATER_NOT_ALLOWED, &[num, style]) != 0 {"),
 ("if (env.call(op::J_GT, &[2, j]) != 0) {\npoint = env.call(h::PLACE_CAT_TAIL_2, &[i, j]);\n}","let mut px: i32 = -1;\nlet mut py: i32 = -1;\nif (env.call(op::J_GT, &[2, j]) != 0) {\nenv.call(h::PLACE_CAT_TAIL_2, &[i, j]);\npx = env.out(0);\npy = env.out(1);\n}"),
 ("&[i, j, num, mute, style]","&[i, j, num, mute as i32, style]"),
 ("&[i, j, num, t1, 0, num != 702]","&[i, j, num, t1, 0, (num != 702) as i32]"),
 ("let mut type: i32 = env.call(op::TILE_GET","let mut type_: i32 = env.call(op::TILE_GET"),
]
def build(root):
    import os
    res={}
    pr=open(root+'/pristine/Terraria/WorldGen.cs').read().split('\n')
    for name,(a,b) in (('place',(59953,60906)),('sounds',(67079,67227))):
        L[:]=[(k+a,l.strip()) for k,l in enumerate(pr[a-1:b]) if l.strip()][2:-1]
        globals()['pos']=0
        body=[]
        while globals()['pos']<len(L):
            bb,_=parse_block(False,0); body+=bb
        res[name]='\n'.join(body)+'\n'
    p=res['place'].replace("point.X","px").replace("point.Y","py")
    for a,c in PATCH_PLACE:
        if a in p: p=p.replace(a,c)
    p=p.replace("return result;\n","return result;\n") 
    s=res['sounds'].replace("let mut type: i32","let mut type_: i32")
    return p,s

def csharp_helpers():
    cases=[]
    CAST={'int':'a[%d]','ushort':'(ushort)a[%d]','bool':'a[%d] != 0'}
    for (name,n),hid in sorted(used_helpers.items(),key=lambda kv:kv[1]):
        sig,ret=HELPER_SIG[name]
        args=[]
        for k in range(n):
            t=sig[k]
            if t=='out': args.append('out int nfd')
            else: args.append(CAST[t]%k)
        if n<len(sig) and sig[n]=='out': args.append('out int nfd')
        call='WorldGen.%s(%s)'%(name,', '.join(args))
        if ret.endswith('P'):
            call='(bool)Priv("%s", %s)'%(name,', '.join('(object)('+a+')' for a in args))
            ret='b'
        if ret=='v': body='%s; return 0;'%call
        elif ret=='b': body='return %s ? 1 : 0;'%call
        elif ret in ('i','y'): body='return (int)%s;'%call
        elif ret=='p': body='{ Point p = %s; Outs[0] = p.X; Outs[1] = p.Y; return 0; }'%call
        cases.append('\t\tcase %d: %s'%(hid,body))
    return cases
def write_all(root,check=False):
    p,s=build(root)
    cons=sorted(used_helpers.items(),key=lambda kv:kv[1])
    R=root+'/rust/crates/terraria_rs/src/tile_place/'
    files={}
    files[R+'place.rs']=("//! `WorldGen.PlaceTile` (pristine `WorldGen.cs` 59953-60906). Generated by `tools/gen-tile-place.py` from the pristine text; see `mod.rs`.\n#![allow(unused_variables, unused_assignments, unused_mut, unused_parens, unused_labels, clippy::all)]\nuse super::*;\n\npub fn run(env: &dyn PlaceEnv, i: i32, j: i32, ty: i32, mute: bool, forced: bool, plr: i32, style: i32) -> bool {\n"+p+"}\n")
    files[R+'sounds.rs']=("//! `WorldGen.KillTile_PlaySounds` (pristine `WorldGen.cs` 67079-67227). Generated by `tools/gen-tile-place.py` from the pristine text; see `mod.rs`.\n#![allow(unused_variables, unused_assignments, unused_mut, unused_parens, unused_labels, clippy::all)]\nuse super::*;\n\npub fn run(env: &dyn PlaceEnv, i: i32, j: i32, fail: bool, tile_type: i32, frame_x: i32) {\n"+s+"}\n")
    h="//! The managed helpers `PlaceTile` calls, by call site (name and argument count); the ids are the `case` numbers of `TilePlaceHelpers.Call`.\n//! Generated by `tools/gen-tile-place.py`.\n#![allow(dead_code)]\n\n"
    for (name,n),hid in cons:
        h+="/// `WorldGen.%s` with %d argument(s).\npub const %s: i32 = %d;\n"%(name,n,hname(name,n).split('::')[1],hid)
    files[R+'h.rs']=h
    snd="".join('\t\tcase %d: return SoundID.%s;\n'%(i,n) for n,i in SOUNDS.items())
    cs=("using System;\nusing System.Reflection;\nusing Microsoft.Xna.Framework;\nusing Terraria.Audio;\nusing Terraria.ID;\n\nnamespace Terraria.PortDiag;\n\n"
        "// Plan 72, 10b-9c. GENERATED by tools/gen-tile-place.py: the managed helpers of the native `WorldGen.PlaceTile` (one `case` per call site, the ids of\n// `tile_place/h.rs`) and the sound styles of `KillTile_PlaySounds`. Each case calls the vanilla method with the vanilla arguments.\n"
        "internal static class TilePlaceHelpers\n{\n\tpublic static readonly int[] Outs = new int[2];\n\n"
        "\tprivate static object Priv(string name, params object[] args) => typeof(WorldGen).GetMethod(name, BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Static).Invoke(null, args);\n\n"
        "\tpublic static int Call(int id, int[] a)\n\t{\n\t\tswitch (id)\n\t\t{\n"+"\n".join(cases_cs())+"\n\t\tdefault: throw new InvalidOperationException(\"unknown tile place helper \" + id);\n\t\t}\n\t}\n\n"
        "\tpublic static LegacySoundStyle Style(int id)\n\t{\n\t\tswitch (id)\n\t\t{\n"+snd+"\t\tdefault: throw new InvalidOperationException(\"unknown sound style \" + id);\n\t\t}\n\t}\n}\n")
    files[root+'/csharp/common/PortDiag/TilePlaceHelpers.cs']=cs
    bad=0
    for f,t in files.items():
        if check:
            if open(f).read()!=t: print('DIFFERS',f); bad+=1
        else: open(f,'w').write(t)
    return bad
def cases_cs(): return csharp_helpers()
if __name__=='__main__':
    import os
    root=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    bad=write_all(root,'--check' in sys.argv)
    print('tile place generator: %d helpers, %d sounds%s'%(len(used_helpers),len(SOUNDS),', %d file(s) differ'%bad if bad else ''))
    sys.exit(1 if bad else 0)
