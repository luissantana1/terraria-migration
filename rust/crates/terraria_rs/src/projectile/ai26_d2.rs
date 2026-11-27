// Style 26 segment D2 (see the contract above ai26_advance in projectile.rs): pristine 64679-66063, the rest of the
// second frame chain (flag6, flag8, 268, 269, 313, flag7, 314, 319, 236, 499, 765, 266, 334, 353, 111, 112, 127, 200,
// 208, 209, 324, 210, 398). Phases: 900 the chain; 901 gravity after flag8's dust (840) or 268's hop dust (841);
// 902 269's walk after its dust (842). Every path ends at the tail (1000) through Err(AI26_NEXT).
#![allow(unused_imports,unused_variables)]
use super::*;

fn d2_len(x:f32,y:f32)->f32{((x*x+y*y)as f64).sqrt()as f32}
fn d2_fast(v:f32,lim:f64)->bool{(v as f64)< -lim||(v as f64)>lim}
fn d2_walk(r:&mut ProjectileRecord){r.frame_counter+=r.velocity_x.abs()as i32;r.frame_counter+=1}
fn d2_grav(r:&mut ProjectileRecord,add:f32,cap:f32){r.velocity_y+=add;if r.velocity_y>cap{r.velocity_y=cap}}
fn d2_idle(r:&mut ProjectileRecord){r.frame=0;r.frame_counter=0}
// Framing.GetTileSafely(x, y).wall > 0 for the tile at Center and the ones above and below.
fn d2_walls(r:&ProjectileRecord)->Result<i32,i32>{
    let(cx,cy)=(r.position_x+r.width as f32/2.0,r.position_y+r.height as f32/2.0);let(x,y)=((cx/16.0)as i32,(cy/16.0)as i32);
    let w=|y:i32|->Result<i32,i32>{Ok((crate::tile_grid::projectile_tile_presence_wall(x,y)?.1>0)as i32)};
    Ok(w(y)?+w(y-1)?+w(y+1)?)
}
// 313 and flag7 resize around their bottom center.
fn d2_resize(r:&mut ProjectileRecord,size:i32){r.position_y+=r.height as f32;r.height=size;r.position_y-=r.height as f32;r.position_x+=(r.width/2)as f32;r.width=size;r.position_x-=(r.width/2)as f32}

pub(super) fn ai26_seg_d2(state:&mut ProjectileAiContextState,host_value:i32,host_float:f32,host_bool:u8,players:&[ProjectileAiPlayer],npcs:&[ProjectileAiNpc],peers:&[ProjectileAiContextPeer])->Result<KillCommand,i32>{
    let owner=state.record.owner;if !(0..players.len()as i32).contains(&owner){return Err(-5)}let p=players[owner as usize];
    let k=Ai26::of(state.record.projectile_type);let t=k.t;
    let present=|state:&mut ProjectileAiContextState,id:i32,next:u16|{state.phase=next;state.waiting=P25_AI_PRESENTATION;let mut c=p25_ai_command(P25_AI_PRESENTATION);c.ints[0]=id;c};
    match state.phase{
    900=>{
        let f2=ai26_bit(state,AI26_FLAG2);let f3=ai26_bit(state,AI26_FLAG3);let f9=ai26_bit(state,AI26_FLAG9);
        let f29=ai26_bit(state,AI26_FLAG29);let f30=ai26_bit(state,AI26_FLAG30);
        let v15=(f32::from_bits(state.extra[6]as u32),f32::from_bits(state.extra[7]as u32));
        let r=&mut state.record;let f33=r.position_x-r.old_position_x==0.0;
        if k.flag6{
            if r.ai[1]>0.0{if r.local_ai[1]==0.0{r.local_ai[1]=1.0;r.frame=1}if r.frame!=0{r.frame_counter+=1;if r.frame_counter>4{r.frame+=1;r.frame_counter=0}if r.frame>=4{r.frame=0}}}
            else if r.velocity_y==0.0{r.local_ai[1]=0.0;if f33{d2_idle(r)}else if d2_fast(r.velocity_x,0.8){d2_walk(r);if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame<5||r.frame>=11{r.frame=5}}else{d2_idle(r)}}
            else if r.velocity_y<0.0{r.frame_counter=0;r.frame=4}else if r.velocity_y>0.0{r.frame_counter=0;r.frame=4}
            d2_grav(r,0.4,10.0)}
        else if k.flag8{
            if r.ai[1]>0.0{if r.frame<36||r.frame>=42{r.frame_counter=0;r.frame=36}if r.ai[1]==40.0||(t==1113&&r.ai[1]==30.0){r.frame_counter=0}
                r.frame_counter+=1;let mut n=r.frame_counter/3;if n>=6{n=11-n}if n<0{n=0}r.frame=36+n;
                if r.frame!=36&&r.frame_counter<10{return Ok(present(state,840,901))}}
            else if r.velocity_y==0.0{r.local_ai[1]=0.0;
                let cycle=|r:&mut ProjectileRecord,lo:i32,hi:i32|{if r.frame<lo||r.frame>=hi{r.frame=lo}r.frame_counter+=1;if r.frame_counter>=4{r.frame_counter=0;r.frame+=1;if r.frame>=hi{r.frame=lo}}};
                if f33&f9{cycle(r,45,53)}else if f33{cycle(r,18,26)}
                else if d2_fast(r.velocity_x,0.8){d2_walk(r);if r.frame<28||r.frame>=36{r.frame=28}if r.frame_counter>=10{r.frame_counter=0;r.frame+=1;if r.frame>=36{r.frame=28}}}
                else{r.frame=18;r.frame_counter=0}}
            else if r.velocity_y<0.0{r.frame_counter=0;r.frame=27}else if r.velocity_y>0.0{r.frame_counter=0;r.frame=27}
            d2_grav(r,0.4,10.0)}
        else if t==268{
            if r.velocity_y==0.0{if r.frame>5{r.frame_counter=0}let n=3;
                let steps=|r:&mut ProjectileRecord|->bool{if r.frame_counter<n{r.frame=0}else if r.frame_counter<n*2{r.frame=1}else if r.frame_counter<n*3{r.frame=2}else if r.frame_counter<n*4{r.frame=3}else{return false}true};
                if f33{r.frame_counter+=1;if !steps(r){r.frame_counter=n*4}}
                else{r.velocity_x*=0.8;r.frame_counter+=1;
                    if !steps(r){if f2|f3{r.velocity_x*=2.0;r.frame=4;r.velocity_y=-6.1;r.frame_counter=0;return Ok(present(state,841,901))}r.frame_counter=n*4}}}
            else if r.velocity_y<0.0{r.frame_counter=0;r.frame=5}else{r.frame=4;r.frame_counter=3}
            d2_grav(r,0.4,10.0)}
        else if t==269{
            if r.velocity_y>=0.0&&(r.velocity_y as f64)<=0.8{if f33{d2_idle(r)}else if d2_fast(r.velocity_x,0.8){return Ok(present(state,842,902))}else{d2_idle(r)}}
            else{r.frame_counter=0;r.frame=2}
            d2_grav(r,0.4,10.0)}
        else if t==313{
            if d2_walls(r)?>1{d2_resize(r,34);
                let(v17x,v17y)=(r.position_x+r.width as f32*0.5,r.position_y+r.height as f32*0.5);
                let mut n221=p.center_x-v17x;let mut n222=p.center_y-v17y;let n223=((n221*n221+n222*n222)as f64).sqrt()as f32;let n224=4.0/n223;n221*=n224;n222*=n224;
                if n223<120.0{r.velocity_x*=0.9;r.velocity_y*=0.9;if ((r.velocity_x.abs()+r.velocity_y.abs())as f64)<0.1{r.velocity_x*=0.0;r.velocity_y*=0.0}}
                else{r.velocity_x=(r.velocity_x*9.0+n221)/10.0;r.velocity_y=(r.velocity_y*9.0+n222)/10.0}
                if n223>=120.0{r.sprite_direction=r.direction;let d=(-r.direction)as f32;r.rotation=to_rotation(r.velocity_x*d,r.velocity_y*d)}
                r.frame_counter+=(r.velocity_x.abs()+r.velocity_y.abs())as i32;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>10{r.frame=5}if r.frame<5{r.frame=10}}
            else{r.rotation=0.0;if r.direction==-1{r.sprite_direction=1}if r.direction==1{r.sprite_direction=-1}d2_resize(r,30);
                if r.velocity_y>=0.0&&(r.velocity_y as f64)<=0.8{if f33{d2_idle(r)}else if d2_fast(r.velocity_x,0.8){d2_walk(r);if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>3{r.frame=0}}else{d2_idle(r)}}
                else{r.frame_counter=0;r.frame=4}
                d2_grav(r,0.4,10.0)}}
        else if k.flag7{
            let(cx,cy)=(r.position_x+r.width as f32/2.0,r.position_y+r.height as f32/2.0);
            if d2_walls(r)?>1{let n227=9.0f32;let mut n228=(40*(r.minion_pos+1))as f32;let mut v=(p.center_x-cx,p.center_y-cy);if f29{v=v15;n228=10.0}
                let vl=d2_len(v.0,v.1);
                if vl<n228{r.velocity_x*=0.9;r.velocity_y*=0.9;if ((r.velocity_x.abs()+r.velocity_y.abs())as f64)<0.1{r.velocity_x*=0.0;r.velocity_y*=0.0}}
                else if vl<800.0||!f29{let(nx,ny)=safe_normalize_or(v.0,v.1,(0.0,0.0));let inv=1.0f32/10.0;r.velocity_x=(r.velocity_x*9.0+nx*n227)*inv;r.velocity_y=(r.velocity_y*9.0+ny*n227)*inv}
                if d2_len(v.0,v.1)>=n228{r.sprite_direction=r.direction;r.rotation=to_rotation(r.velocity_x,r.velocity_y)+std::f32::consts::PI/2.0}
                else{r.rotation=to_rotation(v.0,v.1)+std::f32::consts::PI/2.0}
                r.frame_counter+=(r.velocity_x.abs()+r.velocity_y.abs())as i32;if r.frame_counter>8{r.frame+=1;r.frame_counter=0}if r.frame>7{r.frame=4}if r.frame<4{r.frame=7}}
            else{if !f30{r.rotation=0.0}r.sprite_direction=-r.direction;
                if !f30&&r.frame>=4&&r.frame<=7{let mut v18=(p.center_x-cx,p.center_y-cy);if f29{v18=v15}let n229=0.0-v18.1;
                    if !(v18.1>0.0){if n229<120.0{r.velocity_y=-10.0}else if n229<210.0{r.velocity_y=-13.0}else if n229<270.0{r.velocity_y=-15.0}else if n229<310.0{r.velocity_y=-17.0}else if n229<380.0{r.velocity_y=-18.0}}}
                if f30{r.frame_counter+=1;if r.frame_counter>4{r.frame+=1;r.frame_counter=0}if r.frame>=8{r.frame=4}if r.frame<=3{r.frame=7}}
                else if r.velocity_y>=0.0&&r.velocity_y<=0.8{if f33{d2_idle(r)}else if r.velocity_x< -0.8||r.velocity_x>0.8{d2_walk(r);if r.frame_counter>8{r.frame+=1;r.frame_counter=0}if r.frame>2{r.frame=0}}else{d2_idle(r)}}
                else{r.frame_counter=0;r.frame=3}
                d2_grav(r,0.4,10.0)}}
        else if matches!(t,314|319|236|499|765){
            // The "velocity.Y in [0, 0.8]" walkers: (first walk frame, counter limit, wrap test, air frame).
            if r.velocity_y>=0.0&&(r.velocity_y as f64)<=0.8{
                if f33{d2_idle(r)}
                else if d2_fast(r.velocity_x,0.8){
                    match t{236|499=>{if r.frame<2{r.frame=2}}765=>{if r.frame<1{r.frame=1}}_=>{}}
                    d2_walk(r);let lim=if t==319{8}else{6};if r.frame_counter>lim{r.frame+=1;r.frame_counter=0}
                    match t{314=>{if r.frame>6{r.frame=1}}319=>{if r.frame>5{r.frame=2}}236=>{if r.frame>8{r.frame=2}}499=>{if r.frame>=8{r.frame=2}}_=>{if r.frame>=6{r.frame=1}}}}
                else{d2_idle(r)}}
            else{match t{314=>{r.frame_counter=0;r.frame=7}765=>d2_idle(r),_=>{r.frame_counter=0;r.frame=1}}}
            d2_grav(r,0.4,10.0)}
        else if t==266{
            if r.velocity_y!=0.0{r.frame_counter+=1;if r.frame_counter>4{r.frame_counter=0;r.frame+=1}if r.frame==0||r.frame>=8{r.frame=1}}
            else{if f33{r.sprite_direction=-1;if p.center_x<r.position_x+r.width as f32/2.0{r.sprite_direction=1}}
                r.frame_counter+=1;if r.frame_counter>7{r.frame_counter=0;r.frame+=1;if r.frame==1{r.frame=5}}if (r.frame>=1&&r.frame<=4)||r.frame>=8{r.frame=0}}
            if r.wet!=0&&p.position_y+(p.height as f32)<r.position_y+r.height as f32&&r.local_ai[0]==0.0{if r.velocity_y> -4.0{r.velocity_y-=0.2}if r.velocity_y>0.0{r.velocity_y*=0.95}}
            else{r.velocity_y+=0.4}
            if r.velocity_y>10.0{r.velocity_y=10.0}}
        else if t==334{
            let settle=|r:&mut ProjectileRecord|{if r.frame>0{r.frame_counter+=2;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>=7{r.frame=0}}else{d2_idle(r)}};
            if r.velocity_y==0.0{if f33{settle(r)}
                else if d2_fast(r.velocity_x,0.8){r.frame_counter+=((r.velocity_x as f64)*0.75).abs()as i32;r.frame_counter+=1;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>=7||r.frame<1{r.frame=1}}
                else{settle(r)}}
            else if r.velocity_y<0.0{r.frame_counter=0;r.frame=2}else if r.velocity_y>0.0{r.frame_counter=0;r.frame=4}
            d2_grav(r,0.4,10.0)}
        else if matches!(t,353|111|112|398){
            if r.velocity_y==0.0{if f33{d2_idle(r)}
                else if d2_fast(r.velocity_x,0.8){d2_walk(r);let lim=if t==398{10}else{6};if r.frame_counter>lim{r.frame+=1;r.frame_counter=0}
                    match t{353=>{if r.frame>9{r.frame=2}}111=>{if r.frame>=7{r.frame=0}}112=>{if r.frame>=3{r.frame=0}}_=>{if r.frame>6{r.frame=0}}}}
                else{d2_idle(r)}}
            else{match t{353=>{if r.velocity_y<0.0||r.velocity_y>0.0{r.frame_counter=0;r.frame=1}}
                111=>{if r.velocity_y<0.0{r.frame_counter=0;r.frame=4}else if r.velocity_y>0.0{r.frame_counter=0;r.frame=6}}
                112=>{r.frame_counter=0;r.frame=1}
                _=>{r.frame_counter=0;r.frame=5}}}
            d2_grav(r,0.4,10.0)}
        else if t==127||t==200{
            if r.velocity_y==0.0{if f33{d2_idle(r)}else if d2_fast(r.velocity_x,0.1){d2_walk(r);if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>5{r.frame=0}}else{d2_idle(r)}}
            else if t==127{d2_idle(r)}
            else{r.rotation=r.velocity_x*0.1;r.frame_counter+=1;if r.velocity_y<0.0{r.frame_counter+=2}if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>9{r.frame=6}if r.frame<6{r.frame=6}}
            if t==127{d2_grav(r,0.4,10.0)}else{d2_grav(r,0.1,4.0)}}
        else if t==208{
            if (r.velocity_y==0.0)&f33{let px=p.position_x+(p.width/2)as f32;let mx=r.position_x+(r.width/2)as f32;if px<mx{r.direction=-1}else if px>mx{r.direction=1}r.rotation=0.0;r.frame=0}
            else{r.rotation=r.velocity_x*0.075;r.frame_counter+=1;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>4{r.frame=1}if r.frame<1{r.frame=1}}
            d2_grav(r,0.1,4.0)}
        else if t==209{
            if r.alpha>0{r.alpha-=5;if r.alpha<0{r.alpha=0}}
            if r.velocity_y==0.0{if f33{d2_idle(r)}else if d2_fast(r.velocity_x,0.1){d2_walk(r);if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>11{r.frame=2}if r.frame<2{r.frame=2}}else{d2_idle(r)}}
            else{r.frame=1;r.frame_counter=0;r.rotation=0.0}
            d2_grav(r,0.4,10.0)}
        else if t==324{
            if r.velocity_y==0.0{if d2_fast(r.velocity_x,0.1){d2_walk(r);if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>5{r.frame=2}if r.frame<2{r.frame=2}}else{d2_idle(r)}}
            else{r.frame_counter=0;r.frame=1}
            d2_grav(r,0.4,14.0)}
        else if t==210{
            if r.velocity_y==0.0{if d2_fast(r.velocity_x,0.1){d2_walk(r);if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>6{r.frame=0}}else{d2_idle(r)}}
            else{r.rotation=r.velocity_x*0.05;r.frame_counter+=1;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>11{r.frame=7}if r.frame<7{r.frame=7}}
            d2_grav(r,0.4,10.0)}
        state.phase=1000;Err(AI26_NEXT)}
    // Gravity after flag8's fire dust / 268's hop dust.
    901=>{d2_grav(&mut state.record,0.4,10.0);state.phase=1000;Err(AI26_NEXT)}
    // 269's walk after its dust.
    902=>{let r=&mut state.record;d2_walk(r);if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>3{r.frame=0}d2_grav(r,0.4,10.0);state.phase=1000;Err(AI26_NEXT)}
    _=>Err(-4),
    }
}
