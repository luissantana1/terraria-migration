// Style 26 segment B (see the contract above ai26_advance in projectile.rs): pristine 61364-62582, the 209/956/1027
// rejoin and the fly-back mode (ai[0] != 0, not flag11). Neither branch: segment C (600). Both end at the tail (1000).
// Phases: 400 the branch test and the rejoin, 401 the rejoin's fade-in; 410 the fly-back movement, 411 flag6's frame
// roll, 412 the frame chain, 413 the trail dust. Presentations (740-753): 740 1027's appear ring, 741 956's fire dust,
// 742 881/934's gore (ints[1] gore type), 743 854's gore 1269, 744 959/1095/1096's dust, 745 324's light and dust, and
// the trail dust 746 899, 747 897, 748 875, 749 860, 750 858, 751 112, 752 854, 753 the generic dust 16.
#![allow(unused_imports,unused_variables)]
use super::*;

pub(super) fn ai26_seg_b(state:&mut ProjectileAiContextState,host_value:i32,host_float:f32,host_bool:u8,players:&[ProjectileAiPlayer],npcs:&[ProjectileAiNpc],peers:&[ProjectileAiContextPeer])->Result<KillCommand,i32>{
    let owner=state.record.owner;if !(0..players.len()as i32).contains(&owner){return Err(-5)}let p=players[owner as usize];let k=Ai26::of(state.record.projectile_type);let t=k.t;
    let cmd=|state:&mut ProjectileAiContextState,kind:u16,next:u16|{state.phase=next;state.waiting=kind;p25_ai_command(kind)};
    let present=|state:&mut ProjectileAiContextState,id:i32,next:u16|{let mut c=cmd(state,P25_AI_PRESENTATION,next);c.ints[0]=id;c};
    let pi=std::f32::consts::PI;let half_pi=pi/2.0;
    loop{match state.phase{
        400=>{let r=&mut state.record;
            if (t==209||t==956||t==1027)&&r.ai[0]!=0.0{
                if p.velocity_y==0.0&&r.alpha>=100{r.position_x=p.position_x+(p.width/2)as f32-(r.width/2)as f32;r.position_y=p.position_y+p.height as f32-r.height as f32;r.ai[0]=0.0;state.phase=1000;return Err(AI26_NEXT)}
                r.velocity_x=0.0;r.velocity_y=0.0;
                if t==1027&&r.alpha<255{r.alpha=255;return Ok(present(state,740,401))}
                if t==956&&r.alpha<100{return Ok(present(state,741,401))}
                state.phase=401;continue}
            if r.ai[0]!=0.0&&!ai26_bit(state,AI26_FLAG11){state.phase=410;continue}
            state.phase=600;return Err(AI26_NEXT)}
        401=>{let r=&mut state.record;r.alpha+=5;if r.alpha>255{r.alpha=255}state.phase=1000;return Err(AI26_NEXT)}
        // The fly-back movement toward the owner.
        410=>{let(mx,my)=(state.input.max_tiles_x,state.input.max_tiles_y);
            let mut n95=0.2f32;let mut n96=200i32;if t==127{n96=100}
            if k.flag10||matches!(t,816|821|825|854|858|859|860){n95=0.5;n96=100}
            if t==875{n95=2.0;n96=100}
            state.record.flags_0&=!(1<<15);
            let(vx11,vy11)={let r=&state.record;(r.position_x+r.width as f32*0.5,r.position_y+r.height as f32*0.5)};
            let mut n97=p.position_x+(p.width/2)as f32-vx11;
            if k.flag10||t==266||k.flag7{n97-=(40*p.direction)as f32;let mut n98=700.0f32;if k.flag10{n98+=100.0}
                let mut f26=false;let mut n99=-1;
                for npc in npcs.iter(){if npc.chaseable==0{continue}let n101=npc.position_x+(npc.width/2)as f32;let n102=npc.position_y+(npc.height/2)as f32;
                    if (p.position_x+(p.width/2)as f32-n101).abs()+(p.position_y+(p.height/2)as f32-n102).abs()<n98{
                        let r=&state.record;if crate::tile_grid::projectile_can_hit(r.position_x as i32,r.position_y as i32,r.width,r.height,npc.position_x as i32,npc.position_y as i32,npc.width,npc.height)?{n99=npc.index}
                        f26=true;break}}
                if !f26{n97-=(40*state.record.minion_pos*p.direction)as f32}
                if f26&&n99>=0{state.record.ai[0]=0.0}}
            let mut n103=p.position_y+(p.height/2)as f32-vy11;if t==127{n103=p.position_y-vy11}
            let mut n104=((n97*n97+n103*n103)as f64).sqrt()as f32;let n105=n104;let mut n106=10.0f32;let n107=n104;
            if t==111{n106=11.0}if t==127{n106=9.0}if t==875{n95=1.8;n106=16.0}if t==324{n106=20.0}
            let pspeed=p.velocity_x.abs()+p.velocity_y.abs();
            if k.flag10||matches!(t,816|821|825|854|858|859|860|956|958|959|960|994|998|1003|1004|1027|1095|1096){n95=0.4;n106=12.0;if k.flag10{n95=0.8}if n106<pspeed{n106=pspeed}}
            if t==208&&pspeed>4.0{n96=-1}
            {let r=&state.record;let (px,py,w,h)=(r.position_x,r.position_y,r.width,r.height);
                if n104<n96 as f32&&p.velocity_y==0.0&&py+h as f32<=p.position_y+p.height as f32&&!crate::tile_grid::projectile_solid_collision(px,py,w,h,mx,my)?{
                    let r=&mut state.record;r.ai[0]=0.0;if r.velocity_y< -6.0{r.velocity_y=-6.0}}}
            let r=&mut state.record;
            if n104<60.0{n97=r.velocity_x;n103=r.velocity_y}else{n104=n106/n104;n97*=n104;n103*=n104}
            let spd=|r:&ProjectileRecord|r.velocity_x.abs()+r.velocity_y.abs();
            let scale=|r:&mut ProjectileRecord,f:f32|{r.velocity_x*=f;r.velocity_y*=f};
            if t==324{
                if n107>1000.0{if (spd(r)as f64)<n106 as f64-1.25{scale(r,1.025)}if (spd(r)as f64)>n106 as f64+1.25{scale(r,0.975)}}
                else if n107>600.0{if spd(r)<n106-1.0{scale(r,1.05)}if spd(r)>n106+1.0{scale(r,0.95)}}
                else if n107>400.0{if (spd(r)as f64)<n106 as f64-0.5{scale(r,1.075)}if (spd(r)as f64)>n106 as f64+0.5{scale(r,0.925)}}
                else{if (spd(r)as f64)<n106 as f64-0.25{scale(r,1.1)}if (spd(r)as f64)>n106 as f64+0.25{scale(r,0.9)}}
                r.velocity_x=(r.velocity_x*34.0+n97)/35.0;r.velocity_y=(r.velocity_y*34.0+n103)/35.0}
            else if t==875{
                if n105<n96 as f32{if r.velocity_x<n97{r.velocity_x+=n95}else if r.velocity_x>n97{r.velocity_x-=n95}if r.velocity_y<n103{r.velocity_y+=n95}else if r.velocity_y>n103{r.velocity_y-=n95}}
                else{r.velocity_x+=(n97-r.velocity_x)*0.75;r.velocity_y+=(n103-r.velocity_y)*0.75}}
            else{
                if r.velocity_x<n97{r.velocity_x+=n95;if r.velocity_x<0.0{r.velocity_x+=n95*1.5}}
                if r.velocity_x>n97{r.velocity_x-=n95;if r.velocity_x>0.0{r.velocity_x-=n95*1.5}}
                if r.velocity_y<n103{r.velocity_y+=n95;if r.velocity_y<0.0{r.velocity_y+=n95*1.5}}
                if r.velocity_y>n103{r.velocity_y-=n95;if r.velocity_y>0.0{r.velocity_y-=n95*1.5}}}
            if t==111{r.frame=7}
            if k.flag6&&r.frame<12{let mut c=cmd(state,P25_AI_RNG_RANGE,411);c.ints[0]=12;c.ints[1]=18;return Ok(c)}
            state.phase=412}
        411=>{state.record.frame=host_value;state.record.frame_counter=0;state.phase=412}
        // The sprite direction and the frame chain; a chain presentation (gore, dust, light) goes out before the trail.
        412=>{let frames=state.input.projectile_frames;let r=&mut state.record;let mut pending=0;let mut gore=0;
            if t!=313{if (r.velocity_x as f64)>0.5{r.sprite_direction=-1}else if (r.velocity_x as f64)< -0.5{r.sprite_direction=1}}
            let up=(-0.0f32,-1.0f32);
            let sign_dir=|r:&mut ProjectileRecord|{if r.velocity_x!=0.0{r.sprite_direction=math_sign(r.velocity_x)as i32}};
            let neg_sign_dir=|r:&mut ProjectileRecord|{if r.velocity_x!=0.0{r.sprite_direction=-(math_sign(r.velocity_x)as i32)}};
            let up_rot=|r:&mut ProjectileRecord|{let(x,y)=safe_normalize_or(r.velocity_x,r.velocity_y,up);r.rotation=to_rotation(x,y)+half_pi};
            let side_rot=|r:&mut ProjectileRecord|{let sd=r.sprite_direction as f32;let(x,y)=safe_normalize_or(r.velocity_x,r.velocity_y,(-sd,-0.0f32*sd));r.rotation=to_rotation(x,y)+if r.sprite_direction==-1{0.0}else{pi}};
            // frameCounter++ > n then frame++; wrap to lo when below lo (or past hi with `>=frames` style checks done inline).
            let cycle=|r:&mut ProjectileRecord,lo:i32,frames:i32|{r.frame_counter+=1;if r.frame<lo{r.frame=lo;r.frame_counter=0}if r.frame_counter>3{r.frame_counter=0;r.frame+=1;if r.frame>=frames{r.frame=lo}}};
            let pre_tick=|r:&mut ProjectileRecord,n:i32,lo:i32,hi:i32|{r.frame_counter+=1;if r.frame_counter>n{r.frame+=1;r.frame_counter=0}if r.frame<lo||r.frame>hi{r.frame=lo}};
            if k.flag8{r.frame=0;r.frame_counter=0;r.position_x=p.mounted_center_x-r.width as f32/2.0;r.position_y=p.mounted_center_y+-10.0-r.height as f32/2.0;
                r.position_x=r.position_x.floor();r.position_y=r.position_y.floor();r.rotation=0.0;r.sprite_direction=p.direction;r.direction=p.direction;r.velocity_x=r.direction as f32;r.velocity_y=0.0;
                if state.input.owner_full_rotation!=0.0||state.input.owner_mount_hidden!=0{r.alpha=255}}
            else if t==112{cycle(r,3,frames);r.rotation=r.velocity_x*0.125}
            else if t==900{sign_dir(r);cycle(r,10,frames);r.rotation=r.velocity_x*0.125}
            else if t==899{sign_dir(r);cycle(r,10,frames);let(x,y)=safe_normalize_or(r.velocity_x,r.velocity_y,(1.0,0.0));r.rotation=to_rotation(x,y);if r.velocity_x<0.0{r.rotation+=pi}}
            else if t==897{r.sprite_direction=1;cycle(r,8,frames);up_rot(r)}
            else if t==891{r.sprite_direction=1;cycle(r,9,frames);up_rot(r)}
            else if t==890{sign_dir(r);cycle(r,9,frames);r.rotation=r.velocity_x*0.025}
            else if t==884{sign_dir(r);cycle(r,9,frames);up_rot(r)}
            else if t==881||t==934{if r.frame<6||r.frame>11{pending=742;gore=if t==934{1261}else{1226}}
                r.frame_counter+=1;if r.frame_counter>4{r.frame+=1;r.frame_counter=0}if r.frame<6||r.frame>11{r.frame=6}up_rot(r)}
            else if t==875{pre_tick(r,4,7,10);side_rot(r)}
            else if t==825{pre_tick(r,4,21,25);r.rotation=r.velocity_x*0.025}
            else if t==854{if r.frame<13{pending=743}pre_tick(r,4,13,18);up_rot(r)}
            else if t==858{pre_tick(r,4,10,13);side_rot(r)}
            else if t==859{pre_tick(r,4,18,23);r.rotation=r.velocity_x*0.025}
            else if t==860{if r.frame<6{r.frame=8;r.frame_counter=0}r.frame_counter+=1;if r.frame_counter>4{r.frame+=1;r.frame_counter=0}if r.frame>13{r.frame=6}up_rot(r)}
            else if t==816{pre_tick(r,4,11,16);r.rotation=r.velocity_x*0.025}
            else if t==821{pre_tick(r,4,19,22);r.rotation=r.velocity_x*0.025}
            else if t==958{sign_dir(r);if r.frame<13{r.frame=13;r.frame_counter=0}r.frame_counter+=1;if r.frame_counter>4{r.frame+=1;r.frame_counter=0}if r.frame>16{r.frame=13}r.rotation=clamp_xna(r.velocity_x*0.025,-0.4,0.4)}
            else if t==960{sign_dir(r);r.frame=4;r.frame_counter=0;up_rot(r)}
            else if t==959||t==1095||t==1096{sign_dir(r);r.frame=11;r.frame_counter=0;r.rotation=clamp_xna(r.velocity_x*0.025,-0.4,0.4);pending=744}
            else if t==994{sign_dir(r);pre_tick(r,5,13,15);r.rotation=clamp_xna(r.velocity_x*0.025,-0.4,0.4)}
            else if t==998{neg_sign_dir(r);pre_tick(r,4,6,9);r.rotation=clamp_xna(r.velocity_x*0.025,-0.4,0.4)}
            else if t==1003{neg_sign_dir(r);pre_tick(r,3,12,15);r.rotation=clamp_xna(r.velocity_x*0.025,-0.35,0.35)}
            else if t==1004{neg_sign_dir(r);pre_tick(r,3,10,14);r.rotation=clamp_xna(r.velocity_x*0.025,-0.35,0.35)}
            else if k.flag7{let cx=r.position_x+r.width as f32/2.0;let cy=r.position_y+r.height as f32/2.0;let(present_,wall)=crate::tile_grid::projectile_tile_presence_wall((cx/16.0)as i32,(cy/16.0)as i32)?;
                if present_!=0&&wall>0{r.rotation=to_rotation(r.velocity_x,r.velocity_y)+half_pi;r.frame_counter+=(r.velocity_x.abs()+r.velocity_y.abs())as i32;if r.frame_counter>5{r.frame+=1;r.frame_counter=0}if r.frame>7{r.frame=4}if r.frame<4{r.frame=7}}
                else{pre_tick(r,2,8,10);r.rotation=r.velocity_x*0.1}}
            else if t==334{pre_tick(r,1,7,10);r.rotation=r.velocity_x*0.1}
            else if t==353{pre_tick(r,6,10,13);r.rotation=r.velocity_x*0.05}
            else if t==127{r.frame_counter+=3;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame<=5||r.frame>15{r.frame=6}r.rotation=r.velocity_x*0.1}
            else if t==269{if r.frame==6{r.frame_counter=0}else if r.frame<4||r.frame>6{r.frame_counter=0;r.frame=4}else{r.frame_counter+=1;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}}r.rotation=r.velocity_x*0.05}
            else if t==266{r.frame_counter+=1;if r.frame_counter>5{r.frame+=1;r.frame_counter=0}if r.frame<8||r.frame>=frames{r.frame=8}r.rotation=r.velocity_x*0.1}
            else if t==324{pre_tick(r,1,6,9);r.rotation=to_rotation(r.velocity_x,r.velocity_y)+1.58;pending=745}
            else if t==268{pre_tick(r,4,6,7);r.rotation=to_rotation(r.velocity_x,r.velocity_y)+1.58}
            else if t==200{r.frame_counter+=3;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame<=5||r.frame>9{r.frame=6}r.rotation=r.velocity_x*0.1}
            else if t==208{r.rotation=r.velocity_x*0.075;r.frame_counter+=1;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>4{r.frame=1}if r.frame<1{r.frame=1}}
            else if t==236{r.rotation=r.velocity_y*0.05*r.direction as f32;if r.velocity_y<0.0{r.frame_counter+=2}else{r.frame_counter+=1}if r.frame_counter>=6{r.frame+=1;r.frame_counter=0}if r.frame>12{r.frame=9}if r.frame<9{r.frame=9}}
            else if t==499{r.rotation=r.velocity_y*0.05*r.direction as f32;if r.velocity_y<0.0{r.frame_counter+=2}else{r.frame_counter+=1}if r.frame_counter>=6{r.frame+=1;r.frame_counter=0}if r.frame>=12{r.frame=8}if r.frame<8{r.frame=8}}
            else if t==765{r.rotation=r.velocity_y*0.05*r.direction as f32;r.frame_counter+=1;if r.frame_counter>=8{r.frame+=1;r.frame_counter=0}if r.frame>=10{r.frame=8}if r.frame<6{r.frame=6}}
            else if t==314{r.rotation=to_rotation(r.velocity_x,r.velocity_y)+1.58;r.frame_counter+=1;if r.frame_counter>=3{r.frame+=1;r.frame_counter=0}if r.frame>12{r.frame=7}if r.frame<7{r.frame=7}}
            else if t==319{r.rotation=r.velocity_x*0.05;r.frame_counter+=1;if r.frame_counter>=6{r.frame+=1;r.frame_counter=0}if r.frame>10{r.frame=6}if r.frame<6{r.frame=6}}
            else if t==210{r.rotation=to_rotation(r.velocity_x,r.velocity_y)+1.58;r.frame_counter+=3;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>11{r.frame=7}if r.frame<7{r.frame=7}}
            else if t==313{r.position_y+=r.height as f32;r.height=54;r.position_y-=r.height as f32;r.position_x+=(r.width/2)as f32;r.width=54;r.position_x-=(r.width/2)as f32;r.rotation+=r.velocity_x*0.01;r.frame_counter=0;r.frame=11}
            else if t==398{if (r.velocity_x as f64)>0.5{r.sprite_direction=1}else if (r.velocity_x as f64)< -0.5{r.sprite_direction=-1}pre_tick(r,4,7,10)}
            else if r.sprite_direction==-1{r.rotation=to_rotation(r.velocity_x,r.velocity_y)}
            else{r.rotation=to_rotation(r.velocity_x,r.velocity_y)+3.14}
            state.phase=413;
            if pending!=0{let mut c=present(state,pending,413);c.ints[1]=gore;return Ok(c)}}
        // The trail dust of the remaining fliers.
        413=>{state.phase=1000;
            let skip=k.flag10||matches!(t,499|765|816|821|825|859|881|884|890|891|900|934|958|959|960|994|998|1003|1004|1027|1095|1096);
            if !skip{let id=match t{899=>746,897=>747,875=>748,860=>749,858=>750,112=>751,854=>752,
                    398|390|391|392|127|200|208|210|236|266|268|269|313|314|319|324|334|353=>0,_=>753};
                if id!=0{return Ok(present(state,id,1000))}}
            return Err(AI26_NEXT)}
        _=>return Err(-4),
    }}
}
