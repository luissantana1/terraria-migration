// ABI 34 integration gate I7 (unit 36 `regen`) CALLs 668..673 (plans/58). The native bodies are in
// rust/crates/terraria_rs/src/player/u36_regen.rs; these CALLs read the scene and the Player state the native code cannot hold,
// and run the managed statements (dust, combat text, the damage tracker, the sounds). Dispatched from PlayerCalls.cs.
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;
using Terraria.GameContent.UI;
using Terraria.Audio;
using Terraria.GameContent.Drawing;
using Terraria.Testing;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int RegenCallSceneRead = 668, RegenCallHurtTracker = 669, RegenCallHurtText = 670, RegenCallFlagDust = 671,
		RegenCallCrimsonDust = 672, RegenCallManaStarBurst = 673;

	private static readonly FieldInfo _debuffsSource = typeof(Player).GetField("_debuffsDamageTrackerSource", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);

	private static bool ExecuteRegenCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1];
		switch (id)
		{
			case RegenCallSceneRead:
			{
				// Bits: 0 Main.vampireSeed, 1 HasCampfire, 2 HasHeartLantern, 3 ZoneDesert, 4 ZoneSnow, 5 DrawManaEstimates,
				// 6 sitting on a toilet (pristine 19046-19056 reads, the local-player conditions are on the native side).
				int bits = 0;
				if (Main.vampireSeed) bits |= 1 << 0;
				if (Player.SceneMetrics.HasCampfire) bits |= 1 << 1;
				if (Player.SceneMetrics.HasHeartLantern) bits |= 1 << 2;
				if (p.ZoneDesert) bits |= 1 << 3;
				if (p.ZoneSnow) bits |= 1 << 4;
				if (DebugOptions.DrawManaEstimates) bits |= 1 << 5;
				if (p.sitting.isSitting && p.sitting.details.IsAToilet) bits |= 1 << 6;
				result->Ints[0] = bits;
				return true;
			}
			case RegenCallHurtTracker:
			{
				// DamageTracker.AddDamage(_debuffsDamageTrackerSource, dmg) (pristine 19509).
				var source = (PlayerDeathReason)_debuffsSource.GetValue(null);
				p.DamageTracker.AddDamage(source, a1);
				InvalidateContext();
				return true;
			}
			case RegenCallHurtText:
				// CombatText.NewText(rect, LifeRegen, dmg, dramatic: false, dot: true); SetOrRequestSpectating(-1) (pristine 19511-19512).
				CombatText.NewText(new Rectangle((int)p.position.X, (int)p.position.Y, p.width, p.height), CombatText.LifeRegen, a1, dramatic: false, dot: true);
				p.SetOrRequestSpectating(-1);
				InvalidateContext();
				return true;
			case RegenCallFlagDust:
			{
				// The flag dust (pristine 19428-19441); the condition's draws were native.
				int num8 = Dust.NewDust(p.position, p.width, p.height, 55, 0f, 0f, 200, default, 0.5f);
				Main.dust[num8].noGravity = true;
				Main.dust[num8].velocity *= 0.75f;
				Main.dust[num8].fadeIn = 1.3f;
				Vector2 vector = new Vector2(Main.rand.Next(-100, 101), Main.rand.Next(-100, 101));
				vector.Normalize();
				vector *= (float)Main.rand.Next(50, 100) * 0.04f;
				Main.dust[num8].velocity = vector;
				vector.Normalize();
				vector *= 34f;
				Main.dust[num8].position = p.Center - vector;
				InvalidateContext();
				return true;
			}
			case RegenCallCrimsonDust:
			{
				// The crimson regeneration dust (pristine 19419-19437).
				for (int i = 0; i < 10; i++)
				{
					int num9 = Dust.NewDust(p.position, p.width, p.height, 5, 0f, 0f, 175, default, 1.75f);
					Main.dust[num9].noGravity = true;
					Main.dust[num9].velocity *= 0.75f;
					int num10 = Main.rand.Next(-40, 41);
					int num11 = Main.rand.Next(-40, 41);
					Main.dust[num9].position.X += num10;
					Main.dust[num9].position.Y += num11;
					Main.dust[num9].velocity.X = (float)(-num10) * 0.075f;
					Main.dust[num9].velocity.Y = (float)(-num11) * 0.075f;
				}
				InvalidateContext();
				return true;
			}
			case RegenCallManaStarBurst:
			{
				// UpdateManaRegen (pristine 19657-19666): the star sound and five dust (the local player only; native checked).
				SoundEngine.PlaySound(25);
				for (int i = 0; i < 5; i++)
				{
					int num28 = Dust.NewDust(p.position, p.width, p.height, 45, 0f, 0f, 255, default, (float)Main.rand.Next(20, 26) * 0.1f);
					Main.dust[num28].noLight = true;
					Main.dust[num28].noGravity = true;
					Main.dust[num28].velocity *= 0.5f;
				}
				InvalidateContext();
				return true;
			}
			default:
				return false;
		}
	}
}
