using System;
using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.GameContent.Creative;
using Terraria.GameContent.Events;

namespace Terraria.PortDiag;

// Plan 72, 10b-4a part 1: `Main.UpdateTime` runs natively (`terraria_rs` `sim/world_time.rs`) when RUST_LIVE=1. The rewriter mode
// `world-time-native` makes the first statement of `Main.UpdateTime` call `TryNative()`; with RUST_LIVE off, or when the native
// library or the layout check fails, the managed body runs as before (the compare baseline). The record carries the world values;
// every other system is one host operation (`Op`), run on the world after the record is copied in and copied back after it.
// `Main.rand` is drawn here (op 20), so vanilla's single stream and its order hold (plan 72 Q13).
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct WorldTimeRecord
{
	public double Time, SlimeRainTime, WorldSurface;
	public float CloudBgActive, MaxRaining, OldMaxRaining;
	public int DayRate, NumClouds, LadyBugRainBoost, RainTime, MoonLordCountdown, SpawnHardBoss, SpawnTileY, NetMode;
	public int DayTime, PumpkinMoon, SnowMoon, BloodMoon, Eclipse, Raining, SlimeRain, RemixWorld, GameMenu, DedServ;
	public int TaxCollector, TravelNpc, SpawnEye, HardMode, ExpertMode, DownedSlimeKing, DownedDeerclops, SkyblockLowTiles, TileBlockLight718;
	// Part 2 (StartDay, StartNight).
	public int MoonPhase, MoondialCooldown, SundialCooldown, InvasionDelay, InvasionType, AltarCount, PrioritizedTownNpcType, CheckForSpawns;
	public int FastForwardToDusk, FastForwardToDawn, SpawnMeteor, DownedBoss1, DownedBoss2, NoAltars, DownedMechBoss1, DownedMechBoss2, DownedMechBoss3;
	public int GetGoodWorld, TenthAnniversaryWorld, DrunkWorld, Crimson, ShadowOrbSmashed, DownedGoblins, DownedPirates;
	// 10b-4b: the town NPC counts of the scan, by vanilla's local number (num2 .. num40).
	public fixed int TownCounts[42];
}

internal static unsafe class WorldTimeBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, WorldTimeRecord* r);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_world_time_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_world_update_time(WorldTimeRecord* record, IntPtr host);

	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	private static MethodInfo _slimeRainWarning, _meteorFall, _spawnTownNpcs, _moonScore, _moonSeasons;
	private static long _ticks;
	private static Exception _pending; // an exception of a host operation, rethrown once the native call has returned

	private static bool Ready()
	{
		if (_ready >= 0) return _ready == 1;
		_ready = 0;
		if (!PortDiagEnv.RustLive) return false;
		try
		{
			int size = trs_world_time_layout();
			if (size != Marshal.SizeOf<WorldTimeRecord>()) { Console.WriteLine("[WORLD-TIME] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<WorldTimeRecord>() + "); UpdateTime stays managed"); return false; }
			BindingFlags f = BindingFlags.NonPublic | BindingFlags.Static;
			_slimeRainWarning = typeof(Main).GetMethod("UpdateSlimeRainWarning", f);
			_meteorFall = typeof(Main).GetMethod("HandleMeteorFall", f);
			_spawnTownNpcs = typeof(Main).GetMethod("UpdateTime_SpawnTownNPCs", f);
			_moonScore = typeof(Main).GetMethod("CheckForMoonEventsScoreDisplay", f | BindingFlags.Public);
			_moonSeasons = typeof(Main).GetMethod("CheckForMoonEventsStartingTemporarySeasons", f | BindingFlags.Public);
			if (_moonScore == null || _moonSeasons == null) { Console.WriteLine("[WORLD-TIME] a StartDay callee is missing; UpdateTime stays managed"); return false; }
			if (_slimeRainWarning == null || _meteorFall == null || _spawnTownNpcs == null) { Console.WriteLine("[WORLD-TIME] a private UpdateTime callee is missing; UpdateTime stays managed"); return false; }
			_op = Op;
			_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
			_ready = 1;
			Console.WriteLine("[WORLD-TIME] UpdateTime runs natively (record " + size + " bytes)");
			return true;
		}
		catch (Exception e)
		{
			Console.WriteLine("[WORLD-TIME] native UpdateTime unavailable, stays managed: " + e.Message);
			return false;
		}
	}

	/// The `Main.UpdateTime` hook: true when the native body ran (the managed body is then skipped).
	public static bool TryNative()
	{
		if (!Ready()) return false;
		WorldTimeRecord r = default;
		Pack(&r);
		_pending = null;
		int status = trs_world_update_time(&r, _opPtr);
		if (_pending != null)
		{
			// A managed callee threw: the native body went on with the answer 0; rethrow it as the managed UpdateTime would have
			// (the world holds what the native body wrote, as vanilla's would up to the throw).
			Unpack(&r);
			Exception e = _pending;
			_pending = null;
			throw new InvalidOperationException("native UpdateTime: a host operation threw", e);
		}
		if (status != 0)
		{
			// The record is copied in before every host operation, so a failure part-way leaves the world as far as the native body
			// got; stop the native path rather than run the managed body a second time on top of it.
			Console.WriteLine("[WORLD-TIME] native UpdateTime failed (status " + status + ") at tick " + _ticks + "; UpdateTime stays managed from the next tick");
			_ready = 0;
			Unpack(&r);
			return true;
		}
		Unpack(&r);
		_ticks++;
		return true;
	}

	private static int B(bool v) => v ? 1 : 0;

	private static void Pack(WorldTimeRecord* r)
	{
		r->Time = Main.time; r->SlimeRainTime = Main.slimeRainTime; r->WorldSurface = Main.worldSurface;
		r->CloudBgActive = Main.cloudBGActive; r->MaxRaining = Main.maxRaining; r->OldMaxRaining = Main.oldMaxRaining;
		r->DayRate = Main.dayRate; r->NumClouds = Main.numClouds; r->LadyBugRainBoost = Main.ladyBugRainBoost; r->RainTime = Main.rainTime;
		r->MoonLordCountdown = NPC.MoonLordCountdown; r->SpawnHardBoss = WorldGen.spawnHardBoss; r->SpawnTileY = Main.spawnTileY; r->NetMode = Main.netMode;
		r->DayTime = B(Main.dayTime); r->PumpkinMoon = B(Main.pumpkinMoon); r->SnowMoon = B(Main.snowMoon); r->BloodMoon = B(Main.bloodMoon);
		r->Eclipse = B(Main.eclipse); r->Raining = B(Main.raining); r->SlimeRain = B(Main.slimeRain); r->RemixWorld = B(Main.remixWorld);
		r->GameMenu = B(Main.gameMenu); r->DedServ = B(Main.dedServ); r->TaxCollector = B(NPC.taxCollector); r->TravelNpc = B(NPC.travelNPC);
		r->SpawnEye = B(WorldGen.spawnEye); r->HardMode = B(Main.hardMode); r->ExpertMode = B(Main.expertMode);
		r->DownedSlimeKing = B(NPC.downedSlimeKing); r->DownedDeerclops = B(NPC.downedDeerclops); r->SkyblockLowTiles = B(WorldGen.Skyblock.lowTiles);
		r->TileBlockLight718 = B(Main.tileBlockLight[718]);
		r->MoonPhase = Main.moonPhase; r->MoondialCooldown = Main.moondialCooldown; r->SundialCooldown = Main.sundialCooldown;
		r->InvasionDelay = Main.invasionDelay; r->InvasionType = Main.invasionType; r->AltarCount = WorldGen.altarCount;
		r->PrioritizedTownNpcType = WorldGen.prioritizedTownNPCType; r->CheckForSpawns = Main.checkForSpawns;
		r->FastForwardToDusk = B(Main.fastForwardTimeToDusk); r->FastForwardToDawn = B(Main.fastForwardTimeToDawn); r->SpawnMeteor = B(WorldGen.spawnMeteor);
		r->DownedBoss1 = B(NPC.downedBoss1); r->DownedBoss2 = B(NPC.downedBoss2); r->NoAltars = B(WorldGen.Skyblock.noAltars);
		r->DownedMechBoss1 = B(NPC.downedMechBoss1); r->DownedMechBoss2 = B(NPC.downedMechBoss2); r->DownedMechBoss3 = B(NPC.downedMechBoss3);
		r->GetGoodWorld = B(Main.getGoodWorld); r->TenthAnniversaryWorld = B(Main.tenthAnniversaryWorld); r->DrunkWorld = B(Main.drunkWorld);
		r->Crimson = B(WorldGen.crimson); r->ShadowOrbSmashed = B(WorldGen.shadowOrbSmashed); r->DownedGoblins = B(NPC.downedGoblins); r->DownedPirates = B(NPC.downedPirates);
	}

	/// Writes back the values UpdateTime and its callees can change (the read-only inputs are not written).
	private static void Unpack(WorldTimeRecord* r)
	{
		Main.time = r->Time; Main.slimeRainTime = r->SlimeRainTime;
		Main.cloudBGActive = r->CloudBgActive; Main.maxRaining = r->MaxRaining; Main.oldMaxRaining = r->OldMaxRaining;
		Main.dayRate = r->DayRate; Main.numClouds = r->NumClouds; Main.ladyBugRainBoost = r->LadyBugRainBoost; Main.rainTime = r->RainTime;
		NPC.MoonLordCountdown = r->MoonLordCountdown; WorldGen.spawnHardBoss = r->SpawnHardBoss;
		Main.dayTime = r->DayTime != 0; Main.pumpkinMoon = r->PumpkinMoon != 0; Main.snowMoon = r->SnowMoon != 0; Main.bloodMoon = r->BloodMoon != 0;
		Main.eclipse = r->Eclipse != 0; Main.raining = r->Raining != 0; Main.slimeRain = r->SlimeRain != 0;
		NPC.taxCollector = r->TaxCollector != 0; NPC.travelNPC = r->TravelNpc != 0; WorldGen.spawnEye = r->SpawnEye != 0;
		Main.tileBlockLight[718] = r->TileBlockLight718 != 0;
		Main.moonPhase = r->MoonPhase; Main.moondialCooldown = r->MoondialCooldown; Main.sundialCooldown = r->SundialCooldown;
		Main.invasionDelay = r->InvasionDelay; WorldGen.prioritizedTownNPCType = r->PrioritizedTownNpcType; Main.checkForSpawns = r->CheckForSpawns;
		Main.fastForwardTimeToDusk = r->FastForwardToDusk != 0; Main.fastForwardTimeToDawn = r->FastForwardToDawn != 0; WorldGen.spawnMeteor = r->SpawnMeteor != 0;
		WorldGen.crimson = r->Crimson != 0;
	}

	private static bool SpawnPlayerOk(Player p) => p.active && !p.dead && ((double)p.position.Y < Main.worldSurface * 16.0 || (double)Main.spawnTileY > Main.worldSurface) && NPC.Spawner.CanSpawnEnemiesNear(p);

	private static int Op(int op, int a, int b, WorldTimeRecord* r)
	{
		if (_pending != null) return 0;
		try { return OpInner(op, a, b, r); }
		catch (Exception e) { _pending = e; return 0; }
	}

	private static int OpInner(int op, int a, int b, WorldTimeRecord* r)
	{
		Unpack(r);
		int result = 0;
		switch (op)
		{
			case 1: result = B(LanternNight.LanternsUp); break;
			case 2: result = B(LanternNight.NextNightIsLanternNight); break;
			case 3: result = B(CreativePowerManager.Instance.GetPower<CreativePowers.FreezeRainPower>().Enabled); break;
			case 4: for (int i = 0; i < 255; i++) if (Main.player[i].active && Main.player[i].statLifeMax >= 120) { result = 1; break; } break;
			case 5: result = B(NPC.BusyWithAnyInvasionOfSorts()); break;
			case 6: result = B(Main.AnyPlayerReadyToFightKingSlime()); break;
			case 7: result = B(Main.IsFastForwardingTime()); break;
			case 8: result = WorldGen.GetWorldUpdateRate(); break;
			case 9: for (int j = 0; j < Main.maxNPCs; j++) if (Main.npc[j].active && Main.npc[j].townNPC && Main.npc[j].type != 37 && Main.npc[j].type != 453) result++; break;
			case 10: for (int l = 0; l < Main.maxNPCs; l++) if (Main.npc[l].active && Main.npc[l].boss) result = 1; break;
			case 11: result = -1; for (int k = 0; k < 255; k++) if (SpawnPlayerOk(Main.player[k])) { result = k; break; } break;
			case 12:
				result = -1;
				for (int n = 0; n < 255; n++)
				{
					Player player = Main.player[n];
					if (player.active && !player.dead && !((double)player.position.Y >= Main.worldSurface * 16.0) && player.ZoneSnow && player.townNPCs <= 0 && (player.statLifeMax2 >= 200 || player.statDefense >= 9) && NPC.Spawner.CanSpawnEnemiesNear(Main.player[n]) && !NPC.AnyDanger()) { result = n; break; }
				}
				break;
			case 13: result = B(Main.ShouldNormalEventsBeAbleToStart()); break;
			case 14: result = B(SpecialSeedFeatures.Mechdusa); break;
			case 15: result = Player.FindClosest(new Vector2(Main.maxTilesX / 2, (float)Main.worldSurface / 2f) * 16f, 0, 0); break;
			case 20: result = Main.rand.Next(a); break;
			case 30: Main.StopSlimeRain(); break;
			case 31: Main.StopRain(); break;
			case 32: Main.ChangeRain(); break;
			case 33: Main.StartRain(); break;
			case 34: Main.StartSlimeRain(); break;
			case 35: NetMessage.SendData(7); break;
			case 36: Main.UpdateTimeRate(); break;
			case 37:
				CultistRitual.UpdateTime(); BirthdayParty.UpdateTime(); LanternNight.UpdateTime(); Sandstorm.UpdateTime(); DD2Event.UpdateTime();
				CreditsRollEvent.UpdateTime(); WorldGen.mysticLogsEvent.UpdateTime(); Main.PylonSystem.Update();
				break;
			case 38:
				if (NPC.MoonLordCountdown > 0)
				{
					float num5 = MathHelper.Clamp((float)Math.Sin((float)NPC.MoonLordCountdown / 60f * 0.5f) * 2f, 0f, 1f);
					num5 *= 0.75f - 0.5f * ((float)NPC.MoonLordCountdown / (float)NPC.MaxMoonLordCountdown);
					if (!Terraria.Graphics.Effects.Filters.Scene["MoonLordShake"].IsActive()) Terraria.Graphics.Effects.Filters.Scene.Activate("MoonLordShake", Main.player[Main.myPlayer].position);
					Terraria.Graphics.Effects.Filters.Scene["MoonLordShake"].GetShader().UseIntensity(num5);
				}
				else if (Terraria.Graphics.Effects.Filters.Scene["MoonLordShake"].IsActive()) Terraria.Graphics.Effects.Filters.Scene.Deactivate("MoonLordShake");
				break;
			case 39: NPC.SpawnOnPlayer(a, b); break;
			case 40:
				Main.player[Main.myPlayer].taxTimer += Main.dayRate;
				if (Main.player[Main.myPlayer].taxTimer >= Player.taxRate) { Main.player[Main.myPlayer].taxTimer -= Player.taxRate; Main.player[Main.myPlayer].CollectTaxes(); }
				break;
			case 41: _slimeRainWarning.Invoke(null, null); break;
			case 42: WorldGen.UnspawnTravelNPC(); break;
			case 43: WorldGen.SpawnTravelNPC(); break;
			case 44: WorldGen.UnspawnHomelessNPC(); break;
			case 45: WorldGen.SpawnHomelessNPC(); break;
			case 46: NPC.SpawnMechQueen(a); break;
			case 47: Main.stopMoonEvent(); break;
			case 48: _meteorFall.Invoke(null, null); break;
			case 49: { bool stop = a != 0; Main.UpdateTime_StartDay(ref stop); result = B(stop); break; }
			case 50: { bool stop = a != 0; Main.UpdateTime_StartNight(ref stop); result = B(stop); break; }
			case 51: _spawnTownNpcs.Invoke(null, null); break;
			case 16: result = B(SpecialSeedFeatures.BossesKeepSpawning); break;
			case 17: for (int i = 0; i < 255; i++) if (Main.player[i].active && Main.player[i].statLifeMax >= 200 && Main.player[i].statDefense > 10) { result = 1; break; } break;
			case 18: for (int j = 0; j < Main.maxNPCs; j++) if (Main.npc[j].active && Main.npc[j].townNPC) result++; break;
			case 19: result = B(DD2Event.Ongoing); break;
			case 21: result = B(NPC.downedMechBossAny); break;
			case 22: for (int m = 0; m < 255; m++) if (Main.player[m].active && Main.player[m].statLifeMax > 120) { result = 1; break; } break;
			case 52:
				NPC.ResetBadgerHatTime(); NPC.freeCake = false; Star.NightSetup(); NPC.setFireFlyChance(); BirthdayParty.CheckNight(); LanternNight.CheckNight();
				WorldGen.mysticLogsEvent.StartNight();
				break;
			case 53: Terraria.GameContent.Achievements.AchievementsHelper.NotifyProgressionEvent(a); break;
			case 54: Terraria.Chat.ChatHelper.BroadcastChatMessage(Lang.misc[a].ToNetworkText(), Terraria.Chat.ChatColors.World); break;
			case 55: WorldGen.ResetTreeShakes(); break;
			case 56: Main.AnglerQuestSwap(); BirthdayParty.CheckMorning(); LanternNight.CheckMorning(); break;
			case 57: _moonScore.Invoke(null, null); _moonSeasons.Invoke(null, null); Main.checkXMas(); Main.checkHalloween(); Main.stopMoonEvent(); break;
			case 58: Main.StartInvasion(a); break;
			case 23:
				result = Bits(NPC.SpawnAllowed_Merchant(), NPC.SpawnAllowed_ArmsDealer(), NPC.SpawnAllowed_Nurse(), NPC.SpawnAllowed_DyeTrader(), NPC.SpawnAllowed_Demolitionist(),
					Main.GetBestiaryProgressReport().CompletionPercent >= 0.1f, NPC.downedBoss3, Main.dungeonX >= 0 && Main.dungeonY >= 0, NPC.unlockedPartyGirlSpawn,
					BirthdayParty.GenuineParty, NPC.unlockedSlimeGreenSpawn, Main.infectedSeed, NPC.downedBoss1, NPC.downedBoss2, NPC.savedStylist, NPC.savedAngler,
					NPC.savedGoblin, NPC.savedTaxCollector, NPC.savedWizard, NPC.savedMech, NPC.downedFrost, Main.xMas, NPC.downedMechBossAny, NPC.downedQueenBee,
					NPC.downedPirates, NPC.downedPlantBoss, NPC.savedBartender, NPC.savedGolfer, Main.vampireSeed, NPC.boughtCat, NPC.boughtDog);
				break;
			case 24:
				result = Bits(NPC.boughtBunny, NPC.unlockedSlimeBlueSpawn, NPC.unlockedSlimeOldSpawn, NPC.unlockedSlimePurpleSpawn, NPC.unlockedSlimeRainbowSpawn,
					NPC.unlockedSlimeRedSpawn, NPC.unlockedSlimeYellowSpawn, NPC.unlockedSlimeCopperSpawn, NPC.unlockedPrincessSpawn);
				break;
			case 59: for (int j = 0; j < Terraria.ID.NPCID.Count; j++) Main.townNPCCanSpawn[j] = false; break;
			case 60:
				Array.Clear(TownCounts, 0, TownCounts.Length);
				for (int k = 0; k < Main.maxNPCs; k++)
				{
					NPC n = Main.npc[k];
					if (!n.active || !n.townNPC) continue;
					if (n.type != 368 && n.type != 37 && n.type != 453 && !n.homeless) WorldGen.QuickFindHome(k);
					int at = Array.IndexOf(TownTypes, n.type);
					if (at >= 0) TownCounts[TownSlots[at]]++;
					TownCounts[40]++;
				}
				break;
			case 61:
			{
				int num41 = NPC.NewNPC(NPC.GetSpawnSourceForTownSpawn(), Main.dungeonX * 16 + 8, Main.dungeonY * 16, 37);
				Main.npc[num41].homeless = false; Main.npc[num41].homeTileX = Main.dungeonX; Main.npc[num41].homeTileY = Main.dungeonY;
				break;
			}
			case 62: Main.townNPCCanSpawn[a] = true; break;
		}
		Pack(r);
		if (op == 60) for (int i = 0; i < 42; i++) r->TownCounts[i] = TownCounts[i];
		return result;
	}

	// SpawnTownNPCs' counted types (Main.cs 67112-67236) and the local number each one counts into; every town NPC also counts into 40.
	private static readonly int[] TownTypes = { 37, 17, 18, 19, 20, 22, 38, 54, 107, 108, 124, 142, 160, 178, 207, 208, 209, 227, 228, 229, 353, 369, 441, 550, 588, 633, 637, 638, 656, 670, 678, 679, 680, 681, 682, 683, 684, 663 };
	private static readonly int[] TownSlots = { 7, 2, 3, 5, 4, 6, 8, 9, 11, 10, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39 };
	private static readonly int[] TownCounts = new int[42];

	private static int Bits(params bool[] flags) { int v = 0; for (int i = 0; i < flags.Length; i++) if (flags[i]) v |= 1 << i; return v; }
}
