// P27-007..009: the targeting utilities and small gameplay helpers that ran in managed code, now decided in Rust over the
// packed player/NPC/peer tables and the native tile grid. The callers (the AI and damage pumps) issue only what needs the
// managed game: random draws (commands 1 and 184), spawns (4) and writes to other projectiles (380).
//
// - `find_closest_player`: Player.FindClosest (pristine Player.cs 4934), replacing host command 70.
// - `any_player_near`: style 16's type 75 proximity test (active, alive, not a ghost, within 40), replacing 109.
// - `npc_target_los`: Projectile.FindTargetWithLineOfSight (pristine Projectile.cs, maxRange 800), replacing the damage
//   pump's 266. CanBeChasedBy comes packed in the NPC table (`chaseable`); the victim is offset by its netOffset as
//   pristine's Inner leaves it during the hit.
// - `storm_orb_targets`: style 88's volley targets (visible players within 2000, at most five), replacing 83's search.
// - `amarok_target`: AI_099_2_Yoyos' 603 search (Manhattan distance, CanHit), replacing 94's search.
// - `is_interruptible` / `interrupt`: Projectile.IsInterruptible / Interrupt (pristine Projectile.cs 22372-22393), exported
//   for the managed callers (Player.ItemCheck through the rewritten Projectile methods).
#![allow(unused_imports,unused_variables,clippy::all)]
use super::*;

// Host command 380: Main.projectile[Ints[0]].ai[0] = -1 and netUpdate (the yoyo recall of another yoyo).
pub(super) const P27_AI_PEER_RECALL:u16=380;

// Entity.Center (integer half sizes, as pristine).
pub(super) fn entity_center(x:f32,y:f32,w:i32,h:i32)->(f32,f32){(x+(w/2)as f32,y+(h/2)as f32)}

pub(super) fn find_closest_player(players:&[ProjectileAiPlayer],x:f32,y:f32,w:i32,h:i32)->i32{
    let mut result=0i32;for(i,p)in players.iter().enumerate().take(255){if p.active!=0{result=i as i32;break}}
    let mut best=-1.0f32;let(cx,cy)=(x+(w/2)as f32,y+(h/2)as f32);
    for(j,p)in players.iter().enumerate().take(255){if p.active==0||p.dead!=0{continue}
        let d=(p.position_x+(p.width/2)as f32-cx).abs()+(p.position_y+(p.height/2)as f32-cy).abs();
        if best==-1.0||d<best{best=d;result=j as i32}}
    result
}

// Host command 70's three shapes: 0 the projectile's box, 1 its Center with 0x0, 2 its Center with 1x1.
pub(super) fn find_closest_player_for(r:&ProjectileRecord,players:&[ProjectileAiPlayer],shape:i32)->i32{
    let(cx,cy)=entity_center(r.position_x,r.position_y,r.width,r.height);
    match shape{1=>find_closest_player(players,cx,cy,0,0),2=>find_closest_player(players,cx,cy,1,1),_=>find_closest_player(players,r.position_x,r.position_y,r.width,r.height)}
}

pub(super) fn any_player_near(r:&ProjectileRecord,players:&[ProjectileAiPlayer],range:f32)->bool{
    let(cx,cy)=entity_center(r.position_x,r.position_y,r.width,r.height);
    players.iter().take(255).any(|p|p.active!=0&&p.dead==0&&p.ghost==0&&{let(dx,dy)=(cx-p.center_x,cy-p.center_y);(dx*dx+dy*dy).sqrt()<range})
}

pub(super) fn npc_target_los(r:&ProjectileRecord,aux:&ProjectileAux,npcs:&[ProjectileAiNpc],victim:i32,max_range:f32)->Result<i32,i32>{
    let mut best=max_range;let mut result=-1;let(cx,cy)=entity_center(r.position_x,r.position_y,r.width,r.height);
    for(i,n)in npcs.iter().enumerate().take(NPC_SLOTS){
        if n.active==0||n.chaseable==0||aux.local_npc_immunity[i]!=0{continue}
        let(mut nx,mut ny)=(n.position_x,n.position_y);if i as i32==victim{nx+=n.net_offset_x;ny+=n.net_offset_y}
        let(tx,ty)=entity_center(nx,ny,n.width,n.height);let d=((tx-cx)*(tx-cx)+(ty-cy)*(ty-cy)).sqrt();
        if d<best&&crate::tile_grid::projectile_can_hit(r.position_x as i32,r.position_y as i32,r.width,r.height,nx as i32,ny as i32,n.width,n.height)?{best=d;result=i as i32}}
    Ok(result)
}

// Up to five player indices, in pristine's order.
pub(super) fn storm_orb_targets(r:&ProjectileRecord,players:&[ProjectileAiPlayer])->Result<Vec<i32>,i32>{
    let(cx,cy)=entity_center(r.position_x,r.position_y,r.width,r.height);let mut out=Vec::new();
    for(i,p)in players.iter().enumerate().take(255){if p.active==0||p.dead!=0{continue}
        let(dx,dy)=(p.center_x-cx,p.center_y-cy);let d=(dx*dx+dy*dy).sqrt();
        if d<2000.0&&crate::tile_grid::projectile_can_hit(cx as i32,cy as i32,1,1,p.center_x as i32,p.center_y as i32,1,1)?{out.push(i as i32);if out.len()>=5{break}}}
    Ok(out)
}

// AI_099_2's 603 shot: `v` is velocity * 0.25 + the kick; a visible chaseable NPC closer than 400 (Manhattan) replaces it
// with the direction to the nearest one * 8. Returns the final v before the * 0.8.
pub(super) fn amarok_target(r:&ProjectileRecord,npcs:&[ProjectileAiNpc],v:(f32,f32))->Result<(f32,f32),i32>{
    let mut best=400.0f32;let mut v=v;let(cx,cy)=entity_center(r.position_x,r.position_y,r.width,r.height);
    for n in npcs.iter().take(NPC_SLOTS){if n.active==0||n.chaseable==0{continue}
        let nx=n.position_x+(n.width/2)as f32;let ny=n.position_y+(n.height/2)as f32;let d=(r.position_x+(r.width/2)as f32-nx).abs()+(r.position_y+(r.height/2)as f32-ny).abs();
        if d<best&&crate::tile_grid::projectile_can_hit(r.position_x as i32,r.position_y as i32,r.width,r.height,n.position_x as i32,n.position_y as i32,n.width,n.height)?{
            best=d;let(sx,sy)=safe_normalize(nx-cx,ny-cy);v=(sx*8.0,sy*8.0)}}
    Ok(v)
}

// Projectile.IsInterruptible / Interrupt: only the kites (style 160). Interrupt's bits: 1 Kill, 2 the owner's heldProj = -1,
// itemAnimation = 0, itemTime = 0 (after the Kill, as pristine).
pub(super) fn is_interruptible(ai_style:i32)->bool{ai_style==160}
pub(super) fn interrupt_bits(ai_style:i32)->i32{if ai_style==160{1|2}else{0}}
#[no_mangle]pub extern "C" fn trs_projectile_is_interruptible(ai_style:i32)->i32{is_interruptible(ai_style)as i32}
#[no_mangle]pub extern "C" fn trs_projectile_interrupt(ai_style:i32)->i32{interrupt_bits(ai_style)}

#[cfg(test)]
mod tests{
    use super::*;
    fn player(x:f32,y:f32)->ProjectileAiPlayer{ProjectileAiPlayer{active:1,position_x:x,position_y:y,width:20,height:42,center_x:x+10.0,center_y:y+21.0,..Default::default()}}
    #[test]
    fn closest_player_and_interrupt_follow_pristine(){
        let mut players=vec![ProjectileAiPlayer::default();PLAYER_SLOTS];
        // No active player: 0.
        assert_eq!(find_closest_player(&players,100.0,100.0,10,10),0);
        players[3]=player(1000.0,0.0);players[7]=player(120.0,90.0);players[9]=player(100.0,100.0);players[9].dead=1;
        assert_eq!(find_closest_player(&players,100.0,100.0,10,10),7);
        // Only dead or inactive near: the first active one stays when every active player is dead.
        players[3].dead=1;players[7].dead=1;assert_eq!(find_closest_player(&players,100.0,100.0,10,10),3);
        players[7].dead=0;players[7].ghost=1;let mut r=ProjectileRecord::default();r.position_x=125.0;r.position_y=105.0;r.width=10;r.height=10;
        assert!(!any_player_near(&r,&players,40.0));players[7].ghost=0;assert!(any_player_near(&r,&players,40.0));
        assert!(is_interruptible(160)&&!is_interruptible(99));assert_eq!(interrupt_bits(160),3);assert_eq!(interrupt_bits(15),0);
        assert_eq!(trs_projectile_is_interruptible(160),1);assert_eq!(trs_projectile_interrupt(7),0);
    }
}
