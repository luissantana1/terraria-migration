using System;
using System.Collections.Generic;
using System.Globalization;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.Graphics.Light;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Plan 72 10b-11: the live comparison of ItemFxBridge's methods with vanilla's bodies, on the capture host (event `itemdiff ROUNDS SEED`,
// tools/item-fx-diff.sh). Every case draws one random state from its seed and runs it twice from the same Main.rand: natively and with
// ItemFxBridge.Off (vanilla's C#). The items, NPCs, dust, lights, slots, counters and the stream's position must be equal. The visuals and the
// shimmer walk every item type, crafting every recipe. It wrecks the world's state and ends the process.
internal static class ItemFxDiff
{
	private const BindingFlags All = BindingFlags.Static | BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
	private static readonly string[] Names = { "special", "money", "visuals", "shimmered", "shimmer-effect", "space", "prefix", "craft", "reforge" };
	private static readonly int[] Share = { 4, 12, 26, 22, 1, 12, 8, 12, 3 }; // of 100
	private static readonly int[] Coins = { 71, 72, 73, 74 };
	private static readonly int[] Slimes = { 1, 1, 16, 59, 71, 81, 138, 147, 183, 184, 204, 225, 302, 333, 535, 537, 658, 659, 667, 676, 3, 21, 1, 1 };
	private static MethodInfo _special, _money, _visuals, _reforge, _collect;
	private static FieldInfo _owned, _cooldown, _style;
	private static IDictionary<string, UnifiedRandom> _streams; // Main.SwapRandom's; the linked host's dust draws from "Effects"
	private static int[] _glowing;
	private static Array _protected; // NPC.spawnSlotProtected
	private static List<byte[]> _popups; // PopupFeed's queue
	private static FieldInfo[] _particles; // the particle renderers of Main
	private static FieldInfo[] _flags;
	private static int[] _prefixable;
	private static List<int> _recipes;
	private static int _dust, _lights, _spawned, _npcs, _crafts, _threw, _popped, _sparks;
	private static Vector2 _at;

	// The host has no lighting engine; vanilla's AddLight needs one outside netMode 2.
	private sealed class NoLight : Graphics.Light.ILightingEngine
	{
		public void Rebuild() { }
		public void AddLight(int x, int y, Vector3 color) { }
		public void ProcessArea(Rectangle area) { }
		public Vector3 GetColor(int x, int y) => default;
		public void Clear() { }
	}

	private static bool Chance(Random r, double p) => r.NextDouble() < p;
	private static int Kind(int seed) { int k = new Random(seed * 7 + 3).Next(100), i = 0; while (k >= Share[i]) k -= Share[i++]; return i; }
	private static string S(float f) => f.ToString("R", CultureInfo.InvariantCulture);

	private static Item Rand(Random r, int type, int stack)
	{
		var it = new Item(); it.SetDefaults(type);
		if (type > 0) it.stack = Math.Max(1, Math.Min(stack, it.maxStack));
		if (type > 0 && Chance(r, 0.2)) it.favorited = true;
		if (type > 0 && it.maxStack == 1 && Chance(r, 0.3)) it.prefix = (byte)r.Next(1, PrefixID.Count);
		return it;
	}

	private static void Slot(StringBuilder o, Item i) => o.Append(' ').Append(i.type).Append('x').Append(i.stack).Append('p').Append(i.prefix).Append(i.favorited ? "f" : "").Append(i.newAndShiny ? "n" : "");

	private static string Case(int seed, bool native, Player p)
	{
		var r = new Random(seed); int kind = Kind(seed);
		for (int i = 0; i < Main.maxNPCs; i++) if (Main.npc[i].active || Main.npc[i].type != 0) Main.npc[i] = new NPC { whoAmI = i };
		Array.Clear(_protected, 0, _protected.Length); _popups.Clear(); foreach (FieldInfo f in _particles) ((Graphics.Renderers.ParticleRenderer)f.GetValue(null))?.Clear();
		for (int i = 0; i < Main.maxItems; i++) if (Main.item[i].active) Main.item[i].TurnToAir();
		for (int i = 0; i < 6000; i++) if (Main.dust[i].active) Main.dust[i].active = false;
		for (int i = 0; i < 59; i++) p.inventory[i] = new Item();
		for (int i = 0; i < p.bank4.item.Length; i++) p.bank4.item[i] = new Item();
		for (int i = 0; i < p.bank.item.Length; i++) p.bank.item[i] = new Item();
		Main.mouseItem = new Item(); Main.reforgeItem = new Item(); Recipe._recipeChests.Clear();
		((Dictionary<int, int>)_owned.GetValue(null)).Clear(); _cooldown.SetValue(null, 0);
		foreach (FieldInfo f in _flags) f.SetValue(null, Chance(r, 0.4));
		NPC.unlockedSlimeCopperSpawn = Chance(r, 0.1); Main.slimeRain = Chance(r, 0.3); Main.slimeRainTime = 0; Main.moonPhase = r.Next(8); WorldGen.crimson = Chance(r, 0.5);
		Main.essScale = (float)(0.7 + r.NextDouble() * 0.3); Main.demonTorch = (float)r.NextDouble(); Main.DiscoR = r.Next(256); Main.DiscoG = r.Next(256); Main.DiscoB = r.Next(256);
		Main.hardMode = Chance(r, 0.5); Main.remixWorld = Chance(r, 0.1);
		p.coinLuck = 0; p.position = _at; p.velocity = default; p.gravDir = Chance(r, 0.3) ? -1f : 1f; p.alchemyTable = Chance(r, 0.5); p.IsVoidVaultEnabled = Chance(r, 0.4); p.chest = -1;
		Main.screenPosition = _at - new Vector2(960, 540);
		WorldItem w = Main.item[0];
		int type = 0; Recipe rec = null; int want = 0; Item sub = null; bool quick = false; int qty = 1;
		int n = ItemID.Count, walk = (int)((uint)seed * 2654435761u % (uint)(n - 1)) + 1;
		switch (kind)
		{
			case 0: type = Chance(r, 0.9) ? Chance(r, 0.5) ? 89 : 3507 : r.Next(1, n); break;
			case 1: type = Coins[r.Next(4)]; break;
			case 2: type = _glowing != null && Chance(r, 0.6) ? _glowing[walk % _glowing.Length] : walk; break;
			case 3: type = walk; break;
		}
		if (type > 0)
		{
			w.inner.SetDefaults(type); w.width = w.inner.width; w.height = w.inner.height; w.stack = Chance(r, 0.4) ? 1 : r.Next(1, Math.Max(2, Math.Min(w.maxStack, 300)));
			w.position = _at + new Vector2((float)(r.NextDouble() * 200 - 100), (float)(r.NextDouble() * 200 - 100)); w.velocity = new Vector2((float)r.NextDouble(), (float)r.NextDouble());
			w.wet = Chance(r, 0.3); w.timeSinceItemSpawned = Chance(r, 0.7) ? 12 * r.Next(50) : r.Next(600); w.shimmerTime = kind == 3 ? 1f : 0f; w.playerIndexTheItemIsReservedFor = p.whoAmI;
			int crowd = kind <= 1 ? r.Next(0, 7) : kind == 3 && Chance(r, 0.15) ? r.Next(150, 200) : 0;
			for (int k = 0; k < crowd; k++)
			{
				var c = Main.npc[k] = new NPC { whoAmI = k };
				c.SetDefaults(Slimes[r.Next(Slimes.Length)]); c.whoAmI = k; c.active = Chance(r, 0.95);
				c.position = w.position + new Vector2(r.Next(-30, 30), r.Next(-30, 30));
				if (kind == 1) { c.lifeMax = Chance(r, 0.1) ? 5 : 100; c.extraValue = Chance(r, 0.5) ? 0 : (int)Math.Pow(10, r.NextDouble() * 9); c.friendly = Chance(r, 0.05); c.immortal = Chance(r, 0.05); c.dontTakeDamage = Chance(r, 0.05); c.SpawnedFromStatue = Chance(r, 0.05); c.realLife = Chance(r, 0.2) ? r.Next(crowd) : -1; }
			}
		}
		if (kind == 5 || kind == 7)
		{
			sub = kind == 5 ? Rand(r, Chance(r, 0.3) ? new[] { 71, 74, 40, 97, 58, 184, 3822, 8, 23, 75, 169, 1, 2 }[r.Next(13)] : r.Next(1, n), r.Next(1, 999)) : null;
			double full = Chance(r, 0.5) ? 1.0 : 0.9;
			if (kind == 7) { rec = Main.recipe[_recipes[(int)((uint)seed * 2654435761u % (uint)_recipes.Count)]]; full = Chance(r, 0.3) ? 1.0 : 0.5; quick = Chance(r, 0.4); qty = Chance(r, 0.5) ? 1 : r.Next(2, 12); }
			void Fill(Item[] a, int len) { for (int i = 0; i < len; i++) if (Chance(r, full)) a[i] = Rand(r, sub != null && Chance(r, 0.02) ? sub.type : Chance(r, 0.5) ? r.Next(1, n) : 2, Chance(r, 0.5) ? 9999 : r.Next(1, 999)); }
			Fill(p.inventory, 58); Fill(p.bank4.item, p.bank4.item.Length);
			if (rec != null)
			{
				Fill(p.bank.item, p.bank.item.Length);
				if (Chance(r, 0.5)) Recipe._recipeChests.Add(p.bank);
				if (p.IsVoidVaultEnabled) Recipe._recipeChests.Add(p.bank4);
				int copies = r.Next(1, 14);
				foreach (Recipe.RequiredItemEntry q in rec.requiredItemQuickLookup)
				{
					if (q.itemIdOrRecipeGroup == 0) break;
					int left = q.stack * copies;
					while (left > 0)
					{
						int t = q.itemIdOrRecipeGroup;
						if (t >= RecipeGroup.FakeItemIdOffset) { var g = new List<int>(RecipeGroup.recipeGroups[t - RecipeGroup.FakeItemIdOffset].ValidItems); g.Sort(); t = g[r.Next(g.Count)]; }
						var it = new Item(); it.SetDefaults(t); it.stack = Math.Min(it.maxStack, Chance(r, 0.5) ? left : r.Next(1, left + 1)); left -= it.stack;
						int box = r.Next(Recipe._recipeChests.Count + 1); Item[] a = box == 0 ? p.inventory : Recipe._recipeChests[box - 1].item;
						a[r.Next(box == 0 ? 58 : a.Length)] = it;
					}
				}
				if (!quick && Chance(r, 0.3)) { Main.mouseItem = rec.createItem.Clone(); Main.mouseItem.stack = r.Next(1, Math.Max(2, Main.mouseItem.maxStack)); }
				var have = (Dictionary<int, int>)_owned.GetValue(null);
				void Count(Item[] a, int len) { for (int i = 0; i < len; i++) if (a[i].stack > 0) { have.TryGetValue(a[i].type, out int v); have[a[i].type] = v + a[i].stack; } }
				Count(p.inventory, 58); foreach (Chest c in Recipe._recipeChests) Count(c.item, c.maxItems);
				foreach (RecipeGroup g in RecipeGroup.recipeGroups.Values) { int v = 0; foreach (int t in g.ValidItems) if (have.TryGetValue(t, out int c)) v += c; have[g.RegisteredId + RecipeGroup.FakeItemIdOffset] = v; }
				if (!Recipe.CollectedEnoughItemsToCraft(rec) || !Main.CursorHasSpaceToCraftRecipe(rec)) return ""; // the callers' checks: no click
			}
		}
		if (kind == 6 || kind == 8)
		{
			sub = new Item(); sub.SetDefaults(Chance(r, kind == 6 ? 0.7 : 1.0) ? _prefixable[r.Next(_prefixable.Length)] : r.Next(1, n));
			want = Chance(r, 0.6) ? -r.Next(1, 4) : r.Next(0, PrefixID.Count);
			if (kind == 8) { if (Chance(r, 0.7)) sub.Prefix(r.Next(1, PrefixID.Count)); Main.reforgeItem = sub; }
		}
		Main.rand = new UnifiedRandom(r.Next()); _streams.Clear(); _streams["Effects"] = new UnifiedRandom(r.Next());
		NpcBridge.InvalidateContext(); ItemBridge.InvalidateTick();
		LightRecorder.Tap = new List<LightRecorder.Row>();
		var o = new StringBuilder(); long calls = ItemFxBridge.Calls[kind];
		// The linked host reforges with netMode 2 (popups go to the feed); the other methods run as in single player, crafts without the popup
		// text, which needs fonts.
		bool feed = kind == 8 && (seed & 1) == 0; // the other half spawns the particles
		Main.netMode = feed ? 2 : 0; Main.showItemText = feed || kind < 7;
		ItemFxBridge.Off = !native;
		try
		{
			switch (kind)
			{
				case 0: _special.Invoke(w, null); break;
				case 1: _money.Invoke(w, null); break;
				case 2: _visuals.Invoke(w, null); break;
				case 3: w.GetShimmered(); break;
				case 4: WorldItem.ShimmerEffect(_at + new Vector2(r.Next(-50, 50), r.Next(-50, 50))); break;
				case 5: { var s = p.ItemSpace(sub); o.Append(s.CanTakeItem).Append(s.ItemIsGoingToVoidVault); break; }
				case 6: o.Append(sub.Prefix(want, out bool top)).Append(top); break;
				case 7: GameContent.CraftingRequests.CraftItem(rec, qty, quick); break;
				default: _reforge.Invoke(null, null); break;
			}
		}
		catch (Exception e) { Exception x = e.InnerException ?? e; o.Append(" threw ").Append(x.GetType().Name); if (!native && _threw++ < 6) Console.WriteLine("[ITEM-DIFF] both threw " + Names[kind] + " " + x); }
		finally { ItemFxBridge.Off = false; Main.netMode = 0; }
		foreach (byte[] b in _popups) { if (b[0] == PopupFeed.TypeAchievement) continue; // an achievement unlocks once, for the first of the two runs
			 o.Append(" P").Append(Convert.ToBase64String(b)); if (!native) _popped++; }
		foreach (FieldInfo f in _particles)
		{
			if (!(f.GetValue(null) is Graphics.Renderers.ParticleRenderer g)) continue;
			foreach (var q in g.Particles)
			{
				o.Append(" Q").Append(q.GetType().Name); if (!native) _sparks++;
				foreach (FieldInfo v in q.GetType().GetFields(BindingFlags.Instance | BindingFlags.Public)) if (v.FieldType == typeof(Vector2)) { var z = (Vector2)v.GetValue(q); o.Append(' ').Append(S(z.X)).Append(',').Append(S(z.Y)); }
			}
		}
		if (native && ItemFxBridge.Calls[kind] == calls && !(kind == 0 && type != 89 && type != 3507) && !(kind == 6 && want == 0)) o.Append(" NOT NATIVE");
		var lights = LightRecorder.Tap; LightRecorder.Tap = null;
		foreach (var l in lights) o.Append(" L").Append(l.X).Append(',').Append(l.Y).Append(',').Append(S(l.R)).Append(',').Append(S(l.G)).Append(',').Append(S(l.B));
		if (!native) _lights += lights.Count;
		for (int i = 0; i < 6000; i++)
		{
			Dust d = Main.dust[i]; if (!d.active) continue;
			o.Append(" D").Append(d.type).Append('@').Append(S(d.position.X)).Append(',').Append(S(d.position.Y)).Append('v').Append(S(d.velocity.X)).Append(',').Append(S(d.velocity.Y)).Append('s').Append(S(d.scale)).Append('f').Append(S(d.fadeIn)).Append('a').Append(d.alpha).Append('c').Append(d.color.PackedValue).Append(d.noGravity).Append(d.noLight);
			if (!native) _dust++;
		}
		for (int i = 0; i < Main.maxItems; i++)
		{
			WorldItem q = Main.item[i]; if (!q.active && i != 0) continue;
			if (!native && i > 0) _spawned++;
			o.Append(" I").Append(i); Slot(o, q.inner);
			o.Append('@').Append(S(q.position.X)).Append(',').Append(S(q.position.Y)).Append('v').Append(S(q.velocity.X)).Append(',').Append(S(q.velocity.Y)).Append(' ').Append(q.width).Append('/').Append(q.height).Append(' ').Append(S(q.shimmerTime)).Append(q.shimmered).Append(q.shimmerWet).Append(q.wet).Append(q.playerIndexTheItemIsReservedFor).Append(' ').Append(q.color.PackedValue).Append(q.inner.UseSound == null ? "-" : q.inner.UseSound.SoundId + "/" + q.inner.UseSound.Variations + "/" + _style.GetValue(q.inner.UseSound)).Append(' ').Append(q.inner.damage).Append(' ').Append(q.inner.useTime);
		}
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC c = Main.npc[i]; if (!c.active) continue;
			if (!native && kind == 3) _npcs++;
			o.Append(" N").Append(i).Append(' ').Append(c.type).Append('@').Append(S(c.position.X)).Append(',').Append(S(c.position.Y)).Append('v').Append(S(c.velocity.X)).Append(',').Append(S(c.velocity.Y)).Append(' ').Append(c.extraValue).Append(' ').Append(S(c.shimmerTransparency)).Append(' ').Append(c.releaseOwner);
		}
		if (kind == 7)
		{
			for (int i = 0; i < 58; i++) Slot(o, p.inventory[i]);
			o.Append(" B"); foreach (Item i in p.bank.item) Slot(o, i); foreach (Item i in p.bank4.item) Slot(o, i);
			o.Append(" M"); Slot(o, Main.mouseItem);
			var have = (Dictionary<int, int>)_owned.GetValue(null); var keys = new List<int>(have.Keys); keys.Sort(); foreach (int k in keys) o.Append(' ').Append(k).Append('=').Append(have[k]);
			if (!native) _crafts++;
		}
		if (sub != null) { Slot(o, sub); o.Append(' ').Append(sub.damage).Append(' ').Append(sub.useTime).Append(' ').Append(sub.useAnimation).Append(' ').Append(sub.rare).Append(' ').Append(sub.value).Append(' ').Append(S(sub.knockBack)).Append(' ').Append(S(sub.scale)).Append(' ').Append(S(sub.shootSpeed)).Append(' ').Append(sub.crit).Append(' ').Append(sub.mana); }
		o.Append(" # ").Append(_cooldown.GetValue(null)).Append(' ').Append(S(p.coinLuck)).Append(Main.slimeRain).Append(NPC.unlockedSlimeCopperSpawn).Append(NPC.unlockedSlimeRainbowSpawn).Append(" r").Append(Main.rand.Next(1 << 30));
		return o.ToString();
	}

	internal static void Run(Player p, int rounds, int seed0)
	{
		Type wt = typeof(WorldItem);
		_special = wt.GetMethod("GetPickedUpByMonsters_Special", All); _money = wt.GetMethod("GetPickedUpByMonsters_Money", All); _visuals = wt.GetMethod("UpdateItem_VisualEffects", All);
		_reforge = typeof(Main).GetMethod("ReforgeItemInReforgeSlot", All); _cooldown = typeof(Main).GetField("reforgeCooldown", All); _owned = typeof(Recipe).GetField("_ownedItems", All);
		_style = typeof(Audio.LegacySoundStyle).GetField("_style", All); _streams = (IDictionary<string, UnifiedRandom>)typeof(Main).GetField("_rngs", All).GetValue(null);
		_protected = (Array)typeof(NPC).GetField("spawnSlotProtected", All).GetValue(null); _popups = (List<byte[]>)typeof(PopupFeed).GetField("Records", All).GetValue(null);
		_particles = Array.FindAll(typeof(Main).GetFields(All), f => f.IsStatic && f.FieldType == typeof(Graphics.Renderers.ParticleRenderer));
		_flags = Array.FindAll(typeof(NPC).GetFields(All), f => f.IsStatic && f.FieldType == typeof(bool) && (f.Name.StartsWith("downed") || f.Name.StartsWith("unlocked")));
		_recipes = new List<int>(); for (int i = 0; i < Recipe.numRecipes; i++) if (Main.recipe[i].createItem.type > 0) _recipes.Add(i);
		var pre = new List<int>(); for (int t = 1; t < ItemID.Count; t++) { var it = new Item(); it.SetDefaults(t); if (it.CanHavePrefixes()) pre.Add(t); }
		_prefixable = pre.ToArray();
		typeof(Lighting).GetField("_activeEngine", All).SetValue(null, new NoLight());
		Main.netMode = 0; Main.myPlayer = p.whoAmI; _at = p.position; Main.screenWidth = 1920; Main.screenHeight = 1080; Main.gamePaused = false;
		if (!ItemFxBridge.Live) { Console.WriteLine("[ITEM-DIFF] the native side is off"); Console.Out.Flush(); Environment.Exit(1); }
		// The items whose visuals light or dust, from vanilla's body: they get most of the visual cases.
		var glow = new List<int>(); ItemFxBridge.Off = true;
		for (int t = 1; t < ItemID.Count; t++)
		{
			WorldItem w = Main.item[0]; w.inner.SetDefaults(t); w.position = _at; w.wet = false; w.timeSinceItemSpawned = 0; Main.rand = new UnifiedRandom(t);
			LightRecorder.Tap = new List<LightRecorder.Row>(); int before = Main.rand.Next(1 << 30); Main.rand = new UnifiedRandom(t);
			_visuals.Invoke(w, null);
			if (LightRecorder.Tap.Count > 0 || Main.rand.Next(1 << 30) != before) glow.Add(t);
		}
		ItemFxBridge.Off = false; LightRecorder.Tap = null; _glowing = glow.ToArray();
		var watch = System.Diagnostics.Stopwatch.StartNew();
		int bad = 0, done = 0; var per = new int[Names.Length]; var badPer = new int[Names.Length]; var types = new HashSet<int>();
		for (int c = 0; c < rounds; c++)
		{
			int seed = seed0 + c, kind = Kind(seed);
			string nat = Case(seed, true, p), man = Case(seed, false, p);
			if (nat == "" && man == "") continue;
			done++; per[kind]++;
			if (nat == man) continue;
			bad++;
			if (badPer[kind]++ < 4) { int k = 0; while (k < nat.Length && k < man.Length && nat[k] == man[k]) k++; k = Math.Max(0, k - 60); Console.WriteLine("[ITEM-DIFF] MISMATCH " + Names[kind] + " seed " + seed + "\n  native  " + nat.Substring(k, Math.Min(300, nat.Length - k)) + "\n  vanilla " + man.Substring(k, Math.Min(300, man.Length - k))); }
		}
		Console.WriteLine("[ITEM-DIFF] DONE cases " + done + " bad " + bad + " threw (both) " + _threw + " glowing types " + _glowing.Length + " dust " + _dust + " lights " + _lights + " items " + _spawned + " npcs " + _npcs + " crafts " + _crafts + " popups " + _popped + " particles " + _sparks + " in " + watch.Elapsed.TotalSeconds.ToString("0") + " s");
		var sb = new StringBuilder("[ITEM-DIFF] per method"); for (int k = 0; k < Names.Length; k++) sb.Append(' ').Append(Names[k]).Append(' ').Append(per[k]).Append('/').Append(badPer[k]);
		Console.WriteLine(sb); Console.Out.Flush();
		Environment.Exit(0);
	}
}
