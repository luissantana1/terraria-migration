using System;
using System.Reflection;

namespace Terraria.PortDiag;

// NPC AI style 87 (biome mimics), the host side of rust/crates/terraria_rs/src/npc/ai_087.rs (ids 8700..8799).
internal static unsafe partial class NpcBridge
{
	private static Action<NPC> _style87Cannon;

	static partial void ServiceStyle87(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 8700:
				result.FloatValue = npc.GetKnockbackMultiplier_ScaledByDifficulty(0.2f);
				result.BoolValue = B(Main.tenthAnniversaryWorld);
				handled = true;
				return;
			case 8701:
				npc.ReflectProjectiles(npc.Hitbox);
				handled = true;
				return;
			case 8702:
				if (_style87Cannon == null)
				{
					MethodInfo method = typeof(NPC).GetMethod("AI_87_BigMimic_FireStuffCannonBurst", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
					if (method == null) return;
					_style87Cannon = (Action<NPC>)Delegate.CreateDelegate(typeof(Action<NPC>), method);
				}
				_style87Cannon(npc);
				handled = true;
				return;
		}
	}
}
