//! `GameContent/UI/EmoteID.cs` (314 lines; plan 70, 8g7c): the emote ids as named constants, the count and the name
//! table (`EmoteID.Search`: the field names, in the source's order). Generated from pristine `EmoteID.cs` (152 `const int`
//! fields, read only); the lookups below are hand-written. No snapshot, input, CALL, command-kind or ABI change.
//!
//! The probes in `trs_present::emote_pick` write the same ids as literals. This table is the named form; the tests check
//! that the two agree on the ids the probes use.

/// `EmoteID.Count` (`static readonly`, 151: ids 0 to 150). `ITEM_DISPLAY` (-1) is outside it, as in vanilla.
pub const COUNT: i32 = 151;

/// `EmoteID.ItemDisplay`.
pub const ITEM_DISPLAY: i32 = -1;
/// `EmoteID.RPSWinScissors`.
pub const RPS_WIN_SCISSORS: i32 = 33;
/// `EmoteID.RPSWinRock`.
pub const RPS_WIN_ROCK: i32 = 34;
/// `EmoteID.RPSWinPaper`.
pub const RPS_WIN_PAPER: i32 = 35;
/// `EmoteID.RPSScissors`.
pub const RPS_SCISSORS: i32 = 36;
/// `EmoteID.RPSRock`.
pub const RPS_ROCK: i32 = 37;
/// `EmoteID.RPSPaper`.
pub const RPS_PAPER: i32 = 38;
/// `EmoteID.WeatherRain`.
pub const WEATHER_RAIN: i32 = 4;
/// `EmoteID.WeatherLightning`.
pub const WEATHER_LIGHTNING: i32 = 5;
/// `EmoteID.WeatherRainbow`.
pub const WEATHER_RAINBOW: i32 = 6;
/// `EmoteID.WeatherSunny`.
pub const WEATHER_SUNNY: i32 = 95;
/// `EmoteID.WeatherCloudy`.
pub const WEATHER_CLOUDY: i32 = 96;
/// `EmoteID.WeatherStorming`.
pub const WEATHER_STORMING: i32 = 97;
/// `EmoteID.WeatherSnowstorm`.
pub const WEATHER_SNOWSTORM: i32 = 98;
/// `EmoteID.EventBloodmoon`.
pub const EVENT_BLOODMOON: i32 = 18;
/// `EmoteID.EventEclipse`.
pub const EVENT_ECLIPSE: i32 = 19;
/// `EmoteID.EventPumpkin`.
pub const EVENT_PUMPKIN: i32 = 20;
/// `EmoteID.EventSnow`.
pub const EVENT_SNOW: i32 = 21;
/// `EmoteID.EventMeteor`.
pub const EVENT_METEOR: i32 = 99;
/// `EmoteID.ItemRing`.
pub const ITEM_RING: i32 = 7;
/// `EmoteID.ItemLifePotion`.
pub const ITEM_LIFE_POTION: i32 = 73;
/// `EmoteID.ItemManaPotion`.
pub const ITEM_MANA_POTION: i32 = 74;
/// `EmoteID.ItemSoup`.
pub const ITEM_SOUP: i32 = 75;
/// `EmoteID.ItemCookedFish`.
pub const ITEM_COOKED_FISH: i32 = 76;
/// `EmoteID.ItemAle`.
pub const ITEM_ALE: i32 = 77;
/// `EmoteID.ItemSword`.
pub const ITEM_SWORD: i32 = 78;
/// `EmoteID.ItemFishingRod`.
pub const ITEM_FISHING_ROD: i32 = 79;
/// `EmoteID.ItemBugNet`.
pub const ITEM_BUG_NET: i32 = 80;
/// `EmoteID.ItemDynamite`.
pub const ITEM_DYNAMITE: i32 = 81;
/// `EmoteID.ItemMinishark`.
pub const ITEM_MINISHARK: i32 = 82;
/// `EmoteID.ItemCog`.
pub const ITEM_COG: i32 = 83;
/// `EmoteID.ItemTombstone`.
pub const ITEM_TOMBSTONE: i32 = 84;
/// `EmoteID.ItemGoldpile`.
pub const ITEM_GOLDPILE: i32 = 85;
/// `EmoteID.ItemDiamondRing`.
pub const ITEM_DIAMOND_RING: i32 = 86;
/// `EmoteID.ItemPickaxe`.
pub const ITEM_PICKAXE: i32 = 90;
/// `EmoteID.DebuffPoison`.
pub const DEBUFF_POISON: i32 = 8;
/// `EmoteID.DebuffBurn`.
pub const DEBUFF_BURN: i32 = 9;
/// `EmoteID.DebuffSilence`.
pub const DEBUFF_SILENCE: i32 = 10;
/// `EmoteID.DebuffCurse`.
pub const DEBUFF_CURSE: i32 = 11;
/// `EmoteID.CritterBee`.
pub const CRITTER_BEE: i32 = 12;
/// `EmoteID.CritterSlime`.
pub const CRITTER_SLIME: i32 = 13;
/// `EmoteID.CritterZombie`.
pub const CRITTER_ZOMBIE: i32 = 61;
/// `EmoteID.CritterBunny`.
pub const CRITTER_BUNNY: i32 = 62;
/// `EmoteID.CritterButterfly`.
pub const CRITTER_BUTTERFLY: i32 = 63;
/// `EmoteID.CritterGoblin`.
pub const CRITTER_GOBLIN: i32 = 64;
/// `EmoteID.CritterPirate`.
pub const CRITTER_PIRATE: i32 = 65;
/// `EmoteID.CritterSnowman`.
pub const CRITTER_SNOWMAN: i32 = 66;
/// `EmoteID.CritterSpider`.
pub const CRITTER_SPIDER: i32 = 67;
/// `EmoteID.CritterBird`.
pub const CRITTER_BIRD: i32 = 68;
/// `EmoteID.CritterMouse`.
pub const CRITTER_MOUSE: i32 = 69;
/// `EmoteID.CritterGoldfish`.
pub const CRITTER_GOLDFISH: i32 = 70;
/// `EmoteID.CritterMartian`.
pub const CRITTER_MARTIAN: i32 = 71;
/// `EmoteID.CritterSkeleton`.
pub const CRITTER_SKELETON: i32 = 72;
/// `EmoteID.BossEoC`.
pub const BOSS_EO_C: i32 = 39;
/// `EmoteID.BossEoW`.
pub const BOSS_EO_W: i32 = 40;
/// `EmoteID.BossBoC`.
pub const BOSS_BO_C: i32 = 41;
/// `EmoteID.BossKingSlime`.
pub const BOSS_KING_SLIME: i32 = 51;
/// `EmoteID.BossQueenBee`.
pub const BOSS_QUEEN_BEE: i32 = 42;
/// `EmoteID.BossSkeletron`.
pub const BOSS_SKELETRON: i32 = 43;
/// `EmoteID.BossWoF`.
pub const BOSS_WO_F: i32 = 44;
/// `EmoteID.BossDestroyer`.
pub const BOSS_DESTROYER: i32 = 45;
/// `EmoteID.BossSkeletronPrime`.
pub const BOSS_SKELETRON_PRIME: i32 = 46;
/// `EmoteID.BossTwins`.
pub const BOSS_TWINS: i32 = 47;
/// `EmoteID.BossPlantera`.
pub const BOSS_PLANTERA: i32 = 48;
/// `EmoteID.BossGolem`.
pub const BOSS_GOLEM: i32 = 49;
/// `EmoteID.BossFishron`.
pub const BOSS_FISHRON: i32 = 50;
/// `EmoteID.BossCultist`.
pub const BOSS_CULTIST: i32 = 52;
/// `EmoteID.BossMoonmoon`.
pub const BOSS_MOONMOON: i32 = 53;
/// `EmoteID.BossMourningWood`.
pub const BOSS_MOURNING_WOOD: i32 = 54;
/// `EmoteID.BossPumpking`.
pub const BOSS_PUMPKING: i32 = 55;
/// `EmoteID.BossEverscream`.
pub const BOSS_EVERSCREAM: i32 = 56;
/// `EmoteID.BossIceQueen`.
pub const BOSS_ICE_QUEEN: i32 = 57;
/// `EmoteID.BossSantank`.
pub const BOSS_SANTANK: i32 = 58;
/// `EmoteID.BossPirateship`.
pub const BOSS_PIRATESHIP: i32 = 59;
/// `EmoteID.BossMartianship`.
pub const BOSS_MARTIANSHIP: i32 = 60;
/// `EmoteID.BossEmpressOfLight`.
pub const BOSS_EMPRESS_OF_LIGHT: i32 = 143;
/// `EmoteID.BossQueenSlime`.
pub const BOSS_QUEEN_SLIME: i32 = 144;
/// `EmoteID.EmotionLove`.
pub const EMOTION_LOVE: i32 = 0;
/// `EmoteID.EmotionAnger`.
pub const EMOTION_ANGER: i32 = 1;
/// `EmoteID.EmotionCry`.
pub const EMOTION_CRY: i32 = 2;
/// `EmoteID.EmotionAlert`.
pub const EMOTION_ALERT: i32 = 3;
/// `EmoteID.EmoteLaugh`.
pub const EMOTE_LAUGH: i32 = 15;
/// `EmoteID.EmoteFear`.
pub const EMOTE_FEAR: i32 = 16;
/// `EmoteID.EmoteNote`.
pub const EMOTE_NOTE: i32 = 17;
/// `EmoteID.EmoteConfused`.
pub const EMOTE_CONFUSED: i32 = 87;
/// `EmoteID.EmoteKiss`.
pub const EMOTE_KISS: i32 = 88;
/// `EmoteID.EmoteSleep`.
pub const EMOTE_SLEEP: i32 = 89;
/// `EmoteID.EmoteRun`.
pub const EMOTE_RUN: i32 = 91;
/// `EmoteID.EmoteKick`.
pub const EMOTE_KICK: i32 = 92;
/// `EmoteID.EmoteFight`.
pub const EMOTE_FIGHT: i32 = 93;
/// `EmoteID.EmoteEating`.
pub const EMOTE_EATING: i32 = 94;
/// `EmoteID.EmoteSadness`.
pub const EMOTE_SADNESS: i32 = 134;
/// `EmoteID.EmoteAnger`.
pub const EMOTE_ANGER: i32 = 135;
/// `EmoteID.EmoteHappiness`.
pub const EMOTE_HAPPINESS: i32 = 136;
/// `EmoteID.EmoteWink`.
pub const EMOTE_WINK: i32 = 137;
/// `EmoteID.EmoteScowl`.
pub const EMOTE_SCOWL: i32 = 138;
/// `EmoteID.EmoteSilly`.
pub const EMOTE_SILLY: i32 = 139;
/// `EmoteID.MiscTree`.
pub const MISC_TREE: i32 = 14;
/// `EmoteID.MiscFire`.
pub const MISC_FIRE: i32 = 100;
/// `EmoteID.BiomeSky`.
pub const BIOME_SKY: i32 = 22;
/// `EmoteID.BiomeOtherworld`.
pub const BIOME_OTHERWORLD: i32 = 23;
/// `EmoteID.BiomeJungle`.
pub const BIOME_JUNGLE: i32 = 24;
/// `EmoteID.BiomeCrimson`.
pub const BIOME_CRIMSON: i32 = 25;
/// `EmoteID.BiomeCorruption`.
pub const BIOME_CORRUPTION: i32 = 26;
/// `EmoteID.BiomeHallow`.
pub const BIOME_HALLOW: i32 = 27;
/// `EmoteID.BiomeDesert`.
pub const BIOME_DESERT: i32 = 28;
/// `EmoteID.BiomeBeach`.
pub const BIOME_BEACH: i32 = 29;
/// `EmoteID.BiomeRocklayer`.
pub const BIOME_ROCKLAYER: i32 = 30;
/// `EmoteID.BiomeLavalayer`.
pub const BIOME_LAVALAYER: i32 = 31;
/// `EmoteID.BiomeSnow`.
pub const BIOME_SNOW: i32 = 32;
/// `EmoteID.TownMerchant`.
pub const TOWN_MERCHANT: i32 = 101;
/// `EmoteID.TownNurse`.
pub const TOWN_NURSE: i32 = 102;
/// `EmoteID.TownArmsDealer`.
pub const TOWN_ARMS_DEALER: i32 = 103;
/// `EmoteID.TownDryad`.
pub const TOWN_DRYAD: i32 = 104;
/// `EmoteID.TownGuide`.
pub const TOWN_GUIDE: i32 = 105;
/// `EmoteID.TownOldman`.
pub const TOWN_OLDMAN: i32 = 106;
/// `EmoteID.TownDemolitionist`.
pub const TOWN_DEMOLITIONIST: i32 = 107;
/// `EmoteID.TownClothier`.
pub const TOWN_CLOTHIER: i32 = 108;
/// `EmoteID.TownGoblinTinkerer`.
pub const TOWN_GOBLIN_TINKERER: i32 = 109;
/// `EmoteID.TownWizard`.
pub const TOWN_WIZARD: i32 = 110;
/// `EmoteID.TownMechanic`.
pub const TOWN_MECHANIC: i32 = 111;
/// `EmoteID.TownSanta`.
pub const TOWN_SANTA: i32 = 112;
/// `EmoteID.TownTruffle`.
pub const TOWN_TRUFFLE: i32 = 113;
/// `EmoteID.TownSteampunker`.
pub const TOWN_STEAMPUNKER: i32 = 114;
/// `EmoteID.TownDyeTrader`.
pub const TOWN_DYE_TRADER: i32 = 115;
/// `EmoteID.TownPartyGirl`.
pub const TOWN_PARTY_GIRL: i32 = 116;
/// `EmoteID.TownCyborg`.
pub const TOWN_CYBORG: i32 = 117;
/// `EmoteID.TownPainter`.
pub const TOWN_PAINTER: i32 = 118;
/// `EmoteID.TownWitchDoctor`.
pub const TOWN_WITCH_DOCTOR: i32 = 119;
/// `EmoteID.TownPirate`.
pub const TOWN_PIRATE: i32 = 120;
/// `EmoteID.TownStylist`.
pub const TOWN_STYLIST: i32 = 121;
/// `EmoteID.TownTravellingMerchant`.
pub const TOWN_TRAVELLING_MERCHANT: i32 = 122;
/// `EmoteID.TownAngler`.
pub const TOWN_ANGLER: i32 = 123;
/// `EmoteID.TownSkeletonMerchant`.
pub const TOWN_SKELETON_MERCHANT: i32 = 124;
/// `EmoteID.TownTaxCollector`.
pub const TOWN_TAX_COLLECTOR: i32 = 125;
/// `EmoteID.TownGolfer`.
pub const TOWN_GOLFER: i32 = 140;
/// `EmoteID.TownBestiaryGirl`.
pub const TOWN_BESTIARY_GIRL: i32 = 141;
/// `EmoteID.TownBestiaryGirlFox`.
pub const TOWN_BESTIARY_GIRL_FOX: i32 = 142;
/// `EmoteID.TownPrincess`.
pub const TOWN_PRINCESS: i32 = 145;
/// `EmoteID.PartyPresent`.
pub const PARTY_PRESENT: i32 = 126;
/// `EmoteID.PartyBalloons`.
pub const PARTY_BALLOONS: i32 = 127;
/// `EmoteID.PartyCake`.
pub const PARTY_CAKE: i32 = 128;
/// `EmoteID.PartyHats`.
pub const PARTY_HATS: i32 = 129;
/// `EmoteID.TownBartender`.
pub const TOWN_BARTENDER: i32 = 130;
/// `EmoteID.ItemBeer`.
pub const ITEM_BEER: i32 = 131;
/// `EmoteID.ItemDefenderMedal`.
pub const ITEM_DEFENDER_MEDAL: i32 = 132;
/// `EmoteID.EventOldOnesArmy`.
pub const EVENT_OLD_ONES_ARMY: i32 = 133;
/// `EmoteID.Peckish`.
pub const PECKISH: i32 = 146;
/// `EmoteID.Hungry`.
pub const HUNGRY: i32 = 147;
/// `EmoteID.Starving`.
pub const STARVING: i32 = 148;
/// `EmoteID.LucyTheAxe`.
pub const LUCY_THE_AXE: i32 = 149;
/// `EmoteID.BossDeerclops`.
pub const BOSS_DEERCLOPS: i32 = 150;

/// Every `const int` of `EmoteID`, in the source's order (the names `EmoteID.Search` holds, with their values).
pub const ALL: [(&str, i32); 152] = [
    ("ItemDisplay", -1),
    ("RPSWinScissors", 33),
    ("RPSWinRock", 34),
    ("RPSWinPaper", 35),
    ("RPSScissors", 36),
    ("RPSRock", 37),
    ("RPSPaper", 38),
    ("WeatherRain", 4),
    ("WeatherLightning", 5),
    ("WeatherRainbow", 6),
    ("WeatherSunny", 95),
    ("WeatherCloudy", 96),
    ("WeatherStorming", 97),
    ("WeatherSnowstorm", 98),
    ("EventBloodmoon", 18),
    ("EventEclipse", 19),
    ("EventPumpkin", 20),
    ("EventSnow", 21),
    ("EventMeteor", 99),
    ("ItemRing", 7),
    ("ItemLifePotion", 73),
    ("ItemManaPotion", 74),
    ("ItemSoup", 75),
    ("ItemCookedFish", 76),
    ("ItemAle", 77),
    ("ItemSword", 78),
    ("ItemFishingRod", 79),
    ("ItemBugNet", 80),
    ("ItemDynamite", 81),
    ("ItemMinishark", 82),
    ("ItemCog", 83),
    ("ItemTombstone", 84),
    ("ItemGoldpile", 85),
    ("ItemDiamondRing", 86),
    ("ItemPickaxe", 90),
    ("DebuffPoison", 8),
    ("DebuffBurn", 9),
    ("DebuffSilence", 10),
    ("DebuffCurse", 11),
    ("CritterBee", 12),
    ("CritterSlime", 13),
    ("CritterZombie", 61),
    ("CritterBunny", 62),
    ("CritterButterfly", 63),
    ("CritterGoblin", 64),
    ("CritterPirate", 65),
    ("CritterSnowman", 66),
    ("CritterSpider", 67),
    ("CritterBird", 68),
    ("CritterMouse", 69),
    ("CritterGoldfish", 70),
    ("CritterMartian", 71),
    ("CritterSkeleton", 72),
    ("BossEoC", 39),
    ("BossEoW", 40),
    ("BossBoC", 41),
    ("BossKingSlime", 51),
    ("BossQueenBee", 42),
    ("BossSkeletron", 43),
    ("BossWoF", 44),
    ("BossDestroyer", 45),
    ("BossSkeletronPrime", 46),
    ("BossTwins", 47),
    ("BossPlantera", 48),
    ("BossGolem", 49),
    ("BossFishron", 50),
    ("BossCultist", 52),
    ("BossMoonmoon", 53),
    ("BossMourningWood", 54),
    ("BossPumpking", 55),
    ("BossEverscream", 56),
    ("BossIceQueen", 57),
    ("BossSantank", 58),
    ("BossPirateship", 59),
    ("BossMartianship", 60),
    ("BossEmpressOfLight", 143),
    ("BossQueenSlime", 144),
    ("EmotionLove", 0),
    ("EmotionAnger", 1),
    ("EmotionCry", 2),
    ("EmotionAlert", 3),
    ("EmoteLaugh", 15),
    ("EmoteFear", 16),
    ("EmoteNote", 17),
    ("EmoteConfused", 87),
    ("EmoteKiss", 88),
    ("EmoteSleep", 89),
    ("EmoteRun", 91),
    ("EmoteKick", 92),
    ("EmoteFight", 93),
    ("EmoteEating", 94),
    ("EmoteSadness", 134),
    ("EmoteAnger", 135),
    ("EmoteHappiness", 136),
    ("EmoteWink", 137),
    ("EmoteScowl", 138),
    ("EmoteSilly", 139),
    ("MiscTree", 14),
    ("MiscFire", 100),
    ("BiomeSky", 22),
    ("BiomeOtherworld", 23),
    ("BiomeJungle", 24),
    ("BiomeCrimson", 25),
    ("BiomeCorruption", 26),
    ("BiomeHallow", 27),
    ("BiomeDesert", 28),
    ("BiomeBeach", 29),
    ("BiomeRocklayer", 30),
    ("BiomeLavalayer", 31),
    ("BiomeSnow", 32),
    ("TownMerchant", 101),
    ("TownNurse", 102),
    ("TownArmsDealer", 103),
    ("TownDryad", 104),
    ("TownGuide", 105),
    ("TownOldman", 106),
    ("TownDemolitionist", 107),
    ("TownClothier", 108),
    ("TownGoblinTinkerer", 109),
    ("TownWizard", 110),
    ("TownMechanic", 111),
    ("TownSanta", 112),
    ("TownTruffle", 113),
    ("TownSteampunker", 114),
    ("TownDyeTrader", 115),
    ("TownPartyGirl", 116),
    ("TownCyborg", 117),
    ("TownPainter", 118),
    ("TownWitchDoctor", 119),
    ("TownPirate", 120),
    ("TownStylist", 121),
    ("TownTravellingMerchant", 122),
    ("TownAngler", 123),
    ("TownSkeletonMerchant", 124),
    ("TownTaxCollector", 125),
    ("TownGolfer", 140),
    ("TownBestiaryGirl", 141),
    ("TownBestiaryGirlFox", 142),
    ("TownPrincess", 145),
    ("PartyPresent", 126),
    ("PartyBalloons", 127),
    ("PartyCake", 128),
    ("PartyHats", 129),
    ("TownBartender", 130),
    ("ItemBeer", 131),
    ("ItemDefenderMedal", 132),
    ("EventOldOnesArmy", 133),
    ("Peckish", 146),
    ("Hungry", 147),
    ("Starving", 148),
    ("LucyTheAxe", 149),
    ("BossDeerclops", 150),
];

/// The field name of an id (`EmoteID.Search.GetName`-style lookup), `None` for an id that is not in `ALL`.
pub fn name_of(id: i32) -> Option<&'static str> {
    ALL.iter().find(|r| r.1 == id).map(|r| r.0)
}

/// The id of a field name (`EmoteID.Search` lookup), `None` for an unknown name.
pub fn id_of(name: &str) -> Option<i32> {
    ALL.iter().find(|r| r.0 == name).map(|r| r.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `terraria_rs` keeps its own copy of the count (`EMOTE_COUNT`, the emote command's id range); `trs_ui` depends on `terraria_rs`
    /// already, so this crate cross-checks the two (user decision of 2026-12-16, no new dependency).
    #[test]
    fn the_count_equals_the_sims_emote_count() {
        assert_eq!(COUNT, terraria_rs::player::emote_cmd::EMOTE_COUNT);
        let last = COUNT - 1;
        assert!(name_of(last).is_some() && name_of(COUNT).is_none());
        assert!(matches!(terraria_rs::player::emote_cmd::required_unlock(last), Ok(_)));
        assert!(terraria_rs::player::emote_cmd::required_unlock(COUNT).is_err());
    }

    #[test]
    fn count_and_values_match_the_source() {
        assert_eq!(COUNT, 151);
        assert_eq!(ALL.len(), 152, "every const int of EmoteID, ItemDisplay included");
        let mut ids: Vec<i32> = ALL.iter().map(|r| r.1).filter(|&v| v >= 0).collect();
        ids.sort_unstable();
        assert_eq!(ids, (0..COUNT).collect::<Vec<_>>(), "ids 0 to 150, each once");
        assert_eq!(ITEM_DISPLAY, -1);
    }

    #[test]
    fn named_constants_are_the_table_values() {
        assert_eq!(WEATHER_RAIN, 4);
        assert_eq!(RPS_WIN_SCISSORS, 33);
        assert_eq!(RPS_PAPER, 38);
        assert_eq!(EVENT_METEOR, 99);
        assert_eq!(BOSS_DEERCLOPS, 150);
        assert_eq!(ITEM_MINISHARK, 82);
    }

    #[test]
    fn names_round_trip() {
        assert_eq!(id_of("WeatherRain"), Some(WEATHER_RAIN));
        assert_eq!(name_of(RPS_ROCK), Some("RPSRock"));
        assert_eq!(name_of(COUNT), None, "151 is outside the registry");
        assert_eq!(id_of("NoSuchEmote"), None);
    }

    #[test]
    fn probe_literals_are_named_ids() {
        // The ids the probes in trs_present::emote_pick write as literals, checked against their names in the source.
        assert_eq!(name_of(16), Some("EmoteFear"), "ProbeCombat's first entry");
        assert_eq!(name_of(1), Some("EmotionAnger"));
        assert_eq!(name_of(84), Some("ItemTombstone"), "ProbeCombat and ProbeItems");
        assert_eq!(name_of(91), Some("EmoteRun"));
        assert_eq!(name_of(93), Some("EmoteFight"));
        assert_eq!(name_of(111), Some("TownMechanic"), "ProbeExceptions 54 and 107");
        assert_eq!(name_of(121), Some("TownStylist"), "ProbeExceptions 20");
        assert_eq!(name_of(104), Some("TownDryad"), "ProbeExceptions 353");
        assert_eq!(name_of(108), Some("TownClothier"), "ProbeExceptions 124");
    }
}
