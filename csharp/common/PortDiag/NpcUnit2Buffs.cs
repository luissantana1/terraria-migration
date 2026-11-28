using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Drawing;

namespace Terraria.PortDiag;

// ABI 30 update unit 2 `buffs` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u2_buffs.rs. Ids 152000..=152999 (npc_unit_id(2, n)) only. Each body is the
// pristine NPC.cs code for that spot, with `this` as `npc`; the Main.rand draws inside them happen here, in order.
internal static unsafe partial class NpcBridge
{
	private const int Unit2SoulDrainHolder = 152000, Unit2SoulDrainDust = 152001, Unit2StackedProjectiles = 152002, Unit2DryadsBaneFacts = 152003,
		Unit2DamageTracker = 152004, Unit2DebuffCombatText = 152005, Unit2HurtOtherByDebuff = 152006, Unit2TransformToEvil = 152007, Unit2SporeCloud = 152008;

	static partial void PresentationUnit2(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit2SoulDrainDust:
			{
				// UpdateNPC_SoulDrainDebuff (pristine NPC.cs 92274).
				int num2 = Dust.NewDust(new Vector2(c.Floats[0], c.Floats[1]), 1, 1, 235);
				Main.dust[num2].velocity *= 0f;
				Main.dust[num2].scale = (float)Main.rand.Next(70, 85) * 0.01f;
				Main.dust[num2].fadeIn = c.Ints[1];
				handled = true;
				break;
			}
			case Unit2DebuffCombatText:
				// GetHurtByDebuff (93180).
				CombatText.NewText(new Rectangle(c.Ints[1], c.Ints[2], c.Ints[3], c.Ints[4]), CombatText.LifeRegenNegative, c.Ints[5], dramatic: false, dot: true);
				handled = true;
				break;
			case Unit2SporeCloud:
				// UpdateNPC_BuffApplyDOTs chlorophyte spores (93082).
				ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, ParticleOrchestraType.SporeCloud, new ParticleOrchestraSettings
				{
					PositionInWorld = new Vector2(c.Floats[0], c.Floats[1]),
					MovementVector = new Vector2(c.Floats[2], c.Floats[3])
				});
				handled = true;
				break;
		}
	}

	static partial void ServiceUnit2(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit2SoulDrainHolder:
			{
				// UpdateNPC_SoulDrainDebuff: the held-item test, then soulDrain++ for the local player.
				int i = c.Ints[1];
				if (i < 0 || i >= PlayerSlots || Main.player[i] == null) return;
				Player player = Main.player[i];
				bool holds = player.inventory[player.selectedItem].type == 3006;
				if (holds && c.Ints[2] != 0) player.soulDrain++;
				SetBool(ref result, holds);
				handled = true;
				break;
			}
			case Unit2StackedProjectiles:
			{
				// DOTTally.AddStackedProjecitle (pristine NPC.cs 115): the count before the `num == 0` fix-up.
				int projType = c.Ints[1];
				float who = c.Ints[2];
				int num = 0;
				for (int i = 0; i < 1000; i++)
				{
					if (Main.projectile[i].active && Main.projectile[i].type == projType && Main.projectile[i].ai[0] == 1f && Main.projectile[i].ai[1] == who) num++;
				}
				result.IntValue = num;
				handled = true;
				break;
			}
			case Unit2DryadsBaneFacts:
			{
				// GetDryadsBaneDamagePerSecond's world facts (93115); the sum is native.
				int bits = 0;
				if (NPC.downedBoss1) bits |= 1 << 0;
				if (NPC.downedBoss2) bits |= 1 << 1;
				if (NPC.downedBoss3) bits |= 1 << 2;
				if (NPC.downedQueenBee) bits |= 1 << 3;
				if (NPC.downedQueenSlime) bits |= 1 << 4;
				if (NPC.downedMechBoss1) bits |= 1 << 5;
				if (NPC.downedMechBoss2) bits |= 1 << 6;
				if (NPC.downedMechBoss3) bits |= 1 << 7;
				if (NPC.downedPlantBoss) bits |= 1 << 8;
				if (NPC.downedGolemBoss) bits |= 1 << 9;
				if (NPC.downedAncientCultist) bits |= 1 << 10;
				if (NPC.downedEmpressOfLight) bits |= 1 << 11;
				if (NPC.downedFishron) bits |= 1 << 12;
				if (Main.infectedSeed) bits |= 1 << 13;
				result.IntValue = bits;
				result.FloatValue = GameDifficultyData.TownNPCDamageMultiplier.Sample(Main.Difficulty);
				handled = true;
				break;
			}
			case Unit2DamageTracker:
				NPCDamageTracker.AddDamage(npc, 255, c.Ints[1]);
				handled = true;
				break;
			case Unit2HurtOtherByDebuff:
			{
				// GetHurtByDebuff (93170) when realLife points at another NPC.
				int num = c.Ints[1], amount = c.Ints[2];
				if (num < 0 || num >= Main.npc.Length || Main.npc[num] == null) return;
				NPC other = Main.npc[num];
				if (!other.immortal) other.life -= amount;
				CombatText.NewText(new Rectangle((int)npc.position.X, (int)npc.position.Y, npc.width, npc.height), CombatText.LifeRegenNegative, amount, dramatic: false, dot: true);
				if (other.life <= 0 && !other.immortal)
				{
					other.life = 1;
					if (Main.netMode != 1) other.StrikeNPCNoInteraction(9999, 0f, 0);
				}
				InvalidateContext();
				handled = true;
				break;
			}
			case Unit2TransformToEvil:
				// AttemptToConvertNPCToEvil(WorldGen.crimson) (93231).
				npc.Transform(WorldGen.crimson ? c.Ints[2] : c.Ints[1]);
				InvalidateContext();
				handled = true;
				break;
		}
	}
}
