// Style 26 segment D1 (see the contract above ai26_advance in projectile.rs): pristine 63353-64678, `bool flag33`, the
// first frame chain (956, 958, 959, 998, 1003, 1004, 1027, 1095/1096, 994, 960, 816), the 860 block and the second chain
// from 859 through 821. A type the second chain matches ends at the tail (1000); any other continues at D2 (900).
// Phases: 800 flag33 and the 956/1027 alpha dust, 801 the first chain, 802 958's idle reset draw, 803 960 after the
// tracking query, 810 the 860 block, 820 the second chain, 821-822 825's idle draws.
// scratch_0 holds flag33 (position.X - oldPosition.X == 0, recomputable by D2). Host command 160: is any player tracking
// this projectile with the piggy bank (Chester). Presentations: 800 956's fire dust, 801 1027's appear ring, 802 860's gores.
#![allow(unused_imports,unused_variables)]
use super::*;

fn d1_len(r:&ProjectileRecord)->f32{((r.velocity_x*r.velocity_x+r.velocity_y*r.velocity_y)as f64).sqrt()as f32}
fn d1_grav(r:&mut ProjectileRecord){r.velocity_y+=0.4;if r.velocity_y>10.0{r.velocity_y=10.0}}
// spriteDirection = s; if (owner.Center.X < Center.X) spriteDirection = -s.
fn d1_face(r:&mut ProjectileRecord,pcx:f32,s:i32){r.sprite_direction=s;if pcx<r.position_x+r.width as f32/2.0{r.sprite_direction=-s}}

pub(super) fn ai26_seg_d1(state:&mut ProjectileAiContextState,host_value:i32,host_float:f32,host_bool:u8,players:&[ProjectileAiPlayer],npcs:&[ProjectileAiNpc],peers:&[ProjectileAiContextPeer])->Result<KillCommand,i32>{
    let owner=state.record.owner;if !(0..players.len()as i32).contains(&owner){return Err(-5)}let p=players[owner as usize];let t=state.record.projectile_type;let pcx=p.center_x;
    let cmd=|state:&mut ProjectileAiContextState,kind:u16,next:u16|{state.phase=next;state.waiting=kind;p25_ai_command(kind)};
    let present=|state:&mut ProjectileAiContextState,id:i32,next:u16|{let mut c=cmd(state,P25_AI_PRESENTATION,next);c.ints[0]=id;c};
    loop{let f33=state.scratch_0!=0;match state.phase{
        800=>{let r=&mut state.record;state.scratch_0=(r.position_x-r.old_position_x==0.0)as i32;
            if t==956&&r.alpha>0{r.alpha-=5;if r.alpha<0{r.alpha=0}return Ok(present(state,800,801))}
            if t==1027&&r.alpha>0{r.alpha=0;return Ok(present(state,801,801))}
            state.phase=801}
        // The first chain.
        801=>{let f11=ai26_bit(state,AI26_FLAG11);let r=&mut state.record;let vy=r.velocity_y;state.phase=810;
            match t{
            956=>{if vy!=0.0{r.frame=10}else if f33{d1_face(r,pcx,1);r.frame=0}else{let n=d1_len(r);r.frame_counter+=n as i32;if r.frame_counter>7{r.frame+=1;r.frame_counter=0}if r.frame<1||r.frame>9{r.frame=1}}d1_grav(r)}
            958=>{if vy!=0.0{r.local_ai[0]=0.0;r.frame=4}
                else if f33{d1_face(r,pcx,1);r.local_ai[0]+=1.0;if r.local_ai[0]>200.0{r.frame=1+((r.local_ai[0]-200.0)as i32)/6;if r.local_ai[0]>=218.0{r.frame=0;let mut c=cmd(state,P25_AI_RNG_RANGE,802);c.ints[0]=0;c.ints[1]=100;return Ok(c)}}else{r.frame=0}}
                else{r.local_ai[0]=0.0;let n=d1_len(r);r.frame_counter+=n as i32;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame<5||r.frame>12{r.frame=5}}
                d1_grav(r)}
            959|1095|1096=>{if vy!=0.0{r.frame=if vy>0.0{10}else{9}}else if f33{d1_face(r,pcx,1);r.frame=0}else{let n=d1_len(r);r.frame_counter+=n as i32;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame<1||r.frame>8{r.frame=1}}d1_grav(r)}
            998|1003|1004=>{let lo=if t==998{0}else{2};let hi=match t{998=>5,1003=>11,_=>9};
                if vy!=0.0{r.frame=1}else if f33{d1_face(r,pcx,-1);r.frame=0}else{let n=d1_len(r);r.frame_counter+=n as i32;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame<lo||r.frame>hi{r.frame=lo}}d1_grav(r)}
            1027=>{if vy<0.0{r.frame=2}else if vy>0.0{r.frame=4}else if f33{d1_face(r,pcx,-1);r.frame=0}
                else{let n=d1_len(r)/2.0;r.frame_counter+=1.max(n as i32);if r.frame_counter>5{r.frame+=1;r.frame_counter=0}if r.frame<0||r.frame>3{r.frame=0}}
                r.rotation=0.0;if r.velocity_y!=0.0{r.rotation=r.velocity_y/10.0*(std::f32::consts::PI/4.0)*(-r.sprite_direction)as f32}d1_grav(r)}
            994=>{if vy!=0.0{r.frame=4}else if f33{d1_face(r,pcx,1);r.frame_counter+=1;if r.frame_counter>5{r.frame+=1;r.frame_counter=0}if r.frame>3{r.frame=0}}
                else{let n=d1_len(r);r.frame_counter+=n as i32;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame<5||r.frame>12{r.frame=5}}d1_grav(r)}
            960=>{if vy!=0.0{r.local_ai[0]=0.0;r.local_ai[1]=0.0;r.frame_counter=0;r.frame=4}
                else if f33{if !f11{d1_face(r,pcx,1)}
                    if r.frame>=5&&r.frame<12{r.frame_counter+=1;if r.frame_counter>3{r.frame+=1;r.frame_counter=0}if r.frame>=12{r.frame=0}}
                    else{return Ok(cmd(state,160,803))}}
                else{r.local_ai[0]=0.0;r.local_ai[1]=0.0;let val=d1_len(r);r.frame_counter+=2f32.max(val)as i32;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame<5||r.frame>12{r.frame=5}}
                d1_grav(r)}
            816=>{if vy!=0.0{r.frame=4}else if f33{d1_face(r,pcx,-1);r.frame_counter+=1;if r.frame_counter>5{r.frame+=1;r.frame_counter=0}if r.frame<0||r.frame>3{r.frame=0}}
                else{let mut n199=5;let n200=d1_len(r);if n200>4.0{n199=3}else if n200>2.0{n199=4}r.frame_counter+=1;if r.frame_counter>n199{r.frame+=1;r.frame_counter=0}if r.frame<4||r.frame>10{r.frame=4}}d1_grav(r)}
            _=>{}}}
        802=>{let r=&mut state.record;r.local_ai[0]=host_value as f32;d1_grav(r);state.phase=810}
        // 960 idle: the piggy bank tracking animation (host_bool = Chester_IsAnyPlayerTrackingThisProjectile).
        803=>{let r=&mut state.record;
            if host_bool!=0{if r.local_ai[0]==0.0{if r.local_ai[1]==0.0{r.local_ai[1]=1.0;r.frame_counter=0}r.frame=13;r.frame_counter+=1;if r.frame_counter>6{r.local_ai[0]=1.0;r.frame=14;r.frame_counter=0}}
                else{r.frame_counter+=1;if r.frame_counter>6{r.frame+=1;if r.frame>18{r.frame=14}r.frame_counter=0}}}
            else{r.local_ai[0]=0.0;if r.local_ai[1]==1.0{r.local_ai[1]=0.0;r.frame_counter=0}
                if r.frame>=12&&r.frame<=19{r.frame=19;r.frame_counter+=1;if r.frame_counter>6{r.frame=0;r.frame_counter=0}}
                else{r.frame_counter+=1;if r.frame_counter>=24{r.frame_counter=0}r.frame=r.frame_counter/6}}
            d1_grav(r);state.phase=810}
        // 860 (the shadow mimic), a separate if.
        810=>{state.phase=820;if t==860{let r=&mut state.record;let mut gore=false;
            if r.velocity_y!=0.0{r.local_ai[0]=0.0;if r.frame>=5{r.frame=5;r.frame_counter=0}else{r.frame_counter+=1;if r.frame_counter>5{r.frame+=1;r.frame_counter=0}}}
            else if r.velocity_x.abs()<1.0{
                if r.local_ai[0]>800.0{r.frame_counter+=1;if r.frame_counter>3{r.frame_counter=0;r.frame+=1;if r.frame>3{r.frame=3}}r.local_ai[0]+=1.0;if r.local_ai[0]>850.0{r.local_ai[0]=0.0}if r.frame==3&&r.local_ai[0]==820.0{gore=true}}
                else if r.frame==0{r.local_ai[0]+=1.0;r.frame=0;r.frame_counter=0}
                else{r.local_ai[0]=0.0;if r.frame>5{r.frame=5;r.frame_counter=0}r.frame_counter+=1;if r.frame_counter>4{r.frame-=1;r.frame_counter=0}}}
            // The gores read position, Center.Y and spriteDirection only, so the gravity can run before them.
            d1_grav(r);if gore{return Ok(present(state,802,820))}}}
        // The second chain, 859 ... 821.
        820=>{let r=&mut state.record;let vy=r.velocity_y;let mut matched=true;
            match t{
            859=>{if vy!=0.0{r.frame=4}
                else if f33{d1_face(r,pcx,-1);if r.frame==6{r.frame_counter+=1;if r.frame_counter>5{r.frame=0;r.frame_counter=0}}else if r.frame>3{r.frame=6;r.frame_counter=0}
                    else{r.frame_counter+=1;if r.frame_counter>5{r.frame+=1;r.frame_counter=0}if r.frame<0||r.frame>3{r.frame=0}}}
                else{let n=d1_len(r);let mut n204=8;if n<3.0{n204=4}if n<1.0{n204=2}r.frame_counter+=n as i32;if r.frame_counter>n204{r.frame+=1;r.frame_counter=0}if r.frame<5||r.frame>17{r.frame=5}}
                d1_grav(r)}
            858=>{if vy!=0.0{r.frame=1}else if f33{d1_face(r,pcx,-1);r.frame=0}else{let n=d1_len(r);r.frame_counter+=n as i32;if r.frame_counter>3{r.frame+=1;r.frame_counter=0}if r.frame<2||r.frame>9{r.frame=2}}d1_grav(r)}
            900|899|897|891|890=>{let max=match t{900|899=>9,891=>8,_=>7};r.sprite_direction=r.direction;
                if vy!=0.0{r.frame=1;r.frame_counter=0}
                else if f33{if t==891{r.sprite_direction=p.direction}else{d1_face(r,pcx,1)}r.frame=0;r.frame_counter=0}
                else{r.frame_counter+=1+(r.velocity_x*0.3).abs()as i32;if r.frame<2{r.frame=2;r.frame_counter=0}if r.frame_counter>4{r.frame+=1;r.frame_counter=0}if r.frame>max{r.frame=2}}
                d1_grav(r)}
            884=>{r.sprite_direction=r.direction;
                if vy!=0.0{r.frame=if vy<0.0{9}else{1};r.frame_counter=0}
                else if f33{d1_face(r,pcx,1);r.frame=0;r.frame_counter=0}
                else{r.frame_counter+=1+(r.velocity_x*0.5).abs()as i32;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>8{r.frame=2}}
                d1_grav(r)}
            881|934=>{d1_face(r,pcx,1);
                if vy>0.0{r.frame_counter+=1;if r.frame_counter>2{r.frame+=1;if r.frame>=2{r.frame=2}r.frame_counter=0}}
                else if vy<0.0{r.frame_counter+=1;if r.frame_counter>2{r.frame+=1;if r.frame>=5{r.frame=0}r.frame_counter=0}}
                else if r.frame==0{r.frame=0}
                else{r.frame_counter+=1;if r.frame_counter>3{r.frame+=1;if r.frame>=6{r.frame=0}r.frame_counter=0}}
                if r.wet!=0&&p.position_y+(p.height as f32)<r.position_y+r.height as f32&&r.local_ai[0]==0.0{if r.velocity_y> -4.0{r.velocity_y-=0.2}if r.velocity_y>0.0{r.velocity_y*=0.95}}
                else{r.velocity_y+=0.4}
                if r.velocity_y>10.0{r.velocity_y=10.0}}
            875=>{if vy!=0.0{r.frame=if vy<0.0{3}else{6};r.frame_counter=0}
                else if f33{d1_face(r,pcx,-1);r.frame=0;r.frame_counter=0}
                else{r.frame_counter+=1+(r.velocity_x*0.75).abs()as i32;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>6{r.frame=0}}
                d1_grav(r)}
            854=>{if vy!=0.0{r.frame=7}else if f33{d1_face(r,pcx,-1);r.frame_counter+=1;if r.frame_counter>5{r.frame+=1;r.frame_counter=0}if r.frame<0||r.frame>3{r.frame=0}}
                else{let mut n206=3;let n207=d1_len(r);if n207>4.0{n206=1}else if n207>2.0{n206=2}r.frame_counter+=1;if r.frame_counter>n206{r.frame+=1;r.frame_counter=0}if r.frame<4||r.frame>12{r.frame=4}}
                d1_grav(r)}
            825=>{if vy!=0.0{r.local_ai[0]=0.0;r.frame=12}
                else if f33{d1_face(r,pcx,-1);
                    if r.frame>=1&&r.frame<=2{r.local_ai[0]=0.0;r.frame_counter+=1;if r.frame_counter>5{r.frame+=1;r.frame_counter=0}if r.frame>2{r.frame=0}}
                    else if r.frame>=3&&r.frame<=11{r.local_ai[0]=0.0;r.frame_counter+=1;if r.frame_counter>5{r.frame+=1;r.frame_counter=0}if r.frame>11{r.frame=0}}
                    else{if r.frame==13{r.frame_counter+=1;if r.frame_counter>8{r.frame+=1;r.frame_counter=0}if r.frame==14{r.frame=0}}
                        if r.frame!=0{r.frame=13}else{r.frame=0}
                        if r.frame==0{r.local_ai[0]+=1.0;if r.local_ai[0]>300.0{let mut c=cmd(state,P25_AI_RNG_RANGE,821);c.ints[0]=0;c.ints[1]=50;return Ok(c)}}}}
                else{r.local_ai[0]=0.0;let mut n208=3;let n209=d1_len(r);if n209>4.0{n208=2}else if n209>2.0{n208=1}r.frame_counter+=1;if r.frame_counter>n208{r.frame+=1;r.frame_counter=0}if r.frame<13{r.frame=13}if r.frame>19{r.frame=14}}
                d1_grav(r)}
            821=>{if vy!=0.0{r.local_ai[0]=0.0;r.frame=12}
                else if f33{d1_face(r,pcx,-1);r.local_ai[0]+=1.0;
                    if r.local_ai[0]>400.0{let mut n210=7;if r.frame==9{n210=25}r.frame_counter+=1;if r.frame_counter>n210{r.frame+=1;r.frame_counter=0}if r.frame<5{r.frame=5}if r.frame>11{r.local_ai[0]=0.0;r.frame=0}}
                    else{r.frame_counter+=1;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame<0||r.frame>4{r.frame=0}}}
                else{r.local_ai[0]=0.0;let mut n211=4;let n212=d1_len(r);if n212>3.0{n211=3}if n212>5.0{n211=2}r.frame_counter+=1;if r.frame_counter>n211{r.frame+=1;if n211==0{r.frame+=1}r.frame_counter=0}if r.frame<13||r.frame>18{r.frame=13}}
                d1_grav(r)}
            _=>matched=false}
            state.phase=if matched{1000}else{900};return Err(AI26_NEXT)}
        // 825's idle: Main.rand.Next(50) == 0, then Main.rand.Next(2) picks frame 1 or 3.
        821=>{if host_value==0{let mut c=cmd(state,P25_AI_RNG_RANGE,822);c.ints[0]=0;c.ints[1]=2;return Ok(c)}d1_grav(&mut state.record);state.phase=1000;return Err(AI26_NEXT)}
        822=>{let r=&mut state.record;match host_value{0=>r.frame=1,1=>r.frame=3,_=>{}}d1_grav(r);state.phase=1000;return Err(AI26_NEXT)}
        _=>return Err(-4),
    }}
}
