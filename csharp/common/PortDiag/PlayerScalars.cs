using System;
using System.Reflection;

namespace Terraria.PortDiag;

// The projectile AI laboratory (ProjectileBridge.AiPureChecks) runs fixture cases owned by player 0, which is the
// oracle's synthetic player, and a case could leave a field behind: the gameplay test found itemAnimation = 5 at tick 0
// with the native projectile path on (GAMEPLAY_TRACE). `using (PlayerScalars.Keep(slot))` saves every value-type
// instance field of that player and writes them back when disposed, so the laboratory leaves the game's player as it
// found it. Arrays and other references are not copied: the cases only write scalar fields of the owner.
internal sealed class PlayerScalars : IDisposable
{
	private static readonly FieldInfo[] Fields = Array.FindAll(typeof(Player).GetFields(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic), f => f.FieldType.IsValueType && !f.IsInitOnly);
	private readonly Player _player;
	private readonly object[] _values;

	private PlayerScalars(Player p)
	{
		_player = p;
		_values = new object[Fields.Length];
		for (int k = 0; k < Fields.Length; k++) _values[k] = Fields[k].GetValue(p);
	}

	internal static PlayerScalars Keep(int slot)
	{
		Player p = slot >= 0 && slot < Main.player.Length ? Main.player[slot] : null;
		return p == null ? null : new PlayerScalars(p);
	}

	public void Dispose()
	{
		for (int k = 0; k < Fields.Length; k++) Fields[k].SetValue(_player, _values[k]);
	}
}
