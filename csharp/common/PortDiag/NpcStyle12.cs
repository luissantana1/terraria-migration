using System;
using System.Reflection;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 12 (Skeletron's hands): the host half of rust/crates/terraria_rs/src/npc/ai_012.rs. Presentation id 1200,
// service id 1200 (the style 12 block of npc.rs). Also the small C# helpers shared by the same porter's styles
// (14, 19, 40, 47, 49, 79, 81, 83, 93, 95, 105, 112, 121), prefixed Kit12.
internal static unsafe partial class NpcBridge
{
	/// Repack the peer row of NPC `index` (the context table is a tick behind for NPCs that updated earlier this tick).
	/// The native pump reads the same table on its next resume.
	private static void Kit12RefreshPeer(int index)
	{
		if (index >= 0 && index < NpcSlots && _peers != null) PackPeer(Main.npc[index], index, ref _peers[index]);
	}

	private static readonly System.Collections.Generic.Dictionary<string, MethodInfo> _kit12Methods = new System.Collections.Generic.Dictionary<string, MethodInfo>();

	/// A private NPC instance method by name (cached).
	private static MethodInfo Kit12Method(string name)
	{
		if (!_kit12Methods.TryGetValue(name, out MethodInfo m))
		{
			m = typeof(NPC).GetMethod(name, BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
			if (m == null) throw new MissingMethodException("NPC." + name);
			_kit12Methods[name] = m;
		}
		return m;
	}

	/// `npc.GetAttackDamage_ForProjectiles(normal, expert)`.
	private static int Kit12ProjectileDamage(NPC npc, float normal, float expert) => npc.GetAttackDamage_ForProjectiles(normal, expert);

	static partial void PresentationStyle12(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 1200 || id > 1299) return;
		switch (id)
		{
			case 1200: npc.HitEffect(); break;
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle12(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 1200 || id > 1299) return;
		switch (id)
		{
			case 1200: Kit12RefreshPeer(c.Ints[1]); break;
			default: return;
		}
		handled = true;
	}
}
