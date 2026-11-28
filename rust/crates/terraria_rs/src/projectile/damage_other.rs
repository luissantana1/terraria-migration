// ABI 26 P26-005: the rest of Projectile.Damage in Rust. CutTiles (pristine 15278-15420 with CutTilesAt and
// DelegateMethods.CutTiles' decisions; Utils.PlotTileLine/PlotLine walked here), Damage_TryUsingPowders (14788-14848),
// Damage_PVP (14639-14788) and Damage_EVP (14848-14979). Rust owns the decisions, the geometry, the arithmetic, the random-draw
// order (Main.rand through commands 1 and 5) and the projectile's own state (penetrate, playerImmune, ...). The managed game
// stays behind small host services 270-288 (the tile break and its net sync, NPC transforms, the player strike with its death
// reason and net sync, the player-side reactions) and presentation 1004 (SpawnHitVisuals on the local player).
// Locals live in `state.hit` (free outside the PvE hit); the player cursor is extra[7].
#![allow(unused_imports,unused_variables,clippy::all)]
use super::*;

pub const P26_DAMAGE_PACK:u16=270;
pub const P26_CUT_WHIP_POINTS:u16=271;
pub const P26_CUT_WHIP_POINT:u16=272;
pub const P26_CUT_TILE:u16=273;
pub const P26_POWDER:u16=274;
pub const P26_PVP_PACK:u16=275;
pub const P26_PVP_STATUS:u16=276;
pub const P26_PVP_ON_HIT:u16=277;
pub const P26_PVP_HURT:u16=278;
pub const P26_PVP_GHOST_HEAL:u16=279;
pub const P26_PVP_VAMPIRE_HEAL:u16=280;
pub const P26_PVP_NET:u16=281;
pub const P26_EVP_PACK:u16=282;
pub const P26_EVP_PARRY:u16=283;
pub const P26_EVP_HEAL_1091:u16=284;
pub const P26_EVP_BANNER:u16=285;
pub const P26_EVP_HURT:u16=286;
pub const P26_EVP_STATUS:u16=287;
pub const P26_EVP_TRAP:u16=288;
pub const P26_PRES_EVP_HIT_VISUALS:i32=1004;

// input.dmg_owner_bits (continues OB_* in damage_hit.rs)
pub const OB_DONT_HURT_NATURE:u32=8192;pub const OB_GHOST_HEAL:u32=16384;
// input.dmg_proj_sets (continues SET_*)
pub const SET_GRAVESTONE:u32=512;pub const SET_SKIP_EVP:u32=1024;pub const SET_GOLF_BALL:u32=2048;
// P26_EVP_PACK's int result: the local player's bits.
pub const LB_NO_AGGRO_SLIME:i32=1;pub const LB_SPACE_GUN:i32=2;pub const LB_RESIST_COLD:i32=4;pub const LB_DEAD_MANS:i32=8;

type S=ProjectileAiContextState;
type R=Result<Option<KillCommand>,i32>;

fn cmd(state:&mut S,kind:u16,next:u16)->KillCommand{state.phase=next;state.waiting=kind;p25_ai_command(kind)}
fn ctr(r:&ProjectileRecord)->(f32,f32){(r.position_x+(r.width/2)as f32,r.position_y+(r.height/2)as f32)}
fn pctr(p:&ProjectileAiPlayer)->(f32,f32){(p.position_x+(p.width/2)as f32,p.position_y+(p.height/2)as f32)}
fn prect(p:&ProjectileAiPlayer)->DRect{(p.position_x as i32,p.position_y as i32,p.width,p.height)}
fn add(a:(f32,f32),b:(f32,f32))->(f32,f32){(a.0+b.0,a.1+b.1)}
fn sub(a:(f32,f32),b:(f32,f32))->(f32,f32){(a.0-b.0,a.1-b.1)}
fn mul(a:(f32,f32),k:f32)->(f32,f32){(a.0*k,a.1*k)}
fn fb(v:i32)->f32{f32::from_bits(v as u32)}
fn bf(v:f32)->i32{v.to_bits()as i32}
fn net(state:&mut S){state.record.flags_0|=1<<12}

// ---------------------------------------------------------------- CutTiles

// Projectile.CanCutTiles (pristine 15409).
pub(super) fn can_cut_tiles(r:&ProjectileRecord,sets:u32)->bool{
    let(t,s)=(r.projectile_type,r.ai_style);
    if t==1041&&r.ai[0]<0.0{return false}
    !(matches!(s,45|137|92|105|106)||sets&SET_GOLF_BALL!=0||matches!(t,463|69|70|621|10|11|379|407|476|623|833|834|835|818|831|820|864|970|995|908|1020|1105|1040|1091)||(625..=628).contains(&t))
}

// Utils.PlotLine; `f` returns false to stop (the whole walk then returns false).
fn plot_line(mut x0:i32,mut y0:i32,mut x1:i32,mut y1:i32,jump:bool,f:&mut dyn FnMut(i32,i32)->Result<bool,i32>)->Result<bool,i32>{
    if x0==x1&&y0==y1{return f(x0,y0)}
    let steep=(y1-y0).abs()>(x1-x0).abs();
    if steep{std::mem::swap(&mut x0,&mut y0);std::mem::swap(&mut x1,&mut y1)}
    let num=(x1-x0).abs();let num2=(y1-y0).abs();let mut num3=num/2;let mut num4=y0;let num5=if x0<x1{1}else{-1};let num6=if y0<y1{1}else{-1};
    let mut i=x0;
    while i!=x1{
        if !(if steep{f(num4,i)?}else{f(i,num4)?}){return Ok(false)}
        num3-=num2;
        if num3<0{num4+=num6;if !jump&&!(if steep{f(num4,i)?}else{f(i,num4)?}){return Ok(false)}num3+=num}
        i+=num5;
    }
    Ok(true)
}
// Vector2D.ToTileCoordinates.
fn tile_of(x:f64,y:f64)->(i32,i32){((x as i32)>>4,(y as i32)>>4)}
// Utils.PlotTileLine's visit order (start/end/width as Vector2 converted to Vector2D), cut at the first cell that stops
// DelegateMethods.CutTiles (outside WorldGen.InWorld(x, y, 1) or a null tile; neither changes while tiles are cut).
pub(super) fn tile_line_cells(start:(f32,f32),end:(f32,f32),width:f32,max:(i32,i32))->Result<Vec<(i32,i32)>,i32>{
    let(sx,sy,ex,ey)=(start.0 as f64,start.1 as f64,end.0 as f64,end.1 as f64);let num=width as f64/2.0;
    let(vx,vy)=(ex-sx,ey-sy);let len=(vx*vx+vy*vy).sqrt();let(nx,ny)=(vx/len,vy/len);let(ox,oy)=(-ny*num,nx*num);
    let p1=tile_of(sx-ox,sy-oy);let p2=tile_of(sx+ox,sy+oy);let p3=tile_of(sx,sy);let p4=tile_of(ex,ey);
    let(min,maxo)=((p1.0-p3.0,p1.1-p3.1),(p2.0-p3.0,p2.1-p3.1));
    let mut out=Vec::new();
    plot_line(p3.0,p3.1,p4.0,p4.1,true,&mut |x,y|{
        plot_line(x.wrapping_add(min.0),y.wrapping_add(min.1),x.wrapping_add(maxo.0),y.wrapping_add(maxo.1),false,&mut |x,y|{
            if x<1||x>=max.0-1||y<1||y>=max.1-1{return Ok(false)}
            if crate::tile_grid::projectile_cut_cell(x,y)?.is_none(){return Ok(false)}
            if out.len()>=1<<20{return Err(-6)}out.push((x,y));Ok(true)})
    })?;
    Ok(out)
}
// WorldGen.CanCutTile (the context is not read).
fn can_cut_tile(x:i32,y:i32)->Result<bool,i32>{
    let Some(below)=crate::tile_grid::projectile_cut_cell(x,y+1)? else{return Ok(false)};
    let Some(here)=crate::tile_grid::projectile_cut_cell(x,y)? else{return Ok(false)};
    if here.2!=350&&!matches!(below.1,78|380|579){if here.1==254{return Ok(here.3>=144)}return Ok(true)}
    Ok(false)
}
fn cut_ignored(state:&S,t:u16)->bool{
    let trap=state.record.flags_0&(1<<30)!=0;!trap&&state.input.dmg_owner_bits&OB_DONT_HURT_NATURE!=0&&tile_flag(t,TILE_FLAG_CUT_IGNORE_NATURE)
}
// DelegateMethods.CutTiles' decision for a cell on a line (the cell exists: tile_line_cells checked it).
fn line_cell_cuts(state:&S,x:i32,y:i32)->Result<bool,i32>{
    let Some((_,t,_,_))=crate::tile_grid::projectile_cut_cell(x,y)? else{return Ok(false)};
    if !tile_flag(t,TILE_FLAG_CUT)||cut_ignored(state,t){return Ok(false)}
    can_cut_tile(x,y)
}
// CutTilesAt's decision for one cell.
fn box_cell_cuts(state:&S,x:i32,y:i32)->Result<bool,i32>{
    let Some((active,t,_,_))=crate::tile_grid::projectile_cut_cell(x,y)? else{return Ok(false)};
    if !active||cut_ignored(state,t){return Ok(false)}
    let r=&state.record;let mut flag=tile_flag(t,TILE_FLAG_CUT);
    if r.projectile_type==1052&&r.ai[0]==0.0{flag=flag||tree_trunk(t)||t==323}
    if r.projectile_type==1047&&t==231{flag=false}
    Ok(flag&&can_cut_tile(x,y)?)
}
// CutTilesAt's box as (x0, x1, y0, y1).
fn cut_box(state:&S,p:(f32,f32),w:i32,h:i32)->(i32,i32,i32,i32){
    let mut x0=(p.0/16.0)as i32;let mut x1=((p.0+w as f32)/16.0)as i32+1;let mut y0=(p.1/16.0)as i32;let mut y1=((p.1+h as f32)/16.0)as i32+1;
    if x0<0{x0=0}if x1>state.input.max_tiles_x{x1=state.input.max_tiles_x}if y0<0{y0=0}if y1>state.input.max_tiles_y{y1=state.input.max_tiles_y}(x0,x1,y0,y1)
}
// AI_019_Spears_GetExtensionHitbox for the owner (Main.player[owner]'s itemAnimation, itemAnimationMax and meleeSpeed).
pub(super) fn spear_extension(r:&ProjectileRecord,inp:&ProjectileAiContextInput)->Option<DRect>{
    let(anim,max)=(inp.dmg_item_animation,inp.dmg_item_animation_max);if anim<max/3{return None}
    let num=max/3;let num2=p25_remap(anim as f32,max as f32,num as f32,0.0,1.0);
    let(mut num4,num6)=match r.projectile_type{105=>(50.0f32,20.0f32),46=>(50.0,15.0),153=>(40.0,10.0),_=>return None};
    num4*=1.0/inp.dmg_melee_speed;let num7=10.0+num4*num2;let num8=10.0+num6*num2;
    let f=to_rotation(r.velocity_x,r.velocity_y);let c=add(ctr(r),mul(to_rotation_vector(f),num7));
    Some(r_centered(c,(num8,num8)))
}

// Cut steps (hit slots): op, cursor, whip index, whip count, whip point x/y bits, flag, extension box.
const CO:usize=0;const CC:usize=1;const CK:usize=2;const CN:usize=3;const CPX:usize=4;const CPY:usize=5;const CF:usize=6;const CEX:usize=7;
const OP_LINE:i32=1;const OP_WHIP_COUNT:i32=2;const OP_WHIP_POINT:i32=3;const OP_WHIP_LINE:i32=4;const OP_EXT_BOX:i32=5;const OP_POS_BOX:i32=6;const OP_DONE:i32=7;
// CutTiles' branch for the fixed lines (461/632/642, 756, 927, 802..., 611, 697/707, style 190/191).
fn fixed_line(r:&ProjectileRecord)->Option<((f32,f32),(f32,f32),f32)>{
    let t=r.projectile_type;let c=ctr(r);let vel=(r.velocity_x,r.velocity_y);let sc=r.scale;let pi=std::f32::consts::PI;
    if matches!(t,461|632|642){return Some((c,add(c,mul(vel,r.local_ai[1])),r.width as f32*sc))}
    None.or_else(||if t==756{Some((c,add(c,mul(mul(safe_normalize_or(vel.0,vel.1,(0.0,-1.0)),200.0),sc)),22.0*sc))}
        else if t==927{Some((c,add(c,mul(mul(safe_normalize_or(vel.0,vel.1,(1.0,0.0)),220.0),sc)),80.0*sc))}
        else if matches!(t,802|842|938|939|940|941|942|943|944|945|1127){let num=if t==1127{88.0}else{10.0};Some((c,add(c,mul(safe_normalize_or(vel.0,vel.1,(0.0,-1.0)),num)),10.0*sc))}
        else if t==611{Some((c,add(add(c,vel),mul(safe_normalize_or(vel.0,vel.1,(0.0,0.0)),48.0)),r.width as f32*sc))}
        else if t==697||t==707{let num2=if t==707{60.0}else{40.0};let sign=if vel.0>0.0{1.0}else if vel.0<0.0{-1.0}else{0.0};let f=r.rotation-pi/4.0*sign;let rv=to_rotation_vector(f);Some((add(c,mul(rv,0.0-num2)),add(c,mul(rv,num2)),r.width as f32*sc))}
        else if r.ai_style==190||r.ai_style==191{let v2=mul(mul(to_rotation_vector(r.rotation-pi/4.0),60.0),sc);let v3=mul(mul(to_rotation_vector(r.rotation+pi/4.0),60.0),sc);Some((add(c,v2),add(c,v3),60.0*sc))}
        else{None})
}
// Begin CutTiles (the caller checked Damage()'s condition and CanCutTiles); phase 20 walks it.
pub(super) fn cut_begin(state:&mut S){
    state.hit=[0;16];let r=state.record;let t=r.projectile_type;state.hit[CF]=1;
    if matches!(t,461|632|642){state.hit[CO]=OP_LINE}
    else if ps_whip(state){state.hit[CF]=0;state.hit[CO]=OP_WHIP_COUNT}
    else if fixed_line(&r).is_some(){if (r.ai_style==190||r.ai_style==191)&&!matches!(t,756|927|802|842|938|939|940|941|942|943|944|945|1127|611|697|707){state.hit[CF]=0}state.hit[CO]=OP_LINE}
    else if r.ai_style==19&&spear_extension(&r,&state.input).is_some(){state.hit[CO]=OP_EXT_BOX}
    else{state.hit[CO]=OP_POS_BOX}
    state.phase=20;
}
fn ps_whip(state:&S)->bool{state.input.dmg_proj_sets&SET_WHIP!=0&&!matches!(state.record.projectile_type,461|632|642)}
// The op after the current one finishes.
fn cut_next(state:&mut S){
    let op=state.hit[CO];state.hit[CC]=0;
    state.hit[CO]=match op{OP_WHIP_LINE=>{state.hit[CK]+=1;OP_WHIP_POINT}OP_LINE|OP_EXT_BOX|OP_WHIP_COUNT=>OP_POS_BOX,_=>OP_DONE};
    if state.hit[CO]==OP_WHIP_POINT&&state.hit[CK]>=state.hit[CN]{state.hit[CO]=OP_POS_BOX}
    if state.hit[CO]==OP_POS_BOX&&state.hit[CF]==0{state.hit[CO]=OP_DONE}
}
// One step of CutTiles: the next host command, or None when the walk is done.
pub(super) fn cut_step(state:&mut S,hv:&ProjectileSchedulerHostResult)->R{
    loop{
        match state.phase{
            21=>{state.hit[CN]=hv.int_value.max(0);state.hit[CK]=0;state.hit[CO]=if state.hit[CN]==0{OP_DONE}else{OP_WHIP_POINT};state.phase=20}
            22=>{state.hit[CPX]=bf(hv.float_value);state.hit[CPY]=hv.int_value;state.hit[CO]=OP_WHIP_LINE;state.hit[CC]=0;state.phase=20}
            23=>{state.phase=20}
            _=>{}
        }
        let r=state.record;let max=(state.input.max_tiles_x,state.input.max_tiles_y);
        match state.hit[CO]{
            OP_DONE=>return Ok(None),
            OP_WHIP_COUNT=>return Ok(Some(cmd(state,P26_CUT_WHIP_POINTS,21))),
            OP_WHIP_POINT=>{let k=state.hit[CK];let mut c=cmd(state,P26_CUT_WHIP_POINT,22);c.ints[0]=k;return Ok(Some(c))}
            OP_LINE|OP_WHIP_LINE=>{
                let(s,e,w)=if state.hit[CO]==OP_LINE{fixed_line(&r).ok_or(-4)?}else{let p=(fb(state.hit[CPX]),fb(state.hit[CPY]));let v=(r.width as f32*r.scale/2.0,0.0);(sub(p,v),add(p,v),r.height as f32*r.scale)};
                let cells=tile_line_cells(s,e,w,max)?;let mut k=state.hit[CC].max(0)as usize;
                while k<cells.len(){let(x,y)=cells[k];k+=1;if line_cell_cuts(state,x,y)?{state.hit[CC]=k as i32;let mut c=cmd(state,P26_CUT_TILE,23);c.ints[0]=x;c.ints[1]=y;return Ok(Some(c))}}
                cut_next(state);
            }
            OP_EXT_BOX|OP_POS_BOX=>{
                let(x0,x1,y0,y1)=if state.hit[CO]==OP_EXT_BOX{let b=spear_extension(&r,&state.input).ok_or(-4)?;cut_box(state,(b.0 as f32,b.1 as f32),b.2,b.3)}else{cut_box(state,(r.position_x,r.position_y),r.width,r.height)};
                let span=(y1-y0).max(0);let total=if x1>x0&&span>0{(x1-x0)*span}else{0};let mut k=state.hit[CC].max(0);
                while k<total{let(x,y)=(x0+k/span,y0+k%span);k+=1;if box_cell_cuts(state,x,y)?{state.hit[CC]=k;let mut c=cmd(state,P26_CUT_TILE,23);c.ints[0]=x;c.ints[1]=y;return Ok(Some(c))}}
                cut_next(state);
            }
            _=>return Err(-4),
        }
    }
}

// ---------------------------------------------------------------- Damage_TryUsingPowders

// Powder steps: hit[0] the NPC cursor. Service P26_POWDER(i, kind): 0 Transform(441), 1 the 687 → 683 transform with its
// smoke and unlock, 2 AttemptToConvertNPCToEvil(false), 3 AttemptToConvertNPCToEvil(true).
pub(super) fn powders_wanted(state:&S)->bool{let t=state.record.projectile_type;state.input.net_mode!=1&&matches!(t,10|11|463)}
pub(super) fn powder_step(state:&mut S,npcs:&[ProjectileAiNpc])->R{
    let t=state.record.projectile_type;let b=damage_rect(state);let mut i=state.hit[0].max(0)as usize;
    while i<NPC_SLOTS.min(npcs.len()){
        let n=npcs[i];i+=1;if n.active==0{continue}
        let hit=r_intersects(b,(n.position_x as i32,n.position_y as i32,n.width,n.height));if !hit{continue}
        let kind=if t==10{match n.projectile_type{534=>0,687=>1,_=>continue}}else if t==463{3}else{2};
        state.hit[0]=i as i32;let mut c=cmd(state,P26_POWDER,31);c.ints[0]=(i-1)as i32;c.ints[1]=kind;return Ok(Some(c));
    }
    Ok(None)
}

// ---------------------------------------------------------------- Main.DamageVar

// Hit slots for the strike: victim, damage, crit, return phase, DamageVar base/luck/first roll, hurt result, gravestone index,
// cooldown, the EvP local bits, the hostile scale.
const HV:usize=0;const HD:usize=1;const HCR:usize=2;const HRET:usize=3;const HBASE:usize=4;const HLUCK:usize=5;const HNUM:usize=6;const HOUT:usize=7;const HIDX:usize=8;const HCD:usize=9;const HLB:usize=10;const HSC:usize=11;const HDODGE:usize=12;
// Main.DamageVar(dmg, luck) into hit[HD], then `ret`.
fn dv_start(state:&mut S,dmg:f32,luck:f32,ret:u16)->R{
    if state.input.dmg_owner_bits&OB_NO_DAMAGE_VAR!=0{state.hit[HD]=dmg as i32;state.phase=ret;return Ok(None)}
    state.hit[HBASE]=bf(dmg);state.hit[HLUCK]=bf(luck);state.hit[HRET]=ret as i32;Ok(Some(rng_cmd(state,-15,16,600)))
}
fn dv_finish(state:&mut S,num:f32)->R{state.hit[HD]=(num as f64).round_ties_even()as i32;state.phase=state.hit[HRET]as u16;Ok(None)}
fn dv_step(state:&mut S,hv:&ProjectileSchedulerHostResult)->R{
    let base=fb(state.hit[HBASE]);let luck=fb(state.hit[HLUCK]);
    match state.phase{
        600=>{let num=base*(1.0+hv.int_value as f32*0.01);state.hit[HNUM]=bf(num);if luck!=0.0{state.phase=601;state.waiting=P25_AI_RNG_FLOAT;return Ok(Some(p25_ai_command(P25_AI_RNG_FLOAT)))}dv_finish(state,num)}
        601=>{let num=fb(state.hit[HNUM]);let pass=if luck>0.0{hv.float_value<luck}else{hv.float_value<0.0-luck};if pass{return Ok(Some(rng_cmd(state,-15,16,602)))}dv_finish(state,num)}
        602=>{let mut num=fb(state.hit[HNUM]);let num2=base*(1.0+hv.int_value as f32*0.01);if luck>0.0{if num2>num{num=num2}}else if num2<num{num=num2}dv_finish(state,num)}
        _=>Err(-4),
    }
}
// Projectile.IsDamageDodgeable.
fn dodgeable(r:&ProjectileRecord)->bool{let t=r.projectile_type;!(((871..=874).contains(&t)||t==919||(923..=924).contains(&t))&&r.damage==9999)}

// ---------------------------------------------------------------- Damage_PVP

// Start Damage_PVP (owner == myPlayer). players[myPlayer] (== the owner) was packed at P26_DAMAGE_PACK.
pub(super) fn pvp_begin(state:&mut S,players:&[ProjectileAiPlayer])->R{
    let my=state.input.my_player;let hostile=my>=0&&(my as usize)<players.len()&&players[my as usize].hostile!=0;
    if state.record.damage<=0||!hostile{state.phase=400;return Ok(None)}
    state.extra[7]=0;Ok(Some(cmd(state,P26_PVP_PACK,301)))
}
fn pvp_scan(state:&mut S,players:&[ProjectileAiPlayer])->R{
    let r=state.record;let my=state.input.my_player as usize;let me=players[my];let owner_hit_check=r.flags_0&(1<<22)!=0;let owner=damage_owner(state,players);
    let mut i=state.extra[7].max(0)as usize;
    while i<PLAYER_SLOTS.min(players.len()){
        let p=players[i];state.extra[7]=i as i32;
        if i as i32!=r.owner&&p.active!=0&&p.dead==0&&p.immune==0&&p.hostile!=0&&state.aux.player_immune[i]<=0&&!(me.team!=0&&me.team==p.team){
            let mut flag=!owner_hit_check;
            if owner_hit_check{if let Some(o)=owner{flag|=damage_can_hit_with_melee(&r,&o,(p.position_x,p.position_y),p.width,p.height,(state.input.max_tiles_x,state.input.max_tiles_y))?}}
            if flag{
                let t=prect(&p);let b=damage_rect(state);
                match damage_colliding(&r,&state.aux,owner,b,t,(state.input.max_tiles_x,state.input.max_tiles_y),&state.input)?{
                    Some(true)=>{state.hit=[0;16];state.hit[HV]=i as i32;state.phase=310;return Ok(None)}
                    Some(false)=>{}
                    None=>{let mut c=cmd(state,P26_DAMAGE_COLLIDING,302);c.ints[0]=b.0;c.ints[1]=b.1;c.ints[2]=b.2;c.ints[3]=b.3;c.ints[4]=t.0;c.ints[5]=t.1;c.ints[6]=t.2;c.ints[7]=t.3;return Ok(Some(c))}
                }
            }
        }
        i+=1;
    }
    state.phase=400;Ok(None)
}
fn pvp_cmd(state:&mut S,kind:u16,next:u16,a:i32,b:i32,c:i32,d:i32)->R{let i=state.hit[HV];let mut k=cmd(state,kind,next);k.ints[0]=i;k.ints[1]=a;k.ints[2]=b;k.ints[3]=c;k.ints[4]=d;Ok(Some(k))}
fn pvp_hit(state:&mut S,hv:&ProjectileSchedulerHostResult,players:&[ProjectileAiPlayer])->R{
    let i=state.hit[HV];if !(0..PLAYER_SLOTS as i32).contains(&i)||i as usize>=players.len(){return Err(-2)}
    let p=players[i as usize];let inp=state.input;
    loop{
        let r=state.record;let t=r.projectile_type;let s=r.ai_style;let bit=|b:u32|r.flags_0&(1<<b)!=0;let(hostile,friendly,melee,npc_proj)=(bit(6),bit(8),bit(24),bit(31));
        match state.phase{
            310=>{let pc=pctr(&p);let c=ctr(&r);
                if s==3&&inp.self_phaseblade==0{if r.ai[0]==0.0{state.record.velocity_x=0.0-r.velocity_x;state.record.velocity_y=0.0-r.velocity_y;net(state)}state.record.ai[0]=1.0}
                else if s==16||s==68{if state.record.time_left>3{state.record.time_left=3}state.record.direction=if pc.0<c.0{-1}else{1}}
                state.hit[HIDX]=if inp.dmg_proj_sets&SET_GRAVESTONE!=0{r.ai[0]as i32}else{r.owner};
                if t==41&&state.record.time_left>1{state.record.time_left=1}
                state.hit[HCR]=0;if melee{return Ok(Some(rng_cmd(state,1,101,311)))}state.phase=312}
            311=>{if hv.int_value<=inp.dmg_melee_crit{state.hit[HCR]=1}state.phase=312}
            312=>{let base=(r.damage as f32*fb(state.extra[4]))as i32;if let Some(c)=dv_start(state,base as f32,inp.dmg_luck,313)?{return Ok(Some(c))}}
            313=>{state.hit[HDODGE]=dodgeable(&r)as i32;
                if t==856&&r.owner>=0&&r.owner<255{let(a,b)=(r.position_x as i32,r.position_y as i32);if !crate::tile_grid::projectile_can_hit(a,b,r.width,r.height,inp.dmg_owner_position_x as i32,inp.dmg_owner_position_y as i32,inp.dmg_owner_width,inp.dmg_owner_height)?{state.hit[HD]=(state.hit[HD]as f64*0.75)as i32}}
                if (t==476||t==950)&&!npc_proj{state.record.direction=if pctr(&p).0<inp.dmg_owner_center_x{-1}else{1}}
                return pvp_cmd(state,P26_PVP_STATUS,314,0,0,0,0)}
            314=>return pvp_cmd(state,P26_PVP_ON_HIT,315,0,0,0,0),
            315=>{let(d,dir,cr,idx,dg)=(state.hit[HD],state.record.direction,state.hit[HCR],state.hit[HIDX],state.hit[HDODGE]);let mut k=pvp_cmd(state,P26_PVP_HURT,316,idx,d,dir,cr)?;if let Some(c)=k.as_mut(){c.ints[5]=dg}return Ok(k)}
            316=>{let num2=hv.int_value;state.hit[HOUT]=num2;if num2>0&&inp.dmg_owner_bits&OB_GHOST_HEAL!=0&&friendly&&!hostile{return pvp_cmd(state,P26_PVP_GHOST_HEAL,317,num2,0,0,0)}state.phase=317}
            317=>{let num2=state.hit[HOUT];if t==304&&num2>0{return pvp_cmd(state,P26_PVP_VAMPIRE_HEAL,318,num2,0,0,0)}state.phase=318}
            318=>{if (melee||inp.dmg_proj_sets&SET_WHIP!=0)&&inp.dmg_melee_enchant==7{
                    let pc=pctr(&p);state.phase=319;state.waiting=P25_AI_SPAWN;let mut k=p25_ai_command(P25_AI_SPAWN);k.ints[0]=289;k.ints[1]=0;k.ints[2]=r.owner;k.floats[0]=pc.0;k.floats[1]=pc.1;k.floats[2]=p.velocity_x;k.floats[3]=p.velocity_y;return Ok(Some(k))}
                state.phase=319}
            319=>{if inp.net_mode!=0{let(idx,d,dir,cr)=(state.hit[HIDX],state.hit[HD],state.record.direction,state.hit[HCR]);return pvp_cmd(state,P26_PVP_NET,320,idx,d,dir,cr)}state.phase=320}
            320=>{state.aux.player_immune[i as usize]=40;
                if state.record.penetrate>0{state.record.penetrate-=1;if state.record.penetrate==0{state.phase=400;return Ok(None)}}
                if s==7{state.record.ai[0]=1.0;state.record.damage=0;net(state)}else if s==13||s==69{state.record.ai[0]=1.0;net(state)}
                state.extra[7]=i+1;state.phase=301;return Ok(None)}
            600..=602=>{if let Some(c)=dv_step(state,hv)?{return Ok(Some(c))}}
            _=>return Err(-4),
        }
    }
}

// ---------------------------------------------------------------- Damage_EVP

pub(super) fn evp_begin(state:&mut S)->R{
    let r=state.record;let inp=state.input;let hostile=r.flags_0&(1<<6)!=0;
    if inp.net_mode==2||!hostile||inp.my_player>=255||inp.my_player<0||r.damage<=0||inp.dmg_proj_sets&SET_SKIP_EVP!=0{state.phase=11;return Ok(None)}
    state.hit=[0;16];state.hit[HV]=inp.my_player;Ok(Some(cmd(state,P26_EVP_PACK,401)))
}
fn evp_cmd(state:&mut S,kind:u16,next:u16,a:i32,b:i32,c:i32,d:i32,e:i32)->R{let i=state.hit[HV];let mut k=cmd(state,kind,next);k.ints[0]=i;k.ints[1]=a;k.ints[2]=b;k.ints[3]=c;k.ints[4]=d;k.ints[5]=e;Ok(Some(k))}
fn evp_step(state:&mut S,hv:&ProjectileSchedulerHostResult,players:&[ProjectileAiPlayer])->R{
    let my=state.hit[HV];if !(0..PLAYER_SLOTS as i32).contains(&my)||my as usize>=players.len(){return Err(-2)}
    let p=players[my as usize];let inp=state.input;
    loop{
        let r=state.record;let t=r.projectile_type;let bit=|b:u32|r.flags_0&(1<<b)!=0;let(reflected,cold,trap)=(bit(7),bit(27),bit(30));
        match state.phase{
            401=>{state.hit[HLB]=hv.int_value;state.hit[HSC]=bf(hv.float_value);
                let num=if matches!(t,452|454|455|462|871|872|873|874|919|923|924){1}else{-1};state.hit[HCD]=num;
                let mut flag=p.active!=0&&p.dead==0&&(p.immune==0||num!=-1);
                if flag&&t==281{flag=r.ai[1]-1.0==my as f32}
                if inp.good_world!=0&&t==281{flag=true}
                if t==1073&&state.hit[HLB]&LB_NO_AGGRO_SLIME!=0{flag=false}
                if t==1078&&state.hit[HLB]&LB_SPACE_GUN!=0{flag=false}
                if !flag{state.phase=11;return Ok(None)}
                let b=damage_rect(state);let tr=prect(&p);let owner=damage_owner(state,players);
                match damage_colliding(&r,&state.aux,owner,b,tr,(inp.max_tiles_x,inp.max_tiles_y),&inp)?{
                    Some(true)=>state.phase=403,Some(false)=>{state.phase=11;return Ok(None)}
                    None=>{let mut c=cmd(state,P26_DAMAGE_COLLIDING,402);c.ints[0]=b.0;c.ints[1]=b.1;c.ints[2]=b.2;c.ints[3]=b.3;c.ints[4]=tr.0;c.ints[5]=tr.1;c.ints[6]=tr.2;c.ints[7]=tr.3;return Ok(Some(c))}
                }}
            402=>{if hv.bool_value==0{state.phase=11;return Ok(None)}state.phase=403}
            403=>{let c=ctr(&r);state.hit[HIDX]=if pctr(&p).0<c.0{-1}else{1};return evp_cmd(state,P26_EVP_PARRY,404,0,0,0,0,0)}
            404=>{state.hit[HCR]=(hv.bool_value!=0)as i32;if t==1091&&inp.dmg_owner_bits&OB_LIGHTNING_SEEDS!=0{state.hit[HCR]=1;return evp_cmd(state,P26_EVP_HEAL_1091,405,0,0,0,0,0)}state.phase=405}
            405=>{if state.hit[HCR]!=0{state.phase=420;continue}
                state.phase=406;state.waiting=P25_AI_PRESENTATION;let mut k=p25_ai_command(P25_AI_PRESENTATION);k.ints[0]=P26_PRES_EVP_HIT_VISUALS;k.ints[1]=my;return Ok(Some(k))}
            406=>{if let Some(c)=dv_start(state,r.damage as f32,0.0-inp.dmg_luck,407)?{return Ok(Some(c))}}
            407=>{let bid=r.banner_id;return evp_cmd(state,P26_EVP_BANNER,408,bid,0,0,0,0)}
            408=>{let mut num3=state.hit[HD];if hv.bool_value!=0{num3=(num3 as f32*hv.float_value)as i32}
                if state.hit[HLB]&LB_RESIST_COLD!=0&&cold{num3=(num3 as f32*0.7)as i32}
                if !reflected{num3=(num3 as f32*fb(state.hit[HSC]))as i32}
                num3*=2;
                if state.hit[HLB]&LB_DEAD_MANS!=0&&trap{num3=(num3 as f32*0.5)as i32;num3=num3.min(300)}
                let num5=num3;
                if t==961{if state.record.penetrate==1{state.record.damage=0;state.record.penetrate=-1}else{state.record.damage=(state.record.damage as f64*0.7)as i32}}
                let dg=dodgeable(&state.record)as i32;let idx=if inp.dmg_proj_sets&SET_GRAVESTONE!=0{r.ai[0]as i32}else{-1};
                let(dir,cd)=(state.hit[HIDX],state.hit[HCD]);return evp_cmd(state,P26_EVP_HURT,409,idx,num5,dir,cd,dg)}
            409=>{let dead=hv.bool_value!=0;state.hit[HOUT]=dead as i32;if hv.int_value!=0&&!dead{return evp_cmd(state,P26_EVP_STATUS,410,0,0,0,0,0)}state.phase=410}
            410=>{if trap{let d=state.hit[HOUT];return evp_cmd(state,P26_EVP_TRAP,420,d,0,0,0,0)}state.phase=420}
            420=>{let rr=&mut state.record;if t==435||t==682{rr.penetrate-=1}if t==436{rr.penetrate-=1}if t==681{rr.time_left=0}if t==437{rr.penetrate-=1}state.phase=11;return Ok(None)}
            600..=602=>{if let Some(c)=dv_step(state,hv)?{return Ok(Some(c))}}
            _=>return Err(-4),
        }
    }
}

// The PvP/EvP part of the damage pump (phases 300-420, 600-602 inside a strike).
pub(super) fn other_advance(state:&mut S,hv:&ProjectileSchedulerHostResult,players:&[ProjectileAiPlayer])->R{
    let mut h=*hv;
    loop{
        let phase=state.phase;
        let out=match phase{
            300=>pvp_begin(state,players)?,
            301=>pvp_scan(state,players)?,
            302=>{if h.bool_value!=0{state.hit=[0;16];state.hit[HV]=state.extra[7];state.phase=310}else{state.extra[7]+=1;state.phase=301}None}
            310..=320=>pvp_hit(state,&h,players)?,
            400=>evp_begin(state)?,
            401..=420=>evp_step(state,&h,players)?,
            600..=602=>{if (310..=320).contains(&(state.hit[HRET]as u16)){pvp_hit(state,&h,players)?}else{evp_step(state,&h,players)?}}
            _=>return Ok(None),
        };
        h=ProjectileSchedulerHostResult::default();
        if out.is_some(){return Ok(out)}
        if state.phase==11{return Ok(None)}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Utils.PlotLine's visit order (jump and no-jump) on a shallow line.
    #[test]
    fn plot_line_matches_pristine_order(){
        let mut v=Vec::new();plot_line(0,0,4,2,true,&mut |x,y|{v.push((x,y));Ok(true)}).unwrap();assert_eq!(v,vec![(0,0),(1,0),(2,1),(3,1)]);
        let mut w=Vec::new();plot_line(0,0,4,2,false,&mut |x,y|{w.push((x,y));Ok(true)}).unwrap();assert_eq!(w,vec![(0,0),(1,0),(1,1),(2,1),(3,1),(3,2)]);
        let mut z=Vec::new();plot_line(3,3,3,3,true,&mut |x,y|{z.push((x,y));Ok(true)}).unwrap();assert_eq!(z,vec![(3,3)]);
    }
    #[test]
    fn spear_extension_box(){
        let r=ProjectileRecord{projectile_type:46,position_x:100.0,position_y:100.0,width:18,height:18,velocity_x:1.0,..ProjectileRecord::default()};
        let mut inp=ProjectileAiContextInput{dmg_item_animation:30,dmg_item_animation_max:30,dmg_melee_speed:1.0,..ProjectileAiContextInput::default()};
        assert_eq!(spear_extension(&r,&inp),Some((114,104,10,10)));inp.dmg_item_animation=5;assert_eq!(spear_extension(&r,&inp),None);
        let golf=ProjectileRecord{projectile_type:721,..ProjectileRecord::default()};assert!(!can_cut_tiles(&golf,SET_GOLF_BALL));assert!(can_cut_tiles(&r,0));
    }
    // An arrow from player 0 crosses hostile player 1: one native PvP strike, then the arrow's last penetrate ends the loop.
    #[test]
    fn arrow_pvp_strike_walks_the_native_pipeline(){
        let mut players=vec![ProjectileAiPlayer::default();PLAYER_SLOTS];
        players[0]=ProjectileAiPlayer{active:1,hostile:1,position_x:0.0,position_y:0.0,width:20,height:42,..ProjectileAiPlayer::default()};
        players[1]=ProjectileAiPlayer{active:1,hostile:1,position_x:100.0,position_y:90.0,width:20,height:42,..ProjectileAiPlayer::default()};
        let npcs=vec![ProjectileAiNpc::default();NPC_SLOTS];
        let flags=(1u32<<1)|(1<<8)|(1<<25)|(1<<15)|(1<<14);
        let record=ProjectileRecord{active:1,projectile_type:1,ai_style:1,owner:0,damage:10,knock_back:2.0,penetrate:1,max_penetrate:1,position_x:100.0,position_y:100.0,width:10,height:10,velocity_x:5.0,direction:1,flags_0:flags,..ProjectileRecord::default()};
        let mut state=ProjectileAiContextState{version:1,input:ProjectileAiContextInput{my_player:0,net_mode:0,max_tiles_x:100,max_tiles_y:100,..ProjectileAiContextInput::default()},record,..ProjectileAiContextState::default()};
        let mut kinds=Vec::new();let mut cmd=projectile_damage_advance(&mut state,None,&players,&npcs).unwrap();let mut hurt=None;
        for _ in 0..64{
            let kind=cmd.kind;if kind==0{break}kinds.push(kind);
            let mut h=ProjectileSchedulerHostResult::default();
            match cmd.kind{P25_AI_RNG_RANGE=>h.int_value=0,P26_PVP_HURT=>{hurt=Some((cmd.ints[0],cmd.ints[1],cmd.ints[2],cmd.ints[3],cmd.ints[4],cmd.ints[5]));h.int_value=10}_=>{}}
            cmd=projectile_damage_advance(&mut state,Some(h),&players,&npcs).unwrap();
        }
        let last=cmd.kind;assert_eq!(last,0);
        assert_eq!(kinds,vec![P26_DAMAGE_PACK,P26_PVP_PACK,P25_AI_RNG_RANGE,P26_PVP_STATUS,P26_PVP_ON_HIT,P26_PVP_HURT]);
        assert_eq!(hurt,Some((1,0,10,1,0,1)));
        let r=state.record;let aux=state.aux;let(pen,imm)=(r.penetrate,aux.player_immune[1]);assert_eq!((pen,imm),(0,40));
    }
}
