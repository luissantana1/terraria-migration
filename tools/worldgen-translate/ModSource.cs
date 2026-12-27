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
		// 14c-3a: tiles and walls. A mod's tile has its own number in the world and stands in vanilla's lists; what goes by the number of one tile (dust, sounds,
		// whether it breaks) sees the one it is like (`EnterTile` to `LeaveTile`).
		("WorldGen.cs", 1, "\tpublic static void KillTile_PlaySounds(int i, int j, bool fail, Tile tileCache)\n\t{", "\tpublic static void KillTile_PlaySounds(int i, int j, bool fail, Tile tileCache) { int own = " + H + "EnterTile(tileCache); KillTile_PlaySoundsOfVanilla(i, j, fail, tileCache); " + H + "LeaveTile(tileCache, own); } public static void KillTile_PlaySoundsOfVanilla(int i, int j, bool fail, Tile tileCache)\n\t{"),
		("WorldGen.cs", 1, "\tpublic static int KillTile_GetTileDustAmount(bool fail, Tile tileCache)\n\t{", "\tpublic static int KillTile_GetTileDustAmount(bool fail, Tile tileCache) { int own = " + H + "EnterTile(tileCache); int n = KillTile_GetTileDustAmountOfVanilla(fail, tileCache); " + H + "LeaveTile(tileCache, own); return n; } public static int KillTile_GetTileDustAmountOfVanilla(bool fail, Tile tileCache)\n\t{"),
		("WorldGen.cs", 1, "\tpublic static int KillTile_MakeTileDust(int i, int j, Tile tileCache)\n\t{", "\tpublic static int KillTile_MakeTileDust(int i, int j, Tile tileCache) { int own = " + H + "EnterTile(tileCache); int n = KillTile_MakeTileDustOfVanilla(i, j, tileCache); " + H + "LeaveTile(tileCache, own); return n; } public static int KillTile_MakeTileDustOfVanilla(int i, int j, Tile tileCache)\n\t{"),
		("WorldGen.cs", 1, "\tprivate static void KillWall_PlaySounds(int i, int j, Tile tileCache)\n\t{", "\tprivate static void KillWall_PlaySounds(int i, int j, Tile tileCache) { int own = " + H + "EnterWall(tileCache); KillWall_PlaySoundsOfVanilla(i, j, tileCache); " + H + "LeaveWall(tileCache, own); } private static void KillWall_PlaySoundsOfVanilla(int i, int j, Tile tileCache)\n\t{"),
		("WorldGen.cs", 1, "\tprivate static void KillWall_MakeWallDust(int i, int j, Tile tileCache)\n\t{", "\tprivate static void KillWall_MakeWallDust(int i, int j, Tile tileCache) { int own = " + H + "EnterWall(tileCache); KillWall_MakeWallDustOfVanilla(i, j, tileCache); " + H + "LeaveWall(tileCache, own); } private static void KillWall_MakeWallDustOfVanilla(int i, int j, Tile tileCache)\n\t{"),
		("WorldGen.cs", 1, "\tprivate static int KillWall_GetItemDrops(Tile tileCache)\n\t{", "\tprivate static int KillWall_GetItemDrops(Tile tileCache)\n\t{ int own = " + H + "WallDrop(tileCache); if (own != 0) return own;"),
		("WorldGen.cs", 1, "\t\tsecondaryItemStack = 1;\n\t\tnoPrefix = false;\n\t\tint num = 0;", "\t\tsecondaryItemStack = 1;\n\t\tnoPrefix = false; dropItem = " + H + "TileDrop(tileCache, includeLargeObjectDrops); if (dropItem != 0) return;\n\t\tint num = 0;"),
		("WorldGen.cs", 1, "\tpublic static bool CanKillTile(int i, int j, out bool blockDamaged)\n\t{", "\tpublic static bool CanKillTile(int i, int j, out bool blockDamaged) { int own = " + H + "EnterTileAt(i, j); bool can = CanKillTileOfVanilla(i, j, out blockDamaged); " + H + "LeaveTileAt(i, j, own); return can; } public static bool CanKillTileOfVanilla(int i, int j, out bool blockDamaged)\n\t{"),
		("WorldGen.cs", 1, "\t\ttile.type = 0;\n\t\ttile.inActive(inActive: false);\n\t\tSquareTileFrame(i, j);\n\t\tCheckExploitDestroyQueue();", "\t\tint modKind = tile.type; tile.type = 0;\n\t\ttile.inActive(inActive: false);\n\t\tSquareTileFrame(i, j); " + H + "TileBroken(i, j, modKind);\n\t\tCheckExploitDestroyQueue();"),
		("WorldGen.cs", 1, "\tprivate static void TileFrameImportant(int i, int j, int type, Tile tileCache, bool resetFrame)\n\t{", "\tprivate static void TileFrameImportant(int i, int j, int type, Tile tileCache, bool resetFrame)\n\t{ if (" + H + "FrameTile(i, j, type)) return;"),
		("WorldGen.cs", 1, "\tprivate static void UpdateWorld_OvergroundTile(int i, int j, int wallDist)\n\t{", "\tprivate static void UpdateWorld_OvergroundTile(int i, int j, int wallDist)\n\t{ " + H + "TileTick(i, j);"),
		("WorldGen.cs", 1, "\t\t\t\tUpdateWorld_UndergroundTile(i3, j3, wallDist);", "\t\t\t\t" + H + "TileTick(i3, j3); UpdateWorld_UndergroundTile(i3, j3, wallDist);"),
		("Projectile.cs", 1, "\tpublic bool CanExplodeTile(int x, int y, bool explodeHardmodeOres = false)\n\t{", "\tpublic bool CanExplodeTile(int x, int y, bool explodeHardmodeOres = false) { int own = " + H + "EnterTileAt(x, y); bool can = CanExplodeTileOfVanilla(x, y, explodeHardmodeOres); " + H + "LeaveTileAt(x, y, own); return can; } public bool CanExplodeTileOfVanilla(int x, int y, bool explodeHardmodeOres)\n\t{"),
		("Player.cs", 1, "\tprivate int GetPickaxeDamage(int x, int y, int pickPower, int hitBufferIndex, Tile tileTarget)\n\t{", "\tprivate int GetPickaxeDamage(int x, int y, int pickPower, int hitBufferIndex, Tile tileTarget) { int own = " + H + "EnterTile(tileTarget); int n = GetPickaxeDamageOfVanilla(x, y, pickPower, hitBufferIndex, tileTarget); " + H + "LeaveTile(tileTarget, own); return own < 0 ? n : " + H + "PickDamage(own, pickPower, n); } private int GetPickaxeDamageOfVanilla(int x, int y, int pickPower, int hitBufferIndex, Tile tileTarget)\n\t{"),
		("Player.cs", 1, "\t\tbool flag2 = false;\n\t\tif (Main.tile[myX, myY].type == 212 &&", "\t\tif (flag && " + H + "UseTile(this, myX, myY)) return; bool flag2 = false;\n\t\tif (Main.tile[myX, myY].type == 212 &&"),
		// 14c-3b: what is worn, words (prefixes), kinds of damage, mounts and what happens to players.
		("Player.cs", 1, "\tpublic void ResetEffects()\n\t{", "\tpublic void ResetEffects()\n\t{ " + H + "ResetPlayer(this);"),
		("Player.cs", 1, "\tprivate void GrantArmorBenefits(Item armorPiece)\n\t{", "\tprivate void GrantArmorBenefits(Item armorPiece)\n\t{ " + H + "Equip(this, armorPiece);"),
		("Player.cs", 1, "\tprivate void GrantPrefixBenefits(Item item)\n\t{", "\tprivate void GrantPrefixBenefits(Item item)\n\t{ " + H + "EquipPrefix(this, item);"),
		("Player.cs", 1, "\tpublic int GetWeaponCrit(Item sItem)\n\t{", "\tpublic int GetWeaponCrit(Item sItem) => " + H + "ClassCrit(this, sItem, GetWeaponCritOfVanilla(sItem)); public int GetWeaponCritOfVanilla(Item sItem)\n\t{"),
		("Player.cs", 1, "\tpublic float GetWeaponDamageMultiplier(Item item)\n\t{", "\tpublic float GetWeaponDamageMultiplier(Item item) => " + H + "ClassDamage(this, item, GetWeaponDamageMultiplierOfVanilla(item)); public float GetWeaponDamageMultiplierOfVanilla(Item item)\n\t{"),
		("Player.cs", 1, "\t\tUpdateArmorSets(i);\n\t\tif (i == Main.myPlayer)", "\t\tUpdateArmorSets(i); " + H + "PlayerTick(this);\n\t\tif (i == Main.myPlayer)"),
		("Player.cs", 1, "\t\tstealth = 1f;\n\t\tint num = Damage;", "\t\tDamage = " + H + "PlayerHurt(this, Damage, hitDirection, quiet); if (Damage == int.MinValue) return 0.0; stealth = 1f;\n\t\tint num = Damage;"),
		("Player.cs", 1, "\t\tif (creativeGodMode || dead)\n\t\t{\n\t\t\treturn;\n\t\t}\n\t\tif (whoAmI == Main.myPlayer)\n\t\t{\n\t\t\t_localMinionRespawner", "\t\tif (creativeGodMode || dead || !" + H + "PlayerDies(this))\n\t\t{\n\t\t\treturn;\n\t\t}\n\t\tif (whoAmI == Main.myPlayer)\n\t\t{\n\t\t\t_localMinionRespawner"),
		("Projectile.cs", 1, "\t\t\tint num13 = 0;\n\t\t\tif (bonusCritChance > 0)", "\t\t\tint num13 = " + H + "ProjectileCrit(this);\n\t\t\tif (bonusCritChance > 0)"),
		("Item.cs", 1, "\t\tdmg = 1f;\n\t\tkb = 1f;\n\t\tspd = 1f;\n\t\tsize = 1f;\n\t\tshtspd = 1f;\n\t\tmcst = 1f;\n\t\tcrt = 0;\n\t\ttagdmg = 0;\n\t\tarpen = 0;",
			"\t\tdmg = " + H + "PrefixPart(rolledPrefix, 0);\n\t\tkb = " + H + "PrefixPart(rolledPrefix, 1);\n\t\tspd = " + H + "PrefixPart(rolledPrefix, 2);\n\t\tsize = " + H + "PrefixPart(rolledPrefix, 3);\n\t\tshtspd = " + H + "PrefixPart(rolledPrefix, 4);\n\t\tmcst = " + H + "PrefixPart(rolledPrefix, 5);\n\t\tcrt = " + H + "PrefixCount(rolledPrefix, 0);\n\t\ttagdmg = " + H + "PrefixCount(rolledPrefix, 1);\n\t\tarpen = " + H + "PrefixCount(rolledPrefix, 2);"),
		("Item.cs", 1, " * (1f + (float)tagdmg * 0.03f);", " * (1f + (float)tagdmg * 0.03f) * " + H + "PrefixPart(rolledPrefix, 6);"),
		// A mod's mount has the kind of the one it is like and its own values (`Mount.mounts` has them under its own number).
		("Mount.cs", 1, "\t\tif (_type == m || m <= -1 ||", "\t\tif (" + H + "MountNumber(this) == m || m <= -1 ||"),
		("Mount.cs", 1, "\t\t_type = m;\n\t\t_data = mounts[m];", "\t\t_type = " + H + "MountLike(m);\n\t\t_data = mounts[m];"),
		("Mount.cs", 1, "\t\tFinalizeMountData(m, mountedPlayer);", "\t\tFinalizeMountData(_type, mountedPlayer);"),
		("Mount.cs", 1, "\t\tif (m == 56 && (mountingPlayer.wet", "\t\tif (" + H + "MountLike(m) == 56 && (mountingPlayer.wet"),
		("Player.cs", 2, "HeldItem.mountType != mount.Type", "HeldItem.mountType != " + H + "MountNumber(mount)"),
		("NetMessage.cs", 1, "(ushort)player7.mount.Type", "(ushort)" + H + "MountNumber(player7.mount)"),
	};
	static string Around(string call) => "{ " + H + "EnterProjectile(this); " + call + "; " + H + "LeaveProjectile(this); } ";
}
