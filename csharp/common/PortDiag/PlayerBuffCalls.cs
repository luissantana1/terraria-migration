// ABI 34 buff chain CALLs 602..612 (plans/abi34-units-25-27-calls.md). Each runs one managed statement of UpdateBuffs on
// the real objects, with the arguments of the pristine call. Dispatched from PlayerCalls.cs ExecuteCall.
// Managed bodies read before writing these (Player.cs / NPC.cs / Projectile.cs / NetMessage.cs / WorldGen.cs):
//  - NewProjectile (Projectile.cs 10865 overload): the 9-argument pristine calls use the defaults for ai0..ai2.
//  - GetProjectileSource_Buff (Player.cs 9856): only constructs EntitySource_Buff(this, buffType[j], j); built here from j.
//  - UpdateStarvingState(bool) (12240), UpdateHungerBuffs() (12186), UpdateAbigailStatus() (12362, private),
//    UpdateStormTigerStatus() (12383, private), TorchGodsFlavor() (40589, private): called unchanged on this player.
//  - NPC.AddBuff(type, time, quiet=false) and NPC.FindBuffIndex(type) (NPC.cs 91184, 91200): on Main.npc[index].
//  - NetMessage.SendPlayerHurt (NetMessage.cs 2640): reason is PlayerDeathReason.ByOther(16) at every pristine site.
//  - WorldGen.SolidTile3(i, j) (WorldGen.cs 71241): a read; the bool result goes back in BoolValue.
using System;
using System.Reflection;
using Terraria;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent.UI;
using Terraria.ID;
using Terraria.Testing;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int BuffCallNewProjectile = 602, BuffCallOtherPlayerAddBuff = 603, BuffCallNpcAddBuff = 604,
		BuffCallNpcFindBuffIndex = 605, BuffCallSendPlayerHurt = 606, BuffCallUpdateStarvingState = 607,
		BuffCallUpdateHungerBuffs = 608, BuffCallUpdateStormTigerStatus = 609, BuffCallUpdateAbigailStatus = 610,
		BuffCallSolidTile3 = 611, BuffCallTorchGodsFlavor = 612,
		// Getters (defaults in pristine: see player.rs PLAYER_CALL_GET_WOF_NPC_INDEX).
		BuffCallGetWofNpcIndex = 613, BuffCallGetUnderworldLayer = 614, BuffCallGetTalkNpc = 615,
		BuffCallGetDebugManaV2 = 616, BuffCallGetDebugManaPotionDelay = 617,
		// Stop replacements (ABI 34 units 25-27): setter, object-field getters, and the Kill / Hurt / projectile setters.
		BuffCallSetTalkNpc = 618, BuffCallNpcState = 619, BuffCallNpcCenter = 620, BuffCallNpcBuffImmune = 621,
		BuffCallPlayerState = 622, BuffCallPlayerCenter = 623, BuffCallPlayerBuffImmune = 624, BuffCallProjectileState = 625,
		BuffCallProjectileKill = 626, BuffCallPlayerHurt = 627, BuffCallPlayerFindBuffIndex = 628,
		BuffCallSetProjectileOriginalDamage = 629,
		// Throws the pristine exception at this point (ints 1: 0 IndexOutOfRange, 1 NullReference); never returns.
		BuffCallThrowPristine = 630,
		// ABI 34 integration gate I2 (unit 28 statuses): the local emote, the Hungry sound, the projectile spawn from a
		// projectile's source (its int result is the new index) and its localAI[0] write.
		BuffCallEmoteLocalPlayer = 631, BuffCallPlayHungrySound = 632, BuffCallNewProjectileFromSource = 633,
		BuffCallSetProjectileLocalAi0 = 634;

	private static readonly PropertyInfo _talkNpcProperty = typeof(Player).GetProperty("talkNPC", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _buffUpdateStormTiger = typeof(Player).GetMethod("UpdateStormTigerStatus", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _buffUpdateAbigail = typeof(Player).GetMethod("UpdateAbigailStatus", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _buffTorchGodsFlavor = typeof(Player).GetMethod("TorchGodsFlavor", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);

	private static bool ExecuteBuffSpecialCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3];
		switch (id)
		{
			case BuffCallNewProjectile:
				// Projectile.NewProjectile(GetProjectileSource_Buff(j), x, y, speedX, speedY, type, damage, knockBack, owner):
				// a1 = source kind (0: buff, the only kind this executor makes), a2 = buff index j, a3 = type,
				// c.Ints[4] = damage, c.Ints[5] = owner; floats = x, y, speedX, speedY, knockBack.
				if (a1 == 0)
				{
					Projectile.NewProjectile(p.GetProjectileSource_Buff(a2), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], a3, c.Ints[4], c.Floats[4], c.Ints[5]);
					InvalidateContext();
					return true;
				}
				if (a1 == 1)
				{
					// The item-sourced shape (pristine 10799): Projectile.NewProjectile(GetProjectileSource_Item(item), Top,
					// Vector2.Zero, item.shoot, item.damage, item.knockBack, whoAmI). a2 = the item row; floats = Top.X, Top.Y, 0, 0;
					// c.Ints[5] = owner. The item's shoot, damage and knockBack are read from the item object here, as pristine does.
					Item item = ItemAtRow(p, a2, _depth - 1);
					if (item == null) return false;
					int index = Projectile.NewProjectile(p.GetProjectileSource_Item(item), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], item.shoot, item.damage, item.knockBack, c.Ints[5]);
					result->Ints[0] = index;
					InvalidateContext();
					return true;
				}
				return false;
			case BuffCallOtherPlayerAddBuff:
				// Main.player[index].AddBuff(type, time): another player object (pristine 10339), not this player.
				if (a1 < 0 || a1 >= Main.player.Length || Main.player[a1] == null) return false;
				Main.player[a1].AddBuff(a2, a3);
				InvalidateContext();
				return true;
			case BuffCallNpcAddBuff:
				// Main.npc[index].AddBuff(type, time) (pristine 10318).
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return false;
				Main.npc[a1].AddBuff(a2, a3);
				NpcBridge.InvalidateContext(); InvalidateContext();
				return true;
			case BuffCallNpcFindBuffIndex:
				// Main.npc[index].FindBuffIndex(type) -> int (pristine 10316).
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return false;
				result->IntValue = Main.npc[a1].FindBuffIndex(a2);
				return true;
			case BuffCallSendPlayerHurt:
				// NetMessage.SendPlayerHurt(index, PlayerDeathReason.ByOther(16), damage, 0, critical: false, pvp: true, General) (pristine 10347).
				NetMessage.SendPlayerHurt(a1, PlayerDeathReason.ByOther(16), a2, 0, false, true, ImmunityCooldownID.General);
				return true;
			case BuffCallUpdateStarvingState:
				// UpdateStarvingState(withEmote) (pristine 9950, withEmote: true).
				p.UpdateStarvingState(a1 != 0);
				InvalidateContext();
				return true;
			case BuffCallUpdateHungerBuffs:
				p.UpdateHungerBuffs();
				InvalidateContext();
				return true;
			case BuffCallUpdateStormTigerStatus:
				_buffUpdateStormTiger.Invoke(p, null);
				InvalidateContext();
				return true;
			case BuffCallUpdateAbigailStatus:
				_buffUpdateAbigail.Invoke(p, null);
				InvalidateContext();
				return true;
			case BuffCallSolidTile3:
				// WorldGen.SolidTile3(i, j) -> bool (a read).
				SetBool(result, WorldGen.SolidTile3(a1, a2));
				return true;
			case BuffCallTorchGodsFlavor:
				_buffTorchGodsFlavor.Invoke(p, null);
				InvalidateContext();
				return true;
			case BuffCallGetWofNpcIndex:
				// Main.wofNPCIndex (Main.cs 832, default -1): result ints[0].
				result->Ints[0] = Main.wofNPCIndex;
				return true;
			case BuffCallGetUnderworldLayer:
				// Main.UnderworldLayer (Main.cs 2886, maxTilesY - 200): result ints[0].
				result->Ints[0] = Main.UnderworldLayer;
				return true;
			case BuffCallGetTalkNpc:
				// talkNPC (Player.cs 4002, a property with a private setter; default 0): result ints[0].
				result->Ints[0] = p.talkNPC;
				return true;
			case BuffCallGetDebugManaV2:
				// DebugOptions.ManaV2 (Testing/DebugOptions.cs 26, default true): result ints[0] = 0 or 1.
				result->Ints[0] = DebugOptions.ManaV2 ? 1 : 0;
				return true;
			case BuffCallGetDebugManaPotionDelay:
				// DebugOptions.ManaPotionDelay (Testing/DebugOptions.cs 28, default false): result ints[0] = 0 or 1.
				result->Ints[0] = DebugOptions.ManaPotionDelay ? 1 : 0;
				return true;
			case BuffCallSetTalkNpc:
				// talkNPC = a1 (Player.cs 4002: a property with a private setter; reached by reflection).
				_talkNpcProperty.SetValue(p, a1);
				InvalidateContext();
				return true;
			case BuffCallNpcState:
				// Main.npc[a1]: ints 0 active, 1 friendly, 2 dontTakeDamage, 3 damage, 4 type (0 when out of range).
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return true;
				result->Ints[0] = Main.npc[a1].active ? 1 : 0;
				result->Ints[1] = Main.npc[a1].friendly ? 1 : 0;
				result->Ints[2] = Main.npc[a1].dontTakeDamage ? 1 : 0;
				result->Ints[3] = Main.npc[a1].damage;
				result->Ints[4] = Main.npc[a1].type;
				return true;
			case BuffCallNpcCenter:
				// Main.npc[a1].Center: floats 0 X, 1 Y (0 when out of range).
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return true;
				result->Floats[0] = Main.npc[a1].Center.X;
				result->Floats[1] = Main.npc[a1].Center.Y;
				return true;
			case BuffCallNpcBuffImmune:
				// Main.npc[a1].buffImmune[a2] -> ints 0 (0 when out of range).
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null || a2 < 0 || a2 >= Main.npc[a1].buffImmune.Length) return true;
				result->Ints[0] = Main.npc[a1].buffImmune[a2] ? 1 : 0;
				return true;
			case BuffCallPlayerState:
				// Main.player[a1]: ints 0 active, 1 dead, 2 hostile, 3 team (0 when out of range).
				if (a1 < 0 || a1 >= Main.player.Length || Main.player[a1] == null) return true;
				result->Ints[0] = Main.player[a1].active ? 1 : 0;
				result->Ints[1] = Main.player[a1].dead ? 1 : 0;
				result->Ints[2] = Main.player[a1].hostile ? 1 : 0;
				result->Ints[3] = Main.player[a1].team;
				return true;
			case BuffCallPlayerCenter:
				if (a1 < 0 || a1 >= Main.player.Length || Main.player[a1] == null) return true;
				result->Floats[0] = Main.player[a1].Center.X;
				result->Floats[1] = Main.player[a1].Center.Y;
				return true;
			case BuffCallPlayerBuffImmune:
				if (a1 < 0 || a1 >= Main.player.Length || Main.player[a1] == null || a2 < 0 || a2 >= Main.player[a1].buffImmune.Length) return true;
				result->Ints[0] = Main.player[a1].buffImmune[a2] ? 1 : 0;
				return true;
			case BuffCallProjectileState:
				// Main.projectile[a1]: ints 0 active, 1 owner, 2 type (0 when out of range).
				if (a1 < 0 || a1 >= Main.projectile.Length || Main.projectile[a1] == null) return true;
				result->Ints[0] = Main.projectile[a1].active ? 1 : 0;
				result->Ints[1] = Main.projectile[a1].owner;
				result->Ints[2] = Main.projectile[a1].type;
				return true;
			case BuffCallProjectileKill:
				// Main.projectile[a1].Kill() (Projectile.cs 71771, no arguments).
				if (a1 < 0 || a1 >= Main.projectile.Length || Main.projectile[a1] == null) return false;
				Main.projectile[a1].Kill();
				// Kill can change other projectiles (spawns, owner effects): native loops read the next rows live.
				InvalidateContext();
				return true;
			case BuffCallPlayerHurt:
				// Main.player[a1].Hurt(PlayerDeathReason.ByOther(16), damage, 0, pvp: true) (pristine 10344).
				if (a1 < 0 || a1 >= Main.player.Length || Main.player[a1] == null) return false;
				Main.player[a1].Hurt(PlayerDeathReason.ByOther(16), a2, 0, pvp: true);
				InvalidateContext();
				return true;
			case BuffCallPlayerFindBuffIndex:
				// Main.player[a1].FindBuffIndex(type) -> ints 0.
				if (a1 < 0 || a1 >= Main.player.Length || Main.player[a1] == null) return true;
				result->Ints[0] = Main.player[a1].FindBuffIndex(a2);
				return true;
			case BuffCallSetProjectileOriginalDamage:
				// Main.projectile[a1].originalDamage = a2 (pristine 10800).
				if (a1 < 0 || a1 >= Main.projectile.Length || Main.projectile[a1] == null) return false;
				Main.projectile[a1].originalDamage = a2;
				return true;
			case BuffCallEmoteLocalPlayer:
				// EmoteBubble.MakeLocalPlayerEmote(a1) (EmoteBubble.cs 279; pristine 12206, 12225, 146-148 by the caller).
				// Plan 72 10b: the linked host (netMode 2, LinkedLocal.Active) acts as the local player, so it takes vanilla's netMode 0
				// branch (the bubble and the NPC reaction, a living local player) instead of the server packet 120 that netMode 2 sends.
				if (LinkedLocal.Active && Main.netMode == 2)
				{
					if (!Main.LocalPlayer.dead)
					{
						EmoteBubble.NewBubble(a1, new WorldUIAnchor(Main.LocalPlayer), 360);
						EmoteBubble.CheckForNPCsToReactToEmoteBubble(a1, Main.LocalPlayer);
					}
				}
				else EmoteBubble.MakeLocalPlayerEmote(a1);
				return true;
			case BuffCallPlayHungrySound:
				// SoundEngine.PlaySound(SoundID.Hungry) (pristine 12226; the position-less overload).
				SoundEngine.PlaySound(SoundID.Hungry);
				return true;
			case BuffCallNewProjectileFromSource:
				// Projectile.NewProjectile(Main.projectile[a1].GetProjectileSource_FromThis(), floats 0..1 position, 2..3 velocity,
				// a2 type, a3 damage, float 4 knockBack, a4 owner, floats 5..6 ai0, ai1) -> result IntValue = the new index.
				if (a1 < 0 || a1 >= Main.projectile.Length || Main.projectile[a1] == null) return false;
				result->IntValue = Projectile.NewProjectile(Main.projectile[a1].GetProjectileSource_FromThis(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], a2, a3, c.Floats[4], c.Ints[4], c.Floats[5], c.Floats[6]);
				InvalidateContext();
				return true;
			case BuffCallSetProjectileLocalAi0:
				// Main.projectile[a1].localAI[0] = float 0.
				if (a1 < 0 || a1 >= Main.projectile.Length || Main.projectile[a1] == null) return false;
				Main.projectile[a1].localAI[0] = c.Floats[0];
				return true;
			case BuffCallThrowPristine:
				// The pristine statement throws here (unit 33 CanBeRecorded[105], unit 31 null armorPiece). The pump applied the
				// native state before this command, so the managed state is pristine's at the throw; RunNative lets it leave.
				throw new PlayerPristineThrow(a1 == 1 ? new NullReferenceException() : new IndexOutOfRangeException());
			default:
				return false;
		}
	}
}

/// Carries an exception the pristine code throws at the point native code reached (CALL 630) out of the pump, past the
/// failure path: RunNative does not restore and does not re-run managed; the outermost native frame throws `Pristine`.
internal sealed class PlayerPristineThrow : Exception
{
	internal readonly Exception Pristine;
	internal PlayerPristineThrow(Exception pristine) : base(pristine.Message) { Pristine = pristine; }
}
