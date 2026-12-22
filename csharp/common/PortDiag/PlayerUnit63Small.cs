using System;
using Microsoft.Xna.Framework;
using Terraria.GameContent.Drawing;
using Terraria.GameContent;

namespace Terraria.PortDiag;

// Plan 72 10b-8 part 5 (a), last stop (the id block of unit 63): the host side of rust/crates/terraria_rs/src/player/u63_small.rs and the
// small Player methods that now run in the body. Services 263000..., presentations 263500...
internal static unsafe partial class PlayerBridge
{
	static partial void ServiceUnit63(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 263000: // TrySpawningFaelings: ZoneShimmer (the zone bits are not in the record)
				result->BoolValue = (byte)(p.ZoneShimmer ? 1 : 0);
				handled = true;
				break;
			case 263001: // TrySpawningFaelings: NPC.Spawner.SpawnFaelings(this)
				NPC.Spawner.SpawnFaelings(p);
				handled = true;
				break;
			case 263002: // ChestChangeEvents: NPC.BigMimicSummonCheck(x, y, this)
				NPC.BigMimicSummonCheck(c.Ints[1], c.Ints[2], p);
				handled = true;
				break;
			case 263003: // ChestChangeEvents: Projectile.GasTrapCheck(x, y, this)
				Projectile.GasTrapCheck(c.Ints[1], c.Ints[2], p);
				handled = true;
				break;
			case 263006: // UpdatePet's filter (pristine 17412-17420)
			{
				int num = c.Ints[1];
				int bits = 0;
				if (!(Main.vanityPet[num] || Main.lightPet[num])) bits |= 1;
				if (!(c.Ints[2] != 603 || Main.runningCollectorsEdition)) bits |= 2;
				if (p.hideMisc[0]) bits |= 4;
				result->IntValue = bits;
				handled = true;
				break;
			}
			case 263007: // RemoveAllGrapplingHooks: ClearGrapplingBlacklist()
				p.ClearGrapplingBlacklist();
				handled = true;
				break;
			case 263004: // DoUnbreakableWallScan: the guard and the scan (pristine 28848-28855)
				if (!Main.dualDungeonsSeed) { result->IntValue = 0; handled = true; break; }
				result->IntValue = 1;
				result->BoolValue = (byte)(UnbreakableWallScan.InsideUnbreakableWalls(new Point(c.Ints[1], c.Ints[2])) ? 1 : 0);
				handled = true;
				break;
			case 263005: // DoUnbreakableWallScan: UnbreakableWallScan.NetModule.BroadcastChange(this)
				UnbreakableWallScan.NetModule.BroadcastChange(p);
				handled = true;
				break;
		}
	}

	static partial void PresentationUnit63(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] == 263500)
		{
			// HealEffect(amount, broadcast: true) (pristine 4508)
			CombatText.NewText(new Rectangle((int)p.position.X, (int)p.position.Y, p.width, p.height), CombatText.HealLife, c.Ints[1]);
			if (Main.netMode == 1 && p.whoAmI == Main.myPlayer)
			{
				NetMessage.SendData(35, -1, -1, null, p.whoAmI, c.Ints[1]);
			}
			handled = true;
		}
	}
}
