// Style 26 segment C (see the contract above ai26_advance in projectile.rs): pristine 62583-63352, the walking mode up to
// (not including) `bool flag33`.
//   600       flag10's target search and side flags (the slimes and the Pals); a shot draws three Next() values:
//   601-603   the draws, then host command 150 (NewProjectile + timeLeft 300)
//   610       the 266/flag7 target search; flag7's contact push (host command 151 runs the 390-392 peer loop)
//   611       the 266/flag7 side flags, friendly and the jump at a target above
//   620       speeds, flag2/flag3 movement, flag4/flag5, StepUp, the jumps, the speed clamp and the directions
// Locals across yields: extra[0]/[1] num131/num132 (or num159/num160), extra[2]/[3] the first two draws (or num161),
// scratch_0 num163, scratch_1 1 when 266/flag7's search ran. flag29/flag30 go to scratch_2, vector15 to extra[6]/[7].
#![allow(unused_imports,unused_variables)]
use super::*;

const AI26C_SPAWN:u16=150;
const AI26C_PEER_PUSH:u16=151;

fn solid_tile_allow_bottom_slope(x:i32,y:i32,mx:i32,my:i32)->Result<bool,i32>{
    let mut out=0i32;let status=crate::tile_grid::trs_worldgen_solid_tile(5,x,y,0,mx,my,&mut out);if status!=0{return Err(status)}Ok(out!=0)
}

pub(super) fn ai26_seg_c(state:&mut ProjectileAiContextState,host_value:i32,host_float:f32,host_bool:u8,players:&[ProjectileAiPlayer],npcs:&[ProjectileAiNpc],peers:&[ProjectileAiContextPeer])->Result<KillCommand,i32>{
    let owner=state.record.owner;if !(0..players.len()as i32).contains(&owner){return Err(-5)}let p=players[owner as usize];let k=Ai26::of(state.record.projectile_type);let t=k.t;
    let(mx,my)=(state.input.max_tiles_x,state.input.max_tiles_y);
    let cmd=|state:&mut ProjectileAiContextState,kind:u16,next:u16|{state.phase=next;state.waiting=kind;p25_ai_command(kind)};
    let rng=|state:&mut ProjectileAiContextState,a:i32,b:i32,next:u16|{let mut c=cmd(state,P25_AI_RNG_RANGE,next);c.ints[0]=a;c.ints[1]=b;c};
    let fx=|v:i32|f32::from_bits(v as u32);let bx=|v:f32|v.to_bits()as i32;
    let owned=p.minion_attack_target;
    let owned_npc=if owned>=0&&(owned as usize)<npcs.len()&&npcs[owned as usize].chaseable!=0{Some(npcs[owned as usize])}else{None};
    let surface=state.input.world_surface*16.0;
    loop{match state.phase{
        // flag10 (the slimes 191-194 and the Pals 1094/1113): the attack timer, the search and the side flags.
        600=>{if !k.flag10{state.phase=610;continue}
            let mut f2=ai26_bit(state,AI26_FLAG2);let mut f3=ai26_bit(state,AI26_FLAG3);let mut f9=ai26_bit(state,AI26_FLAG9);
            let r=&mut state.record;let mut num128=(40*r.minion_pos)as f32;let mut num129=30;let num130=60;if k.flag8{num129=if t==1113{30}else{42}}
            r.local_ai[0]-=1.0;if r.local_ai[0]<0.0{r.local_ai[0]=0.0}
            let flag27=k.flag8;if flag27&&r.ai[1]>0.0{r.ai[1]-=1.0}let mut flag28=r.ai[1]<=0.0;if k.flag8&&(r.alpha>0||r.local_ai[0]>0.0){flag28=false}if !flag27&&r.ai[1]>0.0{r.ai[1]-=1.0}
            let mut shoot=None;
            if flag28{let(mut num131,mut num132)=(r.position_x,r.position_y);let mut num133=100000.0f32;let mut num134=num133;let mut num135=-1i32;let num136=20.0f32;
                let(hx,hy)=(r.position_x+(r.width/2)as f32,r.position_y+(r.height/2)as f32);
                if let Some(n)=owned_npc{let(n137,n138)=(n.position_x+(n.width/2)as f32,n.position_y+(n.height/2)as f32);let n139=(hx-n137).abs()+(hy-n138).abs();
                    if n139<num133{if num135==-1&&n139<=num134{num134=n139;num131=n137;num132=n138}
                        if crate::tile_grid::projectile_can_hit(r.position_x as i32,r.position_y as i32,r.width,r.height,n.position_x as i32,n.position_y as i32,n.width,n.height)?{num133=n139;num131=n137;num132=n138;num135=owned}}}
                if num135==-1{for (i,n) in npcs.iter().copied().enumerate().take(NPC_SLOTS){if n.chaseable==0{continue}
                    let(n141,n142)=(n.position_x+(n.width/2)as f32,n.position_y+(n.height/2)as f32);let n143=(hx-n141).abs()+(hy-n142).abs();
                    if n143<num133{if num135==-1&&n143<=num134{num134=n143;num131=n141+n.velocity_x*num136;num132=n142+n.velocity_y*num136}
                        if crate::tile_grid::projectile_can_hit(r.position_x as i32,r.position_y as i32,r.width,r.height,n.position_x as i32,n.position_y as i32,n.width,n.height)?{num133=n143;num131=n141+n.velocity_x*num136;num132=n142+n.velocity_y*num136;num135=i as i32}}}}
                if num135==-1&&num134<num133{num133=num134}
                if num135!=-1{f9=false}
                let mut num144=400.0f32;if (r.position_y as f64)>surface{num144=200.0}
                let mut num145=450;if t==1113{num145+=180;num128+=360.0}
                if num133<num144+num128&&num135==-1{let num146=num131-hx;if num146< -5.0{f2=true;f3=false}else if num146>5.0{f3=true;f2=false}}
                else if num135>=0&&num133<800.0+num128{r.local_ai[0]=num130 as f32;let num147=num131-hx;
                    if num147>num145 as f32||num147<(-num145)as f32{if num147< -50.0{f2=true;f3=false}else if num147>50.0{f3=true;f2=false}}
                    else if owner==state.input.my_player{r.ai[1]=num129 as f32;shoot=Some((num131,num132))}}}
            ai26_set_bit(state,AI26_FLAG2,f2);ai26_set_bit(state,AI26_FLAG3,f3);ai26_set_bit(state,AI26_FLAG9,f9);
            if let Some((x,y))=shoot{state.extra[0]=bx(x);state.extra[1]=bx(y);return Ok(rng(state,-20,21,601))}
            state.phase=610}
        601=>{state.extra[2]=host_value;return Ok(rng(state,0,100,602))}
        602=>{state.extra[3]=host_value;let n150=if k.flag8{0}else{20};return Ok(rng(state,-n150,n150+1,603))}
        603=>{let(num131,num132)=(fx(state.extra[0]),fx(state.extra[1]));let(d1,d2,d3)=(state.extra[2],state.extra[3],host_value);
            let num129=if k.flag8{if t==1113{30}else{42}}else{30};
            let r=&mut state.record;let mut v14=(r.position_x+r.width as f32*0.5,r.position_y+(r.height/2)as f32-8.0);
            let mut num148=num131-v14.0+d1 as f32;let mut num149=num148.abs()*0.1;num149=num149*d2 as f32*0.001;
            let mut num151=num132-v14.1+d3 as f32-num149;let mut num152=((num148*num148+num151*num151)as f64).sqrt()as f32;num152=11.0/num152;num148*=num152;num151*=num152;
            let mut num153=0;let num154=r.damage;let mut num155=195;
            if k.flag8{if num148<0.0{r.direction=-1}if num148>0.0{r.direction=1}v14.1-=2.0;num155=1097;v14.0+=num148*1.0;v14.1+=num151*1.0;r.local_ai[0]=num129 as f32;r.local_ai[2]-=1.0;
                if t==1113{num153=3;if r.local_ai[2]<= -3.0{r.local_ai[2]=0.0;num153=1}}}
            // The spawn's direction and netUpdate writes come after NewProjectile in pristine; NewProjectile doesn't read them.
            if num148<0.0{r.direction=-1}if num148>0.0{r.direction=1}r.flags_0|=1<<12;let kb=r.knock_back;
            let mut c=cmd(state,AI26C_SPAWN,610);c.ints[0]=num155;c.ints[1]=num154;c.ints[2]=num153;c.floats[0]=v14.0;c.floats[1]=v14.1;c.floats[2]=num148;c.floats[3]=num151;c.floats[4]=kb;return Ok(c)}
        // 266 (the Crimson heart) and flag7 (the hornets 390-392): the search, flag29/vector15, flag7's contact push.
        610=>{ai26_set_bit(state,AI26_FLAG29,false);ai26_set_bit(state,AI26_FLAG30,false);state.extra[6]=bx(0.0);state.extra[7]=bx(0.0);state.scratch_1=0;
            if !(t==266||k.flag7){state.phase=620;continue}
            let r=&mut state.record;r.local_ai[0]-=1.0;if r.local_ai[0]<0.0{r.local_ai[0]=0.0}
            if r.ai[1]>0.0{r.ai[1]-=1.0;state.phase=620;continue}
            let(mut num159,mut num160)=(r.position_x,r.position_y);let mut num161=100000.0f32;let mut num162=num161;let mut num163=-1i32;
            let(hx,hy)=(r.position_x+(r.width/2)as f32,r.position_y+(r.height/2)as f32);
            if let Some(n)=owned_npc{let(x,y)=(n.position_x+n.width as f32/2.0,n.position_y+n.height as f32/2.0);let n164=(hx-x).abs()+(hy-y).abs();
                if n164<num161{if num163==-1&&n164<=num162{num162=n164;num159=x;num160=y}
                    if crate::tile_grid::projectile_can_hit(r.position_x as i32,r.position_y as i32,r.width,r.height,n.position_x as i32,n.position_y as i32,n.width,n.height)?{num161=n164;num159=x;num160=y;num163=owned}}}
            if num163==-1{for (i,n) in npcs.iter().copied().enumerate().take(NPC_SLOTS){if n.chaseable==0{continue}
                let(n166,n167)=(n.position_x+(n.width/2)as f32,n.position_y+(n.height/2)as f32);let n168=(hx-n166).abs()+(hy-n167).abs();
                if n168<num161{if num163==-1&&n168<=num162{num162=n168;num159=n166;num160=n167}
                    if crate::tile_grid::projectile_can_hit(r.position_x as i32,r.position_y as i32,r.width,r.height,n.position_x as i32,n.position_y as i32,n.width,n.height)?{num161=n168;num159=n166;num160=n167;num163=i as i32}}}}
            if k.flag7&&!crate::tile_grid::projectile_solid_collision(r.position_x,r.position_y,r.width,r.height,mx,my)?{r.flags_0|=1<<15}
            let mut flag30=false;
            if num163==-1&&num162<num161{num161=num162}
            else if num163>=0{let(cx,cy)=(r.position_x+r.width as f32/2.0,r.position_y+r.height as f32/2.0);let v15=(num159-cx,num160-cy);
                state.extra[6]=bx(v15.0);state.extra[7]=bx(v15.1);
                if k.flag7{let n=*npcs.get(num163 as usize).ok_or(-5)?;
                    if n.position_y>r.position_y+r.height as f32{let x=(cx/16.0)as i32;let y=((r.position_y+r.height as f32+1.0)/16.0)as i32;
                        let(present,active,_,_,_,platform)=crate::tile_grid::projectile_tile_bits(x,y)?;if present&&active&&platform{r.flags_0&=!(1<<15)}}
                    let(ax,ay,aw,ah)=(r.position_x as i32,r.position_y as i32,r.width,r.height);let num171=10;
                    let(bx_,by,bw,bh)=(n.position_x as i32-num171,n.position_y as i32-num171,n.width+num171*2,n.height+num171*2);
                    if bx_<ax+aw&&ax<bx_+bw&&by<ay+ah&&ay<by+bh{flag30=true;
                        let(ncx,ncy)=(n.position_x+n.width as f32/2.0,n.position_y+n.height as f32/2.0);let mut v16=(ncx-cx,ncy-cy);
                        if r.velocity_y>0.0&&v16.1<0.0{r.velocity_y*=0.5}if r.velocity_y<0.0&&v16.1>0.0{r.velocity_y*=0.5}
                        if r.velocity_x>0.0&&v16.0<0.0{r.velocity_x*=0.5}if r.velocity_x<0.0&&v16.0>0.0{r.velocity_x*=0.5}
                        if (((v16.0*v16.0+v16.1*v16.1)as f64).sqrt()as f32)>14.0{v16=xna_normalize_f32(v16.0,v16.1);v16.0*=14.0;v16.1*=14.0}
                        r.rotation=(r.rotation*5.0+to_rotation(v16.0,v16.1)+std::f32::consts::PI/2.0)/6.0;
                        let inv=1.0f32/10.0;r.velocity_x=(r.velocity_x*9.0+v16.0)*inv;r.velocity_y=(r.velocity_y*9.0+v16.1)*inv}}
                ai26_set_bit(state,AI26_FLAG29,true)}
            ai26_set_bit(state,AI26_FLAG30,flag30);
            state.extra[0]=bx(num159);state.extra[1]=bx(num160);state.extra[2]=bx(num161);state.scratch_0=num163;state.scratch_1=1;
            if flag30{return Ok(cmd(state,AI26C_PEER_PUSH,611))}
            state.phase=611}
        611=>{if state.scratch_1==1{let(num159,num160,num161,num163)=(fx(state.extra[0]),fx(state.extra[1]),fx(state.extra[2]),state.scratch_0);
                let mut f2=ai26_bit(state,AI26_FLAG2);let mut f3=ai26_bit(state,AI26_FLAG3);
                let r=&mut state.record;let num157=(40*r.minion_pos)as f32;let num158=60;let hx=r.position_x+(r.width/2)as f32;
                let mut num174=300.0f32;if (r.position_y as f64)>surface{num174=150.0}if k.flag7{num174=500.0;if (r.position_y as f64)>surface{num174=250.0}}
                if num161<num174+num157&&num163==-1{let num175=num159-hx;if num175< -5.0{f2=true;f3=false}else if num175>5.0{f3=true;f2=false}}
                let mut flag31=false;if k.flag7&&r.local_ai[1]>0.0{flag31=true;r.local_ai[1]-=1.0}
                if num163>=0&&num161<800.0+num157{r.flags_0|=1<<8;r.local_ai[0]=num158 as f32;let num176=num159-hx;
                    if num176< -10.0{f2=true;f3=false}else if num176>10.0{f3=true;f2=false}
                    let cy=r.position_y+r.height as f32/2.0;
                    if num160<cy-100.0&&num176> -50.0&&num176<50.0&&r.velocity_y==0.0{let num177=(num160-cy).abs();
                        if num177<120.0{r.velocity_y=-10.0}else if num177<210.0{r.velocity_y=-13.0}else if num177<270.0{r.velocity_y=-15.0}else if num177<310.0{r.velocity_y=-17.0}else if num177<380.0{r.velocity_y=-18.0}}
                    if flag31{r.flags_0&=!(1<<8);if r.velocity_x<0.0{f2=true}else if r.velocity_x>0.0{f3=true}}}
                else{r.flags_0&=!(1<<8)}
                ai26_set_bit(state,AI26_FLAG2,f2);ai26_set_bit(state,AI26_FLAG3,f3)}
            state.scratch_1=0;state.phase=620}
        // The walk: speeds, the side flags' acceleration, the jump probes, StepUp, the clamp and the directions.
        620=>{let mut f2=ai26_bit(state,AI26_FLAG2);let mut f3=ai26_bit(state,AI26_FLAG3);let mut f4=ai26_bit(state,AI26_FLAG4);let mut f5=ai26_bit(state,AI26_FLAG5);
            let f9=ai26_bit(state,AI26_FLAG9);let f11=ai26_bit(state,AI26_FLAG11);let flag30=ai26_bit(state,AI26_FLAG30);
            let r=&mut state.record;
            if r.ai[1]!=0.0||f9{f2=false;f3=false}else if k.flag10&&r.local_ai[0]==0.0{r.direction=p.direction}
            let mut flag32=true;if r.ai[1]!=0.0&&k.flag8{flag32=false;if r.velocity_y==0.0{r.velocity_x*=0.7}}
            if t==127{if (r.rotation as f64)> -0.1&&(r.rotation as f64)<0.1{r.rotation=0.0}else if r.rotation<0.0{r.rotation+=0.1}else{r.rotation-=0.1}}
            else if t!=313&&!flag30{r.rotation=0.0}
            if !k.flag7{r.flags_0|=1<<15}
            let mut num178=0.08f32;let mut num179=6.5f32;
            if t==127{num179=2.0;num178=0.04}if t==112{num179=6.0;num178=0.06}if t==1094||t==1113{num179=6.0;num178=0.03}if t==334{num179=8.0;num178=0.08}
            if t==268{num179=8.0;num178=0.4}if t==324{num178=0.1;num179=3.0}if t==858{num178=0.3;num179=7.0}
            let pspeed=p.velocity_x.abs()+p.velocity_y.abs();
            if k.flag10||t==266||k.flag7||matches!(t,816|821|825|859|860|881|884|890|891|897|899|900|934|956|958|959|960|994|998|1003|1004|1027|1095|1096){
                num179=6.0;num178=0.2;if num179<pspeed{num179=pspeed;num178=0.3}if k.flag10{num178*=2.0}if t==1027{num178*=1.5}}
            if t==875{num179=7.0;num178=0.25;if num179<pspeed{num179=pspeed;num178=0.35}}
            if k.flag7{num178*=2.0}if f11{num179=6.0}
            if f2{if (r.velocity_x as f64)> -3.5{r.velocity_x-=num178}else{r.velocity_x-=num178*0.25}}
            else if f3{if (r.velocity_x as f64)<3.5{r.velocity_x+=num178}else{r.velocity_x+=num178*0.25}}
            else{r.velocity_x*=0.9;if r.velocity_x>=0.0-num178&&r.velocity_x<=num178{r.velocity_x=0.0}}
            if t==208{r.velocity_x*=0.95;if (r.velocity_x as f64)> -0.1&&(r.velocity_x as f64)<0.1{r.velocity_x=0.0}f2=false;f3=false}
            if f2||f3{let mut x=((r.position_x+(r.width/2)as f32)as i32)/16;let y=((r.position_y+(r.height/2)as f32)as i32)/16;if t==236{x+=r.direction}if f2{x-=1}if f3{x+=1}x+=r.velocity_x as i32;
                if x>=0&&y>=0&&x<mx&&y<my&&crate::tile_grid::projectile_worldgen_solid_tile(x,y)?{let(present,ty)=crate::tile_grid::projectile_tile_active_type(x,y)?;
                    let(tp,_,_,_,_,_)=crate::tile_grid::projectile_tile_bits(x,y)?;if tp&&ty!=10&&ty!=388{f5=true}}}
            if p.position_y+p.height as f32-8.0>r.position_y+r.height as f32{f4=true}
            if t==268&&r.frame_counter<10{f5=false}if t==860&&r.velocity_x!=0.0{f5=true}if (t==881||t==934)&&r.velocity_x!=0.0{f5=true}
            let e=crate::collision_remaining::TrsEntityState{x:r.position_x,y:r.position_y,velocity_x:r.velocity_x,velocity_y:r.velocity_y,width:r.width,height:r.height,step_speed:r.step_speed,gfx_off_y:r.gfx_off_y};
            let e=crate::collision_remaining::projectile_step_up(e,mx,my)?;r.position_x=e.x;r.position_y=e.y;r.velocity_x=e.velocity_x;r.velocity_y=e.velocity_y;r.step_speed=e.step_speed;r.gfx_off_y=e.gfx_off_y;
            if r.velocity_y==0.0||t==200{
                // `WorldGen.SolidTile(num182, j2)` with a discarded result (no side effects) is skipped.
                if f5{let x=((r.position_x+(r.width/2)as f32)as i32)/16;let y=((r.position_y+r.height as f32)as i32)/16;
                    let hit=solid_tile_allow_bottom_slope(x,y,mx,my)?||{let(_,_,_,half,slope,_)=crate::tile_grid::projectile_tile_bits(x,y)?;half||slope>0}||t==200;
                    if hit{if t==200{r.velocity_y=-3.1}
                        else{let mut x=((r.position_x+(r.width/2)as f32)as i32)/16;let y=((r.position_y+(r.height/2)as f32)as i32)/16;if f2{x-=1}if f3{x+=1}x+=r.velocity_x as i32;
                            let s=|dy:i32|crate::tile_grid::projectile_worldgen_solid_tile(x,y-dy);
                            r.velocity_y=if !s(1)?&&!s(2)?{-5.1}else if !s(2)?{-7.1}else if s(5)?{-11.1}else if s(4)?{-10.1}else{-9.1}}
                        if t==127{r.ai[0]=1.0}}}
                else if t==266&&(f2||f3){r.velocity_y-=6.0}}
            if r.velocity_x>num179{r.velocity_x=num179}if r.velocity_x<0.0-num179{r.velocity_x=0.0-num179}
            if flag32{if r.velocity_x<0.0{r.direction=-1}if r.velocity_x>0.0{r.direction=1}if r.velocity_x>num178&&f3{r.direction=1}if r.velocity_x<0.0-num178&&f2{r.direction=-1}}
            if t!=313{if r.direction==-1{r.sprite_direction=1}if r.direction==1{r.sprite_direction=-1}}
            if matches!(t,398|958|960|956|959|994|1095|1096|1094|1113){r.sprite_direction=r.direction}
            ai26_set_bit(state,AI26_FLAG2,f2);ai26_set_bit(state,AI26_FLAG3,f3);ai26_set_bit(state,AI26_FLAG4,f4);ai26_set_bit(state,AI26_FLAG5,f5);
            state.scratch_0=0;state.scratch_1=0;state.phase=800;return Err(AI26_NEXT)}
        _=>return Err(-4),
    }}
}
