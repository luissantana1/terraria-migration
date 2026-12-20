using System;
using System.Collections.Generic;
using System.Globalization;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

// The events of a census capture script (plans/72 round 8): `tele X Y`, `equip SLOT TYPE`, `buffs ID:TIME,...`, `kill`, `respawntimer N`, and (sub-step b)
// `give SLOT TYPE STACK`, `stats LIFE LIFEMAX MANA MANAMAX`, `target TILEX FLOORROW`, `clear`, `mount TYPE` (-1 dismounts), `hook TILEX TILEY TYPE`, `killhook`.
// One executor for both sides: the vanilla capture probe (Apply, at the script tick) and the linked host (LinkedLocal.RunScriptEvents) call Run with the
// local player, so the same text does the same thing. Capture-only; nothing here is reachable without a script.
internal static class CensusEvents
{
	private static readonly List<int> Targets = new List<int>();
	private static int _hook = -1;

	internal static bool IsEvent(string kind) =>
		kind == "arena" || kind == "tileinfo" || kind == "tele" || kind == "equip" || kind == "buffs" || kind == "kill" || kind == "respawntimer" || kind == "give" || kind == "stats"
		|| kind == "target" || kind == "clear" || kind == "mount" || kind == "hook" || kind == "killhook";

	internal static void Run(Player p, string[] a)
	{
		var ci = CultureInfo.InvariantCulture;
		switch (a[0])
		{
			case "arena": CensusArena.Build(); Console.WriteLine("[CAP] arena: " + CensusArena.Note);
				goto case "tileinfo";
			case "tileinfo":
				foreach (var (dx, dy, nm) in new[] { (10, -14, "ceiling"), (5, -8, "rope"), (10, 0, "floor"), (70, -8, "platform") })
				{ Tile t = Main.tile[CensusArena.Ax + dx, CensusArena.Floor + dy]; Console.WriteLine("[CAP] tile " + nm + " type " + t.type + " frame " + t.frameX + "," + t.frameY + " nr " + t.frameNumber() + " bt " + t.blockType() + " active " + t.active()); }
				break;
			case "tele":
				p.position = new Vector2(float.Parse(a[1], ci), float.Parse(a[2], ci));
				p.velocity = Vector2.Zero; p.fallStart = (int)(p.position.Y / 16f); p.fallStart2 = p.fallStart;
				p.statLife = p.statLifeMax2 > 0 ? p.statLifeMax2 : p.statLifeMax; p.immune = false; p.immuneTime = 0;
				break;
			case "equip": { int slot = int.Parse(a[1]), ty = int.Parse(a[2]); p.armor[slot] = new Item(); if (ty > 0) p.armor[slot].SetDefaults(ty); break; }
			case "buffs":
				for (int i = 0; i < p.buffType.Length; i++) p.DelBuff(0);
				if (a.Length > 1) foreach (string b in a[1].Split(',')) { string[] bt = b.Split(':'); p.AddBuff(int.Parse(bt[0]), int.Parse(bt[1])); }
				break;
			case "kill": p.KillMe(PlayerDeathReason.ByCustomReason("PLAYER_CENSUS"), 9999.0, 0); break;
			case "respawntimer": p.respawnTimer = int.Parse(a[1]); break;
			case "give":
			{
				int slot = int.Parse(a[1]), ty = int.Parse(a[2]), n = int.Parse(a[3]);
				p.inventory[slot] = new Item();
				if (ty > 0) { p.inventory[slot].SetDefaults(ty); p.inventory[slot].stack = n; }
				if (slot == 0 && ty > 0) p.selectedItemState.Select(0);
				break;
			}
			case "stats":
				p.statLife = int.Parse(a[1]); p.statLifeMax = int.Parse(a[2]); p.statMana = int.Parse(a[3]); p.statManaMax = int.Parse(a[4]);
				break;
			case "target":
			{
				int tx = int.Parse(a[1]), fr = int.Parse(a[2]);
				int n = NPC.NewNPC(new EntitySource_DebugCommand(), tx * 16 + 8, fr * 16, NPCID.BlueSlime);
				if (n < 0 || n >= Main.maxNPCs) break;
				NPC npc = Main.npc[n];
				npc.lifeMax = npc.life = 5000; npc.knockBackResist = 0f;
				Targets.Add(n);
				break;
			}
			case "clear":
				p.channel = false; p.itemAnimation = p.itemAnimationMax = 0; p.itemTime = p.itemTimeMax = 0;
				for (int j = 0; j < Main.maxProjectiles; j++) if (Main.projectile[j].active && Main.projectile[j].owner == p.whoAmI) Main.projectile[j].Kill();
				foreach (int n in Targets) if (Main.npc[n].active) Main.npc[n].active = false;
				Targets.Clear();
				break;
			case "mount":
			{
				int t = int.Parse(a[1]);
				if (t < 0) { if (p.mount.Active) p.mount.Dismount(p); }
				else p.mount.SetMount(t, p);
				break;
			}
			case "hook":
			{
				int tx = int.Parse(a[1]), ty = int.Parse(a[2]), type = int.Parse(a[3]);
				int h = Projectile.NewProjectile(new EntitySource_DebugCommand(), tx * 16 + 8, ty * 16 + 8, 0f, 0f, type, 0, 0f, p.whoAmI);
				if (h >= 0 && h < Main.maxProjectiles) { Main.projectile[h].ai[0] = 2f; _hook = h; }
				break;
			}
			case "killhook":
				if (_hook >= 0 && _hook < Main.maxProjectiles && Main.projectile[_hook].active && Main.projectile[_hook].aiStyle == 7) Main.projectile[_hook].Kill();
				_hook = -1;
				break;
		}
	}
}
