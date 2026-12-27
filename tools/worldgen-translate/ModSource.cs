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
		("NPC.cs", 1, "\t\tlife = lifeMax;\n\t\tdefDamage = damage;", "\t\t" + H + "NpcNumbers(this, type, modKind); life = lifeMax;\n\t\tdefDamage = damage;"),
		("NPC.cs", 1, "\t\tnetID = id;\n\t\tlifeMax = life;", "\t\tnetID = id;\n\t\tlifeMax = life; " + H + "NpcNumbers(this, id, id);"),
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
		// 14c-2: the same for NPCs. While an NPC of a mod is updated, struck and talked to, vanilla sees the kind it is like; when it dies its own, so that the
		// other's drops, marks and achievements stay the other's.
		("NPC.cs", 1, "\tpublic void SetDefaults(int Type, NPCSpawnParams spawnparams = default(NPCSpawnParams))\n\t{", "\tpublic void SetDefaults(int Type, NPCSpawnParams spawnparams = default(NPCSpawnParams))\n\t{ int modKind = Type; Type = " + H + "NpcLike(this, Type);"),
		("NPC.cs", 1, "\t\tScaleStats(spawnparams.playerCountForMultiplayerDifficultyOverride, spawnparams.difficultyOverride);\n\t\tlife = lifeMax;\n\t}", "\t\tScaleStats(spawnparams.playerCountForMultiplayerDifficultyOverride, spawnparams.difficultyOverride);\n\t\tlife = lifeMax; " + H + "NpcMade(this, modKind);\n\t}"),
		("NPC.cs", 1, "\tpublic void UpdateNPC(int i)\n\t{", "\tpublic void UpdateNPC(int i) { " + H + "EnterNpc(this, true); UpdateNPCOfVanilla(i); " + H + "LeaveNpc(this); } public void UpdateNPCOfVanilla(int i)\n\t{"),
		("NPC.cs", 1, "\t\t\treturn StrikeNPC_Inner(Damage, knockBack, hitDirection, crit, fromNet, owner);", "\t\t\t" + H + "EnterNpc(this, true); var struck = StrikeNPC_Inner(Damage, knockBack, hitDirection, crit, fromNet, owner); " + H + "LeaveNpc(this); return struck;"),
		("NPC.cs", 1, "\tpublic void HitEffect(int hitDirection = 0, double dmg = 10.0)\n\t{", "\tpublic void HitEffect(int hitDirection = 0, double dmg = 10.0) { " + H + "EnterNpc(this, true); HitEffectOfVanilla(hitDirection, dmg); " + H + "LeaveNpc(this); " + H + "NpcHit(this, hitDirection, dmg); } public void HitEffectOfVanilla(int hitDirection, double dmg)\n\t{"),
		("NPC.cs", 1, "\tpublic void NPCLoot()\n\t{", "\tpublic void NPCLoot() { " + H + "EnterNpc(this, false); if (" + H + "PreLoot(this)) NPCLootOfVanilla(); " + H + "LeaveNpc(this); } public void NPCLootOfVanilla()\n\t{"),
		("NPC.cs", 1, "\tpublic string GetChat()\n\t{", "\tpublic string GetChat() { string own = " + H + "Chat(this); if (own != null) return own; " + H + "EnterNpc(this, true); own = GetChatOfVanilla(); " + H + "LeaveNpc(this); return own; } public string GetChatOfVanilla()\n\t{"),
		("NPC.cs", 1, "\tpublic static int TypeToDefaultHeadIndex(int type)\n\t{", "\tpublic static int TypeToDefaultHeadIndex(int type)\n\t{ int own = " + H + "NpcHead(type); if (own > 0) return own; type = " + H + "NpcLikeKind(type);"),
		("NPC.cs", 1, "\t\t\tSpawnAnNPC(spawnTileX, spawnTileY, type, spawnWallType, xRange, player.whoAmI);", "\t\t\tif (!" + H + "Spawn(this, player, spawnTileX, spawnTileY)) SpawnAnNPC(spawnTileX, spawnTileY, type, spawnWallType, xRange, player.whoAmI);"),
		("Main.cs", 1, "\t\t\tWorldGen.prioritizedTownNPCType = num42;", "\t\t\tWorldGen.prioritizedTownNPCType = " + H + "Arrivals(num42);"),
		("Player.cs", 1, "\tpublic void StatusFromNPC(NPC npc)\n\t{", "\tpublic void StatusFromNPC(NPC npc) { " + H + "EnterNpc(npc, true); StatusFromNPCOfVanilla(npc); " + H + "LeaveNpc(npc); " + H + "NpcHitPlayer(npc, this); } public void StatusFromNPCOfVanilla(NPC npc)\n\t{"),
		("ShopHelper.cs", 1, "\t\tProcessMood(player, npc);", "\t\t" + H + "EnterNpc(npc, true); ProcessMood(player, npc); " + H + "LeaveNpc(npc);"),
		("ContentSamples.cs", 1, "NPCID.Search.GetName(nPC.netID)", H + "NpcKey(nPC.netID)"),
		("NPCInteractions.cs", 1, "NPCID.Search.GetName(talkNPC.netID)", "NPCID.Search.GetName(" + H + "NpcLikeKind(talkNPC.netID))"),
		("NPCInteractions.cs", 1, "\t\tShop(227, 25, \"GameUI.PainterDecor\");", "\t\tShop(227, 25, \"GameUI.PainterDecor\"); for (int n = 0; n < " + H + "Shops(); n++) Shop(" + H + "ShopOwner(n), 26 + n);"),
	};
	static string Around(string call) => "{ " + H + "EnterProjectile(this); " + call + "; " + H + "LeaveProjectile(this); } ";
}
