using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;
using Terraria.GameContent.Bestiary;
using Terraria.GameContent.ItemDropRules;
using Terraria.Localization;

namespace Terraria.PortDiag;

// Plan 72, 10a.9 item 2 (bestiary entries from the runtime, option a): BESTIARY_DUMP=<path> writes vanilla's bestiary database
// as TSV once, after `BestiaryDatabaseNPCsPopulator.AddDropOverrides` (Main.cs, the Load method; the hook is inserted by
// `tools/rewriter --mode bestiary-dump`). Read-only: it calls the entries' own data members and the filters and sort steps'
// own FitsFilter and Compare; it changes no state that the game reads (the UpdateBeforeSorting calls are the ones vanilla's
// SortEntries makes before every sort, and the tracker is untouched). Unset, the hook is one environment read and returns.
//
// Layout (one record per line, fields tab-separated, text escaped with \\ \t \n):
//   H  bestiary-dump v1 <entries> <filters> <sortSteps>
//   E  <index> <netIds: comma list or -> <displayIndex or -> <hasBackground 0|1> <provider type or -> <quickUnlock 0|1 or -> <killsNeeded or -> <name> <unlockState at a fresh tracker>
//   V  <index> <unlockState 0-4> <iconUnlocked 0|1> <hoverText>       (the icon's answers for each unlock state, the info as given)
//   I  <index> <element position> <type> <category 0-6> <priority>     (category = vanilla's BestiaryInfoCategory order)
//   Q  <index> <unlockState 0-4> <search string, lower-cased>       (one line per IProvideSearchFilterString answer, per state)
//   F  <filter> <forcedDisplay: - 0 1> <name> <fits: a 0/1 per entry, in entry order> <image: - or texture|x,y,w,h>
//      (the image is `GetImage()`'s framed texture: the asset name and the source rectangle; plan 72 10a.9 follow-up item 6)
//   S  <step> <hidden 0|1> <name> <ranks: a dense rank per entry, equal ranks = Compare 0>
//   P  <index> <rule>                                  (the provider's rule inputs, plan 72 10a.9 follow-up item 6; see `Rule`)
//   R  <index> <element position> <payload>            (the data an info row reads, plan 72 10a.9 round 3 item 3; see `InfoPayload`)
// InfoPayload (the letter, then the values): `S` NPC stats (npcId, lifeMax, defense, damage, knockbackResist, monetaryValue, hideStats
// 0|1: NPCStatsReportInfoElement), `T` flavour text (the language key: FlavorTextBestiaryInfoElement), `D` a drop (itemId, stackMin,
// stackMax, dropRate, the number of conditions, show 0|1 (every condition's CanShowItemDropInUI: ItemDropBestiaryInfoElement.ShouldShowItem),
// the number of descriptions, then the descriptions: each non-blank GetConditionDescription() of the non-null conditions, in order, as
// UIBestiaryInfoItemLine.SetBestiaryNotesOnItemCache reads them; English at dump time), `N` a spawn condition (the name key, the filter
// icon frame x, y and HideInPortraitInfo 0|1: FilterProviderInfoElement), `A` a rare spawn (the rarity level: RareSpawnBestiaryInfoElement),
// `C` an item from catching the NPC (the item id: ItemFromCatchingNPCBestiaryInfoElement), `K` the kill counter (the NPC net id:
// NPCKillCounterInfoElement._instance.netID), `L` the name plate (the language key and the NPC net id: NamePlateInfoElement).
// Floats are written with "R" (round-trip).
// Rule (leaves, and `highest:` followed by the leaves joined by '|'): `common:<quick 0|1>:<needed>` (the kill rule),
// `critter` (the nearby flag), `town` (the chat flag), `gold:<gold net id>:<normal net ids, comma>:<gold set net ids, comma>`,
// `salamander:<needed>` (the kill rule; its in-world cavern check is not dumped, the cavern types are random per world),
// `static` (no rule: the entry keeps the unlock state of a fresh tracker). Net ids are the NPC types the tracker rows index.
// The ranks are the order the sort steps give: a step's Compare is only read through the ranks, so the client's compare
// is `rank[x] - rank[y]`, which equals the sign of vanilla's Compare for a total preorder (checked by the converter).
internal static class BestiaryDump
{
	internal static void Run(BestiaryDatabase db)
	{
		string path = Environment.GetEnvironmentVariable("BESTIARY_DUMP");
		if (string.IsNullOrEmpty(path) || db == null) return;
		var sb = new StringBuilder();
		List<BestiaryEntry> entries = db.Entries;
		var filters = db.Filters;
		var steps = db.SortSteps;
		sb.Append("H\tbestiary-dump v1\t").Append(entries.Count).Append('\t').Append(filters.Count).Append('\t').Append(steps.Count).Append('\n');

		// Entries in the database's order (`_originalEntriesList`), with the info their screen reads.
		for (int i = 0; i < entries.Count; i++)
		{
			BestiaryEntry e = entries[i];
			var netIds = new List<string>();
			foreach (IBestiaryInfoElement el in e.Info)
				if (el is NPCNetIdBestiaryInfoElement n) netIds.Add(n.NetId.ToString(CultureInfo.InvariantCulture));
			int display = -1;
			foreach (IBestiaryInfoElement el in e.Info)
				if (el is IBestiaryEntryDisplayIndex d) { display = d.BestiaryDisplayIndex; break; }
			bool hasBg = false;
			foreach (IBestiaryInfoElement el in e.Info)
				if (el is IBestiaryBackgroundImagePathAndColorProvider) { hasBg = true; break; }
			BestiaryUICollectionInfo info = e.UIInfoProvider != null ? e.UIInfoProvider.GetEntryUICollectionInfo() : default;
			// The provider's rule inputs: CommonEnemyUICollectionInfoProvider (kill count rule, GetUnlockStateByKillCount) only.
			string provider = e.UIInfoProvider == null ? "-" : e.UIInfoProvider.GetType().Name;
			string quick = "-", needed = "-";
			if (e.UIInfoProvider is CommonEnemyUICollectionInfoProvider common)
			{
				var t = typeof(CommonEnemyUICollectionInfoProvider);
				quick = ((bool)t.GetField("_quickUnlock", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(common) ? 1 : 0).ToString(CultureInfo.InvariantCulture);
				needed = ((int)t.GetField("_killCountNeededToFullyUnlock", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(common)).ToString(CultureInfo.InvariantCulture);
			}
			string name = "-";
			if (netIds.Count > 0 && int.TryParse(netIds[0], NumberStyles.Integer, CultureInfo.InvariantCulture, out int firstId))
				name = Esc(Lang.GetNPCName(firstId).Value);
			sb.Append("E\t").Append(i).Append('\t')
				.Append(netIds.Count == 0 ? "-" : string.Join(",", netIds)).Append('\t')
				.Append(display < 0 ? "-" : display.ToString(CultureInfo.InvariantCulture)).Append('\t')
				.Append(hasBg ? 1 : 0).Append('\t')
				.Append(Esc(provider)).Append('\t').Append(quick).Append('\t').Append(needed).Append('\t')
				.Append(name).Append('\t')
				.Append((int)info.UnlockState).Append('\n');
			sb.Append("P\t").Append(i).Append('\t').Append(Rule(e.UIInfoProvider)).Append('\n');
			// The icon's answers for each unlock state (its own GetUnlockState and GetHoverText over the given info).
			for (int st = 0; st <= 4; st++)
			{
				var si = new BestiaryUICollectionInfo { OwnerEntry = e, UnlockState = (BestiaryEntryUnlockState)st };
				bool iconUnlocked = e.Icon != null && e.Icon.GetUnlockState(si);
				string hover = e.Icon != null ? e.Icon.GetHoverText(si) ?? "" : "";
				sb.Append("V\t").Append(i).Append('\t').Append(st).Append('\t').Append(iconUnlocked ? 1 : 0).Append('\t').Append(Esc(hover)).Append('\n');
				// The search strings of the info at this unlock state (`BySearch` reads them; a null answer is no line).
				for (int k = 0; k < e.Info.Count; k++)
				{
					if (e.Info[k] is IProvideSearchFilterString sf)
					{
						string s = sf.GetSearchString(ref si);
						if (s != null) sb.Append("Q\t").Append(i).Append('\t').Append(st).Append('\t').Append(Esc(s.ToLowerInvariant())).Append('\n');
					}
				}
			}

			for (int k = 0; k < e.Info.Count; k++)
			{
				IBestiaryInfoElement el = e.Info[k];
				float priority = el is IBestiaryPrioritizedElement p ? p.OrderPriority : 0f;
				sb.Append("I\t").Append(i).Append('\t').Append(k).Append('\t').Append(el.GetType().Name).Append('\t')
					.Append(Category(el)).Append('\t')
					.Append(priority.ToString("R", CultureInfo.InvariantCulture)).Append('\n');
			}
		}

		// Filters: the forced display, the name and the fit of each entry (`FitsFilter` over the entries in order).
		for (int f = 0; f < filters.Count; f++)
		{
			var filter = filters[f];
			string forced = filter.ForcedDisplay.HasValue ? (filter.ForcedDisplay.Value ? "1" : "0") : "-";
			var fits = new StringBuilder();
			for (int i = 0; i < entries.Count; i++) fits.Append(filter.FitsFilter(entries[i]) ? '1' : '0');
			sb.Append("F\t").Append(f).Append('\t').Append(forced).Append('\t')
				.Append(Esc(Language.GetTextValue(filter.GetDisplayNameKey()))).Append('\t').Append(fits).Append('\t').Append(FilterImage(filter)).Append('\n');
		}

		// Sort steps: `UpdateBeforeSorting` once (as SortEntries does before each sort), then the dense ranks of the entries.
		for (int i = 0; i < entries.Count; i++)
			foreach (IBestiaryInfoElement el in entries[i].Info)
				if (el is IUpdateBeforeSorting u) u.UpdateBeforeSorting();
		for (int s = 0; s < steps.Count; s++)
		{
			var step = steps[s];
			var order = new List<int>(entries.Count);
			for (int i = 0; i < entries.Count; i++) order.Add(i);
			order.Sort((a, b) => { int c = step.Compare(entries[a], entries[b]); return c != 0 ? c : a.CompareTo(b); });
			var ranks = new int[entries.Count];
			int rank = 0;
			for (int j = 0; j < order.Count; j++)
			{
				if (j > 0 && step.Compare(entries[order[j - 1]], entries[order[j]]) != 0) rank++;
				ranks[order[j]] = rank;
			}
			var rs = new List<string>(entries.Count);
			foreach (int r in ranks) rs.Add(r.ToString(CultureInfo.InvariantCulture));
			sb.Append("S\t").Append(s).Append('\t').Append(step.HiddenFromSortOptions ? 1 : 0).Append('\t')
				.Append(Esc(Language.GetTextValue(step.GetDisplayNameKey()))).Append('\t').Append(string.Join(",", rs)).Append('\n');
		}

		// Info payloads (plan 72, round 3 item 3): the data the info rows read, per element that has one. Written after the sort steps
		// (which ran each element's UpdateBeforeSorting, so the stats are the ones vanilla's sorting sees).
		for (int i = 0; i < entries.Count; i++)
			for (int k = 0; k < entries[i].Info.Count; k++)
			{
				string payload = InfoPayload(entries[i].Info[k]);
				if (payload != null) sb.Append("R\t").Append(i).Append('\t').Append(k).Append('\t').Append(payload).Append('\n');
			}

		File.WriteAllText(path, sb.ToString());
		Console.WriteLine("[BESTIARY-DUMP] wrote " + path + ": entries " + entries.Count + ", filters " + filters.Count + ", sort steps " + steps.Count);
	}

	// One info element's payload (the layout above), or null when the element carries no data the rows read.
	private static string InfoPayload(IBestiaryInfoElement el)
	{
		var inv = CultureInfo.InvariantCulture;
		if (el is NPCStatsReportInfoElement st)
			return "S\t" + st.NpcId.ToString(inv) + "\t" + st.LifeMax.ToString(inv) + "\t" + st.Defense.ToString(inv) + "\t" + st.Damage.ToString(inv) + "\t"
				+ st.KnockbackResist.ToString("R", inv) + "\t" + st.MonetaryValue.ToString("R", inv) + "\t" + (st.HideStats ? "1" : "0");
		if (el is FlavorTextBestiaryInfoElement)
			return "T\t" + Esc(FieldUp(el, "_key") as string ?? "");
		if (el is ItemDropBestiaryInfoElement)
		{
			var d = (DropRateInfo)FieldUp(el, "_droprateInfo");
			int conditions = d.conditions == null ? 0 : d.conditions.Count;
			bool show = true;
			var notes = new List<string>();
			if (d.conditions != null)
				foreach (IItemDropRuleCondition c in d.conditions)
				{
					if (c == null) continue;
					if (!c.CanShowItemDropInUI()) show = false;
					string text = c.GetConditionDescription();
					if (!string.IsNullOrWhiteSpace(text)) notes.Add(Esc(text));
				}
			string tail = notes.Count == 0 ? "" : "\t" + string.Join("\t", notes);
			return "D\t" + d.itemId.ToString(inv) + "\t" + d.stackMin.ToString(inv) + "\t" + d.stackMax.ToString(inv) + "\t" + d.dropRate.ToString("R", inv) + "\t" + conditions.ToString(inv)
				+ "\t" + (show ? "1" : "0") + "\t" + notes.Count.ToString(inv) + tail;
		}
		if (el is FilterProviderInfoElement)
		{
			var frame = (Microsoft.Xna.Framework.Point)FieldUp(el, "_filterIconFrame");
			return "N\t" + Esc(FieldUp(el, "_key") as string ?? "") + "\t" + frame.X.ToString(inv) + "\t" + frame.Y.ToString(inv) + "\t" + (((FilterProviderInfoElement)el).HideInPortraitInfo ? "1" : "0");
		}
		if (el is RareSpawnBestiaryInfoElement r)
			return "A\t" + r.RarityLevel.ToString(inv);
		if (el is ItemFromCatchingNPCBestiaryInfoElement)
			return "C\t" + ((int)FieldUp(el, "_itemType")).ToString(inv);
		if (el is NPCKillCounterInfoElement)
			return "K\t" + ((Terraria.NPC)FieldUp(el, "_instance")).netID.ToString(inv);
		if (el is NamePlateInfoElement)
			return "L\t" + Esc(FieldUp(el, "_key") as string ?? "") + "\t" + ((int)FieldUp(el, "_npcNetId")).ToString(inv);
		return null;
	}

	// A field of the object or of its base classes (private fields of a base class are not found by the derived type's lookup).
	private static object FieldUp(object o, string name)
	{
		for (Type t = o.GetType(); t != null; t = t.BaseType)
		{
			var f = t.GetField(name, System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.DeclaredOnly);
			if (f != null) return f.GetValue(o);
		}
		return null;
	}

	// The filter's image (`IEntryFilter.GetImage`): the framed texture's asset name and source rectangle, or `-` (no image, or the
	// image could not be read). A `UIImageFramed` keeps the asset in `_texture` and the source in `_frame` (private fields).
	private static string FilterImage(object filter)
	{
		try
		{
			var get = filter.GetType().GetMethod("GetImage");
			if (get == null) return "-";
			object img = get.Invoke(filter, null);
			if (img == null) return "-";
			object asset = Field(img, "_texture");
			object frame = Field(img, "_frame");
			string name = asset.GetType().GetProperty("Name").GetValue(asset) as string;
			if (string.IsNullOrEmpty(name) || frame == null) return "-";
			var r = (Microsoft.Xna.Framework.Rectangle)frame;
			return Esc(name) + "|" + r.X + "," + r.Y + "," + r.Width + "," + r.Height;
		}
		catch (Exception)
		{
			return "-";
		}
	}

	// The provider's rule as the client's table reads it (see the layout above). A nested highest-of-multiple is written as `unknown`.
	private static string Rule(IBestiaryUICollectionInfoProvider p)
	{
		if (p == null) return "static";
		if (p is HighestOfMultipleUICollectionInfoProvider h)
		{
			var subs = (IBestiaryUICollectionInfoProvider[])Field(h, "_providers");
			var parts = new List<string>();
			foreach (IBestiaryUICollectionInfoProvider sub in subs)
			{
				if (sub is HighestOfMultipleUICollectionInfoProvider) return "unknown";
				parts.Add(Leaf(sub));
			}
			return "highest:" + string.Join("|", parts);
		}
		return Leaf(p);
	}

	private static string Leaf(IBestiaryUICollectionInfoProvider p)
	{
		switch (p)
		{
			case null: return "static";
			case CommonEnemyUICollectionInfoProvider c:
				return "common:" + ((bool)Field(c, "_quickUnlock") ? "1" : "0") + ":" + ((int)Field(c, "_killCountNeededToFullyUnlock")).ToString(CultureInfo.InvariantCulture);
			case CritterUICollectionInfoProvider: return "critter";
			case TownNPCUICollectionInfoProvider: return "town";
			case SalamanderShellyDadUICollectionInfoProvider sal:
				return "salamander:" + ((int)Field(sal, "_killCountNeededToFullyUnlock")).ToString(CultureInfo.InvariantCulture);
			case GoldCritterUICollectionInfoProvider g:
			{
				int gold = NetIdOf((string)Field(g, "_goldCritterPersistentId"));
				var normal = new List<string>();
				foreach (string pid in (string[])Field(g, "_normalCritterPersistentId")) normal.Add(NetIdOf(pid).ToString(CultureInfo.InvariantCulture));
				var set = new List<string>();
				foreach (int id in Terraria.ID.NPCID.Sets.GoldCrittersCollection) set.Add(id.ToString(CultureInfo.InvariantCulture));
				return "gold:" + gold.ToString(CultureInfo.InvariantCulture) + ":" + string.Join(",", normal) + ":" + string.Join(",", set);
			}
			default: return "static";
		}
	}

	// The NPC net id of a persistent id (`ContentSamples.NpcNetIdsByPersistentIds`), -1 when there is none.
	private static int NetIdOf(string persistentId)
	{
		return persistentId != null && Terraria.ID.ContentSamples.NpcNetIdsByPersistentIds.TryGetValue(persistentId, out int id) ? id : -1;
	}

	private static object Field(object o, string name)
	{
		return o.GetType().GetField(name, System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(o);
	}

	// vanilla UIBestiaryEntryInfoPage.GetBestiaryInfoCategory (the enum order is the group order).
	private static int Category(IBestiaryInfoElement el)
	{
		if (el is NPCPortraitInfoElement) return 1;
		if (el is FlavorTextBestiaryInfoElement) return 2;
		if (el is NamePlateInfoElement) return 0;
		if (el is ItemFromCatchingNPCBestiaryInfoElement) return 4;
		if (el is ItemDropBestiaryInfoElement) return 5;
		if (el is NPCStatsReportInfoElement || el is NPCKillCounterInfoElement) return 3;
		return 6;
	}

	private static string Esc(string s)
	{
		return s.Replace("\\", "\\\\").Replace("\t", "\\t").Replace("\n", "\\n").Replace("\r", "\\r");
	}
}
