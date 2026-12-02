using System;
using Terraria;

namespace Terraria.PortDiag;

// ABI 37 (plans/59, Tier B sweep D1 (a), recipes): every row of managed `Main.recipe` after Recipe.SetupRecipes (the
// vanilla AddRecipe rows in order, the reverse recipes after their sources) against the native book (rust item/recipe_export.rs,
// the table plus the reverse recipes). Compared per recipe: the result (type, stack), the ingredients in order (type, stack),
// the accepted groups in order (RegisteredId), the crafting station, the flags (the eleven bools), and the shimmer results.
// Runs from ItemRecordBridge.SelfCheck when RECIPE_SWEEP=1, once, and prints one summary line.
internal static unsafe class RecipeSweep
{
	private const int MaxIngredients = 15, MaxGroups = 15;
	private static bool _done;

	/// Runs the sweep once when RECIPE_SWEEP=1. Returns true when the sweep is off, or it passed.
	internal static bool RunIfRequested()
	{
		if (_done || PortDiagEnv.Get("RECIPE_SWEEP") != "1") return true;
		_done = true;
		int rows = 0, mismatches = 0;
		string first = null;
		int native = RecipeBridge.trs_recipe_count();
		int managed = Recipe.numRecipes;
		if (native < 0) { Console.WriteLine("[RECIPE] sweep: native book error " + native); return false; }
		if (native != managed) { mismatches++; first = "count managed " + managed + " native " + native; }
		int n = Math.Min(native, managed);
		for (int i = 0; i < n; i++)
		{
			rows++;
			RecipeBridge.RecipeOut o = default;
			if (RecipeBridge.trs_recipe_get(i, &o) != 0) { mismatches++; first ??= "row " + i + " native get failed"; continue; }
			string diff = Compare(Main.recipe[i], o);
			if (diff != null)
			{
				mismatches++;
				first ??= "row " + i + ": " + diff;
			}
		}
		Console.WriteLine("[RECIPE] sweep: rows " + rows + " (managed " + managed + ", native " + native + "), mismatches " + mismatches
			+ (first == null ? "" : ", first " + first));
		return mismatches == 0;
	}

	/// The first difference between a managed recipe and a native row, or null when they are equal.
	private static string Compare(Recipe r, RecipeBridge.RecipeOut o)
	{
		if (r.createItem.type != o.ResultType) return "result type " + r.createItem.type + " vs " + o.ResultType;
		if (r.createItem.stack != o.ResultStack) return "result stack " + r.createItem.stack + " vs " + o.ResultStack;

		int k = 0;
		for (int j = 0; j < MaxIngredients && r.requiredItem[j].type != 0; j++, k++)
		{
			if (k >= o.IngredientCount) return "extra ingredient " + j;
			if (r.requiredItem[j].type != o.Ingredients[2 * k]) return "ingredient " + j + " type " + r.requiredItem[j].type + " vs " + o.Ingredients[2 * k];
			if (r.requiredItem[j].stack != o.Ingredients[2 * k + 1]) return "ingredient " + j + " stack " + r.requiredItem[j].stack + " vs " + o.Ingredients[2 * k + 1];
		}
		if (k != o.IngredientCount) return "ingredient count " + k + " vs " + o.IngredientCount;

		k = 0;
		for (int j = 0; j < MaxGroups && r.acceptedGroups[j] >= 0; j++, k++)
		{
			if (k >= o.GroupCount) return "extra group " + j;
			if (r.acceptedGroups[j] != o.Groups[k]) return "group " + j + " " + r.acceptedGroups[j] + " vs " + o.Groups[k];
		}
		if (k != o.GroupCount) return "group count " + k + " vs " + o.GroupCount;

		if (r.requiredTile != o.Station) return "station " + r.requiredTile + " vs " + o.Station;

		int flags = (r.needHoney ? 1 : 0) | (r.needWater ? 2 : 0) | (r.needLava ? 4 : 0) | (r.needTorchGodsFavor ? 8 : 0)
			| (r.alchemy ? 16 : 0) | (r.needSnowBiome ? 32 : 0) | (r.needGraveyardBiome ? 64 : 0) | (r.needMechdusa ? 128 : 0)
			| (r.notDecraftable ? 256 : 0) | (r.crimson ? 512 : 0) | (r.corruption ? 1024 : 0);
		if (flags != o.Flags) return "flags " + flags + " vs " + o.Flags;

		int shimmer = r.customShimmerResults == null ? 0 : r.customShimmerResults.Count;
		if (shimmer != o.ShimmerCount) return "shimmer count " + shimmer + " vs " + o.ShimmerCount;
		for (int s = 0; s < shimmer; s++)
		{
			Item item = r.customShimmerResults[s];
			if (item.type != o.Shimmer[2 * s] || item.stack != o.Shimmer[2 * s + 1])
				return "shimmer " + s + " " + item.type + "x" + item.stack + " vs " + o.Shimmer[2 * s] + "x" + o.Shimmer[2 * s + 1];
		}
		return null;
	}
}
