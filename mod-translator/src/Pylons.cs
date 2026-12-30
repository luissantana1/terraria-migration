// Pylons (`ModPylon`): the game has them as `pylon = { npcs = 2 }` of a tile like vanilla's; townspeople sell them.
using System.Collections.Generic; using System.Globalization; using System.Linq;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	/// Who sells pylons in vanilla: all with a shop but the travelling merchant, the skeleton merchant and the tavernkeep.
	static readonly string[] PylonSellers = { "Merchant", "ArmsDealer", "Dryad", "Demolitionist", "Clothier", "GoblinTinkerer", "Wizard", "Mechanic", "SantaClaus", "Truffle", "Steampunker", "DyeTrader", "PartyGirl", "Cyborg", "Painter", "WitchDoctor", "Pirate", "Stylist", "Golfer", "BestiaryGirl", "Princess" };

	void Pylon(INamedTypeSymbol t)
	{
		string name = Names[t]; if (Picture(t, name + "_tile") == null) { Report.Miss(t.Name, "a pylon without a picture of its own"); Gone.Add("tile:" + name); return; }
		Picture(t, name + "_tile_crystal", "_Crystal"); Picture(t, name + "_tile_map", "_MapIcon");
		var o = new Table { ["name"] = name, ["like"] = "TeleportationPylon", ["title"] = Text(t, "Tiles", "MapEntry") is { Length: > 0 } s ? Media.Plain(s) : System.Text.RegularExpressions.Regex.Replace(t.Name.Replace("Tile", ""), "([a-z0-9])([A-Z])", "$1 $2") };
		concrete = t; var b = new Built(); Build(Own(t, "SetStaticDefaults"), b, new(SymbolEqualityComparer.Default));
		// The item is often said by a property of the mod's own base class.
		object item = b.Drop ?? Of(t, "AssociatedItem", Value); string drop = item == null ? null : Vanilla("ItemID", item); if (drop != null) o["drop"] = drop; else Report.Miss(t.Name, "the item of this pylon");
		if (Of(t, "LightColor", x => Bare(x) is IObjectCreationOperation { Arguments: { Length: >= 3 } a } ? a.Take(3).Select(v => Told(v.Value)).ToArray() : null) is object[] c && c.All(v => v is float or double)) o["light"] = new Plain("[" + string.Join(", ", c.Select(v => System.Convert.ToDouble(v).ToString("0.0###", CultureInfo.InvariantCulture))) + "]"); else o["light"] = new Plain("[1.0, 1.0, 1.0]");
		int npcs = 2; if (Own(t, "ValidTeleportCheck_NPCCount") is { } count) { inFile.Add(count); if (Only(count) is { } any && Value(any) is true) npcs = 0; else Report.Miss(Where(count), "how many townspeople it needs; here two, as vanilla's"); }
		o["pylon"] = new Plain($"{{ npcs = {npcs} }}"); Add("tiles.toml", "tile", o); Report.Did("pylons");
		if (Own(t, "ValidTeleportCheck_BiomeRequirements") is { } place) { inFile.Add(place); Report.Note(Where(place), "this pylon works in any biome here"); }
		if (Own(t, "GetNPCShopEntry") is not { } sold) { Report.Miss(t.Name, "nobody sells this pylon"); return; }
		inFile.Add(sold); if (drop == null || Only(sold) is not { } entry || Bare(entry) is not IObjectCreationOperation { Arguments: var with }) return;
		var when = with.Skip(1).SelectMany(x => Each(x.Value)).ToArray();
		foreach (string npc in PylonSellers)
		{
			var row = new Table { ["npc"] = npc, ["item"] = drop }; if (!unsure.TryGetValue(npc, out var all)) unsure[npc] = all = new();
			if (when.Length > 0) { row["asks"] = all.Count; all.Add((when, sold)); } Add("shops.toml", "sell", row); Report.Did("things that are sold");
		}
		
	}
	static IEnumerable<IOperation> Each(IOperation o) => Bare(o) is IArrayCreationOperation { Initializer: { } all } ? all.ElementValues.SelectMany(Each) : new[] { o };
	T Of<T>(INamedTypeSymbol t, string property, System.Func<IOperation, T> read) where T : class => Own(t, "get_" + property) is { } g && Only(g) is { } o ? read(o) : null;
}
