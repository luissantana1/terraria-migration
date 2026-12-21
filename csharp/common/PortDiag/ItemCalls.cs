using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.UI;
using Terraria.ID;
using Terraria.Chat;

namespace Terraria.PortDiag;

// Plan 59 ABI 38 step 4: the dispatch of every command the item pump yields (ItemBridge.RunEntry calls Execute). Each
// case is copied from pristine WorldItem.cs (the lines are cited), in the same order and with the same managed calls, so
// the Main.rand draws land where they do in the direct run. Presentation effects are read from the item in the state
// block (position, size); a service that changes the item answers with it in the host result.
//
// Effect codes (ints[0] of a PRESENTATION or NET_SEND, world_ffi.rs EFFECT_*) and the argument layout: the effect's
// ints are ints[1..4], its floats are floats[0..2].
internal static unsafe class ItemCalls
{
	// Effect kinds (world_ffi.rs).
	private const int EffectSyncItem = 1, EffectSlotFreed = 2, EffectTileSectionRequest = 3, EffectOwnerToServer = 4, EffectOwnerToPlayer = 5, EffectReserve = 6;
	private const int EffectShimmerSparkle = 10, EffectShimmerLight = 11, EffectWetEnter = 12, EffectWetExit = 13, EffectDespawnDayItem = 14;
	private const int EffectDespawnFairyItem = 15, EffectDespawnDd2 = 16, EffectHeroicSetSound = 17, EffectShimmerEffect = 18;
	// Service ids (pump.rs ITEM_SERVICE_*).
	private const int ServiceSpecial = 1, ServiceMoney = 2, ServiceGetShimmered = 3, ServiceVisual = 4, ServiceRegisterKill = 5, ServiceSpawnWof = 6, ServiceCanPullItem = 7;
	// GrabItems' pickup (grab_pickup.rs / world_grab.rs ITEM_SERVICE_GRAB_*): the queued effects, Heal, the mana star, the nebula
	// levelup and SyncItem. Every one flushes the view first (ItemBridge.FlushGrabView), so the managed call sees vanilla's rows.
	private const int ServiceGrabPick = 10, ServiceGrabHeal = 11, ServiceGrabMana = 12, ServiceGrabNebula = 13, ServiceGrabSync = 14;
	private const int EffectOpSound = 1, EffectOpLog = 2, EffectOpPopup = 3, EffectOpNotify = 4, EffectOpLucy = 5;

	private static MethodInfo _tryApplyManaHeat;
	private static readonly MethodInfo SpecialMethod = typeof(WorldItem).GetMethod("GetPickedUpByMonsters_Special", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo MoneyMethod = typeof(WorldItem).GetMethod("GetPickedUpByMonsters_Money", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo VisualMethod = typeof(WorldItem).GetMethod("UpdateItem_VisualEffects", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);

	/// Runs one command the pump yielded. False (with `reason`) when the command has no native-side meaning here; the
	/// caller then fails the item (its row and RNG are restored).
	internal static bool Execute(int slot, NativeNpcCommand* c, NativeItemHostResult* host, byte* state, out string reason)
	{
		reason = null;
		if (CensusCounter.On) CensusCounter.Command("item", c->Kind, c->Ints[0], -1); // 10b-1 census (TRS_CENSUS=1)
		switch (c->Kind)
		{
			case NpcCommandKind.Presentation: return Presentation(c, state, out reason);
			case NpcCommandKind.Sound:
				SoundEngine.PlaySound(c->Ints[0], c->Ints[1], c->Ints[2], c->Ints[3], c->Floats[0], c->Floats[1]);
				return true;
			case NpcCommandKind.NetSend:
				// The rows and the item reach Main.item before SendData reads them (ItemBridge.FlushForSend).
				ItemBridge.FlushForSend(slot, state);
				return NetSend(c, out reason);
			case NpcCommandKind.Service: return Service(slot, c, host, state, out reason);
			case NpcCommandKind.StrikeNpc: return Strike(c, out reason);
			case NpcCommandKind.Call:
				reason = "item CALL " + c->Ints[0] + ": no item CALL is yielded by this build";
				return false;
			default:
				reason = "command " + c->Kind + " has no item dispatch";
				return false;
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// PRESENTATION (pristine WorldItem.cs: UpdateShimmer 462-490, MoveInWorld 866-1050, DespawnIfMeetingConditions
	// 646-690, TryGrantingMakeAWishSet 596-616, ShimmerEffect 1689).

	private static bool Presentation(NativeNpcCommand* c, byte* state, out string reason)
	{
		return Presentation(c, ItemBridge.StateItem(state), out reason);
	}

	// Platform step 1d (plans/63): a deferred item effect, played after the tick on the item in its slot.
	internal static bool PlayEffect(int slot, ref SimHost.NativeEffect e)
	{
		if (slot < 0 || slot >= Main.item.Length) return false;
		WorldItem me = Main.item[slot];
		var c = NpcBridge.ToCommand(ref e);
		switch (c.Kind)
		{
			case NpcCommandKind.Presentation: return Presentation(&c, me, out _);
			case NpcCommandKind.Sound:
				SoundEngine.PlaySound(c.Ints[0], c.Ints[1], c.Ints[2], c.Ints[3], c.Floats[0], c.Floats[1]);
				return true;
			case NpcCommandKind.Service when c.Ints[0] == ServiceVisual:
				Invoke(VisualMethod, "UpdateItem_VisualEffects", me);
				return true;
			default: return false;
		}
	}

	private static bool Presentation(NativeNpcCommand* c, WorldItem me, out string reason)
	{
		reason = null;
		switch (c->Ints[0])
		{
			case EffectShimmerSparkle: ShimmerSparkle(me); return true;
			case EffectShimmerLight:
				Lighting.AddLight(new Vector2(c->Floats[0], c->Floats[1]), c->Floats[2], c->Floats[2], c->Floats[2]);
				return true;
			case EffectWetEnter: WetEnter(me, c->Ints[1] != 0, c->Ints[2] != 0, c->Ints[3] != 0); return true;
			case EffectWetExit: WetExit(me, c->Ints[1] != 0, c->Ints[2] != 0, c->Ints[3] != 0); return true;
			case EffectDespawnDayItem: DespawnDayItem(me); return true;
			case EffectDespawnFairyItem: DespawnFairyItem(me); return true;
			case EffectDespawnDd2: DespawnDd2(me, c->Ints[1]); return true;
			case EffectHeroicSetSound:
				ParticleOrchestrator.BroadcastOrRequestParticleSpawn(ParticleOrchestraType.HeroicisSetSpawnSound, new ParticleOrchestraSettings { PositionInWorld = new Vector2(c->Floats[0], c->Floats[1]) });
				return true;
			case EffectShimmerEffect: WorldItem.ShimmerEffect(new Vector2(c->Floats[0], c->Floats[1])); return true;
			default:
				reason = "presentation " + c->Ints[0] + " has no item dispatch";
				return false;
		}
	}

	// UpdateShimmer 466-482: the sparkle, drawn once per due check (the draw itself is in the pump).
	private static void ShimmerSparkle(WorldItem me)
	{
		int num = Dust.NewDust(me.position, me.width, me.height, 309);
		Main.dust[num].position.X += Main.rand.Next(-8, 5);
		Main.dust[num].position.Y += Main.rand.Next(-8, 5);
		Main.dust[num].scale *= 1.1f;
		Main.dust[num].velocity *= 0.3f;
		SetShimmerColor(num);
	}

	// The shimmer colour switch (pristine 473-481 and 873-ish: the same switch in every shimmer dust).
	private static void SetShimmerColor(int num)
	{
		switch (Main.rand.Next(6))
		{
			case 0: Main.dust[num].color = new Color(255, 255, 210); break;
			case 1: Main.dust[num].color = new Color(190, 245, 255); break;
			case 2: Main.dust[num].color = new Color(255, 150, 255); break;
			default: Main.dust[num].color = new Color(190, 175, 255); break;
		}
	}

	// MoveInWorld, the wet entry (pristine 880-1040, the `!wet` block): lava is the outer else of `!flag2`.
	private static void WetEnter(WorldItem me, bool lava, bool honey, bool shimmer)
	{
		int x = (int)me.position.X, y = (int)me.position.Y;
		if (!lava)
		{
			if (shimmer)
			{
				for (int j = 0; j < 10; j++)
				{
					int num = Dust.NewDust(new Vector2(me.position.X - 6f, me.position.Y + (float)(me.height / 2) - 8f), me.width + 12, 24, 308);
					Main.dust[num].velocity.Y -= 4f;
					Main.dust[num].velocity.X *= 2.5f;
					Main.dust[num].scale = 0.8f;
					Main.dust[num].noGravity = true;
					SetShimmerColor(num);
				}
				SoundEngine.PlaySound(19, x, y, 4);
			}
			else if (honey)
			{
				for (int k = 0; k < 5; k++)
				{
					int num = Dust.NewDust(new Vector2(me.position.X - 6f, me.position.Y + (float)(me.height / 2) - 8f), me.width + 12, 24, 152);
					Main.dust[num].velocity.Y--;
					Main.dust[num].velocity.X *= 2.5f;
					Main.dust[num].scale = 1.3f;
					Main.dust[num].alpha = 100;
					Main.dust[num].noGravity = true;
				}
				SoundEngine.PlaySound(19, x, y);
			}
			else
			{
				for (int l = 0; l < 10; l++)
				{
					int num = Dust.NewDust(new Vector2(me.position.X - 6f, me.position.Y + (float)(me.height / 2) - 8f), me.width + 12, 24, Dust.dustWater());
					Main.dust[num].velocity.Y -= 4f;
					Main.dust[num].velocity.X *= 2.5f;
					Main.dust[num].scale *= 0.8f;
					Main.dust[num].alpha = 100;
					Main.dust[num].noGravity = true;
				}
				SoundEngine.PlaySound(19, x, y);
			}
		}
		else
		{
			for (int m = 0; m < 5; m++)
			{
				int num = Dust.NewDust(new Vector2(me.position.X - 6f, me.position.Y + (float)(me.height / 2) - 8f), me.width + 12, 24, 35);
				Main.dust[num].velocity.Y -= 1.5f;
				Main.dust[num].velocity.X *= 2.5f;
				Main.dust[num].scale = 1.3f;
				Main.dust[num].alpha = 100;
				Main.dust[num].noGravity = true;
			}
			SoundEngine.PlaySound(19, x, y);
		}
	}

	// MoveInWorld, the wet exit (pristine 967-1046, the `wet` block): the water dust has no -8 offset.
	private static void WetExit(WorldItem me, bool lava, bool honey, bool shimmer)
	{
		int x = (int)me.position.X, y = (int)me.position.Y;
		if (!lava)
		{
			if (shimmer)
			{
				for (int n = 0; n < 10; n++)
				{
					int num = Dust.NewDust(new Vector2(me.position.X - 6f, me.position.Y + (float)(me.height / 2) - 8f), me.width + 12, 24, 308);
					Main.dust[num].velocity.Y -= 4f;
					Main.dust[num].velocity.X *= 2.5f;
					Main.dust[num].scale = 0.8f;
					Main.dust[num].noGravity = true;
					SetShimmerColor(num);
				}
				SoundEngine.PlaySound(19, x, y, 5);
			}
			else if (honey)
			{
				for (int k = 0; k < 5; k++)
				{
					int num = Dust.NewDust(new Vector2(me.position.X - 6f, me.position.Y + (float)(me.height / 2) - 8f), me.width + 12, 24, 152);
					Main.dust[num].velocity.Y--;
					Main.dust[num].velocity.X *= 2.5f;
					Main.dust[num].scale = 1.3f;
					Main.dust[num].alpha = 100;
					Main.dust[num].noGravity = true;
				}
				SoundEngine.PlaySound(19, x, y);
			}
			else
			{
				for (int l = 0; l < 10; l++)
				{
					int num = Dust.NewDust(new Vector2(me.position.X - 6f, me.position.Y + (float)(me.height / 2)), me.width + 12, 24, Dust.dustWater());
					Main.dust[num].velocity.Y -= 4f;
					Main.dust[num].velocity.X *= 2.5f;
					Main.dust[num].scale *= 0.8f;
					Main.dust[num].alpha = 100;
					Main.dust[num].noGravity = true;
				}
				SoundEngine.PlaySound(19, x, y);
			}
		}
		else
		{
			for (int m = 0; m < 5; m++)
			{
				int num = Dust.NewDust(new Vector2(me.position.X - 6f, me.position.Y + (float)(me.height / 2) - 8f), me.width + 12, 24, 35);
				Main.dust[num].velocity.Y -= 1.5f;
				Main.dust[num].velocity.X *= 2.5f;
				Main.dust[num].scale = 1.3f;
				Main.dust[num].alpha = 100;
				Main.dust[num].noGravity = true;
			}
			SoundEngine.PlaySound(19, x, y);
		}
	}

	// DespawnIfMeetingConditions, type 75 (pristine 651-656): 10 dust, then 3 gores (each draws Main.rand).
	private static void DespawnDayItem(WorldItem me)
	{
		for (int i = 0; i < 10; i++)
			Dust.NewDust(me.position, me.width, me.height, 15, me.velocity.X, me.velocity.Y, 150, default, 1.2f);
		for (int j = 0; j < 3; j++)
			Gore.NewGore(me.position, new Vector2(me.velocity.X, me.velocity.Y), Main.rand.Next(16, 18));
	}

	// DespawnIfMeetingConditions, type 4143 (pristine 661-664): 20 dust, each colour draws Main.rand.NextFloat().
	private static void DespawnFairyItem(WorldItem me)
	{
		for (int k = 0; k < 20; k++)
			Dust.NewDust(me.position, me.width, me.height, 15, me.velocity.X, me.velocity.Y, 150, Color.Lerp(Color.CornflowerBlue, Color.Indigo, Main.rand.NextFloat()), 1.2f);
	}

	// DespawnIfMeetingConditions, type 3822 (pristine 667-680): `count` dust (the count is drawn by the pump).
	private static void DespawnDd2(WorldItem me, int count)
	{
		for (int l = 0; l < count; l++)
		{
			int num2 = Dust.NewDust(me.Center, 0, 0, 61, 0f, 0f, 0, default, 1.7f);
			Main.dust[num2].velocity *= 8f;
			Main.dust[num2].velocity.Y--;
			Main.dust[num2].position = Vector2.Lerp(Main.dust[num2].position, me.Center, 0.5f);
			Main.dust[num2].noGravity = true;
			Main.dust[num2].noLight = true;
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// NET_SEND (pristine WorldItem.cs: SyncItem 620, SlotFreed 356-357 (SendData 151), FindOwner 261/269/289, the tile
	// section 380 (SendData 159)). The arguments are the pristine ones; the pump computed the values.

	private static bool NetSend(NativeNpcCommand* c, out string reason)
	{
		reason = null;
		int who = c->Ints[1], second = c->Ints[2];
		switch (c->Ints[0])
		{
			case EffectSyncItem: NetMessage.SendData(21, -1, -1, null, who); return true;
			case EffectSlotFreed: NetMessage.SendData(151, -1, -1, null, who); return true;
			case EffectTileSectionRequest: NetMessage.SendData(159, -1, -1, null, who, second); return true;
			case EffectOwnerToServer: NetMessage.SendData(39, -1, -1, null, who, second != 0 ? 1 : 0); return true;
			case EffectOwnerToPlayer: NetMessage.SendData(39, second, -1, null, who); return true;
			case EffectReserve: NetMessage.SendData(22, -1, -1, null, who, second); return true;
			default:
				reason = "net effect " + c->Ints[0] + " has no item dispatch";
				return false;
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// SERVICE: managed bodies the pump cannot run. 1, 2, 4 are private WorldItem methods (reflection, the same method
	// bodies); 3 is GetShimmered. The item is the state's copy; the services 1-4 answer with it (host.Item).

	private static bool Service(int slot, NativeNpcCommand* c, NativeItemHostResult* host, byte* state, out string reason)
	{
		reason = null;
		switch (c->Ints[0])
		{
			case ServiceSpecial:
			case ServiceMoney:
			case ServiceGetShimmered:
			case ServiceVisual:
			{
				WorldItem me;
				if (c->Ints[0] == ServiceGetShimmered)
				{
					// GetShimmered may create items in managed code: the pump's rows go to managed first.
					ItemBridge.RepackTableExcept(slot, state);
				}
				me = ItemBridge.StateItem(state);
				switch (c->Ints[0])
				{
					case ServiceSpecial: Invoke(SpecialMethod, "GetPickedUpByMonsters_Special", me); break;
					case ServiceMoney: Invoke(MoneyMethod, "GetPickedUpByMonsters_Money", me); break;
					case ServiceGetShimmered:
						me.GetShimmered();
						// The items it created in managed code are in the table for the rest of this run.
						ItemBridge.RepackTableExcept(slot, state);
						break;
					default: Invoke(VisualMethod, "UpdateItem_VisualEffects", me); break;
				}
				ItemBridge.PackRow(me, ref host->Item);
				host->RecordChanged = 1;
				return true;
			}
			case ServiceRegisterKill:
			{
				int index = c->Ints[1];
				if (index < 0 || index >= Main.maxNPCs || Main.npc[index] == null) { reason = "register kill: no npc " + index; return false; }
				Main.BestiaryTracker.Kills.RegisterKill(Main.npc[index]);
				return true;
			}
			case ServiceSpawnWof:
				NPC.SpawnWOF(new Vector2(c->Floats[0], c->Floats[1]));
				return true;
			case ServiceCanPullItem:
			{
				int p = c->Ints[1];
				if (p < 0 || p >= Main.player.Length || Main.player[p] == null) { reason = "can pull: no player " + p; return false; }
				WorldItem me = ItemBridge.StateItem(state);
				host->BoolValue = Main.player[p].CanPullItem(me, Main.player[p].ItemSpace(me)) ? (byte)1 : (byte)0;
				return true;
			}
			case ServiceGrabPick:
			{
				int p = c->Ints[1], k = c->Ints[2];
				if (!GrabPlayerOk(p) || k < 0 || k >= 24) { reason = "grab effect: player " + p + " op " + k; return false; }
				ItemBridge.FlushGrabView(state);
				return ReplayGrabEffect(Main.player[p], ItemBridge.GrabPickOp(k), out reason);
			}
			case ServiceGrabHeal:
			{
				int p = c->Ints[1];
				if (!GrabPlayerOk(p)) { reason = "grab heal: player " + p; return false; }
				ItemBridge.FlushGrabView(state);
				Main.player[p].Heal(c->Ints[2]);
				return true;
			}
			case ServiceGrabMana:
			{
				// pristine 35387-35458, the 184 and 4143 branches: statMana += n; if (myPlayer) { TryApplyManaHeat(0.2, 2); ManaEffect(n) }; clamp.
				// The answer says whether statMana is below its maximum now (the flag for the next row's pulls).
				int p = c->Ints[1];
				if (!GrabPlayerOk(p)) { reason = "grab mana: player " + p; return false; }
				ItemBridge.FlushGrabView(state);
				Player pl = Main.player[p];
				pl.statMana += c->Ints[2];
				if (Main.myPlayer == pl.whoAmI)
				{
					_tryApplyManaHeat ??= typeof(Player).GetMethod("TryApplyManaHeat", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
					_tryApplyManaHeat.Invoke(pl, new object[] { 0.2f, 2f });
					pl.ManaEffect(c->Ints[2]);
				}
				if (pl.statMana > pl.statManaMax2) pl.statMana = pl.statManaMax2;
				host->IntValue = pl.statMana != pl.statManaMax2 ? 1 : 0;
				return true;
			}
			case ServiceGrabNebula:
			{
				// pristine 35387-35458, the nebula branch: SendData(102) on a client, NebulaLevelup otherwise.
				int p = c->Ints[1], num = c->Ints[2];
				if (!GrabPlayerOk(p)) { reason = "grab nebula: player " + p; return false; }
				ItemBridge.FlushGrabView(state);
				Player pl = Main.player[p];
				if (Main.netMode == 1) NetMessage.SendData(102, -1, -1, null, pl.whoAmI, num, pl.Center.X, pl.Center.Y);
				else pl.NebulaLevelup(num);
				return true;
			}
			case ServiceGrabSync:
			{
				// WorldItem.SyncItem() of row Ints[2] (after its TurnToAir or ReplaceWith).
				int p = c->Ints[1], r = c->Ints[2];
				if (!GrabPlayerOk(p) || r < 0 || r >= Main.item.Length || Main.item[r] == null) { reason = "grab sync: player " + p + " row " + r; return false; }
				ItemBridge.FlushGrabView(state);
				Main.item[r].SyncItem();
				return true;
			}
			default:
				reason = "service " + c->Ints[0] + " has no item dispatch";
				return false;
		}
	}

	private static bool GrabPlayerOk(int p) => p >= 0 && p < Main.player.Length && Main.player[p] != null;

	/// One queued effect of a grab's pickup (pristine GetItem's side effects, in the order the native GetItem made them):
	/// `SoundEngine.PlaySound`, `GetItemLogger.Add`, `PopupText.NewText`, `AchievementsHelper.NotifyItemPickup`, the Lucy message.
	private static bool ReplayGrabEffect(Player p, NativePickOp* op, out string reason)
	{
		reason = null;
		switch (op->Kind == 1 ? op->Ints[0] : 0)
		{
			case EffectOpSound:
				SoundEngine.PlaySound(op->Ints[1]);
				return true;
			case EffectOpLog:
				// GetItemLogger.Add(container, slot, context, count): the void vault or the inventory (pristine 39846, 39893).
				Player.GetItemLogger.Add(op->Ints[1] != 0 ? p.bank4.item : p.inventory, op->Ints[2], op->Ints[3], op->Ints[4]);
				return true;
			case EffectOpPopup:
			{
				// PopupText.NewText(RegularItemPickup or ItemPickupToVoidContainer, item, Center, count, noStack: false, longText).
				Item item = new Item();
				ItemRecordBridge.Apply(item, ref op->Record);
				PopupText.NewText(op->Ints[3] != 0 ? PopupTextContext.ItemPickupToVoidContainer : PopupTextContext.RegularItemPickup, item, p.Center, op->Ints[1], noStack: false, op->Ints[2] != 0);
				return true;
			}
			case EffectOpNotify:
			{
				// AchievementsHelper.NotifyItemPickup(player, item[, count]) (pristine 39851, 39857).
				Item item = new Item();
				ItemRecordBridge.Apply(item, ref op->Record);
				if (op->Ints[1] != 0) AchievementsHelper.NotifyItemPickup(p, item, op->Ints[2]);
				else AchievementsHelper.NotifyItemPickup(p, item);
				return true;
			}
			case EffectOpLucy:
				// LucyAxeMessage.Create(PickedUp, Top, (0, -7)) (pristine 39971).
				LucyAxeMessage.Create(LucyAxeMessage.MessageSource.PickedUp, p.Top, new Vector2(0f, -7f));
				return true;
		}
		reason = "grab effect kind " + op->Kind + " is not replayed by this build";
		return false;
	}

	private static void Invoke(MethodInfo m, string name, WorldItem me)
	{
		if (m == null) throw new MissingMethodException("WorldItem." + name);
		m.Invoke(me, null);
	}

	// ---------------------------------------------------------------------------------------------------------------
	// STRIKE_NPC (pristine 725 and 758: StrikeNPCNoInteraction(9999, 10f, -num2)).

	private static bool Strike(NativeNpcCommand* c, out string reason)
	{
		reason = null;
		int index = c->Ints[0];
		if (index < 0 || index >= Main.maxNPCs || Main.npc[index] == null) { reason = "strike: no npc " + index; return false; }
		if (c->Ints[3] != 0) Main.npc[index].StrikeNPCNoInteraction(c->Ints[1], c->Floats[0], c->Ints[2]);
		else Main.npc[index].StrikeNPC(c->Ints[1], c->Floats[0], c->Ints[2], c->Ints[4] != 0);
		return true;
	}
}
