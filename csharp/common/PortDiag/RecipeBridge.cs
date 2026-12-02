using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Terraria;

namespace Terraria.PortDiag;

// ABI 37 (plans/59 step 5, recipes, live route): the native book (rust item/recipe_export.rs) populates the AddRecipe rows
// of Recipe.SetupRecipes when RECIPE_LIVE=1. The rewriter (tools/rewriter, mode recipe-live) routes the body here after
// `SetupTileInheritance();` and jumps to `RecipePost:`, so the pristine post-steps (quick lookups, materials, crafted sets,
// material fields, decraft order, shimmer sets) run managed over the populated rows. The reverse recipes are in the book,
// so the managed CreateReverse* calls are skipped in this route. The state is checked by RecipeSweep (run from
// ItemRecordBridge.SelfCheck when RECIPE_SWEEP=1), which reads the managed rows back.
internal static unsafe class RecipeBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_recipe_count();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_recipe_get(int index, RecipeOut* o);

	[StructLayout(LayoutKind.Sequential)]
	internal struct RecipeOut
	{
		public int ResultType, ResultStack, Station, Flags, IngredientCount;
		public fixed int Ingredients[30];
		public int GroupCount;
		public fixed int Groups[15];
		public int ShimmerCount;
		public fixed int Shimmer[16];
	}

	private const int FlagHoney = 1, FlagWater = 2, FlagLava = 4, FlagTorchGodsFavor = 8, FlagAlchemy = 16, FlagSnow = 32,
		FlagGraveyard = 64, FlagMechdusa = 128, FlagNotDecraftable = 256, FlagCrimson = 512, FlagCorruption = 1024;

	/// True when the live route is on (RECIPE_LIVE=1).
	internal static bool Live => PortDiagEnv.Get("RECIPE_LIVE") == "1";

	/// Populates `Main.recipe[0..numRecipes)` from the native book, in the order `AddRecipe` would have added them. Throws
	/// on a native error (the start-up fails loudly; a missing row is not a default).
	internal static void Populate()
	{
		int count = trs_recipe_count();
		if (count < 0) throw new InvalidOperationException("recipe book: native error " + count);
		if (count > Recipe.maxRecipes) throw new InvalidOperationException("recipe book: " + count + " rows, capacity " + Recipe.maxRecipes);
		for (int i = 0; i < count; i++)
		{
			RecipeOut o = default;
			int rc = trs_recipe_get(i, &o);
			if (rc != 0) throw new InvalidOperationException("recipe book: row " + i + " error " + rc);
			Recipe r = new Recipe();
			r.createItem.SetDefaults(o.ResultType);
			r.createItem.stack = o.ResultStack;
			for (int k = 0; k < o.IngredientCount; k++)
			{
				r.requiredItem[k].SetDefaults(o.Ingredients[2 * k]);
				r.requiredItem[k].stack = o.Ingredients[2 * k + 1];
			}
			for (int k = 0; k < o.GroupCount; k++) r.acceptedGroups[k] = o.Groups[k];
			r.requiredTile = o.Station;
			r.needHoney = (o.Flags & FlagHoney) != 0;
			r.needWater = (o.Flags & FlagWater) != 0;
			r.needLava = (o.Flags & FlagLava) != 0;
			r.needTorchGodsFavor = (o.Flags & FlagTorchGodsFavor) != 0;
			r.alchemy = (o.Flags & FlagAlchemy) != 0;
			r.needSnowBiome = (o.Flags & FlagSnow) != 0;
			r.needGraveyardBiome = (o.Flags & FlagGraveyard) != 0;
			r.needMechdusa = (o.Flags & FlagMechdusa) != 0;
			r.notDecraftable = (o.Flags & FlagNotDecraftable) != 0;
			r.crimson = (o.Flags & FlagCrimson) != 0;
			r.corruption = (o.Flags & FlagCorruption) != 0;
			if (o.ShimmerCount > 0)
			{
				r.customShimmerResults = new List<Item>();
				for (int s = 0; s < o.ShimmerCount; s++) r.AddCustomShimmerResult(o.Shimmer[2 * s], o.Shimmer[2 * s + 1]);
			}
			Main.recipe[Recipe.numRecipes] = r;
			if (r.requiredTile >= 0) Recipe.TileUsedInRecipes[r.requiredTile] = true;
			Recipe.numRecipes++;
		}
		Console.WriteLine("[RECIPE] live: populated " + count + " rows natively");
	}
}
