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
		// 14b: numbers, before vanilla fits them to the world's difficulty.
		("NPC.cs", 1, "\t\tlife = lifeMax;\n\t\tdefDamage = damage;", "\t\t" + H + "NpcNumbers(this, type); life = lifeMax;\n\t\tdefDamage = damage;"),
		("NPC.cs", 1, "\t\tnetID = id;\n\t\tlifeMax = life;", "\t\tnetID = id;\n\t\tlifeMax = life; " + H + "NpcNumbers(this, id);"),
		("Projectile.cs", 1, "\t\tmaxPenetrate = penetrate;", "\t\t" + H + "ProjectileNumbers(this); maxPenetrate = penetrate;"),
		("Recipe.cs", 1, "\t\tCreateReverseWallRecipes();", "\t\t" + H + "Recipes(); CreateReverseWallRecipes();"),
		("ItemDropDatabase.cs", 1, "\t\tTrimDuplicateRulesForNegativeIDs();", "\t\tTrimDuplicateRulesForNegativeIDs(); " + H + "Drops(this);"),
		("Chest.cs", 1, "\t\tfor (int num14 = 0; num14 < num; num14++)", "\t\tnum = " + H + "Shop(this, type, num); for (int num14 = 0; num14 < num; num14++)"),
	};
}
