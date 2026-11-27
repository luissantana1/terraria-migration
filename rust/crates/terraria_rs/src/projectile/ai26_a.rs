// Style 26 segment A (see the contract above ai26_advance in projectile.rs): pristine 60030-61272, the flag8 Pal held
// block (1094/1113) and the self-contained flying pets 175, 197, 198/380/774/815/817/886/892/894/901/1046, 211, 199 and
// 885/889, each of which ends the tick. Anything else continues at the leash (phase 300).
// Phases: 100 dispatch, 101 after the Pal block; 110-111 175; 120-122 197; 130-135 the 198 group; 150-152 211; 160-161 199;
// 170-171 885/889.
// Host commands: 130 the Pal held block (ai[0] >= 1000: aim, player writes, the 1106 shot, the ai[0] advance), 131 owner
// miscCounter (IntValue), 132 owner control bits (IntValue: 1 left, 2 right, 4 down, 8 up, 16 mount.Active && CanFly).
// Presentations: 710 the 12-dust teleport burst (Ints[1] dust type), 711 211's two shader dusts.
#![allow(unused_imports,unused_variables)]
use super::*;

const A_SPAWN_1106:u16=133;const A_PAL_HELD:u16=130;const A_MISC_COUNTER:u16=131;const A_CONTROLS:u16=132;

fn a_len(x:f32,y:f32)->f32{((x*x+y*y)as f64).sqrt()as f32}
fn a_solid(r:&ProjectileRecord,mx:i32,my:i32)->Result<bool,i32>{crate::tile_grid::projectile_solid_collision(r.position_x,r.position_y,r.width,r.height,mx,my)}
// The landing check shared by the flying pets: near the grounded owner and clear of tiles, ai[0] drops to 0.
fn a_land(r:&mut ProjectileRecord,p:&ProjectileAiPlayer,dist:f32,limit:f32,mx:i32,my:i32)->Result<(),i32>{
    if dist<limit&&p.velocity_y==0.0&&r.position_y+r.height as f32<=p.position_y+p.height as f32&&!a_solid(r,mx,my)?{r.ai[0]=0.0;if r.velocity_y< -6.0{r.velocity_y=-6.0}}Ok(())}
// Center = owner.Center, velocity = 0, netUpdate for the local owner.
fn a_teleport(state:&mut ProjectileAiContextState,p:&ProjectileAiPlayer){let mine=state.input.my_player==state.record.owner;let r=&mut state.record;
    r.position_x=p.center_x-r.width as f32/2.0;r.position_y=p.center_y-r.height as f32/2.0;r.velocity_x=0.0;r.velocity_y=0.0;if mine{r.flags_0|=1<<12}}
fn a_put(state:&mut ProjectileAiContextState,i:usize,v:f32){state.extra[i]=v.to_bits()as i32}
fn a_get(state:&ProjectileAiContextState,i:usize)->f32{f32::from_bits(state.extra[i]as u32)}
// The "doubled when reversing" approach: plain on both axes (`extra2` false) or with the extra step doubled on Y.
fn a_approach(r:&mut ProjectileRecord,a:f32,tx:f32,ty:f32,y_twice:bool){
    if r.velocity_x<tx{r.velocity_x+=a;if a>0.05&&r.velocity_x<0.0{r.velocity_x+=a}}
    if r.velocity_x>tx{r.velocity_x-=a;if a>0.05&&r.velocity_x>0.0{r.velocity_x-=a}}
    let b=if y_twice{a*2.0}else{a};
    if r.velocity_y<ty{r.velocity_y+=a;if a>0.05&&r.velocity_y<0.0{r.velocity_y+=b}}
    if r.velocity_y>ty{r.velocity_y-=a;if a>0.05&&r.velocity_y>0.0{r.velocity_y-=b}}}
// 199 and 885/889: the extra step applies whenever the velocity points the wrong way (no 0.05 threshold).
fn a_approach_always(r:&mut ProjectileRecord,a:f32,tx:f32,ty:f32){
    if r.velocity_x<tx{r.velocity_x+=a;if r.velocity_x<0.0{r.velocity_x+=a}}
    if r.velocity_x>tx{r.velocity_x-=a;if r.velocity_x>0.0{r.velocity_x-=a}}
    if r.velocity_y<ty{r.velocity_y+=a;if r.velocity_y<0.0{r.velocity_y+=a}}
    if r.velocity_y>ty{r.velocity_y-=a;if r.velocity_y>0.0{r.velocity_y-=a}}}

fn a_tail_175(r:&mut ProjectileRecord,n20:f32,n22:f32,n23:f32){
    if n22.abs()>n23.abs()||n20==0.05{
        if r.velocity_x<n22{r.velocity_x+=n20;if n20>0.05&&r.velocity_x<0.0{r.velocity_x+=n20}}
        if r.velocity_x>n22{r.velocity_x-=n20;if n20>0.05&&r.velocity_x>0.0{r.velocity_x-=n20}}}
    if n22.abs()<=n23.abs()||n20==0.05{
        if r.velocity_y<n23{r.velocity_y+=n20;if n20>0.05&&r.velocity_y<0.0{r.velocity_y+=n20}}
        if r.velocity_y>n23{r.velocity_y-=n20;if n20>0.05&&r.velocity_y>0.0{r.velocity_y-=n20}}}
    r.rotation=((r.velocity_y as f64).atan2(r.velocity_x as f64))as f32-1.57;
    r.frame_counter+=1;if r.frame_counter>6{r.frame+=1;r.frame_counter=0}if r.frame>1{r.frame=0}}

fn a_tail_197(r:&mut ProjectileRecord,roll:i32){
    r.local_ai[0]+=roll as f32;
    if r.local_ai[0]>10000.0{if r.local_ai[1]==0.0{r.local_ai[1]=if r.velocity_x<0.0{-1.0}else{1.0}}r.rotation+=0.25*r.local_ai[1];if r.local_ai[0]>12000.0{r.local_ai[0]=0.0}}
    else{r.local_ai[1]=0.0;let n38=r.velocity_x*0.1;let s=(r.velocity_x.abs()+r.velocity_y.abs())*0.01;
        if r.rotation>n38{r.rotation-=s;if r.rotation<n38{r.rotation=n38}}
        if r.rotation<n38{r.rotation+=s;if r.rotation>n38{r.rotation=n38}}}
    if (r.rotation as f64)>6.28{r.rotation-=6.28}if (r.rotation as f64)< -6.28{r.rotation+=6.28}}

// The 198 group's frames (after the teleport): num50 is the distance before scaling, (v7x,v7y) the offset target.
fn a_frames_198(r:&mut ProjectileRecord,p:&ProjectileAiPlayer,frames:i32,n50:f32,v7x:f32,v7y:f32){
    let t=r.projectile_type;let n42=400.0f32;let mut f18=false;let(mut n54,mut n55,mut n56)=(3,0,3);
    if t==380{n54=6}
    if t==815{n54=5;n55=0;n56=5;if n50>n42{n55=6;n56=9}}
    if t==817{n54=5;n55=0;n56=2;f18=true}
    if t==901{n54=4;n55=0;n56=5;if n50>n42/2.0{n54=3;n55=6;n56=11}}
    if t==892{n54=6;n55=0;n56=frames-1}
    if t==886||t==894{n54=4;n55=0;n56=frames-1}
    if t==774{if a_len(p.velocity_x,p.velocity_y)<2.0&&a_len(v7x,v7y)<10.0{r.direction=-p.direction;r.sprite_direction=r.direction}
        n54=6;if r.wet==0{n55+=4;n56+=4}r.rotation=r.velocity_x*0.05+(r.velocity_y*-0.05).abs()}
    if t==1046{n55=0;n56=3;if a_len(p.velocity_x,p.velocity_y)<2.0&&a_len(v7x,v7y)<10.0{r.direction=-p.direction;r.sprite_direction=r.direction}
        n54=7;let f19=n50>=n42;let f20=r.wet==0;if f19{n55=4;n56=5;n54=6}if f20{n55+=6;n56+=6}r.rotation=r.velocity_x*0.05+(r.velocity_y*-0.05).abs()}
    if f18{let n57=n54*(n56-n55)*2;r.frame_counter+=1;if r.frame_counter>=n57{r.frame_counter=0}r.frame=r.frame_counter/n54;if r.frame>n56{r.frame=n56+(n56-r.frame)}
        r.frame=clamp_xna(r.frame as f32,n55 as f32,n56 as f32)as i32}
    else if n54>0&&{r.frame_counter+=1;r.frame_counter>=n54}{r.frame_counter=0;r.frame+=1;if r.frame<n55||r.frame>n56{r.frame=n55}}}

fn a_tail_199(r:&mut ProjectileRecord,p:&ProjectileAiPlayer,n64:f32,n66:f32,n67:f32,n70:f32){
    a_approach_always(r,n64,n66,n67);
    r.direction=-p.direction;r.sprite_direction=1;r.rotation=r.velocity_y*0.05*(-r.direction)as f32;
    if n70>=50.0{r.frame_counter+=1;if r.frame_counter<=6{return}r.frame_counter=0;
        if r.velocity_x<0.0{if r.frame<2{r.frame+=1}if r.frame>2{r.frame-=1}}else{if r.frame<6{r.frame+=1}if r.frame>6{r.frame-=1}}}
    else{r.frame_counter+=1;if r.frame_counter>6{r.frame+=r.direction;r.frame_counter=0}if r.frame>7{r.frame=0}if r.frame<0{r.frame=7}}}

fn a_tail_885(r:&mut ProjectileRecord,p:&ProjectileAiPlayer,n74:f32,n76:f32,n77:f32,n80:f32){
    let t=r.projectile_type;let tau=std::f32::consts::PI*2.0;
    a_approach_always(r,n74,n76,n77);
    r.direction=-p.direction;r.sprite_direction=-r.direction;let n85=100;
    if n80>=150.0{r.rotation+=0.5;if r.rotation>tau{r.rotation-=tau}r.frame=6;r.frame_counter=0;if t==885{r.local_ai[0]=0.0}
        if t==889{r.local_ai[0]+=3.0;if r.local_ai[0]>n85 as f32{r.local_ai[0]=n85 as f32}}return}
    r.rotation*=0.95;if r.rotation<0.05{r.rotation=0.0}r.frame_counter+=1;
    if t==885{match r.frame_counter{10=>r.local_ai[0]=0.0,20=>r.local_ai[0]=1.0,30=>r.local_ai[0]=2.0,40=>r.local_ai[0]=1.0,_=>{}}}
    if t==889{r.local_ai[0]-=3.0;if r.local_ai[0]<0.0{r.local_ai[0]=0.0}}
    if r.frame_counter%5==0{r.frame+=1;if r.frame>5{r.frame=0}}if r.frame_counter>=40{r.frame_counter=0}}

pub(super) fn ai26_seg_a(state:&mut ProjectileAiContextState,host_value:i32,host_float:f32,host_bool:u8,players:&[ProjectileAiPlayer],npcs:&[ProjectileAiNpc],peers:&[ProjectileAiContextPeer])->Result<KillCommand,i32>{
    let owner=state.record.owner;if !(0..players.len()as i32).contains(&owner){return Err(-5)}let p=players[owner as usize];let k=Ai26::of(state.record.projectile_type);let t=k.t;
    let(mx,my)=(state.input.max_tiles_x,state.input.max_tiles_y);
    let cmd=|state:&mut ProjectileAiContextState,kind:u16,next:u16|{state.phase=next;state.waiting=kind;p25_ai_command(kind)};
    let present=|state:&mut ProjectileAiContextState,id:i32,next:u16|{let mut c=cmd(state,P25_AI_PRESENTATION,next);c.ints[0]=id;c};
    let dust=|state:&mut ProjectileAiContextState,dust_type:i32,next:u16|{let mut c=present(state,710,next);c.ints[1]=dust_type;c};
    let done=||Ok(KillCommand::default());
    loop{match state.phase{
        // The Pal held block (ai[0] >= 1000) runs in C#; otherwise drawLayer resets. Then the per-type dispatch.
        100=>{if k.flag8{if state.record.ai[0]>=1000.0{state.phase=180;continue}state.record.draw_layer=0}
            state.phase=match t{175=>110,197=>120,198|380|774|815|817|886|892|894|901|1046=>130,211=>150,199=>160,885|889=>170,_=>{state.phase=300;return Err(AI26_NEXT)}}}
        101=>return done(),
        // The Pal held block (pristine 60032-60119): the aim toward the mouse while channelling, facing, the hold
        // position and rotation, the owner writes (38 ChangeDir, 40 heldProj, 37 dummy item time, 39 itemRotation), the
        // 1106 shot (host command 133 sets its idStaticNPCHitCooldown), and the ai[0] cycle. Then the tick ends.
        180=>{let mine=owner==state.input.my_player;let r=&mut state.record;r.local_ai[0]=0.0;let pi=std::f32::consts::PI;let n10=if r.sprite_direction==-1{pi}else{0.0};
            let firing=r.ai[0]==1000.0&&mine&&p.channel!=0&&p.no_items==0&&p.cced==0;
            if firing{let n12=p.selected_item_shoot_speed*r.scale;let my=if p.grav_dir==-1.0{state.input.reverse_mouse_world_y}else{state.input.mouse_world_y};
                let(mut nx,mut ny)=xna_normalize_f32(state.input.mouse_world_x-p.rotated_mounted_center_x,my-p.rotated_mounted_center_y);if nx.is_nan()||ny.is_nan(){nx=0.0;ny=-1.0}
                nx*=n12;ny*=n12;if nx!=r.velocity_x||ny!=r.velocity_y{r.flags_0|=1<<12}r.velocity_x=nx;r.velocity_y=ny}
            let d=if r.velocity_x>0.0{1}else{-1};r.direction=d;r.sprite_direction=d;if r.velocity_x==0.0{r.direction=p.direction;r.sprite_direction=p.direction}
            r.draw_layer=7;r.position_x=p.rotated_mounted_center_x-r.width as f32*0.5;r.position_y=p.rotated_mounted_center_y-r.height as f32*0.5;
            r.rotation=to_rotation(r.velocity_x,r.velocity_y)+n10+pi;r.sprite_direction=-r.direction;r.time_left=2;state.scratch_0=firing as i32;
            let d=r.direction;let mut c=cmd(state,P25_AI_PLAYER_CHANGE_DIR,181);c.ints[0]=d;return Ok(c)}
        181=>{let w=state.record.who_am_i;let mut c=cmd(state,P25_AI_PLAYER_HELD_PROJ,182);c.ints[0]=w;return Ok(c)}
        182=>{state.phase=183;if p.channel!=0{let mut c=cmd(state,P25_AI_PLAYER_DUMMY_ITEM_TIME,183);c.ints[0]=2;return Ok(c)}}
        183=>{let r=&state.record;let d=r.direction as f32;let rot=xna_wrap_angle(((r.velocity_y*d)as f64).atan2((r.velocity_x*d)as f64)as f32+0.0);let mut c=cmd(state,P25_AI_PLAYER_ITEM_ROTATION,184);c.floats[0]=rot;return Ok(c)}
        184=>{state.phase=185;if state.scratch_0!=0{let r=&state.record;let n16=if t==1113{10.5f32}else{5.0};let(mut vx,mut vy)=xna_normalize_f32(r.velocity_x,r.velocity_y);vx*=n16;vy*=n16;if vx.is_nan()||vy.is_nan(){vx=0.0;vy=-1.0}
                let(cx,cy)=(r.position_x+r.width as f32/2.0,r.position_y+r.height as f32/2.0);let(damage,kb)=(r.damage,r.knock_back);let mut c=cmd(state,A_SPAWN_1106,185);c.ints[0]=1106;c.ints[1]=damage;c.ints[2]=owner;c.floats[0]=cx;c.floats[1]=cy;c.floats[2]=vx;c.floats[3]=vy;c.floats[4]=kb;return Ok(c)}}
        185=>{let mine=owner==state.input.my_player;let r=&mut state.record;r.ai[0]+=1.0;
            if r.ai[0]>=(1000+4)as f32{let held=p.held_item_type;let f14=(((held==5664&&t==1094)||(held==6149&&t==1113))&&p.channel!=0)||!mine;r.ai[0]=if f14{1000.0}else{0.0};r.local_ai[0]=30.0;if r.ai[0]==0.0{r.draw_layer=0}r.flags_0|=1<<12}
            return done()}
        // 175.
        110=>{let r=&mut state.record;let mut n20=0.1f32;r.flags_0&=!(1<<15);let n21=300;let(vx,vy)=(r.position_x+r.width as f32*0.5,r.position_y+r.height as f32*0.5);
            let mut n22=p.position_x+(p.width/2)as f32-vx;let mut n23=p.position_y+(p.height/2)as f32-vy;let mut n24=a_len(n22,n23);let n25=7.0f32;let f15=n24>2000.0;
            a_land(r,&p,n24,n21 as f32,mx,my)?;
            if n24<150.0{if r.velocity_x.abs()>2.0||r.velocity_y.abs()>2.0{r.velocity_x*=0.99;r.velocity_y*=0.99}n20=0.01;n22=n22.clamp(-2.0,2.0);n23=n23.clamp(-2.0,2.0)}
            else{if n24>300.0{n20=0.2}n24=n25/n24;n22*=n24;n23*=n24}
            if f15{a_put(state,0,n20);a_put(state,1,n22);a_put(state,2,n23);return Ok(dust(state,17,111))}
            a_tail_175(&mut state.record,n20,n22,n23);return done()}
        111=>{a_teleport(state,&p);let(a,b,c)=(a_get(state,0),a_get(state,1),a_get(state,2));a_tail_175(&mut state.record,a,b,c);return done()}
        // 197.
        120=>{let r=&mut state.record;let mut n29=0.1f32;r.flags_0&=!(1<<15);let n30=300;let(vx,vy)=(r.position_x+r.width as f32*0.5,r.position_y+r.height as f32*0.5);
            let mut n31=p.position_x+(p.width/2)as f32-vx;let mut n32=p.position_y+(p.height/2)as f32-vy;let mut n33=a_len(n31,n32);let mut n34=3.0f32;
            if n33>500.0{r.local_ai[0]=10000.0}if r.local_ai[0]>=10000.0{n34=14.0}let f16=n33>2000.0;
            a_land(r,&p,n33,n30 as f32,mx,my)?;
            if n33<150.0{if r.velocity_x.abs()>2.0||r.velocity_y.abs()>2.0{r.velocity_x*=0.99;r.velocity_y*=0.99}n29=0.01;n31=n31.clamp(-2.0,2.0);n32=n32.clamp(-2.0,2.0)}
            else{if n33>300.0{n29=0.2}n33=n34/n33;n31*=n33;n32*=n33}
            a_put(state,0,n29);a_put(state,1,n31);a_put(state,2,n32);
            if f16{state.scratch_0=0;return Ok(dust(state,26,121))}state.phase=121;state.scratch_0=1}
        121=>{if state.scratch_0==0{a_teleport(state,&p)}state.scratch_0=0;let(a,b,c)=(a_get(state,0),a_get(state,1),a_get(state,2));a_approach(&mut state.record,a,b,c,false);
            let mut c=cmd(state,P25_AI_RNG_RANGE,122);c.ints[0]=0;c.ints[1]=10;return Ok(c)}
        122=>{a_tail_197(&mut state.record,host_value);return done()}
        // 198, 380, 774, 815, 817, 886, 892, 894, 901, 1046.
        130=>{if t==774||t==1046{return Ok(cmd(state,A_MISC_COUNTER,134))}
            if t!=892&&t!=894{let mut c=cmd(state,P25_AI_RNG_RANGE,131);c.ints[0]=-10;c.ints[1]=21;return Ok(c)}
            state.extra[0]=0;state.extra[1]=0;state.phase=133}
        131=>{state.extra[0]=host_value;let mut c=cmd(state,P25_AI_RNG_RANGE,132);c.ints[0]=-10;c.ints[1]=21;return Ok(c)}
        132=>{state.extra[1]=host_value;state.phase=133}
        133|134=>{let misc=host_value;let wobble=state.phase==134;let(add46,add45)=(state.extra[0],state.extra[1]);let r=&mut state.record;
            let mut n39=0.4f32;if t==380{n39=0.3}if t==774||t==1046{n39=0.3}r.flags_0&=!(1<<15);
            let n40=100;let mut n41=50.0f32;let n42=400.0f32;let n43=n42/2.0;let n44=2000.0f32;let mut f17=false;
            let(v6x,v6y)=(r.position_x+r.width as f32*0.5,r.position_y+r.height as f32*0.5);
            let mut n45=p.position_x+(p.width/2)as f32-v6x;let mut n46=p.position_y+(p.height/2)as f32-v6y;
            if wobble{n41=2.0;let mut n47=((std::f32::consts::PI*2.0*(misc as f32/60.0))as f64).sin()as f32;let mut n48=p25_lerp_value(0.5,1.0,n47);
                if a_len(n45-(70*p.direction)as f32,n46-60.0)>50.0{n47=0.0;n48=0.0}
                n46+=-60.0+n48*-8.0+n47*8.0;n45+=(70*-p.direction)as f32}
            else{if t!=892&&t!=894{n46+=add46 as f32;n45+=add45 as f32}n45+=(60*-p.direction)as f32;n46-=60.0}
            let(v7x,v7y)=(n45,n46);
            let mut n49=a_len(n45,n46);let n50=n49;let mut n51=14.0f32;
            if t==380{n51=6.0}
            if t==815||t==817{n51=if !(n49<n42){10.0}else{6.0}}
            if t==892||t==894||t==901{if n49<n43{n51=6.0}n51=if !(n49<n42){12.0}else{9.0}}
            if t==774{n51=5.0}
            if t==1046{n51=5.0;if n49>=n42{n51=8.0}}
            a_land(r,&p,n49,n40 as f32,mx,my)?;
            if n49<n41{if r.velocity_x.abs()>2.0||r.velocity_y.abs()>2.0{if t==892{r.velocity_x*=0.95;r.velocity_y*=0.95}else{r.velocity_x*=0.99;r.velocity_y*=0.99}}n39=0.01}
            else{
                if t==892||t==894||t==901{if n49<100.0{n39=0.1}if n49>n44{f17=true}else if n49>n42{n39=0.7}else if n49>n43{n39=0.5}}
                else if t==815||t==817{if n49<100.0{n39=0.1}if n49>n44{f17=true}else if t!=815&&n49>n42{n39=0.5}}
                else if t==380{if n49<100.0{n39=0.1}if n49>300.0{n39=0.4}if n49>n44{f17=true}}
                else if t==198||t==886{if n49<100.0{n39=0.1}if n49>300.0{n39=0.6}if n49>n44{f17=true}}
                else if t==774||t==1046{if n49<40.0{n39=0.1}if n49>300.0{n39=0.6}if n49>n44{f17=true}}
                n49=n51/n49;n45*=n49;n46*=n49}
            a_approach(r,n39,n45,n46,true);
            if (r.velocity_x as f64)>0.25{r.direction=-1}else if (r.velocity_x as f64)< -0.25{r.direction=1}
            r.sprite_direction=r.direction;r.rotation=r.velocity_x*0.05;
            if f17{let mut n52=33;if t==198||t==886{n52=147}if t==815{n52=31}if t==817{n52=21}
                a_put(state,0,n50);a_put(state,1,v7x);a_put(state,2,v7y);return Ok(dust(state,n52,135))}
            a_frames_198(&mut state.record,&p,state.input.projectile_frames,n50,v7x,v7y);return done()}
        135=>{a_teleport(state,&p);let(a,b,c)=(a_get(state,0),a_get(state,1),a_get(state,2));a_frames_198(&mut state.record,&p,state.input.projectile_frames,a,b,c);return done()}
        // 211: the owner's controls offset the target.
        150=>return Ok(cmd(state,A_CONTROLS,151)),
        151=>{let bits=host_value;let r=&mut state.record;let mut n58=0.2f32;let mut n59=5.0f32;r.flags_0&=!(1<<15);
            let(v8x,v8y)=(r.position_x+r.width as f32*0.5,r.position_y+r.height as f32*0.5);
            let mut n60=p.position_x+(p.width/2)as f32-v8x;let mut n61=p.position_y+p.gfx_off_y+(p.height/2)as f32-v8y;
            if bits&1!=0{n60-=120.0}else if bits&2!=0{n60+=120.0}
            if bits&4!=0{n61+=120.0}else{if bits&8!=0{n61-=120.0}n61-=60.0}
            let mut n62=a_len(n60,n61);
            if n62>1000.0{r.position_x+=n60;r.position_y+=n61}
            if r.local_ai[0]==1.0{
                if n62<10.0{if p.velocity_x.abs()+p.velocity_y.abs()<n59&&(p.velocity_y==0.0||bits&16!=0){r.local_ai[0]=0.0}}
                n59=12.0;if n62<n59{r.velocity_x=n60;r.velocity_y=n61}else{n62=n59/n62;r.velocity_x=n60*n62;r.velocity_y=n61*n62}
                if (r.velocity_x as f64)>0.5{r.direction=-1}else if (r.velocity_x as f64)< -0.5{r.direction=1}
                r.sprite_direction=r.direction;r.rotation-=(0.2+r.velocity_x.abs()*0.025)*r.direction as f32;
                r.frame_counter+=1;if r.frame_counter>3{r.frame+=1;r.frame_counter=0}if r.frame<5{r.frame=5}if r.frame>9{r.frame=5}
                return Ok(present(state,711,152))}
            if n62>200.0{r.local_ai[0]=1.0}
            if (r.velocity_x as f64)>0.5{r.direction=-1}else if (r.velocity_x as f64)< -0.5{r.direction=1}
            r.sprite_direction=r.direction;
            if n62<10.0{r.velocity_x=n60;r.velocity_y=n61;r.rotation=r.velocity_x*0.05;if n62<n59{r.position_x+=r.velocity_x;r.position_y+=r.velocity_y;r.velocity_x*=0.0;r.velocity_y*=0.0;n58=0.0}r.direction=-p.direction}
            n62=n59/n62;n60*=n62;n61*=n62;
            if r.velocity_x<n60{r.velocity_x+=n58;if r.velocity_x<0.0{r.velocity_x*=0.99}}
            if r.velocity_x>n60{r.velocity_x-=n58;if r.velocity_x>0.0{r.velocity_x*=0.99}}
            if r.velocity_y<n61{r.velocity_y+=n58;if r.velocity_y<0.0{r.velocity_y*=0.99}}
            if r.velocity_y>n61{r.velocity_y-=n58;if r.velocity_y>0.0{r.velocity_y*=0.99}}
            if r.velocity_x!=0.0||r.velocity_y!=0.0{r.rotation=r.velocity_x*0.05}
            r.frame_counter+=1;if r.frame_counter>3{r.frame+=1;r.frame_counter=0}if r.frame>4{r.frame=0}
            return done()}
        152=>return done(),
        // 199.
        160=>{let r=&mut state.record;let mut n64=0.1f32;r.flags_0&=!(1<<15);let n65=200;let(v9x,v9y)=(r.position_x+r.width as f32*0.5,r.position_y+r.height as f32*0.5);
            let mut n66=p.position_x+(p.width/2)as f32-v9x;let mut n67=p.position_y+(p.height/2)as f32-v9y;n67-=60.0;n66-=2.0;
            let mut n68=a_len(n66,n67);let mut n69=4.0f32;let n70=n68;let f21=n68>2000.0;
            a_land(r,&p,n68,n65 as f32,mx,my)?;
            if n68<4.0{r.velocity_x=n66;r.velocity_y=n67;n64=0.0}
            else{if n68>350.0{n64=0.2;n69=10.0}n68=n69/n68;n66*=n68;n67*=n68}
            if f21{a_put(state,0,n64);a_put(state,1,n66);a_put(state,2,n67);a_put(state,3,n70);return Ok(dust(state,2,161))}
            a_tail_199(&mut state.record,&p,n64,n66,n67,n70);return done()}
        161=>{a_teleport(state,&p);let(a,b,c,d)=(a_get(state,0),a_get(state,1),a_get(state,2),a_get(state,3));a_tail_199(&mut state.record,&p,a,b,c,d);return done()}
        // 885, 889.
        170=>{let r=&mut state.record;let mut n74=0.15f32;r.flags_0&=!(1<<15);let n75=150;let(cx,cy)=(r.position_x+r.width as f32/2.0,r.position_y+r.height as f32/2.0);
            let mut n76=p.center_x-cx;let mut n77=p.center_y-cy;n77-=65.0;n76-=(30*p.direction)as f32;
            let mut n78=a_len(n76,n77);let mut n79=8.0f32;let n80=n78;let f22=n78>2000.0;
            if n78<n75 as f32&&p.velocity_y==0.0&&r.position_y+r.height as f32<=p.position_y+p.height as f32&&!a_solid(r,mx,my)?&&r.velocity_y< -6.0{r.velocity_y=-6.0}
            if n78<10.0{r.velocity_x*=0.9;r.velocity_y*=0.9;if a_len(r.velocity_x,r.velocity_y)<0.5{r.velocity_x=0.0;r.velocity_y=0.0}n74=0.0}
            else{if n78>n75 as f32{n74=0.2;n79=12.0}n78=n79/n78;n76*=n78;n77*=n78}
            if f22{a_put(state,0,n74);a_put(state,1,n76);a_put(state,2,n77);a_put(state,3,n80);return Ok(dust(state,if t==889{60}else{234},171))}
            a_tail_885(&mut state.record,&p,n74,n76,n77,n80);return done()}
        171=>{a_teleport(state,&p);let(a,b,c,d)=(a_get(state,0),a_get(state,1),a_get(state,2),a_get(state,3));a_tail_885(&mut state.record,&p,a,b,c,d);return done()}
        _=>return Err(-4),
    }}
}
