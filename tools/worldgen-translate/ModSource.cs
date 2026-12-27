// Plan 82, step 14: the places where mods' hooks are called (ModHooks.cs), put into vanilla's text before the translator reads it. As in NetSource.cs, every rule
// must fit exactly as often as it says. Each stays on its line, so messages that name a line of vanilla stay right.
static class ModSource
{
	const string H = "Terraria.Host.ModHooks.";
	public static readonly (string file, int times, string from, string to)[] Rules =
	{
		// `NPC.AI` has one caller and leaves in 143 places, so the hooks stand around the call.
		("NPC.cs", 1, "\t\tAI();\n", "\t\tif (" + H + "PreAI(this)) AI(); " + H + "PostAI(this);\n"),
		// A mod's item has no field in `ItemID`: its name is `mod:name`.
		("ContentSamples.cs", 1, "ItemID.Search.GetName(item.type)", H + "ItemKey(item.type)"),
	};
}
