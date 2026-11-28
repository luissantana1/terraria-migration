// P27-010: the projectile gameplay decisions that plan 53 listed as still made in managed code, ported into the native
// pumps. Rust owns the decision, the arithmetic and the random-draw order; the host keeps only what needs the managed game
// (spawns, sounds/dusts, other entities, world effects). The helpers here are shared by the style pumps in projectile.rs.
//
// New host commands (kinds 430-479) and presentations (kind 3, ids 1250-1299), answered by
// csharp/common/PortDiag/ProjectileManagedPorts.cs:
// - 430 a spawn with every NewProjectile argument: Ints type, damage, owner, timeLeft (-1 keeps the default), netUpdate;
//   Floats position, velocity, knockback, ai[0], ai[1], ai[2].
// - 431 653's scream cooldown (Projectile._CompanionCubeScreamCooldown, private static state): Ints owner, 1 when the lava
//   counter is full (the cooldown check, its reset and the Next(10) scream sound).
// - 432 Player.CheckMana(held item's mana, pay: true) for the owner (BoolValue).
// - 433 Medusa's 536 child (ai[0] = the head's key): Ints[0] >= 0 strikes that NPC (Center on it, Ints[1] damage, Damage(),
//   back); -1 a plain spawn. Floats position and velocity.
// - 434 WorldGen.KillTile_DropItems(Ints x, y) (the axe fairy's shake drop).
// - 435 the Digtoise's world facts: RemoteClient.CheckSection on a server, else IsTileLoaded (IntValue bit 2 unloaded), and
//   the owner petting it (bit 4).
// - 436 one Digtoise dig cell: PickTile_DetermineDamage and, when it does damage, PickTile (Ints x, y, power, asIf;
//   BoolValue it did damage).
// - 437 (damage pump) pack the peer table (trs_projectile_set_damage_peers) for the flail sibling check (was 236).
// - 438 the owner's PlayerIntentionGuesser for the pirate pals (style 67's TryAssigningHelp): FloatValue the intention
//   (0 none, 1 HarvestTrees, 2 HarvestTreasure, 3 other), IntValue the SmartCursorHelper focus (x << 16 | y, or -1),
//   BoolValue PlayerActiveActionTimeLeft > 0.
// - 439 AI_Sentries_HeavySlingReposition (player geometry, as host 55's held-out placement) and tileCollide = false for the
//   carried style 197 turret, returning the projectile.
// - 440 RainbowBoulder_PerformSmartBounce (1047; ore-finder tile data and Utils.GetChaseResults stay managed), returning
//   the projectile.
// - 441 a spray's buff (Ints[0] 0 NPC.AddBuff / 1 ApplyBuffTo a player, Ints[1] index, [2] buff, [3] time), 442
//   WorldGen.TryToggleLight (Ints x, y, on), 443 the 1042 biome-torch restyle of a torch cell (x, y; TorchID and the owner's
//   BiomeTorchPlaceStyle stay managed).
// - presentation 1255: 1047's light trail; 1256: its ShimmerBlock particle (NextVector2CircularEdge draws).
// - presentation 1252: 644's DoRainbowCrystalStaffExplosion; 1253: the pirate pal's CattivaHit particle (Floats the point);
//   1254: AI_197_HandleTileCollision's presentation (Collision.HitTiles, the sounds, 1025's dusts and gores).
// - presentation 1250: style 169's recoil sound and two dusts (their draws), before the native circular-edge kick.
// - presentation 1251: the axe fairy's shake (KillTile_MakeTileDust and KillTile_PlaySounds at Ints[1], Ints[2]).
// Tile flag 16: TileID.Sets.IsShakeable.
#![allow(unused_imports,unused_variables,clippy::all)]
use super::*;

pub(super) const P27_AI_SPAWN_FULL:u16=430;
pub(super) const P27_AI_CUBE_COOLDOWN:u16=431;
pub(super) const P27_AI_CHECK_MANA:u16=432;
pub(super) const P27_AI_MEDUSA_CHILD:u16=433;
pub(super) const P27_AI_TILE_DROP:u16=434;
pub(super) const P27_AI_PAL_WORLD:u16=435;
pub(super) const P27_AI_PAL_PICK:u16=436;
pub(super) const P27_DAMAGE_PACK_PEERS:u16=437;
pub(super) const P27_AI_PAL_INTENTION:u16=438;
pub(super) const P27_AI_SENTRY_REPOSITION:u16=439;
pub(super) const P27_AI_RAINBOW_BOUNCE:u16=440;
pub(super) const P27_AI_SPRAY_BUFF:u16=441;
pub(super) const P27_AI_SPRAY_LIGHT:u16=442;
pub(super) const P27_AI_SPRAY_TORCH:u16=443;

// UnifiedRandom.NextDouble from a raw Next() answer (host command 184).
pub(super) fn raw_sample(v:i32)->f64{v as f64*4.656612875245797E-10}

// A spawn through host command 430.
pub(super) fn spawn_full(ty:i32,damage:i32,owner:i32,at:(f32,f32),v:(f32,f32),kb:f32,ai:[f32;3],time_left:i32,net_update:bool)->KillCommand{
    let mut c=p25_ai_command(P27_AI_SPAWN_FULL);c.ints[0]=ty;c.ints[1]=damage;c.ints[2]=owner;c.ints[3]=time_left;c.ints[4]=net_update as i32;
    c.floats[0]=at.0;c.floats[1]=at.1;c.floats[2]=v.0;c.floats[3]=v.1;c.floats[4]=kb;c.floats[5]=ai[0];c.floats[6]=ai[1];c.floats[7]=ai[2];c
}

// UnifiedRandom.NextVector2CircularEdge(w, h) from one NextFloat answer.
pub(super) fn circular_edge(f:f32,w:f32,h:f32)->(f32,f32){let a=0.0f32+std::f32::consts::PI*2.0*f;let(x,y)=((a as f64).cos()as f32,(a as f64).sin()as f32);(x*w,y*h)}

// Style 124, 957's floor probe (pristine AI_124 type 957): five cells down from the Center, the first four open and the
// fifth WorldGen.SolidTileAllowBottomSlope.
pub(super) fn glommer_rests(r:&ProjectileRecord,max_x:i32,max_y:i32)->Result<bool,i32>{
    let(cx,cy)=entity_center(r.position_x,r.position_y,r.width,r.height);let fx=cx as i32/16;let mut fy=cy as i32/16;
    for k in 0..5{if fx<0||fx>=max_x||fy<0||fy>=max_y{return Ok(false)}let solid=crate::tile_grid::projectile_worldgen_solid(crate::tile_grid::WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE,fx,fy)?;
        if (k==4&&!solid)||(k<4&&solid){return Ok(false)}fy+=1}
    Ok(true)
}

// Style 67, 653's lava counter (localAI[0], clamped to 0..20): Framing.GetTileSafely(Center) holding lava.
pub(super) fn cube_lava_step(r:&mut ProjectileRecord)->Result<bool,i32>{
    let(cx,cy)=entity_center(r.position_x,r.position_y,r.width,r.height);let(_,liquid,kind)=crate::tile_grid::projectile_tile_liquid((cx/16.0)as i32,(cy/16.0)as i32)?;
    if liquid>0&&kind==1{r.local_ai[0]+=1.0}else{r.local_ai[0]-=1.0}r.local_ai[0]=r.local_ai[0].max(0.0).min(20.0);Ok(r.local_ai[0]>=20.0)
}

// Style 87 (pristine AI_087): another live projectile of the same type and owner with more timeLeft.
pub(super) fn has_longer_duplicate(peers:&[ProjectileAiContextPeer],me:i32,ty:i32,owner:i32,time_left:i32)->Result<bool,i32>{
    if peers.len()<1000{return Err(-4)}
    Ok(peers.iter().take(1000).enumerate().any(|(i,q)|q.active!=0&&i as i32!=me&&q.projectile_type==ty&&q.owner==owner&&q.time_left>time_left))
}

// Style 144, the axe fairy 1050 (pristine AI_144): from the Center's tile, up to 12 cells along `direction` to the first
// active tile that is TileID.Sets.IsShakeable (tile flag 16) or WorldGen.SolidTile; (found, x, y) with pristine's step back.
pub(super) fn axe_fairy_search(r:&ProjectileRecord,max_x:i32,max_y:i32)->Result<(bool,i32,i32),i32>{
    let dir=r.direction;let(cx,cy)=entity_center(r.position_x,r.position_y,r.width,r.height);let(mut x,y)=((cx as i32)>>4,(cy as i32)>>4);let mut left=12;let mut shake=false;
    while !shake&&left>0&&x>=0&&y>=0&&x<max_x&&y<max_y{
        let Some((active,ty,_))=crate::tile_grid::projectile_tile_cell(x,y)?else{break};
        if active{shake=tile_flag(ty,16);if shake||crate::tile_grid::projectile_worldgen_solid_tile(x,y)?{break}}
        left-=1;x+=dir}
    if left==0{x-=dir}
    Ok((shake,x,y))
}

// Style 100, Medusa 535 (pristine AI_100_Medusa): NPCs within 320 of the head's Center that CanBeChasedBy it (packed
// `chaseable`) and that Collision.CanHitLine reaches from `from` (a 0x0 box), sorted by distance (List.Sort with the
// distance comparer; ties keep index order here). `any` stops at the first one.
pub(super) fn medusa_targets(r:&ProjectileRecord,npcs:&[ProjectileAiNpc],from:(f32,f32),max_x:i32,max_y:i32,any:bool)->Result<Vec<i32>,i32>{
    let(cx,cy)=entity_center(r.position_x,r.position_y,r.width,r.height);let mut out:Vec<(i32,f32)>=Vec::new();
    for(i,n)in npcs.iter().enumerate().take(NPC_SLOTS){if n.active==0||n.chaseable==0{continue}
        let(nx,ny)=entity_center(n.position_x,n.position_y,n.width,n.height);let(dx,dy)=(nx-cx,ny-cy);let d=((dx*dx+dy*dy)as f64).sqrt()as f32;
        if d<320.0&&crate::tile_grid::projectile_can_hit_line(n.position_x,n.position_y,n.width,n.height,from.0,from.1,0,0,max_x,max_y)?{out.push((i as i32,d));if any{break}}}
    out.sort_by(|a,b|a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));Ok(out.into_iter().map(|(i,_)|i).collect())
}

// Style 204, the Digtoise (pristine AI_204_Digtoise): the tile under the shell, (Bottom + (0, -15)).ToTileCoordinates().
fn pal_anchor(r:&ProjectileRecord)->(i32,i32){let(bx,by)=(r.position_x+(r.width/2)as f32,r.position_y+r.height as f32);((bx as i32)>>4,((by-15.0)as i32)>>4)}
fn solid3(x:i32,y:i32)->Result<bool,i32>{crate::tile_grid::projectile_worldgen_solid(crate::tile_grid::WG_SOLID_TILE_3,x,y)}

// The probes (bits 0 nothing ahead, 1 wall ahead, 2 floor below).
pub(super) fn pal_probe(r:&ProjectileRecord,side:i32,down:bool)->Result<i32,i32>{
    let mut bits=0;let at=pal_anchor(r);
    if side!=0{let(bx,by)=(r.position_x+(r.width/2)as f32,r.position_y+r.height as f32);let ax=((bx+(r.width*side)as f32/2.0+(side*2)as f32)as i32)>>4;let ay=((by+2.0)as i32)>>4;
        if !solid3(ax,ay)?&&!solid3(ax+side,ay)?{bits|=1}
        let col=at.0+side*2;for k in at.1-2..=at.1{if solid3(col,k)?{bits|=2}}}
    if down{for l in at.0-1..=at.0+1{if solid3(l,at.1+1)?{bits|=4}}}
    Ok(bits)
}

// The dig's candidate cells in pristine order: the row below (when digging down), then the column ahead (when sideways).
pub(super) fn pal_dig_cells(r:&ProjectileRecord,side:i32,down:bool)->Result<Vec<(i32,i32)>,i32>{
    let at=pal_anchor(r);let mut out=Vec::new();
    if down{let row=at.1+1;for x in at.0-1..=at.0+1{if solid3(x,row)?{out.push((x,row))}}}
    if side!=0{let col=at.0+side*2;for y in at.1-2..=at.1{if solid3(col,y)?{out.push((col,y))}}}
    Ok(out)
}

// The damage pump's peer table (host 437 packs it through trs_projectile_set_damage_peers when Rust asks).
static DAMAGE_PEERS:std::sync::Mutex<Vec<ProjectileAiContextPeer>>=std::sync::Mutex::new(Vec::new());
#[no_mangle]pub extern "C" fn trs_projectile_set_damage_peers(peers:*const ProjectileAiContextPeer,count:i32)->i32{
    if crate::ffi_slice::is_bad(peers,count){return -1}if peers.is_null()||count<=0{return -1}let peers=unsafe{crate::ffi_slice::slice(peers,count as usize)};
    *DAMAGE_PEERS.lock().unwrap_or_else(|e|e.into_inner())=peers.to_vec();0
}
// Damage(): a flail (26 or 35) in its throw doubles nothing when the owner has the other flail out (pristine Damage's
// sibling check): another live projectile of the owner's, of type 35 or 26 and not this type.
pub(super) fn flail_sibling(r:&ProjectileRecord)->Result<bool,i32>{
    let peers=DAMAGE_PEERS.lock().unwrap_or_else(|e|e.into_inner());if peers.len()<1000{return Err(-4)}
    Ok(peers.iter().take(1000).any(|q|q.active!=0&&q.projectile_type!=r.projectile_type&&q.owner==r.owner&&(q.projectile_type==35||q.projectile_type==26)))
}

// Style 67, the storm tiger's special attack (pristine AI_067_TigerSpecialAttack): the NPCs chaseable by it whose hitbox
// meets the 1600x800 box around the owner, the one nearest the owner (n2) and the one nearest the tiger (n3); -1 if none.
fn rect_meets(a:(i32,i32,i32,i32),b:(i32,i32,i32,i32))->bool{a.0<b.0+b.2&&b.0<a.0+a.2&&a.1<b.1+b.3&&b.1<a.1+a.3}
fn centered_rect(c:(f32,f32),w:f32,h:f32)->(i32,i32,i32,i32){((c.0-w/2.0)as i32,(c.1-h/2.0)as i32,w as i32,h as i32)}
fn vdist(a:(f32,f32),b:(f32,f32))->f32{let(dx,dy)=(a.0-b.0,a.1-b.1);((dx*dx+dy*dy)as f64).sqrt()as f32}
fn npc_center(n:&ProjectileAiNpc)->(f32,f32){entity_center(n.position_x,n.position_y,n.width,n.height)}
pub(super) fn tiger_candidates(r:&ProjectileRecord,owner:&ProjectileAiPlayer,npcs:&[ProjectileAiNpc])->(Vec<i32>,i32,i32){
    let oc=(owner.center_x,owner.center_y);let area=centered_rect(oc,1600.0,800.0);
    let list:Vec<i32>=npcs.iter().enumerate().take(NPC_SLOTS).filter(|(_,n)|n.active!=0&&n.chaseable!=0&&rect_meets((n.position_x as i32,n.position_y as i32,n.width,n.height),area)).map(|(i,_)|i as i32).collect();
    if list.is_empty(){return(list,-1,-1)}
    let c=|i:i32|npc_center(&npcs[i as usize]);let mut n2=list[0];for &j in &list[1..]{if vdist(c(n2),oc)>vdist(c(j),oc){n2=j}}
    let rest:Vec<i32>=list.iter().copied().filter(|&i|i!=n2).collect();let me=entity_center(r.position_x,r.position_y,r.width,r.height);let mut n3=-1;
    if !rest.is_empty(){n3=rest[0];for &k in &rest[1..]{if vdist(me,c(n3))>vdist(me,c(k)){n3=k}}}
    (list,n2,n3)
}
// The chain's points: n3's Center, each pick's Center plus velocity * 4 * (k + 1), n2's Center, and the owner's Center when
// the last point is inside tiles.
pub(super) fn tiger_points(r:&ProjectileRecord,owner:&ProjectileAiPlayer,npcs:&[ProjectileAiNpc],n2:i32,n3:i32,picks:&[i32],max_x:i32,max_y:i32)->Result<Vec<(f32,f32)>,i32>{
    let mut out=Vec::new();if n3>=0{out.push(npc_center(&npcs[n3 as usize]))}
    for(k,&i)in picks.iter().enumerate(){let n=&npcs[i as usize];let c=npc_center(n);let s=(k as i32+1)as f32;out.push((c.0+n.velocity_x*4.0*s,c.1+n.velocity_y*4.0*s))}
    if n2>=0{out.push(npc_center(&npcs[n2 as usize]))}
    if let Some(&last)=out.last(){if crate::tile_grid::projectile_solid_collision(last.0-r.width as f32/2.0,last.1-r.height as f32/2.0,r.width,r.height,max_x,max_y)?{out.push((owner.center_x,owner.center_y))}}
    Ok(out)
}

impl KillCommand{
    // A command with Ints[0..2] = (a, b) (Next(a, b) for P25_AI_RNG_RANGE).
    pub(super) fn with_range(mut self,a:i32,b:i32)->Self{self.ints[0]=a;self.ints[1]=b;self}
}

// Style 124, the tentacle 650 (pristine AI_124 type 650): Main.IsTileSpelunkable on an active cell (tile flag 32 is
// Main.tileSpelunker; 185/186 by frame).
pub(super) fn tentacle_spelunkable(x:i32,y:i32)->Result<bool,i32>{
    let Some(c)=crate::tile_grid::projectile_golf_cell(x,y)?else{return Ok(false)};if !c.active{return Ok(false)}
    if tile_flag(c.tile_type,32){return Ok(true)}let fx=crate::tile_grid::projectile_cut_cell(x,y)?.map(|v|v.3).unwrap_or(0);
    Ok((c.tile_type==185&&c.frame_y==18&&fx>=576&&fx<=882)||(c.tile_type==186&&fx>=864&&fx<=1170))
}

// The eye: the look target (moving owner, nearest foe within 500, nearest friendly within 300 while still, the search
// target, or the owner's facing), the openness and the pupil, written to localAI[0]/[1]. Returns the search-mode dust
// position when pristine rolls Next(10) for it.
pub(super) fn tentacle_eye(r:&ProjectileRecord,owner:&ProjectileAiPlayer,npcs:&[ProjectileAiNpc])->(ProjectileRecord,Option<(f32,f32)>){
    let mut r=*r;let two_pi=std::f32::consts::PI*2.0;let pi=std::f32::consts::PI;
    let look=r.local_ai[0]%two_pi-pi;let mut open={let x=r.local_ai[1]as f64;(x-x.round_ties_even())as f32};if open<0.0{open+=1.0}let mut pupil=(r.local_ai[1]as f64).floor()as f32;
    let max=0.999f32;let mut aim=0.0f32;let mut mode=0;let mut amount=0.1f32;let moving=(owner.velocity_x*owner.velocity_x+owner.velocity_y*owner.velocity_y).sqrt()>3.0;
    let(cx,cy)=entity_center(r.position_x,r.position_y,r.width,r.height);let(mut foe,mut friend)=(-1i32,-1i32);let(mut friend_range,mut foe_range)=(300.0f32,500.0f32);
    for(i,n)in npcs.iter().enumerate().take(NPC_SLOTS){if n.active==0||n.raw_chaseable==0||n.dont_take_damage!=0||n.immortal!=0{continue}
        let(nx,ny)=entity_center(n.position_x,n.position_y,n.width,n.height);let d=(((nx-cx)*(nx-cx)+(ny-cy)*(ny-cy))as f64).sqrt()as f32;
        if n.friendly!=0||n.life_max<=5{if d<friend_range&&!moving{friend_range=d;friend=i as i32}}else if d<foe_range{foe_range=d;foe=i as i32}}
    let sign=|v:f32|if v>0.0{1.0}else if v<0.0{-1.0}else{0.0};let angle_to=|x:f32,y:f32|((y-cy)as f64).atan2((x-cx)as f64)as f32;let mut dust=None;
    if moving{aim=angle_to(cx+owner.velocity_x,cy+owner.velocity_y);mode=1;open=(open+0.05).max(0.0).min(max);pupil+=sign(-10.0-pupil)}
    else if foe!=-1{let n=&npcs[foe as usize];let c=entity_center(n.position_x,n.position_y,n.width,n.height);aim=angle_to(c.0,c.1);mode=2;open=(open+0.05).max(0.0).min(max);pupil+=sign(-12.0-pupil)}
    else if friend!=-1{let n=&npcs[friend as usize];let c=entity_center(n.position_x,n.position_y,n.width,n.height);aim=angle_to(c.0,c.1);mode=3;open=(open+0.05).max(0.0).min(max);pupil+=sign(6.0-pupil)}
    else if r.ai[0]>0.0{aim=r.ai[1];open=(open+sign(0.75-open)*0.05).max(0.0).min(max);mode=4;pupil+=sign(10.0-pupil);
        let(lx,ly)=((look as f64).cos()as f32,(look as f64).sin()as f32);dust=Some((cx+lx*6.0*open-4.0,cy+ly*6.0*open-4.0))}
    else{aim=if owner.direction==1{0.0}else{3.1416028};open=(open+sign(0.75-open)*0.05).max(0.0).min(max);pupil+=sign(0.0-pupil);amount=0.12}
    let(ax,ay)=((aim as f64).cos()as f32,(aim as f64).sin()as f32);let(lx,ly)=((look as f64).cos()as f32,(look as f64).sin()as f32);
    let(mx,my)=(lx+(ax-lx)*amount,ly+(ay-ly)*amount);let aim=(my as f64).atan2(mx as f64)as f32;
    r.local_ai[0]=aim+mode as f32*two_pi+pi;r.local_ai[1]=pupil+open;(r,dust)
}

// Style 60 (sprays): Rectangle.Intersects on integer boxes.
pub(super) fn spray_meets(a:(i32,i32,i32,i32),b:(i32,i32,i32,i32))->bool{a.0<b.0+b.2&&b.0<a.0+a.2&&a.1<b.1+b.3&&b.1<a.1+a.3}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn managed_port_helpers_follow_pristine(){
        assert!((raw_sample(i32::MAX)-1.0).abs()<1e-8&&raw_sample(0)==0.0);
        let(x,y)=circular_edge(0.25,4.0,4.0);assert!(x.abs()<1e-5&&(y-4.0).abs()<1e-5);
        assert!(spray_meets((0,0,10,10),(9,9,5,5))&&!spray_meets((0,0,10,10),(10,0,5,5)));
        let mut peers=vec![ProjectileAiContextPeer::default();1000];peers[3]=ProjectileAiContextPeer{active:1,projectile_type:400,owner:2,time_left:50,..Default::default()};
        assert_eq!(has_longer_duplicate(&peers,7,400,2,40),Ok(true));assert_eq!(has_longer_duplicate(&peers,3,400,2,40),Ok(false));assert_eq!(has_longer_duplicate(&peers,7,400,2,60),Ok(false));
        let c=spawn_full(818,5,1,(1.0,2.0),(3.0,4.0),0.5,[6.0,7.0,8.0],-1,true);assert_eq!((c.kind,c.ints[3],c.ints[4],c.floats[7]),(P27_AI_SPAWN_FULL,-1,1,8.0));
    }
}

// Colliding, style 137 (pristine AI_137_LightningAura_CanHit and Utils.Distance(Rectangle, Vector2)).
pub(super) fn rect_distance(r:DRect,p:(f32,f32))->f32{
    let(l,t,w,h)=(r.0 as f32,r.1 as f32,r.2 as f32,r.3 as f32);let(rt,b)=(l+w,t+h);
    if !(l>p.0+0.0||t>p.1+0.0||l+w<p.0||t+h<p.1){return 0.0}
    let d=|a:(f32,f32)|{let(dx,dy)=(p.0-a.0,p.1-a.1);((dx*dx+dy*dy)as f64).sqrt()as f32};
    if p.0>=l&&p.0<=rt{return if p.1<t{t-p.1}else{p.1-b}}
    if p.1>=t&&p.1<=b{return if p.0<l{l-p.0}else{p.0-rt}}
    if p.0<l{return if p.1<t{d((l,t))}else{d((l,b))}}
    if p.1<t{d((rt,t))}else{d((rt,b))}
}
pub(super) fn aura_can_hit(r:&ProjectileRecord,target:(f32,f32),max_tiles:(i32,i32))->Result<bool,i32>{
    if crate::tile_grid::projectile_worldgen_solid_tile(target.0 as i32/16,target.1 as i32/16)?{return Ok(false)}
    let from=(r.position_x+(r.width/2)as f32,r.position_y+20.0);let line=|a:(f32,f32),b:(f32,f32)|crate::tile_grid::projectile_can_hit_line(a.0,a.1,0,0,b.0,b.1,0,0,max_tiles.0,max_tiles.1);
    if line(from,target)?{return Ok(true)}
    let v=(target.0-from.0,target.1-from.1);let(sx,sy)=safe_normalize_or(v.0,v.1,(0.0,1.0));let mid=(from.0+(target.0-from.0)*0.5,from.1+(target.1-from.1)*0.5);let len=(v.0*v.0+v.1*v.1).sqrt();
    for a in [1.5707963705062866f64,-1.5707963705062866]{let(rx,ry)=rotated_by(sx,sy,a);let q=(mid.0+rx*len*0.2,mid.1+ry*len*0.2);if line(from,q)?&&line(q,target)?{return Ok(true)}}
    Ok(false)
}
// Colliding, style 19: the boxes stepped from the Center to the spear's extension box, then the box itself.
pub(super) fn spear_extension_hits(r:&ProjectileRecord,ext:DRect,t:DRect)->bool{
    let c=entity_center(r.position_x,r.position_y,r.width,r.height);let ec={let q=(ext.0+ext.2/2,ext.1+ext.3/2);(q.0 as f32,q.1 as f32)};
    let n30={let(dx,dy)=(ec.0-c.0,ec.1-c.1);((dx*dx+dy*dy)as f64).sqrt()as f32};let size=(ext.2 as f32,ext.3 as f32);let n31=(ext.2.max(ext.3)as f32).max(12.0);
    let meets=|a:DRect|a.0<t.0+t.2&&t.0<a.0+a.2&&a.1<t.1+t.3&&t.1<a.1+a.3;let mut k=n31;
    while k<n30{let f=k/n30;let at=(c.0+(ec.0-c.0)*f,c.1+(ec.1-c.1)*f);let b=((at.0-size.0/2.0)as i32,(at.1-size.1/2.0)as i32,size.0 as i32,size.1 as i32);if meets(b){return true}k+=n31}
    meets(ext)
}
