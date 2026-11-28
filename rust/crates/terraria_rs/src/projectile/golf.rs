// P27-006: golf in Rust. `GolfHelper.StepGolfBall` (BallCollision.Step with GolfHelper's PhysicsProperties(0.3, 0.99) and
// its ContactListener, pristine Physics/BallCollision.cs and GameContent/Golf/GolfHelper.cs) for style 149, and the shot math
// of style 150's swing (ValidateShot, CalculateShotStrength, GetClubProperties, FindVectorOnOval, HitGolfBall's tile
// dampening and writes). The tiles come from the native grid; TileMaterials' golf numbers are imported once
// (`trs_projectile_golf_materials`); BreaksFromToyBreaker/BreaksToys are the update rules' and the collision toy table.
//
// The step itself has no random draws and the listener's side effects never feed back into it except through `active`,
// which Rust tracks. Pristine writes the ball's position/velocity/angular velocity only at the end of Step, so the
// listener's effects (collision dust, PutBallInCup, the toy-breaker Kill) see the pre-step projectile: Rust computes the
// step, then issues those effects in order (presentation 1151, service 330 + Kill, Kill) and writes the result after them.
// Style 150: presentation 1152 (the swing sound), 1153 (one ball's dust ring and sound, with its NextFloatDirection draw),
// service 331 (the hit's writes on ball j, RecordSwing and SendData(27)).
#![allow(unused_imports,unused_variables,clippy::all)]
use super::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

pub(super) const P27_GOLF_CUP:u16=330;
pub(super) const P27_GOLF_HIT:u16=331;
pub(super) const P27_PRES_GOLF_DUST:i32=1151;
pub(super) const P27_PRES_GOLF_SWING:i32=1152;
pub(super) const P27_PRES_GOLF_BALL:i32=1153;

const GRAVITY:f32=0.3;const DRAG:f32=0.99;
// TileGolfPhysics per tile type: direct, side, club, pass-through dampening, impact dampening resistance efficiency.
static MATERIALS:Mutex<Vec<[f32;5]>>=Mutex::new(Vec::new());
#[no_mangle]pub extern "C" fn trs_projectile_golf_materials(values:*const f32,count:i32)->i32{
    if values.is_null()||count<=0||count>65536{return -1}if crate::ffi_slice::is_bad(values,count*5){return -1}
    let v=unsafe{crate::ffi_slice::slice(values,count as usize*5)};let mut m=MATERIALS.lock().unwrap_or_else(|e|e.into_inner());
    *m=v.chunks(5).map(|c|[c[0],c[1],c[2],c[3],c[4]]).collect();0
}
fn material(t:u16)->Result<[f32;5],i32>{MATERIALS.lock().unwrap_or_else(|e|e.into_inner()).get(t as usize).copied().ok_or(-5)}

#[derive(Clone,Copy,Debug)]
pub(super) enum GolfEvent{Dust(f32,f32),Cup(f32,f32,f32,f32),Kill}
#[derive(Clone,Debug,Default)]
pub(super) struct GolfStep{pub state:i32,pub position:(f32,f32),pub velocity:(f32,f32),pub angular:f32,pub events:Vec<GolfEvent>}

fn len(x:f32,y:f32)->f32{(x*x+y*y).sqrt()}
fn dot(a:(f32,f32),b:(f32,f32))->f32{a.0*b.0+a.1*b.1}
fn cell(x:i32,y:i32)->Result<Option<crate::tile_grid::GolfCell>,i32>{crate::tile_grid::projectile_golf_cell(x,y)}

const TOP:u32=1;const BOTTOM:u32=2;const LEFT:u32=4;const RIGHT:u32=8;const TLS:u32=16;const TRS:u32=32;const BLS:u32=64;const BRS:u32=128;

fn closest_on_segment(p:(f32,f32),s:(f32,f32),e:(f32,f32))->(f32,f32){
    let value=(p.0-s.0,p.1-s.1);let v=(e.0-s.0,e.1-s.1);let num=v.0*v.0+v.1*v.1;let num2=dot(value,v)/num;
    if num2<0.0{return s}if num2>1.0{return e}(s.0+v.0*num2,s.1+v.1*num2)
}
fn dist_sq(a:(f32,f32),b:(f32,f32))->f32{let(x,y)=(a.0-b.0,a.1-b.1);x*x+y*y}
fn neighbor_solid(c:&Option<crate::tile_grid::GolfCell>)->bool{match c{Some(c)=>c.nactive&&c.solid&&!c.solid_top,None=>false}}

// BallCollision.GetCollisionPointForTile; `out` keeps the shared closestPointOut/distanceSquaredOut.
fn collision_point(mut edges:u32,x:i32,y:i32,center:(f32,f32),out:&mut((f32,f32),f32))->Result<bool,i32>{
    let Some(t)=cell(x,y)? else{return Ok(false)};
    if !t.nactive||(!t.solid&&!t.solid_top){return Ok(false)}
    if !t.solid&&t.solid_top&&t.frame_y!=0{return Ok(false)}
    if t.solid_top{edges&=TOP|BLS|BRS}
    let tp=(x as f32*16.0,y as f32*16.0);let mut flag=false;
    // GetSlopeEdge (edgesToTest is narrowed even when it returns false).
    let slope_edge=match t.slope{
        1=>{edges&=BOTTOM|LEFT|BLS;if edges&BLS==0{None}else{Some((tp,(tp.0+16.0,tp.1+16.0)))}}
        2=>{edges&=BOTTOM|RIGHT|BRS;if edges&BRS==0{None}else{Some(((tp.0,tp.1+16.0),(tp.0+16.0,tp.1)))}}
        3=>{edges&=TOP|LEFT|TLS;if edges&TLS==0{None}else{Some(((tp.0,tp.1+16.0),(tp.0+16.0,tp.1)))}}
        4=>{edges&=TOP|RIGHT|TRS;if edges&TRS==0{None}else{Some((tp,(tp.0+16.0,tp.1+16.0)))}}
        _=>None};
    if let Some((s,e))=slope_edge{let p=closest_on_segment(center,s,e);*out=(p,dist_sq(p,center));flag=true}
    // GetTopOrBottomEdge.
    let mut tb=None;
    if edges&BOTTOM!=0{let n=cell(x,y+1)?;let blocked=neighbor_solid(&n)&&{let n=n.unwrap();n.slope!=1&&n.slope!=2&&!n.half};if !blocked{tb=Some(((tp.0,tp.1+16.0),(tp.0+16.0,tp.1+16.0)))}}
    else if edges&TOP!=0{let n=cell(x,y-1)?;let blocked=!t.half&&neighbor_solid(&n)&&{let n=n.unwrap();n.slope!=3&&n.slope!=4};if !blocked{let ty=if t.half{tp.1+8.0}else{tp.1};tb=Some(((tp.0,ty),(tp.0+16.0,ty)))}}
    if let Some((s,e))=tb{let p=closest_on_segment(center,s,e);let d=dist_sq(p,center);if !flag||d<out.1{*out=(p,d)}flag=true}
    // GetLeftOrRightEdge.
    let mut lr=None;
    if edges&LEFT!=0{let n=cell(x-1,y)?;let blocked=neighbor_solid(&n)&&{let n=n.unwrap();n.slope!=1&&n.slope!=3&&(!n.half||t.half)};if !blocked{let sy=if t.half{tp.1+8.0}else{tp.1};lr=Some(((tp.0,sy),(tp.0,tp.1+16.0)))}}
    else if edges&RIGHT!=0{let n=cell(x+1,y)?;let blocked=neighbor_solid(&n)&&{let n=n.unwrap();n.slope!=2&&n.slope!=4&&(!n.half||t.half)};if !blocked{let sy=if t.half{tp.1+8.0}else{tp.1};lr=Some(((tp.0+16.0,sy),(tp.0+16.0,tp.1+16.0)))}}
    if let Some((s,e))=lr{let p=closest_on_segment(center,s,e);let d=dist_sq(p,center);if !flag||d<out.1{*out=(p,d)}flag=true}
    Ok(flag)
}

// BallCollision.GetClosestEdgeToCircle: Some((collision point, tile x, tile y)).
fn closest_edge(pos:(f32,f32),size:(f32,f32),vel:(f32,f32))->Result<Option<((f32,f32),i32,i32)>,i32>{
    let l=(pos.0/16.0).floor()as i32;let t=(pos.1/16.0).floor()as i32;let r=((pos.0+size.0)/16.0).floor()as i32;let b=((pos.1+size.1)/16.0).floor()as i32;
    let center=(pos.0+size.0*0.5,pos.1+size.1*0.5);
    let mut edges=if vel.1<0.0{BOTTOM}else{TOP};edges|=if vel.0<0.0{RIGHT}else{LEFT};
    edges|=if vel.1>vel.0{BLS}else{TRS};edges|=if vel.1> -vel.0{BRS}else{TLS};
    let mut num=f32::MAX;let mut out=((0.0f32,0.0f32),0.0f32);let mut found=None;
    for i in l..r+1{for j in t..b+1{
        if collision_point(edges,i,j,center,&mut out)?&&!(out.1>=num)&&!(dot(vel,(center.0-out.0.0,center.1-out.0.1))>0.0){num=out.1;found=Some((out.0,i,j))}
    }}
    let half=size.0/2.0;Ok(if num<half*half{found}else{None})
}

// BallCollision.CheckForPassThrough: (passes, kind 0 tile/1 water/2 honey/3 lava, the contact cell).
fn pass_through(center:(f32,f32))->Result<Option<(u8,crate::tile_grid::GolfCell)>,i32>{
    let(tx,ty)=((center.0 as i32)>>4,(center.1 as i32)>>4);let Some(t)=cell(tx,ty)? else{return Ok(None)};
    if t.nactive{
        let inside=if t.slope==0&&!t.half{true}else{let v=(center.0/16.0-tx as f32,center.1/16.0-ty as f32);
            match t.slope{0=>v.1>0.5,1=>v.1>v.0,2=>v.1>1.0-v.0,3=>v.1<1.0-v.0,4=>v.1<v.0,_=>false}};
        return Ok(if inside{Some((0,t))}else{None})
    }
    if t.liquid>0{let num=(ty+1)as f32*16.0-(t.liquid as i32)as f32/255.0*16.0;let kind=match t.liquid_type{1=>3,2=>2,_=>1};return Ok(if num<center.1{Some((kind,t))}else{None})}
    Ok(None)
}

// GolfHelper.StepGolfBall on a ball record (projectile_type and `active` for the listener). OutOfBounds (state 2) writes nothing.
pub(super) fn golf_step(r:&ProjectileRecord,max_tiles_x:i32,max_tiles_y:i32)->Result<GolfStep,i32>{
    let mut position=(r.position_x,r.position_y);let mut velocity=(r.velocity_x,r.velocity_y);let size=(r.width as f32,r.height as f32);
    let mut num=r.local_ai[0];let num2=size.0*0.5;let mut alive=r.active!=0;let mut events=Vec::new();
    let breaks=with_store(|store|store.update_rules.get(r.projectile_type.max(0)as usize).map(|u|u.flags&UPDATE_RULE_BREAKS_TOY!=0).unwrap_or(false));
    num*=DRAG;velocity=(velocity.0*DRAG,velocity.1*DRAG);
    let mut num3=len(velocity.0,velocity.1);
    if num3>1000.0{let n=xna_normalize_f32(velocity.0,velocity.1);velocity=(1000.0*n.0,1000.0*n.1);num3=1000.0}
    let num4=1.max(((num3/2.0)as f64).ceil()as i32);let num5=1.0f32/num4 as f32;
    velocity=(velocity.0*num5,velocity.1*num5);num*=num5;let num6=GRAVITY/(num4*num4)as f32;let mut flag=false;
    for _ in 0..num4{
        velocity.1+=num6;
        if let Some((kind,t))=pass_through((position.0+size.0*0.5,position.1+size.1*0.5))?{
            if kind==0&&t.solid&&!t.solid_top{velocity=(velocity.0*0.0,velocity.1*0.0);num*=0.0;flag=true}
            else{let k=match kind{1=>0.91f32,2=>0.8,0=>material(t.tile_type)?[3],_=>1.0};if kind!=3{velocity=(velocity.0*k,velocity.1*k);num*=k}}
        }
        position=(position.0+velocity.0,position.1+velocity.1);
        let in_world=position.0>32.0&&position.1>32.0&&position.0+size.0<max_tiles_x as f32*16.0-32.0&&position.1+size.1<max_tiles_y as f32*16.0-32.0;
        if !in_world{return Ok(GolfStep{state:2,events,..GolfStep::default()})}
        if let Some((cp,tx,ty))=closest_edge(position,size,velocity)?{
            let n=xna_normalize_f32(position.0+size.0*0.5-cp.0,position.1+size.1*0.5-cp.1);
            let k=num2+0.0001;position=(cp.0+n.0*k-size.0*0.5,cp.1+n.1*k-size.1*0.5);flag=true;
            let val=2.0*(velocity.0*n.0+velocity.1*n.1);velocity=(velocity.0-n.0*val,velocity.1-n.1*val);
            // ContactListener.OnCollision.
            let t=cell(tx,ty)?.ok_or(-5)?;let m=material(t.tile_type)?;
            let v1=(velocity.0*m[1],velocity.1*m[1]);let d=dot(velocity,n);let f=m[0]-m[1];let v2=(n.0*d*f,n.1*d*f);velocity=(v1.0+v2.0,v1.1+v2.1);
            match t.tile_type{
                421|422=>{let k2=2.5*num5;let mut v3=(0.0-n.1,n.0);if t.tile_type==422{v3=(-v3.0,-v3.1)}let k3=dot(velocity,v3);
                    if k3<k2{let c=k2-k3;let hi=k2*0.5;let c=if c>hi{hi}else{c};let c=if c<0.0{0.0}else{c};velocity=(velocity.0+v3.0*c,velocity.1+v3.1*c)}}
                476=>{let speed=len(velocity.0,velocity.1)/num5;if !(n.1> -0.01)&&!(speed>100.0){velocity=(velocity.0*0.0,velocity.1*0.0);if alive{events.push(GolfEvent::Cup(cp.0,cp.1,n.0,n.1));alive=false}}}
                _=>{}
            }
            if r.projectile_type>=0&&breaks&&t.nactive&&with_store(|store|store.collision_toys.get(t.tile_type as usize).copied().unwrap_or(0)!=0){if alive{events.push(GolfEvent::Kill)}alive=false}
            if alive&&velocity.1< -0.3&&velocity.1> -2.0&&len(velocity.0,velocity.1)>1.0{events.push(GolfEvent::Dust(n.0,n.1))}
            num=(n.0*velocity.1-n.1*velocity.0)/num2;
        }
    }
    velocity=(fna_div(velocity.0,num5),fna_div(velocity.1,num5));num/=num5;
    let state=if flag&&velocity.0> -0.01&&velocity.0<0.01&&velocity.1<=0.0&&velocity.1> -GRAVITY{0}else{1};
    Ok(GolfStep{state,position,velocity,angular:num,events})
}

// The pending step of one ball between its effect commands (keyed by whoAmI, for one AI call).
static PENDING:Mutex<BTreeMap<i32,(GolfStep,usize)>>=Mutex::new(BTreeMap::new());

// Style 149 after the ai[1] == -1 check: phase 10 runs the step; 11 issues its effects; then phase 1 (the old command-26
// result) continues with the state.
pub(super) fn ai149_step(state:&mut ProjectileAiContextState)->Result<Option<KillCommand>,i32>{
    let who=state.record.who_am_i;
    if state.phase==10{let step=golf_step(&state.record,state.input.max_tiles_x,state.input.max_tiles_y)?;PENDING.lock().unwrap_or_else(|e|e.into_inner()).insert(who,(step,0));state.phase=11}
    loop{
        let next={let mut p=PENDING.lock().unwrap_or_else(|e|e.into_inner());let Some((step,cursor))=p.get_mut(&who) else{return Err(-4)};
            if *cursor<step.events.len(){let e=step.events[*cursor];*cursor+=1;Some(e)}else{None}};
        match next{
            Some(GolfEvent::Dust(nx,ny))=>{state.phase=11;state.waiting=P25_AI_PRESENTATION;let mut c=p25_ai_command(P25_AI_PRESENTATION);c.ints[0]=P27_PRES_GOLF_DUST;c.floats[0]=nx;c.floats[1]=ny;return Ok(Some(c))}
            Some(GolfEvent::Cup(px,py,nx,ny))=>{state.phase=12;state.waiting=P27_GOLF_CUP;let mut c=p25_ai_command(P27_GOLF_CUP);c.floats[0]=px;c.floats[1]=py;c.floats[2]=nx;c.floats[3]=ny;return Ok(Some(c))}
            Some(GolfEvent::Kill)=>{state.phase=11;state.waiting=P25_AI_KILL;return Ok(Some(p25_ai_command(P25_AI_KILL)))}
            None=>{let(step,_)=PENDING.lock().unwrap_or_else(|e|e.into_inner()).remove(&who).ok_or(-4)?;
                if step.state!=2{let r=&mut state.record;r.position_x=step.position.0;r.position_y=step.position.1;r.velocity_x=step.velocity.0;r.velocity_y=step.velocity.1;r.local_ai[0]=step.angular}
                state.extra[7]=step.state;return Ok(None)}
        }
    }
}
// PutBallInCup's own Kill, after its scoring service (330).
pub(super) fn ai149_cup_kill(state:&mut ProjectileAiContextState)->KillCommand{state.phase=11;state.waiting=P25_AI_KILL;p25_ai_command(P25_AI_KILL)}

// GolfHelper.GetClubProperties: (minimum, maximum, rough land resistance).
fn club(item:i32)->((f32,f32),(f32,f32),f32){
    let v=(0.25f32,0.25f32);
    match item{4039|4587|4591|4595=>(v,(1.0,1.0),0.0),4092|4588|4592|4596=>((0.0,0.0),v,0.0),4093|4589|4593|4597=>(v,(0.65,1.5),1.0),4094|4590|4594|4598=>(v,(1.5,0.65),0.0),_=>((0.0,0.0),(0.0,0.0),0.0)}
}
fn on_oval(v:(f32,f32),r:(f32,f32))->(f32,f32){if r.0.abs()<0.0001||r.1.abs()<0.0001{return(0.0,0.0)}let n=xna_normalize_f32(v.0/r.0,v.1/r.1);(n.0*r.0,n.1*r.1)}
// GolfHelper.ValidateShot (shot is updated in place).
pub(super) fn validate_shot(ball_center:(f32,f32),p:&ProjectileAiPlayer,shot:&mut (f32,f32))->bool{
    let bottom=(p.position_x+(p.width/2)as f32,p.position_y+p.height as f32);let mut v=(ball_center.0-bottom.0,ball_center.1-bottom.1);
    if p.direction== -1{v.0*=-1.0;shot.0*=-1.0}
    let num=to_rotation(shot.0,shot.1);
    if num>0.0{let l=len(shot.0,shot.1);*shot=(l*(0.0f64.cos()as f32),l*(0.0f64.sin()as f32))}
    else if num< -1.5207964{let l=len(shot.0,shot.1);let a=-1.5207964181900024f64;*shot=(l*(a.cos()as f32),l*(a.sin()as f32))}
    if p.direction== -1{shot.0*=-1.0}
    v.0>=-16.0&&v.0<=32.0&&v.1<=16.0&&v.1>=-16.0
}
// CalculateShotStrength(golfHelper, ball) -> (AbsoluteStrength, RoughLandResistance).
pub(super) fn shot_strength(helper:&ProjectileRecord,ball_center:(f32,f32),held:i32)->(f32,f32){
    if helper.ai[0]!=0.0{return(0.0,0.0)}
    let hc=(helper.position_x+(helper.width/2)as f32,helper.position_y+(helper.height/2)as f32);
    let shot=(fna_div(hc.0-ball_center.0,300.0),fna_div(hc.1-ball_center.1,300.0));let(min,max,rough)=club(held);
    let value=len(shot.0,shot.1);let a=on_oval(shot,max);let num=len(a.0,a.1);let b=on_oval(shot,min);let num2=len(b.0,b.1);
    let num3=if value>num{num}else{value};let num3=if num3<num2{num2}else{num3};(num3*32.0,rough)
}
// HitGolfBall's velocity (the tile under the ball's Bottom + 1 dampens it).
pub(super) fn hit_velocity(ball:&ProjectileAiContextPeer,v:(f32,f32),rough:f32)->Result<(f32,f32),i32>{
    let bx=ball.position_x+(ball.width/2)as f32;let by=ball.position_y+ball.height as f32+1.0;
    if let Some(t)=cell((bx as i32)>>4,(by as i32)>>4)?{if t.active{let m=material(t.tile_type)?;let a=(v.0*m[2],v.1*m[2]);let k=m[4]*rough;return Ok((a.0+(v.0-a.0)*k,a.1+(v.1-a.1)*k))}}
    Ok(v)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn shot_math_follows_the_club_table(){
        let p=ProjectileAiPlayer{position_x:100.0,position_y:100.0,width:20,height:42,direction:1,..ProjectileAiPlayer::default()};
        let mut shot=(50.0f32,10.0f32);assert!(validate_shot((115.0,140.0),&p,&mut shot));assert_eq!(shot.1,0.0);
        let helper=ProjectileRecord{position_x:400.0,position_y:-200.0,width:10,height:10,..ProjectileRecord::default()};
        let(abs,rough)=shot_strength(&helper,(115.0,140.0),4039);assert!(abs>0.0&&abs<=32.0*1.0001);assert_eq!(rough,0.0);
        assert_eq!(shot_strength(&helper,(115.0,140.0),1).0,0.0);
    }
    #[test]
    fn a_ball_dropped_on_a_cup_lands_in_it(){
        let _test=crate::projectile::PROJECTILE_TEST_LOCK.lock().unwrap_or_else(|p|p.into_inner());let _grid=crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p|p.into_inner());
        let mut tiles=std::ptr::null_mut();assert_eq!(crate::tile_grid::trs_tile_grid_allocate(64,64,std::mem::size_of::<crate::tile_grid::TileRecord>()as i32,&mut tiles),0);
        let mut solid=[0u8;512];solid[1]=1;solid[476]=1;let top=[0u8;512];assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(),top.as_ptr(),512),0);
        for x in 0..64usize{for y in 0..64usize{let t=if y==40{if x==20{476}else{1}}else{0};unsafe{*tiles.add(x*64+y)=crate::tile_grid::TileRecord{present:1,tile_type:t,s_header:if y==40{0x20}else{0},..crate::tile_grid::TileRecord::default()}}}}
        let m=vec![[0.5f32,0.9,0.8,0.95,1.0];600].concat();assert_eq!(trs_projectile_golf_materials(m.as_ptr(),600),0);
        let mut r=ProjectileRecord{active:1,projectile_type:721,ai_style:149,width:7,height:7,position_x:20.0*16.0+8.0-3.5,position_y:37.0*16.0,..ProjectileRecord::default()};
        let mut cup=false;for _ in 0..120{let s=golf_step(&r,64,64).unwrap();if s.events.iter().any(|e|matches!(e,GolfEvent::Cup(..))){cup=true;break}r.position_x=s.position.0;r.position_y=s.position.1;r.velocity_x=s.velocity.0;r.velocity_y=s.velocity.1;r.local_ai[0]=s.angular}
        assert!(cup);
    }
}
