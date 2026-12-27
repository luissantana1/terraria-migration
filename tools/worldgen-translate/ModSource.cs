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
		("Projectile.cs", 1, "\t\tmaxPenetrate = penetrate;", "\t\t" + H + "ProjectileNumbers(this, modKind); maxPenetrate = penetrate;"),
		("Recipe.cs", 1, "\t\tCreateReverseWallRecipes();", "\t\t" + H + "Recipes(); CreateReverseWallRecipes();"),
		("ItemDropDatabase.cs", 1, "\t\tTrimDuplicateRulesForNegativeIDs();", "\t\tTrimDuplicateRulesForNegativeIDs(); " + H + "Drops(this);"),
		("Chest.cs", 1, "\t\tfor (int num14 = 0; num14 < num; num14++)", "\t\tnum = " + H + "Shop(this, type, num); for (int num14 = 0; num14 < num; num14++)"),
		// 14c-1: a mod's projectile is made as the one of vanilla it is like, and vanilla's code about its kind sees that one's number (`EnterProjectile` to
		// `LeaveProjectile`). `Kill` and the others leave in many places, so each becomes a method around vanilla's.
		("Projectile.cs", 1, "\tpublic void SetDefaults(int Type)\n\t{", "\tpublic void SetDefaults(int Type)\n\t{ int modKind = Type; Type = " + H + "ProjectileLike(this, Type);"),
		("Projectile.cs", 1, "\tpublic void AI()\n\t{", "\tpublic void AI() { if (" + H + "PreProjectileAI(this)) " + Around("AIOfVanilla()") + H + "PostProjectileAI(this); } public void AIOfVanilla()\n\t{"),
		("Projectile.cs", 1, "\tpublic void Kill()\n\t{", "\tpublic void Kill() { if (active && " + H + "PreKill(this)) " + Around("KillOfVanilla()") + "} public void KillOfVanilla()\n\t{"),
		("Projectile.cs", 1, "\tpublic void HandleMovement(Vector2 wetVelocity)\n\t{", "\tpublic void HandleMovement(Vector2 wetVelocity) " + Around("HandleMovementOfVanilla(wetVelocity)") + " public void HandleMovementOfVanilla(Vector2 wetVelocity)\n\t{"),
		("Projectile.cs", 1, "\tpublic void StatusNPC(int i)\n\t{", "\tpublic void StatusNPC(int i) " + Around("StatusNPCOfVanilla(i)") + " public void StatusNPCOfVanilla(int i)\n\t{"),
		("Projectile.cs", 1, "\tpublic void StatusPvP(int i)\n\t{", "\tpublic void StatusPvP(int i) " + Around("StatusPvPOfVanilla(i)") + " public void StatusPvPOfVanilla(int i)\n\t{"),
		("Projectile.cs", 1, "\tpublic void StatusPlayer(Player player)\n\t{", "\tpublic void StatusPlayer(Player player) " + Around("StatusPlayerOfVanilla(player)") + " public void StatusPlayerOfVanilla(Player player)\n\t{"),
		("Projectile.cs", 1, "\t\t\tif (lastVelocity != velocity)\n\t\t\t{\n\t\t\t\tflag = true;", "\t\t\tif (lastVelocity != velocity && " + H + "TileCollide(this, lastVelocity))\n\t\t\t{\n\t\t\t\tflag = true;"),
		("Projectile.cs", 1, "\t\tMain.player[owner].TagEffectStack.OnHit(this, targetNPC, num7);", "\t\t" + H + "ProjectileHitNPC(this, targetNPC, num41, num5, crit); Main.player[owner].TagEffectStack.OnHit(this, targetNPC, num7);"),
		("Projectile.cs", 1, "\t\t\t\tStatusPvP(i);", "\t\t\t\tStatusPvP(i); " + H + "ProjectileHitPlayer(this, Main.player[i]);"),
		("Projectile.cs", 1, "\t\t\t\tStatusPlayer(Main.player[myPlayer]);", "\t\t\t\tStatusPlayer(Main.player[myPlayer]); " + H + "ProjectileHitPlayer(this, Main.player[myPlayer]);"),
		("Projectile.cs", 1, "\t\t\tStatusPlayer(localPlayer);", "\t\t\tStatusPlayer(localPlayer); " + H + "ProjectileHitPlayer(this, localPlayer);"),
		// Where the shot is ready: place, speed, kind, damage; the ammunition is taken.
		("Player.cs", 1, "\t\tif (projToShoot == 17)\n\t\t{\n\t\t\tpointPosition.X", "\t\tif (!" + H + "Shoot(this, sItem, pointPosition, num4, num5, projToShoot, Damage, KnockBack)) return; if (projToShoot == 17)\n\t\t{\n\t\t\tpointPosition.X"),
		("Player.cs", 1, "\t\treturn ItemCheck_CheckCanUse_Inner(sItem, ignoreCursed);", "\t\treturn ItemCheck_CheckCanUse_Inner(sItem, ignoreCursed) && " + H + "CanUseItem(this, sItem);"),
		("Player.cs", 1, "\t\tbool flag = ItemCheck_CheckCanUse_Inner(sItem, ignoreCursed);", "\t\tbool flag = ItemCheck_CheckCanUse_Inner(sItem, ignoreCursed) && " + H + "CanUseItem(this, sItem);"),
		("Player.cs", 1, "\t\t\t\tItemCheck_StartActualUse(item);", "\t\t\t\tItemCheck_StartActualUse(item); " + H + "UseItem(this, item);"),
		("Player.cs", 1, "\t\tItemCheck_AutoReuseLogic(item);", "\t\tItemCheck_AutoReuseLogic(item); " + H + "HoldItem(this, item);"),
		("Player.cs", 1, "\t\t\tApplyNPCOnHitEffects(sItem, itemRectangle, damage, knockBack, nPC, num3, num4);", "\t\t\tApplyNPCOnHitEffects(sItem, itemRectangle, damage, knockBack, nPC, num3, num4); " + H + "ItemHitNPC(this, sItem, nPC, num4, knockBack, crit);"),
		("Player.cs", 1, "\t\t\tif (buffType[j] == 1)\n\t\t\t{\n\t\t\t\tlavaImmune = true;", "\t\t\t" + H + "PlayerBuff(this, j); if (buffType[j] == 1)\n\t\t\t{\n\t\t\t\tlavaImmune = true;"),
		("NPC.cs", 1, "\t\t\tif (lowerBuffTime)\n\t\t\t{\n\t\t\t\tbuffTime[i]--;\n\t\t\t}", "\t\t\tif (lowerBuffTime)\n\t\t\t{\n\t\t\t\tbuffTime[i]--; " + H + "NPCBuff(this, i);\n\t\t\t}"),
	};
	static string Around(string call) => "{ " + H + "EnterProjectile(this); " + call + "; " + H + "LeaveProjectile(this); } ";
}
