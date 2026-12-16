//! The NPC portrait table (plan 70, 8e3 close-out item 3, decision 107): `NPCID.Sets.NPCPortraits` (pristine `Terraria/ID/NPCID.cs`
//! 216-...) as DATA. Each NPC type maps to an ordered list of `(condition, texture)` entries and a default texture. The first
//! entry whose condition holds wins, as `NPCPortraitSelector.GetFirstValidatedEntry`; with no entry holding, the default does.
//! `BasicNPCPortrait` draws the whole texture (`Frame(1, 1, 0, 0, 0, 0)`), so a record is the texture's asset path only.
//!
//! The conditions are vanilla's, evaluated by the caller into a `PortraitCtx` (managed values, decision 107):
//! - `ShimmeredPortraitCondition()`: `Main.npc[talkNPC].IsShimmerVariant` (`PortraitCtx::shimmer`).
//! - `VariantPortraitCondition(n)`: `Main.npc[talkNPC].townNpcVariationIndex == n` (`PortraitCtx::variant`; `None` when talkNPC
//!   is not a valid NPC index, as `NPCVariantChecker.Fits` returns false then).
//! - `NPC.ShouldBestiaryGirlBeLycantrope()` (`PortraitCtx::lycantrope`), used only by the Zoologist (633).
//!
//! The body draw and the frame counter are not here (`npc_chat_portrait.rs`).

/// `Images/TownNPCs/Portraits/` (the prefix of every texture of the table).
pub const PORTRAIT_DIR: &str = "Images/TownNPCs/Portraits/";

/// The values of the vanilla conditions, read by the caller from the managed side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortraitCtx {
    /// `ShimmeredPortraitCondition()`.
    pub shimmer: bool,
    /// The talk NPC's `townNpcVariationIndex`, or `None` when talkNPC is not a valid NPC index.
    pub variant: Option<i32>,
    /// `NPC.ShouldBestiaryGirlBeLycantrope()`.
    pub lycantrope: bool,
}

/// One vanilla condition (`NPCPortraitSelector.SelectionCondition`) as a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortraitCond {
    /// `ShimmeredPortraitCondition`.
    Shimmer,
    /// `VariantPortraitCondition(n)`.
    Variant(i32),
    /// The Zoologist's combined checks: `shimmer == ..` and `lycantrope == ..` (the four cases are `With` entries of 633).
    Flags { shimmer: bool, lycantrope: bool },
}

impl PortraitCond {
    /// Whether the condition holds for the given values.
    pub fn holds(self, ctx: &PortraitCtx) -> bool {
        match self {
            PortraitCond::Shimmer => ctx.shimmer,
            PortraitCond::Variant(n) => ctx.variant == Some(n),
            PortraitCond::Flags { shimmer, lycantrope } => ctx.shimmer == shimmer && ctx.lycantrope == lycantrope,
        }
    }
}

/// One NPC type's `PrioritizedPortrait()` chain: the ordered `With` entries, then the `Default`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortraitRule {
    pub npc_type: i32,
    pub entries: &'static [(PortraitCond, &'static str)],
    pub default: &'static str,
}

/// A town NPC with a shimmer variant: `With(Shimmered, Portrait_X_shimmer).Default(Portrait_X)`.
macro_rules! shimmer_rule {
    ($id:expr, $name:literal) => {
        PortraitRule {
            npc_type: $id,
            entries: &[(PortraitCond::Shimmer, concat!("Images/TownNPCs/Portraits/Portrait_", $name, "_shimmer"))],
            default: concat!("Images/TownNPCs/Portraits/Portrait_", $name),
        }
    };
}

/// A type with only a default: `Default(BasicPortrait(Portrait_X))`.
macro_rules! plain_rule {
    ($id:expr, $name:literal) => {
        PortraitRule { npc_type: $id, entries: &[], default: concat!("Images/TownNPCs/Portraits/Portrait_", $name) }
    };
}

/// The table, in the order of `NPCID.cs`. Every type appears once.
pub static PORTRAIT_RULES: &[PortraitRule] = &[
    shimmer_rule!(369, "Angler"),
    shimmer_rule!(19, "ArmsDealer"),
    shimmer_rule!(54, "Clothier"),
    shimmer_rule!(209, "Cyborg"),
    shimmer_rule!(38, "Demolitionist"),
    shimmer_rule!(20, "Dryad"),
    shimmer_rule!(207, "DyeTrader"),
    shimmer_rule!(107, "GoblinTinkerer"),
    shimmer_rule!(588, "Golfer"),
    shimmer_rule!(22, "Guide"),
    shimmer_rule!(124, "Mechanic"),
    shimmer_rule!(17, "Merchant"),
    shimmer_rule!(18, "Nurse"),
    shimmer_rule!(37, "OldMan"),
    shimmer_rule!(227, "Painter"),
    shimmer_rule!(208, "PartyGirl"),
    shimmer_rule!(229, "Pirate"),
    shimmer_rule!(663, "Princess"),
    shimmer_rule!(142, "Santa"),
    shimmer_rule!(453, "SkeletonMerchant"),
    shimmer_rule!(178, "Steampunker"),
    shimmer_rule!(353, "Stylist"),
    shimmer_rule!(550, "Tavernkeep"),
    shimmer_rule!(441, "TaxCollector"),
    shimmer_rule!(368, "TravellingMerchant"),
    shimmer_rule!(160, "Truffle"),
    shimmer_rule!(228, "WitchDoctor"),
    shimmer_rule!(108, "Wizard"),
    PortraitRule {
        npc_type: 633,
        entries: &[
            (PortraitCond::Flags { shimmer: true, lycantrope: false }, "Images/TownNPCs/Portraits/Portrait_Zoologista_shimmer"),
            (PortraitCond::Flags { shimmer: true, lycantrope: true }, "Images/TownNPCs/Portraits/Portrait_Zoologistb_shimmer"),
            (PortraitCond::Flags { shimmer: false, lycantrope: true }, "Images/TownNPCs/Portraits/Portrait_Zoologistb"),
        ],
        default: "Images/TownNPCs/Portraits/Portrait_Zoologista",
    },
    plain_rule!(680, "SlimeClumsy"),
    plain_rule!(678, "SlimeCool"),
    plain_rule!(681, "SlimeDiva"),
    plain_rule!(679, "SlimeElder"),
    plain_rule!(683, "SlimeMystic"),
    plain_rule!(670, "SlimeNerdy"),
    plain_rule!(684, "SlimeSquire"),
    plain_rule!(682, "SlimeSurly"),
    PortraitRule {
        npc_type: 638,
        entries: &[
            (PortraitCond::Variant(0), "Images/TownNPCs/Portraits/Portrait_Dog_Labrador"),
            (PortraitCond::Variant(1), "Images/TownNPCs/Portraits/Portrait_Dog_PitBull"),
            (PortraitCond::Variant(2), "Images/TownNPCs/Portraits/Portrait_Dog_Beagle"),
            (PortraitCond::Variant(3), "Images/TownNPCs/Portraits/Portrait_Dog_Corgi"),
            (PortraitCond::Variant(4), "Images/TownNPCs/Portraits/Portrait_Dog_Dalmatian"),
            (PortraitCond::Variant(5), "Images/TownNPCs/Portraits/Portrait_Dog_Husky"),
        ],
        default: "Images/TownNPCs/Portraits/Portrait_Dog_Labrador",
    },
    PortraitRule {
        npc_type: 637,
        entries: &[
            (PortraitCond::Variant(0), "Images/TownNPCs/Portraits/Portrait_Cat_Siamese"),
            (PortraitCond::Variant(1), "Images/TownNPCs/Portraits/Portrait_Cat_Black"),
            (PortraitCond::Variant(2), "Images/TownNPCs/Portraits/Portrait_Cat_Orangetabby"),
            (PortraitCond::Variant(3), "Images/TownNPCs/Portraits/Portrait_Cat_RussianBlue"),
            (PortraitCond::Variant(4), "Images/TownNPCs/Portraits/Portrait_Cat_Silver"),
            (PortraitCond::Variant(5), "Images/TownNPCs/Portraits/Portrait_Cat_White"),
        ],
        default: "Images/TownNPCs/Portraits/Portrait_Cat_Black",
    },
    PortraitRule {
        npc_type: 656,
        entries: &[
            (PortraitCond::Variant(0), "Images/TownNPCs/Portraits/Portrait_Bunny_White"),
            (PortraitCond::Variant(1), "Images/TownNPCs/Portraits/Portrait_Bunny_Angora"),
            (PortraitCond::Variant(2), "Images/TownNPCs/Portraits/Portrait_Bunny_Dutch"),
            (PortraitCond::Variant(3), "Images/TownNPCs/Portraits/Portrait_Bunny_Flemish"),
            (PortraitCond::Variant(4), "Images/TownNPCs/Portraits/Portrait_Bunny_Lop"),
            (PortraitCond::Variant(5), "Images/TownNPCs/Portraits/Portrait_Bunny_Silver"),
        ],
        default: "Images/TownNPCs/Portraits/Portrait_Bunny_Angora",
    },
];

/// `NPCPortraits.TryGetValue(type)` then `GetDrawData`'s selection: the texture asset path of the first entry whose condition
/// holds, else the default. `None` when the type has no portrait (vanilla: no provider, nothing drawn).
pub fn portrait_texture(npc_type: i32, ctx: &PortraitCtx) -> Option<&'static str> {
    let rule = PORTRAIT_RULES.iter().find(|r| r.npc_type == npc_type)?;
    for (cond, tex) in rule.entries {
        if cond.holds(ctx) {
            return Some(tex);
        }
    }
    Some(rule.default)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(shimmer: bool, variant: Option<i32>, lycantrope: bool) -> PortraitCtx {
        PortraitCtx { shimmer, variant, lycantrope }
    }

    #[test]
    fn a_town_npc_uses_its_shimmer_texture_only_when_shimmered() {
        assert_eq!(portrait_texture(18, &ctx(false, None, false)), Some("Images/TownNPCs/Portraits/Portrait_Nurse"));
        assert_eq!(portrait_texture(18, &ctx(true, None, false)), Some("Images/TownNPCs/Portraits/Portrait_Nurse_shimmer"));
        assert_eq!(portrait_texture(369, &ctx(true, None, true)), Some("Images/TownNPCs/Portraits/Portrait_Angler_shimmer"));
    }

    #[test]
    fn the_zoologist_picks_by_shimmer_and_lycantrope_with_a_default() {
        let z = |s, l| portrait_texture(633, &ctx(s, None, l));
        assert_eq!(z(false, false), Some("Images/TownNPCs/Portraits/Portrait_Zoologista"), "the default");
        assert_eq!(z(true, false), Some("Images/TownNPCs/Portraits/Portrait_Zoologista_shimmer"));
        assert_eq!(z(true, true), Some("Images/TownNPCs/Portraits/Portrait_Zoologistb_shimmer"));
        assert_eq!(z(false, true), Some("Images/TownNPCs/Portraits/Portrait_Zoologistb"));
    }

    #[test]
    fn a_variant_picks_its_texture_and_an_unknown_variant_falls_back_to_the_default() {
        assert_eq!(portrait_texture(638, &ctx(false, Some(2), false)), Some("Images/TownNPCs/Portraits/Portrait_Dog_Beagle"));
        assert_eq!(portrait_texture(637, &ctx(false, Some(5), false)), Some("Images/TownNPCs/Portraits/Portrait_Cat_White"));
        assert_eq!(portrait_texture(656, &ctx(false, Some(0), false)), Some("Images/TownNPCs/Portraits/Portrait_Bunny_White"));
        assert_eq!(portrait_texture(638, &ctx(false, Some(9), false)), Some("Images/TownNPCs/Portraits/Portrait_Dog_Labrador"), "fallback");
        assert_eq!(portrait_texture(637, &ctx(false, None, false)), Some("Images/TownNPCs/Portraits/Portrait_Cat_Black"), "no talk NPC: default");
    }

    #[test]
    fn a_slime_has_only_its_default() {
        assert_eq!(portrait_texture(680, &ctx(true, None, true)), Some("Images/TownNPCs/Portraits/Portrait_SlimeClumsy"));
        assert_eq!(portrait_texture(682, &ctx(false, None, false)), Some("Images/TownNPCs/Portraits/Portrait_SlimeSurly"));
    }

    #[test]
    fn a_type_without_a_portrait_has_none() {
        assert_eq!(portrait_texture(1, &ctx(false, None, false)), None, "a blue slime has no portrait");
        assert_eq!(portrait_texture(-1, &ctx(false, None, false)), None);
    }

    #[test]
    fn every_type_appears_once() {
        let mut ids: Vec<i32> = PORTRAIT_RULES.iter().map(|r| r.npc_type).collect();
        ids.sort_unstable();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n);
        assert_eq!(n, 40);
    }
}
