using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.GameContent.Drawing;

namespace Terraria.PortDiag;

// ABI 32 unit 11 `liquid` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u11_liquid.rs. Presentation and service ids 211000..=211999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	private const int Unit11DrownBubbleDust = 211000, Unit11ShimmerUnstuckParticles = 211001;
	private const int Unit11SitUp = 211002, Unit11SetOrRequestSpectating = 211003, Unit11PressingAnyInput = 211004,
		Unit11FindShimmerFreeSpot = 211005, Unit11Teleport = 211006, Unit11StartUnstuck = 211007;

	private static Func<Player, Vector2?> _unit11FindShimmerFreeSpot;

	static partial void PresentationUnit11(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit11DrownBubbleDust:
				Unit11BubbleDust(p, c.Ints[1] != 0);
				handled = true;
				break;
			case Unit11ShimmerUnstuckParticles:
				ParticleOrchestrator.BroadcastOrRequestParticleSpawn(ParticleOrchestraType.ShimmerTownNPC, new ParticleOrchestraSettings
				{
					PositionInWorld = p.Bottom
				});
				handled = true;
				break;
		}
	}

	static partial void ServiceUnit11(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit11SitUp:
				p.sitting.SitUp(p);
				handled = true;
				break;
			case Unit11SetOrRequestSpectating:
				p.SetOrRequestSpectating(c.Ints[1]);
				handled = true;
				break;
			case Unit11PressingAnyInput:
				SetBool(result, p.LocalInputCache.PressingAnyInput);
				handled = true;
				break;
			case Unit11FindShimmerFreeSpot:
			{
				if (_unit11FindShimmerFreeSpot == null)
				{
					MethodInfo m = typeof(Player).GetMethod("TryFindingShimmerFreeSpot", BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic, null, Type.EmptyTypes, null);
					if (m == null) throw new MissingMethodException("Player", "TryFindingShimmerFreeSpot");
					_unit11FindShimmerFreeSpot = (Func<Player, Vector2?>)Delegate.CreateDelegate(typeof(Func<Player, Vector2?>), m);
				}
				Vector2? spot = _unit11FindShimmerFreeSpot(p);
				SetBool(result, spot.HasValue);
				if (spot.HasValue) { result->Floats[0] = spot.Value.X; result->Floats[1] = spot.Value.Y; }
				handled = true;
				break;
			}
			case Unit11Teleport:
				p.Teleport(new Vector2(c.Floats[0], c.Floats[1]), c.Ints[1]);
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				break;
			case Unit11StartUnstuck:
				p.shimmerUnstuckHelper.StartUnstuck();
				handled = true;
				break;
		}
	}

	// CheckDrowning's bubble (pristine Player.cs 23471-23500), run after the native Main.rand.Next(20) == 0.
	private static void Unit11BubbleDust(Player p, bool hasBreathingReed)
	{
		int num4 = 0;
		if (p.gravDir == -1f)
		{
			num4 += p.height - 12;
		}
		Vector2 vector = new Vector2(p.position.X + (float)(12 * p.direction), p.position.Y + (float)num4 + 4f * p.gravDir);
		if (hasBreathingReed)
		{
			vector += new Vector2(-2 * p.direction, -58f * p.gravDir);
		}
		if (p.mount.Active && p.MouthPosition.HasValue)
		{
			if (p.mount.Type == 52)
			{
				vector = p.MouthPosition.Value + new Vector2(-6f, 0f);
				if (hasBreathingReed)
				{
					vector += new Vector2(0f, -60f) * p.Directions;
				}
			}
			if (p.mount.Type == 54)
			{
				vector = p.MouthPosition.Value + new Vector2(-6f, -2f);
				if (hasBreathingReed)
				{
					vector += new Vector2(-14f, -58f) * p.Directions;
				}
			}
		}
		Dust.NewDust(vector, p.width - 8, 8, 34, 0f, 0f, 0, default(Color), 1.2f);
	}
}
