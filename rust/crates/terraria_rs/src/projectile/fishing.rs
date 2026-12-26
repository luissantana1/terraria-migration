//! The fishing rules (`GameContentFishDropPopulator`), as a table. `trs_game/tests/one_table.rs` holds it equal to the ones vanilla's code makes.

#[derive(Clone,Copy,Debug,PartialEq)]
pub enum C{Hard,Early,InLava,InHoney,Junk,Crate,AnyEnemies,CanLava,Dungeon,Beach,Hallow,Mushroom,TrueDesert,TrueSnow,Remix,H1,H1And2,HAbove1,HAboveAnd1,HUnder2,HAbove2,H0,H3,UnderRock,
    Corruption,Crimson,Jungle,Snow,Desert,HallowDesert,Ocean,Water1000,BloodMoon,NoCombatBook,Quest(i32),QuestRemix(i32)}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum R{Any,Legendary,VeryRare,Rare,Uncommon,Common,Bomb,UncommonOrCommon}
impl R{
    pub fn frequency(self)->f32{match self{R::Any=>1.0,R::Legendary=>0.1,R::VeryRare=>0.25,R::Rare=>0.4,R::Uncommon=>0.8,R::Common=>1.0,R::Bomb=>0.6,R::UncommonOrCommon=>1.0}}
}
pub struct Rule{pub items:&'static[i32],pub num:i32,pub den:i32,pub conds:&'static[C],pub rarity:R}

macro_rules! rule{($r:ident,$n:expr,$d:expr,[$($i:expr),*],[$($c:expr),*])=>{Rule{items:&[$($i),*],num:$n,den:$d,conds:&[$($c),*],rarity:R::$r}}}
macro_rules! quest{($r:ident,$d:expr,$i:expr,[$($c:expr),*])=>{Rule{items:&[$i],num:1,den:$d,conds:&[$($c,)* C::Quest($i)],rarity:R::$r}}}
// GameContentFishDropPopulator.Populate, in order (AddWithHardmode expands to its early and hardmode rules).
pub static RULES:&[Rule]=&[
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
