// ABI 26 P26-004: the PvE hit, Damage_PVE_Inner after Colliding (pristine 12681-14349), as a phase machine of the damage
// pump (phases 100-205; 250 ends the hit and keeps iterating, 251 ends it and stops the NPC loop). Rust owns the decisions,
// the arithmetic, the random-draw order (Main.rand through commands 1 and 5) and the projectile's own state. The managed
// game stays behind small host services (238-269, executed by the C# adapter `__PortDiagDamageHit` with the victim moved by
// its netOffset as Damage_StartIteratingNPC does) and presentations 1000-1003.
// Hit locals live in `state.hit` (see the H* slots); the victim index is hit[HI], the multiplier is extra[4], the hitbox
// extra[0..4] and the Stardust Dragon head (626-628's immunity array owner) extra[6].
// P27-004: ReflectProjectile (both sites) runs in phases 230-233; hit[15] holds where it returns. Command 240 is retired.
#![allow(unused_imports,unused_variables,clippy::all)]
use super::*;

pub const P26_HIT_JELLYFISH:u16=238;
pub const P26_HIT_CHAOS_876:u16=239;
pub const P26_HIT_REFLECT:u16=240; // retired by P27-004 (reflection runs in Rust, phases 230-233)
pub const P26_HIT_HEAL_1091:u16=241;
pub const P26_HIT_TIMER_CRIT:u16=242;
pub const P26_HIT_TAG_MODIFY:u16=243;
pub const P26_HIT_STATUS:u16=244;
pub const P26_HIT_COUNTERWEIGHT:u16=245;
pub const P26_HIT_KEY_BRAND:u16=246;
pub const P26_HIT_FIND_710:u16=247;
pub const P26_HIT_LIGHT_DISC:u16=248;
pub const P26_HIT_DRAW_LAYER_113:u16=249;
pub const P26_HIT_BANNER:u16=250;
pub const P26_HIT_YOYO_EVERY:u16=251;
pub const P26_HIT_SNAPPING:u16=252;
pub const P26_HIT_PARRY_CLEAR:u16=253;
pub const P26_HIT_TAG_APPLY:u16=254;
pub const P26_HIT_ON_HIT_EFFECTS:u16=255;
pub const P26_HIT_BUFF_FLAGS:u16=256;
pub const P26_HIT_STRIKE:u16=257;
pub const P26_HIT_PUMPKIN:u16=258;
pub const P26_HIT_ITEM:u16=259;
pub const P26_HIT_BEE_999:u16=260;
pub const P26_HIT_YOYO_PROCS:u16=261;
pub const P26_HIT_ON_HIT_PROCS:u16=262;
pub const P26_HIT_IMMUNITY:u16=263;
pub const P26_HIT_JAVELIN:u16=264;
pub const P26_HIT_SHARPNEL:u16=265;
pub const P26_HIT_FIND_TARGET:u16=266;
pub const P26_HIT_PLAYER_WRITE:u16=267;
pub const P26_HIT_SUMMON:u16=268;
pub const P26_HIT_RAINBOW_BOSS:u16=269;
pub const P27_PRES_REFLECT:i32=1150;
pub const P26_PRES_OWNED_PARTICLES:i32=1000;
pub const P26_PRES_HIT_VISUALS:i32=1001;
pub const P26_PRES_RAINBOW_ROD:i32=1002;
pub const P26_PRES_STARDUST_PUNCH:i32=1003;

// input.dmg_owner_bits
pub const OB_HARD_MODE:u32=1;pub const OB_MONK_T2:u32=2;pub const OB_MONK_T3:u32=4;pub const OB_GOLEM:u32=8;pub const OB_TIMER_CRIT:u32=16;
pub const OB_LIGHTNING_SEEDS:u32=32;pub const OB_DEBUG_DUMMIES:u32=64;pub const OB_PYROCLAST:u32=128;pub const OB_SNAPPING:u32=256;pub const OB_ARMLET:u32=512;
pub const OB_PARRY:u32=1024;pub const OB_LUCKY:u32=2048;pub const OB_NO_DAMAGE_VAR:u32=4096;
// input.dmg_proj_sets (ProjectileID.Sets for the projectile's type)
pub const SET_WHIP:u32=1;pub const SET_JELLY:u32=2;pub const SET_STARDUST:u32=4;pub const SET_STORM_TIGER:u32=8;pub const SET_SENTRY_SHOT:u32=16;
pub const SET_PHASEBLADE:u32=32;pub const SET_CULTIST:u32=64;pub const SET_DONT_PARRY:u32=128;pub const SET_IMMEDIATE_BUFF:u32=256;
// npc.hit_bits
pub const NB_REFLECTS:u32=1;pub const NB_STAR_WORTHY:u32=2;pub const NB_OOA:u32=4;pub const NB_ICHOR:u32=8;pub const NB_BROKEN_ARMOR:u32=16;pub const NB_BETSY:u32=32;pub const NB_VALUE:u32=64;

const HI:usize=0;const HDMG:usize=1;const HKB:usize=2;const HCRIT:usize=3;const HNUM7:usize=4;const HPEN:usize=5;const HPCT:usize=6;const HF:usize=7;
const HDIR:usize=8;const HN41:usize=9;const HK:usize=10;const HN:usize=11;const HT0:usize=12;const HT1:usize=13;const HT2:usize=14;
const F_FLAG:i32=1;const F8:i32=2;const F9:i32=4;const F10:i32=8;const F_STOP:i32=16;const F_TAG:i32=32;const F_ACT:i32=64;const F_ZAP:i32=128;
const HRET:usize=15;
const END_KEEP:u16=250;const END_STOP:u16=251;

type S=ProjectileAiContextState;
type R=Result<Option<KillCommand>,i32>;

// Projectile.CanBeReflected.
pub(super) fn can_be_reflected(r:&ProjectileRecord)->bool{
    let f0=r.flags_0;if !(r.active!=0&&f0&(1<<8)!=0&&f0&(1<<6)==0&&r.damage>0){return false}
    r.projectile_type==728||r.projectile_type==955||matches!(r.ai_style,1|2|8|21|24|28|29|131)
}
// NPC.CanReflectProjectile: proj.Hitbox.Intersects(Hitbox), the victim moved by its netOffset as Damage_StartIteratingNPC has it.
fn can_reflect(r:&ProjectileRecord,n:&ProjectileAiNpc)->bool{
    let(ax,ay,aw,ah)=(r.position_x as i32,r.position_y as i32,r.width,r.height);let(bx,by,bw,bh)=((n.position_x+n.net_offset_x)as i32,(n.position_y+n.net_offset_y)as i32,n.width,n.height);
    bx<ax+aw&&ax<bx+bw&&by<ay+ah&&ay<by+bh
}
pub(super) fn damage_hit_begin(state:&mut S,i:i32){state.hit=[0;16];state.hit[HI]=i;state.phase=100}
fn ctr(r:&ProjectileRecord)->(f32,f32){(r.position_x+(r.width/2)as f32,r.position_y+(r.height/2)as f32)}
// The victim's Center while Damage_StartIteratingNPC has it moved by its netOffset.
fn vctr(n:&ProjectileAiNpc)->(f32,f32){(n.position_x+n.net_offset_x+(n.width/2)as f32,n.position_y+n.net_offset_y+(n.height/2)as f32)}
fn hc(state:&mut S,kind:u16,next:u16,a:i32,b:i32,c:i32,f:f32,g:f32)->R{state.phase=next;state.waiting=kind;let mut k=p25_ai_command(kind);k.ints[0]=state.hit[HI];k.ints[1]=a;k.ints[2]=b;k.ints[3]=c;k.floats[0]=f;k.floats[1]=g;Ok(Some(k))}
fn h0(state:&mut S,kind:u16,next:u16)->R{hc(state,kind,next,0,0,0,0.0,0.0)}
fn pres(state:&mut S,id:i32,next:u16,a:i32)->R{state.phase=next;state.waiting=P25_AI_PRESENTATION;let mut k=p25_ai_command(P25_AI_PRESENTATION);k.ints[0]=id;k.ints[1]=state.hit[HI];k.ints[2]=a;Ok(Some(k))}
fn rng(state:&mut S,a:i32,b:i32,next:u16)->R{Ok(Some(rng_cmd(state,a,b,next)))}
fn rngf(state:&mut S,next:u16)->R{state.phase=next;state.waiting=P25_AI_RNG_FLOAT;Ok(Some(p25_ai_command(P25_AI_RNG_FLOAT)))}
fn kill(state:&mut S,next:u16)->R{state.phase=next;state.waiting=P25_AI_KILL;Ok(Some(p25_ai_command(P25_AI_KILL)))}
fn spawn(state:&mut S,next:u16,ty:i32,dmg:i32,p:(f32,f32),v:(f32,f32),kb:f32,ai0:f32,ai1:f32)->R{state.phase=next;state.waiting=P25_AI_SPAWN;let mut k=p25_ai_command(P25_AI_SPAWN);k.ints[0]=ty;k.ints[1]=dmg;k.ints[2]=state.record.owner;k.floats[0]=p.0;k.floats[1]=p.1;k.floats[2]=v.0;k.floats[3]=v.1;k.floats[4]=kb;k.floats[5]=ai0;k.floats[6]=ai1;Ok(Some(k))}
fn end(state:&mut S,keep:bool)->R{if keep{state.extra[5]=state.hit[HI]+1;state.phase=5}else{state.phase=10}Ok(None)}
fn kbv(state:&S)->f32{f32::from_bits(state.hit[HKB]as u32)}
fn set_kb(state:&mut S,v:f32){state.hit[HKB]=v.to_bits()as i32}
fn crit(state:&S)->bool{state.hit[HCRIT]!=0}
fn net(state:&mut S){state.record.flags_0|=1<<12}
fn dir_by_owner(state:&mut S,vc:(f32,f32)){state.record.direction=if vc.0<state.input.dmg_owner_center_x{-1}else{1}}
// NPC.checkArmorPenetration.
fn check_armor(n:&ProjectileAiNpc,mut ap:i32,pct:f32)->i32{
    if n.hit_bits&NB_ICHOR!=0{ap+=15}if n.hit_bits&NB_BROKEN_ARMOR!=0{ap+=20}if n.hit_bits&NB_BETSY!=0{ap+=40}
    ap+=(n.defense as f32*pct)as i32;if ap<=0||n.defense<=0{return 0}if ap>n.defense{return n.defense/2}ap/2
}
// Collision.CanHit(Entity, Entity) between the projectile and its owner (integer positions give the same tile cells).
fn can_hit_owner(state:&S)->Result<bool,i32>{let r=&state.record;let i=&state.input;crate::tile_grid::projectile_can_hit(r.position_x as i32,r.position_y as i32,r.width,r.height,i.dmg_owner_position_x as i32,i.dmg_owner_position_y as i32,i.dmg_owner_width,i.dmg_owner_height)}
fn finish_var(state:&mut S,num:f32){state.hit[HDMG]=(num as f64).round_ties_even()as i32;state.phase=124}
fn mul64(v:i32,k:f64)->i32{(v as f64*k)as i32}
fn mul32(v:i32,k:f32)->i32{(v as f32*k)as i32}

pub(super) fn damage_hit_advance(state:&mut S,hv:&ProjectileSchedulerHostResult,npcs:&[ProjectileAiNpc])->R{
    let i=state.hit[HI];if !(0..NPC_SLOTS as i32).contains(&i)||i as usize>=npcs.len(){return Err(-2)}
    let n=npcs[i as usize];let nt=n.projectile_type;let vc=vctr(&n);
    // P27-007: FindTargetWithLineOfSight runs here (targeting.rs); its answer stands in for the old host value.
    let mut found:Option<i32>=None;
    loop{
        let r=state.record;let t=r.projectile_type;let s=r.ai_style;let f0=r.flags_0;let bit=|b:u32|f0&(1<<b)!=0;
        let(hostile,friendly,trap,npc_proj,melee,ranged,magic,arrow,sentry)=(bit(6),bit(8),bit(30),bit(31),bit(24),bit(25),bit(26),bit(1),bit(5));
        let owned=!npc_proj&&!trap;let inp=state.input;let ob=inp.dmg_owner_bits;let ps=inp.dmg_proj_sets;let fl=state.hit[HF];let c=ctr(&r);
        let(ai0,ai1)=(r.ai[0],r.ai[1]);let hvi=found.take().unwrap_or(hv.int_value);
        match state.phase{
            // Zapping jellyfish, 876, reflection.
            100=>{let mut flag=n.friendly==0||t==318||(nt==22&&r.owner<255&&inp.owner_kill_guide!=0)||(nt==54&&r.owner<255&&inp.owner_kill_clothier!=0);
                if r.owner<255&&n.can_be_hit_by_owner==0{flag=false}let zap=zapping_jellyfish(nt);state.hit[HF]=(if flag{F_FLAG}else{0})|(if zap{F_ZAP}else{0});
                if zap&&(n.dont_take_damage!=0||n.can_be_hit_by_owner==0)&&(matches!(s,19|161|75|140)||ps&(SET_WHIP|SET_JELLY)!=0){return h0(state,P26_HIT_JELLYFISH,101)}state.phase=101}
            101=>{if fl&F_ZAP!=0&&(n.dont_take_damage!=0||fl&F_FLAG==0){return end(state,true)}if t==876{return h0(state,P26_HIT_CHAOS_876,102)}state.phase=102}
            // P27-004: CanBeReflected, CanReflectProjectile (the hitboxes; 618's mouth lookup has no effect) and ReflectProjectile
            // run in Rust (phases 230-233); keepIterating = false and the hit ends after a reflection.
            102=>{let flag6=n.hit_bits&NB_REFLECTS!=0||(inp.good_world!=0&&n.hit_bits&NB_STAR_WORTHY!=0&&(t==955||t==728));
                if flag6&&can_be_reflected(&r)&&can_reflect(&r,&n){state.hit[HRET]=0;state.phase=230;continue}state.phase=104}
            104=>{
                if t==1091&&ob&OB_LIGHTNING_SEEDS!=0{let m=f32::from_bits(state.extra[4]as u32);return hc(state,P26_HIT_HEAL_1091,END_KEEP,0,0,0,m,0.0)}
                if t==442{return kill(state,END_STOP)}
                if t==963{let num3=3+(inp.owned_970-1).max(0)/2;let arr=state.aux.local_npc_immunity;let mut k=0;for v in arr.iter(){if *v!=0{k+=1;if k>=num3{break}}}if k>=num3{return end(state,false)}}
                if t==283&&r.active==0{return h0(state,P26_HIT_STATUS,END_KEEP)}
                let mut f=fl;if n.immortal==0{f|=F8}if ob&OB_DEBUG_DUMMIES!=0&&nt==488{f|=F8|F9;if friendly&&s!=59{f|=F10}}state.hit[HF]=f;
                if t==604{return h0(state,P26_HIT_COUNTERWEIGHT,105)}state.phase=105}
            // Knockback, armor penetration and the damage number before the crit rolls.
            105=>{let mut num5=r.knock_back;let mut num6=inp.dmg_armor_pen+r.armor_penetration;
                match t{189=>{if owned&&inp.strong_bees!=0{num6+=5}}877|878|879=>{num5*=inp.dmg_owner_speed/7.0}963=>{if ai0<2.0{num5=0.0}}_=>{}}
                let mult=f32::from_bits(state.extra[4]as u32);let mut num7=(r.damage as f32*mult)as i32;
                if ps&SET_STARDUST!=0{let v=((r.scale-1.0)*100.0).clamp(0.0,50.0);num7=(num7 as f32*(1.0+v*0.23))as i32}
                if ps&SET_STORM_TIGER!=0{let k=(inp.dmg_owned_831-1).max(0);num7=(num7 as f32*(1.0+k as f32*0.4))as i32}
                if t==818{let k=(inp.dmg_owned_831-1).max(0);num7=(num7 as f32*(1.5+k as f32*0.4))as i32}
                if t==963{let k=(inp.owned_970-1).max(0);let m=if ob&OB_HARD_MODE!=0{1.3f32}else{0.55};num7=(num7 as f32*(1.0+k as f32*m))as i32}
                if t==301&&r.penetrate==1000{num7=(num7 as f32*1.333)as i32}
                if owned&&t==189&&inp.strong_bees!=0{num7+=5}
                set_kb(state,num5);state.hit[HPEN]=num6;state.hit[HNUM7]=num7;state.hit[HCRIT]=0;state.hit[HPCT]=0;state.hit[HT0]=r.bonus_crit_chance.max(0);
                if owned&&melee{return rng(state,1,101,106)}state.phase=107}
            106=>{if hvi<=inp.dmg_melee_crit+state.hit[HT0]{state.hit[HCRIT]=1}state.phase=107}
            107=>{if owned&&ranged{return rng(state,1,101,108)}state.phase=109}
            108=>{if hvi<=inp.dmg_ranged_crit+state.hit[HT0]{state.hit[HCRIT]=1}state.phase=109}
            109=>{if owned&&magic{return rng(state,1,101,110)}state.phase=111}
            110=>{if hvi<=inp.dmg_magic_crit+state.hit[HT0]{state.hit[HCRIT]=1}state.phase=111}
            111=>{if owned&&ob&OB_TIMER_CRIT!=0{let k=state.hit[HCRIT];return hc(state,P26_HIT_TIMER_CRIT,112,k,0,0,0.0,0.0)}state.phase=113}
            112=>{state.hit[HCRIT]=(hvi!=0)as i32;state.phase=113}
            113=>{if owned&&(688..=690).contains(&t){if ob&OB_MONK_T3!=0{return rng(state,0,4,114)}if ob&OB_MONK_T2!=0{return rng(state,0,6,114)}}state.phase=115}
            114=>{if hvi==0{state.hit[HCRIT]=1}state.phase=115}
            115=>{let k=state.hit[HNUM7];return hc(state,P26_HIT_TAG_MODIFY,116,k,0,0,0.0,0.0)}
            116=>{state.hit[HT1]=hvi;let b=hv.bool_value;if b&1!=0{state.hit[HF]|=F_TAG}if b&2!=0{state.hit[HCRIT]=(b&4!=0)as i32}
                if owned&&(sentry||ps&SET_SENTRY_SHOT!=0)&&ob&OB_GOLEM!=0{return rng(state,0,10,117)}state.phase=118}
            117=>{if hvi==0{state.hit[HCRIT]=1}state.phase=118}
            // Main.DamageVar(num15, luck).
            118=>{if t==1130{state.hit[HCRIT]=0}if ob&OB_NO_DAMAGE_VAR!=0{state.hit[HDMG]=(state.hit[HT1]as f32)as i32;state.phase=124;continue}return rng(state,-15,16,119)}
            119=>{let num=state.hit[HT1]as f32*(1.0+hvi as f32*0.01);state.hit[HT2]=num.to_bits()as i32;let luck=if owned{inp.dmg_luck}else{0.0};if luck!=0.0{return rngf(state,120)}finish_var(state,num)}
            120=>{let luck=if owned{inp.dmg_luck}else{0.0};let num=f32::from_bits(state.hit[HT2]as u32);let pass=if luck>0.0{hv.float_value<luck}else{hv.float_value<0.0-luck};if pass{return rng(state,-15,16,121)}finish_var(state,num)}
            121=>{let luck=if owned{inp.dmg_luck}else{0.0};let mut num=f32::from_bits(state.hit[HT2]as u32);let num2=state.hit[HT1]as f32*(1.0+hvi as f32*0.01);if luck>0.0{if num2>num{num=num2}}else if num2<num{num=num2}finish_var(state,num)}
            124=>{if t==1002{state.hit[HDMG]/=2}if t==1074{let d=state.hit[HDMG];return hc(state,P26_HIT_KEY_BRAND,125,d,0,0,0.0,0.0)}state.phase=126}
            125=>{state.hit[HDMG]=hvi;state.phase=126}
            126=>{if trap&&n.hit_bits&NB_OOA!=0{state.hit[HDMG]/=2}if t==482&&(n.ai_style==6||n.ai_style==37){state.hit[HDMG]/=2}
                if owned{let k=state.hit[HCRIT];return pres(state,P26_PRES_OWNED_PARTICLES,127,k)}state.phase=128}
            127=>{if t==562&&crit(state){let d=state.hit[HDMG];state.hit[HDMG]=d+(d as f32*0.25)as i32}state.phase=128}
            128=>{if t==604{state.record.flags_0&=!(1<<8);state.record.ai[1]=1000.0}
                if matches!(t,400|401|402|1107|1108|1109)&&(13..=15).contains(&nt){state.hit[HDMG]=mul64(state.hit[HDMG],0.65);if state.record.penetrate>1{state.record.penetrate-=1}}
                if t==710{return h0(state,P26_HIT_FIND_710,129)}state.phase=130}
            129=>{if hvi!=0{state.hit[HDMG]=mul32(state.hit[HDMG],1.5)}state.phase=130}
            // The per-type direction and velocity reactions.
            130=>{let mut num5=kbv(state);let wide=state.extra[2]>r.width;
                if matches!(t,504|954|979){let k=(60.0-state.record.ai[0])/2.0;state.record.ai[0]+=k}
                if t==301{if wide{num5*=1.75}dir_by_owner(state,vc)}
                if t==1116{dir_by_owner(state,vc)}
                let mut next=None;
                if t==383{if wide{num5*=1.5;state.hit[HDMG]=mul32(state.hit[HDMG],0.6)}dir_by_owner(state,vc)}
                else if s==3&&t!=301&&t!=866&&t!=902&&ps&SET_PHASEBLADE==0{if ai0==0.0{if t==106{next=Some(0)}else{state.record.velocity_x=0.0-state.record.velocity_x;state.record.velocity_y=0.0-state.record.velocity_y;net(state)}}if next.is_none(){state.record.ai[0]=1.0}}
                else if t==951{next=Some(1)}
                else if t==582||t==902{if ai0!=0.0{state.record.direction*=-1}}
                else if t==612||t==953||t==978{state.record.direction=inp.dmg_owner_direction}
                else if t==624{let mut k=1.0f32;if n.knock_back_resist>0.0{k=1.0/n.knock_back_resist}state.record.knock_back=4.0*k;num5=state.record.knock_back;state.record.direction=if vc.0<c.0{1}else{-1}}
                else if s==16{if state.record.time_left>3{state.record.time_left=3}state.record.direction=if vc.0<c.0{-1}else{1}}
                else if t==669{state.record.damage=mul64(state.record.damage,0.8);state.record.time_left=1;dir_by_owner(state,vc)}
                else if s==68{if state.record.time_left>3{state.record.time_left=3}state.record.direction=if vc.0<c.0{-1}else{1}}
                else if s==50||t==908{state.record.direction=if vc.0<c.0{-1}else{1}}
                set_kb(state,num5);
                match next{Some(0)=>{let vel=(r.velocity_x,r.velocity_y);let n1=safe_normalize_or(vel.0,vel.1,(1.0,0.0));let n2=safe_normalize_or(0.0-vel.0,0.0-vel.1,(1.0,0.0));return hc(state,P26_HIT_LIGHT_DISC,131,0,0,0,c.0+n1.0*8.0,c.1+n1.1*8.0).map(|k|k.map(|mut k|{k.floats[2]=n2.0;k.floats[3]=n2.1;k}))}
                    Some(_)=>return rngf(state,132),None=>{}}
                state.phase=133}
            131=>{state.record.velocity_x=0.0-state.record.velocity_x;state.record.velocity_y=0.0-state.record.velocity_y;net(state);state.record.ai[0]=1.0;state.phase=133}
            132=>{let(nx,_)=safe_normalize_or(vc.0-c.0,vc.1-c.1,(0.0,0.0));state.record.velocity_x=nx+(-0.5+hv.float_value)*13.0;state.record.velocity_y=-5.0;net(state);state.phase=133}
            // 509's 504 burst.
            133=>{if t==509{return rng(state,2,6,134)}state.phase=140}
            134=>{state.hit[HN]=hvi;state.hit[HK]=0;state.phase=135}
            135=>{if state.hit[HK]>=state.hit[HN]{state.phase=140;continue}return rng(state,-100,101,136)}
            136=>{state.hit[HT0]=hvi;return rng(state,-100,101,137)}
            137=>{state.hit[HT1]=hvi;return rng(state,35,81,138)}
            138=>{let vx=state.hit[HT0]as f32+r.velocity_x*3.0;let vy=state.hit[HT1]as f32+r.velocity_y*3.0;let(nx,ny)=xna_normalize_f32(vx,vy);let k=hvi as f32*0.1;
                return spawn(state,139,504,mul64(r.damage,0.5),c,(nx*k,ny*k),r.knock_back*0.2,0.0,0.0)}
            139=>{state.hit[HK]+=1;state.phase=135}
            140=>{if (t==476||t==950)&&!npc_proj{dir_by_owner(state,vc)}
                if s==113&&ai0<2.0{state.record.ai[0]=1.0;state.record.ai[1]=i as f32;state.record.velocity_x=(vc.0-c.0)*0.75;state.record.velocity_y=(vc.1-c.1)*0.75;net(state);return h0(state,P26_HIT_DRAW_LAYER_113,141)}
                state.phase=141}
            141=>{if (511..=513).contains(&t){state.record.ai[1]+=1.0;net(state)}if t==659{state.record.time_left=0}if t==524{net(state);state.record.ai[0]+=50.0}
                if (688..=690).contains(&t)&&nt!=68&&n.defense<999{state.hit[HPCT]=1}
                if s==39{if state.record.ai[1]==0.0{state.record.ai[1]=(i+1)as f32;net(state)}state.record.direction=if inp.dmg_owner_position_x+((inp.dmg_owner_width/2)as f32)<r.position_x+(r.width/2)as f32{1}else{-1}}
                if t==41&&state.record.time_left>1{state.record.time_left=1}
                if s==99{if state.record.ai[0]==-2.0{return rng(state,50,81,142)}return h0(state,P26_HIT_COUNTERWEIGHT,143)}
                state.phase=145}
            142=>{let l=v_len((r.velocity_x,r.velocity_y));let(nx,ny)=xna_normalize_f32(r.velocity_x,r.velocity_y);let k=l/5.0;state.record.velocity_x=nx*k;state.record.velocity_y=ny*k;
                state.record.velocity_y-=hvi as f32*0.1;if state.record.velocity_y< -16.0{state.record.velocity_y=-16.0}net(state);state.phase=145}
            143=>{state.record.direction=if vc.0<inp.dmg_owner_center_x{-1}else{1};
                if ai0>=0.0{let(nx,ny)=xna_normalize_f32(c.0-vc.0,c.1-vc.1);let k=if t==554{4.0}else{16.0};state.record.velocity_x=state.record.velocity_x*-0.5+nx*k;state.record.velocity_y=state.record.velocity_y*-0.5+ny*k;net(state);state.record.local_ai[0]+=20.0;
                    if !can_hit_owner(state)?{state.record.local_ai[0]+=40.0;state.hit[HDMG]=mul64(state.hit[HDMG],0.75)}}
                state.phase=145}
            145=>{if t==856&&r.owner>=0&&r.owner<255&&!can_hit_owner(state)?{state.hit[HDMG]=mul64(state.hit[HDMG],0.75)}
                if ps&SET_PHASEBLADE!=0&&ai0==2.0{state.hit[HDMG]=match t{1065..=1070|1072|1076=>mul64(state.hit[HDMG],0.5),_=>mul64(state.hit[HDMG],0.6)};set_kb(state,kbv(state)*0.6);state.record.direction=if vc.0<inp.dmg_owner_center_x{-1}else{1}}
                if s==93{if state.record.ai[0]==0.0{state.record.ai[1]=0.0;state.record.ai[0]=(-i-1)as f32;state.record.velocity_x=vc.0-c.0;state.record.velocity_y=vc.1-c.1;net(state)}
                    state.hit[HDMG]=if state.record.ai[0]!=2.0{mul64(state.hit[HDMG],0.15)}else{mul64(state.hit[HDMG],1.35)}}
                if owned{let apply=(inp.net_mode!=2)as i32;return hc(state,P26_HIT_BANNER,146,1,apply,0,0.0,0.0)}state.phase=147}
            146=>{if hv.bool_value!=0{state.hit[HDMG]=mul32(state.hit[HDMG],hv.float_value)}state.phase=147}
            147=>{let mut d=state.hit[HDMG];
                if inp.expert_mode!=0{if matches!(t,30|397|517|28|37|516|29|470|637|1086|1087|108|281|588|519|773|183|181|566|1002)&&(13..=15).contains(&nt){d/=5}if t==280&&((134..=136).contains(&nt)||nt==139){d=mul64(d,0.75)}}
                if inp.net_mode!=2&&nt==439&&ps&SET_CULTIST!=0{d=mul32(d,0.75)}
                if t==323&&(nt==159||nt==158){d*=10}if t==981&&nt==104{d*=3}
                state.hit[HDMG]=d;
                if t==497&&r.penetrate!=1{state.record.ai[0]=25.0;let l=v_len((r.velocity_x,r.velocity_y));let(nx,ny)=xna_normalize_f32(vc.0-c.0,vc.1-c.1);state.record.velocity_x=(0.0-nx*l)*0.9;state.record.velocity_y=(0.0-ny*l)*0.9;net(state)}
                if t==555&&fl&F8!=0{return hc(state,P26_HIT_YOYO_EVERY,148,7,0,0,0.0,0.0)}state.phase=149}
            148=>{if hvi!=0{state.hit[HDMG]=mul32(state.hit[HDMG],2.0)}state.phase=149}
            149=>{if t==546&&fl&F8!=0{return hc(state,P26_HIT_YOYO_EVERY,150,3,0,0,0.0,0.0)}state.phase=151}
            150=>{if hvi!=0{state.hit[HDMG]=mul32(state.hit[HDMG],2.0)}state.phase=151}
            151=>{if (melee||ranged)&&owned&&ob&OB_PYROCLAST!=0{let d=state.hit[HDMG];return hc(state,P26_HIT_SNAPPING,152,d,1,0,0.0,0.0)}state.phase=153}
            152=>{state.hit[HDMG]=hvi;state.phase=153}
            153=>{if ranged&&owned&&ob&OB_SNAPPING!=0{let d=state.hit[HDMG];return hc(state,P26_HIT_SNAPPING,154,d,0,0,0.0,0.0)}state.phase=155}
            154=>{state.hit[HDMG]=hvi;state.phase=155}
            155=>{if fl&F_TAG!=0&&owned&&ob&OB_ARMLET!=0{let d=state.hit[HDMG];return hc(state,P26_HIT_SNAPPING,156,d,2,0,0.0,0.0)}state.phase=157}
            156=>{state.hit[HDMG]=hvi;state.phase=157}
            // The projectile's own damage falloff per hit.
            157=>{let d=r.damage;let nd=match t{294|114|952|323|5|849|1034=>Some(mul64(d,0.9)),265|355|985=>Some(mul64(d,0.75)),1125=>Some(0),1115=>Some(mul32(d,0.66)),301=>Some(mul32(d,0.9)),76|77|78=>Some(mul32(d,0.95)),
                    85|1106|1032|242|309|132|964=>Some(mul64(d,0.85)),866|847|915|931=>Some(mul64(d,0.8)),1104|1028=>Some(mul64(d,0.4)),841=>Some(mul64(d,0.5)),1029|1030|914=>Some(mul64(d,0.6)),1031|912=>Some(mul64(d,0.7)),
                    913=>Some(mul64(d,0.66)),848|1033|1035|4=>Some(mul64(d,0.95)),950=>Some(mul64(d,0.98)),1117=>Some(mul32(d,0.8)),_=>None};
                if let Some(v)=nd{state.record.damage=v}
                if t==477&&r.penetrate>1{return hc(state,P26_HIT_SUMMON,158,477,0,0,0.0,0.0)}state.phase=158}
            158=>{if t==261&&v_len((r.velocity_x,r.velocity_y))<3.5{state.hit[HDMG]/=2;set_kb(state,kbv(state)/2.0)}
                if owned&&melee&&ob&OB_PARRY!=0&&ps&SET_DONT_PARRY==0{state.hit[HDMG]*=5;state.input.dmg_owner_bits&=!OB_PARRY;return h0(state,P26_HIT_PARRY_CLEAR,161)}state.phase=161}
            // SpawnHitVisuals, StatusNPC, tags, on-hit effects, buff flags.
            161=>{return pres(state,P26_PRES_HIT_VISUALS,162,0)}
            162=>{return h0(state,P26_HIT_STATUS,163)}
            163=>{if owned&&r.tag_effect_type>0{return h0(state,P26_HIT_TAG_APPLY,165)}state.phase=165}
            165=>{if owned&&n.life>5{return h0(state,P26_HIT_ON_HIT_EFFECTS,167)}state.phase=167}
            167=>{if ps&SET_IMMEDIATE_BUFF!=0{return h0(state,P26_HIT_BUFF_FLAGS,169)}state.phase=169}
            // Hit direction, armor penetration, melee enchantments, the strike.
            169=>{if t==317{state.record.ai[1]=-1.0;net(state)}
                let mut num40=r.direction;let toward=if inp.dmg_owner_center_x<vc.0{1}else{-1};
                if matches!(t,697|699|707|708|759|1118)||(188..=191).contains(&s)||s==15||t==22{num40=toward}
                if s==15{if ai0==0.0{set_kb(state,kbv(state)*0.35)}if ai0==6.0{set_kb(state,kbv(state)*0.5)}}
                state.hit[HDIR]=num40;
                if owned&&!hostile{let pct=state.hit[HPCT]as f32;state.hit[HDMG]+=check_armor(&n,state.hit[HPEN],pct)}
                if owned&&(melee||ps&SET_WHIP!=0){if inp.dmg_melee_enchant==6{state.hit[HDMG]=mul32(state.hit[HDMG],1.05)}if inp.dmg_melee_enchant==7{return spawn(state,170,289,0,vc,(n.velocity_x,n.velocity_y),0.0,0.0,0.0)}}
                state.phase=170}
            170=>{let(d,dir,cr,kb,n7)=(state.hit[HDMG],state.hit[HDIR],state.hit[HCRIT],kbv(state),state.hit[HNUM7]);return hc(state,P26_HIT_STRIKE,171,d,dir,cr,kb,0.0).map(|k|k.map(|mut k|{k.ints[4]=n7;k}))}
            171=>{state.hit[HN41]=hvi;if hv.bool_value!=0{state.hit[HF]|=F_ACT}
                if hvi>0&&n.life_max>5&&friendly&&!hostile&&s!=59{state.hit[HF]|=F10}
                if arrow&&owned&&s==1{state.record.ai[2]=f32::from_bits(r.ai[2].to_bits()|3);net(state)}
                let f=state.hit[HF];if f&F8!=0&&r.active!=0&&r.time_left>10&&f&F_ACT!=0&&nt==676&&can_be_reflected(&state.record){state.hit[HRET]=1;state.phase=230;continue}state.phase=173}
            // NPC.ReflectProjectile: the sound and dusts (presentation 1150), then the two Main.rand draws and the projectile's
            // writes. hit[HRET] 0 ends the hit (Inner's first site), 1 adds the penetrate and goes on (the 676 site).
            230=>return pres(state,P27_PRES_REFLECT,231,0),
            231=>return rng(state,-100,101,232),
            232=>{state.scratch_0=hvi;return rng(state,-100,101,233)}
            233=>{let rx=state.scratch_0 as f32;let ry=hvi as f32;let r=&mut state.record;
                r.flags_0|=(1<<7)|(1<<6);r.flags_0&=!(1<<8);
                let(pcx,pcy)=(r.position_x+(r.width/2)as f32,r.position_y+(r.height/2)as f32);
                let(mut vx,mut vy)=xna_normalize_f32(inp.dmg_owner_center_x-pcx,inp.dmg_owner_center_y-pcy);
                let old_len=(r.old_velocity_x*r.old_velocity_x+r.old_velocity_y*r.old_velocity_y).sqrt();vx*=old_len;vy*=old_len;
                let vlen=(vx*vx+vy*vy).sqrt();
                let(mut wx,mut wy)=xna_normalize_f32(rx,ry);wx*=vlen;wy*=vlen;wx+=vx*20.0;wy+=vy*20.0;
                let(nx,ny)=xna_normalize_f32(wx,wy);let vlen=(vx*vx+vy*vy).sqrt();r.velocity_x=nx*vlen;r.velocity_y=ny*vlen;
                r.damage/=2;r.damage/=2;r.penetrate=1;
                if state.hit[HRET]==0{return end(state,false)}state.record.penetrate+=1;state.phase=173}
            // ownedBySomeone & flag8: 997, 756, the lucky coin, 999, the yoyo procs, flag10's lifesteal and set-bonus procs.
            173=>{if !(owned&&fl&F8!=0){state.phase=190;continue}if t==997{let f9=(fl&F9!=0)as i32;return hc(state,P26_HIT_PUMPKIN,175,f9,0,0,0.0,0.0)}state.phase=175}
            175=>{if t==756&&r.penetrate==1{state.record.damage=0;state.record.penetrate=-1;state.hit[HF]|=F_STOP}
                if (fl&F9!=0||n.hit_bits&NB_VALUE!=0)&&ob&OB_LUCKY!=0{return rng(state,0,5,176)}state.phase=180}
            176=>{if hvi!=0{state.phase=180;continue}state.hit[HT0]=71;return rng(state,0,10,177)}
            177=>{if hvi==0{state.hit[HT0]=72}return rng(state,0,100,178)}
            178=>{if hvi==0{state.hit[HT0]=73}return rng(state,1,11,179)}
            179=>{return rng(state,10,31,181)}
            181=>{state.hit[HT1]=(hvi as f32*0.2*state.hit[HDIR]as f32).to_bits()as i32;return rng(state,-20,1,182)}
            182=>{let(ty,vx,vy)=(state.hit[HT0],f32::from_bits(state.hit[HT1]as u32),hvi as f32*0.2);return hc(state,P26_HIT_ITEM,180,ty,0,0,vx,vy)}
            180=>{if t==999&&r.owner==inp.my_player{return rng(state,0,3,183)}state.phase=184}
            183=>{if hvi==0{return h0(state,P26_HIT_BEE_999,184)}state.phase=184}
            184=>{if matches!(t,545|554|546|555)&&r.owner==inp.my_player{return h0(state,P26_HIT_YOYO_PROCS,186)}state.phase=186}
            186=>{if fl&F10!=0{let(a,b,f9)=(state.hit[HN41],state.hit[HDIR],(fl&F9!=0)as i32);return hc(state,P26_HIT_ON_HIT_PROCS,190,a,b,f9,0.0,0.0)}state.phase=190}
            190=>{if t==1088{return kill(state,192)}state.phase=192}
            // Immunity writes.
            192=>{if (390..=392).contains(&t){state.record.local_ai[1]=20.0}
                let(local,id_static,applies)=(bit(9),bit(10),bit(11));let head=state.extra[6];let cd=r.local_npc_hit_cooldown;let pen=r.penetrate;
                let mut imm:Option<i32>=None;let mut idw=0;let mut arr:Option<i32>=None;let mut slow=false;let mut post=0;let mut javelin=false;
                if id_static{if pen!=1||applies{imm=Some(0);idw=1}}
                else if t==434{state.record.num_updates=0}
                else if matches!(t,598|636|614){javelin=true}
                else if t==632{imm=Some(5);slow=true}
                else if t==514{imm=Some(1)}else if t==595||t==735{imm=Some(5)}else if t==927{imm=Some(4)}else if t==443||t==1110{imm=Some(8)}
                else if (424..=426).contains(&t)||t==634||t==635||t==659{imm=Some(5)}else if t==246||t==249{imm=Some(7)}else if t==16{imm=Some(8)}else if t==409{imm=Some(6)}
                else if t==582||t==902{imm=Some(7);if ai0!=1.0{state.record.ai[0]=1.0;net(state)}}
                else{
                    if t==451{if ai0==0.0{state.record.ai[0]+=pen as f32}else{state.record.ai[0]-=(pen+1)as f32}state.record.ai[1]=0.0;net(state);return end(state,false)}
                    if t==864{arr=Some(cd);imm=Some(0);if ai0>0.0{state.record.ai[0]=-1.0;state.record.ai[1]=0.0;net(state)}}
                    else if t==866{arr=Some(cd);imm=Some(0);state.record.penetrate-=1;
                        if state.record.penetrate==0{state.record.penetrate=1;state.record.damage=0;state.record.ai[1]=-1.0;net(state);state.hit[HF]|=F_STOP;post=1}else if r.owner==inp.my_player{post=2}}
                    else if t==611||t==612{imm=Some(4);arr=Some(cd)}
                    else if local&&cd!=-2{imm=Some(0);arr=Some(cd)}
                    else if pen!=1||applies{imm=Some(10)}
                }
                let mut alt=i32::MIN;if let Some(v)=arr{if head>=0{alt=v}else{state.aux.local_npc_immunity[i as usize]=v}}
                state.hit[HT2]=post;
                if javelin{return h0(state,P26_HIT_JAVELIN,193)}
                if imm.is_some()||idw!=0||alt!=i32::MIN{return hc(state,P26_HIT_IMMUNITY,193,imm.unwrap_or(i32::MIN),idw,alt,if slow{1.0}else{0.0},0.0)}
                state.phase=193}
            193=>{match state.hit[HT2]{1=>return end(state,false),2=>{found=Some(npc_target_los(&state.record,&state.aux,npcs,i,800.0)?);state.phase=195;continue}_=>{}}state.phase=196}
            195=>{let num78=hvi;let num79=state.record.ai[1];state.record.ai[1]=num78 as f32;if state.record.ai[1]!=num79{net(state)}
                if num78!=-1{if !(0..NPC_SLOTS as i32).contains(&num78)||num78 as usize>=npcs.len(){return Err(-2)}let tn=npcs[num78 as usize];
                    let tc=if num78==i{vc}else{(tn.position_x+(tn.width/2)as f32,tn.position_y+(tn.height/2)as f32)};let l=v_len((r.velocity_x,r.velocity_y));let(nx,ny)=xna_normalize_f32(tc.0-c.0,tc.1-c.1);state.record.velocity_x=l*nx;state.record.velocity_y=l*ny}
                state.phase=196}
            196=>{if t==710{return h0(state,P26_HIT_SHARPNEL,198)}state.phase=198}
            // Penetration and the per-type after-hit state.
            198=>{let rr=&mut state.record;
                if rr.penetrate>0&&t!=317&&t!=866{if t==357{rr.damage=mul64(rr.damage,0.8)}rr.penetrate-=1;if rr.penetrate==0{if bit(16){rr.penetrate=-1;rr.damage=0}state.hit[HF]|=F_STOP}}
                let rr=&mut state.record;
                if s==7{rr.ai[0]=1.0;rr.damage=0;rr.flags_0|=1<<12}
                else if t==23{if rr.penetrate<=0{if rr.ai[0]==0.0{rr.velocity_x*=0.0;rr.velocity_y*=0.0}rr.penetrate=-1;rr.ai[0]=1.0;rr.flags_0|=1<<12}}
                else if s==13||s==69{rr.ai[0]=1.0;rr.flags_0|=1<<12}
                else if t==607{rr.ai[0]=1.0;rr.flags_0|=1<<12;rr.flags_0&=!(1<<8)}
                else if (638..=640).contains(&t){rr.damage=mul64(rr.damage,0.96)}
                else if t==656{rr.local_ai[0]+=1.0}
                else if t==611{if rr.local_ai[1]<=0.0{return rngf(state,199)}rr.local_ai[1]=4.0}
                else if t==645&&rr.ai[1]!=-1.0{rr.ai[0]=0.0;rr.ai[1]=-1.0;rr.flags_0|=1<<12}
                state.phase=201}
            199=>{let d=r.damage;return spawn(state,200,612,d,vc,(0.0,0.0),10.0,0.0,0.85+hv.float_value*1.15)}
            200=>{state.record.local_ai[1]=4.0;state.phase=201}
            201=>{state.record.num_hits+=1;let rr=&mut state.record;
                if t==697{if rr.ai[0]>=42.0{rr.local_ai[1]=1.0}}
                else if t==699||t==728{return hc(state,P26_HIT_SUMMON,202,t,0,0,0.0,0.0)}
                else if t==706{rr.damage=mul32(rr.damage,0.95)}
                else if t==34{if rr.ai[0]==-1.0{rr.ai[1]=-1.0;rr.flags_0|=1<<12}}
                else if t==79{if rr.ai[0]==-1.0{rr.ai[1]=-1.0;rr.flags_0|=1<<12}return pres(state,P26_PRES_RAINBOW_ROD,202,0)}
                else if t==931||t==1039{found=Some(npc_target_los(&state.record,&state.aux,npcs,i,800.0)?);state.phase=203;continue}
                else if s==165{if fl&F_ACT!=0{return hc(state,P26_HIT_PLAYER_WRITE,202,1,0,0,0.0,0.0)}}
                else if t==623{return pres(state,P26_PRES_STARDUST_PUNCH,202,3)}
                else if t==1047{return h0(state,P26_HIT_RAINBOW_BOSS,204)}
                state.phase=202}
            203=>{if hvi!=-1{state.record.ai[0]=hvi as f32;net(state)}if t==1039{return pres(state,P26_PRES_STARDUST_PUNCH,202,2)}state.phase=202}
            204=>{if hvi!=0{state.hit[HF]|=F_STOP;return kill(state,202)}state.phase=202}
            // CareForAttackCD.
            202=>{if bit(23)&&owned&&r.owner<255{return hc(state,P26_HIT_PLAYER_WRITE,205,2,0,0,0.0,0.0)}state.phase=205}
            205=>{let keep=state.hit[HF]&F_STOP==0;return end(state,keep)}
            END_KEEP=>return end(state,true),
            END_STOP=>return end(state,false),
            _=>return Err(-4),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // A wooden arrow (penetrate 1) owned by the local player hits one slime: the pump walks the whole hit in pristine order.
    #[test]
    fn arrow_hit_walks_the_native_pipeline(){
        let players=vec![ProjectileAiPlayer{active:1,..ProjectileAiPlayer::default()};PLAYER_SLOTS];let mut npcs=vec![ProjectileAiNpc::default();NPC_SLOTS];
        npcs[3]=ProjectileAiNpc{active:1,index:3,projectile_type:1,position_x:100.0,position_y:100.0,width:20,height:20,life:50,life_max:50,can_be_hit_by_owner:1,owner_melee_hit_ok:1,..ProjectileAiNpc::default()};
        // minion (bit 14) keeps CutTiles out: the unit tests have no tile grid.
        let flags=(1u32<<1)|(1<<8)|(1<<25)|(1<<15)|(1<<14);
        let record=ProjectileRecord{active:1,projectile_type:1,ai_style:1,owner:0,damage:10,knock_back:2.0,penetrate:1,max_penetrate:1,position_x:100.0,position_y:100.0,width:10,height:10,velocity_x:5.0,direction:1,flags_0:flags,..ProjectileRecord::default()};
        let mut state=ProjectileAiContextState{version:1,input:ProjectileAiContextInput{my_player:0,net_mode:0,max_tiles_x:100,max_tiles_y:100,dmg_ranged_crit:4,..ProjectileAiContextInput::default()},record,..ProjectileAiContextState::default()};
        let mut kinds=Vec::new();let mut cmd=projectile_damage_advance(&mut state,None,&players,&npcs).unwrap();let mut strike=None;
        for _ in 0..64{
            let kind=cmd.kind;if kind==0{break}kinds.push(if kind==P25_AI_PRESENTATION{cmd.ints[0]as u16}else{kind});
            let mut h=ProjectileSchedulerHostResult::default();
            match cmd.kind{P25_AI_RNG_RANGE=>h.int_value=if cmd.ints[0]==1{100}else{0},P26_HIT_TAG_MODIFY=>h.int_value=cmd.ints[1],P26_HIT_STRIKE=>{strike=Some((cmd.ints[0],cmd.ints[1],cmd.ints[2],cmd.ints[3],cmd.floats[0],cmd.ints[4]));h.int_value=10;h.bool_value=1}_=>{}}
            cmd=projectile_damage_advance(&mut state,Some(h),&players,&npcs).unwrap();
        }
        let last=cmd.kind;assert_eq!(last,0);
        assert_eq!(kinds,vec![P26_DAMAGE_PACK,P25_AI_RNG_RANGE,P26_HIT_TAG_MODIFY,P25_AI_RNG_RANGE,1000,P26_HIT_BANNER,1001,P26_HIT_STATUS,P26_HIT_ON_HIT_EFFECTS,P26_HIT_STRIKE,P26_HIT_ON_HIT_PROCS]);
        assert_eq!(strike,Some((3,10,1,0,2.0,10)));
        let r=state.record;let(pen,hits,ai2)=(r.penetrate,r.num_hits,r.ai[2].to_bits());assert_eq!((pen,hits,ai2&3),(0,1,3));
    }
}
