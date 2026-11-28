// P27-001..003: Projectile.FishingCheck in Rust (pristine Projectile.cs 20594-21730 and GameContent/FishDropRules).
// Entered from style 61's bite timer (ai61 phase 18) at phase 200. Rust owns the pond census over the native tile grid
// (GetFishingPondWidth/GetFishingPondState), the fishing context numbers (TryBuildFishingContext: water, atmosphere and
// water quality, luck, height level, junk, the drop levels, the quest-fish probe, PrepareFishingContext's biome rolls),
// SpawnFakeFishInWater's decisions, the FishingCheck roll, FishingCheck_RollEnemySpawns, the whole FishDropsDB rule list
// (`RULES`, GameContentFishDropPopulator.Populate in order, drawn from the fishing context's own UnifiedRandom, which Rust
// owns: `CONTEXT_RNG`), and the bobber state SetFishingCheckResults writes (ai[1], localAI[1], localAI[2], netUpdate).
// Every Main.rand draw goes through host commands 1 (Next) and 5 (NextFloat) in pristine order.
// Managed facts come in the input's fish_* fields (filled for bobbers only). C# services (ProjectileFishing.cs):
// 300 the chum count of one pond column (ChumBucketProjectileHelper, only when any chum is recorded), 301 the owner's
// displayedFishingInfo text (ints[1]: 0 NotEnoughWater, 1 FishingWarning, 2 FishingPower, 3 FullFishingPower), 302 the
// lava-fishing achievement. Presentations: 1100 a lake sparkle, 1101 a fake fish (with its jump decision), 1102 the
// rolled item's fake-fish particles (sonar and MagnetFakeFish), 1103/1104 the sonar popups for an item/enemy.
// FishingCheck_RollItemDropOld is dead code in pristine (no caller) and is not ported.
// The cross-yield fishing attempt lives in `SESSIONS`, keyed by the bobber's whoAmI, for the length of one AI call.
#![allow(unused_imports,unused_variables)]
use super::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

pub(super) const P27_FISH_CHUMS:u16=300;
pub(super) const P27_FISH_INFO:u16=301;
pub(super) const P27_FISH_ACHIEVEMENT:u16=302;
pub(super) const FISH_SPARKLE:i32=1100;
pub(super) const FISH_FAKE_FISH:i32=1101;
pub(super) const FISH_ROLLED_PARTICLES:i32=1102;
pub(super) const FISH_SONAR_ITEM:i32=1103;
pub(super) const FISH_SONAR_ENEMY:i32=1104;

// fish_bits (input)
pub const FB_POLE_LAVA:u32=1;pub const FB_BAIT_LAVA:u32=2;pub const FB_ACC_LAVA:u32=4;pub const FB_CRATE_POTION:u32=8;pub const FB_SONAR:u32=16;
pub const FB_HAS_QUEST_ITEM:u32=32;pub const FB_ANGLER:u32=64;pub const FB_QUEST_FINISHED:u32=128;pub const FB_DUKE:u32=256;pub const FB_CHUMS:u32=512;
pub const FB_NOT_THE_BEES:u32=1024;pub const FB_BLOOD_MOON:u32=2048;pub const FB_HARD_MODE:u32=4096;pub const FB_RED_SLIME_UNLOCKED:u32=8192;
pub const FB_DOWNED_BOSS3:u32=16384;pub const FB_COMBAT_BOOK:u32=32768;pub const FB_OWNER_WET:u32=65536;
// fish_zones (input): Main.player[owner].Zone*
pub const FZ_CORRUPT:u32=1;pub const FZ_CRIMSON:u32=2;pub const FZ_JUNGLE:u32=4;pub const FZ_SNOW:u32=8;pub const FZ_DUNGEON:u32=16;
pub const FZ_DESERT:u32=32;pub const FZ_BEACH:u32=64;pub const FZ_HALLOW:u32=128;pub const FZ_GLOWSHROOM:u32=256;

// FishingAttempt plus FishingContext's rolled flags, and the scan/loop cursors.
#[derive(Clone,Debug,Default)]
pub(crate) struct FishSession{
    pub x:i32,pub y:i32,pub in_lava:bool,pub in_honey:bool,pub water:i32,pub chums:i32,pub level:i32,pub can_lava:bool,pub needed:i32,pub quality:f32,
    pub height:i32,pub junk:bool,pub common:bool,pub uncommon:bool,pub rare:bool,pub veryrare:bool,pub legendary:bool,pub crate_:bool,pub quest:i32,
    pub item:i32,pub enemy:i32,pub corrupt:bool,pub crimson:bool,pub jungle:bool,pub snow:bool,pub desert:bool,pub infected:bool,pub remix_ocean:bool,
    pub columns:Vec<(i32,i32)>,pub cursor:usize,pub drops:[i32;6],pub display:Vec<(i32,f32)>,pub freq_sum:f32,pub fake_min:i32,pub fake_max:i32,pub depth:i32,
}
static SESSIONS:Mutex<BTreeMap<i32,FishSession>>=Mutex::new(BTreeMap::new());
// Projectile._context.Random: pristine seeds it once from Environment.TickCount; Rust keeps one stream with a fixed seed.
static CONTEXT_RNG:Mutex<Option<crate::unified_random::UnifiedRandom>>=Mutex::new(None);
const CONTEXT_SEED:i32=0x5EED_F15;
pub(crate) fn context_next(max:i32)->Result<i32,i32>{let mut g=CONTEXT_RNG.lock().unwrap_or_else(|e|e.into_inner());let r=g.get_or_insert_with(||crate::unified_random::UnifiedRandom::new(CONTEXT_SEED));r.next_max(max).map_err(|_|-2)}
#[cfg(test)]pub(crate) fn context_reseed(seed:i32){*CONTEXT_RNG.lock().unwrap_or_else(|e|e.into_inner())=Some(crate::unified_random::UnifiedRandom::new(seed));}

// ---- FishDropRules ------------------------------------------------------------------------------------------------
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) enum C{Hard,Early,InLava,InHoney,Junk,Crate,AnyEnemies,CanLava,Dungeon,Beach,Hallow,Mushroom,TrueDesert,TrueSnow,Remix,H1,H1And2,HAbove1,HAboveAnd1,HUnder2,HAbove2,H0,H3,UnderRock,
    Corruption,Crimson,Jungle,Snow,Desert,HallowDesert,Ocean,Water1000,BloodMoon,NoCombatBook,Quest(i32),QuestRemix(i32)}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) enum R{Any,Legendary,VeryRare,Rare,Uncommon,Common,Bomb,UncommonOrCommon}
impl R{
    fn frequency(self)->f32{match self{R::Any=>1.0,R::Legendary=>0.1,R::VeryRare=>0.25,R::Rare=>0.4,R::Uncommon=>0.8,R::Common=>1.0,R::Bomb=>0.6,R::UncommonOrCommon=>1.0}}
    fn matches(self,f:&FishSession)->bool{match self{R::Any=>true,R::Legendary=>f.legendary,R::VeryRare=>f.veryrare,R::Rare=>f.rare,R::Uncommon=>f.uncommon,R::Common=>f.common,
        R::Bomb=>!f.legendary&&!f.veryrare&&f.uncommon,R::UncommonOrCommon=>f.uncommon||f.common}}
}
pub(crate) struct Rule{pub items:&'static[i32],pub num:i32,pub den:i32,pub conds:&'static[C],pub rarity:R}
impl Rule{fn stopper(&self)->bool{self.items.is_empty()||(self.rarity==R::Any&&self.den==self.num)}}
// The world and owner facts the conditions read.
pub(crate) struct FishWorld{pub bits:u32,pub zones:u32,pub remix:bool,pub max_tiles_x:i32,pub rock_layer:f64}
fn cond(c:C,f:&FishSession,w:&FishWorld)->bool{
    let b=|m:u32|w.bits&m!=0;let z=|m:u32|w.zones&m!=0;
    let original_ocean=f.height<=1&&(f.x<380||f.x>w.max_tiles_x-380)&&f.water>1000;
    match c{C::Hard=>b(FB_HARD_MODE),C::Early=>!b(FB_HARD_MODE),C::InLava=>f.in_lava,C::InHoney=>f.in_honey,C::Junk=>f.junk,C::Crate=>f.crate_,C::AnyEnemies=>f.enemy>0,
        C::CanLava=>f.can_lava,C::Dungeon=>z(FZ_DUNGEON)&&b(FB_DOWNED_BOSS3),C::Beach=>z(FZ_BEACH),C::Hallow=>z(FZ_HALLOW),C::Mushroom=>z(FZ_GLOWSHROOM),C::TrueDesert=>z(FZ_DESERT),
        C::TrueSnow=>z(FZ_SNOW),C::Remix=>w.remix,C::H1=>f.height==1,C::H1And2=>f.height==1||f.height==2,C::HAbove1=>f.height>1,C::HAboveAnd1=>f.height>=1,C::HUnder2=>f.height<2,
        C::HAbove2=>f.height>2,C::H0=>f.height==0,C::H3=>f.height==3,C::UnderRock=>f.y as f64>=w.rock_layer,C::Corruption=>f.corrupt,C::Crimson=>f.crimson,C::Jungle=>f.jungle,
        C::Snow=>f.snow,C::Desert=>f.desert,C::HallowDesert=>f.infected&&z(FZ_HALLOW),C::Ocean=>f.remix_ocean||original_ocean,C::Water1000=>f.water>1000,C::BloodMoon=>b(FB_BLOOD_MOON),
        C::NoCombatBook=>!b(FB_COMBAT_BOOK),C::Quest(t)=>f.quest==t,C::QuestRemix(t)=>f.quest==t&&w.remix}
}
fn meets(r:&Rule,f:&FishSession,w:&FishWorld)->bool{r.conds.iter().all(|&c|cond(c,f,w))}
// FishDropRuleList.TryGetItemDropType: the first rule whose Attempt succeeds (a stopper succeeds with item 0).
pub(crate) fn try_get_item_drop(f:&FishSession,w:&FishWorld)->Result<i32,i32>{
    for r in RULES{if !meets(r,f,w){continue}if context_next(r.den)?>=r.num{continue}if !r.rarity.matches(f){continue}
        return Ok(if r.items.is_empty(){0}else{r.items[context_next(r.items.len()as i32)? as usize]})}
    Ok(0)
}
// FishDropRuleList.GetDisplayableDrops.
pub(crate) fn displayable_drops(f:&FishSession,w:&FishWorld)->Result<Vec<(i32,f32)>,i32>{
    let mut out=Vec::new();
    for r in RULES{if !meets(r,f,w){continue}let item=if r.items.is_empty(){0}else{r.items[context_next(r.items.len()as i32)? as usize]};out.push((item,r.rarity.frequency()));if r.stopper(){break}}
    Ok(out)
}
macro_rules! rule{($r:ident,$n:expr,$d:expr,[$($i:expr),*],[$($c:expr),*])=>{Rule{items:&[$($i),*],num:$n,den:$d,conds:&[$($c),*],rarity:R::$r}}}
macro_rules! quest{($r:ident,$d:expr,$i:expr,[$($c:expr),*])=>{Rule{items:&[$i],num:1,den:$d,conds:&[$($c,)* C::Quest($i)],rarity:R::$r}}}
// GameContentFishDropPopulator.Populate, in order (AddWithHardmode expands to its early and hardmode rules).
pub(crate) static RULES:&[Rule]=&[
    rule!(Any,1,1,[],[C::AnyEnemies]),
    // LavaDrops
    rule!(Any,1,6,[4877],[C::InLava,C::CanLava,C::Crate,C::Early]),rule!(Any,1,6,[4878],[C::InLava,C::CanLava,C::Crate,C::Hard]),
    rule!(Legendary,1,3,[4819,4820,4872,2331],[C::InLava,C::CanLava,C::Hard]),rule!(Legendary,1,3,[4819,4820,4872],[C::InLava,C::CanLava,C::Early]),
    rule!(VeryRare,1,1,[2312],[C::InLava,C::CanLava]),rule!(Rare,1,1,[2315],[C::InLava,C::CanLava]),rule!(Any,1,1,[],[C::InLava]),
    // HoneyDrops
    rule!(Rare,1,1,[2314],[C::InHoney]),rule!(Uncommon,1,2,[2314],[C::InHoney]),quest!(Uncommon,1,2451,[C::InHoney]),rule!(Any,1,1,[],[C::InHoney]),
    // JunkDrops
    rule!(Any,1,8,[5275],[C::Junk]),rule!(Any,1,1,[2337,2338,2339],[C::Junk]),rule!(Any,1,1,[],[C::Junk]),
    // CrateDrops
    rule!(Rare,1,1,[3205],[C::Crate,C::Dungeon,C::Early]),rule!(Rare,1,1,[3984],[C::Crate,C::Dungeon,C::Hard]),
    rule!(Rare,1,1,[5002],[C::Crate,C::Beach,C::Early]),rule!(Rare,1,1,[5003],[C::Crate,C::Beach,C::Hard]),
    rule!(Rare,1,1,[3203],[C::Crate,C::Corruption,C::Early]),rule!(Rare,1,1,[3982],[C::Crate,C::Corruption,C::Hard]),
    rule!(Rare,1,1,[3204],[C::Crate,C::Crimson,C::Early]),rule!(Rare,1,1,[3983],[C::Crate,C::Crimson,C::Hard]),
    rule!(Rare,1,1,[3207],[C::Crate,C::Hallow,C::Early]),rule!(Rare,1,1,[3986],[C::Crate,C::Hallow,C::Hard]),
    rule!(Rare,1,1,[3208],[C::Crate,C::Jungle,C::Early]),rule!(Rare,1,1,[3987],[C::Crate,C::Jungle,C::Hard]),
    rule!(Rare,1,1,[4405],[C::Crate,C::Snow,C::Early]),rule!(Rare,1,1,[4406],[C::Crate,C::Snow,C::Hard]),
    rule!(Rare,1,1,[4407],[C::Crate,C::TrueDesert,C::Early]),rule!(Rare,1,1,[4408],[C::Crate,C::TrueDesert,C::Hard]),
    rule!(Rare,1,1,[3206],[C::Crate,C::H0,C::Early]),rule!(Rare,1,1,[3985],[C::Crate,C::H0,C::Hard]),
    rule!(Rare,1,1,[5002],[C::Crate,C::Remix,C::H1,C::UnderRock,C::Early]),rule!(Rare,1,1,[5003],[C::Crate,C::Remix,C::H1,C::UnderRock,C::Hard]),
    rule!(Legendary,1,1,[2336],[C::Crate,C::Early]),rule!(Legendary,1,1,[3981],[C::Crate,C::Hard]),
    rule!(VeryRare,1,1,[2336],[C::Crate,C::Early]),rule!(VeryRare,1,1,[3981],[C::Crate,C::Hard]),
    rule!(Rare,1,1,[2335],[C::Crate,C::Early]),rule!(Rare,1,1,[3980],[C::Crate,C::Hard]),
    rule!(Uncommon,1,1,[2335],[C::Crate,C::Early]),rule!(Uncommon,1,1,[3980],[C::Crate,C::Hard]),
    rule!(Any,1,1,[2334],[C::Crate,C::Early]),rule!(Any,1,1,[3979],[C::Crate,C::Hard]),
    rule!(Any,1,1,[],[C::Crate]),
    // RareDrops
    rule!(Legendary,1,2,[4382],[C::BloodMoon,C::NoCombatBook]),rule!(Legendary,1,2,[5240],[C::BloodMoon]),rule!(Legendary,1,5,[2423],[]),rule!(Legendary,1,5,[3225],[]),
    rule!(Legendary,1,10,[2420],[]),rule!(Bomb,1,5,[3196],[]),
    // RemixDrops
    rule!(Uncommon,1,1,[2461],[C::QuestRemix(2461)]),rule!(Uncommon,1,1,[2458],[C::QuestRemix(2458)]),rule!(Uncommon,1,1,[2459],[C::QuestRemix(2459)]),
    rule!(Uncommon,1,1,[2479],[C::QuestRemix(2479)]),rule!(Uncommon,1,1,[2456],[C::QuestRemix(2456)]),rule!(Uncommon,1,1,[2474],[C::QuestRemix(2474)]),
    rule!(Uncommon,1,1,[2478],[C::QuestRemix(2478)]),rule!(Uncommon,1,1,[2450],[C::QuestRemix(2450)]),rule!(Uncommon,1,1,[2464],[C::QuestRemix(2464)]),
    rule!(Uncommon,1,1,[2469],[C::QuestRemix(2469)]),
    // DungeonDrops
    rule!(VeryRare,1,12,[3000],[C::Dungeon]),rule!(VeryRare,1,12,[2999],[C::Dungeon]),
    // CorruptionDrops
    rule!(Legendary,2,3,[2429],[C::TrueSnow,C::Corruption,C::Hard,C::H3]),rule!(Legendary,1,2,[3210],[C::Corruption,C::Hard]),rule!(Rare,1,1,[2330],[C::Corruption]),
    quest!(Uncommon,1,2454,[C::Corruption]),quest!(Uncommon,1,2485,[C::Corruption]),quest!(Uncommon,1,2457,[C::Corruption]),rule!(Uncommon,1,1,[2318],[C::Corruption]),
    // CrimsonDrops
    rule!(Legendary,2,3,[2429],[C::TrueSnow,C::Crimson,C::Hard,C::H3]),rule!(Legendary,1,2,[3211],[C::Crimson,C::Hard]),quest!(Uncommon,1,2477,[C::Crimson]),
    quest!(Uncommon,1,2463,[C::Crimson]),rule!(Uncommon,1,1,[2319],[C::Crimson]),rule!(Common,1,1,[2305],[C::Crimson]),
    // HallowedDrops (the infected desert first, then the hallow)
    rule!(Legendary,1,1,[5490],[C::HallowDesert]),quest!(Uncommon,1,4393,[C::HallowDesert]),quest!(Uncommon,1,4394,[C::HallowDesert]),rule!(Uncommon,1,1,[4410],[C::HallowDesert]),
    rule!(Any,1,3,[4402],[C::HallowDesert]),rule!(Any,1,1,[4401],[C::HallowDesert]),
    rule!(Legendary,2,3,[2429],[C::TrueSnow,C::Hallow,C::Hard,C::H3]),rule!(Legendary,1,2,[3209],[C::Hallow,C::Hard]),rule!(Legendary,2,3,[5274],[C::Hallow,C::Hard]),
    rule!(VeryRare,1,1,[2317],[C::Hallow,C::HAbove1]),quest!(Uncommon,1,2465,[C::Hallow,C::HAbove1]),quest!(Uncommon,1,2468,[C::Hallow,C::HUnder2]),rule!(Rare,1,1,[2310],[C::Hallow]),
    quest!(Uncommon,1,2471,[C::Hallow]),rule!(Uncommon,1,1,[2307],[C::Hallow]),
    // GlowingMushroomsDrops
    quest!(Uncommon,1,2475,[C::Mushroom]),
    // SnowDrops
    quest!(Uncommon,1,2467,[C::Snow,C::HUnder2]),quest!(Uncommon,1,2470,[C::Snow,C::H1]),quest!(Uncommon,1,2484,[C::Snow,C::HAbove1]),quest!(Uncommon,1,2466,[C::Snow,C::HAbove1]),
    rule!(Common,1,12,[3197],[C::Snow]),rule!(Uncommon,1,6,[3197],[C::Snow]),rule!(Uncommon,1,1,[2306],[C::Snow]),rule!(Common,1,1,[2299],[C::Snow]),rule!(Any,1,3,[2309],[C::Snow,C::HAbove1]),
    // JungleDrops
    rule!(Legendary,2,3,[5463],[C::Jungle,C::Hard]),rule!(Legendary,2,3,[5634],[C::Jungle]),quest!(Uncommon,1,2452,[C::Jungle,C::H1]),quest!(Uncommon,1,2483,[C::Jungle,C::H1]),
    quest!(Uncommon,1,2488,[C::Jungle,C::H1]),quest!(Uncommon,1,2486,[C::Jungle,C::HAboveAnd1]),rule!(Uncommon,1,1,[2311],[C::Jungle,C::HAbove1]),rule!(Uncommon,1,1,[2313],[C::Jungle]),
    rule!(Common,1,1,[2302],[C::Jungle]),
    // OceanDrops
    rule!(VeryRare,1,2,[2341],[C::Ocean]),rule!(VeryRare,1,1,[2342],[C::Ocean]),rule!(Rare,1,5,[2438],[C::Ocean]),rule!(Rare,1,3,[2332],[C::Ocean]),quest!(Uncommon,1,2480,[C::Ocean]),
    quest!(Uncommon,1,2481,[C::Ocean]),rule!(Uncommon,1,1,[2316],[C::Ocean]),rule!(Common,1,2,[2301],[C::Ocean]),rule!(Common,1,1,[2300],[C::Ocean]),rule!(Any,1,1,[2297],[C::Ocean]),
    rule!(Any,1,1,[],[C::Ocean]),
    // DesertDrops
    rule!(Legendary,1,3,[5490],[C::Desert]),quest!(Uncommon,1,4393,[C::Desert]),quest!(Uncommon,1,4394,[C::Desert]),rule!(Uncommon,1,1,[4410],[C::Desert]),rule!(Any,1,3,[4402],[C::Desert]),
    rule!(Any,1,1,[4401],[C::Desert]),
    // FloatingIslandDrops
    quest!(Uncommon,1,2461,[C::HUnder2]),quest!(Uncommon,1,2453,[C::H0]),quest!(Uncommon,1,2473,[C::H0]),quest!(Uncommon,1,2476,[C::H0]),quest!(Uncommon,1,2458,[C::HUnder2]),
    quest!(Uncommon,1,2459,[C::HUnder2]),rule!(Uncommon,1,1,[2304],[C::H0]),
    // SurfaceDrops
    quest!(Uncommon,1,2455,[C::H1And2]),quest!(Uncommon,1,2479,[C::H1]),quest!(Uncommon,1,2456,[C::H1]),quest!(Uncommon,1,2474,[C::H1]),rule!(Rare,1,10,[2437],[C::HAbove1,C::Hard]),
    rule!(Rare,1,9,[2436],[C::HAbove1,C::Hard]),rule!(Rare,1,5,[2436],[C::HAbove1,C::Early]),rule!(Legendary,2,3,[2308],[C::HAbove1]),rule!(VeryRare,1,2,[2320],[C::HAbove1]),
    rule!(Rare,1,1,[2321],[C::HAbove1]),quest!(Uncommon,1,2478,[C::HAbove1]),quest!(Uncommon,1,2450,[C::HAbove1]),quest!(Uncommon,1,2464,[C::HAbove1]),quest!(Uncommon,1,2469,[C::HAbove1]),
    quest!(Uncommon,1,2462,[C::HAbove2]),quest!(Uncommon,1,2482,[C::HAbove2]),quest!(Uncommon,1,2472,[C::HAbove2]),quest!(Uncommon,1,2460,[C::HAbove2]),rule!(Uncommon,3,4,[2303],[C::HAbove1]),
    rule!(UncommonOrCommon,1,4,[2303,2309,2309,2309],[C::HAbove1]),quest!(Uncommon,1,2487,[]),rule!(Common,1,1,[2298],[C::Water1000]),rule!(Any,1,1,[2290],[]),
];

// ---- pond scans ------------------------------------------------------------------------------------------------------
// `Main.tile[i, j] != null && liquid > 0 && !WorldGen.SolidTile(i, j)`; also returns (lava, honey).
fn open_water(i:i32,j:i32)->Result<Option<(bool,bool)>,i32>{
    Ok(match crate::tile_grid::projectile_fishing_cell(i,j)?{Some((liquid,kind,solid))if liquid>0&&!solid=>Some((kind==1,kind==2)),_=>None})
}
// GetFishingPondWidth.
pub(crate) fn pond_width(x:i32,y:i32,max_tiles_x:i32)->Result<(i32,i32),i32>{
    let mut min=x;while min>10&&open_water(min,y)?.is_some(){min-=1}
    let mut max=x;while max<max_tiles_x-10&&open_water(max,y)?.is_some(){max+=1}
    Ok((min,max))
}
// GetFishingPondState without the chum counts: (lava, honey, numWaters before the honey bonus, the (x, depth) columns).
pub(crate) fn pond_state(x:i32,y:i32,max_tiles_x:i32,max_tiles_y:i32)->Result<(bool,bool,i32,Vec<(i32,i32)>),i32>{
    let(min,max)=pond_width(x,y,max_tiles_x)?;let(mut lava,mut honey,mut n)=(false,false,0);let mut columns=Vec::new();
    for i in min..=max{let mut j=y;let mut depth=0;
        while let Some((l,h))=open_water(i,j)?{if j>=max_tiles_y-10{break}n+=1;depth+=1;if l{lava=true}else if h{honey=true}j+=1}
        if depth>0{columns.push((i,depth))}}
    Ok((lava,honey,n,columns))
}

fn world(input:&ProjectileAiContextInput)->FishWorld{FishWorld{bits:input.fish_bits,zones:input.fish_zones,remix:input.remix_world!=0,max_tiles_x:input.max_tiles_x,rock_layer:input.fish_rock_layer}}

// Phases 200-299 of style 61 (see the header). Returns the next host command, or the default command when FishingCheck ends.
pub(super) fn fishing_advance(state:&mut ProjectileAiContextState,host_value:i32,host_float:f32)->Result<KillCommand,i32>{
    let who=state.record.who_am_i;
    let mut sessions=SESSIONS.lock().unwrap_or_else(|e|e.into_inner());
    if state.phase==200{sessions.insert(who,FishSession::default());}
    let Some(f)=sessions.get_mut(&who)else{return Err(-4)};
    let result=fishing_step(state,f,host_value,host_float);
    let finished=match &result{Ok(c)=>c.kind==0,Err(_)=>true};
    if finished{sessions.remove(&who);}
    result
}

fn fishing_step(state:&mut ProjectileAiContextState,f:&mut FishSession,host_value:i32,host_float:f32)->Result<KillCommand,i32>{
    let(mx,my)=(state.input.max_tiles_x,state.input.max_tiles_y);let w=world(&state.input);let bits=state.input.fish_bits;let b=|m:u32|bits&m!=0;
    let owner=state.record.owner;
    let rng=|state:&mut ProjectileAiContextState,a:i32,c:i32,next:u16|{state.phase=next;state.waiting=P25_AI_RNG_RANGE;let mut k=p25_ai_command(P25_AI_RNG_RANGE);k.ints[0]=a;k.ints[1]=c;k};
    let float=|state:&mut ProjectileAiContextState,next:u16|{state.phase=next;state.waiting=P25_AI_RNG_FLOAT;p25_ai_command(P25_AI_RNG_FLOAT)};
    let info=|state:&mut ProjectileAiContextState,kind:i32,level:i32,quality:f32,next:u16|{state.phase=next;state.waiting=P27_FISH_INFO;let mut k=p25_ai_command(P27_FISH_INFO);k.ints[0]=owner;k.ints[1]=kind;k.ints[2]=level;k.floats[0]=quality;k};
    let present=|state:&mut ProjectileAiContextState,id:i32,next:u16|{state.phase=next;state.waiting=P25_AI_PRESENTATION;let mut k=p25_ai_command(P25_AI_PRESENTATION);k.ints[0]=id;k};
    let done=|state:&mut ProjectileAiContextState|{state.phase=298;Ok(KillCommand::default())};
    loop{match state.phase{
        // TryBuildFishingContext: the owner-underwater gate, the bobber's tile and the pond census.
        200=>{let r=&state.record;let(cx,cy)=(r.position_x+r.width as f32*0.5,r.position_y+r.height as f32*0.5);
            if b(FB_OWNER_WET)&&!(cy>=state.input.fish_owner_mounted_y){return done(state)}
            f.x=(cx/16.0)as i32;f.y=(cy/16.0)as i32;
            let(lava,honey,n,columns)=pond_state(f.x,f.y,mx,my)?;f.in_lava=lava;f.in_honey=honey;f.water=n;f.columns=columns;f.cursor=0;f.chums=0;
            state.phase=if b(FB_CHUMS){201}else{202}}
        // GetChumsInLocation over each wet tile, one column per host query.
        201=>{if f.cursor<f.columns.len(){let(i,depth)=f.columns[f.cursor];state.phase=260;state.waiting=P27_FISH_CHUMS;let mut k=p25_ai_command(P27_FISH_CHUMS);k.ints[0]=i;k.ints[1]=f.y;k.ints[2]=depth;return Ok(k)}
            state.phase=202}
        260=>{f.chums+=host_value;f.cursor+=1;state.phase=201}
        202=>{if f.in_honey{f.water=(f.water as f64*1.5)as i32}if b(FB_NOT_THE_BEES){return Ok(rng(state,0,2,203))}state.phase=204}
        203=>{if host_value==0{f.in_honey=false}state.phase=204}
        204=>{if f.water<75{return Ok(info(state,0,0,0.0,298))}
            let bait=state.input.fishing_bait;
            if bait==2673{return Ok(info(state,1,0,0.0,205))}
            f.level=state.input.fishing_level;if f.level==0{return done(state)}
            f.can_lava=b(FB_POLE_LAVA)||b(FB_BAIT_LAVA)||b(FB_ACC_LAVA);
            if f.chums>0{f.level+=11}if f.chums>1{f.level+=6}if f.chums>2{f.level+=3}
            return Ok(info(state,2,f.level,0.0,206))}
        // The truffle worm: Duke Fishron's summon roll.
        205=>{if (f.x<380||f.x>mx-380)&&f.water>1000&&!b(FB_DUKE){return Ok(rng(state,-180,-60,207))}return done(state)}
        207=>{let r=&mut state.record;r.ai[1]=(host_value-100)as f32;r.local_ai[1]=1.0;r.local_ai[2]=2673.0;r.flags_0|=1<<12;return done(state)}
        // Atmosphere, water quality.
        206=>{let n=mx as f32/4200.0;let n=n*n;let mut atmo=(((state.record.position_y/16.0-(60.0+10.0*n))as f64)/(state.input.world_surface/6.0))as f32;
            if (atmo as f64)<0.25{atmo=0.25}if atmo>1.0{atmo=1.0}
            f.needed=(300.0f32*atmo)as i32;let mut q=f.water as f32/f.needed as f32;if q<1.0{f.level=(f.level as f32*q)as i32}q=1.0-q;f.quality=q;
            if f.water<f.needed{return Ok(info(state,3,f.level,q,208))}state.phase=208}
        // Luck.
        208=>return Ok(float(state,209)),
        209=>{let luck=state.input.fish_luck;
            if luck<0.0{if host_float< -luck{return Ok(float(state,210))}}else if host_float<luck{return Ok(float(state,211))}
            state.phase=212}
        210=>{f.level=(f.level as f64*(0.9-host_float as f64*0.3))as i32;state.phase=212}
        211=>{f.level=(f.level as f64*(1.1+host_float as f64*0.3))as i32;state.phase=212}
        // Height level.
        212=>{let ws=state.input.world_surface;let rock=state.input.fish_rock_layer;let y=f.y as f64;
            if w.remix{f.height=if y<ws*0.5{0}else if y<ws{1}else if y<rock{3}else if f.y<my-300{2}else{4};if f.height==2{return Ok(rng(state,0,2,213))}}
            else{f.height=if y<ws*0.5{0}else if y<ws{1}else if y<rock{2}else if f.y<my-300{3}else{4}}
            state.phase=214}
        213=>{if host_value==0{f.height=1}state.phase=214}
        // Junk.
        214=>return Ok(rng(state,0,50,215)),
        215=>{if host_value>f.level{return Ok(rng(state,0,50,216))}f.junk=false;state.phase=217}
        216=>{f.junk=host_value>f.level&&f.water<f.needed;state.phase=217}
        // FishingCheck_RollDropLevels. Pristine divides by fishingLevel and throws when it reached 0 (a scaled-down level
        // below 4); here it is clamped to 1 so the port never crashes.
        217=>{let l=f.level.max(1);let mut d=[150/l,150*2/l,150*7/l,150*15/l,150*30/l,0];let floor=[2,3,4,5,6];for k in 0..5{if d[k]<floor[k]{d[k]=floor[k]}}
            d[5]=10+if b(FB_CRATE_POTION){15}else{0};f.drops=d;f.cursor=0;state.phase=218}
        218=>{if f.cursor<6{let max=if f.cursor<5{f.drops[f.cursor]}else{100};return Ok(rng(state,0,max,261))}
            // FishingCheck_ProbeForQuestFish.
            f.quest=state.input.fish_quest_item;if b(FB_HAS_QUEST_ITEM)||!b(FB_ANGLER)||b(FB_QUEST_FINISHED){f.quest=-1}
            // PrepareFishingContext.
            let z=|m:u32|state.input.fish_zones&m!=0;f.corrupt=z(FZ_CORRUPT);f.crimson=z(FZ_CRIMSON);f.jungle=z(FZ_JUNGLE);f.snow=z(FZ_SNOW);
            if b(FB_NOT_THE_BEES)&&!w.remix{return Ok(rng(state,0,2,219))}state.phase=220}
        261=>{let k=f.cursor;let hit=if k<5{host_value==0}else{host_value<f.drops[5]};
            match k{0=>f.common=hit,1=>f.uncommon=hit,2=>f.rare=hit,3=>f.veryrare=hit,4=>f.legendary=hit,_=>f.crate_=hit}f.cursor+=1;state.phase=218}
        219=>{if host_value==0{f.jungle=false}state.phase=220}
        220=>{if w.remix&&f.height==0{f.corrupt=false;f.crimson=false}else if f.corrupt&&f.crimson{return Ok(rng(state,0,2,221))}state.phase=222}
        221=>{if host_value==0{f.crimson=false}else{f.corrupt=false}state.phase=222}
        222=>{if f.snow&&f.jungle{return Ok(rng(state,0,2,223))}state.phase=224}
        223=>{if host_value==0{f.snow=false}state.phase=224}
        224=>{let z=|m:u32|state.input.fish_zones&m!=0;f.desert=z(FZ_DESERT);if z(FZ_DUNGEON)&&b(FB_DOWNED_BOSS3){f.desert=false}
            if w.remix&&f.height==1&&(f.y as f64)>=state.input.fish_rock_layer{return Ok(rng(state,0,3,225))}f.remix_ocean=false;state.phase=226}
        225=>{f.remix_ocean=host_value==0;state.phase=226}
        226=>{if f.desert{return Ok(rng(state,0,2,227))}f.infected=false;state.phase=228}
        227=>{f.infected=host_value==0;state.phase=228}
        // SpawnFakeFishInWater: the clamped pond, the displayable drops (context random), then per column.
        228=>{let(min,max)=pond_width(f.x,f.y,mx)?;let min=min.max(f.x-10)+1;let max=max.min(f.x+10)-1;f.fake_min=min;f.fake_max=max;
            f.display=displayable_drops(f,&w)?;if f.display.is_empty(){state.phase=240;continue}
            f.freq_sum=0.0;for e in &f.display{f.freq_sum+=e.1}f.cursor=0;state.phase=229}
        229=>{let i=f.fake_min+f.cursor as i32;if i>f.fake_max{state.phase=240;continue}
            let mut j=f.y;let mut depth=0;while open_water(i,j)?.is_some()&&j<my-10{if depth>=10{break}depth+=1;j+=1}
            if depth<3{f.cursor+=1;continue}f.depth=depth;return Ok(rng(state,0,5,230))}
        230=>{if host_value==0{let mut k=present(state,FISH_SPARKLE,231);k.ints[1]=f.fake_min+f.cursor as i32;k.ints[2]=f.y;k.ints[3]=f.depth;return Ok(k)}state.phase=231}
        231=>return Ok(rng(state,0,10,232)),
        232=>{if host_value!=0{f.cursor+=1;state.phase=229;continue}return Ok(rng(state,4,13,233))}
        233=>{f.drops[0]=host_value;return Ok(rng(state,20,f.depth*16-3,234))}
        234=>{f.drops[1]=host_value;return Ok(float(state,235))}
        235=>{let mut left=f.freq_sum*host_float;let mut item=f.display[0].0;for &(t,q) in &f.display{item=t;left-=q;if left<=0.0{break}}
            let i=f.fake_min+f.cursor as i32;f.cursor+=1;
            let mut k=present(state,FISH_FAKE_FISH,229);k.ints[1]=i;k.ints[2]=f.y;k.ints[3]=f.fake_min;k.ints[4]=f.fake_max;k.ints[5]=f.x;k.ints[6]=item;
            k.floats[0]=(i*16+f.drops[0])as f32;k.floats[1]=(f.y*16+f.drops[1])as f32;return Ok(k)}
        // FishingCheck: the bite roll.
        240=>return Ok(rng(state,0,100,241)),
        241=>{if host_value>(f.level+75)/2{return done(state)}
            // FishingCheck_RollEnemySpawns.
            if f.in_lava||f.in_honey||!b(FB_BLOOD_MOON)||state.input.day_time!=0{state.phase=250;continue}
            let max=if state.input.fish_pole==4325{3}else{6};return Ok(rng(state,0,max,242))}
        242=>{if host_value!=0{state.phase=250;continue}if !b(FB_RED_SLIME_UNLOCKED){return Ok(rng(state,0,5,243))}state.phase=244}
        243=>{if host_value==0{f.enemy=682;state.phase=250;continue}state.phase=244}
        244=>{if b(FB_HARD_MODE){return Ok(rng(state,0,4,245))}return Ok(rng(state,0,2,247))}
        245=>{f.enemy=[620,621,586,587][host_value.clamp(0,3)as usize];return Ok(rng(state,0,10,246))}
        246=>{if host_value==0{f.enemy=618}state.phase=250}
        247=>{f.enemy=[586,587][host_value.clamp(0,1)as usize];state.phase=250}
        // FishingCheck_RollItemDrop.
        250=>{f.item=try_get_item_drop(f,&w)?;if f.item!=0{let mut k=present(state,FISH_ROLLED_PARTICLES,251);k.ints[1]=f.item;k.ints[2]=b(FB_SONAR)as i32;return Ok(k)}state.phase=251}
        // SetFishingCheckResults.
        251=>{if f.item>0{if b(FB_SONAR){let mut k=present(state,FISH_SONAR_ITEM,252);k.ints[1]=f.item;return Ok(k)}state.phase=252;continue}state.phase=254}
        252=>return Ok(rng(state,-240,-90,253)),
        253=>{let r=&mut state.record;r.ai[1]=host_value as f32-f.level as f32;r.local_ai[1]=f.item as f32;r.local_ai[2]=state.input.fishing_bait as f32;r.flags_0|=1<<12;state.phase=254}
        254=>{if f.enemy>0{if b(FB_SONAR){let mut k=present(state,FISH_SONAR_ENEMY,255);k.ints[1]=f.enemy;return Ok(k)}state.phase=255;continue}state.phase=257}
        255=>return Ok(rng(state,-240,-90,256)),
        256=>{let r=&mut state.record;r.ai[1]=host_value as f32-f.level as f32;r.local_ai[1]=-f.enemy as f32;r.local_ai[2]=state.input.fishing_bait as f32;r.flags_0|=1<<12;state.phase=257}
        257=>{if f.item<=0&&f.enemy<=0&&f.in_lava{let n=b(FB_BAIT_LAVA)as i32+b(FB_POLE_LAVA)as i32+b(FB_ACC_LAVA)as i32;
                if n>=3{state.record.local_ai[1]+=480.0}else if n>=2{state.record.local_ai[1]+=240.0}}
            if f.can_lava&&f.in_lava{state.phase=298;state.waiting=P27_FISH_ACHIEVEMENT;let mut k=p25_ai_command(P27_FISH_ACHIEVEMENT);k.ints[0]=owner;return Ok(k)}
            return done(state)}
        298=>return Ok(KillCommand::default()),
        _=>return Err(-4),
    }}
}

#[cfg(test)]
mod tests{
    use super::*;
    // A 25x15 water pond on a 64x64 native grid; every Main.rand draw answers its minimum (NextFloat 0.5), so all drop levels
    // and the crate roll hit and the first crate rule (the early-mode golden crate, 2336) is the catch.
    #[test]
    fn pond_census_and_crate_catch_walk_the_native_pipeline(){
        let _grid=crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p|p.into_inner());
        let mut tiles=std::ptr::null_mut();assert_eq!(crate::tile_grid::trs_tile_grid_allocate(64,64,std::mem::size_of::<crate::tile_grid::TileRecord>()as i32,&mut tiles),0);
        let zero=[0u8;512];assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(zero.as_ptr(),zero.as_ptr(),512),0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_platform_rules(zero.as_ptr(),512,18),0);assert_eq!(crate::tile_grid::trs_tile_grid_set_no_attach_rules(zero.as_ptr(),512),0);
        for x in 0..64usize{for y in 0..64usize{let wet=(20..=44).contains(&x)&&(30..=44).contains(&y);
            unsafe{*tiles.add(x*64+y)=crate::tile_grid::TileRecord{present:1,liquid:if wet{255}else{0},..crate::tile_grid::TileRecord::default()}}}}
        let(lava,honey,n,columns)=pond_state(32,30,64,64).unwrap();assert_eq!((lava,honey,n,columns.len()),(false,false,375,25));
        context_reseed(1);
        let mut state=ProjectileAiContextState{version:1,phase:200,input:ProjectileAiContextInput{my_player:0,max_tiles_x:64,max_tiles_y:64,world_surface:20.0,fish_rock_layer:40.0,
            fishing_level:50,fishing_bait:2002,..ProjectileAiContextInput::default()},
            record:ProjectileRecord{active:1,ai_style:61,projectile_type:360,owner:0,who_am_i:7,position_x:32.0*16.0,position_y:30.0*16.0,width:14,height:14,..ProjectileRecord::default()},..ProjectileAiContextState::default()};
        let(mut value,mut float)=(0,0.0f32);let mut kinds=Vec::new();
        for _ in 0..2000{let c=fishing_advance(&mut state,value,float).unwrap();if c.kind==0{break}kinds.push((c.kind,c.ints[0]));state.waiting=0;
            value=if c.kind==P25_AI_RNG_RANGE{c.ints[0]}else{0};float=0.5}
        let phase=state.phase;assert_eq!(phase,298);
        assert!(kinds.contains(&(P25_AI_PRESENTATION,FISH_ROLLED_PARTICLES)));
        let r=state.record;let(ai,la,fl)=(r.ai,r.local_ai,r.flags_0);assert_eq!((ai[1],la[1],la[2],fl&(1<<12)!=0),(-290.0,2336.0,2002.0,true));
        assert!(SESSIONS.lock().unwrap().get(&7).is_none());
    }
    #[test]
    fn rule_list_keeps_pristine_size_and_stoppers(){
        assert_eq!(RULES.len(),158);
        assert_eq!(RULES.iter().filter(|r|r.items.is_empty()).count(),6);
    }
    #[test]
    fn bobber_float_step_targets_the_water_line(){
        let _grid=crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p|p.into_inner());
        let mut tiles=std::ptr::null_mut();assert_eq!(crate::tile_grid::trs_tile_grid_allocate(64,64,std::mem::size_of::<crate::tile_grid::TileRecord>()as i32,&mut tiles),0);
        let zero=[0u8;512];assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(zero.as_ptr(),zero.as_ptr(),512),0);
        for x in 0..64usize{for y in 0..64usize{let wet=(20..=44).contains(&x)&&(30..=44).contains(&y);
            unsafe{*tiles.add(x*64+y)=crate::tile_grid::TileRecord{present:1,liquid:if wet{255}else{0},..crate::tile_grid::TileRecord::default()}}}}
        let mut players=[ProjectileAiPlayer::default();PLAYER_SLOTS];players[0]=ProjectileAiPlayer{active:1,position_x:500.0,position_y:400.0,width:20,height:42,..ProjectileAiPlayer::default()};
        let npcs=[ProjectileAiNpc::default();NPC_SLOTS];let peers=[ProjectileAiContextPeer::default();ACTIVE_SLOTS];
        let mut state=ProjectileAiContextState{version:1,input:ProjectileAiContextInput{my_player:0,max_tiles_x:64,max_tiles_y:64,bobber_valid:1,fishing_level:100,..ProjectileAiContextInput::default()},
            record:ProjectileRecord{active:1,ai_style:61,projectile_type:364,owner:0,position_x:500.0,position_y:473.949,width:14,height:14,velocity_y:0.1255,wet:1,..ProjectileRecord::default()},..ProjectileAiContextState::default()};
        let mut c=projectile_ai_context_advance(&mut state,None,&players,&npcs,&peers).unwrap();let mut n=0;
        while c.kind!=0&&n<50{n+=1;let v=if c.kind==1{c.ints[0]}else{0};c=projectile_ai_context_advance(&mut state,Some(ProjectileSchedulerHostResult{int_value:v,..Default::default()}),&players,&npcs,&peers).unwrap();}
        let r=state.record;let vy=r.velocity_y;assert!((vy-0.051).abs()<0.002,"vy={vy}");
    }
}
