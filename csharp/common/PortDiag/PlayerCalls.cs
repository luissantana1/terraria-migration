using System;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.UI;
using Terraria.GameInput;

namespace Terraria.PortDiag;

// ABI 32 (plans/58, N32-002): the CALL kind of the player pump. A native entry hands a managed Player method back to the
// host by id (PLAYER_CALL_* in rust/crates/terraria_rs/src/player.rs, mirrored by PlayerCall below). The host calls the
// method by its managed name on the pumped player; a method the rewriter hooked is called through its wrapper, so it
// runs native once its entry is admitted. Generic signatures are dispatched from PlayerCallTable through delegates
// created once by name (private methods included); the special ones are written out in ExecuteCall.

/// CALL ids, numbered once in player.rs (PLAYER_CALL_*).
internal static class PlayerCall
{
	internal const int HorizontalMovement = 1, CanBePushedByWind = 2, TryUsingDiggerCart = 3, MowTheLawn = 4, MowGrassTile = 5, JumpMovement = 6, UpdateJumpHeight = 7,
		RefreshDoubleJumps = 8, CancelJumpVisuals = 9, DashMovement = 10, WingMovement = 11, WingAirLogicTweaks = 12, CarpetMovement = 13, WallClimbMovement = 14,
		WallslideMovement = 15, RollerSkateMovement = 16, GrappleMovement = 17, StickyMovement = 18, FindPulley = 19, CanMoveForwardOnRope = 20, QueenSlimeHookTeleport = 21,
		WetCollision = 22, DryCollision = 23, SlopingCollision = 24, SlopeDownMovement = 25, TryFloatingInFluid = 26, CheckDrowning = 27, TryToShimmerUnstuck = 28,
		ShimmerUnstuck = 29, UpdateTouchingTiles = 30, TryBouncingBlocks = 31, CheckCrackedBrickBreak = 32, CheckIceBreak = 33, ApplyTouchDamage = 34, BordersMovement = 35,
		TryLandingOnDetonator = 36, UpdateNetOffset = 37, ResizeHitbox = 38, UpdateControlHolds = 39, FloorVisuals = 40, ResetFloorFlags = 41;
	internal const int ReadInput = 64, AddBuff = 93, HurtByOther = 96, GetHurtTile = 132, GetMinecartDamage = 133, GetWingStats = 134, ApplyDamageToNpc = 135,
		CanNpcBeHit = 136, KeyHoldDown = 138, TryConsumingTimerCrit = 140, MakeFloorDust = 145, KillMeByOther = 146;
	internal const int MountTryDismount = 160, MountDismount = 161, MountFlight = 162, MountHover = 163, MountFatigueRecovery = 164, MountAbilityRecovery = 165,
		MountUpdateEffects = 166, MountUseDrill = 167, MountUpdateDrill = 168, MountTryEarlyDismount = 169, MountResetFlightTime = 170, SittingUpdate = 171,
		SleepingUpdate = 172, EyeHelperUpdate = 173, TagEffectStackUpdate = 174, IntentionGuesserUpdate = 175, ShimmerUnstuckHelperUpdate = 176,
		PressurePlateUpdate = 177, LockOnHelperUpdate = 178, DontStarveDarkness = 179, MountSetMount = 180, SelfTestNop = 255;
	// ABI 33 item specials (PlayerItems.cs ExecuteItemSpecialCall); 512.. reflected, 1000 + entry entry CALLs.
	internal const int CutTilesForItem = 147, SparkleGuitarTarget = 148, SpawnMinionOnCursor = 149, GetPickaxeDamage = 150, GetBestPickaxe = 151,
		ItemTurnToAir = 152, ItemSetDefaults = 153, InventoryNewItem = 154, CloneToLastVisualized = 155, MouseItemFromSelected = 156, IsNotSameAsLastVisualized = 157;
	internal const int EntryBase = 1000;
	internal const int Slots = 256;
}

internal static unsafe partial class PlayerBridge
{
	private enum CallKind { V0, VI, VB, VBB, VBBF, VIII, VV, B0, BI, BIII }

	/// The generic CALLs: id -> (managed method name, signature kind). The ids are player.rs's.
	private static readonly Dictionary<int, (string Name, CallKind Kind)> PlayerCallTable = new Dictionary<int, (string, CallKind)>
	{
		{ 1, ("HorizontalMovement", CallKind.V0) }, { 2, ("CanBePushedByWind", CallKind.B0) }, { 3, ("TryUsingDiggerCart", CallKind.V0) }, { 4, ("MowTheLawn", CallKind.V0) },
		{ 5, ("MowGrassTile", CallKind.VV) }, { 6, ("JumpMovement", CallKind.V0) }, { 7, ("UpdateJumpHeight", CallKind.V0) }, { 8, ("RefreshDoubleJumps", CallKind.V0) },
		{ 9, ("CancelAllJumpVisualEffects", CallKind.VB) }, { 10, ("DashMovement", CallKind.V0) }, { 11, ("WingMovement", CallKind.V0) }, { 12, ("WingAirLogicTweaks", CallKind.V0) },
		{ 13, ("CarpetMovement", CallKind.V0) }, { 14, ("WallClimbMovement", CallKind.V0) }, { 15, ("WallslideMovement", CallKind.V0) }, { 16, ("RollerSkateMovement", CallKind.V0) },
		{ 17, ("GrappleMovement", CallKind.V0) }, { 18, ("StickyMovement", CallKind.V0) }, { 19, ("FindPulley", CallKind.V0) }, { 20, ("CanMoveForwardOnRope", CallKind.BIII) },
		{ 21, ("DoQueenSlimeHookTeleport", CallKind.VV) }, { 22, ("WetCollision", CallKind.VBBF) }, { 23, ("DryCollision", CallKind.VBB) }, { 24, ("SlopingCollision", CallKind.VBB) },
		{ 25, ("SlopeDownMovement", CallKind.V0) }, { 26, ("TryFloatingInFluid", CallKind.V0) }, { 27, ("CheckDrowning", CallKind.V0) }, { 28, ("TryToShimmerUnstuck", CallKind.V0) },
		{ 29, ("ShimmerUnstuck", CallKind.V0) }, { 30, ("UpdateTouchingTiles", CallKind.V0) }, { 31, ("TryBouncingBlocks", CallKind.VB) }, { 32, ("CheckCrackedBrickBreak", CallKind.V0) },
		{ 33, ("CheckIceBreak", CallKind.V0) }, { 34, ("ApplyTouchDamage", CallKind.VIII) }, { 35, ("BordersMovement", CallKind.V0) }, { 36, ("TryLandingOnDetonator", CallKind.V0) },
		{ 37, ("UpdateNetOffset", CallKind.VBB) }, { 38, ("ResizeHitbox", CallKind.V0) }, { 39, ("UpdateControlHolds", CallKind.V0) }, { 40, ("FloorVisuals", CallKind.VB) },
		{ 41, ("ResetFloorFlags", CallKind.V0) },
		{ 64, ("Update_ReadInput", CallKind.VI) }, { 65, ("ResetEffects", CallKind.V0) }, { 66, ("UpdateDyes", CallKind.V0) }, { 67, ("UpdateBuffs", CallKind.VI) },
		{ 68, ("UpdateEquips", CallKind.VI) }, { 69, ("UpdateArmorSets", CallKind.VI) }, { 70, ("UpdateLifeRegen", CallKind.V0) }, { 71, ("UpdateManaRegen", CallKind.V0) },
		{ 72, ("UpdateImmunity", CallKind.V0) }, { 73, ("UpdateProjectileCaches", CallKind.VI) }, { 74, ("ResetProjectileCaches", CallKind.V0) }, { 75, ("UpdateLuck", CallKind.V0) },
		{ 76, ("UpdatePermanentBoosters", CallKind.V0) }, { 77, ("UpdateBiomes", CallKind.V0) }, { 78, ("CapAttackSpeeds", CallKind.V0) }, { 79, ("UpdateSunScorch", CallKind.V0) },
		{ 80, ("DoUnbreakableWallScan", CallKind.VB) }, { 81, ("UpdateMaxTurrets", CallKind.V0) }, { 82, ("UpdateMinionTarget", CallKind.V0) }, { 83, ("UpdatePet", CallKind.VI) },
		{ 84, ("UpdatePetLight", CallKind.VI) }, { 85, ("AdjustRemainingPotionSickness", CallKind.V0) }, { 86, ("UpdateDead", CallKind.V0) }, { 87, ("Ghost", CallKind.V0) },
		{ 88, ("ItemCheckWrapped", CallKind.VI) }, { 89, ("PlayerFrame", CallKind.V0) }, { 90, ("Update_NPCCollision", CallKind.V0) }, { 91, ("GrabItems", CallKind.VI) },
		{ 92, ("LookForTileInteractions", CallKind.V0) }, { 94, ("DelBuff", CallKind.VI) }, { 95, ("ClearBuff", CallKind.VI) }, { 97, ("UpdateMiscCounter", CallKind.V0) },
		{ 98, ("UpdateHairDyeDust", CallKind.V0) }, { 99, ("UpdateParticles", CallKind.V0) }, { 100, ("UpdateSocialShadow", CallKind.V0) }, { 101, ("UpdateTeleportVisuals", CallKind.V0) },
		{ 102, ("UpdateArmorLights", CallKind.V0) }, { 103, ("UpdateAdvancedShadows", CallKind.V0) }, { 104, ("ResetVisibleAccessories", CallKind.V0) }, { 105, ("DoubleJumpVisuals", CallKind.V0) },
		{ 106, ("RocketBootVisuals", CallKind.V0) }, { 107, ("WingAirVisuals", CallKind.V0) }, { 108, ("WingFrame", CallKind.VB) }, { 109, ("DoDeadCellsBeheadedParticles", CallKind.V0) },
		{ 110, ("DoDeadCellsGroundPoundEffect", CallKind.V0) }, { 111, ("Yoraiz0rEye", CallKind.V0) }, { 112, ("ShouldDrawWingsThatAreAlwaysAnimated", CallKind.BI) },
		{ 113, ("StopVanityActions", CallKind.VB) }, { 114, ("TrySpawningFaelings", CallKind.V0) }, { 115, ("UpdatePortableStoolUsage", CallKind.V0) }, { 116, ("UpdatePettingAnimal", CallKind.V0) },
		{ 117, ("UpdateFailedDismount", CallKind.V0) }, { 118, ("Update_TimerCrit", CallKind.V0) }, { 119, ("Update_SnappingStone", CallKind.V0) }, { 120, ("Update_HarpyCharm", CallKind.V0) },
		{ 121, ("Update_AdjustTileTargetForDisplayJars", CallKind.VI) }, { 122, ("Update_AmmoCycler", CallKind.V0) }, { 123, ("Update_SentryBackpack", CallKind.V0) },
		{ 124, ("Update_SnakeBand", CallKind.V0) }, { 125, ("UpdateNearbyInteractableProjectilesList", CallKind.V0) }, { 126, ("UpdateReleaseUseTile", CallKind.V0) },
		{ 127, ("ChestChangeEvents", CallKind.V0) }, { 128, ("PurgeDD2EnergyCrystals", CallKind.V0) }, { 129, ("WOFTongue", CallKind.V0) }, { 130, ("TryPortalJumping", CallKind.V0) },
		{ 131, ("ItemCheck_ManageRightClickFeatures", CallKind.V0) }, { 137, ("KeyDoubleTap", CallKind.VI) }, { 139, ("HasItem", CallKind.BI) }, { 142, ("QuickGrapple", CallKind.V0) },
		{ 143, ("QuickMount", CallKind.V0) }, { 181, ("QuickBuffCSharp", CallKind.V0) },
	};

	private static readonly Dictionary<int, Delegate> _callDelegates = new Dictionary<int, Delegate>();

	private static Type[] Parameters(CallKind kind)
	{
		switch (kind)
		{
			case CallKind.VI: case CallKind.BI: return new[] { typeof(int) };
			case CallKind.VB: return new[] { typeof(bool) };
			case CallKind.VBB: return new[] { typeof(bool), typeof(bool) };
			case CallKind.VBBF: return new[] { typeof(bool), typeof(bool), typeof(float) };
			case CallKind.VIII: case CallKind.BIII: return new[] { typeof(int), typeof(int), typeof(int) };
			case CallKind.VV: return new[] { typeof(Vector2) };
			default: return Type.EmptyTypes;
		}
	}

	private static Type DelegateType(CallKind kind)
	{
		switch (kind)
		{
			case CallKind.VI: return typeof(Action<Player, int>);
			case CallKind.VB: return typeof(Action<Player, bool>);
			case CallKind.VBB: return typeof(Action<Player, bool, bool>);
			case CallKind.VBBF: return typeof(Action<Player, bool, bool, float>);
			case CallKind.VIII: return typeof(Action<Player, int, int, int>);
			case CallKind.VV: return typeof(Action<Player, Vector2>);
			case CallKind.B0: return typeof(Func<Player, bool>);
			case CallKind.BI: return typeof(Func<Player, int, bool>);
			case CallKind.BIII: return typeof(Func<Player, int, int, int, bool>);
			default: return typeof(Action<Player>);
		}
	}

	private static Delegate CallDelegate(int id, string name, CallKind kind)
	{
		if (_callDelegates.TryGetValue(id, out Delegate d)) return d;
		Type[] parameters = Parameters(kind);
		// ShouldDrawWingsThatAreAlwaysAnimated(bool ignoreMounts) and HasItem(int) take their argument as declared.
		if (name == "ShouldDrawWingsThatAreAlwaysAnimated") parameters = new[] { typeof(bool) };
		MethodInfo method = typeof(Player).GetMethod(name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic, null, parameters, null);
		if (method == null) throw new MissingMethodException("Player", name);
		d = name == "ShouldDrawWingsThatAreAlwaysAnimated" ? Delegate.CreateDelegate(typeof(Func<Player, bool, bool>), method) : Delegate.CreateDelegate(DelegateType(kind), method);
		_callDelegates[id] = d;
		return d;
	}

	private static void SetBool(NativePlayerHostResult* result, bool value) { result->BoolValue = B(value); result->IntValue = value ? 1 : 0; }

	private static bool ExecuteCall(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int id = c.Ints[0], a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3];
		if (PlayerCallTable.TryGetValue(id, out var call))
		{
			Delegate d = CallDelegate(id, call.Name, call.Kind);
			switch (call.Kind)
			{
				case CallKind.V0: ((Action<Player>)d)(p); break;
				case CallKind.VI: ((Action<Player, int>)d)(p, a1); break;
				case CallKind.VB: ((Action<Player, bool>)d)(p, a1 != 0); break;
				case CallKind.VBB: ((Action<Player, bool, bool>)d)(p, a1 != 0, a2 != 0); break;
				case CallKind.VBBF: ((Action<Player, bool, bool, float>)d)(p, a1 != 0, a2 != 0, c.Floats[0]); break;
				case CallKind.VIII: ((Action<Player, int, int, int>)d)(p, a1, a2, a3); break;
				case CallKind.VV: ((Action<Player, Vector2>)d)(p, new Vector2(c.Floats[0], c.Floats[1])); break;
				case CallKind.B0: SetBool(result, ((Func<Player, bool>)d)(p)); break;
				case CallKind.BI:
					if (d is Func<Player, bool, bool> fb) SetBool(result, fb(p, a1 != 0));
					else SetBool(result, ((Func<Player, int, bool>)d)(p, a1));
					break;
				case CallKind.BIII: SetBool(result, ((Func<Player, int, int, int, bool>)d)(p, a1, a2, a3)); break;
			}
			// A managed method may move other entities or spawn: the next native call repacks the tables.
			InvalidateContext();
			return true;
		}
		// ABI 33: entry CALLs (1000 + entry), reflected CALLs (512..) and the item specials (147..157), PlayerItems.cs.
		if (id >= PlayerBridge.ArmorCallDoBootsFlowers && id <= PlayerBridge.ArmorCallGetMaxMusic) return ExecuteArmorSpecialCall(p, id, ref c, result);
		if (id >= PlayerBridge.BuffCallNewProjectile && id <= PlayerBridge.BuffCallSetProjectileLocalAi0) return ExecuteBuffSpecialCall(p, id, ref c, result);
		// ABI 34 gate I3: the reset CALLs 635..639 (PlayerResetCalls.cs), before the reflected range.
		if (id >= PlayerBridge.ResetCallFarPlacementEnabled && id <= PlayerBridge.ResetCallMountCheckBuff) return ExecuteResetCall(p, id, ref c, result);
		// ABI 34 gate I4: the equips CALLs 640..647 (PlayerEquipCalls.cs).
		if ((id >= PlayerBridge.EquipCallMountUpdateAfterEquips && id <= PlayerBridge.EquipCallIsAKite) || id == PlayerBridge.EquipCallTeamPlayerInfo) return ExecuteEquipCall(p, id, ref c, result, _depth - 1);
		// ABI 34 gate I5: the set CALLs 648..651 (PlayerSetCalls.cs).
		// ABI 34 gate I7: the regen CALLs 668..673 (PlayerRegenCalls.cs).
		if (id >= PlayerBridge.RegenCallSceneRead && id <= PlayerBridge.RegenCallManaStarBurst) return ExecuteRegenCall(p, id, ref c, result);
		// ABI 34 gate I9 decision 1: the torch CALLs 694..701 (PlayerTorchCalls.cs).
		if (id >= PlayerBridge.TorchCallZoneRead && id <= PlayerBridge.TorchCallFlavorSpawn) return ExecuteTorchCall(p, id, ref c, result);
		// ABI 34 gate I6b: the biome and sun scorch CALLs 661..667 (PlayerBiomeCalls.cs).
		if (id >= PlayerBridge.BiomeCallSceneRead && id <= PlayerBridge.BiomeCallVampireSunlightExposure) return ExecuteBiomeCall(p, id, ref c, result);
		// ABI 34 gate I6: the luck CALLs 652..655 (PlayerLuckCalls.cs).
		if (id == PlayerBridge.LuckCallSendLuckSync) return ExecuteLuckCall(p, id);
		if (id >= PlayerBridge.SetCallTimerCritEffects && id <= PlayerBridge.SetCallMaxTurretsBody) return ExecuteSetCall(p, id, ref c, result);
		if (id >= PlayerBridge.SetCallSolarDustBurst && id <= PlayerBridge.SetCallBeeAchievement) return ExecuteSetCall(p, id, ref c, result);
		if (id >= PlayerBridge.HarpyCallFindTargetLos && id <= PlayerBridge.HarpyCallApplyHarpyCharm) return ExecuteSetCall(p, id, ref c, result);
		// ABI 35 unit 37 (PlayerHurtCalls.cs): hurt, KillMe, KillMeForGood, KillMe_DustExplosion CALLs 720..768.
		if (id >= PlayerBridge.HurtCallFirst && id <= PlayerBridge.HurtCallLast) return ExecuteHurtCall(p, id, ref c, result);
		if (id == HurtCall.KillMeSetLostCoins || id == HurtCall.KillMeMouseItem) return ExecuteHurtCall(p, id, ref c, result);
		if (id >= HurtCall.KillMeDropTrashTurnToAir && id <= HurtCall.KillMeDropTurnRowToAir) return ExecuteHurtCall(p, id, ref c, result);
		if (id >= HurtCall.PickupSound && id <= HurtCall.PickupLucyAxe) return ExecuteHurtCall(p, id, ref c, result);
		// ABI 35 unit 38 (PlayerDodgeCalls.cs): dodges, UpdateDead, Ghost, SetOrRequestSpectating CALLs 769..783.
		if (id >= PlayerBridge.DodgeCallFirst && id <= PlayerBridge.DodgeCallLast) return ExecuteDodgeCall(p, id, ref c, result);
		// ABI 35 unit 39 (PlayerSpawnCalls.cs): spawn, its helpers and the spawn list CALLs 784..804.
		if (id >= PlayerBridge.SpawnCallFirst && id <= PlayerBridge.SpawnCallLast) return ExecuteSpawnCall(p, id, ref c, result);
		// ABI 35 unit 40 (PlayerTeleportCalls.cs): Teleport and Shellphone_Spawn CALLs 819..825.
		if (id >= PlayerBridge.TeleportCallFirst && id <= PlayerBridge.TeleportCallLast) return ExecuteTeleportCall(p, id, ref c, result);
		if (id == TeleportCall.TeleportDust) return ExecuteTeleportCall(p, id, ref c, result);
		if (id == DoubleJumpCall.DoubleJumpDust) { ExecuteDoubleJumpDust(p, ref c); return true; }
		// Step 1d part 8 (PlayerFastRunCalls.cs): the synchronous step sound (144) and the deferred dust (864).
		if (id == FastRunCall.StepSound) { FastRunStep(p); return true; }
		if (id == FastRunCall.FastRunDust) { FastRunDust(p); return true; }
		if (id == InstrumentCall.InstrumentSound) { ExecuteInstrumentSound(ref c); return true; }
		// ABI 35 unit 42 (PlayerOnHitCalls.cs): OnHit, CollideWithNPCs and ApplyDamageToNPC CALLs 827..839.
		if (id >= PlayerBridge.OnHitCallFirst && id <= PlayerBridge.OnHitCallLast) return ExecuteOnHitCall(p, id, ref c, result);
		// ABI 35 phase D audit (PlayerAuditCalls.cs): the split whole-body CALLs 842..844.
		if (id >= PlayerBridge.AuditCallFirst && id <= PlayerBridge.AuditCallLast) return ExecuteAuditCall(p, id, ref c, result);
		// ABI 42 unit 55 (PlayerMountCalls.cs): the mount effects CALL 861.
		if (id >= PlayerBridge.MountCallFirst && id <= PlayerBridge.MountCallLast) return ExecuteMountCall(p, id, ref c, result);
		if (id == SlotCall.Fx) return ExecuteSlotCall(p, ref c, result);
		if (id >= CallReflectedFirst) return ExecuteReflectedCall(p, ref c, result);
		if (id >= PlayerCall.CutTilesForItem && id <= PlayerCall.IsNotSameAsLastVisualized) return ExecuteItemSpecialCall(p, id, ref c, result);
		switch (id)
		{
			case PlayerCall.AddBuff: p.AddBuff(a1, a2, a3 != 0); return true;
			case PlayerCall.HurtByOther:
			{
				double value = p.Hurt(PlayerDeathReason.ByOther(a1), a2, a3, c.Ints[4] != 0, c.Ints[5] != 0, c.Ints[6] != 0, c.Ints[7]);
				long bits = BitConverter.DoubleToInt64Bits(value);
				result->Ints[0] = (int)(bits & 0xFFFFFFFF); result->Ints[1] = (int)(bits >> 32);
				result->FloatValue = (float)value;
				InvalidateContext(); NpcBridge.InvalidateContext();
				return true;
			}
			case PlayerCall.KillMeByOther:
			{
				double dmg = BitConverter.Int64BitsToDouble((long)(((ulong)(uint)c.Ints[5] << 32) | (uint)c.Ints[4]));
				p.KillMe(PlayerDeathReason.ByOther(a1), dmg, a2, a3 != 0);
				InvalidateContext(); NpcBridge.InvalidateContext();
				return true;
			}
			case PlayerCall.GetHurtTile:
			{
				object tile = typeof(Player).GetMethod("GetHurtTile", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public).Invoke(p, null);
				Collision.HurtTile hurt = (Collision.HurtTile)tile;
				result->Ints[0] = hurt.type; result->Ints[1] = hurt.x; result->Ints[2] = hurt.y;
				return true;
			}
			case PlayerCall.GetMinecartDamage:
			{
				object[] args = { c.Floats[0], 0, 0f };
				typeof(Player).GetMethod("GetMinecartDamage", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public).Invoke(p, args);
				result->Ints[0] = (int)args[1]; result->Floats[0] = (float)args[2];
				return true;
			}
			case PlayerCall.GetWingStats:
			{
				WingStats stats = p.GetWingStats(a1);
				result->Ints[0] = stats.FlyTime; result->Floats[0] = stats.AccRunSpeedOverride; result->Floats[1] = stats.AccRunAccelerationMult;
				result->Floats[2] = stats.HasDownHoverStats ? 1f : 0f; result->Floats[3] = stats.DownHoverSpeedOverride; result->Floats[4] = stats.DownHoverAccelerationMult;
				return true;
			}
			case PlayerCall.ApplyDamageToNpc:
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return false;
				p.ApplyDamageToNPC(Main.npc[a1], a2, c.Floats[0], a3, c.Ints[4] != 0, null, c.Ints[5]);
				InvalidateContext(); NpcBridge.InvalidateContext();
				return true;
			case PlayerCall.CanNpcBeHit:
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return false;
				SetBool(result, p.CanNPCBeHitByPlayerOrPlayerProjectile(Main.npc[a1]));
				return true;
			case PlayerCall.KeyHoldDown: p.KeyHoldDown(a1, a2); return true;
			case PlayerCall.TryConsumingTimerCrit:
			{
				bool crit = c.Ints[5] != 0;
				p.TryConsumingTimerCrit(new Rectangle(a1, a2, a3, c.Ints[4]), ref crit);
				SetBool(result, crit);
				return true;
			}
			case PlayerCall.MakeFloorDust:
				typeof(Player).GetMethod("MakeFloorDust", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public).Invoke(p, new object[] { a1 != 0, a2, a3, c.Ints[4], c.Ints[5] });
				return true;
			case PlayerCall.MountTryDismount: SetBool(result, p.mount.TryDismount(p)); return true;
			case PlayerCall.MountDismount: p.mount.Dismount(p, a1 != 0); return true;
			case PlayerCall.MountFlight: SetBool(result, p.mount.Flight()); return true;
			case PlayerCall.MountHover: SetBool(result, p.mount.Hover(p)); return true;
			case PlayerCall.MountFatigueRecovery: p.mount.FatigueRecovery(); return true;
			case PlayerCall.MountAbilityRecovery: p.mount.AbilityRecovery(); return true;
			case PlayerCall.MountUpdateEffects: p.mount.UpdateEffects(p); return true;
			case PlayerCall.MountUseDrill: p.mount.UseDrill(p); return true;
			case PlayerCall.MountUpdateDrill: p.mount.UpdateDrill(p, a1 != 0, a2 != 0); return true;
			case PlayerCall.MountTryEarlyDismount: p.mount.TryEarlyDismount(p); return true;
			case PlayerCall.MountResetFlightTime: p.mount.ResetFlightTime(p); return true;
			case PlayerCall.MountSetMount: p.mount.SetMount(a1, p); return true;
			case PlayerCall.SittingUpdate: p.sitting.UpdateSitting(p); return true;
			case PlayerCall.SleepingUpdate: p.sleeping.UpdateState(p); return true;
			case PlayerCall.EyeHelperUpdate: p.eyeHelper.Update(p); return true;
			case PlayerCall.TagEffectStackUpdate: p.TagEffectStack.Update(); return true;
			case PlayerCall.IntentionGuesserUpdate: p.IntentionGuesser.Update(p); return true;
			case PlayerCall.ShimmerUnstuckHelperUpdate: p.shimmerUnstuckHelper.Update(p); return true;
			case PlayerCall.PressurePlateUpdate: PressurePlateHelper.UpdatePlayerPosition(p); return true;
			case PlayerCall.LockOnHelperUpdate: LockOnHelper.Update(); return true;
			case PlayerCall.DontStarveDarkness: DontStarveDarknessDamageDealer.Update(p); return true;
			case PlayerCall.SelfTestNop: result->IntValue = a1 + 1; return true;
			default: return false;
		}
	}
}
