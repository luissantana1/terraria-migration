// P27-005: Projectile.Shimmer (pristine Projectile.cs 22566-22722) in Rust, entered from the scheduler's liquid component
// (domain 2, kind 12) through its own small pump, `trs_projectile_shimmer_start/resume` (the damage pump's pattern; the
// state is the AI context state). Rust owns the gate, every per-type/per-style velocity, timeLeft, ai and wet write, the
// shimmer-cell test (the native grid) and when to Kill. Host: 2 Kill (with the projectile delta), 332 asks whether the
// rainbow slime is still locked (NPC.unlockedSlimeRainbowSpawn), 333 unlocks it and spawns it (SendData(7), NPC.NewNPC 681
// with the projectile's velocity, netUpdate, the town-slime achievement check). Input: my_player, net_mode, max_tiles_x/y
// and self_phaseblade (ProjectileID.Sets.IsAPhaseblade[type]).
#![allow(unused_imports,unused_variables,clippy::all)]
use super::*;

pub(super) const P27_SHIMMER_RAINBOW_LOCKED:u16=332;
pub(super) const P27_SHIMMER_RAINBOW_SPAWN:u16=333;
const DONE:u16=99;

// Main.tile[x, y].liquid == 255 && shimmer() and the cell above holds shimmer, both InWorld (WorldGen.InWorld, fluff 0).
fn shimmer_pool(r:&ProjectileRecord,max_x:i32,max_y:i32)->Result<bool,i32>{
    let x=((r.position_x+(r.width/2)as f32)/16.0)as i32;let y=(r.position_y/16.0)as i32;
    let in_world=|x:i32,y:i32|x>=0&&x<max_x&&y>=0&&y<max_y;
    if !in_world(x,y){return Ok(false)}
    let(present,liquid,kind)=crate::tile_grid::projectile_tile_liquid(x,y)?;if !(present&&liquid==255&&kind==3){return Ok(false)}
    if !in_world(x,y-1){return Ok(false)}
    let(present,liquid,kind)=crate::tile_grid::projectile_tile_liquid(x,y-1)?;Ok(present&&liquid>0&&kind==3)
}
fn kill(state:&mut ProjectileAiContextState)->Result<KillCommand,i32>{state.phase=DONE;state.waiting=P25_AI_KILL;Ok(p25_ai_command(P25_AI_KILL))}
fn unwet(r:&mut ProjectileRecord){r.shimmer_wet=0;r.wet=0}

fn shimmer_advance(state:&mut ProjectileAiContextState,host:Option<ProjectileSchedulerHostResult>)->Result<KillCommand,i32>{
    let mut hv=ProjectileSchedulerHostResult::default();
    if state.waiting!=P25_AI_DONE{let Some(result)=host else{return Err(-2)};if result.status!=0{return Err(result.status)}if result.has_projectile_delta>1{return Err(-2)}if result.has_projectile_delta!=0{state.record=result.record;state.aux=result.aux}hv=result;state.waiting=P25_AI_DONE}
    else if host.is_some(){return Err(-2)}
    let(max_x,max_y)=(state.input.max_tiles_x,state.input.max_tiles_y);
    match state.phase{
        0=>{
            let r=&mut state.record;let(t,s)=(r.projectile_type,r.ai_style);let hostile=r.flags_0&(1<<6)!=0;
            if (hostile&&s!=25&&s!=17)||(s==99&&r.ai[0]== -1.0)||(s==15&&(r.ai[0]==2.0||r.ai[0]==4.0)){state.phase=DONE;return Ok(KillCommand::default())}
            if t==502{r.velocity_y-=0.4;r.time_left-=5}
            else if t==469||t==181||t==566{r.velocity_y-=0.2;if t==469&&r.velocity_y<0.0{return kill(state)}}
            else if matches!(t,819|117|474|225|103|2|82|120|172|41|91|278|5|639|631|495|4|282|1|81){r.velocity_y-=0.4}
            else if state.input.self_phaseblade!=0{
                if r.ai[0]==1.0{state.phase=DONE;return Ok(KillCommand::default())}
                r.ai[1]=0.0;r.ai[0]=0.0;if r.velocity_y> -11.0{if r.velocity_y>16.0{r.velocity_y*=0.9}r.velocity_y-=0.5}
                r.velocity_x*=1.1;r.velocity_x=if r.velocity_x< -14.0{-14.0}else if r.velocity_x>14.0{14.0}else{r.velocity_x};
            }
            else if s==1||s==16||s==40||t==229{
                let rr=*r;if shimmer_pool(&rr,max_x,max_y)?{return kill(state)}
                let r=&mut state.record;if r.velocity_y>0.0{r.velocity_y*=-1.0;r.flags_0|=1<<12;if r.time_left>600{r.time_left=600}r.time_left-=60;unwet(r)}
            }
            else if matches!(s,5|8|21|28|29|33|36|47|93|115|151|152)||t==1024||t==669{
                let rr=*r;if shimmer_pool(&rr,max_x,max_y)?{return kill(state)}
                let r=&mut state.record;if r.velocity_y>0.0{r.velocity_y*=-1.0;r.flags_0|=1<<12;unwet(r)}
            }
            else if s==15{if r.velocity_y>0.0{r.velocity_y*=-1.0;r.flags_0|=1<<12}r.velocity_y-=0.4;if r.velocity_y< -8.0{r.velocity_y=-8.0}}
            else if s==99{if r.velocity_y>0.0{r.velocity_y*=-1.0;r.flags_0|=1<<12;unwet(r)}if r.velocity_y> -8.0{r.velocity_y=-8.0}}
            else if matches!(s,7|9|13|35|53|197|130|134|137|138|149|160|204){return kill(state)}
            else if s==2{r.velocity_y-=0.7;
                if t==936&&r.velocity_y<0.0{state.phase=1;state.waiting=P27_SHIMMER_RAINBOW_LOCKED;return Ok(p25_ai_command(P27_SHIMMER_RAINBOW_LOCKED))}
                r.time_left-=20}
            else if s==14||s==16{if r.time_left>3000{r.time_left-=60}r.velocity_y-=0.5}
            else if s==25||s==17{if r.velocity_y>10.0{r.velocity_y*=0.97}r.velocity_y-=0.7;if r.velocity_y< -10.0{r.velocity_y=-10.0}}
            state.phase=DONE;Ok(KillCommand::default())
        }
        // 936 with the rainbow slime still locked: timeLeft <= 5, then (not on a client) the unlock and the spawn.
        1=>{if hv.bool_value!=0{let r=&mut state.record;if r.time_left>5{r.time_left=5}
                if state.input.net_mode!=1{let(cx,cy)=(r.position_x+(r.width/2)as f32,r.position_y+(r.height/2)as f32);state.phase=DONE;state.waiting=P27_SHIMMER_RAINBOW_SPAWN;
                    let mut c=p25_ai_command(P27_SHIMMER_RAINBOW_SPAWN);c.ints[0]=cx as i32+4;c.ints[1]=cy as i32;c.floats[0]=r.velocity_x;c.floats[1]=r.velocity_y;return Ok(c)}}
            else{state.record.time_left-=20}
            state.phase=DONE;Ok(KillCommand::default())}
        DONE=>Ok(KillCommand::default()),
        _=>Err(-4),
    }
}

#[no_mangle]pub extern "C" fn trs_projectile_shimmer_start(record:*const ProjectileRecord,aux:*const ProjectileAux,input:*const ProjectileAiContextInput,state_out:*mut ProjectileAiContextState,command_out:*mut KillCommand)->i32{
    if record.is_null()||aux.is_null()||input.is_null()||state_out.is_null()||command_out.is_null(){return -1}
    let mut state=ProjectileAiContextState{version:1,input:unsafe{std::ptr::read_unaligned(input)},record:unsafe{std::ptr::read_unaligned(record)},aux:unsafe{std::ptr::read_unaligned(aux)},..ProjectileAiContextState::default()};
    let command=match shimmer_advance(&mut state,None){Ok(v)=>v,Err(e)=>return e};unsafe{std::ptr::write_unaligned(state_out,state);std::ptr::write_unaligned(command_out,command)}0
}
#[no_mangle]pub extern "C" fn trs_projectile_shimmer_resume(state:*const ProjectileAiContextState,host:*const ProjectileSchedulerHostResult,state_out:*mut ProjectileAiContextState,command_out:*mut KillCommand)->i32{
    if state.is_null()||host.is_null()||state_out.is_null()||command_out.is_null(){return -1}
    let mut state=unsafe{std::ptr::read_unaligned(state)};let host=unsafe{std::ptr::read_unaligned(host)};
    let command=match shimmer_advance(&mut state,Some(host)){Ok(v)=>v,Err(e)=>return e};unsafe{std::ptr::write_unaligned(state_out,state);std::ptr::write_unaligned(command_out,command)}0
}

#[cfg(test)]
mod tests{
    use super::*;
    fn run(r:ProjectileRecord)->(ProjectileRecord,KillCommand){let mut s=ProjectileAiContextState{version:1,record:r,input:ProjectileAiContextInput{max_tiles_x:64,max_tiles_y:64,..ProjectileAiContextInput::default()},..ProjectileAiContextState::default()};let c=shimmer_advance(&mut s,None).unwrap();(s.record,c)}
    #[test]
    fn shimmer_branches_write_the_projectile(){
        let (r,c)=run(ProjectileRecord{projectile_type:502,ai_style:1,velocity_y:1.0,time_left:100,..ProjectileRecord::default()});let(vy,tl,k)=(r.velocity_y,r.time_left,c.kind);assert_eq!((vy,tl,k),(1.0-0.4,95,0));
        let (r,c)=run(ProjectileRecord{projectile_type:1,ai_style:7,..ProjectileRecord::default()});let(vy,k)=(r.velocity_y,c.kind);assert_eq!((vy,k),(-0.4,0));
        let (_,c)=run(ProjectileRecord{projectile_type:13,ai_style:7,..ProjectileRecord::default()});let k=c.kind;assert_eq!(k,P25_AI_KILL);
        let (r,c)=run(ProjectileRecord{projectile_type:936,ai_style:2,velocity_y:0.5,..ProjectileRecord::default()});let(vy,k)=(r.velocity_y,c.kind);assert_eq!((vy,k),(0.5-0.7,P27_SHIMMER_RAINBOW_LOCKED));
        let (r,c)=run(ProjectileRecord{projectile_type:10,ai_style:2,flags_0:1<<6,velocity_y:0.5,..ProjectileRecord::default()});let(vy,k)=(r.velocity_y,c.kind);assert_eq!((vy,k),(0.5,0));
    }
}
