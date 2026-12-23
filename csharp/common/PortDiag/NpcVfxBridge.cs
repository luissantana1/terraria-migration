using System;
using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.GameContent.Drawing;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10b-10c and 10b-10d: `NPC.UpdateNPC_BuffApplyVFX`, `UpdateNPC_TeleportVisuals`, `UpdateNPC_CritterSounds`, `UpdateNPC_CastLights`,
// `IdleSounds`, `UpdateAltTexture` and `NPCLoot` run natively (`terraria_rs` `npc_vfx`). The decisions, the math and every `Main.rand` draw are
// native; the dust, gore and NPC operations are NpcHitBridge's, and the calls added here (codes from 100) are the lights, the particles,
// `GetShimmered` and the loot helpers. The rewriter mode `npc-vfx-native` puts the call first in each method. With RUST_LIVE off, or when the
// library or the layout check fails, the managed bodies run unchanged. A managed exception inside an op stops the native body and is rethrown.
[StructLayout(LayoutKind.Sequential)]
internal struct NpcVfxCtx
{
	public int Buffs, Flags;
	public float ShimmerTransparency, TeleportTime;
	public int TeleportStyle, LastPortalColorIndex;
	public float NetOffsetX, NetOffsetY;
	public int TownNpcVariationIndex, MouseTextColor, MoonPhase;
	public float StatueRarity;
	public double Time, WorldSurface, VisualTime;
}

internal static unsafe class NpcVfxBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_npc_vfx_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_npc_vfx(int which, NpcHitCtx* npc, NpcVfxCtx* ctx, IntPtr host);

	private const int THREW = int.MinValue;
	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static NpcHitBridge.HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	internal static long Calls;

	/// True when the methods may run natively: RUST_LIVE=1, the library loads and the layouts agree.
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_npc_vfx_layout(), here = Marshal.SizeOf<NpcHitCtx>() << 16 | Marshal.SizeOf<NpcVfxCtx>();
				if (size != here) { Console.WriteLine("[NPC-VFX] layout mismatch (native " + size + ", managed " + here + "); the NPC effects stay managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[NPC-VFX] NPC buff effects, lights, teleport effects, sounds, alt texture and NPCLoot run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[NPC-VFX] native NPC effects unavailable, they stay managed: " + e.Message);
				return false;
			}
		}
	}

	/// For the smoke comparison: the managed bodies from now on.
	internal static void Off() { _ready = 0; }

	private static float F(int bits) => *(float*)&bits;
	private static int B(float f) => *(int*)&f;

	private static int Buffs(NPC n) =>
		(n.markedByEelWhip ? 1 : 0) | (n.blueLightning ? 1 << 1 : 0) | (n.redLightning ? 1 << 2 : 0) | (n.markedByScytheWhip ? 1 << 3 : 0)
		| (n.poisoned ? 1 << 4 : 0) | (n.venom ? 1 << 5 : 0) | (n.chlorophyteSpore ? 1 << 6 : 0) | (n.potentAcid ? 1 << 7 : 0)
		| (n.bleeding || n.hemorrhage ? 1 << 8 : 0) | (n.shadowFlame ? 1 << 9 : 0) | (n.onFire ? 1 << 10 : 0) | (n.onFire3 ? 1 << 11 : 0)
		| (n.daybreak ? 1 << 12 : 0) | (n.betsysCurse ? 1 << 13 : 0) | (n.oiled ? 1 << 14 : 0) | (n.dryadWard ? 1 << 15 : 0)
		| (n.dryadBane ? 1 << 16 : 0) | (n.loveStruck ? 1 << 17 : 0) | (n.stinky ? 1 << 18 : 0) | (n.dripping ? 1 << 19 : 0)
		| (n.tipsy ? 1 << 20 : 0) | (n.drippingSlime ? 1 << 21 : 0) | (n.drippingSparkleSlime ? 1 << 22 : 0) | (n.onFrostBurn ? 1 << 23 : 0)
		| (n.onFrostBurn2 ? 1 << 24 : 0) | (n.onFire2 ? 1 << 25 : 0);

	private static int LootFlags(NPC n)
	{
		bool known = n.type >= 0 && n.type < NPCID.Sets.NoEarlymodeLootWhenSpawnedFromStatue.Length;
		return (n.SpawnedFromStatue ? 1 << 8 : 0) | (known && NPCID.Sets.NoEarlymodeLootWhenSpawnedFromStatue[n.type] ? 1 << 9 : 0) | (Main.hardMode ? 1 << 10 : 0)
			| (Main.isThereAWorldSurface ? 1 << 11 : 0) | (NPC.downedBoss3 ? 1 << 12 : 0) | (Main.onlyShimmerOceanWorlds ? 1 << 13 : 0)
			| (NPC.downedMechBoss1 && NPC.downedMechBoss2 && NPC.downedMechBoss3 ? 1 << 14 : 0) | (Terraria.GameContent.SpecialSeedFeatures.Mechdusa ? 1 << 15 : 0)
			| (WorldGen.Skyblock.noAltars ? 1 << 16 : 0) | (WorldGen.Skyblock.noDungeon ? 1 << 17 : 0) | (WorldGen.Skyblock.noHellforge ? 1 << 18 : 0)
			| (WorldGen.Skyblock.noTemple ? 1 << 19 : 0) | (WorldGen.Skyblock.lowTiles ? 1 << 20 : 0);
	}

	private static void Pack(NPC n, int which, NpcVfxCtx* c)
	{
		*c = default;
		if (which == 0) c->Buffs = Buffs(n);
		c->Flags = (n.canDisplayBuffs ? 1 : 0) | (n.shimmering ? 2 : 0) | (n.justHit ? 4 : 0) | (n.buffImmune[353] ? 8 : 0) | (Main.dayTime ? 16 : 0)
			| (Main.bloodMoon ? 32 : 0) | (n.ForcePartyHatOn ? 128 : 0);
		if (which == 5 && Terraria.GameContent.Events.BirthdayParty.PartyIsUp) c->Flags |= 64;
		if (which == 6)
		{
			c->Flags |= LootFlags(n);
			c->StatueRarity = n.type >= 0 && n.type < NPCID.Sets.StatueSpawnedDropRarity.Length ? NPCID.Sets.StatueSpawnedDropRarity[n.type] : -1f;
		}
		c->ShimmerTransparency = n.shimmerTransparency; c->TeleportTime = n.teleportTime; c->TeleportStyle = n.teleportStyle;
		c->LastPortalColorIndex = n.lastPortalColorIndex; c->NetOffsetX = n.netOffset.X; c->NetOffsetY = n.netOffset.Y;
		c->TownNpcVariationIndex = n.townNpcVariationIndex; c->MouseTextColor = Main.mouseTextColor; c->MoonPhase = Main.moonPhase;
		c->Time = Main.time; c->WorldSurface = Main.worldSurface; c->VisualTime = Main.timeForVisualEffects;
	}

	private static T Bind<T>(string name, params Type[] args) where T : class =>
		(T)(object)Delegate.CreateDelegate(typeof(T), typeof(NPC).GetMethod(name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic, null, args, null));

	// NPC's private helpers, bound once.
	private static class Private
	{
		public static readonly Action<NPC> GetShimmered = Bind<Action<NPC>>("GetShimmered"), CountKillForAchievements = Bind<Action<NPC>>("CountKillForAchievements"),
			CountKillForBanners = Bind<Action<NPC>>("CountKillForBannersAndDropThem"), DropAltar = Bind<Action<NPC>>("NPCLoot_DropAltar"),
			DropDungeon = Bind<Action<NPC>>("NPCLoot_DropDungeonStuff"), DropHellforge = Bind<Action<NPC>>("NPCLoot_DropHellforge"),
			DropLihzahrd = Bind<Action<NPC>>("NPCLoot_DropLihzahrdStuff"), DropTempleTraps = Bind<Action<NPC>>("NPCLoot_DropTempleTraps");
		public static readonly Action<NPC, Player> BeforeLoot = Bind<Action<NPC, Player>>("DoDeathEvents_BeforeLoot", typeof(Player)), DropItems = Bind<Action<NPC, Player>>("NPCLoot_DropItems", typeof(Player)),
			DeathEvents = Bind<Action<NPC, Player>>("DoDeathEvents", typeof(Player)), DropMoney = Bind<Action<NPC, Player>>("NPCLoot_DropMoney", typeof(Player)),
			DropHeals = Bind<Action<NPC, Player>>("NPCLoot_DropHeals", typeof(Player));
	}

	private static int Loot(NPC n, int what, Player closest)
	{
		switch (what)
		{
		case 0: Private.CountKillForAchievements(n); return 0;
		case 1: return n.GetWereThereAnyInteractions() ? 1 : 0;
		case 2: return n.IsNPCValidForBestiaryKillCredit() ? 1 : 0;
		case 3: Main.BestiaryTracker.Kills.RegisterKill(n); return 0;
		case 4: Private.CountKillForBanners(n); return 0;
		case 5: return n.AnyInteractions() ? 1 : 0;
		case 6: Private.BeforeLoot(n, closest); return 0;
		case 7: Private.DropItems(n, closest); return 0;
		case 8: Private.DeathEvents(n, closest); return 0;
		case 9: Terraria.GameContent.Achievements.AchievementsHelper.NotifyProgressionEvent(31); return 0;
		case 10: Terraria.Chat.ChatHelper.BroadcastChatMessage(Terraria.Localization.NetworkText.FromKey(Lang.misc[32].Key), Terraria.Chat.ChatColors.World); return 0;
		case 11: Private.DropAltar(n); return 0;
		case 12: Private.DropDungeon(n); return 0;
		case 13: Private.DropHellforge(n); return 0;
		case 14: Private.DropLihzahrd(n); return 0;
		case 15: Private.DropTempleTraps(n); return 0;
		case 16: Private.DropMoney(n, closest); return 0;
		case 17: Private.DropHeals(n, closest); return 0;
		default: throw new InvalidOperationException("npc vfx: unknown loot call " + what);
		}
	}

	private static int CallWith(int code, int* x)
	{
		NPC n = NpcHitBridge._npc;
		switch (code)
		{
		case 100: Lighting.AddLight(x[0], x[1], F(x[2]), F(x[3]), F(x[4])); return 0;
		case 101: Lighting.AddLight(new Vector2(F(x[0]), F(x[1])), F(x[2]), F(x[3]), F(x[4])); return 0;
		case 102: return (int)Lighting.GetColor(x[0], x[1]).PackedValue;
		case 103:
			ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, x[0] == 0 ? ParticleOrchestraType.BlueLightningSmall : x[0] == 1 ? ParticleOrchestraType.RedLightningSmall : ParticleOrchestraType.BlackLightningSmall, new ParticleOrchestraSettings
			{
				MovementVector = new Vector2(F(x[1]), F(x[2])),
				PositionInWorld = new Vector2(F(x[3]), F(x[4])),
				UniqueInfoPiece = x[5]
			});
			return 0;
		case 104: Private.GetShimmered(n); return 0;
		case 105: Main.dust[x[0]].customData = 0; return 0;
		case 106: Main.gore[x[0]].sticky = false; return 0;
		case 107: n.shimmerTransparency = F(x[0]); return 0;
		case 108: x[0] = B(n.netOffset.X); x[1] = B(n.netOffset.Y); return B(n.shimmerTransparency);
		case 109: n.teleportTime = F(x[0]); return 0;
		case 110: n.altTexture = x[0]; return 0;
		case 111: return Player.FindClosest(n.position, n.width, n.height);
		case 112: return LootFlags(n);
		case 113: return NPC.AnyNPCs(x[0]) ? 1 : 0;
		case 114: return Loot(n, x[0], Main.player[x[1]]);
		default: throw new InvalidOperationException("npc vfx: unknown call " + code);
		}
	}

	private static int Op(int op, int a, int b, int* args)
	{
		try
		{
			int v = op == 41 && a >= 100 ? CallWith(a, args) : NpcHitBridge.Op2(op, a, b, args);
			if (op != 30) args[14] = v;
			return 0;
		}
		catch (Exception e)
		{
			NpcHitBridge._pending = e;
			return THREW;
		}
	}

	private static bool Run(NPC n, int which)
	{
		NpcHitCtx h; NpcVfxCtx c;
		NpcHitBridge.Pack(n, &h);
		Pack(n, which, &c);
		NPC sn = NpcHitBridge._npc; Exception se = NpcHitBridge._pending;
		NpcHitBridge._npc = n; NpcHitBridge._pending = null;
		int status;
		Exception e;
		try
		{
			status = trs_npc_vfx(which, &h, &c, _opPtr);
			e = NpcHitBridge._pending;
		}
		finally
		{
			NpcHitBridge._npc = sn; NpcHitBridge._pending = se;
		}
		Calls++;
		if (status == 2 && e != null) ExceptionDispatchInfo.Capture(e).Throw();
		if (status == 1) { Console.WriteLine("[NPC-VFX] native call refused; managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[NPC-VFX] native call failed (method " + which + ", status " + status + "); the NPC effects stay managed from now on"); _ready = 0; return false; }
		return true;
	}

	// Each true when the native body ran.
	public static bool BuffApplyVfx(NPC n) => Run(n, 0);
	public static bool TeleportVisuals(NPC n) => Run(n, 1);
	public static bool CritterSounds(NPC n) => Run(n, 2);
	public static bool CastLights(NPC n) => Run(n, 3);
	public static bool IdleSounds(NPC n) => Run(n, 4);
	public static bool UpdateAltTexture(NPC n) => Run(n, 5);
	public static bool NpcLoot(NPC n) => Run(n, 6);
}
