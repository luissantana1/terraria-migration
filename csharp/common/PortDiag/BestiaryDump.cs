using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;
using Terraria.GameContent.Bestiary;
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
//   F  <filter> <forcedDisplay: - 0 1> <name> <fits: a 0/1 per entry, in entry order>
//   S  <step> <hidden 0|1> <name> <ranks: a dense rank per entry, equal ranks = Compare 0>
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
				.Append(Esc(Language.GetTextValue(filter.GetDisplayNameKey()))).Append('\t').Append(fits).Append('\n');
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

		File.WriteAllText(path, sb.ToString());
		Console.WriteLine("[BESTIARY-DUMP] wrote " + path + ": entries " + entries.Count + ", filters " + filters.Count + ", sort steps " + steps.Count);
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
