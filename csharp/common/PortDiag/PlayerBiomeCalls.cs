// ABI 34 integration gate I6b (unit 35 `UpdateBiomes` / `UpdateSunScorch`) CALLs 661..667 (plans/58). The native bodies are in
// rust/crates/terraria_rs/src/player/u35_luck.rs; these CALLs read or write the Player and SceneMetrics state the native body
// cannot hold (zone flags are BitsByte fields, not in the record) and run the managed statements (sounds, particles,
// achievements, PlayerFrame, VampireSeedSunlightExposure). Dispatched from PlayerCalls.cs.
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using ReLogic.Utilities;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.ID;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int BiomeCallSceneRead = 661, BiomeCallZoneWrite = 662, BiomeCallAchievementEvent = 663, BiomeCallSunScorchSizzle = 664,
		BiomeCallSunScorchFrame = 665, BiomeCallVampireOnFireParticle = 666, BiomeCallVampireSunlightExposure = 667;

	private static readonly FieldInfo _sizzleHandle = typeof(Player).GetField("_sizzleAudioHandle", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _vampireSeedExposure = typeof(Player).GetMethod("VampireSeedSunlightExposure", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);

	/// The zone bits of the scene read, in the native order (bit k): zones 0..=32 as UpdateBiomes assigns them, 33 the garden
	/// gnome, 34 the special seed world.
	private static bool[] SceneBits()
	{
		var m = Player.SceneMetrics;
		return new[]
		{
			m.ZoneDungeon, m.ZoneLihzhardTemple, m.ZoneGranite, m.ZoneMarble, m.ZoneHive, m.ZoneGemCave, m.ZoneUndergroundDesert,
			m.ZoneShimmer, m.ZoneCorrupt, m.ZoneCrimson, m.ZoneHallow, m.ZoneJungle, m.ZoneSnow, m.ZoneDesert, m.ZoneGlowshroom,
			m.ZoneMeteor, m.ZoneGraveyard, m.ZoneWaterCandle, m.ZonePeaceCandle, m.ZoneShadowCandle, m.ZoneBeach, m.ZoneRain,
			m.ZoneSandstorm, m.CloseEnoughToSolarTower, m.CloseEnoughToVortexTower, m.CloseEnoughToNebulaTower,
			m.CloseEnoughToStardustTower, m.CloseEnoughToDD2LanePortal, m.ZoneUnderworldHeight, m.ZoneRockLayerHeight,
			m.ZoneDirtLayerHeight, m.ZoneOverworldHeight, m.ZoneSkyHeight, m.HasGardenGnome, Main.specialSeedWorld,
		};
	}

	private static bool ExecuteBiomeCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2];
		switch (id)
		{
			case BiomeCallSceneRead:
			{
				bool[] b = SceneBits();
				uint lo = 0, hi = 0;
				for (int k = 0; k < 32; k++) if (b[k]) lo |= 1u << k;
				for (int k = 32; k < b.Length; k++) if (b[k]) hi |= 1u << (k - 32);
				result->Ints[0] = (int)lo;
				result->Ints[1] = (int)hi;
				result->Ints[2] = Player.SceneMetrics.TownNPCCount;
				Point point = p.Center.ToTileCoordinates();
				bool inWorld = WorldGen.InWorld(point.X, point.Y, 1);
				int wall = 0;
				if (inWorld && Main.tile[point.X, point.Y] != null) wall = Main.tile[point.X, point.Y].wall;
				result->Ints[3] = wall;
				result->Ints[4] = inWorld ? 1 : 0;
				result->Ints[5] = wall;
				result->Ints[6] = Framing.GetTileSafely(p.Center).wall > 0 ? 1 : 0;
				result->Floats[0] = Main.UnderworldLayer;
				return true;
			}
			case BiomeCallZoneWrite:
			{
				// ZoneX = SceneMetrics.ZoneX for the zones (pristine 16805-16834); a1 = bits 0..31, a2 = bits 32..
				ulong bits = (uint)a1 | ((ulong)(uint)a2 << 32);
				p.ZoneDungeon = (bits & (1UL << 0)) != 0;
				p.ZoneLihzhardTemple = (bits & (1UL << 1)) != 0;
				p.ZoneGranite = (bits & (1UL << 2)) != 0;
				p.ZoneMarble = (bits & (1UL << 3)) != 0;
				p.ZoneHive = (bits & (1UL << 4)) != 0;
				p.ZoneGemCave = (bits & (1UL << 5)) != 0;
				p.ZoneUndergroundDesert = (bits & (1UL << 6)) != 0;
				p.ZoneShimmer = (bits & (1UL << 7)) != 0;
				p.ZoneCorrupt = (bits & (1UL << 8)) != 0;
				p.ZoneCrimson = (bits & (1UL << 9)) != 0;
				p.ZoneHallow = (bits & (1UL << 10)) != 0;
				p.ZoneJungle = (bits & (1UL << 11)) != 0;
				p.ZoneSnow = (bits & (1UL << 12)) != 0;
				p.ZoneDesert = (bits & (1UL << 13)) != 0;
				p.ZoneGlowshroom = (bits & (1UL << 14)) != 0;
				p.ZoneMeteor = (bits & (1UL << 15)) != 0;
				p.ZoneGraveyard = (bits & (1UL << 16)) != 0;
				p.ZoneWaterCandle = (bits & (1UL << 17)) != 0;
				p.ZonePeaceCandle = (bits & (1UL << 18)) != 0;
				p.ZoneShadowCandle = (bits & (1UL << 19)) != 0;
				p.ZoneBeach = (bits & (1UL << 20)) != 0;
				p.ZoneRain = (bits & (1UL << 21)) != 0;
				p.ZoneSandstorm = (bits & (1UL << 22)) != 0;
				p.ZoneTowerSolar = (bits & (1UL << 23)) != 0;
				p.ZoneTowerVortex = (bits & (1UL << 24)) != 0;
				p.ZoneTowerNebula = (bits & (1UL << 25)) != 0;
				p.ZoneTowerStardust = (bits & (1UL << 26)) != 0;
				p.ZoneOldOneArmy = (bits & (1UL << 27)) != 0;
				p.ZoneUnderworldHeight = (bits & (1UL << 28)) != 0;
				p.ZoneRockLayerHeight = (bits & (1UL << 29)) != 0;
				p.ZoneDirtLayerHeight = (bits & (1UL << 30)) != 0;
				p.ZoneOverworldHeight = (bits & (1UL << 31)) != 0;
				p.ZoneSkyHeight = (bits & (1UL << 32)) != 0;
				InvalidateContext();
				return true;
			}
			case BiomeCallAchievementEvent:
				// AchievementsHelper.HandleSpecialEvent(this, a1) (pristine 16838-16880).
				AchievementsHelper.HandleSpecialEvent(p, a1);
				return true;
			case BiomeCallSunScorchSizzle:
			{
				// UpdateSunScorchValues (pristine 28831-28846): the looping sizzle, volume = lerp (f0).
				float lerpValue = c.Floats[0];
				SlotId handle = (SlotId)_sizzleHandle.GetValue(p);
				ActiveSound activeSound = SoundEngine.GetActiveSound(handle);
				if (activeSound == null && lerpValue != 0f)
				{
					handle = SoundEngine.PlayTrackedLoopedSound(overrides: new SoundPlayOverrides { Volume = lerpValue }, style: SoundID.VampireSizzle, position: p.Center, loopingCondition: new VampireSizzleTracker(p.whoAmI).IsActiveAndInGame);
					_sizzleHandle.SetValue(p, handle);
					activeSound = SoundEngine.GetActiveSound(handle);
				}
				if (activeSound != null)
				{
					activeSound.Volume = lerpValue;
					activeSound.Position = p.Center;
				}
				return true;
			}
			case BiomeCallSunScorchFrame:
			{
				// The frame block of UpdateSunScorch (pristine 28890-28903); the native code checked num < 120 (a1).
				int h = p.head, b = p.body, l = p.legs;
				p.PlayerFrame();
				if (p.head == 124 && p.body == 85 && p.legs == 72)
					AchievementsHelper.NotifyProgressionEvent(33);
				p.head = h;
				p.body = b;
				p.legs = l;
				InvalidateContext();
				return true;
			}
			case BiomeCallVampireOnFireParticle:
			{
				// The on-fire particle (pristine 28883-28888).
				ParticleOrchestraSettings settings = new ParticleOrchestraSettings { PositionInWorld = p.Center };
				ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, ParticleOrchestraType.VampireOnFire, settings, p.whoAmI);
				return true;
			}
			case BiomeCallVampireSunlightExposure:
				// VampireSeedSunlightExposure() (pristine 28915-28962, managed).
				_vampireSeedExposure.Invoke(p, null);
				InvalidateContext();
				return true;
			default:
				return false;
		}
	}
}
