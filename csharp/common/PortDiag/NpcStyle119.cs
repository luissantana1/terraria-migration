using System;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.Enums;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// NPC AI style 119 (dandelion), the host side of rust/crates/terraria_rs/src/npc/ai_119.rs (ids 11900..11999).
internal static unsafe partial class NpcBridge
{
	private const int Style119ServiceDownwind = 11900;

	static partial void ServiceStyle119(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style119ServiceDownwind) return;
		if (!Main.IsItAHappyWindyDay && npc.timeLeft > 10) npc.timeLeft = 10;
		bool flag = false;
		float num = 0f;
		NPCUtils.TargetClosestDownwindFromNPC(npc, 600f);
		NPCAimedTarget targetData = npc.GetTargetData();
		if (targetData.Type == NPCTargetType.Player)
		{
			Rectangle hitbox = targetData.Hitbox;
			float windSpeedCurrent = Main.windSpeedCurrent;
			num = (float)hitbox.Center.X - npc.Center.X;
			float num2 = Math.Abs(num);
			flag = Math.Abs((float)hitbox.Center.Y - npc.Center.Y) < 100f && num2 < 600f && ((num > 0f && windSpeedCurrent > 0f) || (num < 0f && windSpeedCurrent < 0f));
		}
		result.FloatValue = num;
		result.BoolValue = B(flag);
		handled = true;
	}
}
