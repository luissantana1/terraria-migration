// plans/15: Roslyn rewriter for the Entity field conversion.
//
//   rewriter --rsp <refs.rsp> --mode report
//   rewriter --rsp <refs.rsp> --mode stageA [--apply]
//   rewriter --rsp <refs.rsp> --mode stageB [--apply]
//   rewriter --rsp <refs.rsp> --mode unified-random [--apply]
//   rewriter --rsp <refs.rsp> --mode liquid [--apply]
//   rewriter --rsp <refs.rsp> --mode liquid-complete [--apply]
//   rewriter --rsp <refs.rsp> --mode tile-grid [--apply]
//   rewriter --rsp <refs.rsp> --mode tile-grid-owner [--apply]
//   rewriter --rsp <refs.rsp> --mode invasion-report [--apply]   (server and host trees: Main.ReportInvasionProgress counter hook)
//   rewriter --rsp <refs.rsp> --mode draw-record [--apply]   (host tree: Main draw methods, DRAW_RECORD recorder)
//   rewriter --rsp <refs.rsp> --mode solid-collision [--apply]
//   rewriter --rsp <refs.rsp> --mode solid-tiles [--apply]
//   rewriter --rsp <refs.rsp> --mode empty-tile [--apply]
//   rewriter --rsp <refs.rsp> --mode world-point-solid [--apply]
//   rewriter --rsp <refs.rsp> --mode worldgen-solid-tiles [--apply]
//   rewriter --rsp <refs.rsp> --mode can-hit [--apply]
//   rewriter --rsp <refs.rsp> --mode line-sight [--apply]
//   rewriter --rsp <refs.rsp> --mode can-hit-check [--apply]
//   rewriter --rsp <refs.rsp> --mode wall-substeps [--apply]
//   rewriter --rsp <refs.rsp> --mode liquid-contact [--apply]
//   rewriter --rsp <refs.rsp> --mode water-collision [--apply]
//   rewriter --rsp <refs.rsp> --mode movement-collision [--apply]
//   rewriter --rsp <refs.rsp> --mode slope-collision [--apply]
//   rewriter --rsp <refs.rsp> --mode collision-search [--apply]
//   rewriter --rsp <refs.rsp> --mode any-advanced-collision [--apply]
//   rewriter --rsp <refs.rsp> --mode collision-pure-final [--apply]
//   rewriter --rsp <refs.rsp> --mode collision-entity-final [--apply]
//   rewriter --rsp <refs.rsp> --mode collision-effects-final [--apply]
//   rewriter --rsp <refs.rsp> --mode collision-conveyor-final [--apply]
//   rewriter --rsp <refs.rsp> --mode collision-switch-final [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-lifecycle [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-lifecycle-foundation [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-foundation [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-damage-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-player-buff-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-wiring-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-child-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-random-spawn-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-random-cloud-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-nebula-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-rainbow-slime-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-ai147-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-type510-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-world-randomization-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-type385-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-projectile-net-update-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-legacy-child-group-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-type229-child-group-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-type117-child-group-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-type99-network-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-type99-item-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-type99-world-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-type1053-lava-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-geode-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-complex-legacy-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-final-legacy-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-k01-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-k02-k03-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-generic-state-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-tile-helper-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-kill-helper-item-tape [--apply]
//   rewriter --rsp <refs.rsp> --mode projectile-bomb-prepare [--apply]
//   rewriter --rsp <refs.rsp> --mode dark-safe [--apply]      (host and server trees: IsPlayerSafe takes the client input first; plan 69 7g6 s6)
//   rewriter --rsp <refs.rsp> --mode chest-handle [--apply]   (host and server trees: Chest.item and Chest.name become the native chest store handle; plan 70 8d2e part A)
//   rewriter --rsp <refs.rsp> --mode light-record [--apply]   (host and server trees: Lighting.AddLight recorder, entity contexts; plan 69 7g6 s2)
//   rewriter --rsp <refs.rsp> --mode dedserv-pace [--apply]
//   rewriter --rsp <refs.rsp> --mode tile-census [--apply]   (server tree: the Tile setters count writes by field and phase; plan 72 10b-1 follow-up)
//   rewriter --rsp <refs.rsp> --mode rand-census [--apply]   (server tree: the UnifiedRandom draw entry points count draws by phase, bridge and method)   (server tree: Main.DedServ skips the server pacing sleep when HostTransport.SkipServerPacing; plan 72 10a.1 follow-up)
//   rewriter --rsp <refs.rsp> --mode input-raw [--apply]   (host and server trees: PlayerInput's XNA reads, Main.GetInputText and Main.DoUpdate_HandleInput route to Terraria.PortDiag.InputRaw; plan 71 9a0a, T1, 9b2)
//
// The input is the same response file tools/build-server.sh writes: the same sources, references and defines, so the
// semantic model here is the one the build compiles against. Field identity is resolved by symbol, not by name, so
// Dust.position or Item.type are never touched.
//
// Stage A rewrites struct-field mutation (`e.position.X = v`, `e.velocity.Y += v`, `e.position.X++`) into a
// read-modify-write block. It is behaviour-preserving while the fields are still fields.
// Stage B converts each of the 14 Entity fields into a property over a private backing field. Nothing else.
//
// Default is a dry run: it prints the counts and writes the sites to the report file. --apply writes the files.
// Sites the rewriter cannot prove safe are reported as MANUAL and are never rewritten; --apply refuses if any exist.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;

internal static class Program
{
	private static string[] StructFieldNames;

	// Hand-decided rewrites: (file suffix, exact text, replacement, line). `velocity.X = (velocity.Y = 0f);` is an
	// assignment used as a value. The replacement is the two assignments, Y then X, in the copy-in/copy-out form that
	// Stage A emits for struct mutations. As plain `velocity.Y = 0f;` statements, a second run would treat them as new
	// struct mutations and rewrite them, so the tree would not be a fixed point.
	private static readonly (string, string, string, int)[] ManualEdits =
	{
		("Projectile.cs", "velocity.X = (velocity.Y = 0f);",
			"{\n\t\t\t\t\t\tvar __rw_e = this;\n\t\t\t\t\t\tvar __rw_v = 0f;\n\t\t\t\t\t\tvar __rw_p = __rw_e.velocity;\n\t\t\t\t\t\t__rw_p.Y = __rw_v;\n\t\t\t\t\t\t__rw_e.velocity = __rw_p;\n\t\t\t\t\t}\n\t\t\t\t\t{\n\t\t\t\t\t\tvar __rw_e = this;\n\t\t\t\t\t\tvar __rw_v = 0f;\n\t\t\t\t\t\tvar __rw_p = __rw_e.velocity;\n\t\t\t\t\t\t__rw_p.X = __rw_v;\n\t\t\t\t\t\t__rw_e.velocity = __rw_p;\n\t\t\t\t\t}", 24775),
	};

	// Callees checked by reading their bodies (see the plans/15 decisions in LOG.md). Each one reads its ref parameter
	// and nothing reached through the owning entity during the call, so copy-in/copy-out is exact.
	private static readonly HashSet<string> AllowedRefCallees = new HashSet<string>
	{
		"StepDown", "StepUp", "ApplyKnockback", "Swap", "ApplyConveyorBeltMovementToVelocity", "TrackCollision",
	};

	private static string CalleeName(ArgumentSyntax arg)
	{
		var inv = arg.Ancestors().OfType<InvocationExpressionSyntax>().FirstOrDefault();
		if (inv == null) return "?";
		var e = inv.Expression;
		if (e is MemberAccessExpressionSyntax m) return m.Name.Identifier.ValueText;
		if (e is IdentifierNameSyntax i) return i.Identifier.ValueText;
		return "?";
	}

	private static int Main(string[] args)
	{
		string rsp = null, mode = "report", reportPath = null, targetType = "Terraria.Entity";
		bool apply = false;
		for (int i = 0; i < args.Length; i++)
		{
			switch (args[i])
			{
				case "--rsp": rsp = args[++i]; break;
				case "--mode": mode = args[++i]; break;
				case "--report": reportPath = args[++i]; break;
				case "--type": targetType = args[++i]; break;
				case "--apply": apply = true; break;
				default: Console.Error.WriteLine("unknown argument " + args[i]); return 2;
			}
		}
		bool projectileLifecycleMode = mode == "projectile-lifecycle";
		bool projectileUpdateMode = mode == "projectile-update";
		if (projectileLifecycleMode) mode = "projectile-lifecycle-foundation";
		if (projectileUpdateMode) mode = "report";
		if (rsp == null || !File.Exists(rsp)) { Console.Error.WriteLine("--rsp <refs.rsp> is required"); return 2; }
		if (mode != "scene-particles" && mode != "worldgen-native" && mode != "town-smart-native" && mode != "chest-use-native" && mode != "tile-use-native" && mode != "item-fx-native" && mode != "player-update-all" && mode != "sim-tick" && mode != "sim-phases" && mode != "sim-input" && mode != "report" && mode != "stageA" && mode != "stageB" && mode != "unified-random" && mode != "liquid" && mode != "liquid-complete" && mode != "tile-grid" && mode != "tile-grid-owner" && mode != "solid-collision" && mode != "solid-tiles" && mode != "empty-tile" && mode != "world-point-solid" && mode != "worldgen-solid-tiles" && mode != "can-hit" && mode != "line-sight" && mode != "item-defaults" && mode != "recipe-live" && mode != "item-live" && mode != "loot-live" && mode != "drops-live" && mode != "shops-live" && mode != "can-hit-check" && mode != "wall-substeps" && mode != "liquid-contact" && mode != "water-collision" && mode != "movement-collision" && mode != "slope-collision" && mode != "collision-search" && mode != "any-advanced-collision" && mode != "collision-pure-final" && mode != "collision-entity-final" && mode != "collision-effects-final" && mode != "collision-conveyor-final" && mode != "collision-switch-final" && mode != "projectile-lifecycle-foundation" && mode != "projectile-kill-foundation" && mode != "projectile-kill-damage-tape" && mode != "projectile-kill-player-buff-tape" && mode != "projectile-kill-achievement-tape" && mode != "projectile-kill-wiring-tape" && mode != "projectile-kill-child-tape" && mode != "projectile-kill-random-spawn-tape" && mode != "projectile-kill-random-cloud-tape" && mode != "projectile-kill-nebula-tape" && mode != "projectile-kill-rainbow-slime-tape" && mode != "projectile-kill-ai147-tape" && mode != "projectile-kill-type510-tape" && mode != "projectile-kill-world-randomization-tape" && mode != "projectile-kill-type385-tape" && mode != "projectile-kill-projectile-net-update-tape" && mode != "projectile-kill-legacy-child-group-tape" && mode != "projectile-kill-type229-child-group-tape" && mode != "projectile-kill-type117-child-group-tape" && mode != "projectile-kill-type99-network-tape" && mode != "projectile-kill-type99-item-tape" && mode != "projectile-kill-type99-world-tape" && mode != "projectile-kill-type1053-lava-tape" && mode != "projectile-kill-geode-tape" && mode != "projectile-kill-complex-legacy-tape" && mode != "projectile-kill-final-legacy-tape" && mode != "projectile-kill-k01-tape" && mode != "projectile-kill-k02-k03-tape" && mode != "projectile-kill-generic-state-tape" && mode != "projectile-kill-tile-helper-tape" && mode != "projectile-kill-helper-item-tape" && mode != "projectile-bomb-prepare" && mode != "projectile-update-boundaries" && mode != "npc-update-boundaries" && mode != "npc-unit-boundaries" && mode != "player-unit-boundaries" && mode != "player-private-fields" && mode != "mount-private-fields" && mode != "mount-unit-boundaries" && mode != "item-slot-boundaries" && mode != "achievements-server-guard" && mode != "achievements-linked" && mode != "inventory-hide-extract" && mode != "entity-struct-calls" && mode != "draw-record" && mode != "audio-trace" && mode != "ui-record" && mode != "light-record" && mode != "dark-safe" && mode != "invasion-report" && mode != "popup-feed" && mode != "hit-feed" && mode != "linked-styles" && mode != "linked-hitbox" && mode != "linked-chat" && mode != "linked-progression" && mode != "linked-tile-look" && mode != "chest-handle" && mode != "bank-handle" && mode != "chest-load-flush" && mode != "chest-close-extract" && mode != "chest-find-native" && mode != "input-raw" && mode != "dedserv-pace" && mode != "tile-census" && mode != "tile-grid-native-write" && mode != "world-time-native" && mode != "revenge-native" && mode != "plates-native" && mode != "leashed-native" && mode != "tile-dust-native" && mode != "tile-drops-native" && mode != "tile-place-native" && mode != "tile-object-native" && mode != "proj-status-native" && mode != "proj-explode-native" && mode != "proj-burst-native" && mode != "npc-new-native" && mode != "liquid-place-native" && mode != "golf-native" && mode != "tile-kill-native" && mode != "wall-kill-native" && mode != "hit-tile-native" && mode != "player-visuals-native" && mode != "player-misc-native" && mode != "npc-hit-native" && mode != "npc-vfx-native" && mode != "rand-census" && mode != "bestiary-dump" && mode != "save-guard") { Console.Error.WriteLine("unsupported --mode"); return 2; }
		// Entity and Item have a staged path. Any other type is report-only until a decision says otherwise.
		if (targetType != "Terraria.Entity" && targetType != "Terraria.Item" && mode != "report" && mode != "tile-grid" && mode != "tile-grid-owner" && mode != "solid-collision" && mode != "solid-tiles" && mode != "empty-tile" && mode != "world-point-solid" && mode != "worldgen-solid-tiles" && mode != "can-hit" && mode != "line-sight" && mode != "can-hit-check" && mode != "wall-substeps" && mode != "liquid-contact" && mode != "water-collision" && mode != "movement-collision" && mode != "slope-collision" && mode != "collision-search" && mode != "any-advanced-collision" && mode != "collision-pure-final" && mode != "collision-entity-final" && mode != "collision-effects-final" && mode != "collision-conveyor-final" && mode != "collision-switch-final" && mode != "projectile-lifecycle-foundation" && mode != "projectile-kill-foundation" && mode != "projectile-kill-damage-tape" && mode != "projectile-kill-player-buff-tape" && mode != "projectile-kill-achievement-tape" && mode != "projectile-kill-wiring-tape" && mode != "projectile-kill-child-tape" && mode != "projectile-kill-random-spawn-tape" && mode != "projectile-kill-random-cloud-tape" && mode != "projectile-kill-nebula-tape" && mode != "projectile-kill-rainbow-slime-tape" && mode != "projectile-kill-ai147-tape" && mode != "projectile-kill-type510-tape" && mode != "projectile-kill-world-randomization-tape" && mode != "projectile-kill-type385-tape" && mode != "projectile-kill-projectile-net-update-tape" && mode != "projectile-kill-legacy-child-group-tape" && mode != "projectile-kill-type229-child-group-tape" && mode != "projectile-kill-type117-child-group-tape" && mode != "projectile-kill-type99-network-tape" && mode != "projectile-kill-type99-item-tape" && mode != "projectile-kill-type99-world-tape" && mode != "projectile-kill-type1053-lava-tape" && mode != "projectile-kill-geode-tape" && mode != "projectile-kill-complex-legacy-tape" && mode != "projectile-kill-final-legacy-tape" && mode != "projectile-kill-k01-tape" && mode != "projectile-kill-k02-k03-tape" && mode != "projectile-kill-generic-state-tape" && mode != "projectile-kill-tile-helper-tape" && mode != "projectile-kill-helper-item-tape" && mode != "projectile-bomb-prepare" && mode != "projectile-update-boundaries" && mode != "npc-update-boundaries" && mode != "npc-unit-boundaries" && mode != "player-unit-boundaries" && mode != "player-private-fields" && mode != "mount-private-fields" && mode != "mount-unit-boundaries" && mode != "item-slot-boundaries" && mode != "achievements-server-guard" && mode != "achievements-linked" && mode != "inventory-hide-extract" && mode != "chest-handle" && mode != "bank-handle" && mode != "chest-load-flush" && mode != "chest-close-extract" && mode != "chest-find-native") { Console.Error.WriteLine("--type " + targetType + " supports --mode report only"); return 2; }
		if (projectileLifecycleMode) mode = "projectile-lifecycle";
		if (projectileUpdateMode) mode = "projectile-update";

		var refs = new List<string>();
		var sources = new List<string>();
		var defines = new List<string>();
		foreach (var raw in File.ReadAllLines(rsp))
		{
			var line = raw.Trim();
			if (line.Length == 0) continue;
			if (line.StartsWith("-r:")) refs.Add(line.Substring(3));
			else if (line.StartsWith("-define:")) defines.AddRange(line.Substring(8).Split(';'));
			else if (line.StartsWith("-")) continue;
			else sources.Add(line);
		}
		if (sources.Count == 0) { Console.Error.WriteLine("no sources in " + rsp); return 2; }

		var parseOptions = new CSharpParseOptions(LanguageVersion.Latest, preprocessorSymbols: defines);
		var trees = new List<SyntaxTree>();
		var texts = new Dictionary<string, string>();
		foreach (var path in sources)
		{
			var text = File.ReadAllText(path);
			texts[path] = text;
			trees.Add(CSharpSyntaxTree.ParseText(text, parseOptions, path));
		}
		if (mode == "unified-random") return RewriteUnifiedRandom(trees, texts, apply);
		if (mode == "tile-census") return RewriteTileCensus(trees, texts, apply);
		if (mode == "tile-grid-native-write") return RewriteTileGridNativeWrite(trees, texts, apply);
		if (mode == "scene-particles") return RewriteSceneParticles(trees, apply);
		if (mode == "worldgen-native") return RewriteWorldGenNative(trees, texts, apply);
		if (mode == "world-time-native") return RewriteWorldTimeNative(trees, texts, apply);
		if (mode == "revenge-native") return RewriteRevengeNative(trees, texts, apply);
		if (mode == "plates-native") return RewritePlatesNative(trees, texts, apply);
		if (mode == "leashed-native") return RewriteLeashedNative(trees, texts, apply);
		if (mode == "tile-dust-native") return RewriteTileDustNative(trees, texts, apply);
		if (mode == "tile-drops-native") return RewriteTileDropsNative(trees, texts, apply);
		if (mode == "tile-place-native") return RewriteTilePlaceNative(trees, texts, apply);
		if (mode == "tile-object-native") return RewriteTileObjectNative(trees, texts, apply);
		if (mode == "proj-status-native") return RewriteProjStatusNative(trees, texts, apply);
		if (mode == "proj-explode-native") return RewriteProjExplodeNative(trees, texts, apply);
		if (mode == "proj-burst-native") return RewriteProjBurstNative(trees, texts, apply);
		if (mode == "npc-new-native") return RewriteFirstStatements(trees, texts, apply, "npc-new-native", "NpcNewBridge.Live", NpcNewHooks);
		if (mode == "liquid-place-native") return RewriteFirstStatements(trees, texts, apply, "liquid-place-native", "LiquidPlaceBridge.Live", LiquidPlaceHooks);
		if (mode == "golf-native") return RewriteFirstStatements(trees, texts, apply, "golf-native", "GolfTeeBridge.Live", GolfHooks);
		if (mode == "tile-kill-native") return RewriteFirstStatements(trees, texts, apply, "tile-kill-native", "TileKillBridge.Live", TileKillHooks);
		if (mode == "wall-kill-native") return RewriteFirstStatements(trees, texts, apply, "wall-kill-native", "WallKillBridge.Live", WallKillHooks);
		if (mode == "hit-tile-native") return RewriteFirstStatements(trees, texts, apply, "hit-tile-native", "HitTileBridge.Live", HitTileHooks);
		if (mode == "player-misc-native") return RewriteFirstStatements(trees, texts, apply, "player-misc-native", "PlayerMiscBridge.Live", PlayerMiscHooks);
		if (mode == "town-smart-native") return RewriteFirstStatements(trees, texts, apply, "town-smart-native", "TownRoomsBridge.Live", TownSmartHooks);
		if (mode == "chest-use-native") return RewriteFirstStatements(trees, texts, apply, "chest-use-native", "ChestUseBridge.Live", ChestUseHooks);
		if (mode == "tile-use-native") return RewriteFirstStatements(trees, texts, apply, "tile-use-native", "TileUseBridge.Live", TileUseHooks);
		if (mode == "item-fx-native") return RewriteFirstStatements(trees, texts, apply, "item-fx-native", "ItemFxBridge.Live", ItemFxHooks);
		if (mode == "npc-vfx-native") return RewriteFirstStatements(trees, texts, apply, "npc-vfx-native", "NpcVfxBridge.Live", NpcVfxHooks);
		if (mode == "npc-hit-native") return RewriteFirstStatements(trees, texts, apply, "npc-hit-native", "NpcHitBridge.Live", NpcHitHooks);
		if (mode == "player-visuals-native") return RewriteFirstStatements(trees, texts, apply, "player-visuals-native", "PlayerVisualsBridge.Live", PlayerVisualsHooks);
		if (mode == "hit-feed") return RewriteHitFeed(trees, texts, apply);
		if (mode == "linked-styles") return RewriteLinkedStyles(trees, texts, apply);
		if (mode == "linked-progression") return RewriteLinkedProgression(trees, texts, apply);
		if (mode == "linked-chat") return RewriteLinkedChat(trees, texts, apply);
		if (mode == "linked-hitbox") return RewriteLinkedHitbox(trees, texts, apply);
		if (mode == "linked-tile-look") return RewriteLinkedTileLook(trees, texts, apply);
		if (mode == "rand-census") return RewriteRandCensus(trees, texts, apply);
		if (mode == "liquid") return RewriteLiquid(trees, texts, apply);
		if (mode == "liquid-complete") return RewriteLiquidComplete(trees, texts, apply);
		if (mode == "solid-collision") return RewriteSolidCollision(trees, texts, apply);
		if (mode == "solid-tiles") return RewriteSolidTiles(trees, texts, apply);
		if (mode == "empty-tile") return RewriteEmptyTile(trees, texts, apply);
		if (mode == "world-point-solid") return RewriteWorldPointSolid(trees, texts, apply);
		if (mode == "worldgen-solid-tiles") return RewriteWorldGenSolidTiles(trees, texts, apply);
		if (mode == "can-hit") return RewriteCanHit(trees, texts, apply);
		if (mode == "line-sight") return RewriteLineSight(trees, texts, apply);
		if (mode == "can-hit-check") return RewriteCanHitCheck(trees, texts, apply);
		if (mode == "item-defaults") return RewriteItemDefaults(trees, texts, apply);
		if (mode == "recipe-live") return RewriteRecipeLive(trees, texts, apply);
		if (mode == "item-live") return RewriteItemLive(trees, texts, apply);
		if (mode == "loot-live") return RewriteLootLive(trees, texts, apply);
		if (mode == "drops-live") return RewriteDropsLive(trees, texts, apply);
		if (mode == "shops-live") return RewriteShopsLive(trees, texts, apply);
		if (mode == "wall-substeps") return RewriteWallSubsteps(trees, texts, apply);
		if (mode == "liquid-contact") return RewriteLiquidContact(trees, texts, apply);
		if (mode == "water-collision") return RewriteWaterCollision(trees, texts, apply);
		if (mode == "movement-collision") return RewriteMovementCollision(trees, texts, apply);
		if (mode == "slope-collision") return RewriteSlopeCollision(trees, texts, apply);
		if (mode == "collision-search") return RewriteCollisionSearch(trees, texts, apply);
		if (mode == "any-advanced-collision") return RewriteAnyAdvancedCollision(trees, texts, apply);
		if (mode == "collision-pure-final") return RewriteCollisionPureFinal(trees, texts, apply);
		if (mode == "collision-entity-final") return RewriteCollisionEntityFinal(trees, texts, apply);
		if (mode == "collision-effects-final") return RewriteCollisionEffectsFinal(trees, texts, apply);
		if (mode == "collision-conveyor-final") return RewriteCollisionConveyorFinal(trees, texts, apply);
		if (mode == "collision-switch-final") return RewriteCollisionSwitchFinal(trees, texts, apply);
		if (mode == "projectile-lifecycle") return RewriteProjectileLifecycle(trees, texts, apply);
		if (mode == "projectile-lifecycle-foundation") return RewriteProjectileLifecycleFoundation(trees, texts, apply);
		if (mode == "projectile-update") return RewriteProjectileUpdate(trees, texts, apply);
		if (mode == "projectile-update-boundaries") return RewriteProjectileUpdateBoundaries(trees, texts, apply);
		if (mode == "npc-update-boundaries") return RewriteNpcUpdateBoundaries(trees, texts, apply);
		if (mode == "player-update-all") return RewritePlayerUpdateAll(trees, texts, apply);
		if (mode == "sim-tick") return RewriteSimTick(trees, apply);
		if (mode == "sim-phases") return RewriteSimPhases(trees, apply);
		if (mode == "sim-input") return RewriteSimInput(trees, apply);
		if (mode == "npc-unit-boundaries") return RewriteNpcUnitBoundaries(trees, texts, apply);
		if (mode == "player-unit-boundaries") return RewritePlayerUnitBoundaries(trees, texts, apply);
		if (mode == "player-private-fields") return RewritePlayerPrivateFields(trees, texts, apply);
		if (mode == "mount-unit-boundaries") return RewriteMountUnitBoundaries(trees, apply);
		if (mode == "item-slot-boundaries") return RewriteItemSlotBoundaries(trees, apply);
		if (mode == "achievements-server-guard") return RewriteAchievementsServerGuard(trees, apply);
		if (mode == "achievements-linked") return RewriteAchievementsLinked(trees, apply);
		if (mode == "chest-handle") return RewriteChestHandle(trees, apply);
		if (mode == "bank-handle") return RewriteBankHandle(trees, apply);
		if (mode == "chest-load-flush") return RewriteChestLoadFlush(trees, apply);
		if (mode == "inventory-hide-extract") return RewriteInventoryHideExtract(trees, apply);
		if (mode == "chest-close-extract") return RewriteChestCloseExtract(trees, apply);
		if (mode == "chest-find-native") return RewriteChestFindNative(trees, apply);
		if (mode == "mount-private-fields") return RewritePrivateFields(trees, apply, "mount-private-fields", "/Terraria/Mount.cs", "Mount", exposeNestedClasses: true);
		if (mode == "projectile-kill-foundation") return RewriteProjectileKillFoundation(trees, texts, apply);
		if (mode == "projectile-kill-damage-tape") return RewriteProjectileKillDamageTape(trees, texts, apply);
		if (mode == "projectile-kill-player-buff-tape") return RewriteProjectileKillPlayerBuffTape(trees, texts, apply);
		if (mode == "projectile-kill-achievement-tape") return RewriteProjectileKillAchievementTape(trees, texts, apply);
		if (mode == "projectile-kill-wiring-tape") return RewriteProjectileKillWiringTape(trees, texts, apply);
		if (mode == "projectile-kill-child-tape") return RewriteProjectileKillChildTape(trees, texts, apply);
		if (mode == "projectile-kill-random-spawn-tape") return RewriteProjectileKillRandomSpawnTape(trees, texts, apply);
		if (mode == "projectile-kill-random-cloud-tape") return RewriteProjectileKillRandomCloudTape(trees, texts, apply);
		if (mode == "projectile-kill-nebula-tape") return RewriteProjectileKillNebulaTape(trees, texts, apply);
		if (mode == "projectile-kill-rainbow-slime-tape") return RewriteProjectileKillRainbowSlimeTape(trees, texts, apply);
		if (mode == "projectile-kill-ai147-tape") return RewriteProjectileKillAi147Tape(trees, texts, apply);
		if (mode == "projectile-kill-type510-tape") return RewriteProjectileKillType510Tape(trees, texts, apply);
		if (mode == "projectile-kill-world-randomization-tape") return RewriteProjectileKillWorldRandomizationTape(trees, texts, apply);
		if (mode == "projectile-kill-type385-tape") return RewriteProjectileKillType385Tape(trees, texts, apply);
		if (mode == "projectile-kill-projectile-net-update-tape") return RewriteProjectileKillProjectileNetUpdateTape(trees, texts, apply);
		if (mode == "projectile-kill-legacy-child-group-tape") return RewriteProjectileKillLegacyChildGroupTape(trees, texts, apply);
		if (mode == "projectile-kill-type229-child-group-tape") return RewriteProjectileKillType229ChildGroupTape(trees, texts, apply);
		if (mode == "projectile-kill-type117-child-group-tape") return RewriteProjectileKillType117ChildGroupTape(trees, texts, apply);
		if (mode == "projectile-kill-type99-network-tape") return RewriteProjectileKillType99NetworkTape(trees, texts, apply);
		if (mode == "projectile-kill-type99-item-tape") return RewriteProjectileKillType99ItemTape(trees, texts, apply);
		if (mode == "projectile-kill-type99-world-tape") return RewriteProjectileKillType99WorldTape(trees, texts, apply);
		if (mode == "projectile-kill-type1053-lava-tape") return RewriteProjectileKillType1053LavaTape(trees, texts, apply);
		if (mode == "projectile-kill-geode-tape") return RewriteProjectileKillGeodeTape(trees, texts, apply);
		if (mode == "projectile-kill-complex-legacy-tape") return RewriteProjectileKillComplexLegacyTape(trees, texts, apply);
		if (mode == "projectile-kill-final-legacy-tape") return RewriteProjectileKillFinalLegacyTape(trees, texts, apply);
		if (mode == "projectile-kill-k01-tape") return RewriteProjectileKillK01Tape(trees, texts, apply);
		if (mode == "projectile-kill-k02-k03-tape") return RewriteProjectileKillK02K03Tape(trees, texts, apply);
		if (mode == "projectile-kill-generic-state-tape") return RewriteProjectileKillGenericStateTape(trees, texts, apply);
		if (mode == "projectile-kill-tile-helper-tape") return RewriteProjectileKillTileHelperTape(trees, texts, apply);
		if (mode == "projectile-kill-helper-item-tape") return RewriteProjectileKillHelperItemTape(trees, texts, apply);
		if (mode == "projectile-bomb-prepare") return RewriteProjectileBombPrepare(trees, texts, apply);
		var metaRefs = refs.Where(File.Exists).Distinct().Select(r => MetadataReference.CreateFromFile(r)).ToList();
		var compilation = CSharpCompilation.Create("TerrariaServerRewrite", trees, metaRefs,
			new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true));
		if (mode == "tile-grid") return RewriteTileGrid(compilation, trees, texts, apply);
		if (mode == "entity-struct-calls") return RewriteEntityStructCalls(compilation, trees, texts, apply);
		if (mode == "tile-grid-owner") return RewriteTileGridOwner(trees, texts, apply);
		if (mode == "draw-record") return RewriteDrawRecord(compilation, trees, texts, apply);
		if (mode == "audio-trace") return RewriteAudioTrace(trees, apply);
		if (mode == "light-record") return RewriteLightRecord(trees, apply);
		if (mode == "dark-safe") return RewriteDarkSafe(trees, apply);
		if (mode == "invasion-report") return RewriteInvasionReport(trees, apply);
		if (mode == "bestiary-dump") return RewriteBestiaryDump(trees, apply);
		if (mode == "save-guard") return RewriteSaveGuard(trees, apply);
		if (mode == "popup-feed") return RewritePopupFeed(trees, apply);
		if (mode == "input-raw") return RewriteInputRaw(trees, apply);
		if (mode == "dedserv-pace") return RewriteDedservPace(trees, apply);
		if (mode == "ui-record") return RewriteUiRecord(compilation, trees, apply);

		var entity = compilation.GetTypeByMetadataName(targetType);
		if (entity == null) { Console.Error.WriteLine(targetType + " not found in the compilation"); return 3; }
		var fields = entity.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic).ToList();
		if (targetType == "Terraria.Entity" && fields.Count != 14) { Console.Error.WriteLine("expected 14 Entity instance fields, found " + fields.Count + "; stopping"); return 3; }
		Console.Error.WriteLine("target " + targetType + ": " + fields.Count + " instance field(s)");
		var fieldSet = new HashSet<IFieldSymbol>(fields);
		// Every user-visible struct type (Vector2, Color, Rectangle, Point, ...). Primitives, enums and Nullable<T> have no
		// mutable members, so `field.Member = v` cannot compile on them and they are not listed.
		StructFieldNames = fields.Where(f => f.Type.TypeKind == TypeKind.Struct && f.Type.SpecialType == SpecialType.None
			&& f.Type.OriginalDefinition.SpecialType != SpecialType.System_Nullable_T).Select(f => f.Name).ToArray();

		var counts = new SortedDictionary<string, int>();
		var sites = new List<Site>();
		foreach (var tree in trees)
		{
			var model = compilation.GetSemanticModel(tree);
			foreach (var node in tree.GetRoot().DescendantNodes().OfType<SimpleNameSyntax>())
			{
				// A field access is either `expr.field` (the name part of a member access) or a bare `field` (implicit this).
				var sym = model.GetSymbolInfo(node).Symbol as IFieldSymbol;
				if (sym == null || !fieldSet.Contains(sym.OriginalDefinition)) continue;
				var access = ClassifyAccess(node, sym);
				counts[access.Category] = counts.GetValueOrDefault(access.Category) + 1;
				sites.Add(access);
			}
		}

		var report = new StringBuilder();
		report.AppendLine(targetType + " field access sites, by category (" + sites.Count + " total):");
		foreach (var kv in counts) report.AppendLine("  " + kv.Key.PadRight(28) + kv.Value);
		foreach (var g in sites.GroupBy(s => Rel(s.File)).OrderByDescending(g => g.Count()).Take(25)) report.AppendLine("  file " + g.Key + " " + g.Count());
		report.AppendLine();
		foreach (var s in sites.Where(s => s.Category != "plain-read" && s.Category != "plain-assign"))
		{
			report.AppendLine(s.Category + "  " + Rel(s.File) + ":" + s.Line + "  " + s.Note);
		}
		Console.Write(report.ToString());
		if (reportPath != null) File.WriteAllText(reportPath, report.ToString());
		if (mode == "report") return 0;

		var manual = sites.Where(s => s.Category == "struct-mutate-manual" || s.Category == "ref-out-manual" || s.Category == "address-of").ToList();
		if (mode == "stageA")
		{
			var edits = new List<(string file, int start, int length, string text)>();
			bool OwnedByManualEdit(string file, int line) => ManualEdits.Any(me => file.EndsWith(me.Item1) && me.Item4 == line);
			foreach (var s in sites.Where(s => s.Category == "struct-mutate" && !OwnedByManualEdit(s.File, s.Line)))
			{
				edits.Add((s.File, s.StmtStart, s.StmtLength, s.Replacement));
			}
			// Manual edits, each decided by hand (plans/15). The text must occur exactly once, or nothing is written.
			foreach (var me in ManualEdits)
			{
				var file = texts.Keys.First(k => k.EndsWith(me.Item1));
				var at = texts[file].IndexOf(me.Item2, StringComparison.Ordinal);
				// Already applied (a second run): the replacement is present and the original is gone. Nothing to do.
				if (at < 0 && texts[file].Contains(me.Item3)) { continue; }
				if (at < 0 || texts[file].IndexOf(me.Item2, at + 1, StringComparison.Ordinal) >= 0)
				{
					Console.Error.WriteLine("stageA: manual edit text in " + me.Item1 + " is not unique or not found; nothing written"); return 4;
				}
				edits.Add((file, at, me.Item2.Length, me.Item3));
			}
			manual = manual.Where(m => !ManualEdits.Any(me => m.File.EndsWith(me.Item1) && me.Item4 == m.Line)).ToList();
			if (manual.Count > 0) { Console.Error.WriteLine("stageA: " + manual.Count + " site(s) need a manual decision; nothing written"); return 4; }
			var copies = sites.Where(s => s.Category == "ref-out-copy").ToList();
			int ids = 0;
			foreach (var g in copies.GroupBy(c => c.Stmt))
			{
				var stmt = g.Key;
				var text = stmt.SyntaxTree.GetText().ToString();
				var indent = Indent(text, stmt.SpanStart);
				var pre = new StringBuilder();
				var post = new StringBuilder();
				foreach (var c in g)
				{
					int n = ids++;
					pre.Append(indent + "var __rw_e" + n + " = " + c.Receiver + ";\n");
					pre.Append(indent + "var __rw_p" + n + " = __rw_e" + n + "." + c.Field + ";\n");
					post.Append("\n" + indent + "__rw_e" + n + "." + c.Field + " = __rw_p" + n + ";");
					// The argument `ref E.F` becomes `ref __rw_pN`.
					var argSpan = c.Arg.Span;
					edits.Add((c.File, argSpan.Start, argSpan.Length, c.Arg.RefKindKeyword + " __rw_p" + n));
				}
				// Inserted at the start of the statement's line: the pre-lines carry their own indent, and the statement keeps its own.
				edits.Add((g.First().File, text.LastIndexOf('\n', Math.Max(stmt.SpanStart - 1, 0)) + 1, 0, pre.ToString()));
				edits.Add((g.First().File, stmt.Span.End, 0, post.ToString()));
			}
			return Apply(edits, texts, apply, "stageA");
		}
		else
		{
			// Stage B: rewrite the target's instance field declarations. Needs stage A done (no struct-mutate sites left).
			var simple = targetType.Substring(targetType.LastIndexOf('.') + 1);
			if (sites.Any(s => s.Category == "struct-mutate")) { Console.Error.WriteLine("stageB: struct mutations remain; run stageA first"); return 4; }
			if (manual.Count > 0) { Console.Error.WriteLine("stageB: " + manual.Count + " site(s) need a manual decision; nothing written"); return 4; }
			var edits = new List<(string file, int start, int length, string text)>();
			foreach (var tree in trees)
			{
				if (System.IO.Path.GetFileName(tree.FilePath) != simple + ".cs") continue;
				var root = tree.GetRoot();
				var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().First(c => c.Identifier.ValueText == simple);
				foreach (var decl in cls.Members.OfType<FieldDeclarationSyntax>())
				{
					// Static and const fields are not instance state; they stay as they are.
					if (decl.Modifiers.Any(m => m.ValueText == "static" || m.ValueText == "const")) continue;
					// A backing field this tool wrote on an earlier run: `_name` behind a property `name` that uses it. Skip it,
					// so a second run is a no-op rather than converting the backing fields again.
					if (IsBackingField(cls, decl)) continue;
					if (decl.AttributeLists.Count > 0)
					{
						Console.Error.WriteLine("stageB: attributes on " + tree.FilePath + ":" + decl.GetLocation().GetLineSpan().StartLinePosition.Line + "; stopping"); return 4;
					}
					var indent = Indent(texts[tree.FilePath], decl.SpanStart);
					var type = decl.Declaration.Type.ToString();
					var pieces = new List<string>();
					// The property keeps the field's own access modifier; a field with none is private. A readonly field
					// gets a readonly backing field and a get-only property, so any write outside its initialiser fails to compile.
					var accessWord = decl.Modifiers.Select(m => m.ValueText).FirstOrDefault(v => v == "public" || v == "private" || v == "internal" || v == "protected") ?? "private";
					var readOnly = decl.Modifiers.Any(m => m.ValueText == "readonly");
					foreach (var v in decl.Declaration.Variables)
					{
						var name = v.Identifier.ValueText;
						var init = v.Initializer != null ? " " + v.Initializer.ToString() : "";
						pieces.Add("private " + (readOnly ? "readonly " : "") + type + " _" + name + init + ";");
						pieces.Add(accessWord + " " + type + " " + name + (readOnly ? " => _" + name + ";" : " { get => _" + name + "; set => _" + name + " = value; }"));
					}
					var text = string.Join("\n" + indent, pieces);
					edits.Add((tree.FilePath, decl.SpanStart, decl.Span.Length, text));
				}
			}
			return Apply(edits, texts, apply, "stageB");
		}
	}

	private static int RewriteSolidCollision(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("solid-collision: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		bool marker = texts[tree.FilePath].Contains("SolidCollisionBridge.Compare(Position, Width, Height, csharp)");
		bool reference = methods.Any(m => m.Identifier.ValueText == "SolidCollisionCSharp");
		bool topMarker = texts[tree.FilePath].Contains("SolidCollisionBridge.CompareWithTop(Position, Width, Height, acceptTopSurfaces, csharp)");
		bool topReference = methods.Any(m => m.Identifier.ValueText == "SolidCollisionWithTopCSharp");
		if (marker != reference) { Console.Error.WriteLine("solid-collision: three-argument bridge/reference pair is partial; refusing divergent transformation"); return 4; }
		if (topMarker != topReference) { Console.Error.WriteLine("solid-collision: four-argument bridge/reference pair is partial; refusing divergent transformation"); return 4; }
		if (marker && topMarker)
		{
			Console.WriteLine("solid-collision " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0;
		}
		var members = cls.Members;
		if (!marker)
		{
			var method = methods.SingleOrDefault(m => m.Identifier.ValueText == "SolidCollision" && m.ParameterList.Parameters.Count == 3
				&& m.ParameterList.Parameters[0].Identifier.ValueText == "Position" && m.ParameterList.Parameters[1].Identifier.ValueText == "Width" && m.ParameterList.Parameters[2].Identifier.ValueText == "Height");
			if (method == null || method.Body == null) { Console.Error.WriteLine("solid-collision: reviewed three-argument overload not found; nothing written"); return 4; }
			int at = members.IndexOf(method);
			var renamed = method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, "SolidCollisionCSharp", method.Identifier.TrailingTrivia));
		const string wrapperText = @"public static bool SolidCollision(Vector2 Position, int Width, int Height)
	{
		bool csharp = SolidCollisionCSharp(Position, Width, Height);
		return global::Terraria.PortDiag.SolidCollisionBridge.Compare(Position, Width, Height, csharp);
	}";
			var wrapper = SyntaxFactory.ParseMemberDeclaration(wrapperText).WithTriviaFrom(method);
			members = members.Replace(method, renamed).Insert(at, wrapper);
		}
		if (!topMarker)
		{
			var method = methods.SingleOrDefault(m => m.Identifier.ValueText == "SolidCollision" && m.ParameterList.Parameters.Count == 4
				&& m.ParameterList.Parameters[0].Identifier.ValueText == "Position" && m.ParameterList.Parameters[1].Identifier.ValueText == "Width"
				&& m.ParameterList.Parameters[2].Identifier.ValueText == "Height" && m.ParameterList.Parameters[3].Identifier.ValueText == "acceptTopSurfaces");
			if (method == null || method.Body == null) { Console.Error.WriteLine("solid-collision: reviewed four-argument overload not found; nothing written"); return 4; }
			int at = members.IndexOf(method);
			var renamed = method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, "SolidCollisionWithTopCSharp", method.Identifier.TrailingTrivia));
			const string topWrapperText = @"public static bool SolidCollision(Vector2 Position, int Width, int Height, bool acceptTopSurfaces)
	{
		bool csharp = SolidCollisionWithTopCSharp(Position, Width, Height, acceptTopSurfaces);
		return global::Terraria.PortDiag.SolidCollisionBridge.CompareWithTop(Position, Width, Height, acceptTopSurfaces, csharp);
	}";
			var wrapper = SyntaxFactory.ParseMemberDeclaration(topWrapperText).WithTriviaFrom(method);
			members = members.Replace(method, renamed).Insert(at, wrapper);
		}
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("solid-collision " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteSolidTiles(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("solid-tiles: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		bool baseMarker = texts[tree.FilePath].Contains("SolidTilesBridge.Compare(startX, endX, startY, endY, csharp)");
		bool baseReference = methods.Any(m => m.Identifier.ValueText == "SolidTilesCSharp" && m.ParameterList.Parameters.Count == 4);
		bool topMarker = texts[tree.FilePath].Contains("SolidTilesBridge.CompareWithTop(startX, endX, startY, endY, allowTopSurfaces, csharp)");
		bool topReference = methods.Any(m => m.Identifier.ValueText == "SolidTilesCSharp" && m.ParameterList.Parameters.Count == 5);
		bool fullMarker = texts[tree.FilePath].Contains("SolidTilesBridge.CompareFull(pos, size, csharp)");
		bool fullReference = methods.Any(m => m.Identifier.ValueText == "SolidFullTilesCSharp");
		if (baseMarker != baseReference || topMarker != topReference || fullMarker != fullReference)
		{
			Console.Error.WriteLine("solid-tiles: bridge/reference marker pair is partial; refusing divergent transformation"); return 4;
		}
		if (baseMarker && topMarker && fullMarker)
		{
			Console.WriteLine("solid-tiles " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0;
		}
		var members = cls.Members;
		if (!baseMarker)
		{
			var method = methods.SingleOrDefault(m => m.Identifier.ValueText == "SolidTiles" && m.ParameterList.Parameters.Count == 4
				&& m.ParameterList.Parameters[0].Identifier.ValueText == "startX" && m.ParameterList.Parameters[1].Identifier.ValueText == "endX"
				&& m.ParameterList.Parameters[2].Identifier.ValueText == "startY" && m.ParameterList.Parameters[3].Identifier.ValueText == "endY");
			if (method == null || method.Body == null) { Console.Error.WriteLine("solid-tiles: reviewed integer-region overload not found; nothing written"); return 4; }
			int at = members.IndexOf(method);
			var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, "SolidTilesCSharp", method.Identifier.TrailingTrivia)));
			const string wrapperText = @"public static bool SolidTiles(int startX, int endX, int startY, int endY)
	{
		bool csharp = SolidTilesCSharp(startX, endX, startY, endY);
		return global::Terraria.PortDiag.SolidTilesBridge.Compare(startX, endX, startY, endY, csharp);
	}";
			var wrapper = SyntaxFactory.ParseMemberDeclaration(wrapperText).WithTriviaFrom(method);
			members = members.Replace(method, renamed).Insert(at, wrapper);
		}
		if (!topMarker)
		{
			var method = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "SolidTiles" && m.ParameterList.Parameters.Count == 5
				&& m.ParameterList.Parameters[0].Identifier.ValueText == "startX" && m.ParameterList.Parameters[1].Identifier.ValueText == "endX"
				&& m.ParameterList.Parameters[2].Identifier.ValueText == "startY" && m.ParameterList.Parameters[3].Identifier.ValueText == "endY"
				&& m.ParameterList.Parameters[4].Identifier.ValueText == "allowTopSurfaces");
			if (method == null || method.Body == null) { Console.Error.WriteLine("solid-tiles: reviewed top-surface overload not found; nothing written"); return 4; }
			int at = members.IndexOf(method);
			var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, "SolidTilesCSharp", method.Identifier.TrailingTrivia)));
			const string wrapperText = @"public static bool SolidTiles(int startX, int endX, int startY, int endY, bool allowTopSurfaces)
	{
		bool csharp = SolidTilesCSharp(startX, endX, startY, endY, allowTopSurfaces);
		return global::Terraria.PortDiag.SolidTilesBridge.CompareWithTop(startX, endX, startY, endY, allowTopSurfaces, csharp);
	}";
			var wrapper = SyntaxFactory.ParseMemberDeclaration(wrapperText).WithTriviaFrom(method);
			members = members.Replace(method, renamed).Insert(at, wrapper);
		}
		if (!fullMarker)
		{
			var method = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "SolidFullTiles" && m.ParameterList.Parameters.Count == 2
				&& m.ParameterList.Parameters[0].Identifier.ValueText == "pos" && m.ParameterList.Parameters[1].Identifier.ValueText == "size");
			if (method == null || method.Body == null) { Console.Error.WriteLine("solid-tiles: reviewed SolidFullTiles overload not found; nothing written"); return 4; }
			int at = members.IndexOf(method);
			var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, "SolidFullTilesCSharp", method.Identifier.TrailingTrivia)));
			const string wrapperText = @"public static bool SolidFullTiles(Vector2 pos, Vector2 size)
	{
		bool csharp = SolidFullTilesCSharp(pos, size);
		return global::Terraria.PortDiag.SolidTilesBridge.CompareFull(pos, size, csharp);
	}";
			var wrapper = SyntaxFactory.ParseMemberDeclaration(wrapperText).WithTriviaFrom(method);
			members = members.Replace(method, renamed).Insert(at, wrapper);
		}
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("solid-tiles " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteEmptyTile(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("empty-tile: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		bool marker = texts[tree.FilePath].Contains("EmptyTileBridge.Compare(i, j, ignoreTiles, csharp)");
		bool reference = methods.Any(m => m.Identifier.ValueText == "EmptyTileCSharp" && m.ParameterList.Parameters.Count == 3);
		if (marker != reference)
		{
			Console.Error.WriteLine("empty-tile: bridge/reference marker pair is partial; refusing divergent transformation"); return 4;
		}
		if (marker)
		{
			Console.WriteLine("empty-tile " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0;
		}
		var method = methods.SingleOrDefault(m => m.Identifier.ValueText == "EmptyTile" && m.ParameterList.Parameters.Count == 3
			&& m.ParameterList.Parameters[0].Identifier.ValueText == "i" && m.ParameterList.Parameters[1].Identifier.ValueText == "j"
			&& m.ParameterList.Parameters[2].Identifier.ValueText == "ignoreTiles");
		if (method == null || method.Body == null) { Console.Error.WriteLine("empty-tile: reviewed overload not found; nothing written"); return 4; }
		var members = cls.Members;
		int at = members.IndexOf(method);
		var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, "EmptyTileCSharp", method.Identifier.TrailingTrivia)));
		const string wrapperText = @"public static bool EmptyTile(int i, int j, bool ignoreTiles = false)
	{
		bool csharp = EmptyTileCSharp(i, j, ignoreTiles);
		return global::Terraria.PortDiag.EmptyTileBridge.Compare(i, j, ignoreTiles, csharp);
	}";
		var wrapper = SyntaxFactory.ParseMemberDeclaration(wrapperText).WithTriviaFrom(method);
		var output = root.ReplaceNode(cls, cls.WithMembers(members.Replace(method, renamed).Insert(at, wrapper))).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("empty-tile " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteWorldPointSolid(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("world-point-solid: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		bool marker = texts[tree.FilePath].Contains("WorldPointSolidBridge.Compare(pos, treatPlatformsAsNonSolid, csharp)");
		bool reference = methods.Any(m => m.Identifier.ValueText == "IsWorldPointSolidCSharp" && m.ParameterList.Parameters.Count == 2);
		if (marker != reference)
		{
			Console.Error.WriteLine("world-point-solid: bridge/reference marker pair is partial; refusing divergent transformation"); return 4;
		}
		if (marker)
		{
			Console.WriteLine("world-point-solid " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0;
		}
		var method = methods.SingleOrDefault(m => m.Identifier.ValueText == "IsWorldPointSolid" && m.ParameterList.Parameters.Count == 2
			&& m.ParameterList.Parameters[0].Identifier.ValueText == "pos"
			&& m.ParameterList.Parameters[1].Identifier.ValueText == "treatPlatformsAsNonSolid");
		if (method == null || method.Body == null) { Console.Error.WriteLine("world-point-solid: reviewed overload not found; nothing written"); return 4; }
		var members = cls.Members;
		int at = members.IndexOf(method);
		var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, "IsWorldPointSolidCSharp", method.Identifier.TrailingTrivia)));
		const string wrapperText = @"public static bool IsWorldPointSolid(Vector2 pos, bool treatPlatformsAsNonSolid = false)
	{
		bool csharp = IsWorldPointSolidCSharp(pos, treatPlatformsAsNonSolid);
		return global::Terraria.PortDiag.WorldPointSolidBridge.Compare(pos, treatPlatformsAsNonSolid, csharp);
	}";
		var wrapper = SyntaxFactory.ParseMemberDeclaration(wrapperText).WithTriviaFrom(method);
		var output = root.ReplaceNode(cls, cls.WithMembers(members.Replace(method, renamed).Insert(at, wrapper))).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("world-point-solid " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteWorldGenSolidTiles(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/WorldGen.cs"));
		if (tree == null) { Console.Error.WriteLine("worldgen-solid-tiles: expected exactly one Terraria/WorldGen.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "WorldGen");
		var specs = new (string Name, int Count, string Reference, string Bridge, string Wrapper)[]
		{
			("SolidTile", 3, "SolidTileCSharp", "CompareSolidTile", @"public static bool SolidTile(int i, int j, bool noDoors = false)
	{
		bool csharp = SolidTileCSharp(i, j, noDoors);
		return global::Terraria.PortDiag.WorldGenSolidTileBridge.CompareSolidTile(i, j, noDoors, csharp);
	}"),
			("SolidTileAllowBottomSlope", 2, "SolidTileAllowBottomSlopeCSharp", "CompareAllowBottomSlope", @"public static bool SolidTileAllowBottomSlope(int i, int j)
	{
		bool csharp = SolidTileAllowBottomSlopeCSharp(i, j);
		return global::Terraria.PortDiag.WorldGenSolidTileBridge.CompareAllowBottomSlope(i, j, csharp);
	}"),
			("SolidTileNoPlatforms", 2, "SolidTileNoPlatformsCSharp", "CompareNoPlatforms", @"public static bool SolidTileNoPlatforms(int i, int j)
	{
		bool csharp = SolidTileNoPlatformsCSharp(i, j);
		return global::Terraria.PortDiag.WorldGenSolidTileBridge.CompareNoPlatforms(i, j, csharp);
	}"),
			("SolidTileAllowPlatformTopFrame", 2, "SolidTileAllowPlatformTopFrameCSharp", "CompareAllowPlatformTopFrame", @"public static bool SolidTileAllowPlatformTopFrame(int i, int j)
	{
		bool csharp = SolidTileAllowPlatformTopFrameCSharp(i, j);
		return global::Terraria.PortDiag.WorldGenSolidTileBridge.CompareAllowPlatformTopFrame(i, j, csharp);
	}"),
			("SolidTileAllowTopSlope", 2, "SolidTileAllowTopSlopeCSharp", "CompareAllowTopSlope", @"public static bool SolidTileAllowTopSlope(int i, int j)
	{
		bool csharp = SolidTileAllowTopSlopeCSharp(i, j);
		return global::Terraria.PortDiag.WorldGenSolidTileBridge.CompareAllowTopSlope(i, j, csharp);
	}"),
			("SolidTileAllowLeftSlope", 2, "SolidTileAllowLeftSlopeCSharp", "CompareAllowLeftSlope", @"public static bool SolidTileAllowLeftSlope(int i, int j)
	{
		bool csharp = SolidTileAllowLeftSlopeCSharp(i, j);
		return global::Terraria.PortDiag.WorldGenSolidTileBridge.CompareAllowLeftSlope(i, j, csharp);
	}"),
			("SolidTileAllowRightSlope", 2, "SolidTileAllowRightSlopeCSharp", "CompareAllowRightSlope", @"public static bool SolidTileAllowRightSlope(int i, int j)
	{
		bool csharp = SolidTileAllowRightSlopeCSharp(i, j);
		return global::Terraria.PortDiag.WorldGenSolidTileBridge.CompareAllowRightSlope(i, j, csharp);
	}"),
			("SolidTile3", 2, "SolidTile3CSharp", "CompareSolidTile3", @"public static bool SolidTile3(int i, int j)
	{
		bool csharp = SolidTile3CSharp(i, j);
		return global::Terraria.PortDiag.WorldGenSolidTileBridge.CompareSolidTile3(i, j, csharp);
	}"),
			("SolidTile2", 2, "SolidTile2CSharp", "CompareSolidTile2", @"public static bool SolidTile2(int i, int j)
	{
		bool csharp = SolidTile2CSharp(i, j);
		return global::Terraria.PortDiag.WorldGenSolidTileBridge.CompareSolidTile2(i, j, csharp);
	}"),
			("SolidTileNoAttach", 2, "SolidTileNoAttachCSharp", "CompareNoAttach", @"public static bool SolidTileNoAttach(int i, int j)
	{
		bool csharp = SolidTileNoAttachCSharp(i, j);
		return global::Terraria.PortDiag.WorldGenSolidTileBridge.CompareNoAttach(i, j, csharp);
	}"),
		};
		var originalText = texts[tree.FilePath];
		var initialMethods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		int markers = specs.Count(s => originalText.Contains("WorldGenSolidTileBridge." + s.Bridge + "("));
		int references = specs.Count(s => initialMethods.Any(m => m.Identifier.ValueText == s.Reference));
		if ((markers != 0 || references != 0) && (markers != specs.Length || references != specs.Length))
		{
			Console.Error.WriteLine("worldgen-solid-tiles: bridge/reference set is partial; refusing divergent transformation"); return 4;
		}
		if (markers == specs.Length)
		{
			Console.WriteLine("worldgen-solid-tiles " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0;
		}

		var members = cls.Members;
		foreach (var spec in specs)
		{
			var method = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == spec.Name
				&& m.ParameterList.Parameters.Count == spec.Count
				&& m.ParameterList.Parameters[0].Identifier.ValueText == "i"
				&& m.ParameterList.Parameters[1].Identifier.ValueText == "j");
			if (method == null || method.Body == null)
			{
				Console.Error.WriteLine("worldgen-solid-tiles: reviewed overload " + spec.Name + " not found; nothing written"); return 4;
			}
			int at = members.IndexOf(method);
			var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, spec.Reference, method.Identifier.TrailingTrivia)));
			var wrapper = SyntaxFactory.ParseMemberDeclaration(spec.Wrapper).WithTriviaFrom(method);
			members = members.Replace(method, renamed).Insert(at, wrapper);
		}
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("worldgen-solid-tiles " + (apply ? "applied" : "would apply") + ": 10 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteCanHit(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("can-hit: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		string text = texts[tree.FilePath];
		bool hitMarker = text.Contains("CanHitBridge.CompareCanHit(Position1, Width1, Height1, Position2, Width2, Height2, csharp)");
		bool lineMarker = text.Contains("CanHitBridge.CompareCanHitLine(Position1, Width1, Height1, Position2, Width2, Height2, csharp)");
		bool hitReference = methods.Any(m => m.Identifier.ValueText == "CanHitPointCSharp");
		bool lineReference = methods.Any(m => m.Identifier.ValueText == "CanHitLineCSharp");
		int complete = (hitMarker ? 1 : 0) + (lineMarker ? 1 : 0) + (hitReference ? 1 : 0) + (lineReference ? 1 : 0);
		if (complete != 0 && complete != 4) { Console.Error.WriteLine("can-hit: bridge/reference set is partial; refusing divergent transformation"); return 4; }
		if (complete == 4) { Console.WriteLine("can-hit " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }

		var hit = methods.SingleOrDefault(m => m.Identifier.ValueText == "CanHit" && m.ParameterList.Parameters.Count == 6
			&& m.ParameterList.Parameters[0].Type != null && m.ParameterList.Parameters[0].Type.ToString().EndsWith("Point"));
		var line = methods.SingleOrDefault(m => m.Identifier.ValueText == "CanHitLine" && m.ParameterList.Parameters.Count == 6
			&& m.ParameterList.Parameters[0].Type != null && m.ParameterList.Parameters[0].Type.ToString().EndsWith("Vector2"));
		if (hit == null || hit.Body == null || line == null || line.Body == null)
		{ Console.Error.WriteLine("can-hit: reviewed Point CanHit or Vector2 CanHitLine overload not found; nothing written"); return 4; }

		const string hitWrapper = @"public static bool CanHit(Point Position1, int Width1, int Height1, Point Position2, int Width2, int Height2)
	{
		bool csharp = CanHitPointCSharp(Position1, Width1, Height1, Position2, Width2, Height2);
		return global::Terraria.PortDiag.CanHitBridge.CompareCanHit(Position1, Width1, Height1, Position2, Width2, Height2, csharp);
	}";
		const string lineWrapper = @"public static bool CanHitLine(Vector2 Position1, int Width1, int Height1, Vector2 Position2, int Width2, int Height2)
	{
		bool csharp = CanHitLineCSharp(Position1, Width1, Height1, Position2, Width2, Height2);
		return global::Terraria.PortDiag.CanHitBridge.CompareCanHitLine(Position1, Width1, Height1, Position2, Width2, Height2, csharp);
	}";
		var members = cls.Members;
		int hitAt = members.IndexOf(hit);
		members = members.Replace(hit, MakePrivate(hit.WithIdentifier(SyntaxFactory.Identifier(hit.Identifier.LeadingTrivia, "CanHitPointCSharp", hit.Identifier.TrailingTrivia))))
			.Insert(hitAt, SyntaxFactory.ParseMemberDeclaration(hitWrapper).WithTriviaFrom(hit));
		line = members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "CanHitLine" && m.ParameterList.Parameters.Count == 6);
		int lineAt = members.IndexOf(line);
		members = members.Replace(line, MakePrivate(line.WithIdentifier(SyntaxFactory.Identifier(line.Identifier.LeadingTrivia, "CanHitLineCSharp", line.Identifier.TrailingTrivia))))
			.Insert(lineAt, SyntaxFactory.ParseMemberDeclaration(lineWrapper).WithTriviaFrom(line));
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("can-hit " + (apply ? "applied" : "would apply") + ": 2 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteLineSight(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("line-sight: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		var specs = new (string Name, int Count, string Reference, string Marker, string Wrapper)[]
		{
			("HitLine", 8, "HitLineCSharp", "LineSightBridge.CompareHitLine(", @"public static bool HitLine(int x1, int y1, int x2, int y2, int ignoreX, int ignoreY, List<Point> ignoreTargets, out Point col)
	{
		bool csharp = HitLineCSharp(x1, y1, x2, y2, ignoreX, ignoreY, ignoreTargets, out Point csharpCol);
		return global::Terraria.PortDiag.LineSightBridge.CompareHitLine(x1, y1, x2, y2, ignoreX, ignoreY, ignoreTargets, csharp, csharpCol, out col);
	}"),
			("AnyWallOfTypeOnLine", 5, "AnyWallOfTypeOnLineCSharp", "LineSightBridge.CompareAnyWall(", @"public static bool AnyWallOfTypeOnLine(int x1, int y1, int x2, int y2, ushort wallId)
	{
		bool csharp = AnyWallOfTypeOnLineCSharp(x1, y1, x2, y2, wallId);
		return global::Terraria.PortDiag.LineSightBridge.CompareAnyWall(x1, y1, x2, y2, wallId, csharp);
	}"),
			("HitLineWall", 4, "HitLineWallCSharp", "LineSightBridge.CompareHitLineWall(", @"public static Point HitLineWall(int x1, int y1, int x2, int y2)
	{
		Point csharp = HitLineWallCSharp(x1, y1, x2, y2);
		return global::Terraria.PortDiag.LineSightBridge.CompareHitLineWall(x1, y1, x2, y2, csharp);
	}"),
		};
		string text = texts[tree.FilePath];
		int markers = specs.Count(s => text.Contains(s.Marker));
		int references = specs.Count(s => methods.Any(m => m.Identifier.ValueText == s.Reference));
		if ((markers != 0 || references != 0) && (markers != specs.Length || references != specs.Length))
		{ Console.Error.WriteLine("line-sight: bridge/reference set is partial; refusing divergent transformation"); return 4; }
		if (markers == specs.Length) { Console.WriteLine("line-sight " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		var members = cls.Members;
		foreach (var spec in specs)
		{
			var method = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == spec.Name && m.ParameterList.Parameters.Count == spec.Count);
			if (method == null || method.Body == null) { Console.Error.WriteLine("line-sight: reviewed method " + spec.Name + " not found; nothing written"); return 4; }
			int at = members.IndexOf(method);
			var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, spec.Reference, method.Identifier.TrailingTrivia)));
			members = members.Replace(method, renamed).Insert(at, SyntaxFactory.ParseMemberDeclaration(spec.Wrapper).WithTriviaFrom(method));
		}
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("line-sight " + (apply ? "applied" : "would apply") + ": 3 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteItemDefaults(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		// plans/59 ABI 36 (I36-003): Item.SetDefaults routes through the native run (ItemDefaultsBridge). The managed body
		// stays as SetDefaultsCSharp (private), and runs for a presentation write, a native error, or shadow mode.
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Item.cs"));
		if (tree == null) { Console.Error.WriteLine("item-defaults: expected exactly one Terraria/Item.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Item");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		string text = texts[tree.FilePath];
		bool marker = text.Contains("ItemDefaultsBridge.TryLive(");
		bool reference = methods.Any(m => m.Identifier.ValueText == "SetDefaultsCSharp" && m.ParameterList.Parameters.Count == 2);
		if (marker != reference) { Console.Error.WriteLine("item-defaults: bridge/reference marker pair is partial; refusing divergent transformation"); return 4; }
		if (marker) { Console.WriteLine("item-defaults " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		var method = methods.SingleOrDefault(m => m.Identifier.ValueText == "SetDefaults" && m.ParameterList.Parameters.Count == 2
			&& m.ParameterList.Parameters[0].Type != null && m.ParameterList.Parameters[0].Type.ToString() == "int");
		if (method == null || method.Body == null) { Console.Error.WriteLine("item-defaults: SetDefaults(int, ItemVariant) not found; nothing written"); return 4; }
		const string wrapperText = @"public void SetDefaults(int Type, ItemVariant variant = null)
	{
		if (global::Terraria.PortDiag.ItemDefaultsBridge.TryLive(this, Type, variant)) return;
		var native = global::Terraria.PortDiag.ItemDefaultsBridge.ShadowBegin(this, Type, variant);
		SetDefaultsCSharp(Type, variant);
		global::Terraria.PortDiag.ItemDefaultsBridge.ShadowCompare(this, native, Type);
	}";
		var members = cls.Members; int at = members.IndexOf(method);
		var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, "SetDefaultsCSharp", method.Identifier.TrailingTrivia)));
		members = members.Replace(method, renamed).Insert(at, SyntaxFactory.ParseMemberDeclaration(wrapperText).WithTriviaFrom(method));
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("item-defaults " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)"); return 0;
	}

	private static int RewriteRecipeLive(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		// plans/59 ABI 37 (recipes, live route): Recipe.SetupRecipes keeps its pristine body. When RecipeBridge.Live is
		// set, the AddRecipe rows (the table and the reverse recipes, from the native book) are populated and the body
		// jumps to the post-steps (RecipePost: CreateRequiredItemQuickLookups and the rest, as pristine orders them).
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Recipe.cs"));
		if (tree == null) { Console.Error.WriteLine("recipe-live: expected exactly one Terraria/Recipe.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Recipe");
		string text = texts[tree.FilePath];
		if (text.Contains("RecipeBridge.Populate(")) { Console.WriteLine("recipe-live " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		var method = cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "SetupRecipes" && m.ParameterList.Parameters.Count == 0);
		if (method == null || method.Body == null) { Console.Error.WriteLine("recipe-live: SetupRecipes() not found; nothing written"); return 4; }
		var stmts = method.Body.Statements.ToList();
		var setup = stmts.Where(s => s.ToString().Trim() == "SetupTileInheritance();").ToList();
		var quick = stmts.Where(s => s.ToString().Trim() == "CreateRequiredItemQuickLookups();").ToList();
		if (setup.Count != 1 || quick.Count != 1) { Console.Error.WriteLine("recipe-live: anchors not unique; nothing written"); return 4; }
		var list = new List<StatementSyntax>();
		foreach (var s in stmts)
		{
			if (s == quick[0]) list.Add(SyntaxFactory.LabeledStatement("RecipePost", s).WithTriviaFrom(s));
			else list.Add(s);
			if (s == setup[0])
				list.Add(SyntaxFactory.ParseStatement("if (global::Terraria.PortDiag.RecipeBridge.Live) { global::Terraria.PortDiag.RecipeBridge.Populate(); goto RecipePost; }").WithTriviaFrom(s));
		}
		var newMethod = method.WithBody(method.Body.WithStatements(SyntaxFactory.List(list)));
		var output = root.ReplaceNode(method, newMethod).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("recipe-live " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)"); return 0;
	}

	private static int RewriteItemLive(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		// plans/59 ABI 38 step 5 (world items, live route). Each edit prepends (or, with `after`, inserts after the first
		// statement with that text) statements in a pristine method; the pristine body is kept. Guarded by `guard`: a method
		// that already holds the guard text is left alone, so a second apply writes nothing.
		//   WorldItem.UpdateItem(int): after `whoAmI = i;`: the pump when ItemBridge.Live (fallback: the managed body, counted).
		//   WorldItem.FindOwner: the owner entry when ItemBridge.Live (fallback counted).
		//   WorldItem.TurnToAirAndSync, Item.NewItem (both overloads), MessageBuffer.GetData, Player.PickupItem: InvalidateTick
		//   (managed code changes Main.item there; the next pump call repacks the table).
		const string Bridge = "global::Terraria.PortDiag.ItemBridge", Census = "global::Terraria.PortDiag.ItemCensus";
		var edits = new List<(string File, string Class, string Method, int Params, string After, string Stmt, string Guard)>
		{
			("/Terraria/WorldItem.cs", "WorldItem", "UpdateItem", 1, "whoAmI = i;",
				"if (" + Bridge + ".Live) { if (" + Bridge + ".RunEntry(" + Bridge + ".EntryUpdateItem, i, 0)) return; " + Bridge + ".InvalidateTick(); } " + Census + ".Managed(this);", "ItemBridge.Live"),
			("/Terraria/WorldItem.cs", "WorldItem", "FindOwner", 1, null,
				"if (" + Bridge + ".Live && " + Bridge + ".RunOwner(this, forceAssignToServer)) return; " + Census + ".OwnerManaged();", "ItemBridge.RunOwner"),
			("/Terraria/WorldItem.cs", "WorldItem", "TurnToAirAndSync", 0, null, Bridge + ".InvalidateTick();", "ItemBridge.InvalidateTick"),
			("/Terraria/Item.cs", "Item", "NewItem", 12, null, Bridge + ".InvalidateTick();", "ItemBridge.InvalidateTick"),
			("/Terraria/Item.cs", "Item", "NewItem", 9, null, Bridge + ".InvalidateTick();", "ItemBridge.InvalidateTick"),
			("/Terraria/MessageBuffer.cs", "MessageBuffer", "GetData", 3, null, Bridge + ".InvalidateTick();", "ItemBridge.InvalidateTick"),
			("/Terraria/Player.cs", "Player", "PickupItem", 1, null, Bridge + ".InvalidateTick();", "ItemBridge.InvalidateTick"),
		};
		var roots = new Dictionary<string, SyntaxNode>();
		var changedFiles = new HashSet<string>();
		int applied = 0;
		foreach (var e in edits)
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(e.File));
			if (tree == null) { Console.Error.WriteLine("item-live: expected exactly one " + e.File + "; nothing written"); return 4; }
			var root = roots.TryGetValue(tree.FilePath, out var r) ? r : tree.GetRoot();
			var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Where(c => c.Identifier.ValueText == e.Class).ToList();
			if (cls.Count != 1) { Console.Error.WriteLine("item-live: class " + e.Class + " not unique in " + e.File + "; nothing written"); return 4; }
			var methods = cls[0].Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == e.Method && m.ParameterList.Parameters.Count == e.Params).ToList();
			if (methods.Count != 1 || methods[0].Body == null) { Console.Error.WriteLine("item-live: " + e.Class + "." + e.Method + "/" + e.Params + " not unique; nothing written"); return 4; }
			var method = methods[0];
			if (method.Body.ToString().Contains(e.Guard)) continue;
			var stmts = method.Body.Statements.ToList();
			int at = 0;
			if (e.After != null)
			{
				at = stmts.FindIndex(s => s.ToString().Trim() == e.After);
				if (at < 0) { Console.Error.WriteLine("item-live: anchor '" + e.After + "' not found in " + e.Method + "; nothing written"); return 4; }
				at++;
			}
			var list = new List<StatementSyntax>(stmts);
			list.Insert(at, SyntaxFactory.ParseStatement(e.Stmt));
			var newMethod = method.WithBody(method.Body.WithStatements(SyntaxFactory.List(list)));
			roots[tree.FilePath] = root.ReplaceNode(method, newMethod);
			changedFiles.Add(tree.FilePath);
			applied++;
		}
		if (apply) foreach (var f in changedFiles) File.WriteAllText(f, roots[f].ToFullString());
		Console.WriteLine("item-live " + (apply ? "applied" : "would apply") + ": " + applied + " edit(s) in " + changedFiles.Count + " file(s)"); return 0;
	}

	private static int RewriteLootLive(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		// plans/59 ABI 39 part 6b (loot bags, crates, dev armor, live route). Each method gets one statement at its top:
		// when LootBridge.Live and the native run applied the call, the managed body is skipped (a refusal runs the body,
		// counted in LootBridge). Guarded by `LootBridge.Live`: a second apply writes nothing.
		//   Player.OpenBossBag(int): kind 0, the bag type.   Player.OpenFishingCrate(int): kind 1, the crate's item id.
		//   Player.TryGettingDevArmor(source): kind 2.
		const string Bridge = "global::Terraria.PortDiag.LootBridge";
		var edits = new List<(string Method, string Stmt)>
		{
			("OpenBossBag", "if (" + Bridge + ".Live && " + Bridge + ".Run(this, 0, type)) return;"),
			("OpenFishingCrate", "if (" + Bridge + ".Live && " + Bridge + ".Run(this, 1, crateItemID)) return;"),
			("TryGettingDevArmor", "if (" + Bridge + ".Live && " + Bridge + ".Run(this, 2, 0)) return;"),
		};
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Player.cs"));
		if (tree == null) { Console.Error.WriteLine("loot-live: expected exactly one /Terraria/Player.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		int applied = 0;
		foreach (var e in edits)
		{
			var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Where(c => c.Identifier.ValueText == "Player").ToList();
			if (cls.Count != 1) { Console.Error.WriteLine("loot-live: class Player not unique; nothing written"); return 4; }
			var methods = cls[0].Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == e.Method && m.ParameterList.Parameters.Count == 1).ToList();
			if (methods.Count != 1 || methods[0].Body == null) { Console.Error.WriteLine("loot-live: Player." + e.Method + " not unique; nothing written"); return 4; }
			var method = methods[0];
			if (method.Body.ToString().Contains("LootBridge.Live")) continue;
			var list = new List<StatementSyntax>(method.Body.Statements);
			list.Insert(0, SyntaxFactory.ParseStatement(e.Stmt));
			root = root.ReplaceNode(method, method.WithBody(method.Body.WithStatements(SyntaxFactory.List(list))));
			applied++;
		}
		if (apply && applied > 0) File.WriteAllText(tree.FilePath, root.ToFullString());
		Console.WriteLine("loot-live " + (apply ? "applied" : "would apply") + ": " + applied + " edit(s) in " + (applied > 0 ? 1 : 0) + " file(s)"); return 0;
	}

	private static int RewriteSceneParticles(List<SyntaxTree> trees, bool apply)
	{
		// Plan 75, 15b-5. Particles are the client's and draw from the game's random streams; the scene of the state check has no pictures and makes
		// none. A guard at the top of ParticleOrchestrator.SpawnParticlesDirect; a second apply writes nothing.
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/GameContent/Drawing/ParticleOrchestrator.cs"));
		if (tree == null) { Console.Error.WriteLine("scene-particles: expected exactly one ParticleOrchestrator.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var found = root.DescendantNodes().OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == "SpawnParticlesDirect").ToList();
		if (found.Count != 1 || found[0].Body == null) { Console.Error.WriteLine("scene-particles: SpawnParticlesDirect not unique; nothing written"); return 4; }
		int edits = found[0].Body.ToString().Contains("StateScene.Loaded") ? 0 : 1;
		root = root.ReplaceNode(found[0], found[0].WithBody(found[0].Body.WithStatements(found[0].Body.Statements.Insert(0, SyntaxFactory.ParseStatement("if (global::Terraria.PortDiag.StateScene.Loaded) return;\n")))));
		if (apply && edits > 0) File.WriteAllText(tree.FilePath, root.ToFullString());
		Console.WriteLine("scene-particles " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s)"); return 0;
	}

	private static int RewriteShopsLive(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		// plans/59 ABI 41 (chests and shops, live route). A guard statement at the top of each method the bridge runs:
		//   Chest.SetupShop(type)          if (ShopBridge.Live && ShopBridge.TrySetupShop(this, type)) return;
		//   Chest.SetupTravelShop()        if (ShopBridge.Live && ShopBridge.TrySetupTravelShop()) return;
		//   Chest.IsEmpty()                if (ShopBridge.Live && ShopBridge.TryChestIsEmpty(this, out bool r)) return r;
		//   Chest.FillWithEmptyInstances() if (ShopBridge.Live && ShopBridge.TryFillWithEmpty(this, out _itemsGotSet)) return;
		// A refusal writes nothing and the managed body runs (counted in ShopBridge). Guarded by `ShopBridge.Live`: a second
		// apply writes nothing.
		const string Bridge = "global::Terraria.PortDiag.ShopBridge";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Chest.cs"));
		if (tree == null) { Console.Error.WriteLine("shops-live: expected exactly one /Terraria/Chest.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Where(c => c.Identifier.ValueText == "Chest").ToList();
		if (cls.Count != 1) { Console.Error.WriteLine("shops-live: class Chest not unique; nothing written"); return 4; }
		var guards = new Dictionary<string, string>
		{
			["SetupShop"] = "if (" + Bridge + ".Live && " + Bridge + ".TrySetupShop(this, type)) return;",
			["SetupTravelShop"] = "if (" + Bridge + ".Live && " + Bridge + ".TrySetupTravelShop()) return;",
			["IsEmpty"] = "if (" + Bridge + ".Live && " + Bridge + ".TryChestIsEmpty(this, out bool shopsEmpty)) return shopsEmpty;",
			["FillWithEmptyInstances"] = "if (" + Bridge + ".Live && " + Bridge + ".TryFillWithEmpty(this, out _itemsGotSet)) return;",
		};
		var edits = new Dictionary<MethodDeclarationSyntax, MethodDeclarationSyntax>();
		foreach (var kv in guards)
		{
			var methods = cls[0].Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == kv.Key).ToList();
			if (methods.Count != 1 || methods[0].Body == null) { Console.Error.WriteLine("shops-live: Chest." + kv.Key + " not unique; nothing written"); return 4; }
			if (methods[0].Body.ToString().Contains("ShopBridge.Live")) continue;
			var m = methods[0];
			edits[m] = m.WithBody(m.Body.WithStatements(m.Body.Statements.Insert(0, SyntaxFactory.ParseStatement(kv.Value))));
		}
		if (edits.Count == 0) { Console.WriteLine("shops-live would apply: 0 edit(s) in 0 file(s) (already applied)"); return 0; }
		root = root.ReplaceNodes(edits.Keys, (orig, _) => edits[orig]);
		if (apply) File.WriteAllText(tree.FilePath, root.ToFullString());
		Console.WriteLine("shops-live " + (apply ? "applied" : "would apply") + ": " + edits.Count + " edit(s) in 1 file(s)"); return 0;
	}

	private static int RewriteDropsLive(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		// plans/59 ABI 40 part 2b (NPC drops, live route). The resolver call in NPC.NPCLoot_DropItems becomes
		//   if (!(DropBridge.Live && DropBridge.Run(info))) Main.ItemDropSolver.TryDropping(info);
		// so a native run that applied the drops skips the managed resolver, and a refusal runs it (counted in DropBridge).
		// Guarded by `DropBridge.Live`: a second apply writes nothing.
		const string Bridge = "global::Terraria.PortDiag.DropBridge";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/NPC.cs"));
		if (tree == null) { Console.Error.WriteLine("drops-live: expected exactly one /Terraria/NPC.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Where(c => c.Identifier.ValueText == "NPC").ToList();
		if (cls.Count != 1) { Console.Error.WriteLine("drops-live: class NPC not unique; nothing written"); return 4; }
		var methods = cls[0].Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == "NPCLoot_DropItems").ToList();
		if (methods.Count != 1 || methods[0].Body == null) { Console.Error.WriteLine("drops-live: NPC.NPCLoot_DropItems not unique; nothing written"); return 4; }
		var method = methods[0];
		if (method.Body.ToString().Contains("DropBridge.Live")) { Console.WriteLine("drops-live would apply: 0 edit(s) in 0 file(s) (already applied)"); return 0; }
		var stmts = new List<StatementSyntax>(method.Body.Statements);
		int idx = stmts.FindIndex(s => s is ExpressionStatementSyntax es && es.Expression.ToString().Trim() == "Main.ItemDropSolver.TryDropping(info)");
		if (idx < 0) { Console.Error.WriteLine("drops-live: resolver call not found; nothing written"); return 4; }
		stmts[idx] = SyntaxFactory.ParseStatement("if (!(" + Bridge + ".Live && " + Bridge + ".Run(info))) Main.ItemDropSolver.TryDropping(info);");
		root = root.ReplaceNode(method, method.WithBody(method.Body.WithStatements(SyntaxFactory.List(stmts))));
		if (apply) File.WriteAllText(tree.FilePath, root.ToFullString());
		Console.WriteLine("drops-live " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)"); return 0;
	}

	private static int RewriteCanHitCheck(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("can-hit-check: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		string text = texts[tree.FilePath];
		bool marker = text.Contains("CanHitBridge.CompareCanHitWithCheck(");
		bool reference = methods.Any(m => m.Identifier.ValueText == "CanHitWithCheckCSharp" && m.ParameterList.Parameters.Count == 7);
		if (marker != reference) { Console.Error.WriteLine("can-hit-check: bridge/reference marker pair is partial; refusing divergent transformation"); return 4; }
		if (marker) { Console.WriteLine("can-hit-check " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		var method = methods.SingleOrDefault(m => m.Identifier.ValueText == "CanHitWithCheck" && m.ParameterList.Parameters.Count == 7
			&& m.ParameterList.Parameters[0].Type != null && m.ParameterList.Parameters[0].Type.ToString().EndsWith("Vector2"));
		if (method == null || method.Body == null) { Console.Error.WriteLine("can-hit-check: reviewed Vector2 overload not found; nothing written"); return 4; }
		const string wrapperText = @"public static bool CanHitWithCheck(Vector2 Position1, int Width1, int Height1, Vector2 Position2, int Width2, int Height2, Utils.TileActionAttempt check)
	{
		var recorder = global::Terraria.PortDiag.CanHitBridge.BeginCheck(check);
		bool csharp = CanHitWithCheckCSharp(Position1, Width1, Height1, Position2, Width2, Height2, recorder.Invoke);
		return global::Terraria.PortDiag.CanHitBridge.CompareCanHitWithCheck(Position1, Width1, Height1, Position2, Width2, Height2, recorder, csharp);
	}";
		var members = cls.Members; int at = members.IndexOf(method);
		var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, "CanHitWithCheckCSharp", method.Identifier.TrailingTrivia)));
		members = members.Replace(method, renamed).Insert(at, SyntaxFactory.ParseMemberDeclaration(wrapperText).WithTriviaFrom(method));
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("can-hit-check " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)"); return 0;
	}

	private static int RewriteWallSubsteps(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("wall-substeps: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		string text = texts[tree.FilePath];
		bool wallMarker = text.Contains("LineSightBridge.CompareWallSubstep(");
		bool specificMarker = text.Contains("LineSightBridge.CompareSpecificWallSubstep(");
		bool wallReference = methods.Any(m => m.Identifier.ValueText == "HitWallSubstepCSharp" && m.ParameterList.Parameters.Count == 2);
		bool specificReference = methods.Any(m => m.Identifier.ValueText == "HitSpecificWallSubstepCSharp" && m.ParameterList.Parameters.Count == 3);
		int complete = (wallMarker ? 1 : 0) + (specificMarker ? 1 : 0) + (wallReference ? 1 : 0) + (specificReference ? 1 : 0);
		if (complete != 0 && complete != 4) { Console.Error.WriteLine("wall-substeps: bridge/reference set is partial; refusing divergent transformation"); return 4; }
		if (complete == 4)
		{
			var anyReference = methods.SingleOrDefault(m => m.Identifier.ValueText == "AnyWallOfTypeOnLineCSharp");
			var lineReference = methods.SingleOrDefault(m => m.Identifier.ValueText == "HitLineWallCSharp");
			if (anyReference == null || lineReference == null
				|| anyReference.DescendantNodes().OfType<InvocationExpressionSyntax>().Any(i => i.Expression.ToString() == "HitSpecificWallSubstep")
				|| lineReference.DescendantNodes().OfType<InvocationExpressionSyntax>().Any(i => i.Expression.ToString() == "HitWallSubstep"))
			{ Console.Error.WriteLine("wall-substeps: preserved line-walker references are not independent; refusing divergent transformation"); return 4; }
			Console.WriteLine("wall-substeps " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0;
		}

		var wall = methods.SingleOrDefault(m => m.Identifier.ValueText == "HitWallSubstep" && m.ParameterList.Parameters.Count == 2);
		var specific = methods.SingleOrDefault(m => m.Identifier.ValueText == "HitSpecificWallSubstep" && m.ParameterList.Parameters.Count == 3);
		var any = methods.SingleOrDefault(m => m.Identifier.ValueText == "AnyWallOfTypeOnLineCSharp");
		var line = methods.SingleOrDefault(m => m.Identifier.ValueText == "HitLineWallCSharp");
		if (wall == null || wall.Body == null || specific == null || specific.Body == null || any == null || line == null)
		{ Console.Error.WriteLine("wall-substeps: reviewed helpers or preserved line walkers not found; nothing written"); return 4; }

		const string wallWrapper = @"public static bool HitWallSubstep(int x, int y)
	{
		bool csharp = HitWallSubstepCSharp(x, y);
		return global::Terraria.PortDiag.LineSightBridge.CompareWallSubstep(x, y, csharp);
	}";
		const string specificWrapper = @"public static bool HitSpecificWallSubstep(int x, int y, ushort wallId)
	{
		bool csharp = HitSpecificWallSubstepCSharp(x, y, wallId);
		return global::Terraria.PortDiag.LineSightBridge.CompareSpecificWallSubstep(x, y, wallId, csharp);
	}";

		MethodDeclarationSyntax Retarget(MethodDeclarationSyntax method, string oldName, string newName)
		{
			var names = method.DescendantNodes().OfType<IdentifierNameSyntax>().Where(n => n.Identifier.ValueText == oldName).ToArray();
			return method.ReplaceNodes(names, (original, _) => original.WithIdentifier(SyntaxFactory.Identifier(original.Identifier.LeadingTrivia, newName, original.Identifier.TrailingTrivia)));
		}
		var members = cls.Members;
		members = members.Replace(any, Retarget(any, "HitSpecificWallSubstep", "HitSpecificWallSubstepCSharp"));
		line = members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "HitLineWallCSharp");
		members = members.Replace(line, Retarget(line, "HitWallSubstep", "HitWallSubstepCSharp"));
		wall = members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "HitWallSubstep" && m.ParameterList.Parameters.Count == 2);
		int wallAt = members.IndexOf(wall);
		members = members.Replace(wall, MakePrivate(wall.WithIdentifier(SyntaxFactory.Identifier(wall.Identifier.LeadingTrivia, "HitWallSubstepCSharp", wall.Identifier.TrailingTrivia))))
			.Insert(wallAt, SyntaxFactory.ParseMemberDeclaration(wallWrapper).WithTriviaFrom(wall));
		specific = members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "HitSpecificWallSubstep" && m.ParameterList.Parameters.Count == 3);
		int specificAt = members.IndexOf(specific);
		members = members.Replace(specific, MakePrivate(specific.WithIdentifier(SyntaxFactory.Identifier(specific.Identifier.LeadingTrivia, "HitSpecificWallSubstepCSharp", specific.Identifier.TrailingTrivia))))
			.Insert(specificAt, SyntaxFactory.ParseMemberDeclaration(specificWrapper).WithTriviaFrom(specific));
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("wall-substeps " + (apply ? "applied" : "would apply") + ": 4 edit(s) in 1 file(s)"); return 0;
	}

	private static int RewriteLiquidContact(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("liquid-contact: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		var specs = new (string Name, int Count, string FirstType, string Reference, string Marker, string Wrapper)[]
		{
			("DrownCollision", 5, "Vector2", "DrownCollisionCSharp", "LiquidContactBridge.CompareDrown(", @"public static bool DrownCollision(Vector2 Position, int Width, int Height, float gravDir = -1f, bool includeSlopes = false)
	{
		bool csharp = DrownCollisionCSharp(Position, Width, Height, gravDir, includeSlopes);
		return global::Terraria.PortDiag.LiquidContactBridge.CompareDrown(Position, Width, Height, gravDir, includeSlopes, csharp);
	}"),
			("WetCollision", 3, "Vector2", "WetCollisionCSharp", "LiquidContactBridge.CompareWet(", @"public static bool WetCollision(Vector2 Position, int Width, int Height)
	{
		bool csharp = WetCollisionCSharp(Position, Width, Height);
		bool csharpHoney = honey;
		bool csharpShimmer = shimmer;
		return global::Terraria.PortDiag.LiquidContactBridge.CompareWet(Position, Width, Height, csharp, csharpHoney, csharpShimmer);
	}"),
			("LavaCollision", 3, "Vector2", "LavaCollisionCSharp", "LiquidContactBridge.CompareLava(", @"public static bool LavaCollision(Vector2 Position, int Width, int Height)
	{
		bool csharp = LavaCollisionCSharp(Position, Width, Height);
		return global::Terraria.PortDiag.LiquidContactBridge.CompareLava(Position, Width, Height, csharp);
	}"),
			("GetWaterLine", 3, "int", "GetWaterLineCSharp", "LiquidContactBridge.BeginWaterLine(X, Y, false)", @"public static bool GetWaterLine(int X, int Y, out float waterLineHeight)
	{
		var probe = global::Terraria.PortDiag.LiquidContactBridge.BeginWaterLine(X, Y, false);
		bool csharp = GetWaterLineCSharp(X, Y, out float csharpHeight);
		return global::Terraria.PortDiag.LiquidContactBridge.FinishWaterLine(probe, X, Y, csharp, csharpHeight, out waterLineHeight);
	}"),
			("GetWaterLineIterate", 3, "int", "GetWaterLineIterateCSharp", "LiquidContactBridge.BeginWaterLine(X, Y, true)", @"public static bool GetWaterLineIterate(int X, int Y, out float waterLineHeight)
	{
		var probe = global::Terraria.PortDiag.LiquidContactBridge.BeginWaterLine(X, Y, true);
		bool csharp = GetWaterLineIterateCSharp(X, Y, out float csharpHeight);
		return global::Terraria.PortDiag.LiquidContactBridge.FinishWaterLine(probe, X, Y, csharp, csharpHeight, out waterLineHeight);
	}"),
		};
		string text = texts[tree.FilePath];
		int markers = specs.Count(s => text.Contains(s.Marker));
		int references = specs.Count(s => methods.Any(m => m.Identifier.ValueText == s.Reference));
		if ((markers != 0 || references != 0) && (markers != specs.Length || references != specs.Length))
		{ Console.Error.WriteLine("liquid-contact: bridge/reference set is partial; refusing divergent transformation"); return 4; }
		if (markers == specs.Length) { Console.WriteLine("liquid-contact " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		var members = cls.Members;
		foreach (var spec in specs)
		{
			var method = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == spec.Name
				&& m.ParameterList.Parameters.Count == spec.Count && m.ParameterList.Parameters[0].Type != null
				&& m.ParameterList.Parameters[0].Type.ToString().EndsWith(spec.FirstType));
			if (method == null || method.Body == null) { Console.Error.WriteLine("liquid-contact: reviewed method " + spec.Name + " not found; nothing written"); return 4; }
			int at = members.IndexOf(method);
			var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, spec.Reference, method.Identifier.TrailingTrivia)));
			members = members.Replace(method, renamed).Insert(at, SyntaxFactory.ParseMemberDeclaration(spec.Wrapper).WithTriviaFrom(method));
		}
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("liquid-contact " + (apply ? "applied" : "would apply") + ": 5 edit(s) in 1 file(s)"); return 0;
	}

	private static int RewriteWaterCollision(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("water-collision: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		string text = texts[tree.FilePath];
		bool marker = text.Contains("WaterCollisionBridge.Compare(");
		bool reference = methods.Any(m => m.Identifier.ValueText == "WaterCollisionCSharp" && m.ParameterList.Parameters.Count == 7);
		if (marker != reference) { Console.Error.WriteLine("water-collision: bridge/reference marker pair is partial; refusing divergent transformation"); return 4; }
		if (marker) { Console.WriteLine("water-collision " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		var method = methods.SingleOrDefault(m => m.Identifier.ValueText == "WaterCollision" && m.ParameterList.Parameters.Count == 7
			&& m.ParameterList.Parameters[0].Type != null && m.ParameterList.Parameters[0].Type.ToString().EndsWith("Vector2"));
		if (method == null || method.Body == null) { Console.Error.WriteLine("water-collision: reviewed method not found; nothing written"); return 4; }
		const string wrapper = @"public static Vector2 WaterCollision(Vector2 Position, Vector2 Velocity, int Width, int Height, bool fallThrough = false, bool fall2 = false, bool lavaWalk = true)
	{
		Vector2 csharp = WaterCollisionCSharp(Position, Velocity, Width, Height, fallThrough, fall2, lavaWalk);
		return global::Terraria.PortDiag.WaterCollisionBridge.Compare(Position, Velocity, Width, Height, fallThrough, fall2, lavaWalk, csharp);
	}";
		var members = cls.Members; int at = members.IndexOf(method);
		var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, "WaterCollisionCSharp", method.Identifier.TrailingTrivia)));
		members = members.Replace(method, renamed).Insert(at, SyntaxFactory.ParseMemberDeclaration(wrapper).WithTriviaFrom(method));
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("water-collision " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)"); return 0;
	}

	private static int RewriteMovementCollision(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("movement-collision: expected exactly one Terraria/Collision.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		string text = texts[tree.FilePath];
		bool marker = text.Contains("MovementCollisionBridge.CompareTile(") && text.Contains("MovementCollisionBridge.CompareNoSlope(");
		bool references = methods.Any(m => m.Identifier.ValueText == "TileCollisionCSharp" && m.ParameterList.Parameters.Count == 10)
			&& methods.Any(m => m.Identifier.ValueText == "noSlopeCollisionCSharp" && m.ParameterList.Parameters.Count == 6);
		if (marker != references) { Console.Error.WriteLine("movement-collision: bridge/reference set is partial; refusing divergent transformation"); return 4; }
		if (marker) { Console.WriteLine("movement-collision " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		var tile = methods.SingleOrDefault(m => m.Identifier.ValueText == "TileCollision" && m.ParameterList.Parameters.Count == 10);
		var noSlope = methods.SingleOrDefault(m => m.Identifier.ValueText == "noSlopeCollision" && m.ParameterList.Parameters.Count == 6);
		if (tile == null || tile.Body == null || noSlope == null || noSlope.Body == null) { Console.Error.WriteLine("movement-collision: reviewed methods not found; nothing written"); return 4; }
		const string tileWrapper = @"public static Vector2 TileCollision(Vector2 Position, Vector2 Velocity, int Width, int Height, bool fallThrough = false, bool fall2 = false, int gravDir = 1, bool ignoreDoors = false, bool ignoreAetheriumPlatforms = false, bool hoik = true)
	{
		Vector2 csharp = TileCollisionCSharp(Position, Velocity, Width, Height, fallThrough, fall2, gravDir, ignoreDoors, ignoreAetheriumPlatforms, hoik);
		return global::Terraria.PortDiag.MovementCollisionBridge.CompareTile(Position, Velocity, Width, Height, fallThrough, fall2, gravDir, ignoreDoors, ignoreAetheriumPlatforms, hoik, csharp, up, down);
	}";
		const string noSlopeWrapper = @"public static Vector2 noSlopeCollision(Vector2 Position, Vector2 Velocity, int Width, int Height, bool fallThrough = false, bool fall2 = false)
	{
		Vector2 csharp = noSlopeCollisionCSharp(Position, Velocity, Width, Height, fallThrough, fall2);
		return global::Terraria.PortDiag.MovementCollisionBridge.CompareNoSlope(Position, Velocity, Width, Height, fallThrough, fall2, csharp, up, down);
	}";
		var members = cls.Members;
		int tileAt = members.IndexOf(tile), noSlopeAt = members.IndexOf(noSlope);
		var currentTile = (MethodDeclarationSyntax)members[tileAt];
		members = members.Replace(currentTile, MakePrivate(currentTile.WithIdentifier(SyntaxFactory.Identifier(currentTile.Identifier.LeadingTrivia, "TileCollisionCSharp", currentTile.Identifier.TrailingTrivia))))
			.Insert(tileAt, SyntaxFactory.ParseMemberDeclaration(tileWrapper).WithTriviaFrom(currentTile));
		var currentNoSlope = (MethodDeclarationSyntax)members[noSlopeAt];
		members = members.Replace(currentNoSlope, MakePrivate(currentNoSlope.WithIdentifier(SyntaxFactory.Identifier(currentNoSlope.Identifier.LeadingTrivia, "noSlopeCollisionCSharp", currentNoSlope.Identifier.TrailingTrivia))))
			.Insert(noSlopeAt, SyntaxFactory.ParseMemberDeclaration(noSlopeWrapper).WithTriviaFrom(currentNoSlope));
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("movement-collision " + (apply ? "applied" : "would apply") + ": 2 edit(s) in 1 file(s)"); return 0;
	}

	private static int RewriteSlopeCollision(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Collision.cs"));
		if(tree==null){Console.Error.WriteLine("slope-collision: Collision.cs missing");return 4;}
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Collision");
		var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();string text=texts[tree.FilePath];
		bool marker=text.Contains("MovementCollisionBridge.CompareSlope(")&&text.Contains("MovementCollisionBridge.CompareWalk(");
		bool refs=methods.Any(m=>m.Identifier.ValueText=="SlopeCollisionCSharp"&&m.ParameterList.Parameters.Count==7)
			&&methods.Any(m=>m.Identifier.ValueText=="WalkDownSlopeCSharp"&&m.ParameterList.Parameters.Count==5);
		if(marker!=refs){Console.Error.WriteLine("slope-collision: partial state; refusing");return 4;}
		if(marker){Console.WriteLine("slope-collision "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		var slope=methods.SingleOrDefault(m=>m.Identifier.ValueText=="SlopeCollision"&&m.ParameterList.Parameters.Count==7);
		var walk=methods.SingleOrDefault(m=>m.Identifier.ValueText=="WalkDownSlope"&&m.ParameterList.Parameters.Count==5);
		if(slope==null||slope.Body==null||walk==null||walk.Body==null){Console.Error.WriteLine("slope-collision: reviewed methods missing");return 4;}
		const string slopeWrapper=@"public static Vector4 SlopeCollision(Vector2 Position, Vector2 Velocity, int Width, int Height, float gravity = 0f, bool fall = false, bool ignoreAetheriumPlatforms = false)
	{
		Vector4 csharp = SlopeCollisionCSharp(Position, Velocity, Width, Height, gravity, fall, ignoreAetheriumPlatforms);
		return global::Terraria.PortDiag.MovementCollisionBridge.CompareSlope(Position, Velocity, Width, Height, gravity, fall, ignoreAetheriumPlatforms, csharp, stair, stairFall, sloping, up, down);
	}";
		const string walkWrapper=@"public static Vector4 WalkDownSlope(Vector2 Position, Vector2 Velocity, int Width, int Height, float gravity = 0f)
	{
		Vector4 csharp = WalkDownSlopeCSharp(Position, Velocity, Width, Height, gravity);
		return global::Terraria.PortDiag.MovementCollisionBridge.CompareWalk(Position, Velocity, Width, Height, gravity, csharp);
	}";
		var renamedSlope=MakePrivate(slope.WithIdentifier(SyntaxFactory.Identifier(slope.Identifier.LeadingTrivia,"SlopeCollisionCSharp",slope.Identifier.TrailingTrivia)));
		var calls=renamedSlope.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression is IdentifierNameSyntax n&&n.Identifier.ValueText=="TileCollision").ToList();
		renamedSlope=renamedSlope.ReplaceNodes(calls,(old,repl)=>repl.WithExpression(SyntaxFactory.IdentifierName("TileCollisionCSharp").WithTriviaFrom(repl.Expression)));
		var members=cls.Members;int slopeAt=members.IndexOf(slope),walkAt=members.IndexOf(walk);
		var currentSlope=(MethodDeclarationSyntax)members[slopeAt];members=members.Replace(currentSlope,renamedSlope).Insert(slopeAt,SyntaxFactory.ParseMemberDeclaration(slopeWrapper).WithTriviaFrom(currentSlope));
		var currentWalk=(MethodDeclarationSyntax)members[walkAt];members=members.Replace(currentWalk,MakePrivate(currentWalk.WithIdentifier(SyntaxFactory.Identifier(currentWalk.Identifier.LeadingTrivia,"WalkDownSlopeCSharp",currentWalk.Identifier.TrailingTrivia)))).Insert(walkAt,SyntaxFactory.ParseMemberDeclaration(walkWrapper).WithTriviaFrom(currentWalk));
		var output=root.ReplaceNode(cls,cls.WithMembers(members)).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);
		Console.WriteLine("slope-collision "+(apply?"applied":"would apply")+": 2 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteCollisionSearch(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Collision.cs"));
		if (tree == null) { Console.Error.WriteLine("collision-search: Collision.cs missing"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Collision");
		var specs = new[]
		{
			("BuildTileContacts", 4, "BuildTileContactsCSharp"),
			("TileCollisionInStepsOf16", 5, "TileCollisionInStepsOf16CSharp"),
			("TryChangingSizeFromBottomCenter", 4, "TryChangingSizeFromBottomCenterCSharp"),
			("IsClearSpotTest", 9, "IsClearSpotTestCSharp"),
			("FindCollisionTile", 10, "FindCollisionTileCSharp"),
			("FindCollisionDirection", 7, "FindCollisionDirectionCSharp"),
		};
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		int markers = specs.Count(s => methods.Any(m => m.Identifier.ValueText == s.Item3 && m.ParameterList.Parameters.Count == s.Item2));
		bool bridge = texts[tree.FilePath].Contains("CollisionSearchBridge.CompareContacts(")
			&& texts[tree.FilePath].Contains("CollisionSearchBridge.CompareDirection(");
		if ((markers != 0 && markers != specs.Length) || bridge != (markers == specs.Length))
		{ Console.Error.WriteLine("collision-search: bridge/reference set is partial; refusing divergent transformation"); return 4; }
		if (bridge) { Console.WriteLine("collision-search " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		foreach (var s in specs)
		{
			var found = methods.Where(m => m.Identifier.ValueText == s.Item1 && m.ParameterList.Parameters.Count == s.Item2).ToList();
			if (found.Count != 1 || found[0].Body == null) { Console.Error.WriteLine("collision-search: reviewed method " + s.Item1 + " missing or ambiguous"); return 4; }
		}
		var wrappers = new Dictionary<string, string>
		{
			["BuildTileContacts"] = @"public static void BuildTileContacts(Vector2 Position, int Width, int Height, List<TileContact> contactTiles)
	{
		BuildTileContactsCSharp(Position, Width, Height, contactTiles);
		global::Terraria.PortDiag.CollisionSearchBridge.CompareContacts(Position, Width, Height, contactTiles);
	}",
			["TileCollisionInStepsOf16"] = @"public static float TileCollisionInStepsOf16(Vector2 Position, Vector2 normalizedDirection, float amount, int Width, int Height)
	{
		var initial = global::Terraria.PortDiag.CollisionSearchBridge.Capture();
		float csharp = TileCollisionInStepsOf16CSharp(Position, normalizedDirection, amount, Width, Height);
		var finalState = global::Terraria.PortDiag.CollisionSearchBridge.Capture();
		return global::Terraria.PortDiag.CollisionSearchBridge.CompareSteps(Position, normalizedDirection, amount, Width, Height, initial, csharp, finalState);
	}",
			["TryChangingSizeFromBottomCenter"] = @"public static bool TryChangingSizeFromBottomCenter(Rectangle hitbox, int targetWidth, int targetHeight, out Rectangle changedHitbox)
	{
		var initial = global::Terraria.PortDiag.CollisionSearchBridge.Capture();
		bool csharp = TryChangingSizeFromBottomCenterCSharp(hitbox, targetWidth, targetHeight, out Rectangle csharpHitbox);
		var finalState = global::Terraria.PortDiag.CollisionSearchBridge.Capture();
		return global::Terraria.PortDiag.CollisionSearchBridge.CompareSize(hitbox, targetWidth, targetHeight, initial, csharp, csharpHitbox, finalState, out changedHitbox);
	}",
			["IsClearSpotTest"] = @"public static bool IsClearSpotTest(Vector2 position, float testMagnitude, int Width, int Height, bool fallThrough = false, bool fall2 = false, int gravDir = 1, bool checkCardinals = true, bool checkSlopes = false)
	{
		var initial = global::Terraria.PortDiag.CollisionSearchBridge.Capture();
		bool csharp = IsClearSpotTestCSharp(position, testMagnitude, Width, Height, fallThrough, fall2, gravDir, checkCardinals, checkSlopes);
		var finalState = global::Terraria.PortDiag.CollisionSearchBridge.Capture();
		return global::Terraria.PortDiag.CollisionSearchBridge.CompareClear(position, testMagnitude, Width, Height, fallThrough, fall2, gravDir, checkCardinals, checkSlopes, initial, csharp, finalState);
	}",
			["FindCollisionTile"] = @"public static List<Point> FindCollisionTile(int Direction, Vector2 position, float testMagnitude, int Width, int Height, bool fallThrough = false, bool fall2 = false, int gravDir = 1, bool checkCardinals = true, bool checkSlopes = false)
	{
		var initial = global::Terraria.PortDiag.CollisionSearchBridge.Capture();
		List<Point> csharp = FindCollisionTileCSharp(Direction, position, testMagnitude, Width, Height, fallThrough, fall2, gravDir, checkCardinals, checkSlopes);
		var finalState = global::Terraria.PortDiag.CollisionSearchBridge.Capture();
		return global::Terraria.PortDiag.CollisionSearchBridge.CompareTiles(Direction, position, testMagnitude, Width, Height, fallThrough, fall2, gravDir, checkCardinals, checkSlopes, initial, csharp, finalState);
	}",
			["FindCollisionDirection"] = @"public static bool FindCollisionDirection(out int Direction, Vector2 position, int Width, int Height, bool fallThrough = false, bool fall2 = false, int gravDir = 1)
	{
		var initial = global::Terraria.PortDiag.CollisionSearchBridge.Capture();
		bool csharp = FindCollisionDirectionCSharp(out int csharpDirection, position, Width, Height, fallThrough, fall2, gravDir);
		var finalState = global::Terraria.PortDiag.CollisionSearchBridge.Capture();
		return global::Terraria.PortDiag.CollisionSearchBridge.CompareDirection(position, Width, Height, fallThrough, fall2, gravDir, initial, csharp, csharpDirection, finalState, out Direction);
	}",
		};
		var targets = specs.ToDictionary(s => s.Item1, s => s);
		var rebuilt = new List<MemberDeclarationSyntax>();
		foreach (var member in cls.Members)
		{
			if (!(member is MethodDeclarationSyntax method) || !targets.TryGetValue(method.Identifier.ValueText, out var spec)
				|| method.ParameterList.Parameters.Count != spec.Item2)
			{ rebuilt.Add(member); continue; }
			var renamed = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, spec.Item3, method.Identifier.TrailingTrivia)));
			var calls = renamed.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i => i.Expression is IdentifierNameSyntax n
				&& (n.Identifier.ValueText == "TileCollision" || n.Identifier.ValueText == "SlopeCollision" || n.Identifier.ValueText == "TileCollisionInStepsOf16")).ToList();
			renamed = renamed.ReplaceNodes(calls, (old, replacement) =>
			{
				var name = ((IdentifierNameSyntax)replacement.Expression).Identifier.ValueText + "CSharp";
				return replacement.WithExpression(SyntaxFactory.IdentifierName(name).WithTriviaFrom(replacement.Expression));
			});
			rebuilt.Add(SyntaxFactory.ParseMemberDeclaration(wrappers[spec.Item1]).WithTriviaFrom(method));
			rebuilt.Add(renamed);
		}
		var output = root.ReplaceNode(cls, cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("collision-search " + (apply ? "applied" : "would apply") + ": 6 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteAnyAdvancedCollision(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Collision.cs"));
		if(tree==null){Console.Error.WriteLine("any-advanced-collision: Collision.cs missing");return 4;}
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Collision");
		var specs=new[]{("AnyCollisionWithSpecificTiles",6,"AnyCollisionWithSpecificTilesCSharp"),("AnyCollision",5,"AnyCollisionCSharp"),("AdvancedTileCollision",8,"AdvancedTileCollisionCSharp")};
		var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();int refs=specs.Count(s=>methods.Any(m=>m.Identifier.ValueText==s.Item3&&m.ParameterList.Parameters.Count==s.Item2));
		bool marker=texts[tree.FilePath].Contains("AnyAdvancedCollisionBridge.CompareAny(")&&texts[tree.FilePath].Contains("AnyAdvancedCollisionBridge.FinishAdvanced(");
		if((refs!=0&&refs!=specs.Length)||marker!=(refs==specs.Length)){Console.Error.WriteLine("any-advanced-collision: bridge/reference set is partial; refusing divergent transformation");return 4;}
		if(marker){Console.WriteLine("any-advanced-collision "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		foreach(var s in specs){var found=methods.Where(m=>m.Identifier.ValueText==s.Item1&&m.ParameterList.Parameters.Count==s.Item2).ToList();if(found.Count!=1||found[0].Body==null){Console.Error.WriteLine("any-advanced-collision: reviewed method "+s.Item1+" missing or ambiguous");return 4;}}
		var wrappers=new Dictionary<string,string>{
			["AnyCollisionWithSpecificTiles"]=@"public static Vector2 AnyCollisionWithSpecificTiles(Vector2 Position, Vector2 Velocity, int Width, int Height, bool[] tilesWeCanCollideWithByType, bool evenActuated = false)
	{
		Vector2 csharp = AnyCollisionWithSpecificTilesCSharp(Position, Velocity, Width, Height, tilesWeCanCollideWithByType, evenActuated);
		return global::Terraria.PortDiag.AnyAdvancedCollisionBridge.CompareSpecific(Position, Velocity, Width, Height, tilesWeCanCollideWithByType, evenActuated, csharp);
	}",
			["AnyCollision"]=@"public static Vector2 AnyCollision(Vector2 Position, Vector2 Velocity, int Width, int Height, bool evenActuated = false)
	{
		Vector2 csharp = AnyCollisionCSharp(Position, Velocity, Width, Height, evenActuated);
		return global::Terraria.PortDiag.AnyAdvancedCollisionBridge.CompareAny(Position, Velocity, Width, Height, evenActuated, csharp);
	}",
			["AdvancedTileCollision"]=@"public static Vector2 AdvancedTileCollision(bool[] forcedIgnoredTiles, Vector2 Position, Vector2 Velocity, int Width, int Height, bool fallThrough = false, bool fall2 = false, int gravDir = 1)
	{
		var probe = global::Terraria.PortDiag.AnyAdvancedCollisionBridge.ProbeAdvanced(forcedIgnoredTiles, Position, Velocity, Width, Height, fallThrough, fall2, gravDir);
		Vector2 csharp = AdvancedTileCollisionCSharp(forcedIgnoredTiles, Position, Velocity, Width, Height, fallThrough, fall2, gravDir);
		return global::Terraria.PortDiag.AnyAdvancedCollisionBridge.FinishAdvanced(probe, Position, Velocity, Width, Height, fallThrough, fall2, gravDir, csharp, up, down);
	}"};
		var map=specs.ToDictionary(s=>s.Item1,s=>s);var rebuilt=new List<MemberDeclarationSyntax>();
		foreach(var member in cls.Members){if(!(member is MethodDeclarationSyntax method)||!map.TryGetValue(method.Identifier.ValueText,out var spec)||method.ParameterList.Parameters.Count!=spec.Item2){rebuilt.Add(member);continue;}
			rebuilt.Add(SyntaxFactory.ParseMemberDeclaration(wrappers[spec.Item1]).WithTriviaFrom(method));
			rebuilt.Add(MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia,spec.Item3,method.Identifier.TrailingTrivia))));}
		var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);
		Console.WriteLine("any-advanced-collision "+(apply?"applied":"would apply")+": 3 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteCollisionPureFinal(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Collision.cs"));
		if(tree==null){Console.Error.WriteLine("collision-pure-final: Collision.cs missing");return 4;}
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Collision");
		var specs=new[]{("CheckLinevLine",4,"CheckLinevLineCSharp"),("CheckAABBvLineCollision",4,"CheckAABBvLineCollisionCSharp"),("HurtTiles",4,"HurtTilesCSharp"),("CanTileHurt",4,"CanTileHurtCSharp"),("InTileBounds",6,"InTileBoundsCSharp"),("GetTileRotation",1,"GetTileRotationCSharp"),("GetEntityEdgeTiles",6,"GetEntityEdgeTilesCSharp"),("GetTilesIn",2,"GetTilesInCSharp"),("ExpandVertically",6,"ExpandVerticallyCSharp"),("LaserScan",5,"LaserScanCSharp")};
		var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();int refs=specs.Count(s=>methods.Any(m=>m.Identifier.ValueText==s.Item3&&m.ParameterList.Parameters.Count==s.Item2));bool marker=texts[tree.FilePath].Contains("CollisionRemainderBridge.CompareLine(")&&texts[tree.FilePath].Contains("CollisionRemainderBridge.CompareLaser(");
		if((refs!=0&&refs!=specs.Length)||marker!=(refs==specs.Length)){Console.Error.WriteLine("collision-pure-final: partial bridge/reference set");return 4;}if(marker){Console.WriteLine("collision-pure-final "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		foreach(var s in specs){if(methods.Count(m=>m.Identifier.ValueText==s.Item1&&m.ParameterList.Parameters.Count==s.Item2)!=1){Console.Error.WriteLine("collision-pure-final: missing "+s.Item1);return 4;}}
		var wrappers=new Dictionary<string,string>{
		["CheckLinevLine"]=@"public static Vector2[] CheckLinevLine(Vector2 a1, Vector2 a2, Vector2 b1, Vector2 b2) { Vector2[] csharp=CheckLinevLineCSharp(a1,a2,b1,b2); return global::Terraria.PortDiag.CollisionRemainderBridge.CompareLine(a1,a2,b1,b2,csharp); }",
		["CheckAABBvLineCollision"]=@"public static bool CheckAABBvLineCollision(Vector2 aabbPosition, Vector2 aabbDimensions, Vector2 lineStart, Vector2 lineEnd) { bool csharp=CheckAABBvLineCollisionCSharp(aabbPosition,aabbDimensions,lineStart,lineEnd); return global::Terraria.PortDiag.CollisionRemainderBridge.CompareAabbLine(aabbPosition,aabbDimensions,lineStart,lineEnd,csharp,""CheckAABBvLineCollision""); }",
		["HurtTiles"]=@"public static HurtTile HurtTiles(Vector2 Position, int Width, int Height, Player player) { HurtTile csharp=HurtTilesCSharp(Position,Width,Height,player); return global::Terraria.PortDiag.CollisionRemainderBridge.CompareHurt(Position,Width,Height,player,csharp); }",
		["CanTileHurt"]=@"public static bool CanTileHurt(ushort type, int i, int j, Player player) { bool csharp=CanTileHurtCSharp(type,i,j,player); return global::Terraria.PortDiag.CollisionRemainderBridge.CompareCanHurt(type,i,j,player,csharp); }",
		["InTileBounds"]=@"public static bool InTileBounds(int x,int y,int lx,int ly,int hx,int hy) { bool csharp=InTileBoundsCSharp(x,y,lx,ly,hx,hy); return global::Terraria.PortDiag.CollisionRemainderBridge.CompareBounds(x,y,lx,ly,hx,hy,csharp); }",
		["GetTileRotation"]=@"public static float GetTileRotation(Vector2 position) { float csharp=GetTileRotationCSharp(position); return global::Terraria.PortDiag.CollisionRemainderBridge.CompareRotation(position,csharp); }",
		["GetEntityEdgeTiles"]=@"public static void GetEntityEdgeTiles(List<Point> p, Entity entity, bool left=true, bool right=true, bool up=true, bool down=true) { int initial=p.Count; GetEntityEdgeTilesCSharp(p,entity,left,right,up,down); global::Terraria.PortDiag.CollisionRemainderBridge.CompareEdges(p,initial,entity.position,entity.width,entity.height,left,right,up,down); }",
		["GetTilesIn"]=@"public static List<Point> GetTilesIn(Vector2 TopLeft, Vector2 BottomRight) { List<Point> csharp=GetTilesInCSharp(TopLeft,BottomRight); return global::Terraria.PortDiag.CollisionRemainderBridge.CompareTilesIn(TopLeft,BottomRight,csharp); }",
		["ExpandVertically"]=@"public static void ExpandVertically(int startX,int startY,out int topY,out int bottomY,int maxExpandUp=100,int maxExpandDown=100) { ExpandVerticallyCSharp(startX,startY,out int ct,out int cb,maxExpandUp,maxExpandDown); global::Terraria.PortDiag.CollisionRemainderBridge.CompareExpand(startX,startY,maxExpandUp,maxExpandDown,ct,cb,out topY,out bottomY); }",
		["LaserScan"]=@"public static void LaserScan(Vector2 samplingPoint,Vector2 directionUnit,float samplingWidth,float maxDistance,float[] samples) { float[] csharp=(float[])samples.Clone(); LaserScanCSharp(samplingPoint,directionUnit,samplingWidth,maxDistance,csharp); global::Terraria.PortDiag.CollisionRemainderBridge.CompareLaser(samplingPoint,directionUnit,samplingWidth,maxDistance,samples,csharp); }"};
		var map=specs.ToDictionary(s=>s.Item1,s=>s);var rebuilt=new List<MemberDeclarationSyntax>();foreach(var member in cls.Members){if(!(member is MethodDeclarationSyntax method)||!map.TryGetValue(method.Identifier.ValueText,out var spec)||method.ParameterList.Parameters.Count!=spec.Item2){rebuilt.Add(member);continue;}rebuilt.Add(SyntaxFactory.ParseMemberDeclaration(wrappers[spec.Item1]).WithTriviaFrom(method));var renamed=MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia,spec.Item3,method.Identifier.TrailingTrivia)));var calls=renamed.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression is IdentifierNameSyntax n&&((spec.Item1=="HurtTiles"&&n.Identifier.ValueText=="CanTileHurt")||(spec.Item1=="LaserScan"&&n.Identifier.ValueText=="HitLine"))).ToList();renamed=renamed.ReplaceNodes(calls,(o,r)=>r.WithExpression(SyntaxFactory.IdentifierName(((IdentifierNameSyntax)r.Expression).Identifier.ValueText+"CSharp").WithTriviaFrom(r.Expression)));rebuilt.Add(renamed);}
		var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("collision-pure-final "+(apply?"applied":"would apply")+": 10 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteCollisionEntityFinal(List<SyntaxTree> trees, Dictionary<string,string> texts,bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Collision.cs"));if(tree==null)return 4;var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Collision");var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		bool marker=texts[tree.FilePath].Contains("CollisionEntityBridge.CompareDown(");int refs=(methods.Any(m=>m.Identifier.ValueText=="StepDownCSharp")?1:0)+(methods.Any(m=>m.Identifier.ValueText=="StepUpCSharp")?1:0);if((refs!=0&&refs!=2)||marker!=(refs==2)){Console.Error.WriteLine("collision-entity-final: partial transformation");return 4;}if(marker){Console.WriteLine("collision-entity-final "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		var down=methods.Single(m=>m.Identifier.ValueText=="StepDown"&&m.ParameterList.Parameters.Count==8);var up=methods.Single(m=>m.Identifier.ValueText=="StepUp"&&m.ParameterList.Parameters.Count==9);
		const string dw=@"public static void StepDown(ref Vector2 position,ref Vector2 velocity,int width,int height,ref float stepSpeed,ref float gfxOffY,int gravDir=1,bool waterWalk=false) { Vector2 p0=position,v0=velocity;float s0=stepSpeed,g0=gfxOffY;Vector2 cp=p0,cv=v0;float cs=s0,cg=g0;StepDownCSharp(ref cp,ref cv,width,height,ref cs,ref cg,gravDir,waterWalk);global::Terraria.PortDiag.CollisionEntityBridge.CompareDown(p0,v0,width,height,s0,g0,gravDir,waterWalk,cp,cv,cs,cg,out position,out velocity,out stepSpeed,out gfxOffY); }";
		const string uw=@"public static void StepUp(ref Vector2 position,ref Vector2 velocity,int width,int height,ref float stepSpeed,ref float gfxOffY,int gravDir=1,bool holdsMatching=false,int specialChecksMode=0) { Vector2 p0=position,v0=velocity;float s0=stepSpeed,g0=gfxOffY;Vector2 cp=p0,cv=v0;float cs=s0,cg=g0;StepUpCSharp(ref cp,ref cv,width,height,ref cs,ref cg,gravDir,holdsMatching,specialChecksMode);global::Terraria.PortDiag.CollisionEntityBridge.CompareUp(p0,v0,width,height,s0,g0,gravDir,holdsMatching,specialChecksMode,cp,cv,cs,cg,out position,out velocity,out stepSpeed,out gfxOffY); }";
		var rebuilt=new List<MemberDeclarationSyntax>();foreach(var member in cls.Members){if(member==down){rebuilt.Add(SyntaxFactory.ParseMemberDeclaration(dw).WithTriviaFrom(down));rebuilt.Add(MakePrivate(down.WithIdentifier(SyntaxFactory.Identifier("StepDownCSharp"))));}else if(member==up){rebuilt.Add(SyntaxFactory.ParseMemberDeclaration(uw).WithTriviaFrom(up));rebuilt.Add(MakePrivate(up.WithIdentifier(SyntaxFactory.Identifier("StepUpCSharp"))));}else rebuilt.Add(member);}var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("collision-entity-final "+(apply?"applied":"would apply")+": 2 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteCollisionEffectsFinal(List<SyntaxTree> trees,Dictionary<string,string> texts,bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Collision.cs"));if(tree==null)return 4;var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Collision");var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();var specs=new[]{("HitTilesInACircle","HitTilesInACircleCSharp"),("HitTiles","HitTilesCSharp"),("StickyTiles","StickyTilesCSharp")};int refs=specs.Count(s=>methods.Any(m=>m.Identifier.ValueText==s.Item2));bool marker=texts[tree.FilePath].Contains("CollisionEffectsBridge.FinishHit(")&&texts[tree.FilePath].Contains("CollisionEffectsBridge.FinishSticky(");if((refs!=0&&refs!=3)||marker!=(refs==3)){Console.Error.WriteLine("collision-effects-final: partial transformation");return 4;}if(marker){Console.WriteLine("collision-effects-final "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		var wrappers=new Dictionary<string,string>{{"HitTilesInACircle",@"public static void HitTilesInACircle(Vector2 Position,Vector2 Velocity,int Width,int Height){global::Terraria.PortDiag.CollisionEffectsBridge.Begin();HitTilesInACircleCSharp(Position,Velocity,Width,Height);global::Terraria.PortDiag.CollisionEffectsBridge.FinishHit(Position,Velocity,Width,Height,true);}"},{"HitTiles",@"public static void HitTiles(Vector2 Position,Vector2 Velocity,int Width,int Height){global::Terraria.PortDiag.CollisionEffectsBridge.Begin();HitTilesCSharp(Position,Velocity,Width,Height);global::Terraria.PortDiag.CollisionEffectsBridge.FinishHit(Position,Velocity,Width,Height,false);}"},{"StickyTiles",@"public static Vector2 StickyTiles(Vector2 Position,Vector2 Velocity,int Width,int Height){global::Terraria.PortDiag.CollisionEffectsBridge.Begin();Vector2 csharp=StickyTilesCSharp(Position,Velocity,Width,Height);return global::Terraria.PortDiag.CollisionEffectsBridge.FinishSticky(Position,Velocity,Width,Height,csharp);}"}};
		var map=specs.ToDictionary(s=>s.Item1,s=>s.Item2);var rebuilt=new List<MemberDeclarationSyntax>();foreach(var member in cls.Members){if(!(member is MethodDeclarationSyntax method)||!map.TryGetValue(method.Identifier.ValueText,out var renamedName)){rebuilt.Add(member);continue;}rebuilt.Add(SyntaxFactory.ParseMemberDeclaration(wrappers[method.Identifier.ValueText]).WithTriviaFrom(method));var renamed=MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(renamedName)));var inv=renamed.DescendantNodes().OfType<InvocationExpressionSyntax>().ToList();renamed=renamed.ReplaceNodes(inv,(o,r)=>{string text=r.Expression.ToString();if(text=="WorldGen.KillTile")return r.WithExpression(SyntaxFactory.ParseExpression("global::Terraria.PortDiag.CollisionEffectsBridge.ReferenceKillTile"));if(text=="Main.rand.Next")return r.WithExpression(SyntaxFactory.ParseExpression("global::Terraria.PortDiag.CollisionEffectsBridge.ReferenceRandom30"));if(text=="Dust.NewDust")return r.WithExpression(SyntaxFactory.ParseExpression("global::Terraria.PortDiag.CollisionEffectsBridge.ReferenceDust"));return r;});rebuilt.Add(renamed);}var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("collision-effects-final "+(apply?"applied":"would apply")+": 3 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteCollisionConveyorFinal(List<SyntaxTree> trees,Dictionary<string,string> texts,bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Collision.cs"));if(tree==null)return 4;var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Collision");var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();var specs=new[]{("ApplyConveyorBeltMovementToVelocity",2,"ApplyConveyorBeltMovementToVelocityCSharp"),("StepConveyorBelt",3,"StepConveyorBeltCSharp"),("TryFindingConveyorBeltRising",2,"TryFindingConveyorBeltRisingCSharp")};int refs=specs.Count(s=>methods.Any(m=>m.Identifier.ValueText==s.Item3));bool marker=texts[tree.FilePath].Contains("CollisionEntityBridge.CompareApplyConveyor(")&&texts[tree.FilePath].Contains("CollisionEntityBridge.CompareTryRising(");if((refs!=0&&refs!=3)||marker!=(refs==3)){Console.Error.WriteLine("collision-conveyor-final: partial transformation");return 4;}if(marker){Console.WriteLine("collision-conveyor-final "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		var wrappers=new Dictionary<string,string>{{"ApplyConveyorBeltMovementToVelocity",@"public static bool ApplyConveyorBeltMovementToVelocity(WorldItem item,ref Vector2 velocity){Vector2 p0=item.position,v0=velocity;bool csharp=ApplyConveyorBeltMovementToVelocityCSharp(item,ref velocity);return global::Terraria.PortDiag.CollisionEntityBridge.CompareApplyConveyor(item,p0,v0,item.position,velocity,csharp,ref velocity);}"},{"StepConveyorBelt",@"public static void StepConveyorBelt(Entity entity,float gravDir,bool artificialRising=false){Vector2 p0=entity.position;StepConveyorBeltCSharp(entity,gravDir,artificialRising);global::Terraria.PortDiag.CollisionEntityBridge.CompareStepConveyor(entity,p0,gravDir,artificialRising,entity.position);}"},{"TryFindingConveyorBeltRising",@"public static bool TryFindingConveyorBeltRising(Entity entity,float gravDir){bool csharp=TryFindingConveyorBeltRisingCSharp(entity,gravDir);return global::Terraria.PortDiag.CollisionEntityBridge.CompareTryRising(entity,gravDir,csharp);}"}};
		var map=specs.ToDictionary(s=>s.Item1,s=>s);var rebuilt=new List<MemberDeclarationSyntax>();foreach(var member in cls.Members){if(!(member is MethodDeclarationSyntax method)||!map.TryGetValue(method.Identifier.ValueText,out var spec)){rebuilt.Add(member);continue;}rebuilt.Add(SyntaxFactory.ParseMemberDeclaration(wrappers[spec.Item1]).WithTriviaFrom(method));var renamed=MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(spec.Item3)));var calls=renamed.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression is IdentifierNameSyntax n&&(n.Identifier.ValueText=="BuildTileContacts"||n.Identifier.ValueText=="GetEntityEdgeTiles"||n.Identifier.ValueText=="TileCollision")).ToList();renamed=renamed.ReplaceNodes(calls,(o,r)=>r.WithExpression(SyntaxFactory.IdentifierName(((IdentifierNameSyntax)r.Expression).Identifier.ValueText+"CSharp").WithTriviaFrom(r.Expression)));rebuilt.Add(renamed);}var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("collision-conveyor-final "+(apply?"applied":"would apply")+": 3 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteCollisionSwitchFinal(List<SyntaxTree> trees,Dictionary<string,string> texts,bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Collision.cs"));if(tree==null)return 4;var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Collision");var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();bool marker=texts[tree.FilePath].Contains("CollisionEffectsBridge.FinishSwitch(");bool reference=methods.Any(m=>m.Identifier.ValueText=="SwitchTilesCSharp");if(marker!=reference){Console.Error.WriteLine("collision-switch-final: partial transformation");return 4;}if(marker){Console.WriteLine("collision-switch-final "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}var method=methods.Single(m=>m.Identifier.ValueText=="SwitchTiles"&&m.ParameterList.Parameters.Count==6);const string wrapper=@"public static bool SwitchTiles(Entity entity,Vector2 Position,int Width,int Height,Vector2 oldPosition,int objType){global::Terraria.PortDiag.CollisionEffectsBridge.Begin();bool csharp=SwitchTilesCSharp(entity,Position,Width,Height,oldPosition,objType);return global::Terraria.PortDiag.CollisionEffectsBridge.FinishSwitch(Position,Width,Height,oldPosition,objType,csharp);}";var renamed=MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier("SwitchTilesCSharp")));var inv=renamed.DescendantNodes().OfType<InvocationExpressionSyntax>().ToList();renamed=renamed.ReplaceNodes(inv,(o,r)=>{string text=r.Expression.ToString();if(text=="Wiring.HitSwitch")return r.WithExpression(SyntaxFactory.ParseExpression("global::Terraria.PortDiag.CollisionEffectsBridge.ReferenceHitSwitch"));if(text=="NetMessage.SendData")return r.WithExpression(SyntaxFactory.ParseExpression("global::Terraria.PortDiag.CollisionEffectsBridge.ReferenceSendData"));if(text=="WorldGen.KillTile")return r.WithExpression(SyntaxFactory.ParseExpression("global::Terraria.PortDiag.CollisionEffectsBridge.ReferenceKillTile"));return r;});var rebuilt=new List<MemberDeclarationSyntax>();foreach(var m in cls.Members){if(m==method){rebuilt.Add(SyntaxFactory.ParseMemberDeclaration(wrapper).WithTriviaFrom(method));rebuilt.Add(renamed);}else rebuilt.Add(m);}var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("collision-switch-final "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	// Lists the ManualEdits decisions still pending in a Projectile.cs text, and whether the atomic stamp is present.
	// The lifecycle check compares this report: the server tree has no pending decision and a stamp; the pristine
	// stock reference keeps exactly the one known pending decision and no stamp. Pristine is never a rewrite target.
	private static void ReportLifecyclePending(string original)
	{
		foreach (var me in ManualEdits)
		{
			if (original.Contains(me.Item2, StringComparison.Ordinal)) Console.WriteLine("  pending manual edit: " + me.Item1 + ": " + me.Item2);
		}
		Console.WriteLine("  atomic stamp: " + (original.StartsWith("// PortDiag projectile-lifecycle ABI23 atomic rewrite\n", StringComparison.Ordinal) ? "present" : "missing"));
	}

	private static int RewriteProjectileLifecycle(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var sourceTree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Projectile.cs"));
		if (sourceTree == null)
		{
			Console.Error.WriteLine("projectile-lifecycle: expected exactly one Terraria/Projectile.cs");
			return 4;
		}

		var stages = new (string Name, Func<List<SyntaxTree>, Dictionary<string, string>, bool, int> Rewrite)[]
		{
			("projectile-lifecycle-foundation", RewriteProjectileLifecycleFoundation),
			("projectile-kill-foundation", RewriteProjectileKillFoundation),
			("projectile-bomb-prepare", RewriteProjectileBombPrepare),
			("projectile-kill-damage-tape", RewriteProjectileKillDamageTape),
			("projectile-kill-player-buff-tape", RewriteProjectileKillPlayerBuffTape),
			("projectile-kill-achievement-tape", RewriteProjectileKillAchievementTape),
			("projectile-kill-wiring-tape", RewriteProjectileKillWiringTape),
			("projectile-kill-child-tape", RewriteProjectileKillChildTape),
			("projectile-kill-random-spawn-tape", RewriteProjectileKillRandomSpawnTape),
			("projectile-kill-random-cloud-tape", RewriteProjectileKillRandomCloudTape),
			("projectile-kill-nebula-tape", RewriteProjectileKillNebulaTape),
			("projectile-kill-rainbow-slime-tape", RewriteProjectileKillRainbowSlimeTape),
			("projectile-kill-ai147-tape", RewriteProjectileKillAi147Tape),
			("projectile-kill-type510-tape", RewriteProjectileKillType510Tape),
			("projectile-kill-world-randomization-tape", RewriteProjectileKillWorldRandomizationTape),
			("projectile-kill-type385-tape", RewriteProjectileKillType385Tape),
			("projectile-kill-projectile-net-update-tape", RewriteProjectileKillProjectileNetUpdateTape),
			("projectile-kill-legacy-child-group-tape", RewriteProjectileKillLegacyChildGroupTape),
			("projectile-kill-type229-child-group-tape", RewriteProjectileKillType229ChildGroupTape),
			("projectile-kill-type117-child-group-tape", RewriteProjectileKillType117ChildGroupTape),
			("projectile-kill-type99-network-tape", RewriteProjectileKillType99NetworkTape),
			("projectile-kill-type99-item-tape", RewriteProjectileKillType99ItemTape),
			("projectile-kill-type99-world-tape", RewriteProjectileKillType99WorldTape),
			("projectile-kill-type1053-lava-tape", RewriteProjectileKillType1053LavaTape),
			("projectile-kill-geode-tape", RewriteProjectileKillGeodeTape),
			("projectile-kill-complex-legacy-tape", RewriteProjectileKillComplexLegacyTape),
			("projectile-kill-final-legacy-tape", RewriteProjectileKillFinalLegacyTape),
			("projectile-kill-k01-tape", RewriteProjectileKillK01Tape),
			("projectile-kill-k02-k03-tape", RewriteProjectileKillK02K03Tape),
			("projectile-kill-generic-state-tape", RewriteProjectileKillGenericStateTape),
			("projectile-kill-tile-helper-tape", RewriteProjectileKillTileHelperTape),
			("projectile-kill-helper-item-tape", RewriteProjectileKillHelperItemTape),
		};

		string sourcePath = sourceTree.FilePath;
		string original = texts[sourcePath];
		var finalManifest = new Dictionary<string, int>
		{
			["ProjectileBridge.SetDefaults("] = 1,
			["ProjectileBridge.TransformType("] = 1,
			["ProjectileBridge.TryLookup("] = 1,
			["ProjectileBridge.ClearAll("] = 1,
			["ProjectileBridge.FindOldestProjectile("] = 1,
			["ProjectileBridge.NewProjectileSetup("] = 1,
			["ProjectileBridge.NewProjectile("] = 1,
			["ProjectileBridge.FinalizeProjectile("] = 1,
			["ProjectileBridge.Kill("] = 1,
			["ProjectileBridge.ReferenceAchievement("] = 1,
			["ProjectileBridge.ReferenceAi147Explosion("] = 1,
			["ProjectileBridge.ReferenceAreaBuff("] = 1,
			["ProjectileBridge.ReferenceBobberReward("] = 1,
			["ProjectileBridge.ReferenceComplexLegacySpawn("] = 3,
			["ProjectileBridge.ReferenceCrackedBrick("] = 1,
			["ProjectileBridge.ReferenceCrackedKillTile("] = 1,
			["ProjectileBridge.ReferenceCrackedPresentation("] = 1,
			["ProjectileBridge.ReferenceCrackedProbe("] = 1,
			["ProjectileBridge.ReferenceDamage("] = 61,
			["ProjectileBridge.ReferenceFallingDrop("] = 2,
			["ProjectileBridge.ReferenceFallingNetwork("] = 1,
			["ProjectileBridge.ReferenceFallingPlace("] = 1,
			["ProjectileBridge.ReferenceFallingProbeObserved("] = 1,
			["ProjectileBridge.ReferenceFallingSlope("] = 1,
			["ProjectileBridge.ReferenceFallingTile("] = 1,
			["ProjectileBridge.ReferenceGeodeDrop("] = 1,
			["ProjectileBridge.ReferenceHelperItemReturn("] = 11,
			["ProjectileBridge.ReferenceK23Service("] = 18,
			["ProjectileBridge.ReferenceKillChildren("] = 2,
			["ProjectileBridge.ReferenceKillKeyedChildren("] = 1,
			["ProjectileBridge.ReferenceLegacyChildGroup("] = 5,
			["ProjectileBridge.ReferenceLegacyMagic91Spawn("] = 2,
			["ProjectileBridge.ReferenceLightningDeath("] = 2,
			["ProjectileBridge.ReferencePlayerBuff("] = 3,
			["ProjectileBridge.ReferenceProjectileNetUpdate("] = 2,
			["ProjectileBridge.ReferenceRainbowSlimeDeath("] = 1,
			["ProjectileBridge.ReferenceRandomCloudSpawns("] = 1,
			["ProjectileBridge.ReferenceRandomFrostburnSpawn("] = 1,
			["ProjectileBridge.ReferenceRandomNebulaSpawns("] = 1,
			["ProjectileBridge.ReferenceResetStaticImmunity("] = 2,
			["ProjectileBridge.ReferenceReturnedItem("] = 1,
			["ProjectileBridge.ReferenceSelfHurt("] = 1,
			["ProjectileBridge.ReferenceSeraphDeath("] = 1,
			["ProjectileBridge.ReferenceSpawnWebs("] = 1,
			["ProjectileBridge.ReferenceType1053PlaceLava("] = 1,
			["ProjectileBridge.ReferenceType1078RandomItem("] = 1,
			["ProjectileBridge.ReferenceType385Spawn("] = 1,
			["ProjectileBridge.ReferenceType510Burst("] = 1,
			["ProjectileBridge.ReferenceType655Spawns("] = 1,
			["ProjectileBridge.ReferenceType723ItemDrop("] = 1,
			["ProjectileBridge.ReferenceType99ItemDrop("] = 2,
			["ProjectileBridge.ReferenceWiring("] = 1,
			["ProjectileBridge.ReferenceWorldConvert("] = 3,
			["ProjectileBridge.ReferenceWorldRandomization("] = 1,
			["ProjectileBridge.ReferenceWorldSpread("] = 7,
		};
		int Count(string text, string marker) => text.Split(new[] { marker }, StringSplitOptions.None).Length - 1;
		bool ManifestMatches(string text) => finalManifest.All(entry => Count(text, entry.Key) == entry.Value);
		const string atomicStamp = "// PortDiag projectile-lifecycle ABI23 atomic rewrite\n";
		bool hasNativeMarkers = finalManifest.Keys.Any(marker => Count(original, marker) != 0);
		if (hasNativeMarkers)
		{
			if (!ManifestMatches(original))
			{
				var differences = finalManifest.Where(entry => Count(original, entry.Key) != entry.Value)
					.Select(entry => entry.Key + "=" + Count(original, entry.Key) + "/" + entry.Value);
				Console.Error.WriteLine("projectile-lifecycle: partial/divergent final manifest: " + string.Join(", ", differences));
				return 4;
			}
			if (original.StartsWith(atomicStamp, StringComparison.Ordinal))
			{
				Console.WriteLine("projectile-lifecycle " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)");
				return 0;
			}
			if (apply) File.WriteAllText(sourcePath, atomicStamp + original);
			Console.WriteLine("projectile-lifecycle " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
			ReportLifecyclePending(original);
			return 0;
		}
		string temporaryRoot = Path.Combine(Path.GetTempPath(), "terraria-projectile-lifecycle-" + Guid.NewGuid().ToString("N"));
		string temporaryPath = Path.Combine(temporaryRoot, "Terraria", "Projectile.cs");
		Directory.CreateDirectory(Path.GetDirectoryName(temporaryPath));
		File.WriteAllText(temporaryPath, original);

		try
		{
			string current = original;
			foreach (var stage in stages)
			{
				var scratchTree = CSharpSyntaxTree.ParseText(current, (CSharpParseOptions)sourceTree.Options, temporaryPath);
				var scratchTrees = trees.Where(tree => tree != sourceTree).Concat(new[] { scratchTree }).ToList();
				var scratchTexts = new Dictionary<string, string>(texts);
				scratchTexts.Remove(sourcePath);
				scratchTexts[temporaryPath] = current;

				var stageOutput = new StringWriter();
				var previousOutput = Console.Out;
				int result;
				try
				{
					Console.SetOut(stageOutput);
					result = stage.Rewrite(scratchTrees, scratchTexts, true);
				}
				finally
				{
					Console.SetOut(previousOutput);
				}
				if (result != 0)
				{
					Console.Error.WriteLine("projectile-lifecycle: stage failed: " + stage.Name);
					Console.Error.Write(stageOutput.ToString());
					return result;
				}
				current = File.ReadAllText(temporaryPath);
			}

			if (!ManifestMatches(current))
			{
				Console.Error.WriteLine("projectile-lifecycle: completed stages did not produce the reviewed final manifest");
				return 4;
			}
			if (!current.StartsWith(atomicStamp, StringComparison.Ordinal)) current = atomicStamp + current;
			if (current == original)
			{
				Console.WriteLine("projectile-lifecycle " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)");
				return 0;
			}
			if (apply) File.WriteAllText(sourcePath, current);
			Console.WriteLine("projectile-lifecycle " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
			ReportLifecyclePending(original);
			return 0;
		}
		catch (Exception exception)
		{
			Console.Error.WriteLine("projectile-lifecycle: transaction aborted: " + exception.Message);
			return 4;
		}
		finally
		{
			Directory.Delete(temporaryRoot, true);
		}
	}

	private static int RewriteProjectileUpdate(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));
		var mainTree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Main.cs"));
		if(tree==null||mainTree==null){Console.Error.WriteLine("projectile-update: expected exactly one Terraria/Projectile.cs and Main.cs");return 4;}
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		var current=methods.SingleOrDefault(m=>m.Identifier.ValueText=="Update"&&m.ParameterList.Parameters.Count==1);
		var reference=methods.SingleOrDefault(m=>m.Identifier.ValueText=="UpdateCSharp"&&m.ParameterList.Parameters.Count==1);
		string[] adapterNames={"__PortDiagPreAI","__PortDiagAI","__PortDiagPostMovement","__PortDiagDamage","__PortDiagDamageRest","__PortDiagDamageCut","__PortDiagDamagePveHit","__PortDiagDamageOther","__PortDiagDamageHit","__PortDiagDamagePlayerHit","__PortDiagPostDamage","__PortDiagShimmer","__PortDiagEarthExplosion","__PortDiagMinionDragonRepair","__PortDiagTransformType","__PortDiagUpdateReference","__PortDiagImpactExplosion","__PortDiagSleepyExplosion","__PortDiagFlameBurstPresentation","__PortDiagD3Presentation","__PortDiagPostMovementPresentation","__PortDiagPostDamageSwitchTiles"};
		int adapterCount=adapterNames.Count(name=>methods.Any(m=>m.Identifier.ValueText==name));
		bool wrapped=current!=null&&current.Body!=null&&current.Body.ToFullString().Contains("ProjectileBridge.Update(this",StringComparison.Ordinal);
		bool mainWrapped=texts[mainTree.FilePath].Contains("ProjectileBridge.UpdateAll()",StringComparison.Ordinal);
		// P27-007: Projectile.IsInterruptible(Player) / Interrupt(Player) (called from Player.ItemCheck) forward to the bridge,
		// which asks Rust. The two bodies are replaced; the callers in Player.cs stay untouched.
		var interruptible=methods.SingleOrDefault(m=>m.Identifier.ValueText=="IsInterruptible"&&m.ParameterList.Parameters.Count==1);
		var interrupt=methods.SingleOrDefault(m=>m.Identifier.ValueText=="Interrupt"&&m.ParameterList.Parameters.Count==1);
		if(interruptible==null||interrupt==null||interruptible.Body==null||interrupt.Body==null){Console.Error.WriteLine("projectile-update: IsInterruptible/Interrupt not found; nothing written");return 4;}
		bool interruptWrapped=interruptible.Body.ToFullString().Contains("ProjectileBridge.IsInterruptible(",StringComparison.Ordinal)&&interrupt.Body.ToFullString().Contains("ProjectileBridge.Interrupt(",StringComparison.Ordinal);
		MemberDeclarationSyntax Redirect(MemberDeclarationSyntax member)
		{
			if(interruptWrapped)return member;
			if(member==interruptible)return ((MethodDeclarationSyntax)SyntaxFactory.ParseMemberDeclaration("public bool IsInterruptible(Player player){return global::Terraria.PortDiag.ProjectileBridge.IsInterruptible(this,player);}")).WithTriviaFrom(interruptible);
			if(member==interrupt)return ((MethodDeclarationSyntax)SyntaxFactory.ParseMemberDeclaration("public void Interrupt(Player player){global::Terraria.PortDiag.ProjectileBridge.Interrupt(this,player);}")).WithTriviaFrom(interrupt);
			return member;
		}
		if(adapterCount!=0&&adapterCount<8){Console.Error.WriteLine("projectile-update: partial host-adapter surface; nothing written");return 4;}
		if(wrapped&&reference!=null&&adapterCount==adapterNames.Length&&mainWrapped&&interruptWrapped){Console.WriteLine("projectile-update "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if((wrapped!=(reference!=null))||current==null||current.Body==null){Console.Error.WriteLine("projectile-update: partial or divergent transformation; nothing written");return 4;}
		var adapterSource=new[]{
@"internal void __PortDiagPreAI(){if(!noEnchantmentVisuals)UpdateEnchantmentVisuals();}",
@"internal void __PortDiagAI(){if(active)AI();}",
@"internal void __PortDiagPostMovement(){if(!active)return;ProjLight();if(!npcProj&&friendly&&Main.player[owner].magicQuiver&&extraUpdates<1&&arrow)extraUpdates=1;if(type==2||type==82)Dust.NewDust(new Vector2(position.X,position.Y),width,height,6,0f,0f,100);else if(type==172)Dust.NewDust(new Vector2(position.X,position.Y),width,height,135,0f,0f,100);else if(type==103){int d=Dust.NewDust(new Vector2(position.X,position.Y),width,height,75,0f,0f,100);if(Main.rand.Next(2)==0){Main.dust[d].noGravity=true;Main.dust[d].scale*=2f;}}else if(type==278){int d=Dust.NewDust(new Vector2(position.X,position.Y),width,height,169,0f,0f,100);if(Main.rand.Next(2)==0){Main.dust[d].noGravity=true;Main.dust[d].scale*=1.5f;}}else if(type==4){if(Main.rand.Next(5)==0)Dust.NewDust(new Vector2(position.X,position.Y),width,height,14,0f,0f,150,default(Color),1.1f);}else if(type==5){int d=Main.rand.Next(3);Dust.NewDust(position,width,height,d==0?15:d==1?57:58,velocity.X*0.5f,velocity.Y*0.5f,150,default(Color),1.2f);}}",
@"internal void __PortDiagDamage(){Damage();}",
@"internal void __PortDiagDamageRest(Rectangle projRectangle){if(friendly&&owner==Main.myPlayer&&!npcProj&&!minion&&type!=1054)CutTiles();Damage_TryUsingPowders(projRectangle);if(owner==Main.myPlayer){float projectileSpecificDamageMultiplier=Damage_GetProjectileSpecificDamageMultiplier();Damage_PVE(projRectangle,projectileSpecificDamageMultiplier);Damage_PVP(projRectangle,projectileSpecificDamageMultiplier);}if(Main.netMode!=2)Damage_EVP(projRectangle);}",
@"internal void __PortDiagDamageCut(Rectangle projRectangle,bool cut){if(cut)CutTiles();Damage_TryUsingPowders(projRectangle);}",
@"internal bool __PortDiagDamagePveHit(int i,Rectangle projRectangle,float projectileSpecificDamageMultiplier){int[] array=localNPCImmunity;if(type==626||type==627||type==628){Projectile projectile=FindStardustDragonHeadOfOwner();if(projectile!=null)array=projectile.localNPCImmunity;}bool keepIterating=true;NPC nPC=Main.npc[i];Damage_StartIteratingNPC(nPC);Damage_PVE_Inner(i,nPC,projRectangle,projectileSpecificDamageMultiplier,array,ref keepIterating);Damage_StopIteratingNPC(nPC);return keepIterating;}",
@"internal void __PortDiagDamageOther(Rectangle projRectangle,float projectileSpecificDamageMultiplier,bool pvp,bool evp){if(pvp)Damage_PVP(projRectangle,projectileSpecificDamageMultiplier);if(evp)Damage_EVP(projRectangle);}",
@"internal int __PortDiagDamageHit(int kind,int i,int a,int b,int c,int d,float fa,float fb,ref int io,ref float fo){NPC targetNPC=Main.npc[i];int victimIndex=i;io=0;fo=0f;switch(kind){case 238:{Main.player[owner].TakeDamageFromJellyfish(i);return 0;}case 239:{if (type == 876) { Vector2 vector = position; if (Main.rand.Next(20) == 0) { tileCollide = false; {Vector2 __pv=position;__pv.X += Main.rand.Next(-256, 257);position=__pv;} } if (Main.rand.Next(20) == 0) { tileCollide = false; {Vector2 __pv=position;__pv.Y += Main.rand.Next(-256, 257);position=__pv;} } if (Main.rand.Next(2) == 0) { tileCollide = false; } if (Main.rand.Next(3) != 0) { vector = position; position -= velocity * Main.rand.Next(0, 40); if (tileCollide && Collision.SolidTiles(position, width, height)) { position = vector; position -= velocity * Main.rand.Next(0, 40); if (tileCollide && Collision.SolidTiles(position, width, height)) { position = vector; } } } velocity *= 0.6f; if (Main.rand.Next(7) == 0) { {Vector2 __pv=velocity;__pv.X += (float)Main.rand.Next(30, 31) * 0.01f;velocity=__pv;} } if (Main.rand.Next(7) == 0) { {Vector2 __pv=velocity;__pv.Y += (float)Main.rand.Next(30, 31) * 0.01f;velocity=__pv;} } damage = (int)((double)damage * 0.9); knockBack *= 0.9f; if (Main.rand.Next(20) == 0) { knockBack *= 10f; } if (Main.rand.Next(50) == 0) { damage *= 10; } if (Main.rand.Next(7) == 0) { vector = position; {Vector2 __pv=position;__pv.X += Main.rand.Next(-64, 65);position=__pv;} if (tileCollide && Collision.SolidTiles(position, width, height)) { position = vector; } } if (Main.rand.Next(7) == 0) { vector = position; {Vector2 __pv=position;__pv.Y += Main.rand.Next(-64, 65);position=__pv;} if (tileCollide && Collision.SolidTiles(position, width, height)) { position = vector; } } if (Main.rand.Next(14) == 0) { {Vector2 __pv=velocity;__pv.X *= -1f;velocity=__pv;} } if (Main.rand.Next(14) == 0) { {Vector2 __pv=velocity;__pv.Y *= -1f;velocity=__pv;} } if (Main.rand.Next(10) == 0) { velocity *= (float)Main.rand.Next(1, 201) * 0.0005f; } if (tileCollide) { ai[1] = 0f; } else { ai[1] = 1f; } netUpdate = true; }return 0;}case 240:{if(CanBeReflected()&&(a!=0||targetNPC.CanReflectProjectile(this))){targetNPC.ReflectProjectile(this);return 1;}return 0;}case 241:{NPC nPC=targetNPC;if(nPC.realLife>=0){nPC=Main.npc[nPC.realLife];}int num4=(int)Math.Max((float)damage*fa,(float)nPC.lifeMax*0.1f);nPC.life+=Math.Min(num4,nPC.lifeMax-nPC.life);nPC.netUpdate=true;targetNPC.HealEffect(num4);return 0;}case 242:{bool crit=a!=0;Main.player[owner].TryConsumingTimerCrit(targetNPC.Hitbox,ref crit);return crit?1:0;}case 243:{int num15=a;TagDamageChanges changes=TagDamageChanges.None;Main.player[owner].TagEffectStack.ModifyHit(this,targetNPC,ref changes);int bits=0;if(changes.AddProjectileTagDamage){bits|=1;int highestAddedBaseDamage=changes.HighestAddedBaseDamage;int num16=changes.AddedBaseDamage-highestAddedBaseDamage;float num17=1f;float num18=(float)highestAddedBaseDamage+(float)num16*num17;num15+=(int)((num18+(float)bonusTagDamage)*ProjectileID.Sets.SummonTagDamageMultiplier[type]);num15+=changes.AddedFlatDamage;num15=(int)((float)num15*changes.TotalDamageMultiplier);if(changes.Crit.HasValue){bits|=2;if(changes.Crit.Value){bits|=4;}}}io=bits;return num15;}case 244:{StatusNPC(i);return 0;}case 245:{Main.player[owner].Counterweight(targetNPC.Center,damage,knockBack);return 0;}case 246:{return targetNPC.KeyBrandStrike(owner,a,Center);}case 247:{return (!WorldUtils.Find(Center.ToTileCoordinates(),Searches.Chain(new Searches.Down(12),_cachedConditions_notNull,_cachedConditions_solid),out var _))?1:0;}case 248:{LightDisc_Bounce(Center+velocity.SafeNormalize(Vector2.UnitX)*8f,(-velocity).SafeNormalize(Vector2.UnitX));return 0;}case 249:{AI_113_UpdateDrawLayer();return 0;}case 250:{if(a!=0){int num27=BannerSystem.NPCtoBanner(targetNPC.BannerID());if(num27>=0){Main.player[Main.myPlayer].lastCreatureHit=num27;}}if(b!=0&&Main.player[owner].GetBannerBuffEffect(targetNPC,out var effect)){fo=effect.DamageDealt.Sample(Main.Difficulty);io=1;}return 0;}case 251:{return EverySomeYoyoHits(a,b!=0)?1:0;}case 252:{int dmg=a;TryMakingSnappingStoneStrike(GetProjectileSource_FromThis(),this,owner,targetNPC,ref dmg,b);return dmg;}case 253:{Main.player[owner].parryDamageBuff=false;Main.player[owner].ClearBuff(198);return 0;}case 254:{Main.player[owner].TagEffectStack.TryApplyTagToNPC(tagEffectType,targetNPC);return 0;}case 255:{TryDoingOnHitEffects(targetNPC);return 0;}case 256:{targetNPC.UpdateNPC_BuffSetFlags(lowerBuffTime:false);return 0;}case 257:{bool ownedBySomeone=OwnedBySomeone;NPCKillAttempt attempt=new NPCKillAttempt(targetNPC);NPCDamageTracker.SetSourceForNextHit(targetNPC,PlayerNPCHitSource.FromProjectile(type));int num41=targetNPC.StrikeNPC(a,fa,b,c!=0,fromNet:false,ownedBySomeone?owner:255);if(ownedBySomeone&&attempt.DidNPCDie()){Main.player[owner].OnKillNPC(ref attempt,this);}if(ownedBySomeone&&Main.player[owner].accDreamCatcher){Main.player[owner].addDPS(num41);}Main.player[owner].TagEffectStack.OnHit(this,targetNPC,d);io=targetNPC.active?1:0;return num41;}case 258:{if((!targetNPC.immortal|(a!=0))&&!targetNPC.SpawnedFromStatue&&!NPCID.Sets.CountsAsCritter[targetNPC.type]){Main.player[owner].HorsemansBlade_SpawnPumpkin(i,(int)((float)damage*1f),knockBack);}return 0;}case 259:{Item.RequestNewItem(velocity:new Vector2(fa,fb),source:GetItemSource_OnHit(targetNPC,ItemSourceID.LuckyCoin),center:targetNPC.Center,type:a,stack:1,prefix:0,ownership:NewItemOwnership.ReserveForLocalPlayer);return 0;}case 260:{Player player=Main.player[owner];Vector2 vector7=(Center-targetNPC.Center).SafeNormalize(Vector2.Zero)*0.25f;int dmg2=damage/2;float kB=knockBack;int num43=NewProjectile(GetProjectileSource_FromThis(),Center.X,Center.Y,vector7.X,vector7.Y,player.beeType(),player.beeDamage(dmg2),player.beeKB(kB),owner);Main.projectile[num43].melee=true;return 0;}case 261:{if (type == 545 && ai[0] != -2f && owner == Main.myPlayer && EverySomeYoyoHits(2)) { _ = Main.player[owner]; NPC nPC2 = null; float num44 = 208f; for (int k = 0; k < Main.maxNPCs; k++) { NPC nPC3 = Main.npc[k]; if (victimIndex != k && nPC3.CanBeChasedBy(this) && (nPC3.noTileCollide || Collision.CanHitLine(position, width, height, nPC3.position, nPC3.width, nPC3.height))) { float num45 = Distance(nPC3.Hitbox.ClosestPointInRect(Center)); if (!(num44 <= num45)) { num44 = num45; nPC2 = nPC3; } } } if (nPC2 == null) { num44 = 0f; } float f = MathF.PI * 2f * Main.rand.NextFloat(); if (nPC2 != null) { f = (nPC2.Hitbox.ClosestPointInRect(Center) - Center).ToRotation(); } Vector2 spinningpoint = f.ToRotationVector2() * 1.1f; float num46 = 0.22f + 0.22f * Main.rand.NextFloat(); float num47 = num44 / 200f; if (num46 < num47) { num46 = num47; } if (num46 > 1.5f) { num46 = 1.5f; } float num48 = 2f; int num49 = NewProjectile(GetProjectileSource_FromThis(), Center, spinningpoint.RotatedBy(Main.rand.NextFloatDirection() * (MathF.PI * 2f) * 0.025f), 1125, (int)((float)damage * num48), knockBack, owner, 0f, num46); Main.projectile[num49].localNPCImmunity[victimIndex] = -1; } if (type == 554 && owner == Main.myPlayer && EverySomeYoyoHits(4)) { float num50 = 0.5f; Vector2 spinningpoint2 = Main.npc[victimIndex].Center - Center; for (int l = -2; l <= 2; l += 2) { Vector2 vector8 = spinningpoint2.RotatedBy((float)l * (MathF.PI * 2f) * 0.05f).SafeNormalize(Vector2.UnitX) * (18f + 8f * Main.rand.NextFloat()) * (1f - 0f * (float)Math.Abs(l)); NewProjectile(GetProjectileSource_FromThis(), Center, vector8, 1135, (int)((float)damage * num50), knockBack, owner); } } if (type == 546 && owner == Main.myPlayer && EverySomeYoyoHits(3)) { _ = Main.player[owner]; for (int m = 0; m < 5; m++) { Vector2 spinningpoint3 = Main.rand.NextVector2Circular(8f, 8f); float num51 = 1f; int num52 = NewProjectile(GetProjectileSource_FromThis(), Center, spinningpoint3.RotatedBy(Main.rand.NextFloatDirection() * (MathF.PI * 2f) * 0.025f), 1134, (int)((float)damage * num51), knockBack, owner, (m != 0) ? 1 : 0); Projectile projectile = Main.projectile[num52]; perIDStaticNPCImmunity[projectile.immunityIdentity, victimIndex] = Main.GameUpdateCount + (uint)projectile.idStaticNPCHitCooldown; } } int amount2 = 7; if (type == 555 && owner == Main.myPlayer && EverySomeYoyoHits(amount2)) { _ = Main.player[owner]; NPC nPC4 = null; float num53 = 80f; for (int n = 0; n < Main.maxNPCs; n++) { NPC nPC5 = Main.npc[n]; if (victimIndex != n && nPC5.CanBeChasedBy(this) && (nPC5.noTileCollide || Collision.CanHitLine(position, width, height, nPC5.position, nPC5.width, nPC5.height))) { float num54 = Distance(nPC5.Hitbox.ClosestPointInRect(Center)); if (!(num53 <= num54)) { num53 = num54; nPC4 = nPC5; } } } if (nPC4 == null) { num53 = 0f; } float f2 = MathF.PI * 2f * Main.rand.NextFloat(); if (nPC4 != null) { f2 = (nPC4.Hitbox.ClosestPointInRect(Center) - Center).ToRotation(); } Vector2 spinningpoint4 = f2.ToRotationVector2() * 14f; float num55 = 0.22f + 0.22f * Main.rand.NextFloat(); float num56 = num53 / 200f; if (num55 < num56) { num55 = num56; } if (num55 > 1.5f) { num55 = 1.5f; } float num57 = 2f; int num58 = NewProjectile(GetProjectileSource_FromThis(), Center, spinningpoint4.RotatedBy(Main.rand.NextFloatDirection() * (MathF.PI * 2f) * 0.025f), 1130, (int)((float)damage * num57), knockBack, owner, 0f, num55); Main.projectile[num58].localNPCImmunity[victimIndex] = -1; Main.projectile[num58].netUpdate = true; }return 0;}case 262:{int num41=a;int num40=b;bool flag9=c!=0;bool flag10=true;if (flag10) { if (type == 304 && !Main.player[owner].moonLeech) { vampireHeal(num41, new Vector2(targetNPC.Center.X, targetNPC.Center.Y), targetNPC); } if (targetNPC.canGhostHeal | flag9) { if (Main.player[owner].ghostHeal && !Main.player[owner].moonLeech) { ghostHeal(num41, new Vector2(targetNPC.Center.X, targetNPC.Center.Y), targetNPC); } if (Main.player[owner].ghostHurt) { ghostHurt(num41, new Vector2(targetNPC.Center.X, targetNPC.Center.Y), targetNPC); } if (magic && Main.player[owner].setNebula && Main.player[owner].nebulaCD == 0 && Main.rand.Next(3) == 0) { Main.player[owner].nebulaCD = 30; int num59 = Utils.SelectRandom<int>(Main.rand, 3453, 3454, 3455); Item.RequestNewItem(velocity: new Vector2((float)Main.rand.Next(10, 31) * 0.2f * (float)num40, (float)Main.rand.Next(-20, 1) * 0.2f), source: GetItemSource_OnHit(targetNPC, ItemSourceID.SetBonus_Nebula), center: targetNPC.Center, type: num59); } if (magic && Main.player[owner].starCloakItem_manaCloakOverrideItem != null && Main.player[owner].starCloakCooldown == 0) { float num60 = 5f; Main.player[owner].starCloakCooldown = (int)(60f * num60); int num61 = 723; Item starCloakItem_manaCloakOverrideItem = Main.player[owner].starCloakItem_manaCloakOverrideItem; int num62 = 100; IEntitySource projectileSource_Accessory = Main.player[owner].GetProjectileSource_Accessory(starCloakItem_manaCloakOverrideItem); if (true) { for (int num63 = 0; num63 < 1; num63++) { float x6 = position.X + (float)Main.rand.Next(-400, 400); float y = position.Y - (float)Main.rand.Next(500, 800); Vector2 vector9 = new Vector2(x6, y); float num64 = position.X + (float)(width / 2) - vector9.X; float num65 = position.Y + (float)(height / 2) - vector9.Y; num64 += (float)Main.rand.Next(-100, 101); float num66 = (float)Math.Sqrt(num64 * num64 + num65 * num65); num66 = 23f / num66; num64 *= num66; num65 *= num66; NewProjectile(projectileSource_Accessory, x6, y, num64, num65, num61, num62, 5f, owner, 0f, position.Y, 1f); } } } } if (melee && Main.player[owner].beetleOffense && (!targetNPC.immortal | flag9)) { if (Main.player[owner].beetleOrbs == 0) { Main.player[owner].beetleCounter += num41 * 3; } else if (Main.player[owner].beetleOrbs == 1) { Main.player[owner].beetleCounter += num41 * 2; } else { Main.player[owner].beetleCounter += num41; } Main.player[owner].beetleCountdown = 0; } if (arrow && type != 631 && Main.player[owner].phantasmTime > 0) { Vector2 source = Main.player[owner].position + Main.player[owner].Size * Utils.RandomVector2(Main.rand, 0f, 1f); Vector2 vector10 = targetNPC.DirectionFrom(source) * 6f; int num67 = (int)((float)damage * 0.3f); NewProjectile(GetProjectileSource_FromThis(), source.X, source.Y, vector10.X, vector10.Y, 631, num67, 0f, owner, victimIndex); NewProjectile(GetProjectileSource_FromThis(), source.X, source.Y, vector10.X, vector10.Y, 631, num67, 0f, owner, victimIndex, 15f); NewProjectile(GetProjectileSource_FromThis(), source.X, source.Y, vector10.X, vector10.Y, 631, num67, 0f, owner, victimIndex, 30f); } if (arrow && Main.player[owner].accHoneyedBarb) { float num68 = 0.2f; float num69 = 0.02f; int num70 = Main.player[owner].ownedProjectileCounts[181] + Main.player[owner].ownedProjectileCounts[566]; if (Main.rand.NextFloat() < num68 - (float)num70 * num69) { int num71 = 6; float num72 = 0.05f; int num73 = 4; for (int num74 = 0; num74 < num71; num74++) { if (num74 % 2 != 1 || Main.rand.Next(3) == 0) { Vector2 vector11 = Center + Main.rand.NextVector2Circular(8f, 8f); Vector2 vector12 = Main.rand.NextVector2Circular(8f, 8f); int num75 = NewProjectile(GetProjectileSource_FromThis(), vector11.X, vector11.Y, vector12.X, vector12.Y, Main.player[owner].beeType(), Main.player[owner].beeDamage((int)((float)damage * num72) + num73), Main.player[owner].beeKB(0f), Main.myPlayer); Main.projectile[num75].magic = false; Main.projectile[num75].ranged = true; Main.projectile[num75].penetrate = 2; } } } } Player player2 = Main.player[owner]; switch (type) { case 913: case 1031: case 1032: if (localAI[0] == 0f) { localAI[0] = 1f; Main.player[owner].TagEffectStack.TryEnableProcOnNPC(tagEffectType, targetNPC); } break; case 912: { int num77 = 15; if (!player2.coolWhipBuff) { NewProjectile(GetProjectileSource_FromThis(), targetNPC.Center, Vector2.Zero, 917, num77, 0f, owner); player2.coolWhipBuff = true; } player2.AddBuff(312, 180); break; } case 1028: { int num76 = 2; if (!player2.cobWhipBuff) { NewProjectile(GetProjectileSource_FromThis(), targetNPC.Center, Vector2.Zero, 1036, num76, 0f, owner); player2.cobWhipBuff = true; } player2.AddBuff(365, 180); break; } case 1034: if (localAI[0] == 0f && Main.player[owner].TagEffectStack.CanProcOnNPC(tagEffectType, targetNPC.whoAmI)) { localAI[0] = 1f; ConstellationWhip_SpawnConstellationStarsTowards(targetNPC, damage * 2); Main.player[owner].TagEffectStack.RemoveAllProcs(tagEffectType); } break; case 847: case 1033: case 1035: Main.player[owner].TagEffectStack.TryEnableProcOnNPC(tagEffectType, targetNPC); break; case 1045: if (ai[1] < 2f) { SpawnMoonLordWhipProc(this, targetNPC, damage, (int)ai[1] + 1); } break; } }return 0;}case 263:{if(a!=int.MinValue){targetNPC.immune[owner]=(fa!=0f)?Main.player[owner].GetSlowMagicUseTime(a):a;}if(b!=0){perIDStaticNPCImmunity[immunityIdentity,i]=Main.GameUpdateCount+(uint)idStaticNPCHitCooldown;}if(c!=int.MinValue){Projectile projectile=FindStardustDragonHeadOfOwner();if(projectile!=null){projectile.localNPCImmunity[i]=c;}}return 0;}case 264:{Point[] bufferForScan=_javelinsMax6;if(type==636){bufferForScan=_javelinsMax8;}if(type==614){bufferForScan=_javelinsMax10;}KillOldestJavelin(whoAmI,type,i,bufferForScan);return 0;}case 265:{BetsySharpnel(i);return 0;}case 266:{return FindTargetWithLineOfSight();}case 267:{if(a==1){Main.player[owner].MinionAttackTargetNPC=i;}else{Main.player[owner].SetMeleeHitCooldown(i,Main.player[owner].itemAnimation);}return 0;}case 268:{if(a==699){SummonMonkGhast();}else if(a==728){SummonSuperStarSlash(targetNPC.Center);}else if(a==477){if (type == 477 && penetrate > 1) { int[] array = new int[10]; int num35 = 0; int num36 = 700; int num37 = 20; for (int j = 0; j < Main.maxNPCs; j++) { if (j == victimIndex || !Main.npc[j].CanBeChasedBy(this)) { continue; } float num38 = (Center - Main.npc[j].Center).Length(); if (num38 > (float)num37 && num38 < (float)num36 && Collision.CanHitLine(Center, 1, 1, Main.npc[j].Center, 1, 1)) { array[num35] = j; num35++; if (num35 >= 9) { break; } } } if (num35 > 0) { num35 = Main.rand.Next(num35); Vector2 vector6 = Main.npc[array[num35]].Center - Center; float num39 = velocity.Length(); vector6.Normalize(); velocity = vector6 * num39; rotation = velocity.ToRotation() + MathF.PI / 2f; netUpdate = true; } }}return 0;}case 269:{return targetNPC.TreatedAsABossForRainbowBoulders?1:0;}case 1000:{bool crit=a!=0;int dmg=0;{ Vector2 positionInWorld = Main.rand.NextVector2FromRectangle(targetNPC.Hitbox); ParticleOrchestraSettings settings = new ParticleOrchestraSettings { PositionInWorld = positionInWorld }; switch (type) { case 562: if (crit) { float num19 = 0.25f; dmg += (int)((float)dmg * num19); settings.MovementVector = velocity; settings.PositionInWorld = Center + (targetNPC.Center - Center).SafeNormalize(Vector2.Zero) * 2f; ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, ParticleOrchestraType.FormatC, settings, owner); } break; case 972: ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, ParticleOrchestraType.NightsEdge, settings, owner); break; case 973: ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, ParticleOrchestraType.TrueNightsEdge, settings, owner); break; case 984: case 985: settings.MovementVector = velocity; ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, ParticleOrchestraType.TerraBlade, settings, owner); break; case 982: ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, ParticleOrchestraType.Excalibur, settings, owner); break; case 983: ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, ParticleOrchestraType.TrueExcalibur, settings, owner); break; case 1035: settings.MovementVector = velocity.RotatedBy(Main.rand.NextFloatDirection() * (MathF.PI * 2f) * 0.1f); ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, ParticleOrchestraType.MoonLordWhipHit, settings, owner); break; case 1045: settings.PositionInWorld = Vector2.Lerp(settings.PositionInWorld, targetNPC.Center, 0.5f); settings.MovementVector = velocity; ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, ParticleOrchestraType.MoonLordWhipHit, settings, owner); break; } }return 0;}case 1001:{SpawnHitVisuals(targetNPC);return 0;}case 1002:{ParticleOrchestrator.RequestParticleSpawn(clientOnly:false,ParticleOrchestraType.RainbowRodHit,new ParticleOrchestraSettings{PositionInWorld=targetNPC.Center,MovementVector=velocity});return 0;}case 1003:{ParticleOrchestrator.RequestParticleSpawn(clientOnly:false,ParticleOrchestraType.StardustPunch,new ParticleOrchestraSettings{PositionInWorld=Vector2.Lerp(Center,targetNPC.Hitbox.ClosestPointInRect(Center),0.5f)+new Vector2(0f,Main.rand.NextFloatDirection()*10f),MovementVector=new Vector2(direction,Main.rand.NextFloatDirection()*0.5f)*((float)a+(float)a*Main.rand.NextFloat())});return 0;}}return 0;}",
@"internal void __PortDiagDamagePlayerHit(int kind,int i){Player player=Main.player[i];if(kind==0)SpawnHitVisuals(player);else TryDoingOnHitEffects(player);}",
@"internal void __PortDiagPostDamage(){if(type==434&&localAI[0]==0f&&numUpdates==0){extraUpdates=1;velocity=Vector2.Zero;localAI[0]=1f;localAI[1]=0.9999f;netUpdate=true;}if(Main.netMode!=1&&(type==99||type==1013||type==1047||type==655||type==727||type==1014||type==1021||type==1048||type==1053||type==1054||type==1055||type==1057))Collision.SwitchTiles(this,position,width,height,oldPosition,3);}",
@"internal void __PortDiagShimmer(){Shimmer();}",
@"internal void __PortDiagEarthExplosion(){MakeBoulderOfEarthExplosion();}",
@"internal void __PortDiagMinionDragonRepair(){if(((ProjectileKey)ai[0]).TryGet(out var proj)){if(proj.type!=625)proj.localAI[1]=localAI[1];proj=Main.projectile[(int)localAI[1]];proj.ai[0]=ai[0];proj.ai[1]=1f;proj.netUpdate=true;}else Invariant.Assert(condition:false,""Stardust Dragon Broke"");}",
@"internal void __PortDiagTransformType(int value){TransformType(value);}",
@"internal void __PortDiagUpdateReference(int value){UpdateCSharp(value);}",
@"internal void __PortDiagImpactExplosion(float velocityX,float velocityY){Point start=TopLeft.ToTileCoordinates();Point end=BottomRight.ToTileCoordinates();CreateImpactExplosion(2,Center,ref start,ref end,width,out var shockwaves);CreateImpactExplosion2_FlailTileCollision(Center,shockwaves,new Vector2(velocityX,velocityY));}",
@"internal void __PortDiagSleepyExplosion(){Point start=TopLeft.ToTileCoordinates();Point end=BottomRight.ToTileCoordinates();end.Y++;CreateImpactExplosion_SleepyOctopod(8,Bottom,ref start,ref end,width,out var shockwaves);CreateImpactExplosion2_SleepyOctopod(Bottom-velocity*10f,shockwaves);}",
@"internal void __PortDiagFlameBurstPresentation(bool initialize){if(initialize)localAI[1]=SoundEngine.PlayTrackedSound(SoundID.DD2_FlameburstTowerShot,Center).ToFloat();ActiveSound sound=SoundEngine.GetActiveSound(SlotId.FromFloat(localAI[1]));if(sound==null)localAI[1]=SlotId.Invalid.ToFloat();else sound.Position=Center;int count=type==666?2:type==668?3:1;for(int i=0;i<count;i++)if(Main.rand.Next(2)!=0){Dust dust=Dust.NewDustDirect(position,width,height,6,velocity.X*.2f,velocity.Y*.2f,100,default(Color),2f);dust.noGravity=true;dust.velocity*=.3f;if(Main.rand.Next(1)==0){dust.velocity.Y+=(float)Math.Sign(dust.velocity.Y)*1.2f;dust.fadeIn+=.5f;}}}",
@"internal bool __PortDiagD3Presentation(int recipe){if(recipe==301){ParticleOrchestrator.RequestParticleSpawn(clientOnly:false,ParticleOrchestraType.PaladinsHammerShockwave,new ParticleOrchestraSettings{PositionInWorld=position,MovementVector=Size},owner);return true;}if(recipe==1047){RainbowBoulder_HighlightNearbyTreasure();ParticleOrchestrator.RequestParticleSpawn(clientOnly:false,ParticleOrchestraType.RainbowBoulder4,new ParticleOrchestraSettings{PositionInWorld=Center,MovementVector=velocity});return true;}return false;}",
@"internal void __PortDiagPostMovementPresentation(){if(!active)return;ProjLight();if(type==2||type==82)Dust.NewDust(new Vector2(position.X,position.Y),width,height,6,0f,0f,100);else if(type==172)Dust.NewDust(new Vector2(position.X,position.Y),width,height,135,0f,0f,100);else if(type==103){int d=Dust.NewDust(new Vector2(position.X,position.Y),width,height,75,0f,0f,100);if(Main.rand.Next(2)==0){Main.dust[d].noGravity=true;Main.dust[d].scale*=2f;}}else if(type==278){int d=Dust.NewDust(new Vector2(position.X,position.Y),width,height,169,0f,0f,100);if(Main.rand.Next(2)==0){Main.dust[d].noGravity=true;Main.dust[d].scale*=1.5f;}}else if(type==4){if(Main.rand.Next(5)==0)Dust.NewDust(new Vector2(position.X,position.Y),width,height,14,0f,0f,150,default(Color),1.1f);}else if(type==5){int d=Main.rand.Next(3);Dust.NewDust(position,width,height,d==0?15:d==1?57:58,velocity.X*0.5f,velocity.Y*0.5f,150,default(Color),1.2f);}}",
@"internal void __PortDiagPostDamageSwitchTiles(){Collision.SwitchTiles(this,position,width,height,oldPosition,3);}"
		};
		var adapters=adapterSource.Select(source=>(MethodDeclarationSyntax)SyntaxFactory.ParseMemberDeclaration(source)).Where(adapter=>!methods.Any(m=>m.Identifier.ValueText==adapter.Identifier.ValueText)).ToList();
		var rebuilt=new List<MemberDeclarationSyntax>();
		if(wrapped){rebuilt.AddRange(cls.Members.Select(Redirect));rebuilt.AddRange(adapters);}
		else{
			var wrapper=(MethodDeclarationSyntax)SyntaxFactory.ParseMemberDeclaration(@"public void Update(int i){global::Terraria.PortDiag.ProjectileBridge.Update(this,i,UpdateCSharp);}");wrapper=wrapper.WithTriviaFrom(current);
			var renamed=MakePrivate(current.WithIdentifier(SyntaxFactory.Identifier(current.Identifier.LeadingTrivia,"UpdateCSharp",current.Identifier.TrailingTrivia)));
			foreach(var member in cls.Members){if(member==current){rebuilt.Add(wrapper);rebuilt.Add(renamed);}else rebuilt.Add(Redirect(member));}rebuilt.AddRange(adapters);
		}
		var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();
		string mainOutput=texts[mainTree.FilePath];
		if(!mainWrapped){var mainRoot=mainTree.GetRoot();var updateWorld=mainRoot.DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="UpdateWorld_Projectiles"&&m.ParameterList.Parameters.Count==0);var loop=updateWorld?.Body?.Statements.OfType<ForStatementSyntax>().SingleOrDefault(f=>f.Condition!=null&&f.Condition.ToString().Contains("i < 1000",StringComparison.Ordinal));if(loop==null){Console.Error.WriteLine("projectile-update: Main.UpdateWorld_Projectiles loop is missing or divergent; nothing written");return 4;}var guarded=SyntaxFactory.IfStatement(SyntaxFactory.ParseExpression("!global::Terraria.PortDiag.ProjectileBridge.UpdateAll()"),SyntaxFactory.Block(loop.WithoutLeadingTrivia())).WithTriviaFrom(loop);mainOutput=mainRoot.ReplaceNode(loop,guarded).ToFullString();}
		if(apply){File.WriteAllText(tree.FilePath,output);File.WriteAllText(mainTree.FilePath,mainOutput);}int edits=(wrapped&&adapters.Count==0&&interruptWrapped?0:1)+(mainWrapped?0:1);Console.WriteLine("projectile-update "+(apply?"applied":"would apply")+": "+edits+" edit(s) in "+edits+" file(s)");return 0;
	}

	// Stage B turned the Entity struct fields into properties, and Stage A only rewrote member assignments. A method call on a
	// property mutates a copy, so `velocity.Normalize()` became a silent no-op (found by the plan-51 update sweep, style 71).
	// Every void instance call on a struct-typed Entity property used as a statement gets Stage A's copy-in/copy-out block;
	// any other shape stops the run. Void struct calls on other source properties are reported, not rewritten.
	private static int RewriteEntityStructCalls(CSharpCompilation compilation, List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var entity = compilation.GetTypeByMetadataName("Terraria.Entity");
		if (entity == null) { Console.Error.WriteLine("entity-struct-calls: Terraria.Entity not found"); return 3; }
		int edits = 0, files = 0, manual = 0, other = 0;
		var outputs = new Dictionary<string, string>();
		foreach (var tree in trees)
		{
			var model = compilation.GetSemanticModel(tree);
			var text = texts[tree.FilePath];
			var changes = new List<(int Start, int Length, string Replacement)>();
			foreach (var call in tree.GetRoot().DescendantNodes().OfType<InvocationExpressionSyntax>())
			{
				if (!(call.Expression is MemberAccessExpressionSyntax method)) continue;
				if (!(model.GetSymbolInfo(call).Symbol is IMethodSymbol target) || target.IsStatic || !target.ReturnsVoid || target.ContainingType.TypeKind != TypeKind.Struct) continue;
				if (!(model.GetSymbolInfo(method.Expression).Symbol is IPropertySymbol property) || property.IsStatic || property.Type.TypeKind != TypeKind.Struct) continue;
				var line = call.GetLocation().GetLineSpan().StartLinePosition.Line + 1;
				// Only Stage B's properties (a `_name` backing field) changed meaning. A pristine property such as Hitbox was
				// already a copy in the original game, where `entity.Hitbox.Inflate(2, 2)` has no effect, so it is left alone.
				bool stageB = SymbolEqualityComparer.Default.Equals(property.ContainingType, entity) && entity.GetMembers("_" + property.Name).OfType<IFieldSymbol>().Any();
				if (!stageB)
				{
					if (property.Locations.Any(l => l.IsInSource)) { other++; Console.WriteLine("report " + tree.FilePath + ":" + line + " " + call); }
					continue;
				}
				var receiver = method.Expression is MemberAccessExpressionSyntax owner ? owner.Expression : null;
				if (!(call.Parent is ExpressionStatementSyntax stmt) || receiver != null && !(receiver is BaseExpressionSyntax) && !Pure(receiver))
				{
					manual++; Console.Error.WriteLine("manual " + tree.FilePath + ":" + line + " " + call); continue;
				}
				string indent = Indent(text, stmt.SpanStart);
				var block = string.Join("\n", new[]
				{
					"{",
					indent + "\tvar __rw_e = " + (receiver == null ? "this" : RecvText(receiver)) + ";",
					indent + "\tvar __rw_p = __rw_e." + property.Name + ";",
					indent + "\t__rw_p." + method.Name + call.ArgumentList + ";",
					indent + "\t__rw_e." + property.Name + " = __rw_p;",
					indent + "}",
				});
				changes.Add((stmt.SpanStart, stmt.Span.Length, block));
			}
			if (changes.Count == 0) continue;
			files++; edits += changes.Count;
			var output = text; foreach (var c in changes.OrderByDescending(c => c.Start)) output = output.Substring(0, c.Start) + c.Replacement + output.Substring(c.Start + c.Length);
			outputs[tree.FilePath] = output;
		}
		if (manual > 0) { Console.Error.WriteLine("entity-struct-calls: " + manual + " site(s) need a manual decision; nothing written"); return 4; }
		if (apply) foreach (var pair in outputs) File.WriteAllText(pair.Key, pair.Value);
		Console.WriteLine("entity-struct-calls " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + files + " file(s); " + other + " void struct call(s) on other source properties reported");
		return 0;
	}

	// Plan 51, site 719: Projectile.AI() and Projectile.Damage() become wrappers over AICSharp/DamageCSharp that call through the bridge,
	// so the laboratory can capture the managed record where Update hands control to AI and Damage, and knows when it is nested.
	// The bodies are moved unchanged. A fixed point reports zero edits.
	private static int RewriteProjectileUpdateBoundaries(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null){Console.Error.WriteLine("projectile-update-boundaries: expected exactly one Terraria/Projectile.cs");return 4;}
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		var pairs=new[]{("AI","AICSharp","ReferenceAiBoundary"),("Damage","DamageCSharp","ReferenceDamageBoundary")};var replacements=new Dictionary<MethodDeclarationSyntax,MethodDeclarationSyntax[]>();
		foreach(var (name,reference,hook) in pairs)
		{
			var current=methods.Where(m=>m.Identifier.ValueText==name&&m.ParameterList.Parameters.Count==0).ToList();var renamed=methods.Where(m=>m.Identifier.ValueText==reference&&m.ParameterList.Parameters.Count==0).ToList();
			if(current.Count!=1||renamed.Count>1||current[0].Body==null){Console.Error.WriteLine("projectile-update-boundaries: "+name+" surface is not a single bodied method; nothing written");return 4;}
			bool wrapped=current[0].Body.ToFullString().Contains("ProjectileBridge."+hook+"(this,"+reference+")",StringComparison.Ordinal);
			if(wrapped!=(renamed.Count==1)){Console.Error.WriteLine("projectile-update-boundaries: partial transformation of "+name+"; nothing written");return 4;}
			if(wrapped)continue;
			var wrapper=((MethodDeclarationSyntax)SyntaxFactory.ParseMemberDeclaration("public void "+name+"(){global::Terraria.PortDiag.ProjectileBridge."+hook+"(this,"+reference+");}")).WithTriviaFrom(current[0]);
			var body=MakePrivate(current[0].WithIdentifier(SyntaxFactory.Identifier(current[0].Identifier.LeadingTrivia,reference,current[0].Identifier.TrailingTrivia)));
			replacements[current[0]]=new[]{wrapper,body};
		}
		if(replacements.Count==0){Console.WriteLine("projectile-update-boundaries "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		var rebuilt=new List<MemberDeclarationSyntax>();foreach(var member in cls.Members){if(member is MethodDeclarationSyntax m&&replacements.TryGetValue(m,out var with))rebuilt.AddRange(with);else rebuilt.Add(member);}
		var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);
		Console.WriteLine("projectile-update-boundaries "+(apply?"applied":"would apply")+": "+replacements.Count+" edit(s) in 1 file(s)");return 0;
	}

	// Plan 56, N28-002: NPC.AI() becomes a wrapper over AICSharp that calls through NpcBridge.RunAi, which runs the
	// native pump for admitted styles when NPC_LIVE=1 (or RUST_LIVE=1) and the managed body otherwise. The body is moved
	// unchanged. A fixed point reports zero edits.
	private static int RewriteNpcUpdateBoundaries(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var matches=trees.Where(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/NPC.cs")).ToList();
		if(matches.Count!=1){Console.Error.WriteLine("npc-update-boundaries: expected exactly one Terraria/NPC.cs, found "+matches.Count);return 4;}
		var tree=matches[0];var root=tree.GetRoot();
		var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c=>c.Identifier.ValueText=="NPC");
		if(cls==null){Console.Error.WriteLine("npc-update-boundaries: class NPC not found");return 4;}
		var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		var current=methods.Where(m=>m.Identifier.ValueText=="AI"&&m.ParameterList.Parameters.Count==0).ToList();
		var renamed=methods.Where(m=>m.Identifier.ValueText=="AICSharp"&&m.ParameterList.Parameters.Count==0).ToList();
		if(current.Count!=1||renamed.Count>1||current[0].Body==null){Console.Error.WriteLine("npc-update-boundaries: AI surface is not a single bodied method; nothing written");return 4;}
		bool wrapped=current[0].Body.ToFullString().Contains("NpcBridge.RunAi(this,AICSharp)",StringComparison.Ordinal);
		if(wrapped!=(renamed.Count==1)){Console.Error.WriteLine("npc-update-boundaries: partial transformation of AI; nothing written");return 4;}
		if(wrapped){Console.WriteLine("npc-update-boundaries "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		var wrapper=((MethodDeclarationSyntax)SyntaxFactory.ParseMemberDeclaration("public void AI(){global::Terraria.PortDiag.NpcBridge.RunAi(this,AICSharp);}")).WithTriviaFrom(current[0]);
		var body=MakePrivate(current[0].WithIdentifier(SyntaxFactory.Identifier(current[0].Identifier.LeadingTrivia,"AICSharp",current[0].Identifier.TrailingTrivia)));
		var rebuilt=new List<MemberDeclarationSyntax>();foreach(var member in cls.Members){if(member==current[0]){rebuilt.Add(wrapper);rebuilt.Add(body);}else rebuilt.Add(member);}
		var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);
		Console.WriteLine("npc-update-boundaries "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	// Plan 56, N30-001 (ABI 30): every entry method of the NPC tick becomes a wrapper over <Name>CSharp that calls one of
	// the NpcBridge.RunUnit* hooks (csharp/common/PortDiag/NpcUpdateBridge.cs), which runs the native update pump for
	// admitted entries when NPC_LIVE=1 (or RUST_LIVE=1) and the managed body otherwise. The wrapper keeps the original
	// signature and modifiers; the body is moved unchanged under the new name (made private). A fixed point reports
	// zero edits; a half-transformed method (wrapper without body or body without wrapper) aborts with nothing written.
	// ABI 31: hooks on the nested class NPC.Spawner (Class "Spawner"), static methods (no `this`) and `out` parameters
	// (written "out name" in Params; the parameter name check strips the modifier).
	private sealed class NpcUnitHook
	{
		internal string File, Class, Name, Hook, Entry; internal string[] Params; internal bool Returns, Static;
		internal NpcUnitHook(string file, string cls, string name, string[] parameters, bool returns, string hook, string entry, bool isStatic = false)
		{ File = file; Class = cls; Name = name; Params = parameters; Returns = returns; Hook = hook; Entry = entry; Static = isStatic; }
		internal string[] Names => Params.Select(p => p.StartsWith("out ", StringComparison.Ordinal) ? p.Substring(4) : p).ToArray();
		internal string Call()
		{
			var args = new List<string>();
			if (!Static) args.Add("this");
			if (Entry != null) args.Add("global::Terraria.PortDiag.NpcEntry." + Entry);
			args.AddRange(Params);
			args.Add(Name + "CSharp");
			return "global::Terraria.PortDiag.NpcBridge." + Hook + "(" + string.Join(",", args) + ")";
		}
	}

	private static readonly NpcUnitHook[] NpcUnitHooks =
	{
		new NpcUnitHook("NPC.cs", "NPC", "UpdateNPC", new[] { "i" }, false, "RunUnitInt", "UpdateNpc"),
		new NpcUnitHook("NPC.cs", "NPC", "UpdateNPC_BuffFlagsReset", new string[0], false, "RunUnitVoid", "BuffFlagsReset"),
		new NpcUnitHook("NPC.cs", "NPC", "UpdateNPC_BuffSetFlags", new[] { "lowerBuffTime" }, false, "RunUnitBool", "BuffSetFlags"),
		new NpcUnitHook("NPC.cs", "NPC", "UpdateNPC_SoulDrainDebuff", new string[0], false, "RunUnitVoid", "SoulDrain"),
		new NpcUnitHook("NPC.cs", "NPC", "UpdateNPC_BuffClearExpiredBuffs", new string[0], false, "RunUnitVoid", "BuffClearExpired"),
		new NpcUnitHook("NPC.cs", "NPC", "UpdateNPC_BloodMoonTransformations", new string[0], false, "RunUnitVoid", "BloodMoon"),
		new NpcUnitHook("NPC.cs", "NPC", "UpdateNPC_BuffApplyDOTs", new string[0], false, "RunUnitVoid", "BuffApplyDots"),
		new NpcUnitHook("NPC.cs", "NPC", "CheckLifeRegen", new string[0], false, "RunUnitVoid", "CheckLifeRegen"),
		new NpcUnitHook("NPC.cs", "NPC", "UpdateCollision", new string[0], false, "RunUnitVoid", "UpdateCollision"),
		new NpcUnitHook("NPC.cs", "NPC", "Collision_WaterCollision", new[] { "lava" }, true, "RunUnitBoolRet", "WaterCollision"),
		new NpcUnitHook("NPC.cs", "NPC", "Collision_LavaCollision", new string[0], true, "RunUnitRetBool", "LavaCollision"),
		new NpcUnitHook("NPC.cs", "NPC", "CheckDrowning", new string[0], false, "RunUnitVoid", "CheckDrowning"),
		new NpcUnitHook("NPC.cs", "NPC", "TryRemovingWaterPerishableEffects", new[] { "isInLava" }, false, "RunUnitBool", "RemoveWaterPerishable"),
		new NpcUnitHook("NPC.cs", "NPC", "CheckActive", new string[0], false, "RunUnitVoid", "CheckActive"),
		new NpcUnitHook("NPC.cs", "NPC", "UpdateNPC_UpdateTrails", new string[0], false, "RunUnitVoid", "UpdateTrails"),
		new NpcUnitHook("NPC.cs", "NPC", "StrikeNPC_Inner", new[] { "Damage", "knockBack", "hitDirection", "crit", "fromNet", "owner" }, true, "RunStrike", null),
		new NpcUnitHook("NPC.cs", "NPC", "checkDead", new string[0], false, "RunUnitVoid", "CheckDead"),
		new NpcUnitHook("NPC.cs", "NPC", "DoDeathEvents", new[] { "closestPlayer" }, false, "RunUnitPlayer", "DoDeathEvents"),
		new NpcUnitHook("NPC.cs", "NPC", "DoDeathEvents_BeforeLoot", new[] { "closestPlayer" }, false, "RunUnitPlayer", "DeathEventsBeforeLoot"),
		new NpcUnitHook("NPC.cs", "NPC", "GetHurtByOtherNPCs", new[] { "acceptableNPCIDs" }, false, "RunHurtByOthers", null),
		new NpcUnitHook("Player.cs", "Player", "Update_NPCCollision", new string[0], false, "RunPlayerContact", null),
		// ABI 31: spawning (csharp/common/PortDiag/NpcSpawnBridge.cs).
		new NpcUnitHook("NPC.cs", "NPC", "SpawnNPC", new string[0], false, "RunSpawnTop", "SpawnNpc", isStatic: true),
		new NpcUnitHook("NPC.cs", "NPC", "SpawnOnPlayer", new[] { "plr", "npcType", "ai0", "ai1", "ai2", "ai3" }, false, "RunSpawnOnPlayer", "SpawnOnPlayer", isStatic: true),
		new NpcUnitHook("NPC.cs", "NPC", "SpawnBoss", new[] { "spawnPositionX", "spawnPositionY", "Type", "targetPlayerIndex", "ai0", "ai1", "ai2", "ai3" }, false, "RunSpawnBoss", "SpawnBoss", isStatic: true),
		new NpcUnitHook("NPC.cs", "NPC", "SpawnWOF", new[] { "pos" }, false, "RunSpawnWof", "SpawnWof", isStatic: true),
		new NpcUnitHook("NPC.cs", "NPC", "SpawnSkeletron", new[] { "onWho", "redHatMode" }, false, "RunSpawnSkeletron", "SpawnSkeletron", isStatic: true),
		new NpcUnitHook("NPC.cs", "Spawner", "FindSpawnTile", new[] { "player", "out spawnTileX", "out spawnTileY", "out xRange" }, true, "RunFindSpawnTile", "FindSpawnTile"),
		new NpcUnitHook("NPC.cs", "Spawner", "PostCheckChosenSpawnTile", new[] { "spawnTileX", "spawnTileY", "tileType", "wallType" }, true, "RunSpawnerBool4", "PostCheckSpawnTile"),
		new NpcUnitHook("NPC.cs", "Spawner", "SetSpawnFlagsForChosenTile", new[] { "spawnTileX", "spawnTileY", "groundTileY", "tileType", "wallType" }, false, "RunSpawnerVoid5", "SetSpawnFlagsForTile"),
		new NpcUnitHook("NPC.cs", "Spawner", "SpawnAnNPC", new[] { "spawnTileX", "spawnTileY", "tileType", "wallType", "xRange", "target" }, false, "RunSpawnAnNpc", "SpawnAnNpc"),
	};

	private static int RewriteNpcUnitBoundaries(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		const string tag = "npc-unit-boundaries";
		int edits = 0, files = 0;
		var outputs = new List<(string Path, string Text)>();
		foreach (var file in NpcUnitHooks.Select(h => h.File).Distinct())
		{
			var matches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/" + file)).ToList();
			if (matches.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/" + file + ", found " + matches.Count + "; nothing written"); return 4; }
			var tree = matches[0]; var root = tree.GetRoot();
			int fileEdits = 0;
			// One pass per class; each class is looked up again in the current root, so a nested class (NPC.Spawner) is
			// found inside its already rewritten parent.
			foreach (var className in NpcUnitHooks.Where(h => h.File == file).Select(h => h.Class).Distinct())
			{
			var hooks = NpcUnitHooks.Where(h => h.File == file && h.Class == className).ToList();
			var classes = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Where(c => c.Identifier.ValueText == className).ToList();
			if (classes.Count != 1) { Console.Error.WriteLine(tag + ": expected one class " + className + " in " + file + ", found " + classes.Count + "; nothing written"); return 4; }
			var cls = classes[0];
			var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
			var replacements = new Dictionary<MethodDeclarationSyntax, MethodDeclarationSyntax[]>();
			foreach (var h in hooks)
			{
				var current = methods.Where(m => m.Identifier.ValueText == h.Name && m.ParameterList.Parameters.Count == h.Params.Length).ToList();
				var renamed = methods.Where(m => m.Identifier.ValueText == h.Name + "CSharp" && m.ParameterList.Parameters.Count == h.Params.Length).ToList();
				if (current.Count != 1 || renamed.Count > 1 || current[0].Body == null) { Console.Error.WriteLine(tag + ": " + h.Class + "." + h.Name + " is not a single bodied method; nothing written"); return 4; }
				var names = current[0].ParameterList.Parameters.Select(p => p.Identifier.ValueText).ToArray();
				if (!names.SequenceEqual(h.Names)) { Console.Error.WriteLine(tag + ": " + h.Class + "." + h.Name + " parameters are (" + string.Join(", ", names) + "), expected (" + string.Join(", ", h.Names) + "); nothing written"); return 4; }
				bool wrapped = current[0].Body.ToFullString().Contains(h.Call(), StringComparison.Ordinal);
				if (wrapped != (renamed.Count == 1)) { Console.Error.WriteLine(tag + ": partial transformation of " + h.Class + "." + h.Name + "; nothing written"); return 4; }
				if (wrapped) continue;
				var statement = SyntaxFactory.ParseStatement((h.Returns ? "return " : "") + h.Call() + ";");
				var wrapper = current[0].WithBody(SyntaxFactory.Block(statement).WithOpenBraceToken(current[0].Body.OpenBraceToken.WithTrailingTrivia())).WithExpressionBody(null).WithSemicolonToken(default).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
				var body = MakePrivate(current[0].WithIdentifier(SyntaxFactory.Identifier(current[0].Identifier.LeadingTrivia, h.Name + "CSharp", current[0].Identifier.TrailingTrivia)));
				replacements[current[0]] = new[] { wrapper, body };
			}
			if (replacements.Count == 0) continue;
			var rebuilt = new List<MemberDeclarationSyntax>();
			foreach (var member in cls.Members) { if (member is MethodDeclarationSyntax m && replacements.TryGetValue(m, out var with)) rebuilt.AddRange(with); else rebuilt.Add(member); }
			root = root.ReplaceNode(cls, cls.WithMembers(SyntaxFactory.List(rebuilt)));
			fileEdits += replacements.Count;
			}
			// ABI 31 (N31-002): the one-call update guards Main.UpdateWorld_NPCs's slot loop (Main.cs; no hook class).
			if (file == "NPC.cs")
			{
				int guardEdit = GuardNpcUpdateLoop(trees, outputs, tag, out bool guardFailed);
				if (guardFailed) return 4;
				if (guardEdit > 0) { edits += guardEdit; files++; }
			}
			if (fileEdits == 0) continue;
			outputs.Add((tree.FilePath, root.ToFullString()));
			edits += fileEdits; files++;
		}
		if (apply) foreach (var (path, text) in outputs) File.WriteAllText(path, text);
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + files + " file(s)");
		return 0;
	}

	// Platform step 1 (plans/63): the simulation interface's tick boundary. Main.DoUpdateInWorld_Inner gets
	// `SimHost.BeginTick();` as its first statement and `SimHost.EndTick();` as its last; both return at once unless
	// SIM_INTERFACE=1 (SimHost.cs). The method has no early return (checked here). Re-running reports zero edits.
	private static int RewriteSimTick(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "sim-tick", begin = "global::Terraria.PortDiag.SimHost.BeginTick();", end = "global::Terraria.PortDiag.SimHost.EndTick();";
		var mainTree = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Main.cs")).ToList();
		if (mainTree.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/Main.cs; nothing written"); return 4; }
		var root = mainTree[0].GetRoot();
		var method = root.DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "DoUpdateInWorld_Inner" && m.ParameterList.Parameters.Count == 0);
		if (method?.Body == null) { Console.Error.WriteLine(tag + ": Main.DoUpdateInWorld_Inner not found; nothing written"); return 4; }
		string body = method.Body.ToFullString();
		bool hasBegin = body.Contains(begin, StringComparison.Ordinal), hasEnd = body.Contains(end, StringComparison.Ordinal);
		if (hasBegin && hasEnd) { Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		if (hasBegin != hasEnd) { Console.Error.WriteLine(tag + ": only one of BeginTick / EndTick present; nothing written"); return 4; }
		if (method.Body.DescendantNodes().OfType<ReturnStatementSyntax>().Any()) { Console.Error.WriteLine(tag + ": DoUpdateInWorld_Inner has a return; nothing written"); return 4; }
		var first = method.Body.Statements.First();
		var last = method.Body.Statements.Last();
		var beginStmt = SyntaxFactory.ParseStatement(begin).WithLeadingTrivia(first.GetLeadingTrivia()).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
		var endStmt = SyntaxFactory.ParseStatement(end).WithLeadingTrivia(last.GetLeadingTrivia().Where(t => t.IsKind(SyntaxKind.WhitespaceTrivia))).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
		var stmts = method.Body.Statements.Insert(0, beginStmt).Add(endStmt);
		var newRoot = root.ReplaceNode(method.Body, method.Body.WithStatements(stmts));
		if (apply) File.WriteAllText(mainTree[0].FilePath, newRoot.ToFullString());
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": 2 edit(s) in 1 file(s)");
		return 0;
	}

	// Platform step 1e (plans/63): the simulation owns the tick order. The statements of Main.DoUpdateInWorld_Inner between
	// `SimHost.BeginTick();` and `SimHost.EndTick();` (mode sim-tick) are copied, unchanged and in order, into a new
	// `internal void __SimPhase(int k)` (one case each) with their names in `internal static readonly string[]
	// __SimPhaseNames` (a `using (SwapRandom("<key>"))` block by its key, any other statement by its text). The originals
	// stay as the fallback: they become `if (!SimHost.RunPhases(this)) { <the statements> }`. RunPhases runs the phases
	// in the order the native side hands them out when SIM_LIVE=1, else returns false. Re-running reports zero edits.
	private static int RewriteSimPhases(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "sim-phases", begin = "global::Terraria.PortDiag.SimHost.BeginTick();", end = "global::Terraria.PortDiag.SimHost.EndTick();", run = "global::Terraria.PortDiag.SimHost.RunPhases(this)";
		var mainTree = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Main.cs")).ToList();
		if (mainTree.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/Main.cs; nothing written"); return 4; }
		var root = mainTree[0].GetRoot();
		var method = root.DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "DoUpdateInWorld_Inner" && m.ParameterList.Parameters.Count == 0);
		if (method?.Body == null) { Console.Error.WriteLine(tag + ": Main.DoUpdateInWorld_Inner not found; nothing written"); return 4; }
		if (method.Body.ToFullString().Contains(run, StringComparison.Ordinal)) { Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		var stmts = method.Body.Statements;
		int b = stmts.IndexOf(st => st.ToString() == begin), e = stmts.IndexOf(st => st.ToString() == end);
		if (b != 0 || e != stmts.Count - 1 || e - b < 2) { Console.Error.WriteLine(tag + ": BeginTick/EndTick not first/last (run sim-tick first); nothing written"); return 4; }
		var phases = stmts.Skip(1).Take(stmts.Count - 2).ToList();
		string Name(StatementSyntax st)
		{
			if (st is UsingStatementSyntax u && u.Expression is InvocationExpressionSyntax inv && inv.Expression.ToString() == "SwapRandom" && inv.ArgumentList.Arguments.Count == 1 && inv.ArgumentList.Arguments[0].Expression is LiteralExpressionSyntax lit)
				return lit.Token.ValueText;
			if (st is IfStatementSyntax ifs) return "if (" + ifs.Condition.ToString() + ")";
			return st.ToString();
		}
		var sb = new System.Text.StringBuilder();
		sb.Append("\n\t// Platform step 1e (plans/63, rewriter mode sim-phases): the phases of DoUpdateInWorld_Inner, run in the native side's order.\n");
		sb.Append("\tinternal static readonly string[] __SimPhaseNames = new string[] { " + string.Join(", ", phases.Select(p => SymbolDisplay.FormatLiteral(Name(p), true))) + " };\n\n");
		sb.Append("\tinternal void __SimPhase(int k)\n\t{\n\t\tswitch (k)\n\t\t{\n");
		for (int k = 0; k < phases.Count; k++)
		{
			sb.Append("\t\tcase " + k + ":\n\t\t{\n");
			// The statement's own text; its inner lines keep their indentation relative to the method body (two tabs).
			foreach (var line in phases[k].ToString().Split('\n'))
			{
				int tabs = line.TakeWhile(ch => ch == '\t').Count();
				sb.Append("\t\t\t" + new string('\t', Math.Max(0, tabs - 2)) + line.TrimEnd('\r').TrimStart('\t') + "\n");
			}
			sb.Append("\t\t\tbreak;\n\t\t}\n");
		}
		sb.Append("\t\tdefault:\n\t\t\tthrow new System.ArgumentOutOfRangeException(nameof(k));\n\t\t}\n\t}\n");
		var members = SyntaxFactory.ParseCompilationUnit("class __X {" + sb + "}").DescendantNodes().OfType<ClassDeclarationSyntax>().First().Members;
		var guarded = SyntaxFactory.IfStatement(SyntaxFactory.ParseExpression("!" + run), SyntaxFactory.Block(phases.Select(p => p.WithoutLeadingTrivia()))).WithLeadingTrivia(phases[0].GetLeadingTrivia()).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
		var newBody = method.Body.WithStatements(SyntaxFactory.List(new[] { stmts[0], (StatementSyntax)guarded, stmts[stmts.Count - 1] }));
		var cls = method.Ancestors().OfType<ClassDeclarationSyntax>().First();
		var newCls = cls.ReplaceNode(method.Body, newBody);
		var newMethod = newCls.Members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "DoUpdateInWorld_Inner" && m.ParameterList.Parameters.Count == 0);
		newCls = newCls.InsertNodesAfter(newMethod, members);
		var newRoot = root.ReplaceNode(cls, newCls);
		if (apply) File.WriteAllText(mainTree[0].FilePath, newRoot.ToFullString());
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + (phases.Count + 1) + " edit(s) in 1 file(s) (" + phases.Count + " phases)");
		return 0;
	}

	// Platform step 1b (plans/63): record every input on the simulation interface where vanilla writes it.
	// Player.Update_ReadInput gets `SimInput.FromLocal(this, i);` as its last statement (the method has no return), and
	// MessageBuffer.GetData's `case 13:` block gets `SimInput.FromNetwork(player13);` before its final `break;`. Both
	// read fields only. Re-running reports zero edits.
	private static int RewriteSimInput(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "sim-input", local = "global::Terraria.PortDiag.SimInput.FromLocal(this, i);", net = "global::Terraria.PortDiag.SimInput.FromNetwork(player13);";
		int edits = 0;
		var outputs = new List<(string Path, string Text)>();
		SyntaxTree One(string file)
		{
			var l = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/" + file)).ToList();
			return l.Count == 1 ? l[0] : null;
		}
		var playerTree = One("Player.cs");
		var bufferTree = One("MessageBuffer.cs");
		if (playerTree == null || bufferTree == null) { Console.Error.WriteLine(tag + ": expected one Terraria/Player.cs and one Terraria/MessageBuffer.cs; nothing written"); return 4; }

		var pRoot = playerTree.GetRoot();
		var read = pRoot.DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "Update_ReadInput" && m.ParameterList.Parameters.Count == 1);
		if (read?.Body == null) { Console.Error.WriteLine(tag + ": Player.Update_ReadInput not found (run player-unit-boundaries first); nothing written"); return 4; }
		if (!read.Body.ToFullString().Contains(local, StringComparison.Ordinal))
		{
			if (read.Body.DescendantNodes().OfType<ReturnStatementSyntax>().Any()) { Console.Error.WriteLine(tag + ": Update_ReadInput has a return; nothing written"); return 4; }
			var last = read.Body.Statements.Last();
			var stmt = SyntaxFactory.ParseStatement(local).WithLeadingTrivia(last.GetLeadingTrivia().Where(t => t.IsKind(SyntaxKind.WhitespaceTrivia))).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			outputs.Add((playerTree.FilePath, pRoot.ReplaceNode(read.Body, read.Body.WithStatements(read.Body.Statements.Add(stmt))).ToFullString()));
			edits++;
		}

		var bRoot = bufferTree.GetRoot();
		var getData = bRoot.DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "GetData");
		var section = getData?.Body?.DescendantNodes().OfType<SwitchSectionSyntax>().FirstOrDefault(sec => sec.Labels.OfType<CaseSwitchLabelSyntax>().Any(l => l.Value.ToString() == "13") && sec.ToString().Contains("Player player13 = Main.player[num119];", StringComparison.Ordinal));
		if (section == null || section.Statements.Count != 1 || section.Statements[0] is not BlockSyntax block) { Console.Error.WriteLine(tag + ": MessageBuffer.GetData case 13 is missing or divergent; nothing written"); return 4; }
		if (!block.ToFullString().Contains(net, StringComparison.Ordinal))
		{
			if (block.Statements.Last() is not BreakStatementSyntax brk) { Console.Error.WriteLine(tag + ": case 13 does not end with break; nothing written"); return 4; }
			// An early break before `Player player13 = ...` (the packet is about the local player) writes nothing, so it
			// needs no record; after it, every exit must be the final break.
			int decl = block.Statements.IndexOf(st => st.ToString().StartsWith("Player player13 = ", StringComparison.Ordinal));
			bool Exits(SyntaxNode n) => n.DescendantNodesAndSelf().OfType<BreakStatementSyntax>().Any(b => !b.Ancestors().TakeWhile(a => a != block).Any(a => a is ForStatementSyntax || a is WhileStatementSyntax || a is DoStatementSyntax || a is ForEachStatementSyntax || a is SwitchStatementSyntax))
				|| n.DescendantNodesAndSelf().OfType<ReturnStatementSyntax>().Any();
			if (decl < 0 || block.Statements.Skip(decl).Take(block.Statements.Count - 1 - decl).Any(Exits))
			{ Console.Error.WriteLine(tag + ": case 13 has an exit after its first write; nothing written"); return 4; }
			var stmt = SyntaxFactory.ParseStatement(net).WithLeadingTrivia(brk.GetLeadingTrivia()).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			var newBlock = block.WithStatements(block.Statements.Insert(block.Statements.Count - 1, stmt));
			outputs.Add((bufferTree.FilePath, bRoot.ReplaceNode(block, newBlock).ToFullString()));
			edits++;
		}
		if (apply) foreach (var (path, text) in outputs) File.WriteAllText(path, text);
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + outputs.Count + " file(s)");
		return 0;
	}

	// Plan 58, D4 (ABI 35 phase D4): the one-call player update. The slot loop of Main.UpdateWorld_Players,
	// `for (int i = 0; i < 255; i++) { ... player[i].Update(i) ... }`, becomes
	// `if (!PlayerBridge.UpdateAll(ref num, ref num2)) { <the loop, unchanged> }`. The hook runs the native walk only when
	// PLAYER_UPDATE_ALL=1 and PLAYER_LIVE=1 (PlayerUpdateAll.cs); the default is the unchanged loop. Re-running reports zero edits.
	private static int RewritePlayerUpdateAll(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		_ = texts;
		var outputs = new List<(string Path, string Text)>();
		int edits = GuardPlayerUpdateLoop(trees, outputs, "player-update-all", out bool failed);
		if (failed) return 4;
		if (apply) foreach (var (path, text) in outputs) File.WriteAllText(path, text);
		Console.WriteLine("player-update-all " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + outputs.Count + " file(s)");
		return 0;
	}

	private static int GuardPlayerUpdateLoop(List<SyntaxTree> trees, List<(string Path, string Text)> outputs, string tag, out bool failed)
	{
		failed = false;
		var mainTree = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Main.cs")).ToList();
		if (mainTree.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/Main.cs; nothing written"); failed = true; return 0; }
		var mainRoot = mainTree[0].GetRoot();
		var method = mainRoot.DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "UpdateWorld_Players" && m.ParameterList.Parameters.Count == 0);
		if (method?.Body == null) { Console.Error.WriteLine(tag + ": Main.UpdateWorld_Players not found; nothing written"); failed = true; return 0; }
		const string call = "global::Terraria.PortDiag.PlayerBridge.UpdateAll(ref num, ref num2)";
		if (method.Body.ToFullString().Contains(call, StringComparison.Ordinal)) return 0;
		var loop = method.Body.Statements.OfType<ForStatementSyntax>().SingleOrDefault(f => f.Statement.ToString().Contains("player[i].Update(i)", StringComparison.Ordinal));
		if (loop == null) { Console.Error.WriteLine(tag + ": the Update loop of Main.UpdateWorld_Players is missing or divergent; nothing written"); failed = true; return 0; }
		var guarded = SyntaxFactory.IfStatement(SyntaxFactory.ParseExpression("!" + call), SyntaxFactory.Block(loop.WithoutLeadingTrivia())).WithTriviaFrom(loop);
		outputs.Add((mainTree[0].FilePath, mainRoot.ReplaceNode(loop, guarded).ToFullString()));
		return 1;
	}

	// N31-002: `for (int k = 0; k < maxNPCs; k++) { try { npc[k].UpdateNPC(k); .. } catch .. }` in Main.UpdateWorld_NPCs
	// becomes `if (!NpcBridge.UpdateAll(ref anyActiveBossNPC)) { <the loop, unchanged> }`. Zero edits when guarded.
	private static int GuardNpcUpdateLoop(List<SyntaxTree> trees, List<(string Path, string Text)> outputs, string tag, out bool failed)
	{
		failed = false;
		var mainTree = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Main.cs")).ToList();
		if (mainTree.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/Main.cs; nothing written"); failed = true; return 0; }
		var mainRoot = mainTree[0].GetRoot();
		var method = mainRoot.DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "UpdateWorld_NPCs" && m.ParameterList.Parameters.Count == 0);
		if (method?.Body == null) { Console.Error.WriteLine(tag + ": Main.UpdateWorld_NPCs not found; nothing written"); failed = true; return 0; }
		const string call = "global::Terraria.PortDiag.NpcBridge.UpdateAll(ref anyActiveBossNPC)";
		if (method.Body.ToFullString().Contains(call, StringComparison.Ordinal)) return 0;
		var loop = method.Body.Statements.OfType<ForStatementSyntax>().SingleOrDefault(f => f.Statement.ToString().Contains("npc[k].UpdateNPC(k)", StringComparison.Ordinal));
		if (loop == null) { Console.Error.WriteLine(tag + ": the UpdateNPC loop of Main.UpdateWorld_NPCs is missing or divergent; nothing written"); failed = true; return 0; }
		var guarded = SyntaxFactory.IfStatement(SyntaxFactory.ParseExpression("!" + call), SyntaxFactory.Block(loop.WithoutLeadingTrivia())).WithTriviaFrom(loop);
		outputs.Add((mainTree[0].FilePath, mainRoot.ReplaceNode(loop, guarded).ToFullString()));
		return 1;
	}

	// Plan 58, N32-002: the player module's hooks. Every entry method of Player in the table below becomes a wrapper that
	// calls PlayerBridge.<Hook>(this, PlayerEntry.<Entry>, args.., <Name>CSharp); the body moves unchanged to the private
	// <Name>CSharp (the npc-unit-boundaries pattern). Before that, Update's local-input block
	// `if (i == Main.myPlayer && !isControlledByFilm) { ResetControls(); .. }` moves unchanged into a new method
	// `private void Update_ReadInput(int i)` and Update calls it in its place: the block declares and reads only its own
	// locals (checked here: it may not use a local of Update), so this is a pure extraction, and the native Update body can
	// CALL it. Re-running reports zero edits.
	private sealed class PlayerUnitHook
	{
		internal string Name, Hook, Entry; internal string[] Params; internal bool Returns;
		internal PlayerUnitHook(string name, string[] parameters, bool returns, string hook, string entry)
		{ Name = name; Params = parameters; Returns = returns; Hook = hook; Entry = entry; }
		internal string Call()
		{
			var args = new List<string> { "this", "global::Terraria.PortDiag.PlayerEntry." + Entry };
			args.AddRange(Params);
			args.Add(Name + "CSharp");
			return "global::Terraria.PortDiag.PlayerBridge." + Hook + "(" + string.Join(",", args) + ")";
		}
	}

	private static readonly PlayerUnitHook[] PlayerUnitHooks =
	{
		new PlayerUnitHook("Update", new[] { "i" }, false, "RunVoidInt", "Update"),
		new PlayerUnitHook("HorizontalMovement", new string[0], false, "RunVoid", "HorizontalMovement"),
		new PlayerUnitHook("CanBePushedByWind", new string[0], true, "RunRetBool", "CanBePushedByWind"),
		new PlayerUnitHook("TryUsingDiggerCart", new string[0], false, "RunVoid", "TryUsingDiggerCart"),
		new PlayerUnitHook("MowTheLawn", new string[0], false, "RunVoid", "MowTheLawn"),
		new PlayerUnitHook("MowGrassTile", new[] { "thePos" }, false, "RunVoidVector", "MowGrassTile"),
		new PlayerUnitHook("JumpMovement", new string[0], false, "RunVoid", "JumpMovement"),
		new PlayerUnitHook("UpdateJumpHeight", new string[0], false, "RunVoid", "UpdateJumpHeight"),
		new PlayerUnitHook("RefreshDoubleJumps", new string[0], false, "RunVoid", "RefreshDoubleJumps"),
		new PlayerUnitHook("CancelAllJumpVisualEffects", new[] { "includeDownDash" }, false, "RunVoidBool", "CancelJumpVisuals"),
		new PlayerUnitHook("DashMovement", new string[0], false, "RunVoid", "DashMovement"),
		new PlayerUnitHook("WingMovement", new string[0], false, "RunVoid", "WingMovement"),
		new PlayerUnitHook("WingAirLogicTweaks", new string[0], false, "RunVoid", "WingAirLogicTweaks"),
		new PlayerUnitHook("CarpetMovement", new string[0], false, "RunVoid", "CarpetMovement"),
		new PlayerUnitHook("WallClimbMovement", new string[0], false, "RunVoid", "WallClimbMovement"),
		new PlayerUnitHook("WallslideMovement", new string[0], false, "RunVoid", "WallslideMovement"),
		new PlayerUnitHook("RollerSkateMovement", new string[0], false, "RunVoid", "RollerSkateMovement"),
		new PlayerUnitHook("GrappleMovement", new string[0], false, "RunVoid", "GrappleMovement"),
		new PlayerUnitHook("StickyMovement", new string[0], false, "RunVoid", "StickyMovement"),
		new PlayerUnitHook("FindPulley", new string[0], false, "RunVoid", "FindPulley"),
		new PlayerUnitHook("CanMoveForwardOnRope", new[] { "dir", "x", "y" }, true, "RunRetBoolInt3", "CanMoveForwardOnRope"),
		new PlayerUnitHook("DoQueenSlimeHookTeleport", new[] { "targetPosition" }, false, "RunVoidVector", "QueenSlimeHookTeleport"),
		new PlayerUnitHook("WetCollision", new[] { "fallThrough", "ignorePlats", "movementSpeed" }, false, "RunVoidBool2Float", "WetCollision"),
		new PlayerUnitHook("DryCollision", new[] { "fallThrough", "ignorePlats" }, false, "RunVoidBool2", "DryCollision"),
		new PlayerUnitHook("SlopingCollision", new[] { "fallThrough", "ignorePlats" }, false, "RunVoidBool2", "SlopingCollision"),
		new PlayerUnitHook("SlopeDownMovement", new string[0], false, "RunVoid", "SlopeDownMovement"),
		new PlayerUnitHook("TryFloatingInFluid", new string[0], false, "RunVoid", "TryFloatingInFluid"),
		new PlayerUnitHook("CheckDrowning", new string[0], false, "RunVoid", "CheckDrowning"),
		new PlayerUnitHook("TryToShimmerUnstuck", new string[0], false, "RunVoid", "TryToShimmerUnstuck"),
		new PlayerUnitHook("ShimmerUnstuck", new string[0], false, "RunVoid", "ShimmerUnstuck"),
		new PlayerUnitHook("UpdateTouchingTiles", new string[0], false, "RunVoid", "UpdateTouchingTiles"),
		new PlayerUnitHook("TryBouncingBlocks", new[] { "Falling" }, false, "RunVoidBool", "TryBouncingBlocks"),
		new PlayerUnitHook("CheckCrackedBrickBreak", new string[0], false, "RunVoid", "CheckCrackedBrickBreak"),
		new PlayerUnitHook("CheckIceBreak", new string[0], false, "RunVoid", "CheckIceBreak"),
		new PlayerUnitHook("ApplyTouchDamage", new[] { "tileId", "x", "y" }, false, "RunVoidInt3", "ApplyTouchDamage"),
		new PlayerUnitHook("BordersMovement", new string[0], false, "RunVoid", "BordersMovement"),
		new PlayerUnitHook("TryLandingOnDetonator", new string[0], false, "RunVoid", "TryLandingOnDetonator"),
		new PlayerUnitHook("UpdateNetOffset", new[] { "fallThrough", "ignorePlats" }, false, "RunVoidBool2", "UpdateNetOffset"),
		new PlayerUnitHook("ResizeHitbox", new string[0], false, "RunVoid", "ResizeHitbox"),
		new PlayerUnitHook("UpdateControlHolds", new string[0], false, "RunVoid", "UpdateControlHolds"),
		new PlayerUnitHook("FloorVisuals", new[] { "Falling" }, false, "RunVoidBool", "FloorVisuals"),
		new PlayerUnitHook("ResetFloorFlags", new string[0], false, "RunVoid", "ResetFloorFlags"),
		// ABI 33: ItemCheckWrapped keeps an int hook (bracketed by the census scope); the other item entries are below.
		new PlayerUnitHook("ItemCheckWrapped", new[] { "i" }, false, "RunItemCheckWrapped", "ItemCheckWrapped"),
	};

	// ABI 33 (plans/58, N33-001): the ItemCheck family's entries, and (ABI 34) the buff / equipment / regen entries. Each becomes a wrapper generated from its parameter types
	// (csharp/common/PortDiag/PlayerItems.cs, "the argument rule"):
	//   if (PlayerBridge.Wants(this, PlayerEntry.X)) { PlayerArgs a = default; a.<pack each input>;
	//     if (PlayerBridge.RunEntry(this, PlayerEntry.X, ref a)) { <read the return value and each ref/out back>; return; } }
	//   <XCSharp(args)>;
	// so the managed body runs unchanged whenever the native path is off, not admitted or fails. (name, parameter count,
	// PlayerEntry constant); the parameter names are read from the method.
	private sealed class PlayerItemHook
	{
		internal string Name, Entry; internal int Params;
		/// ABI 35: the bool parameters travel as one int (bit k = the k-th bool parameter), one slot in the 7-slot rule.
		internal bool PackBools;
		internal PlayerItemHook(string name, int parameters, string entry) { Name = name; Params = parameters; Entry = entry; }
		internal string Marker() => "global::Terraria.PortDiag.PlayerBridge.RunEntry(this, global::Terraria.PortDiag.PlayerEntry." + Entry + ",";
	}

	private static readonly PlayerItemHook[] PlayerItemHooks =
	{
		new PlayerItemHook("ItemCheck", 0, "ItemCheck"),
		new PlayerItemHook("ItemCheck_HandleMount", 0, "HandleMount"),
		new PlayerItemHook("ItemCheck_AutoReuseLogic", 1, "AutoReuseLogic"),
		new PlayerItemHook("ItemCheck_HackHoldStyles", 1, "HackHoldStyles"),
		new PlayerItemHook("TryAllowingItemReuse", 1, "TryAllowingItemReuse"),
		new PlayerItemHook("ApplyReuseDelay", 0, "ApplyReuseDelay"),
		new PlayerItemHook("ItemCheck_StartActualUse", 1, "StartActualUse"),
		new PlayerItemHook("AnimatePlayerAndGetItemFrame", 2, "AnimateAndGetItemFrame"),
		new PlayerItemHook("ItemCheck_ManageRightClickFeatures", 0, "ManageRightClickFeatures"),
		new PlayerItemHook("TryTogglingShield", 1, "TryTogglingShield"),
		new PlayerItemHook("ChangeDir", 1, "ChangeDir"),
		new PlayerItemHook("StartChanneling", 1, "StartChannelingItem"),
		new PlayerItemHook("TryUpdateChannel", 1, "TryUpdateChannel"),
		new PlayerItemHook("TryCancelChannel", 1, "TryCancelChannel"),
		new PlayerItemHook("TryUsingFoxsparksAbility", 1, "TryUsingFoxsparksAbility"),
		new PlayerItemHook("ItemCheck_TryStartUse", 2, "TryStartUse"),
		new PlayerItemHook("ItemCheck_CanUse", 2, "CanUse"),
		new PlayerItemHook("CheckMana", 3, "CheckMana"),
		new PlayerItemHook("ItemCheck_ApplyManaRegenDelay", 1, "ApplyManaRegenDelay"),
		new PlayerItemHook("ApplyPotionDelay", 1, "ApplyPotionDelay"),
		new PlayerItemHook("ApplyLifeAndOrMana", 1, "ApplyLifeAndOrMana"),
		new PlayerItemHook("GetWeaponKnockback", 2, "GetWeaponKnockback"),
		new PlayerItemHook("GetWeaponCrit", 1, "GetWeaponCrit"),
		new PlayerItemHook("GetWeaponDamage", 1, "GetWeaponDamage"),
		new PlayerItemHook("HasAmmo", 2, "HasAmmo"),
		new PlayerItemHook("PickAmmo", 8, "PickAmmo"),
		new PlayerItemHook("PayDD2CrystalsBeforeUse", 1, "PayDd2CrystalsBeforeUse"),
		new PlayerItemHook("SummonItemCheck", 1, "SummonItemCheck"),
		new PlayerItemHook("TryApplyManaHeat", 2, "TryApplyManaHeat"),
		new PlayerItemHook("GetSlowMagicUseTime", 1, "GetSlowMagicUseTime"),
		new PlayerItemHook("ItemCheck_ApplyUseStyle", 3, "ApplyUseStyle"),
		new PlayerItemHook("ItemCheck_ApplyHoldStyle", 3, "ApplyHoldStyle"),
		new PlayerItemHook("ApplyItemPositionOffsetFromMount", 1, "ApplyItemPositionOffsetFromMount"),
		new PlayerItemHook("ApplyHeadOffsetFromMount", 1, "ApplyHeadOffsetFromMount"),
		new PlayerItemHook("GetAdjustedItemScale", 1, "GetAdjustedItemScale"),
		new PlayerItemHook("ApplyRangeCompensation", 3, "ApplyRangeCompensation"),
		new PlayerItemHook("CanVisuallyHoldItem", 1, "CanVisuallyHoldItem"),
		new PlayerItemHook("FlipItemLocationAndRotationForGravity", 0, "FlipItemLocationForGravity"),
		new PlayerItemHook("GetArmPosition", 0, "GetArmPosition"),
		new PlayerItemHook("ItemCheck_GetMeleeHitbox", 4, "GetMeleeHitbox"),
		new PlayerItemHook("ItemCheck_MeleeHitNPCs", 4, "MeleeHitNpcs"),
		new PlayerItemHook("ItemCheck_MeleeHitPVP", 4, "MeleeHitPvp"),
		new PlayerItemHook("ProcessHitAgainstNPC", 5, "ProcessHitAgainstNpc"),
		new PlayerItemHook("ItemCheck_EmitHammushProjectiles", 4, "EmitHammushProjectiles"),
		new PlayerItemHook("ItemCheck_CatchCritters", 2, "CatchCritters"),
		new PlayerItemHook("ResetMeleeHitCooldowns", 0, "ResetMeleeHitCooldowns"),
		new PlayerItemHook("UpdateMeleeHitCooldowns", 0, "UpdateMeleeHitCooldowns"),
		new PlayerItemHook("ApplyAttackCooldown", 0, "ApplyAttackCooldown"),
		new PlayerItemHook("CanHitNPCWithMeleeHit", 1, "CanHitNpcWithMeleeHit"),
		new PlayerItemHook("SetMeleeHitCooldown", 2, "SetMeleeHitCooldown"),
		new PlayerItemHook("TakeDamageFromJellyfish", 1, "TakeDamageFromJellyfish"),
		new PlayerItemHook("HasNPCBannerBuff", 1, "HasNpcBannerBuff"),
		new PlayerItemHook("ItemCheck_Shoot", 4, "Shoot"),
		new PlayerItemHook("SilentlyShootItem", 1, "SilentlyShootItem"),
		new PlayerItemHook("FindSentryRestingSpot", 4, "FindSentryRestingSpot"),
		new PlayerItemHook("LimitPointToPlayerReachableArea", 1, "LimitPointToReachableArea"),
		new PlayerItemHook("GetFarthestSpawnPositionOnLine", 3, "GetFarthestSpawnPositionOnLine"),
		new PlayerItemHook("PackGemStaffFeatures", 1, "PackGemStaffFeatures"),
		new PlayerItemHook("DestroyOldestProximityMinesOverMinesCap", 1, "DestroyOldestProximityMines"),
		new PlayerItemHook("FindSharpTearsSpot", 1, "FindSharpTearsSpot"),
		new PlayerItemHook("ItemCheck_MinionAltFeatureUse", 2, "MinionAltFeatureUse"),
		new PlayerItemHook("ItemCheck_TurretAltFeatureUse", 2, "TurretAltFeatureUse"),
		new PlayerItemHook("TryPlacingAGolfBallNearANearbyTee", 1, "TryPlacingGolfBallNearTee"),
		new PlayerItemHook("GetPreferredGolfBallToUse", 1, "GetPreferredGolfBallToUse"),
		new PlayerItemHook("GetZenithTarget", 3, "GetZenithTarget"),
		new PlayerItemHook("ItemCheck_UseMiningTools", 1, "UseMiningTools"),
		new PlayerItemHook("PickTile", 4, "PickTile"),
		new PlayerItemHook("PickWall", 3, "PickWall"),
		new PlayerItemHook("GetOtherPlayersPickTile", 3, "GetOtherPlayersPickTile"),
		new PlayerItemHook("HasEnoughPickPowerToHurtTile", 2, "HasEnoughPickPowerToHurtTile"),
		new PlayerItemHook("IsTargetTileInItemRange", 1, "IsTargetTileInItemRange"),
		new PlayerItemHook("isNearFairy", 0, "IsNearFairy"),
		new PlayerItemHook("isNearNPC", 2, "IsNearNpc"),
		new PlayerItemHook("ItemCheck_UseLawnMower", 1, "UseLawnMower"),
		new PlayerItemHook("ItemCheck_TryDestroyingDrones", 1, "TryDestroyingDrones"),
		new PlayerItemHook("ItemCheck_UseTeleportRod", 1, "UseTeleportRod"),
		new PlayerItemHook("TryReplantingHerbs", 1, "TryReplantingHerbs"),
		new PlayerItemHook("ClearMiningCacheAt", 3, "ClearMiningCacheAt"),
		new PlayerItemHook("GetTargetTileWithReverseGravity", 2, "GetTargetTileWithReverseGravity"),
		new PlayerItemHook("PlaceThing", 2, "PlaceThing"),
		new PlayerItemHook("UpdatePlacementPreview", 1, "UpdatePlacementPreview"),
		new PlayerItemHook("BiomeTorchPlaceStyle", 3, "BiomeTorchPlaceStyle"),
		new PlayerItemHook("BiomeTorchHoldStyle", 1, "BiomeTorchHoldStyle"),
		new PlayerItemHook("BiomeCampfirePlaceStyle", 2, "BiomeCampfirePlaceStyle"),
		new PlayerItemHook("BiomeCampfireHoldStyle", 1, "BiomeCampfireHoldStyle"),
		new PlayerItemHook("TorchGodsFlavor", 0, "TorchGodsFlavor"),
		new PlayerItemHook("PlaceThing_Tiles_PlaceIt_ConsumeFlexibleWandMaterial", 0, "ConsumeFlexibleWandMaterial"),
		new PlayerItemHook("GetPlacementPreviewOpacity", 0, "GetPlacementPreviewOpacity"),
		new PlayerItemHook("PlaceThing_Walls", 0, "PlaceWalls"),
		new PlayerItemHook("PlaceThing_LockChest", 0, "PlaceLockChest"),
		new PlayerItemHook("PlaceThing_ItemInExtractinator", 1, "PlaceItemInExtractinator"),
		new PlayerItemHook("PlaceThing_XMasTreeTops", 0, "PlaceXMasTreeTops"),
		new PlayerItemHook("PlaceThing_CannonBall", 0, "PlaceCannonBall"),
		new PlayerItemHook("PlaceThing_PaintScraper", 0, "PlacePaintScraper"),
		new PlayerItemHook("PlaceThing_PaintRoller", 0, "PlacePaintRoller"),
		new PlayerItemHook("PlaceThing_Paintbrush", 0, "PlacePaintbrush"),
		new PlayerItemHook("PlaceThing_Tiles_BlockPlacementForAssortedThings", 1, "BlockPlacementForAssortedThings"),
		new PlayerItemHook("PlaceThing_Tiles_CheckRopeUsability", 1, "CheckRopeUsability"),
		new PlayerItemHook("PlaceThing_Tiles_CheckWandUsability", 1, "CheckWandUsability"),
		new PlayerItemHook("PlaceThing_Tiles_CheckFlexibleWand", 1, "CheckFlexibleWand"),
		new PlayerItemHook("PlaceThing_Tiles_CheckGamepadTorchUsability", 1, "CheckGamepadTorchUsability"),
		new PlayerItemHook("TryPainting", 4, "TryPainting"),
		new PlayerItemHook("ShootFromCannon", 2, "ShootFromCannon"),
		new PlayerItemHook("ItemCheck_UseBuckets", 1, "UseBuckets"),
		new PlayerItemHook("ItemCheck_UseWiringTools", 1, "UseWiringTools"),
		new PlayerItemHook("CanDoWireStuffHere", 2, "CanDoWireStuffHere"),
		new PlayerItemHook("ItemCheck_PullFishingBobbers", 1, "PullFishingBobbers"),
		new PlayerItemHook("ItemCheck_ReleaseCritter", 1, "ReleaseCritter"),
		new PlayerItemHook("Fishing_GetBait", 2, "FishingGetBait"),
		new PlayerItemHook("PutItemInInventoryFromItemUsage", 1, "PutItemInInventoryFromItemUsage"),
		new PlayerItemHook("HorsemansBlade_SpawnPumpkin", 3, "HorsemansBladeSpawnPumpkin"),
		new PlayerItemHook("ItemCheck_OwnerOnlyCode", 4, "OwnerOnlyCode"),
		new PlayerItemHook("ItemCheck_ApplyPetBuffs", 1, "ApplyPetBuffs"),
		new PlayerItemHook("FreeUpPetsAndMinions", 1, "FreeUpPetsAndMinions"),
		new PlayerItemHook("ItemCheck_UseBossSpawners", 2, "UseBossSpawners"),
		new PlayerItemHook("ItemCheck_UseEventItems", 1, "UseEventItems"),
		// ABI 34 (plans/58, N34-001): buffs, equipment, set bonuses, luck, regen. Same generated wrappers; the item table these
		// entries get (0, 61 or 101 rows) is Rust's choice (trs_player_item_rows).
		new PlayerItemHook("UpdateBuffs", 1, "UpdateBuffs"),
		new PlayerItemHook("AddBuff", 3, "AddBuff"),
		new PlayerItemHook("DelBuff", 1, "DelBuff"),
		new PlayerItemHook("ClearBuff", 1, "ClearBuff"),
		new PlayerItemHook("FindBuffIndex", 1, "FindBuffIndex"),
		new PlayerItemHook("CountBuffs", 0, "CountBuffs"),
		new PlayerItemHook("UpdateHungerBuffs", 0, "UpdateHungerBuffs"),
		new PlayerItemHook("TryToResetHungerToNeutral", 0, "TryToResetHungerToNeutral"),
		new PlayerItemHook("UpdateStarvingState", 1, "UpdateStarvingState"),
		new PlayerItemHook("UpdateProjectileCaches", 1, "UpdateProjectileCaches"),
		new PlayerItemHook("ResetProjectileCaches", 0, "ResetProjectileCaches"),
		new PlayerItemHook("UpdateImmunity", 0, "UpdateImmunity"),
		new PlayerItemHook("AdjustRemainingPotionSickness", 0, "AdjustRemainingPotionSickness"),
		new PlayerItemHook("UpdateAbigailStatus", 0, "UpdateAbigailStatus"),
		new PlayerItemHook("UpdateStormTigerStatus", 0, "UpdateStormTigerStatus"),
		new PlayerItemHook("ResetEffects", 0, "ResetEffects"),
		new PlayerItemHook("UpdatePermanentBoosters", 0, "UpdatePermanentBoosters"),
		new PlayerItemHook("UpdateEquips", 1, "UpdateEquips"),
		new PlayerItemHook("GrantPrefixBenefits", 1, "GrantPrefixBenefits"),
		new PlayerItemHook("ApplyEquipVanity", 2, "ApplyEquipVanity"),
		new PlayerItemHook("IsItemSlotUnlockedAndUsable", 1, "IsItemSlotUnlockedAndUsable"),
		new PlayerItemHook("RefreshInfoAccsFromItemType", 1, "RefreshInfoAccsFromItemType"),
		new PlayerItemHook("RefreshMechanicalAccsFromItemType", 1, "RefreshMechanicalAccsFromItemType"),
		new PlayerItemHook("RefreshAutoKitingFromItemTypeAndSlot", 2, "RefreshAutoKitingFromItemTypeAndSlot"),
		new PlayerItemHook("RefreshInfoAccsFromTeamPlayers", 0, "RefreshInfoAccsFromTeamPlayers"),
		new PlayerItemHook("CanUseStressBall", 0, "CanUseStressBall"),
		new PlayerItemHook("SpawnHallucination", 1, "SpawnHallucination"),
		new PlayerItemHook("GrantArmorBenefits", 1, "GrantArmorBenefits"),
		new PlayerItemHook("ApplyEquipFunctional", 2, "ApplyEquipFunctional"),
		new PlayerItemHook("UpdateArmorSets", 1, "UpdateArmorSets"),
		new PlayerItemHook("Update_TimerCrit", 0, "UpdateTimerCrit"),
		new PlayerItemHook("Update_SnappingStone", 0, "UpdateSnappingStone"),
		new PlayerItemHook("Update_SnakeBand", 0, "UpdateSnakeBand"),
		new PlayerItemHook("Update_AmmoCycler", 0, "UpdateAmmoCycler"),
		new PlayerItemHook("Update_SentryBackpack", 0, "UpdateSentryBackpack"),
		new PlayerItemHook("Update_HarpyCharm", 0, "UpdateHarpyCharm"),
		new PlayerItemHook("UpdateMaxTurrets", 0, "UpdateMaxTurrets"),
		new PlayerItemHook("CapAttackSpeeds", 0, "CapAttackSpeeds"),
		new PlayerItemHook("UpdateLuck", 0, "UpdateLuck"),
		new PlayerItemHook("UpdateLuckFactors", 0, "UpdateLuckFactors"),
		new PlayerItemHook("RecalculateLuck", 0, "RecalculateLuck"),
		new PlayerItemHook("RollLuck", 1, "RollLuck"),
		new PlayerItemHook("RollBadLuck", 1, "RollBadLuck"),
		new PlayerItemHook("RollOnlyBadLuck", 1, "RollOnlyBadLuck"),
		new PlayerItemHook("RollBadLuckExtreme", 1, "RollBadLuckExtreme"),
		new PlayerItemHook("RollOnlyBadLuckExtreme", 1, "RollOnlyBadLuckExtreme"),
		new PlayerItemHook("AddCoinLuck", 2, "AddCoinLuck"),
		new PlayerItemHook("UpdateSunScorch", 0, "UpdateSunScorch"),
		new PlayerItemHook("UpdateBiomes", 0, "UpdateBiomes"),
		new PlayerItemHook("UpdateLifeRegen", 0, "UpdateLifeRegen"),
		new PlayerItemHook("UpdateManaRegen", 0, "UpdateManaRegen"),
		new PlayerItemHook("ApplyManaRegenerationDelay", 0, "ApplyManaRegenerationDelay"),
		new PlayerItemHook("HurtLifeRegen", 1, "HurtLifeRegen"),
		// ABI 35 (units 37..42). The static spawn helpers (Spawn_ForceClearArea, CheckSpawn, CheckSpawn_Internal) have no
		// hook yet: a static method has no player for the pump (decided with unit 39).
		new PlayerItemHook("Hurt", 8, "Hurt") { PackBools = true },
		new PlayerItemHook("KillMe", 4, "KillMe"),
		new PlayerItemHook("KillMeForGood", 0, "KillMeForGood"),
		new PlayerItemHook("KillMe_DustExplosion", 2, "KillMeDustExplosion"),
		new PlayerItemHook("ShadowDodge", 0, "ShadowDodge"),
		new PlayerItemHook("BrainOfConfusionDodge", 0, "BrainOfConfusionDodge"),
		new PlayerItemHook("NinjaDodge", 0, "NinjaDodge"),
		new PlayerItemHook("UpdateDead", 0, "UpdateDead"),
		new PlayerItemHook("Ghost", 0, "Ghost"),
		new PlayerItemHook("SetOrRequestSpectating", 1, "SetOrRequestSpectating"),
		new PlayerItemHook("Spawn", 1, "Spawn"),
		new PlayerItemHook("Spawn_SetPositionAtWorldSpawn", 0, "SpawnSetPositionAtWorldSpawn"),
		new PlayerItemHook("Spawn_SetPosition", 2, "SpawnSetPosition"),
		new PlayerItemHook("Spawn_SetPositionAtTeamSpawn", 1, "SpawnSetPositionAtTeamSpawn"),
		new PlayerItemHook("FindSpawn", 0, "FindSpawn"),
		new PlayerItemHook("RemoveSpawn", 0, "RemoveSpawn"),
		new PlayerItemHook("ChangeSpawn", 2, "ChangeSpawn"),
		new PlayerItemHook("Teleport", 3, "Teleport"),
		new PlayerItemHook("MagicConch", 0, "MagicConch"),
		new PlayerItemHook("Shellphone_Spawn", 0, "ShellphoneSpawn"),
		new PlayerItemHook("DemonConch", 0, "DemonConch"),
		new PlayerItemHook("TeleportationPotion", 0, "TeleportationPotion"),
		new PlayerItemHook("StatusFromNPC", 1, "StatusFromNpc"),
		new PlayerItemHook("StatusToNPC", 2, "StatusToNpc"),
		new PlayerItemHook("StatusToPlayerPvP", 2, "StatusToPlayerPvP"),
		new PlayerItemHook("OnHit", 3, "OnHit"),
		new PlayerItemHook("CollideWithNPCs", 6, "CollideWithNpcs"),
		new PlayerItemHook("ApplyDamageToNPC", 8, "ApplyDamageToNpcByIdentifier"),
		new PlayerItemHook("ApplyDamageToNPC", 6, "ApplyDamageToNpc"),
		new PlayerItemHook("GiveImmuneTimeForCollisionAttack", 1, "GiveImmuneTimeForCollisionAttack"),
		new PlayerItemHook("CanNPCBeHitByPlayerOrPlayerProjectile", 2, "CanNpcBeHitByPlayerOrPlayerProjectile"),
		// Plan 72 10b-8 part 1 (unit 58 frame): the visual methods of the player's update.
		new PlayerItemHook("WingFrame", 1, "WingFrame"),
		new PlayerItemHook("PlayerFrame", 0, "PlayerFrame"),
		// Plan 72 10b-8 part 3 (unit 59 visuals).
		new PlayerItemHook("RocketBootVisuals", 0, "RocketBootVisuals"),
		new PlayerItemHook("WingAirVisuals", 0, "WingAirVisuals"),
		new PlayerItemHook("UpdateArmorLights", 0, "UpdateArmorLights"),
		new PlayerItemHook("Yoraiz0rEye", 0, "Yoraiz0rEye"),
		new PlayerItemHook("UpdateHairDyeDust", 0, "UpdateHairDyeDust"),
		new PlayerItemHook("UpdateParticles", 0, "UpdateParticles"),
		new PlayerItemHook("UpdateAdvancedShadows", 0, "UpdateAdvancedShadows"),
		new PlayerItemHook("UpdateSocialShadow", 0, "UpdateSocialShadow"),
		new PlayerItemHook("DoDeadCellsBeheadedParticles", 0, "DeadCellsBeheaded"),
		new PlayerItemHook("ResetVisibleAccessories", 0, "ResetVisibleAccessories"),
		// Plan 72 10b-8 (unit 60 quick).
		new PlayerItemHook("QuickBuff", 0, "QuickBuff"),
		new PlayerItemHook("QuickMount", 0, "QuickMount"),
		// Plan 72 10b-8 part 4 (unit 61 misc).
		new PlayerItemHook("QuickGrapple", 0, "QuickGrapple"),
		new PlayerItemHook("WOFTongue", 0, "WOFTongue"),
		new PlayerItemHook("PurgeDD2EnergyCrystals", 0, "PurgeDD2EnergyCrystals"),
		new PlayerItemHook("GrabItems", 1, "GrabItems"),
		// Plan 72 10b-8 part 5 (a) stop 2.
		new PlayerItemHook("UpdatePortableStoolUsage", 0, "UpdatePortableStoolUsage"),
		new PlayerItemHook("TryPortalJumping", 0, "TryPortalJumping"),
		new PlayerItemHook("UpdatePetLight", 1, "UpdatePetLight"),
		new PlayerItemHook("UpdateMinionTarget", 0, "UpdateMinionTarget"),
		new PlayerItemHook("UpdateDyes", 0, "UpdateDyes"),
		new PlayerItemHook("UpdatePet", 1, "UpdatePet"),
		new PlayerItemHook("RemoveAllGrapplingHooks", 0, "RemoveAllGrapplingHooks"),
		// Plan 72 10b-8 part 5 (a): the misc counter and the consume check (both native, no services).
		new PlayerItemHook("UpdateMiscCounter", 0, "UpdateMiscCounter"),
		new PlayerItemHook("CanConsumeConsumableItem", 1, "CanConsumeConsumableItem"),
		// Plan 72 10b-8 part 5 (a) stop 1: the boots' visual flags (one Item row).
		new PlayerItemHook("UpdateBootVisualEffects", 1, "UpdateBootVisualEffects"),
	};

	// The argument rule by declared type: (pack statement, read-back expression). {0} is the parameter, {1} the args local.
	private static readonly Dictionary<string, (string In, string Out)> PlayerArgRule = new Dictionary<string, (string, string)>
	{
		{ "int", ("{1}.I({0});", "{1}.OutI()") }, { "short", ("{1}.I({0});", "(short){1}.OutI()") }, { "byte", ("{1}.I({0});", "(byte){1}.OutI()") },
		{ "sbyte", ("{1}.I({0});", "(sbyte){1}.OutI()") }, { "ushort", ("{1}.I({0});", "(ushort){1}.OutI()") }, { "bool", ("{1}.B({0});", "{1}.OutB()") },
		{ "float", ("{1}.F({0});", "{1}.OutF()") }, { "double", ("{1}.D({0});", "{1}.OutD()") }, { "Vector2", ("{1}.V({0});", "{1}.OutV()") },
		{ "Point", ("{1}.P({0});", "{1}.OutP()") }, { "Rectangle", ("{1}.R({0});", "{1}.OutR()") }, { "Item", ("{1}.Item(this, {0});", null) },
		{ "NPC", ("{1}.Npc({0});", null) }, { "Projectile", ("{1}.Proj({0});", null) },
		{ "ItemCheckContext", ("{1}.B({0}.SkipItemConsumption);", null) },
		{ "CompositeArmStretchAmount", ("{1}.I((int){0});", "(CompositeArmStretchAmount){1}.OutI()") },
		// ABI 35: object arguments travel as handles (PlayerArgs.Obj, one int); the struct PlayerNPCHitSource as its parts.
		{ "PlayerDeathReason", ("{1}.Obj({0});", null) }, { "Entity", ("{1}.Obj({0});", null) }, { "string", ("{1}.Obj({0});", null) },
		{ "PlayerNPCHitSource", ("{1}.Hit({0});", null) },
		{ "PlayerSpawnContext", ("{1}.I((int){0});", "(PlayerSpawnContext){1}.OutI()") },
	};

	private static string PlayerItemWrapperBody(MethodDeclarationSyntax m, PlayerItemHook h, out string error)
	{
		error = null;
		const string a = "portArgs__";
		string entry = "global::Terraria.PortDiag.PlayerEntry." + h.Entry;
		var pack = new List<string>();
		var back = new List<string>();
		var call = new List<string>();
		string retType = m.ReturnType.ToString().Trim();
		bool returns = retType != "void";
		if (returns && (!PlayerArgRule.TryGetValue(retType, out var rr) || rr.Out == null)) { error = "return type " + retType; return null; }
		// PackBools: the plain bool parameters, in order; one int (bit k = the k-th) at the place of the first.
		var boolNames = h.PackBools ? m.ParameterList.Parameters.Where(q => q.Type.ToString().Trim() == "bool" && q.Modifiers.Count == 0).Select(q => q.Identifier.ValueText).ToList() : new List<string>();
		string boolsPacked = boolNames.Count == 0 ? null : a + ".I(" + string.Join(" | ", boolNames.Select((n, k) => "((" + n + " ? 1 : 0) << " + k + ")")) + ");";
		foreach (var prm in m.ParameterList.Parameters)
		{
			string name = prm.Identifier.ValueText, type = prm.Type.ToString().Trim();
			bool isRef = prm.Modifiers.Any(t => t.IsKind(SyntaxKind.RefKeyword)), isOut = prm.Modifiers.Any(t => t.IsKind(SyntaxKind.OutKeyword));
			if (prm.Modifiers.Any(t => !t.IsKind(SyntaxKind.RefKeyword) && !t.IsKind(SyntaxKind.OutKeyword))) { error = "parameter " + name + " modifier"; return null; }
			if (!PlayerArgRule.TryGetValue(type, out var rule)) { error = "parameter " + name + " type " + type; return null; }
			if (boolNames.Count > 0 && type == "bool" && !isOut && !isRef)
			{
				if (name == boolNames[0]) pack.Add(boolsPacked);
				call.Add(name);
				continue;
			}
			if (!isOut) pack.Add(string.Format(rule.In, name, a));
			if (isRef || isOut)
			{
				if (type == "ItemCheckContext") back.Add(name + ".SkipItemConsumption = " + a + ".OutB();");
				else if (rule.Out == null) { error = "ref/out parameter " + name + " type " + type; return null; }
				else back.Add(name + " = " + string.Format(rule.Out, name, a) + ";");
			}
			call.Add((isRef ? "ref " : isOut ? "out " : "") + name);
		}
		var sb = new System.Text.StringBuilder();
		sb.Append("{\n\t\tif (global::Terraria.PortDiag.PlayerBridge.Wants(this, " + entry + "))\n\t\t{\n");
		sb.Append("\t\t\tglobal::Terraria.PortDiag.PlayerArgs " + a + " = default;\n");
		if (pack.Count > 0) sb.Append("\t\t\t" + string.Join(" ", pack) + "\n");
		sb.Append("\t\t\tif (" + h.Marker() + " ref " + a + "))\n\t\t\t{\n");
		if (returns) sb.Append("\t\t\t\t" + retType + " portRet__ = " + string.Format(PlayerArgRule[retType].Out, "", a) + ";\n");
		foreach (var line in back) sb.Append("\t\t\t\t" + line + "\n");
		sb.Append("\t\t\t\treturn" + (returns ? " portRet__" : "") + ";\n\t\t\t}\n\t\t}\n");
		sb.Append("\t\t" + (returns ? "return " : "") + h.Name + "CSharp(" + string.Join(", ", call) + ");\n\t}");
		return sb.ToString();
	}

	private const string PlayerInputCondition = "i == Main.myPlayer && !isControlledByFilm";

	private static int RewritePlayerUnitBoundaries(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		const string tag = "player-unit-boundaries";
		var matches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Player.cs")).ToList();
		if (matches.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/Player.cs, found " + matches.Count + "; nothing written"); return 4; }
		var tree = matches[0]; var root = tree.GetRoot();
		ClassDeclarationSyntax FindPlayer(SyntaxNode r) => r.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "Player" && c.Parent is not ClassDeclarationSyntax);
		var cls = FindPlayer(root);
		if (cls == null) { Console.Error.WriteLine(tag + ": class Player not found; nothing written"); return 4; }
		int edits = 0;

		// 1. The input block. The Update body is in Update until the wrap below, in UpdateCSharp after it.
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		var readInput = methods.Where(m => m.Identifier.ValueText == "Update_ReadInput").ToList();
		var bodyHolder = methods.SingleOrDefault(m => m.Identifier.ValueText == "UpdateCSharp" && m.ParameterList.Parameters.Count == 1)
			?? methods.SingleOrDefault(m => m.Identifier.ValueText == "Update" && m.ParameterList.Parameters.Count == 1);
		if (bodyHolder?.Body == null) { Console.Error.WriteLine(tag + ": Player.Update(int) not found; nothing written"); return 4; }
		var inputIfs = bodyHolder.Body.Statements.OfType<IfStatementSyntax>().Where(st => Normalize(st.Condition.ToString()) == PlayerInputCondition
			&& st.Statement is BlockSyntax b && b.Statements.Count > 0 && b.Statements[0].ToString().Trim() == "ResetControls();").ToList();
		if (readInput.Count > 1) { Console.Error.WriteLine(tag + ": more than one Update_ReadInput; nothing written"); return 4; }
		if (readInput.Count == 1 && inputIfs.Count != 0) { Console.Error.WriteLine(tag + ": partial transformation of the input block; nothing written"); return 4; }
		if (readInput.Count == 0)
		{
			if (inputIfs.Count != 1) { Console.Error.WriteLine(tag + ": expected one local-input block in Update, found " + inputIfs.Count + "; nothing written"); return 4; }
			var block = inputIfs[0];
			// Pure extraction only: the block may not read a local or parameter of Update other than i.
			var outerLocals = new HashSet<string>(bodyHolder.Body.Statements.TakeWhile(st => st != block).OfType<LocalDeclarationStatementSyntax>().SelectMany(d => d.Declaration.Variables.Select(v => v.Identifier.ValueText)));
			var used = block.DescendantNodes().OfType<IdentifierNameSyntax>().Select(n => n.Identifier.ValueText).Where(outerLocals.Contains).Distinct().ToList();
			var declaredInside = new HashSet<string>(block.DescendantNodes().OfType<VariableDeclaratorSyntax>().Select(v => v.Identifier.ValueText));
			used = used.Where(n => !declaredInside.Contains(n)).ToList();
			if (used.Count > 0) { Console.Error.WriteLine(tag + ": the input block reads Update locals (" + string.Join(", ", used) + "); nothing written"); return 4; }
			if (block.DescendantNodes().OfType<ReturnStatementSyntax>().Any()) { Console.Error.WriteLine(tag + ": the input block returns; nothing written"); return 4; }
			var call = SyntaxFactory.ParseStatement("Update_ReadInput(i);").WithTriviaFrom(block);
			var newHolder = bodyHolder.ReplaceNode(block, call);
			var extracted = SyntaxFactory.ParseMemberDeclaration("private void Update_ReadInput(int i)\n\t{\n\t}\n") as MethodDeclarationSyntax;
			var open = SyntaxFactory.Token(SyntaxKind.OpenBraceToken).WithLeadingTrivia(SyntaxFactory.Whitespace("\t")).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			var close = SyntaxFactory.Token(SyntaxKind.CloseBraceToken).WithLeadingTrivia(SyntaxFactory.Whitespace("\t")).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			var moved = block.WithoutLeadingTrivia().WithLeadingTrivia(SyntaxFactory.Whitespace("\t\t")).WithoutTrailingTrivia().WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			extracted = extracted.WithParameterList(extracted.ParameterList.WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"))).WithBody(SyntaxFactory.Block(open, SyntaxFactory.SingletonList<StatementSyntax>(moved), close))
				.WithLeadingTrivia(SyntaxFactory.EndOfLine("\n"), SyntaxFactory.Whitespace("\t"));
			var rebuiltMembers = new List<MemberDeclarationSyntax>();
			foreach (var member in cls.Members) { if (member == bodyHolder) { rebuiltMembers.Add(newHolder); rebuiltMembers.Add(extracted); } else rebuiltMembers.Add(member); }
			root = root.ReplaceNode(cls, cls.WithMembers(SyntaxFactory.List(rebuiltMembers)));
			cls = FindPlayer(root);
			edits++;
		}

		// 2. The entry wrappers.
		methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		var replacements = new Dictionary<MethodDeclarationSyntax, MethodDeclarationSyntax[]>();
		foreach (var h in PlayerUnitHooks)
		{
			var current = methods.Where(m => m.Identifier.ValueText == h.Name && m.ParameterList.Parameters.Count == h.Params.Length).ToList();
			var renamed = methods.Where(m => m.Identifier.ValueText == h.Name + "CSharp" && m.ParameterList.Parameters.Count == h.Params.Length).ToList();
			if (current.Count != 1 || renamed.Count > 1 || current[0].Body == null) { Console.Error.WriteLine(tag + ": Player." + h.Name + " is not a single bodied method; nothing written"); return 4; }
			var names = current[0].ParameterList.Parameters.Select(p => p.Identifier.ValueText).ToArray();
			if (!names.SequenceEqual(h.Params)) { Console.Error.WriteLine(tag + ": Player." + h.Name + " parameters are (" + string.Join(", ", names) + "), expected (" + string.Join(", ", h.Params) + "); nothing written"); return 4; }
			bool wrapped = current[0].Body.ToFullString().Contains(h.Call(), StringComparison.Ordinal);
			if (wrapped != (renamed.Count == 1)) { Console.Error.WriteLine(tag + ": partial transformation of Player." + h.Name + "; nothing written"); return 4; }
			if (wrapped) continue;
			var statement = SyntaxFactory.ParseStatement((h.Returns ? "return " : "") + h.Call() + ";");
			var wrapper = current[0].WithBody(SyntaxFactory.Block(statement).WithOpenBraceToken(current[0].Body.OpenBraceToken.WithTrailingTrivia())).WithExpressionBody(null).WithSemicolonToken(default).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			var body = MakePrivate(current[0].WithIdentifier(SyntaxFactory.Identifier(current[0].Identifier.LeadingTrivia, h.Name + "CSharp", current[0].Identifier.TrailingTrivia)));
			replacements[current[0]] = new[] { wrapper, body };
		}
		// 3. ABI 33: the item entries (generated wrappers, PlayerItemWrapperBody).
		foreach (var h in PlayerItemHooks)
		{
			var current = methods.Where(m => m.Identifier.ValueText == h.Name && m.ParameterList.Parameters.Count == h.Params).ToList();
			var renamed = methods.Where(m => m.Identifier.ValueText == h.Name + "CSharp" && m.ParameterList.Parameters.Count == h.Params).ToList();
			if (current.Count != 1 || renamed.Count > 1 || current[0].Body == null) { Console.Error.WriteLine(tag + ": Player." + h.Name + "/" + h.Params + " is not a single bodied method; nothing written"); return 4; }
			if (current[0].Modifiers.Any(t => t.IsKind(SyntaxKind.StaticKeyword))) { Console.Error.WriteLine(tag + ": Player." + h.Name + " is static; nothing written"); return 4; }
			bool wrapped = current[0].Body.ToFullString().Contains(h.Marker(), StringComparison.Ordinal);
			if (wrapped != (renamed.Count == 1)) { Console.Error.WriteLine(tag + ": partial transformation of Player." + h.Name + "; nothing written"); return 4; }
			if (wrapped) continue;
			string text = PlayerItemWrapperBody(current[0], h, out string error);
			if (text == null) { Console.Error.WriteLine(tag + ": Player." + h.Name + " is outside the argument rule (" + error + "); nothing written"); return 4; }
			var block = SyntaxFactory.ParseStatement(text) as BlockSyntax;
			if (block == null) { Console.Error.WriteLine(tag + ": wrapper of Player." + h.Name + " does not parse; nothing written"); return 4; }
			var wrapper = current[0].WithBody(block.WithOpenBraceToken(block.OpenBraceToken.WithLeadingTrivia(current[0].Body.OpenBraceToken.LeadingTrivia))).WithExpressionBody(null).WithSemicolonToken(default).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			var body = MakePrivate(current[0].WithIdentifier(SyntaxFactory.Identifier(current[0].Identifier.LeadingTrivia, h.Name + "CSharp", current[0].Identifier.TrailingTrivia)));
			replacements[current[0]] = new[] { wrapper, body };
		}
		// 4. Plan 72 10b-8 part 5 (b): the nested struct SelectedItemState. Its four int fields become internal (the record packs them) and
		// Update() / Select(int) become wrappers over the native entries (PlayerBridge.TrySelected); the pristine bodies move, private, to
		// UpdateCSharp / SelectCSharp. Fixed point on rerun.
		StructDeclarationSyntax oldSel = cls.Members.OfType<StructDeclarationSyntax>().SingleOrDefault(st => st.Identifier.ValueText == "SelectedItemState");
		StructDeclarationSyntax newSel = null;
		if (oldSel != null)
		{
			var selMembers = new List<MemberDeclarationSyntax>();
			bool selChanged = false;
			foreach (var member in oldSel.Members)
			{
				if (member is FieldDeclarationSyntax fd && fd.Declaration.Variables.Count == 1 && new[] { "selected", "hotbar", "buffered", "overridden" }.Contains(fd.Declaration.Variables[0].Identifier.ValueText) && fd.Modifiers.Any(t => t.IsKind(SyntaxKind.PrivateKeyword)))
				{
					var tok = fd.Modifiers.First(t => t.IsKind(SyntaxKind.PrivateKeyword));
					selMembers.Add(fd.WithModifiers(fd.Modifiers.Replace(tok, SyntaxFactory.Token(tok.LeadingTrivia, SyntaxKind.InternalKeyword, tok.TrailingTrivia))));
					selChanged = true; continue;
				}
				if (member is MethodDeclarationSyntax md && md.Body != null && ((md.Identifier.ValueText == "Update" && md.ParameterList.Parameters.Count == 0) || (md.Identifier.ValueText == "Select" && md.ParameterList.Parameters.Count == 1)) && !md.Body.ToFullString().Contains("PlayerBridge.TrySelected"))
				{
					bool isUpdate = md.Identifier.ValueText == "Update";
					string text = isUpdate
						? "{\n\t\t\tif (!global::Terraria.PortDiag.PlayerBridge.TrySelected(player, global::Terraria.PortDiag.PlayerEntry.SelectedUpdate, 0))\n\t\t\t{\n\t\t\t\tUpdateCSharp();\n\t\t\t}\n\t\t}"
						: "{\n\t\t\tif (!global::Terraria.PortDiag.PlayerBridge.TrySelected(player, global::Terraria.PortDiag.PlayerEntry.SelectedSelect, item))\n\t\t\t{\n\t\t\t\tSelectCSharp(item);\n\t\t\t}\n\t\t}";
					var block = (BlockSyntax)SyntaxFactory.ParseStatement(text);
					var wrapper = md.WithBody(block.WithOpenBraceToken(block.OpenBraceToken.WithLeadingTrivia(md.Body.OpenBraceToken.LeadingTrivia)).WithCloseBraceToken(block.CloseBraceToken.WithTrailingTrivia(md.Body.CloseBraceToken.TrailingTrivia)));
					var renamedBody = md.WithIdentifier(SyntaxFactory.Identifier(md.Identifier.LeadingTrivia, md.Identifier.ValueText + "CSharp", md.Identifier.TrailingTrivia));
					var mods = renamedBody.Modifiers.Where(t => !t.IsKind(SyntaxKind.PublicKeyword)).ToList();
					renamedBody = renamedBody.WithModifiers(SyntaxFactory.TokenList(mods.Count > 0 ? mods : new List<SyntaxToken>()));
					if (renamedBody.Modifiers.Count == 0) renamedBody = renamedBody.WithReturnType(renamedBody.ReturnType.WithLeadingTrivia(md.Modifiers.First().LeadingTrivia));
					selMembers.Add(wrapper); selMembers.Add(renamedBody);
					selChanged = true; continue;
				}
				selMembers.Add(member);
			}
			if (selChanged) { newSel = oldSel.WithMembers(SyntaxFactory.List(selMembers)); edits++; }
		}
		if (replacements.Count > 0 || newSel != null)
		{
			var rebuilt = new List<MemberDeclarationSyntax>();
			foreach (var member in cls.Members) { if (member is MethodDeclarationSyntax m && replacements.TryGetValue(m, out var with)) rebuilt.AddRange(with); else if (newSel != null && member == oldSel) rebuilt.Add(newSel); else rebuilt.Add(member); }
			root = root.ReplaceNode(cls, cls.WithMembers(SyntaxFactory.List(rebuilt)));
			edits += replacements.Count;
		}
		if (apply && edits > 0) File.WriteAllText(tree.FilePath, root.ToFullString());
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + (edits > 0 ? 1 : 0) + " file(s)");
		return 0;
	}

	// Plan 70 8d2a-4a/4b (unit 56): ItemSlot.RightClick (entry 896) and ItemSlot.LeftClick (entry 897) are player-module entries
	// for the local player's own inventory. Each method keeps its signature and calls PlayerBridge.RunSlot*(inv, context, slot,
	// entry, <Name>CSharp); the pristine body moves, private, to <Name>CSharp. Fixed point on rerun.
	// Plan 70 8d2e part A (decision 44, design D1, plan section (b)): the managed Chest becomes the handle over the native chest
	// store (csharp/common/PortDiag/ChestBridge.cs). `Chest.item` becomes a property over the stable array `itemArr` (the getter
	// applies pending native rows and borrows the chest; the setter syncs the store), `Chest.name` a property over `_name` that
	// borrows the chest, and the registry methods call the bridge at their end: Assign (Assigned), RemoveChest (Removed), Clear
	// (Cleared), Resize (Replaced). `Array.Resize(ref item, ...)` in Resize becomes `ref itemArr` (a property cannot be passed by
	// ref). Testing/Cloning/ChestCloneHelper.cs restores a chest with `Array.Resize(ref current.item, ...)`: the same ref becomes
	// `ref current.itemArr`, followed by `ChestBridge.Replaced(current)`.
	// Ensure style: each part is checked on its own, so a partly applied tree (an earlier run that stopped midway) is completed,
	// and a finished tree prints "already applied: 0 edit(s)" (the fixed point). Nothing is written without --apply.
	private static int RewriteChestHandle(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "chest-handle";
		var chestMatches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Chest.cs")).ToList();
		var cloneMatches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Testing/Cloning/ChestCloneHelper.cs")).ToList();
		if (chestMatches.Count != 1 || cloneMatches.Count != 1) { Console.Error.WriteLine(tag + ": expected one Terraria/Chest.cs and one Terraria/Testing/Cloning/ChestCloneHelper.cs; nothing written"); return 4; }
		var tree = chestMatches[0]; var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "Chest" && c.Parent is not ClassDeclarationSyntax);
		if (cls == null) { Console.Error.WriteLine(tag + ": class Chest not found; nothing written"); return 4; }
		bool FieldNamed(ClassDeclarationSyntax c, string n, string type) => c.Members.OfType<FieldDeclarationSyntax>().Any(f => f.Declaration.Variables.Count == 1 && f.Declaration.Variables[0].Identifier.ValueText == n && f.Declaration.Type.ToString().Trim() == type && f.Declaration.Variables[0].Initializer == null);
		bool PropNamed(ClassDeclarationSyntax c, string n) => c.Members.OfType<PropertyDeclarationSyntax>().Any(p => p.Identifier.ValueText == n);
		const string itemProp = "public Item[] item\n{\n\tget\n\t{\n\t\tglobal::Terraria.PortDiag.ChestBridge.Touch(this);\n\t\treturn itemArr;\n\t}\n\tset\n\t{\n\t\titemArr = value;\n\t\tglobal::Terraria.PortDiag.ChestBridge.Replaced(this);\n\t}\n}\n";
		const string nameProp = "public string name\n{\n\tget\n\t{\n\t\treturn _name;\n\t}\n\tset\n\t{\n\t\t_name = value;\n\t\tglobal::Terraria.PortDiag.ChestBridge.NameChanged(this);\n\t}\n}\n";
		var hooks = new (string Method, int Params, string Statement)[]
		{
			("Resize", 1, "global::Terraria.PortDiag.ChestBridge.Replaced(this);"),
			("Clear", 0, "global::Terraria.PortDiag.ChestBridge.Cleared();"),
			("Assign", 1, "global::Terraria.PortDiag.ChestBridge.Assigned(chest);"),
			("RemoveChest", 1, "global::Terraria.PortDiag.ChestBridge.Removed(chestIndex);"),
		};
		int edits = 0;
		var newMembers = new List<MemberDeclarationSyntax>();
		foreach (var member in cls.Members)
		{
			if (member is FieldDeclarationSyntax fd && fd.Declaration.Variables.Count == 1 && fd.Declaration.Variables[0].Identifier.ValueText == "item" && FieldNamed(cls, "item", "Item[]"))
			{
				newMembers.Add(SyntaxFactory.ParseMemberDeclaration("internal Item[] itemArr;\n").WithLeadingTrivia(member.GetLeadingTrivia()).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n")));
				newMembers.Add(SyntaxFactory.ParseMemberDeclaration("\n" + itemProp).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n")));
				edits += 2; continue;
			}
			if (member is FieldDeclarationSyntax nf && nf.Declaration.Variables.Count == 1 && nf.Declaration.Variables[0].Identifier.ValueText == "name" && FieldNamed(cls, "name", "string"))
			{
				newMembers.Add(SyntaxFactory.ParseMemberDeclaration("private string _name;\n").WithLeadingTrivia(member.GetLeadingTrivia()).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n")));
				newMembers.Add(SyntaxFactory.ParseMemberDeclaration("\n" + nameProp).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n")));
				edits += 2; continue;
			}
			newMembers.Add(member);
			// Repair of a partly applied tree: the backing field is there, its property is not.
			if (member is FieldDeclarationSyntax af && af.Declaration.Variables.Count == 1 && af.Declaration.Variables[0].Identifier.ValueText == "itemArr" && !PropNamed(cls, "item"))
			{
				newMembers.Add(SyntaxFactory.ParseMemberDeclaration("\n" + itemProp).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n")));
				edits++; continue;
			}
			if (member is FieldDeclarationSyntax bf && bf.Declaration.Variables.Count == 1 && bf.Declaration.Variables[0].Identifier.ValueText == "_name" && !PropNamed(cls, "name"))
			{
				newMembers.Add(SyntaxFactory.ParseMemberDeclaration("\n" + nameProp).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n")));
				edits++; continue;
			}
		}
		// The rest of the class: the hooks (appended once each), and the ref uses of `item` (renamed).
		var withMembers = cls.WithMembers(SyntaxFactory.List(newMembers));
		var hookedMembers = new List<MemberDeclarationSyntax>();
		foreach (var member in withMembers.Members)
		{
			if (member is MethodDeclarationSyntax md)
			{
				var hook = hooks.FirstOrDefault(h => h.Method == md.Identifier.ValueText && md.ParameterList.Parameters.Count == h.Params);
				if (hook.Method != null)
				{
					if (md.Body == null) { Console.Error.WriteLine(tag + ": Chest." + hook.Method + " has no body; nothing written"); return 4; }
					if (!md.Body.ToFullString().Contains(hook.Statement))
					{
						var stmt = SyntaxFactory.ParseStatement(hook.Statement).WithLeadingTrivia(SyntaxFactory.Whitespace("\t\t")).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
						hookedMembers.Add(md.WithBody(md.Body.WithStatements(md.Body.Statements.Add(stmt))));
						edits++; continue;
					}
				}
			}
			hookedMembers.Add(member);
		}
		var updated = withMembers.WithMembers(SyntaxFactory.List(hookedMembers));
		var refNodes = updated.DescendantNodes().OfType<ArgumentSyntax>().Where(a => a.RefKindKeyword.IsKind(SyntaxKind.RefKeyword) && a.Expression is IdentifierNameSyntax id && id.Identifier.ValueText == "item").ToList();
		if (refNodes.Count > 1) { Console.Error.WriteLine(tag + ": unexpected ref uses of Chest.item (" + refNodes.Count + "); nothing written"); return 4; }
		if (refNodes.Count == 1)
		{
			updated = updated.ReplaceNodes(refNodes, (old, _) => old.WithExpression(SyntaxFactory.IdentifierName("itemArr")));
			edits++;
		}
		// ChestCloneHelper.TryQuickRestore: `Array.Resize(ref current.item, n)` -> `ref current.itemArr` and the Replaced hook after the statement.
		var cloneTree = cloneMatches[0]; var cloneRoot = cloneTree.GetRoot();
		var cloneRefs = cloneRoot.DescendantNodes().OfType<ArgumentSyntax>().Where(a => a.RefKindKeyword.IsKind(SyntaxKind.RefKeyword) && a.Expression is MemberAccessExpressionSyntax ma && ma.Name.Identifier.ValueText == "item").ToList();
		var cloneUpdated = cloneRoot;
		if (cloneRefs.Count > 1) { Console.Error.WriteLine(tag + ": unexpected ref uses of .item in ChestCloneHelper (" + cloneRefs.Count + "); nothing written"); return 4; }
		if (cloneRefs.Count == 1)
		{
			var arg = cloneRefs[0];
			var ma = (MemberAccessExpressionSyntax)arg.Expression;
			var stmtNode = arg.Ancestors().OfType<ExpressionStatementSyntax>().First();
			var block = stmtNode.Parent as BlockSyntax;
			if (block == null) { Console.Error.WriteLine(tag + ": the resize is not in a block; nothing written"); return 4; }
			var newArg = arg.WithExpression(ma.WithName(SyntaxFactory.IdentifierName("itemArr")));
			var newStmt = stmtNode.ReplaceNode(arg, newArg);
			var hookStmt = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ChestBridge.Replaced(" + ma.Expression + ");").WithLeadingTrivia(stmtNode.GetLeadingTrivia()).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			var newStmts = block.Statements.Replace(stmtNode, newStmt).Insert(block.Statements.IndexOf(stmtNode) + 1, hookStmt);
			cloneUpdated = cloneRoot.ReplaceNode(block, block.WithStatements(newStmts));
			edits++;
		}
		if (edits == 0)
		{
			Console.WriteLine(tag + " already applied: 0 edit(s)");
			return 0;
		}
		if (apply)
		{
			File.WriteAllText(tree.FilePath, root.ReplaceNode(cls, updated).ToFullString());
			if (cloneRefs.Count == 1) File.WriteAllText(cloneTree.FilePath, cloneUpdated.ToFullString());
		}
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + (cloneRefs.Count == 1 ? 2 : 1) + " file(s)");
		return 0;
	}

	// Plan 70 8d2e part A6: the store is made current at the end of `WorldFile.LoadWorld` (the managed chests and banks were
	// filled by the load; the flush packs the borrowed ones now, not at the first tick end). The statement goes last in the body;
	// the two early returns of LoadWorld are failed loads and are covered by the tick-end flush.
	private static int RewriteChestLoadFlush(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "chest-load-flush";
		const string stmtText = "global::Terraria.PortDiag.ChestBridge.FlushAll();";
		var worldMatches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/IO/WorldFile.cs")).ToList();
		if (worldMatches.Count != 1) { Console.Error.WriteLine(tag + ": expected one Terraria/IO/WorldFile.cs; nothing written"); return 4; }
		var tree = worldMatches[0]; var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "WorldFile" && c.Parent is not ClassDeclarationSyntax);
		if (cls == null) { Console.Error.WriteLine(tag + ": class WorldFile not found; nothing written"); return 4; }
		var load = cls.Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == "LoadWorld" && m.ParameterList.Parameters.Count == 0).ToList();
		if (load.Count != 1 || load[0].Body == null) { Console.Error.WriteLine(tag + ": WorldFile.LoadWorld() not found once with a body; nothing written"); return 4; }
		var md = load[0];
		if (md.Body.ToFullString().Contains(stmtText)) { Console.WriteLine(tag + " already applied: 0 edit(s)"); return 0; }
		var stmt = SyntaxFactory.ParseStatement(stmtText).WithLeadingTrivia(SyntaxFactory.Whitespace("\t\t")).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
		var newMd = md.WithBody(md.Body.WithStatements(md.Body.Statements.Add(stmt)));
		if (apply) File.WriteAllText(tree.FilePath, root.ReplaceNode(md, newMd).ToFullString());
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	// Plan 70 8d2e part B (decision 44): the banks' owner references. `Player` gets a per-instance unique id (PortPlayerId, from
	// ChestBridge.NextPlayerId in its field initializer, so every `new Player()` gets one: the 21 construction sites), and the four
	// bank Chests get a reference to their Player (PortBankOwner, set first in the constructor body). The bridge binds a bank to the
	// occupant of Main.player[slot] only, by this id (ChestBridge.BindBanks).
	private static int RewriteBankHandle(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "bank-handle";
		var chestMatches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Chest.cs")).ToList();
		var playerMatches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Player.cs")).ToList();
		if (chestMatches.Count != 1 || playerMatches.Count != 1) { Console.Error.WriteLine(tag + ": expected one Terraria/Chest.cs and one Terraria/Player.cs; nothing written"); return 4; }
		var chestTree = chestMatches[0]; var chestRoot = chestTree.GetRoot();
		var chestCls = chestRoot.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "Chest" && c.Parent is not ClassDeclarationSyntax);
		var playerTree = playerMatches[0]; var playerRoot = playerTree.GetRoot();
		var playerCls = playerRoot.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "Player" && c.Parent is not ClassDeclarationSyntax);
		if (chestCls == null || playerCls == null) { Console.Error.WriteLine(tag + ": class Chest or Player not found; nothing written"); return 4; }
		int edits = 0;
		bool HasField(ClassDeclarationSyntax c, string n) => c.Members.OfType<FieldDeclarationSyntax>().Any(f => f.Declaration.Variables.Any(v => v.Identifier.ValueText == n));
		var ctorList = playerCls.Members.OfType<ConstructorDeclarationSyntax>().Where(c => c.ParameterList.Parameters.Count == 0).ToList();
		if (ctorList.Count != 1 || ctorList[0].Body == null) { Console.Error.WriteLine(tag + ": Player must have one parameterless constructor with a body (found " + ctorList.Count + "); nothing written"); return 4; }
		// Chest: the owner field.
		var chestNew = chestCls;
		if (!HasField(chestCls, "PortBankOwner"))
		{
			var field = SyntaxFactory.ParseMemberDeclaration("internal global::Terraria.Player PortBankOwner;\n").WithLeadingTrivia(SyntaxFactory.Whitespace("\t")).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			chestNew = chestCls.WithMembers(chestCls.Members.Insert(0, field));
			edits++;
		}
		// Player: the unique id (field initializer) and the bank owner statements (constructor body, first).
		var playerNew = playerCls;
		if (!HasField(playerCls, "PortPlayerId"))
		{
			var idField = SyntaxFactory.ParseMemberDeclaration("internal readonly long PortPlayerId = global::Terraria.PortDiag.ChestBridge.NextPlayerId();\n").WithLeadingTrivia(SyntaxFactory.Whitespace("\t")).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			playerNew = playerNew.WithMembers(playerNew.Members.Insert(0, idField));
			edits++;
		}
		var ctor = playerNew.Members.OfType<ConstructorDeclarationSyntax>().Single(c => c.ParameterList.Parameters.Count == 0);
		if (!ctor.Body.ToFullString().Contains("PortBankOwner"))
		{
			var stmts = new List<StatementSyntax>();
			foreach (var bank in new[] { "bank", "bank2", "bank3", "bank4" })
				stmts.Add(SyntaxFactory.ParseStatement(bank + ".PortBankOwner = this;").WithLeadingTrivia(SyntaxFactory.Whitespace("\t\t")).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n")));
			var newBody = ctor.Body.WithStatements(ctor.Body.Statements.InsertRange(0, stmts));
			playerNew = playerNew.ReplaceNode(ctor, ctor.WithBody(newBody));
			edits++;
		}
		if (edits == 0)
		{
			Console.WriteLine(tag + " already applied: 0 edit(s)");
			return 0;
		}
		if (apply)
		{
			if (!ReferenceEquals(chestNew, chestCls)) File.WriteAllText(chestTree.FilePath, chestRoot.ReplaceNode(chestCls, chestNew).ToFullString());
			if (!ReferenceEquals(playerNew, playerCls)) File.WriteAllText(playerTree.FilePath, playerRoot.ReplaceNode(playerCls, playerNew).ToFullString());
		}
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in 2 file(s)");
		return 0;
	}

	// Plan 70 8d2c2 (decision 39): AchievementsHelper.HandleOnEquip returns at once when the host has no achievements manager
	// (Main.Achievements == null: the headless server). Its body only completes achievements, and vanilla's dedicated server never
	// does, so skipping it there is vanilla's server behaviour; the client (which has the manager) is unchanged. Without the guard,
	// SwapEquip's misc branches (contexts 16, 17, 18, 19, 20) throw a NullReferenceException on a server.
	private static int RewriteAchievementsServerGuard(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "achievements-server-guard";
		const string guard = "if (Main.Achievements == null) return;";
		var matches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/GameContent/Achievements/AchievementsHelper.cs")).ToList();
		if (matches.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/GameContent/Achievements/AchievementsHelper.cs, found " + matches.Count + "; nothing written"); return 4; }
		var tree = matches[0]; var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "AchievementsHelper" && c.Parent is not ClassDeclarationSyntax);
		if (cls == null) { Console.Error.WriteLine(tag + ": class AchievementsHelper not found; nothing written"); return 4; }
		var found = cls.Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == "HandleOnEquip" && m.ParameterList.Parameters.Count == 3).ToList();
		if (found.Count != 1 || found[0].Body == null) { Console.Error.WriteLine(tag + ": HandleOnEquip is not a single bodied method; nothing written"); return 4; }
		var current = found[0];
		if (current.Body.Statements.Count > 0 && current.Body.Statements[0].ToString().Trim() == guard) { Console.WriteLine(tag + " already applied: 0 edit(s)"); return 0; }
		var statement = SyntaxFactory.ParseStatement(guard).WithLeadingTrivia(SyntaxFactory.Whitespace("\t\t")).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
		var updated = current.WithBody(current.Body.WithStatements(current.Body.Statements.Insert(0, statement)));
		if (apply)
		{
			root = root.ReplaceNode(current, updated);
			File.WriteAllText(tree.FilePath, root.ToFullString());
		}
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteAchievementsLinked(List<SyntaxTree> trees, bool apply)
	{
		// Plan 72, 10a.7 follow-up item 1 (decision 1: achievements as single-player, on the linked scope only). Three edits, each
		// idempotent: (1) AchievementInitializer.Load's gate `Main.netMode != 2` also opens under LinkedLocal.AchievementsOn, so the
		// linked host registers the achievements at its first linked tick (vanilla single-player does this at start); (2) the
		// manager's Save(path, cloud) and (3) Load(path, cloud) return at once under that scope, so the linked host neither writes
		// nor reads achievements.dat (local achievement saves stay with step 15b). The unlinked path does not set the flag: no change.
		const string tag = "achievements-linked";
		const string saveGuard = "if (Terraria.PortDiag.LinkedLocal.AchievementsOn) return;";
		const string gateOld = "Main.netMode != 2";
		const string gateNew = "Main.netMode != 2 || Terraria.PortDiag.LinkedLocal.AchievementsOn";
		var mgrMatches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Achievements/AchievementManager.cs")).ToList();
		var initMatches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Initializers/AchievementInitializer.cs")).ToList();
		if (mgrMatches.Count != 1 || initMatches.Count != 1) { Console.Error.WriteLine(tag + ": expected one AchievementManager.cs and one AchievementInitializer.cs; nothing written"); return 4; }
		int edits = 0;
		// (2) and (3): the manager's two-parameter Save and Load.
		{
			var tree = mgrMatches[0]; var root = tree.GetRoot();
			if (root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "AchievementManager" && c.Parent is not ClassDeclarationSyntax) == null) { Console.Error.WriteLine(tag + ": class AchievementManager not found; nothing written"); return 4; }
			foreach (var name in new[] { "Save", "Load" })
			{
				// Look the class and the method up in the current root: each replacement makes a new root.
				var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "AchievementManager" && c.Parent is not ClassDeclarationSyntax);
				var found = cls.Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == name && m.ParameterList.Parameters.Count == 2).ToList();
				if (found.Count != 1 || found[0].Body == null) { Console.Error.WriteLine(tag + ": " + name + "(path, cloud) is not a single bodied method; nothing written"); return 4; }
				var current = found[0];
				if (current.Body.Statements.Count > 0 && current.Body.Statements[0].ToString().Trim() == saveGuard) continue;
				var statement = SyntaxFactory.ParseStatement(saveGuard).WithLeadingTrivia(SyntaxFactory.Whitespace("\t\t")).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
				var updated = current.WithBody(current.Body.WithStatements(current.Body.Statements.Insert(0, statement)));
				root = root.ReplaceNode(current, updated);
				edits++;
			}
			if (apply && edits > 0) File.WriteAllText(tree.FilePath, root.ToFullString());
		}
		// (1): the initializer's Load, its first top-level `if (Main.netMode != 2)`.
		{
			var tree = initMatches[0]; var root = tree.GetRoot();
			var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "AchievementInitializer" && c.Parent is not ClassDeclarationSyntax);
			if (cls == null) { Console.Error.WriteLine(tag + ": class AchievementInitializer not found; nothing written"); return 4; }
			var found = cls.Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == "Load" && m.ParameterList.Parameters.Count == 0).ToList();
			if (found.Count != 1 || found[0].Body == null) { Console.Error.WriteLine(tag + ": Load() is not a single bodied method; nothing written"); return 4; }
			var current = found[0];
			var gate = current.Body.Statements.OfType<IfStatementSyntax>().FirstOrDefault(i => i.Condition.ToString().Trim() == gateOld);
			if (gate == null)
			{
				if (current.Body.Statements.OfType<IfStatementSyntax>().Any(i => i.Condition.ToString().Contains("AchievementsOn"))) Console.WriteLine(tag + ": the Load gate is already applied");
				else { Console.Error.WriteLine(tag + ": the Load gate `" + gateOld + "` was not found; nothing written"); return 4; }
			}
			else
			{
				var updatedGate = gate.WithCondition(SyntaxFactory.ParseExpression(gateNew));
				var updated = current.ReplaceNode(gate, updatedGate);
				root = root.ReplaceNode(current, updated);
				edits++;
				if (apply) File.WriteAllText(tree.FilePath, root.ToFullString());
			}
		}
		if (edits == 0) { Console.WriteLine(tag + " already applied: 0 edit(s)"); return 0; }
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in 2 file(s)");
		return 0;
	}

	private static int RewriteItemSlotBoundaries(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "item-slot-boundaries";
		var hooks = new[] { (Method: "RightClick", Run: "RunSlotRight", Entry: "SlotRight"), (Method: "LeftClick", Run: "RunSlotLeft", Entry: "SlotLeft") };
		var matches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/UI/ItemSlot.cs")).ToList();
		if (matches.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/UI/ItemSlot.cs, found " + matches.Count + "; nothing written"); return 4; }
		var tree = matches[0]; var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "ItemSlot" && c.Parent is not ClassDeclarationSyntax);
		if (cls == null) { Console.Error.WriteLine(tag + ": class ItemSlot not found; nothing written"); return 4; }
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		var newMembers = new List<MemberDeclarationSyntax>();
		int edits = 0;
		foreach (var hook in hooks)
		{
			var csName = hook.Method + "CSharp";
			var current = methods.Where(m => m.Identifier.ValueText == hook.Method && m.ParameterList.Parameters.Count == 3).ToList();
			var renamed = methods.Where(m => m.Identifier.ValueText == csName && m.ParameterList.Parameters.Count == 3).ToList();
			if (current.Count != 1 || renamed.Count > 1 || current[0].Body == null || !current[0].Modifiers.Any(t => t.IsKind(SyntaxKind.StaticKeyword))) { Console.Error.WriteLine(tag + ": ItemSlot." + hook.Method + " is not a single bodied static method; nothing written"); return 4; }
			var names = current[0].ParameterList.Parameters.Select(p => p.Identifier.ValueText).ToArray();
			if (!names.SequenceEqual(new[] { "inv", "context", "slot" })) { Console.Error.WriteLine(tag + ": unexpected parameters of " + hook.Method + "; nothing written"); return 4; }
			bool wrapped = current[0].Body.ToFullString().Contains("PlayerBridge." + hook.Run, StringComparison.Ordinal);
			if (wrapped != (renamed.Count == 1)) { Console.Error.WriteLine(tag + ": partial transformation of " + hook.Method + "; nothing written"); return 4; }
		}
		foreach (var member in cls.Members)
		{
			var hook = member is MethodDeclarationSyntax md ? hooks.FirstOrDefault(h => h.Method == md.Identifier.ValueText && md.ParameterList.Parameters.Count == 3) : default;
			if (hook.Method == null || ((MethodDeclarationSyntax)member).Body.ToFullString().Contains("PlayerBridge." + hook.Run, StringComparison.Ordinal)) { newMembers.Add(member); continue; }
			var current = (MethodDeclarationSyntax)member;
			var statement = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.PlayerBridge." + hook.Run + "(inv, context, slot, global::Terraria.PortDiag.PlayerEntry." + hook.Entry + ", " + hook.Method + "CSharp);");
			var wrapper = current.WithBody(SyntaxFactory.Block(statement).WithOpenBraceToken(current.Body.OpenBraceToken.WithTrailingTrivia())).WithExpressionBody(null).WithSemicolonToken(default).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			var body = MakePrivate(current.WithIdentifier(SyntaxFactory.Identifier(current.Identifier.LeadingTrivia, hook.Method + "CSharp", current.Identifier.TrailingTrivia)));
			newMembers.Add(wrapper); newMembers.Add(body);
			edits++;
		}
		if (apply && edits > 0)
		{
			root = root.ReplaceNode(cls, cls.WithMembers(SyntaxFactory.List(newMembers)));
			File.WriteAllText(tree.FilePath, root.ToFullString());
		}
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + (edits > 0 ? 1 : 0) + " file(s)");
		return 0;
	}

	// Plan 70 8d2d2 (unit 56, kind F): the three hide-icon click ifs of Main.DrawInventory are extracted into private static
	// methods that hold the pristine if-statement's inner statements byte for byte (the condition is copied as written):
	//   InventoryHideMiscClickCSharp (pet and light, pristine Main.cs 42128-42150: if (r2.Contains(value) && ...) under num25 != -1),
	//   InventoryHideCartClickCSharp (super cart, 42200 area: if (r2.Contains(value) && ...) under flag2 && mouseItem.IsAir),
	//   InventoryHideAccessoryClickCSharp (accessory hide, 42314-42333: if (num40 > 2 && rectangle.Contains(...) ...), returns
	//   true when the if was taken, so the else-if chain that follows it in DrawInventory is unchanged).
	// DrawInventory keeps its gates, its draws and its else-if; each if is replaced by a call (the misc and cart ones) or by an
	// empty if whose condition is the call (the accessory one). The methods are the vanilla bodies the 8d2d battery now runs;
	// the native entry 901 wrapper (PlayerBridge.RunSlotHide) is NOT wired into them (no live driver, plan 70 8d2d gap 1).
	private static int RewriteInventoryHideExtract(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "inventory-hide-extract";
		var matches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Main.cs")).ToList();
		if (matches.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/Main.cs, found " + matches.Count + "; nothing written"); return 4; }
		var tree = matches[0]; var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "Main" && c.Parent is not ClassDeclarationSyntax);
		if (cls == null) { Console.Error.WriteLine(tag + ": class Main not found; nothing written"); return 4; }
		var draws = cls.Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == "DrawInventory" && m.ParameterList.Parameters.Count == 0).ToList();
		if (draws.Count != 1 || draws[0].Body == null) { Console.Error.WriteLine(tag + ": Main.DrawInventory is not a single bodied method; nothing written"); return 4; }
		var draw = draws[0];
		const string miscName = "InventoryHideMiscClickCSharp", cartName = "InventoryHideCartClickCSharp", accName = "InventoryHideAccessoryClickCSharp";
		var names = new[] { miscName, cartName, accName };
		int existing = names.Count(n => cls.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == n));
		if (existing == 3) { Console.WriteLine(tag + " already applied: 0 edit(s)"); return 0; }
		if (existing != 0) { Console.Error.WriteLine(tag + ": partial extraction (" + existing + " of 3 methods exist); nothing written"); return 4; }
		var ifs = draw.DescendantNodes().OfType<IfStatementSyntax>().ToList();
		IfStatementSyntax Find(string cond, string outerCond, bool needElse)
		{
			var hits = ifs.Where(i => i.Condition.ToString().Trim() == cond && (needElse ? i.Else != null : i.Else == null)
				&& (outerCond == null || i.Ancestors().OfType<IfStatementSyntax>().Any(a => a.Condition.ToString().Trim() == outerCond))).ToList();
			return hits.Count == 1 ? hits[0] : null;
		}
		var misc = Find("r2.Contains(value) && !PlayerInput.IgnoreMouseInterface", "num25 != -1 && mouseItem.IsAir", false);
		var cart = Find("r2.Contains(value) && !PlayerInput.IgnoreMouseInterface", "flag2 && mouseItem.IsAir", false);
		var acc = ifs.Where(i => i.Condition.ToString().Trim().StartsWith("num40 > 2 && rectangle.Contains(", StringComparison.Ordinal) && i.Else != null).ToList();
		if (misc == null || cart == null || acc.Count != 1) { Console.Error.WriteLine(tag + ": the hide-icon ifs are not found exactly once (misc " + (misc != null) + ", cart " + (cart != null) + ", accessory " + acc.Count + "); nothing written"); return 4; }
		var accIf = acc[0];

		// The inner statements of an if, byte for byte (each with its own leading and trailing trivia).
		static string Inner(IfStatementSyntax i) => string.Concat(((BlockSyntax)i.Statement).Statements.Select(s => s.ToFullString()));
		static string Header(IfStatementSyntax i) => "\t\tif (" + i.Condition.ToString().Trim() + ")\n\t\t{\n";

		string miscM = "\tprivate static void " + miscName + "(int num25, Microsoft.Xna.Framework.Rectangle r2, Microsoft.Xna.Framework.Point value, ref bool flag3, ref int num26)\n\t{\n"
			+ Header(misc) + Inner(misc) + "\t\t}\n\t}\n";
		string cartM = "\tprivate static void " + cartName + "(Microsoft.Xna.Framework.Rectangle r2, Microsoft.Xna.Framework.Point value, ref bool flag3, ref int num26)\n\t{\n"
			+ Header(cart) + Inner(cart) + "\t\t}\n\t}\n";
		string accM = "\tprivate static bool " + accName + "(int num40, Microsoft.Xna.Framework.Rectangle rectangle, ref int num45)\n\t{\n"
			+ Header(accIf) + Inner(accIf) + "\t\t\treturn true;\n\t\t}\n\t\treturn false;\n\t}\n";

		string full = root.ToFullString();
		var edits = new List<(int Start, int Length, string Text)>();
		string ws(IfStatementSyntax i) => i.GetLeadingTrivia().ToFullString();
		edits.Add((misc.Span.Start, misc.Span.Length, miscName + "(num25, r2, value, ref flag3, ref num26);"));
		edits.Add((cart.Span.Start, cart.Span.Length, cartName + "(r2, value, ref flag3, ref num26);"));
		// The accessory if: its block (from the if keyword up to the else keyword) becomes an empty block under the call.
		string w = ws(accIf);
		edits.Add((accIf.Span.Start, accIf.Else.Span.Start - accIf.Span.Start,
			"if (" + accName + "(num40, rectangle, ref num45))\n" + w + "{\n" + w + "}\n" + w));
		// The three methods go after DrawInventory.
		edits.Add((draw.FullSpan.End, 0, "\n" + miscM + "\n" + cartM + "\n" + accM));
		foreach (var e in edits.OrderByDescending(e => e.Start))
			full = full.Substring(0, e.Start) + e.Text + full.Substring(e.Start + e.Length);
		// Check the result parses and that the three methods are there exactly once.
		var check = CSharpSyntaxTree.ParseText(full).GetRoot();
		var checkCls = check.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Main" && c.Parent is not ClassDeclarationSyntax);
		foreach (var n in names)
			if (checkCls.Members.OfType<MethodDeclarationSyntax>().Count(m => m.Identifier.ValueText == n) != 1) { Console.Error.WriteLine(tag + ": check failed for " + n + "; nothing written"); return 4; }
		if (apply) File.WriteAllText(tree.FilePath, full);
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + edits.Count + " edit(s) in 1 file(s) (3 calls, 3 methods)");
		return 0;
	}

	// Plan 70 8d2e part F (decision 42): the chest close rule of Main.DrawInventory (pristine Main.cs 42714-42717:
	// `if (player[myPlayer].chest > -1 && !tileContainer[tile[chestX, chestY].type]) player[myPlayer].chest = -1;`) moves out
	// of the draw path. The if is copied byte for byte (condition and inner statements) into
	// `internal static void ChestCloseRuleCSharp()`, the if is removed from DrawInventory, and the call is added right after
	// `SimHost.BeginTick();` in Main.DoUpdateInWorld_Inner (the sim tick, once per tick, before the phases; the call is not
	// behind the sim guard, as the close rule was never behind it). Idempotent: a rerun prints `already applied: 0 edit(s)`.
	private static int RewriteChestCloseExtract(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "chest-close-extract";
		const string methodName = "ChestCloseRuleCSharp";
		const string beginCall = "global::Terraria.PortDiag.SimHost.BeginTick();";
		const string cond = "player[myPlayer].chest > -1 && !tileContainer[tile[player[myPlayer].chestX, player[myPlayer].chestY].type]";
		var matches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Main.cs")).ToList();
		if (matches.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/Main.cs, found " + matches.Count + "; nothing written"); return 4; }
		var tree = matches[0]; var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "Main" && c.Parent is not ClassDeclarationSyntax);
		if (cls == null) { Console.Error.WriteLine(tag + ": class Main not found; nothing written"); return 4; }
		if (cls.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == methodName))
		{
			var inDraw = cls.Members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "DrawInventory").DescendantNodes().OfType<IfStatementSyntax>().Any(i => i.Condition.ToString().Trim() == cond);
			if (!inDraw) { Console.WriteLine(tag + " already applied: 0 edit(s)"); return 0; }
			Console.Error.WriteLine(tag + ": the method exists but DrawInventory still has the if; nothing written"); return 4;
		}
		var draws = cls.Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == "DrawInventory" && m.ParameterList.Parameters.Count == 0).ToList();
		if (draws.Count != 1 || draws[0].Body == null) { Console.Error.WriteLine(tag + ": Main.DrawInventory is not a single bodied method; nothing written"); return 4; }
		var draw = draws[0];
		var closeIfs = draw.DescendantNodes().OfType<IfStatementSyntax>().Where(i => i.Condition.ToString().Trim() == cond && i.Else == null).ToList();
		if (closeIfs.Count != 1) { Console.Error.WriteLine(tag + ": the close if is not found exactly once in DrawInventory (" + closeIfs.Count + "); nothing written"); return 4; }
		var closeIf = closeIfs[0];
		var updates = cls.Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == "DoUpdateInWorld_Inner" && m.ParameterList.Parameters.Count == 0).ToList();
		if (updates.Count != 1 || updates[0].Body == null) { Console.Error.WriteLine(tag + ": Main.DoUpdateInWorld_Inner is not a single bodied method (run sim-tick first); nothing written"); return 4; }
		var begins = updates[0].Body.Statements.OfType<ExpressionStatementSyntax>().Where(s => s.ToString().Trim() == beginCall).ToList();
		if (begins.Count != 1) { Console.Error.WriteLine(tag + ": the SimHost.BeginTick statement is not found exactly once (" + begins.Count + "); nothing written"); return 4; }
		var begin = begins[0];

		static string Inner(IfStatementSyntax i) => string.Concat(((BlockSyntax)i.Statement).Statements.Select(s => s.ToFullString()));
		string method = "\tinternal static void " + methodName + "()\n\t{\n\t\tif (" + cond + ")\n\t\t{\n" + Inner(closeIf) + "\t\t}\n\t}\n";

		string full = root.ToFullString();
		var edits = new List<(int Start, int Length, string Text)>
		{
			(closeIf.FullSpan.Start, closeIf.FullSpan.Length, ""),
			(begin.Span.End, 0, "\n\t\t" + methodName + "();"),
			(draw.FullSpan.End, 0, "\n" + method),
		};
		foreach (var e in edits.OrderByDescending(e => e.Start))
			full = full.Substring(0, e.Start) + e.Text + full.Substring(e.Start + e.Length);
		var check = CSharpSyntaxTree.ParseText(full).GetRoot();
		var checkCls = check.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Main" && c.Parent is not ClassDeclarationSyntax);
		if (checkCls.Members.OfType<MethodDeclarationSyntax>().Count(m => m.Identifier.ValueText == methodName) != 1) { Console.Error.WriteLine(tag + ": check failed; nothing written"); return 4; }
		var checkDraw = checkCls.Members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "DrawInventory");
		if (checkDraw.DescendantNodes().OfType<IfStatementSyntax>().Any(i => i.Condition.ToString().Trim() == cond)) { Console.Error.WriteLine(tag + ": the if is still in DrawInventory; nothing written"); return 4; }
		if (apply) File.WriteAllText(tree.FilePath, full);
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + edits.Count + " edit(s) in 1 file(s) (1 method, 1 call, 1 if removed)");
		return 0;
	}

	// Plan 70 8d2e part F (gap G2): Chest.FindChest(X, Y) gets a native branch at its top. When ChestBridge.FindNativeOn (the store is
	// bound and CHEST_FIND_NATIVE=1; default off) the answer is ChestBridge.FindNative (flush, then ChestStore::find); otherwise the
	// managed body runs as before. Idempotent: a body that already has the branch is left alone.
	private static int RewriteChestFindNative(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "chest-find-native";
		const string marker = "ChestBridge.FindNativeOn";
		var matches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Chest.cs")).ToList();
		if (matches.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/Chest.cs, found " + matches.Count + "; nothing written"); return 4; }
		var tree = matches[0]; var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "Chest" && c.Parent is not ClassDeclarationSyntax);
		if (cls == null) { Console.Error.WriteLine(tag + ": class Chest not found; nothing written"); return 4; }
		var finds = cls.Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == "FindChest" && m.ParameterList.Parameters.Count == 2).ToList();
		if (finds.Count != 1 || finds[0].Body == null) { Console.Error.WriteLine(tag + ": Chest.FindChest is not a single bodied method; nothing written"); return 4; }
		var find = finds[0];
		if (find.Body.Statements.Any(st => st.ToString().Contains(marker))) { Console.WriteLine(tag + " already applied: 0 edit(s)"); return 0; }
		var names = find.ParameterList.Parameters.Select(p => p.Identifier.ValueText).ToArray();
		if (!names.SequenceEqual(new[] { "X", "Y" })) { Console.Error.WriteLine(tag + ": FindChest parameters are (" + string.Join(", ", names) + "), expected (X, Y); nothing written"); return 4; }
		string branch = "\n\t\tif (global::Terraria.PortDiag.ChestBridge.FindNativeOn)\n\t\t{\n\t\t\treturn global::Terraria.PortDiag.ChestBridge.FindNative(X, Y);\n\t\t}";
		string full = root.ToFullString();
		int at = find.Body.OpenBraceToken.Span.End;
		full = full.Substring(0, at) + branch + full.Substring(at);
		var check = CSharpSyntaxTree.ParseText(full).GetRoot();
		var checkCls = check.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Chest" && c.Parent is not ClassDeclarationSyntax);
		var checkFind = checkCls.Members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "FindChest" && m.ParameterList.Parameters.Count == 2);
		if (!checkFind.Body.Statements.Any(st => st.ToString().Contains(marker)) || check.GetDiagnostics().Any(d => d.Severity == Microsoft.CodeAnalysis.DiagnosticSeverity.Error)) { Console.Error.WriteLine(tag + ": check failed; nothing written"); return 4; }
		if (apply) File.WriteAllText(tree.FilePath, full);
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s) (Chest.FindChest native branch)");
		return 0;
	}

	// Plan 61 unit 44c (ABI 42): the Mount methods that are player entries (unit 55). Each method keeps its signature and
	// calls PlayerBridge.RunMount*(this, the player, entry, args, <Name>CSharp); the pristine body moves, private, to
	// <Name>CSharp. The hook runs the native entry when the mount is that player's own (`mountedPlayer.mount == this`).
	private static readonly (string Name, string[] Params, string Call)[] MountUnitHooks =
	{
		("Dismount", new[] { "mountedPlayer", "ignoreEffect" }, "global::Terraria.PortDiag.PlayerBridge.RunMountVoidBool(this, mountedPlayer, global::Terraria.PortDiag.PlayerEntry.MountDismount, ignoreEffect, DismountCSharp)"),
		("SetMount", new[] { "m", "mountedPlayer" }, "global::Terraria.PortDiag.PlayerBridge.RunMountVoidIntPlayer(this, m, mountedPlayer, global::Terraria.PortDiag.PlayerEntry.MountSetMount, SetMountCSharp)"),
		("TryDismount", new[] { "mountedPlayer" }, "return global::Terraria.PortDiag.PlayerBridge.RunMountRetBool(this, mountedPlayer, global::Terraria.PortDiag.PlayerEntry.MountTryDismount, TryDismountCSharp)"),
		("CheckMountBuff", new[] { "mountedPlayer" }, "global::Terraria.PortDiag.PlayerBridge.RunMountVoid(this, mountedPlayer, global::Terraria.PortDiag.PlayerEntry.MountCheckBuff, CheckMountBuffCSharp)"),
		("TryEarlyDismount", new[] { "player" }, "global::Terraria.PortDiag.PlayerBridge.RunMountVoid(this, player, global::Terraria.PortDiag.PlayerEntry.MountTryEarlyDismount, TryEarlyDismountCSharp)"),
		// Unit 45.
		("UpdateFrame", new[] { "mountedPlayer", "state", "velocity" }, "global::Terraria.PortDiag.PlayerBridge.RunMountFrame(this, mountedPlayer, state, velocity, global::Terraria.PortDiag.PlayerEntry.MountUpdateFrame, UpdateFrameCSharp)"),
		("UpdateEffects", new[] { "mountedPlayer" }, "global::Terraria.PortDiag.PlayerBridge.RunMountVoid(this, mountedPlayer, global::Terraria.PortDiag.PlayerEntry.MountUpdateEffects, UpdateEffectsCSharp)"),
		// Unit 46.
		("Hover", new[] { "mountedPlayer" }, "return global::Terraria.PortDiag.PlayerBridge.RunMountRetBool(this, mountedPlayer, global::Terraria.PortDiag.PlayerEntry.MountHover, HoverCSharp)"),
		("UpdateDrill", new[] { "mountedPlayer", "controlUp", "controlDown" }, "global::Terraria.PortDiag.PlayerBridge.RunMountVoidBool2(this, mountedPlayer, controlUp, controlDown, global::Terraria.PortDiag.PlayerEntry.MountUpdateDrill, UpdateDrillCSharp)"),
		("UseDrill", new[] { "mountedPlayer" }, "global::Terraria.PortDiag.PlayerBridge.RunMountVoid(this, mountedPlayer, global::Terraria.PortDiag.PlayerEntry.MountUseDrill, UseDrillCSharp)"),
		("UseAbility", new[] { "mountedPlayer", "mousePosition", "toggleOn" }, "global::Terraria.PortDiag.PlayerBridge.RunMountUseAbility(this, mountedPlayer, mousePosition, toggleOn, global::Terraria.PortDiag.PlayerEntry.MountUseAbility, UseAbilityCSharp)"),
		("AimAbility", new[] { "mountedPlayer", "mousePosition" }, "return global::Terraria.PortDiag.PlayerBridge.RunMountAimAbility(this, mountedPlayer, mousePosition, global::Terraria.PortDiag.PlayerEntry.MountAimAbility, AimAbilityCSharp)"),
		("StartAbilityCharge", new[] { "mountedPlayer" }, "global::Terraria.PortDiag.PlayerBridge.RunMountVoid(this, mountedPlayer, global::Terraria.PortDiag.PlayerEntry.MountStartAbilityCharge, StartAbilityChargeCSharp)"),
	};

	private static int RewriteMountUnitBoundaries(List<SyntaxTree> trees, bool apply)
	{
		const string tag = "mount-unit-boundaries";
		var matches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Mount.cs")).ToList();
		if (matches.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one Terraria/Mount.cs, found " + matches.Count + "; nothing written"); return 4; }
		var tree = matches[0]; var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "Mount" && c.Parent is not ClassDeclarationSyntax);
		if (cls == null) { Console.Error.WriteLine(tag + ": class Mount not found; nothing written"); return 4; }
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		var replacements = new Dictionary<MethodDeclarationSyntax, MethodDeclarationSyntax[]>();
		foreach (var h in MountUnitHooks)
		{
			var current = methods.Where(m => m.Identifier.ValueText == h.Name && m.ParameterList.Parameters.Count == h.Params.Length).ToList();
			var renamed = methods.Where(m => m.Identifier.ValueText == h.Name + "CSharp" && m.ParameterList.Parameters.Count == h.Params.Length).ToList();
			if (current.Count != 1 || renamed.Count > 1 || current[0].Body == null) { Console.Error.WriteLine(tag + ": Mount." + h.Name + " is not a single bodied method; nothing written"); return 4; }
			if (current[0].Modifiers.Any(t => t.IsKind(SyntaxKind.StaticKeyword))) { Console.Error.WriteLine(tag + ": Mount." + h.Name + " is static; nothing written"); return 4; }
			var names = current[0].ParameterList.Parameters.Select(p => p.Identifier.ValueText).ToArray();
			if (!names.SequenceEqual(h.Params)) { Console.Error.WriteLine(tag + ": Mount." + h.Name + " parameters are (" + string.Join(", ", names) + "), expected (" + string.Join(", ", h.Params) + "); nothing written"); return 4; }
			bool wrapped = current[0].Body.ToFullString().Contains("PlayerBridge.RunMount", StringComparison.Ordinal);
			if (wrapped != (renamed.Count == 1)) { Console.Error.WriteLine(tag + ": partial transformation of Mount." + h.Name + "; nothing written"); return 4; }
			if (wrapped) continue;
			var statement = SyntaxFactory.ParseStatement(h.Call + ";");
			var wrapper = current[0].WithBody(SyntaxFactory.Block(statement).WithOpenBraceToken(current[0].Body.OpenBraceToken.WithTrailingTrivia())).WithExpressionBody(null).WithSemicolonToken(default).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			var body = MakePrivate(current[0].WithIdentifier(SyntaxFactory.Identifier(current[0].Identifier.LeadingTrivia, h.Name + "CSharp", current[0].Identifier.TrailingTrivia)));
			replacements[current[0]] = new[] { wrapper, body };
		}
		if (replacements.Count > 0)
		{
			var rebuilt = new List<MemberDeclarationSyntax>();
			foreach (var member in cls.Members) { if (member is MethodDeclarationSyntax m && replacements.TryGetValue(m, out var with)) rebuilt.AddRange(with); else rebuilt.Add(member); }
			root = root.ReplaceNode(cls, cls.WithMembers(SyntaxFactory.List(rebuilt)));
		}
		if (apply && replacements.Count > 0) File.WriteAllText(tree.FilePath, root.ToFullString());
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + replacements.Count + " edit(s) in " + (replacements.Count > 0 ? 1 : 0) + " file(s)");
		return 0;
	}

	// Plan 58, decision 5: the private instance fields of Player become internal, so PlayerBridge.Pack / Apply (generated
	// by tools/gen-player-record.py) can mirror the ones that are plain data. Only the access keyword changes. A field whose
	// type is a non-public nested type of Player (ChannelCancelKey) stays private: internal would not compile. Rerunning
	// finds nothing left to change (fixed point).
	private static int RewritePlayerPrivateFields(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
		=> RewritePrivateFields(trees, apply, "player-private-fields", "/Terraria/Player.cs", "Player");

	// Plan 61 (mounts, ABI 42) reuses the same rewrite for Mount's private state fields (MountRecord Pack / Apply), and
	// with `exposeNestedClasses` also makes its private nested classes internal (DrillMountData, ExtraFrameMountData, ...:
	// the per-mount `_mountSpecificData` objects the record flattens). Their members are already public.
	private static int RewritePrivateFields(List<SyntaxTree> trees, bool apply, string tag, string fileSuffix, string className, bool exposeNestedClasses = false)
	{
		var matches = trees.Where(t => t.FilePath.Replace('\\', '/').EndsWith(fileSuffix)).ToList();
		if (matches.Count != 1) { Console.Error.WriteLine(tag + ": expected exactly one " + fileSuffix.TrimStart('/') + ", found " + matches.Count + "; nothing written"); return 4; }
		var tree = matches[0]; var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == className && c.Parent is not ClassDeclarationSyntax);
		if (cls == null) { Console.Error.WriteLine(tag + ": class " + className + " not found; nothing written"); return 4; }
		var hiddenTypes = new HashSet<string>(cls.Members.OfType<BaseTypeDeclarationSyntax>()
			.Where(t => !t.Modifiers.Any(m => m.IsKind(SyntaxKind.PublicKeyword) || m.IsKind(SyntaxKind.InternalKeyword)))
			.Select(t => t.Identifier.ValueText));
		var targets = new List<FieldDeclarationSyntax>();
		var kept = new List<string>();
		foreach (var f in cls.Members.OfType<FieldDeclarationSyntax>())
		{
			if (!f.Modifiers.Any(m => m.IsKind(SyntaxKind.PrivateKeyword))) continue;
			if (f.Modifiers.Any(m => m.IsKind(SyntaxKind.StaticKeyword) || m.IsKind(SyntaxKind.ConstKeyword))) continue;
			var typeNames = f.Declaration.Type.DescendantNodesAndSelf().OfType<SimpleNameSyntax>().Select(n => n.Identifier.ValueText);
			if (typeNames.Any(hiddenTypes.Contains)) { kept.AddRange(f.Declaration.Variables.Select(v => v.Identifier.ValueText)); continue; }
			targets.Add(f);
		}
		var nested = exposeNestedClasses
			? cls.Members.OfType<ClassDeclarationSyntax>().Where(c => c.Modifiers.Any(m => m.IsKind(SyntaxKind.PrivateKeyword))).ToList()
			: new List<ClassDeclarationSyntax>();
		if (nested.Count > 0) { targets.Clear(); kept.Clear(); } // the classes first; the fields are found again on the rerun
		var output = nested.Count > 0
			? root.ReplaceNodes(nested, (o, r) =>
			{
				var tok = r.Modifiers.First(m => m.IsKind(SyntaxKind.PrivateKeyword));
				return r.WithModifiers(r.Modifiers.Replace(tok, SyntaxFactory.Token(tok.LeadingTrivia, SyntaxKind.InternalKeyword, tok.TrailingTrivia)));
			})
			: root.ReplaceNodes(targets, (o, r) =>
			{
				var tok = r.Modifiers.First(m => m.IsKind(SyntaxKind.PrivateKeyword));
				return r.WithModifiers(r.Modifiers.Replace(tok, SyntaxFactory.Token(tok.LeadingTrivia, SyntaxKind.InternalKeyword, tok.TrailingTrivia)));
			});
		int edits = nested.Count > 0 ? nested.Count : targets.Count;
		if (apply && edits > 0) File.WriteAllText(tree.FilePath, output.ToFullString());
		Console.WriteLine(tag + " " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + (edits > 0 ? 1 : 0) + " file(s)" + (kept.Count > 0 ? "; kept private (non-public nested type): " + string.Join(", ", kept) : ""));
		return 0;
	}

	private static string Normalize(string text) => string.Join(" ", text.Split((char[])null, StringSplitOptions.RemoveEmptyEntries));

	private static int RewriteProjectileLifecycleFoundation(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));
		if(tree==null){Console.Error.WriteLine("projectile-lifecycle-foundation: expected exactly one Terraria/Projectile.cs");return 4;}
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		string[] references={"SetDefaultsCSharp","TransformTypeCSharp","TryLookupCSharp","ClearAllCSharp","FindOldestProjectileCSharp","NewProjectileSetupCSharp","NewProjectileCSharp","FinalizeProjectileCSharp"};
		bool marker=texts[tree.FilePath].Contains("ProjectileBridge.NewProjectile(source,X,Y");int found=references.Count(name=>methods.Any(m=>m.Identifier.ValueText==name));
		if(marker!=(found==references.Length)||(!marker&&found!=0)){Console.Error.WriteLine("projectile-lifecycle-foundation: partial or divergent transformation; nothing written");return 4;}
		if(marker){Console.WriteLine("projectile-lifecycle-foundation "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		MethodDeclarationSyntax Pick(string name,int parameters)=>methods.SingleOrDefault(m=>m.Identifier.ValueText==name&&m.ParameterList.Parameters.Count==parameters);
		var setDefaults=Pick("SetDefaults",1);var transform=Pick("TransformType",1);var lookup=Pick("TryLookup",2);var clear=Pick("ClearAll",0);var oldest=Pick("FindOldestProjectile",0);var setup=Pick("NewProjectileSetup",1);var spawn=Pick("NewProjectile",13);var finalize=Pick("FinalizeProjectile",0);
		if(new[]{setDefaults,transform,lookup,clear,oldest,setup,spawn,finalize}.Any(m=>m==null||m.Body==null)){Console.Error.WriteLine("projectile-lifecycle-foundation: reviewed lifecycle method set not found");return 4;}
		var wrappers=new Dictionary<MethodDeclarationSyntax,string>
		{
			[setDefaults]=@"public void SetDefaults(int Type){global::Terraria.PortDiag.ProjectileBridge.SetDefaults(this,Type,SetDefaultsCSharp);}",
			[transform]=@"private void TransformType(int typeToChangeInto){global::Terraria.PortDiag.ProjectileBridge.TransformType(this,typeToChangeInto,TransformTypeCSharp);}",
			[lookup]=@"public static bool TryLookup(ProjectileKey key,out Projectile proj){return global::Terraria.PortDiag.ProjectileBridge.TryLookup(key,TryLookupCSharp,out proj);}",
			[clear]=@"public static void ClearAll(){global::Terraria.PortDiag.ProjectileBridge.ClearAll(ClearAllCSharp);}",
			[oldest]=@"public static int FindOldestProjectile(){return global::Terraria.PortDiag.ProjectileBridge.FindOldestProjectile(FindOldestProjectileCSharp);}",
			[setup]=@"internal static Projectile NewProjectileSetup(ProjectileKey key=default(ProjectileKey)){return global::Terraria.PortDiag.ProjectileBridge.NewProjectileSetup(key,NewProjectileSetupCSharp);}",
			[spawn]=@"public static int NewProjectile(IEntitySource source,float X,float Y,float SpeedX,float SpeedY,int Type,int Damage,float KnockBack,int Owner=-1,float ai0=0f,float ai1=0f,float ai2=0f,NewProjectileModifier modifer=null){return global::Terraria.PortDiag.ProjectileBridge.NewProjectile(source,X,Y,SpeedX,SpeedY,Type,Damage,KnockBack,Owner,ai0,ai1,ai2,modifer,NewProjectileCSharp);}",
			[finalize]=@"public void FinalizeProjectile(){global::Terraria.PortDiag.ProjectileBridge.FinalizeProjectile(this,FinalizeProjectileCSharp);}",
		};
		var names=new Dictionary<MethodDeclarationSyntax,string>{{setDefaults,"SetDefaultsCSharp"},{transform,"TransformTypeCSharp"},{lookup,"TryLookupCSharp"},{clear,"ClearAllCSharp"},{oldest,"FindOldestProjectileCSharp"},{setup,"NewProjectileSetupCSharp"},{spawn,"NewProjectileCSharp"},{finalize,"FinalizeProjectileCSharp"}};
		var rebuilt=new List<MemberDeclarationSyntax>();foreach(var member in cls.Members){if(member is MethodDeclarationSyntax method&&wrappers.TryGetValue(method,out string wrapper)){rebuilt.Add(SyntaxFactory.ParseMemberDeclaration(wrapper).WithTriviaFrom(method));rebuilt.Add(MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia,names[method],method.Identifier.TrailingTrivia))));}else rebuilt.Add(member);}
		var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-lifecycle-foundation "+(apply?"applied":"would apply")+": 8 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillFoundation(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));
		if(tree==null){Console.Error.WriteLine("projectile-kill-foundation: expected exactly one Terraria/Projectile.cs");return 4;}
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var methods=cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		bool marker=texts[tree.FilePath].Contains("ProjectileBridge.Kill(this,KillCSharp)");
		bool reference=methods.Any(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0);
		if(marker!=reference){Console.Error.WriteLine("projectile-kill-foundation: partial or divergent transformation; nothing written");return 4;}
		if(marker){Console.WriteLine("projectile-kill-foundation "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		var method=methods.SingleOrDefault(m=>m.Identifier.ValueText=="Kill"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);
		if(method==null){Console.Error.WriteLine("projectile-kill-foundation: reviewed Kill method not found");return 4;}
		const string wrapper=@"public void Kill(){global::Terraria.PortDiag.ProjectileBridge.Kill(this,KillCSharp);}";
		var renamed=MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia,"KillCSharp",method.Identifier.TrailingTrivia)));
		var rebuilt=new List<MemberDeclarationSyntax>();foreach(var member in cls.Members){if(member==method){rebuilt.Add(SyntaxFactory.ParseMemberDeclaration(wrapper).WithTriviaFrom(method));rebuilt.Add(renamed);}else rebuilt.Add(member);}
		var output=root.ReplaceNode(cls,cls.WithMembers(SyntaxFactory.List(rebuilt))).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-foundation "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillDamageTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");int edits=0;
		foreach(string name in new[]{"KillCSharp","Kill_Bombs_DoUsualKillCode"})
		{
			var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText==name&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-damage-tape: "+name+" missing");return 4;}
			var calls=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.ArgumentList.Arguments.Count==0&&i.Expression is IdentifierNameSyntax n&&n.Identifier.ValueText=="Damage").ToList();
			var resetCalls=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.ArgumentList.Arguments.Count==1&&i.Expression is IdentifierNameSyntax n&&n.Identifier.ValueText=="ResetStaticImmunityMatching").ToList();
			if(calls.Count==0&&resetCalls.Count==0)continue;
			var rewritten=method.ReplaceNodes(calls,(o,r)=>(InvocationExpressionSyntax)SyntaxFactory.ParseExpression("global::Terraria.PortDiag.ProjectileBridge.ReferenceDamage(this,Damage)").WithTriviaFrom(o));
			var rewrittenResetCalls=rewritten.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.ArgumentList.Arguments.Count==1&&i.Expression is IdentifierNameSyntax n&&n.Identifier.ValueText=="ResetStaticImmunityMatching").ToList();
			rewritten=rewritten.ReplaceNodes(rewrittenResetCalls,(o,r)=>(InvocationExpressionSyntax)SyntaxFactory.ParseExpression("global::Terraria.PortDiag.ProjectileBridge.ReferenceResetStaticImmunity(this,"+o.ArgumentList.Arguments[0].Expression+")").WithTriviaFrom(o));cls=cls.ReplaceNode(method,rewritten);edits+=calls.Count+resetCalls.Count;
		}
		if(edits==0)
		{
			if(!texts[tree.FilePath].Contains("ProjectileBridge.ReferenceDamage(this,Damage)")){Console.Error.WriteLine("projectile-kill-damage-tape: no reference markers found");return 4;}
			Console.WriteLine("projectile-kill-damage-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;
		}
		var output=root.ReplaceNode(root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile"),cls).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-damage-tape "+(apply?"applied":"would apply")+": "+edits+" edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillPlayerBuffTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-player-buff-tape: KillCSharp missing");return 4;}
		bool marker=texts[tree.FilePath].Contains("ProjectileBridge.ReferencePlayerBuff(");
		var calls=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.ArgumentList.Arguments.Count==2&&i.Expression is MemberAccessExpressionSyntax ma&&ma.Name.Identifier.ValueText=="AddBuff"&&ma.Expression is IdentifierNameSyntax receiver&&receiver.Identifier.ValueText.StartsWith("player",StringComparison.Ordinal)).ToList();
		if(marker&&calls.Count!=0){Console.Error.WriteLine("projectile-kill-player-buff-tape: partial transformation");return 4;}
		if(marker){Console.WriteLine("projectile-kill-player-buff-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(calls.Count==0){Console.Error.WriteLine("projectile-kill-player-buff-tape: no Player.AddBuff calls found");return 4;}
		var rewritten=method.ReplaceNodes(calls,(original,current)=>
		{
			var member=(MemberAccessExpressionSyntax)original.Expression;string expression="global::Terraria.PortDiag.ProjectileBridge.ReferencePlayerBuff("+member.Expression+","+original.ArgumentList.Arguments[0].Expression+","+original.ArgumentList.Arguments[1].Expression+")";
			return (InvocationExpressionSyntax)SyntaxFactory.ParseExpression(expression).WithTriviaFrom(original);
		});
		var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-player-buff-tape "+(apply?"applied":"would apply")+": "+calls.Count+" edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillAchievementTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-achievement-tape: KillCSharp missing");return 4;}
		bool marker=texts[tree.FilePath].Contains("ProjectileBridge.ReferenceAchievement()");
		var calls=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(call=>
		{
			if(call.ArgumentList.Arguments.Count!=0||call.Expression is not MemberAccessExpressionSyntax complete||complete.Name.Identifier.ValueText!="Complete"||complete.Expression is not InvocationExpressionSyntax getCondition||getCondition.Expression is not MemberAccessExpressionSyntax member||member.Name.Identifier.ValueText!="GetCondition"||getCondition.ArgumentList.Arguments.Count!=2)return false;
			return getCondition.ArgumentList.Arguments[0].Expression.ToString()=="\"TO_INFINITY_AND_BEYOND\""&&getCondition.ArgumentList.Arguments[1].Expression.ToString()=="\"Do\"";
		}).ToList();
		if(marker&&calls.Count!=0){Console.Error.WriteLine("projectile-kill-achievement-tape: partial transformation");return 4;}
		if(marker){Console.WriteLine("projectile-kill-achievement-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(calls.Count!=1){Console.Error.WriteLine("projectile-kill-achievement-tape: expected one reviewed achievement call, found "+calls.Count);return 4;}
		var rewritten=method.ReplaceNode(calls[0],(InvocationExpressionSyntax)SyntaxFactory.ParseExpression("global::Terraria.PortDiag.ProjectileBridge.ReferenceAchievement()").WithTriviaFrom(calls[0]));
		var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-achievement-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillWiringTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-wiring-tape: KillCSharp missing");return 4;}
		bool marker=method.ToFullString().Contains("ProjectileBridge.ReferenceWiring(this, ps, pe, master)");
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>
		{
			string text=statement.ToFullString();return statement.Condition.ToString()=="localAI[0] == 1f && owner == Main.myPlayer"&&text.Contains("NetMessage.SendData(109",StringComparison.Ordinal)&&text.Contains("Wiring.MassWireOperation(ps, pe, master)",StringComparison.Ordinal);
		}).ToList();
		if(marker&&branches.Count!=0){Console.Error.WriteLine("projectile-kill-wiring-tape: partial transformation");return 4;}
		if(marker){Console.WriteLine("projectile-kill-wiring-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(branches.Count!=1){Console.Error.WriteLine("projectile-kill-wiring-tape: expected one reviewed branch, found "+branches.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceWiring(this, ps, pe, master);").WithTriviaFrom(branches[0]);
		var rewritten=method.ReplaceNode(branches[0],replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-wiring-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillChildTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-child-tape: KillCSharp missing");return 4;}
		string methodText=method.ToFullString();int markerCount=methodText.Split(new[]{"ProjectileBridge.ReferenceKillChildren("},StringSplitOptions.None).Length-1;
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>
		{
			string condition=statement.Condition.ToString();string body=statement.Statement.ToFullString();return (condition=="type == 641"||condition=="type == 643")&&body.Contains("Main.projectile",StringComparison.Ordinal)&&body.Contains(".Kill()",StringComparison.Ordinal);
		}).ToList();
		if(markerCount==2&&branches.Count==0){Console.WriteLine("projectile-kill-child-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(markerCount!=0||branches.Count!=2){Console.Error.WriteLine("projectile-kill-child-tape: partial/divergent transformation markers="+markerCount+" branches="+branches.Count);return 4;}
		var childTypes=branches.ToDictionary(branch=>branch.Statement.SpanStart,branch=>branch.Condition.ToString()=="type == 641"?642:644);
		var rewritten=method.ReplaceNodes(branches.Select(branch=>branch.Statement),(original,current)=>
			SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceKillChildren(owner, "+childTypes[original.SpanStart]+"); }").WithTriviaFrom(original));
		var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-child-tape "+(apply?"applied":"would apply")+": 2 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillRandomSpawnTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-random-spawn-tape: KillCSharp missing");return 4;}
		bool marker=method.ToFullString().Contains("ProjectileBridge.ReferenceRandomFrostburnSpawn(this)",StringComparison.Ordinal);
		var calls=method.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>
		{
			string text=statement.ToFullString();return text.Contains("NewProjectile(GetProjectileSource_FromThis()",StringComparison.Ordinal)&&text.Contains(", 953,",StringComparison.Ordinal)&&text.Contains("0.85f + Main.rand.NextFloat() * 1.15f",StringComparison.Ordinal);
		}).ToList();
		if(marker&&calls.Count==0){Console.WriteLine("projectile-kill-random-spawn-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(marker||calls.Count!=1){Console.Error.WriteLine("projectile-kill-random-spawn-tape: partial/divergent transformation marker="+marker+" calls="+calls.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceRandomFrostburnSpawn(this);").WithTriviaFrom(calls[0]);
		var rewritten=method.ReplaceNode(calls[0],replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-random-spawn-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillRandomCloudTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-random-cloud-tape: KillCSharp missing");return 4;}
		bool marker=method.ToFullString().Contains("ProjectileBridge.ReferenceRandomCloudSpawns(this)",StringComparison.Ordinal);
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>
		{
			string body=statement.Statement.ToFullString();return statement.Condition.ToString()=="Main.myPlayer == owner"&&body.Contains("Main.rand.Next(3, 6)",StringComparison.Ordinal)&&body.Contains("vector38",StringComparison.Ordinal)&&body.Contains(", 620,",StringComparison.Ordinal);
		}).ToList();
		if(marker&&branches.Count==0){Console.WriteLine("projectile-kill-random-cloud-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(marker||branches.Count!=1){Console.Error.WriteLine("projectile-kill-random-cloud-tape: partial/divergent transformation marker="+marker+" branches="+branches.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceRandomCloudSpawns(this); }").WithTriviaFrom(branches[0].Statement);
		var rewritten=method.ReplaceNode(branches[0].Statement,replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-random-cloud-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillNebulaTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-nebula-tape: KillCSharp missing");return 4;}
		string methodText=method.ToFullString();bool firstMarker=methodText.Contains("ProjectileBridge.ReferenceKillKeyedChildren(this, 618)",StringComparison.Ordinal),secondMarker=methodText.Contains("ProjectileBridge.ReferenceRandomNebulaSpawns(this)",StringComparison.Ordinal);
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>
		{
			string body=statement.Statement.ToFullString();return statement.Condition.ToString()=="Main.myPlayer == owner"&&body.Contains("Main.rand.Next(5, 9)",StringComparison.Ordinal)&&body.Contains("Main.projectile[num212]",StringComparison.Ordinal)&&body.Contains("vector37",StringComparison.Ordinal);
		}).ToList();
		if(firstMarker&&secondMarker&&branches.Count==0){Console.WriteLine("projectile-kill-nebula-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(firstMarker||secondMarker||branches.Count!=1){Console.Error.WriteLine("projectile-kill-nebula-tape: partial/divergent transformation markers="+firstMarker+"/"+secondMarker+" branches="+branches.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceKillKeyedChildren(this, 618); global::Terraria.PortDiag.ProjectileBridge.ReferenceRandomNebulaSpawns(this); }").WithTriviaFrom(branches[0].Statement);
		var rewritten=method.ReplaceNode(branches[0].Statement,replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-nebula-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillRainbowSlimeTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-rainbow-slime-tape: KillCSharp missing");return 4;}
		bool marker=method.ToFullString().Contains("ProjectileBridge.ReferenceRainbowSlimeDeath(this)",StringComparison.Ordinal);
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>statement.Condition.ToString()=="type == 587"&&statement.Statement.ToFullString().Contains("Main.hslToRgb(ai[1]",StringComparison.Ordinal)&&statement.Statement.ToFullString().Contains("Main.npc",StringComparison.Ordinal)).ToList();
		if(marker&&branches.Count==0){Console.WriteLine("projectile-kill-rainbow-slime-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(marker||branches.Count!=1){Console.Error.WriteLine("projectile-kill-rainbow-slime-tape: partial/divergent transformation marker="+marker+" branches="+branches.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceRainbowSlimeDeath(this); }").WithTriviaFrom(branches[0].Statement);
		var rewritten=method.ReplaceNode(branches[0].Statement,replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-rainbow-slime-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillAi147Tape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var kill=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);
		var service=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="AI_147_Explosion"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);
		if(kill==null||service==null){Console.Error.WriteLine("projectile-kill-ai147-tape: KillCSharp or AI_147_Explosion missing");return 4;}
		bool marker=kill.ToFullString().Contains("ProjectileBridge.ReferenceAi147Explosion(this)",StringComparison.Ordinal);
		var calls=kill.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>statement.Expression is InvocationExpressionSyntax invocation&&invocation.Expression.ToString()=="AI_147_Explosion"&&invocation.ArgumentList.Arguments.Count==0).ToList();
		bool isPrivate=service.Modifiers.Any(m=>m.IsKind(SyntaxKind.PrivateKeyword)),isInternal=service.Modifiers.Any(m=>m.IsKind(SyntaxKind.InternalKeyword));
		if(marker&&calls.Count==0&&isInternal&&!isPrivate){Console.WriteLine("projectile-kill-ai147-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(marker||calls.Count!=1||!isPrivate||isInternal){Console.Error.WriteLine("projectile-kill-ai147-tape: partial/divergent transformation marker="+marker+" calls="+calls.Count+" access="+service.Modifiers.ToFullString().Trim());return 4;}
		var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceAi147Explosion(this);").WithTriviaFrom(calls[0]);
		var rewrittenKill=kill.ReplaceNode(calls[0],replacement);cls=cls.ReplaceNode(kill,rewrittenKill);
		service=cls.Members.OfType<MethodDeclarationSyntax>().Single(m=>m.Identifier.ValueText=="AI_147_Explosion"&&m.ParameterList.Parameters.Count==0);
		var rewrittenService=service.WithModifiers(SyntaxFactory.TokenList(service.Modifiers.Select(token=>token.IsKind(SyntaxKind.PrivateKeyword)?SyntaxFactory.Token(token.LeadingTrivia,SyntaxKind.InternalKeyword,token.TrailingTrivia):token)));
		cls=cls.ReplaceNode(service,rewrittenService);var output=root.ReplaceNode(root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile"),cls).ToFullString();
		if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-ai147-tape "+(apply?"applied":"would apply")+": 2 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillType510Tape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-type510-tape: KillCSharp missing");return 4;}
		bool marker=method.ToFullString().Contains("ProjectileBridge.ReferenceType510Burst(this)",StringComparison.Ordinal);
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>statement.Condition.ToString()=="owner == Main.myPlayer"&&statement.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 510")&&statement.Statement.ToFullString().Contains("Main.rand.Next(20, 31)",StringComparison.Ordinal)&&statement.Statement.ToFullString().Contains("511 + Main.rand.Next(3)",StringComparison.Ordinal)).ToList();
		if(marker&&branches.Count==0){Console.WriteLine("projectile-kill-type510-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(marker||branches.Count!=1){Console.Error.WriteLine("projectile-kill-type510-tape: partial/divergent transformation marker="+marker+" branches="+branches.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceType510Burst(this); }").WithTriviaFrom(branches[0].Statement);
		var rewritten=method.ReplaceNode(branches[0].Statement,replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-type510-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillWorldRandomizationTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-world-randomization-tape: KillCSharp missing");return 4;}
		bool marker=method.ToFullString().Contains("ProjectileBridge.ReferenceWorldRandomization(this)",StringComparison.Ordinal);
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>statement.Condition.ToString()=="Main.netMode != 1"&&statement.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 868 || type == 869 || type == 996")&&statement.Statement.ToFullString().Contains("RandomizeTreeStyleBasedOnWorldPosition",StringComparison.Ordinal)&&statement.Statement.ToFullString().Contains("NetMessage.SendData(7)",StringComparison.Ordinal)).ToList();
		if(marker&&branches.Count==0){Console.WriteLine("projectile-kill-world-randomization-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(marker||branches.Count!=1){Console.Error.WriteLine("projectile-kill-world-randomization-tape: partial/divergent transformation marker="+marker+" branches="+branches.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceWorldRandomization(this); }").WithTriviaFrom(branches[0].Statement);
		var rewritten=method.ReplaceNode(branches[0].Statement,replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-world-randomization-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillType385Tape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-type385-tape: KillCSharp missing");return 4;}
		bool marker=method.ToFullString().Contains("ProjectileBridge.ReferenceType385Spawn(this)",StringComparison.Ordinal);
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>statement.Condition.ToString()=="owner == Main.myPlayer"&&statement.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 385")&&statement.Statement.ToFullString().Contains("NewProjectile(",StringComparison.Ordinal)&&statement.Statement.ToFullString().Contains("386",StringComparison.Ordinal)).ToList();
		if(marker&&branches.Count==0){Console.WriteLine("projectile-kill-type385-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(marker||branches.Count!=1){Console.Error.WriteLine("projectile-kill-type385-tape: partial/divergent transformation marker="+marker+" branches="+branches.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceType385Spawn(this); }").WithTriviaFrom(branches[0].Statement);
		var rewritten=method.ReplaceNode(branches[0].Statement,replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-type385-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillProjectileNetUpdateTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-projectile-net-update-tape: KillCSharp missing");return 4;}
		bool marker=method.ToFullString().Contains("ProjectileBridge.ReferenceProjectileNetUpdate(whoAmI)",StringComparison.Ordinal);
		var calls=method.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>statement.Expression is InvocationExpressionSyntax invocation&&invocation.Expression.ToString()=="NetMessage.SendData"&&invocation.ArgumentList.Arguments.Count>=5&&invocation.ArgumentList.Arguments[0].ToString()=="27"&&statement.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 1037 || type == 1049")).ToList();
		if(marker&&calls.Count==0){Console.WriteLine("projectile-kill-projectile-net-update-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(marker||calls.Count!=1){Console.Error.WriteLine("projectile-kill-projectile-net-update-tape: partial/divergent transformation marker="+marker+" calls="+calls.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceProjectileNetUpdate(whoAmI);").WithTriviaFrom(calls[0]);
		var rewritten=method.ReplaceNode(calls[0],replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-projectile-net-update-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillLegacyChildGroupTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-legacy-child-group-tape: KillCSharp missing");return 4;}
		int markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Count(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceLegacyChildGroup",StringComparison.Ordinal));
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>statement.Statement.ToFullString().Contains("NewProjectile(",StringComparison.Ordinal)&&((statement.Condition.ToString()=="Main.myPlayer == owner"&&statement.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 399"))||(statement.Condition.ToString()=="owner == Main.myPlayer && ai[1] == 1f"&&statement.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 1097")))).ToList();
		if(markers==2&&branches.Count==0){Console.WriteLine("projectile-kill-legacy-child-group-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(markers!=0||branches.Count!=2){Console.Error.WriteLine("projectile-kill-legacy-child-group-tape: partial/divergent transformation markers="+markers+" branches="+branches.Count);return 4;}
		var rewritten=method.ReplaceNodes(branches,(original,current)=>current.WithStatement(SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceLegacyChildGroup(this); }").WithTriviaFrom(current.Statement)));
		var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-legacy-child-group-tape "+(apply?"applied":"would apply")+": 2 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillType229ChildGroupTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-type229-child-group-tape: KillCSharp missing");return 4;}
		bool marker=method.DescendantNodes().OfType<IfStatementSyntax>().Any(statement=>statement.Condition.ToString()=="owner == Main.myPlayer"&&statement.Statement.ToFullString().Contains("ReferenceLegacyChildGroup",StringComparison.Ordinal)&&statement.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 229"));
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>statement.Condition.ToString()=="owner == Main.myPlayer"&&statement.Statement.ToFullString().Contains("NewProjectile(",StringComparison.Ordinal)&&statement.Statement.ToFullString().Contains("1128",StringComparison.Ordinal)&&statement.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 229")).ToList();
		if(marker&&branches.Count==0){Console.WriteLine("projectile-kill-type229-child-group-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(marker||branches.Count!=1){Console.Error.WriteLine("projectile-kill-type229-child-group-tape: partial/divergent transformation marker="+marker+" branches="+branches.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceLegacyChildGroup(this); }").WithTriviaFrom(branches[0].Statement);
		var rewritten=method.ReplaceNode(branches[0].Statement,replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-type229-child-group-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillType117ChildGroupTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-type117-child-group-tape: KillCSharp missing");return 4;}
		bool marker=method.DescendantNodes().OfType<IfStatementSyntax>().Any(statement=>statement.Condition.ToString()=="Main.myPlayer == owner"&&statement.Statement.ToFullString().Contains("ReferenceLegacyChildGroup",StringComparison.Ordinal)&&statement.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 117"));
		var branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(statement=>statement.Condition.ToString()=="Main.myPlayer == owner"&&statement.Statement.ToFullString().Contains("NewProjectile(",StringComparison.Ordinal)&&statement.Statement.ToFullString().Contains("1124",StringComparison.Ordinal)&&statement.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 117")).ToList();
		if(marker&&branches.Count==0){Console.WriteLine("projectile-kill-type117-child-group-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(marker||branches.Count!=1){Console.Error.WriteLine("projectile-kill-type117-child-group-tape: partial/divergent transformation marker="+marker+" branches="+branches.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceLegacyChildGroup(this); }").WithTriviaFrom(branches[0].Statement);
		var rewritten=method.ReplaceNode(branches[0].Statement,replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-type117-child-group-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillType99NetworkTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-type99-network-tape: KillCSharp missing");return 4;}
		Func<SyntaxNode,bool> inGroup=node=>node.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString().Contains("type == 99 || type == 1013",StringComparison.Ordinal));
		var markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceProjectileNetUpdate",StringComparison.Ordinal)&&inGroup(i)).ToList();
		var calls=method.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>statement.Expression is InvocationExpressionSyntax invocation&&invocation.Expression.ToString()=="NetMessage.SendData"&&invocation.ArgumentList.Arguments.Count>=5&&invocation.ArgumentList.Arguments[0].ToString()=="27"&&inGroup(statement)).ToList();
		if(markers.Count==1&&calls.Count==0){Console.WriteLine("projectile-kill-type99-network-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(markers.Count!=0||calls.Count!=1){Console.Error.WriteLine("projectile-kill-type99-network-tape: partial/divergent transformation markers="+markers.Count+" calls="+calls.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceProjectileNetUpdate(whoAmI);").WithTriviaFrom(calls[0]);
		var rewritten=method.ReplaceNode(calls[0],replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-type99-network-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillType99ItemTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-type99-item-tape: KillCSharp missing");return 4;}
		bool InTarget(SyntaxNode node)=>node.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString().StartsWith("type == 1057",StringComparison.Ordinal)||parent.Condition.ToString().StartsWith("type == 1014",StringComparison.Ordinal));
		bool InReturnTarget(SyntaxNode node)=>node.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString().Contains("type == 761 || type == 762",StringComparison.Ordinal));
		var markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceType99ItemDrop",StringComparison.Ordinal)&&InTarget(i)).ToList();
		var calls=method.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>statement.Expression is InvocationExpressionSyntax invocation&&invocation.Expression.ToString()=="Item.NewItem"&&InTarget(statement)).ToList();
		var returnMarkers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceReturnedItem",StringComparison.Ordinal)&&InReturnTarget(i)).ToList();
		var returnCalls=method.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>statement.Expression is InvocationExpressionSyntax invocation&&invocation.Expression.ToString()=="Item.RequestNewItem"&&InReturnTarget(statement)).ToList();
		if(markers.Count==2&&calls.Count==0&&returnMarkers.Count==1&&returnCalls.Count==0){Console.WriteLine("projectile-kill-type99-item-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(markers.Count!=0||calls.Count!=2||returnMarkers.Count!=0||returnCalls.Count!=1){Console.Error.WriteLine("projectile-kill-type99-item-tape: partial/divergent transformation markers="+markers.Count+" calls="+calls.Count+" returnMarkers="+returnMarkers.Count+" returnCalls="+returnCalls.Count);return 4;}
		var rewritten=method.ReplaceNodes(calls,(original,current)=>SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceType99ItemDrop(this,"+(current.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString().StartsWith("type == 1057",StringComparison.Ordinal))?"5523":"29")+");").WithTriviaFrom(current));
		var rewrittenReturnCalls=rewritten.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>statement.Expression is InvocationExpressionSyntax invocation&&invocation.Expression.ToString()=="Item.RequestNewItem"&&InReturnTarget(statement)).ToList();
		rewritten=rewritten.ReplaceNodes(rewrittenReturnCalls,(original,current)=>SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceReturnedItem(this,num800);").WithTriviaFrom(current));
		var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-type99-item-tape "+(apply?"applied":"would apply")+": 3 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillType99WorldTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-type99-world-tape: KillCSharp missing");return 4;}
		bool InTarget(SyntaxNode node)=>node.Ancestors().OfType<IfStatementSyntax>().Any(parent=>parent.Condition.ToString()=="type == 1048");
		var markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceWorldSpread",StringComparison.Ordinal)&&InTarget(i)).ToList();
		var calls=method.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>statement.Expression is InvocationExpressionSyntax invocation&&invocation.Expression.ToString()=="Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks"&&InTarget(statement)).ToList();
		if(markers.Count==1&&calls.Count==0){Console.WriteLine("projectile-kill-type99-world-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(markers.Count!=0||calls.Count!=1){Console.Error.WriteLine("projectile-kill-type99-world-tape: partial/divergent transformation markers="+markers.Count+" calls="+calls.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceWorldSpread(this,pt,2f,7);").WithTriviaFrom(calls[0]);
		var rewritten=method.ReplaceNode(calls[0],replacement);var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-type99-world-tape "+(apply?"applied":"would apply")+": 1 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillType1053LavaTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="LavaBoulderExplosion"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-type1053-lava-tape: LavaBoulderExplosion missing");return 4;}
		bool isPrivate=method.Modifiers.Any(m=>m.IsKind(SyntaxKind.PrivateKeyword)),isInternal=method.Modifiers.Any(m=>m.IsKind(SyntaxKind.InternalKeyword));
		var markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceType1053PlaceLava",StringComparison.Ordinal)).ToList();
		var calls=method.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>statement.Expression is InvocationExpressionSyntax invocation&&invocation.Expression.ToString()=="WorldGen.PlaceLiquid").ToList();
		if(isInternal&&markers.Count==1&&calls.Count==0){Console.WriteLine("projectile-kill-type1053-lava-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(!isPrivate||isInternal||markers.Count!=0||calls.Count!=1){Console.Error.WriteLine("projectile-kill-type1053-lava-tape: partial/divergent transformation private="+isPrivate+" internal="+isInternal+" markers="+markers.Count+" calls="+calls.Count);return 4;}
		var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceType1053PlaceLava(i,j,1,byte.MaxValue);").WithTriviaFrom(calls[0]);
		var rewritten=method.ReplaceNode(calls[0],replacement).WithModifiers(SyntaxFactory.TokenList(method.Modifiers.Select(token=>token.IsKind(SyntaxKind.PrivateKeyword)?SyntaxFactory.Token(token.LeadingTrivia,SyntaxKind.InternalKeyword,token.TrailingTrivia):token)));
		var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-type1053-lava-tape "+(apply?"applied":"would apply")+": 2 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillGeodeTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		SyntaxNode root=tree.GetRoot();int edits=0;
		var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-geode-tape: KillCSharp missing");return 4;}
		var geodeMarkers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceGeodeDrop",StringComparison.Ordinal)).ToList();
		var geodeCalls=method.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>statement.Expression is InvocationExpressionSyntax invocation&&invocation.Expression.ToString()=="DropGeodeGems").ToList();
		if(!((geodeMarkers.Count==1&&geodeCalls.Count==0)||(geodeMarkers.Count==0&&geodeCalls.Count==1))){Console.Error.WriteLine("projectile-kill-geode-tape: divergent geode markers="+geodeMarkers.Count+" calls="+geodeCalls.Count);return 4;}
		if(geodeCalls.Count==1){var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceGeodeDrop(this);").WithTriviaFrom(geodeCalls[0]);var rewritten=method.ReplaceNode(geodeCalls[0],replacement);root=root.ReplaceNode(method,rewritten);edits++;}
		cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");method=cls.Members.OfType<MethodDeclarationSyntax>().Single(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);
		var randomMarkers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceType1078RandomItem",StringComparison.Ordinal)).ToList();
		var randomBranches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>i.Condition.ToString().Contains("Main.rand.Next(16)")&&i.Statement.ToString().Contains("Item.NewItem")).ToList();
		if(!((randomMarkers.Count==1&&randomBranches.Count==0)||(randomMarkers.Count==0&&randomBranches.Count==1))){Console.Error.WriteLine("projectile-kill-geode-tape: divergent type1078 markers="+randomMarkers.Count+" branches="+randomBranches.Count);return 4;}
		if(randomBranches.Count==1){var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceType1078RandomItem(this);").WithTriviaFrom(randomBranches[0]);var rewritten=method.ReplaceNode(randomBranches[0],replacement);root=root.ReplaceNode(method,rewritten);edits++;}
		cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");method=cls.Members.OfType<MethodDeclarationSyntax>().Single(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);
		var type655Markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceType655Spawns",StringComparison.Ordinal)).ToList();
		var type655Branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>i.Condition.ToString()=="Main.netMode != 1"&&i.Statement.ToString().Contains("1124")&&i.Statement.ToString().Contains("NPC.NewNPC")).ToList();
		if(!((type655Markers.Count==1&&type655Branches.Count==0)||(type655Markers.Count==0&&type655Branches.Count==1))){Console.Error.WriteLine("projectile-kill-geode-tape: divergent type655 markers="+type655Markers.Count+" branches="+type655Branches.Count);return 4;}
		if(type655Branches.Count==1){var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceType655Spawns(this);").WithTriviaFrom(type655Branches[0]);var rewritten=method.ReplaceNode(type655Branches[0],replacement);root=root.ReplaceNode(method,rewritten);edits++;}
		cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");method=cls.Members.OfType<MethodDeclarationSyntax>().Single(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);
		var type723Markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceType723ItemDrop",StringComparison.Ordinal)).ToList();
		var type723Calls=method.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(statement=>statement.Expression is InvocationExpressionSyntax invocation&&invocation.Expression.ToString()=="Item.RequestNewItem"&&invocation.ArgumentList.ToString().Contains("4143")).ToList();
		if(!((type723Markers.Count==1&&type723Calls.Count==0)||(type723Markers.Count==0&&type723Calls.Count==1))){Console.Error.WriteLine("projectile-kill-geode-tape: divergent type723 markers="+type723Markers.Count+" calls="+type723Calls.Count);return 4;}
		if(type723Calls.Count==1){var replacement=SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceType723ItemDrop(this);").WithTriviaFrom(type723Calls[0]);var rewritten=method.ReplaceNode(type723Calls[0],replacement);root=root.ReplaceNode(method,rewritten);edits++;}
		cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");method=cls.Members.OfType<MethodDeclarationSyntax>().Single(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);
		var magic91Markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceLegacyMagic91Spawn",StringComparison.Ordinal)&&i.Ancestors().OfType<IfStatementSyntax>().First().Condition.ToString().Contains("type == 91")&&i.Ancestors().OfType<IfStatementSyntax>().First().Condition.ToString().Contains("type == 92")).ToList();
		var magic91Branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>i.Condition.ToString().Contains("type == 91")&&i.Condition.ToString().Contains("type == 92")&&i.Condition.ToString().Contains("owner == Main.myPlayer")&&i.Statement.ToString().Contains("NewProjectile")).ToList();
		bool magic91Guarded=magic91Markers.Count==1&&magic91Markers[0].Ancestors().OfType<IfStatementSyntax>().First().Condition.ToString().Contains("owner == Main.myPlayer");
		if(!((magic91Markers.Count==1&&magic91Branches.Count==0)||(magic91Markers.Count==0&&magic91Branches.Count==1))){Console.Error.WriteLine("projectile-kill-geode-tape: divergent magic91 markers="+magic91Markers.Count+" branches="+magic91Branches.Count);return 4;}
		if(magic91Branches.Count==1){var branch=magic91Branches[0];var replacement=SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceLegacyMagic91Spawn(this); }").WithTriviaFrom(branch.Statement);var rewritten=method.ReplaceNode(branch.Statement,replacement);root=root.ReplaceNode(method,rewritten);edits++;}
		else if(magic91Markers.Count==1&&!magic91Guarded){var statement=magic91Markers[0].Ancestors().OfType<ExpressionStatementSyntax>().First();var replacement=SyntaxFactory.ParseStatement("if ((type == 91 || (type == 92 && ai[0] > 0f)) && owner == Main.myPlayer) { global::Terraria.PortDiag.ProjectileBridge.ReferenceLegacyMagic91Spawn(this); }").WithTriviaFrom(statement);var rewritten=method.ReplaceNode(statement,replacement);root=root.ReplaceNode(method,rewritten);edits++;}
		cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");method=cls.Members.OfType<MethodDeclarationSyntax>().Single(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);
		var magic89Markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceLegacyMagic91Spawn",StringComparison.Ordinal)&&i.Ancestors().OfType<IfStatementSyntax>().First().Condition.ToString().Contains("type == 89")&&i.Ancestors().OfType<IfStatementSyntax>().First().Condition.ToString().Contains("owner == Main.myPlayer")).ToList();
		var magic89Branches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>i.Condition.ToString().Contains("type == 89")&&i.Condition.ToString().Contains("owner == Main.myPlayer")&&i.Statement.ToString().Contains("NewProjectile")).ToList();
		if(!((magic89Markers.Count==1&&magic89Branches.Count==0)||(magic89Markers.Count==0&&magic89Branches.Count==1))){Console.Error.WriteLine("projectile-kill-geode-tape: divergent magic89 markers="+magic89Markers.Count+" branches="+magic89Branches.Count);return 4;}
		if(magic89Branches.Count==1){var branch=magic89Branches[0];var replacement=SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceLegacyMagic91Spawn(this); }").WithTriviaFrom(branch.Statement);var rewritten=method.ReplaceNode(branch.Statement,replacement);root=root.ReplaceNode(method,rewritten);edits++;}
		if(edits==0){Console.WriteLine("projectile-kill-geode-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}var output=root.ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-geode-tape "+(apply?"applied":"would apply")+": "+edits+" edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillComplexLegacyTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-complex-legacy-tape: KillCSharp missing");return 4;}
		var markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceComplexLegacySpawn",StringComparison.Ordinal)).ToList();
		var targetBranches=method.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>i.Condition.ToString()=="type == 306"||i.Condition.ToString()=="type == 469"||i.Condition.ToString()=="type == 183").ToList();
		var branches=targetBranches.SelectMany(target=>target.Statement.DescendantNodesAndSelf().OfType<IfStatementSyntax>()).Where(i=>i.Condition.ToString()=="owner == Main.myPlayer"&&i.Statement.ToString().Contains("NewProjectile")).ToList();
		if(markers.Count==3&&branches.Count==0){Console.WriteLine("projectile-kill-complex-legacy-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(markers.Count!=0||branches.Count!=3){Console.Error.WriteLine("projectile-kill-complex-legacy-tape: partial/divergent transformation markers="+markers.Count+" branches="+branches.Count+" lines="+string.Join(",",branches.Select(branch=>(branch.GetLocation().GetLineSpan().StartLinePosition.Line+1).ToString())));return 4;}
		var rewritten=method.ReplaceNodes(branches,(original,current)=>current.WithStatement(SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceComplexLegacySpawn(this); }").WithTriviaFrom(current.Statement)));
		var output=root.ReplaceNode(method,rewritten).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-complex-legacy-tape "+(apply?"applied":"would apply")+": 3 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillFinalLegacyTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-final-legacy-tape: KillCSharp missing");return 4;}
		var effectsMethod=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="Kill_ExplodeTiles"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(effectsMethod==null){Console.Error.WriteLine("projectile-kill-final-legacy-tape: Kill_ExplodeTiles missing");return 4;}
		var type246=method.DescendantNodes().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString()=="type == 246");
		var child=type246==null?null:type246.Statement.DescendantNodesAndSelf().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString()=="owner == Main.myPlayer");
		var area=method.DescendantNodes().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString()=="owner == Main.myPlayer && (type == 370 || type == 371 || type == 936)");
		var converts=effectsMethod.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>matchesLegacyConvertType(i.Condition.ToString())&&(i.Statement.ToString().Contains("WorldGen.Convert",StringComparison.Ordinal)||i.Statement.ToString().Contains("ReferenceWorldConvert",StringComparison.Ordinal))).ToList();
		if(child==null||area==null||converts.Count!=3){Console.Error.WriteLine("projectile-kill-final-legacy-tape: target branch missing type246="+(type246!=null)+" child="+(child!=null)+" area="+(area!=null)+" converts="+converts.Count);return 4;}
		bool childMarker=child.Statement.ToString().Contains("ReferenceLegacyChildGroup",StringComparison.Ordinal),areaMarker=area.Statement.ToString().Contains("ReferenceAreaBuff",StringComparison.Ordinal);
		bool childRaw=child.Statement.ToString().Contains("NewProjectile",StringComparison.Ordinal),areaRaw=area.Statement.ToString().Contains("ApplyBuffTo",StringComparison.Ordinal);
		int markers=(childMarker?1:0)+(areaMarker?1:0)+converts.Count(i=>i.Statement.ToString().Contains("ReferenceWorldConvert",StringComparison.Ordinal)),raw=(childRaw?1:0)+(areaRaw?1:0)+converts.Count(i=>i.Statement.ToString().Contains("WorldGen.Convert",StringComparison.Ordinal));
		if(markers==5&&raw==0){Console.WriteLine("projectile-kill-final-legacy-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(markers!=0||raw!=5){Console.Error.WriteLine("projectile-kill-final-legacy-tape: partial/divergent transformation markers="+markers+" raw="+raw);return 4;}
		var rewrittenKill=method.ReplaceNodes(new[]{child,area},(original,current)=>{string call=current.Condition.ToString()=="owner == Main.myPlayer"?"ReferenceLegacyChildGroup":"ReferenceAreaBuff";return current.WithStatement(SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge."+call+"(this); }").WithTriviaFrom(current.Statement));});
		root=root.ReplaceNode(method,rewrittenKill);cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");effectsMethod=cls.Members.OfType<MethodDeclarationSyntax>().Single(m=>m.Identifier.ValueText=="Kill_ExplodeTiles"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);converts=effectsMethod.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>matchesLegacyConvertType(i.Condition.ToString())&&i.Statement.ToString().Contains("WorldGen.Convert",StringComparison.Ordinal)).ToList();
		var rewrittenEffects=effectsMethod.ReplaceNodes(converts,(original,current)=>current.WithStatement(SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceWorldConvert(this); }").WithTriviaFrom(current.Statement)));root=root.ReplaceNode(effectsMethod,rewrittenEffects);
		var output=root.ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-final-legacy-tape "+(apply?"applied":"would apply")+": 5 edit(s) in 1 file(s)");return 0;

		bool matchesLegacyConvertType(string condition) => condition=="type == 69"||condition=="type == 70"||condition=="type == 621";
	}

	private static int RewriteProjectileKillK01Tape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-k01-tape: KillCSharp missing");return 4;}
		int edits=0;
		var webRaw=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression is IdentifierNameSyntax n&&n.Identifier.ValueText=="SpawnWebs"&&i.ArgumentList.Arguments.Count==0).ToList();
		var webMarker=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceSpawnWebs",StringComparison.Ordinal)).ToList();
		if(!((webRaw.Count==1&&webMarker.Count==0)||(webRaw.Count==0&&webMarker.Count==1))){Console.Error.WriteLine("projectile-kill-k01-tape: divergent webs raw="+webRaw.Count+" marker="+webMarker.Count);return 4;}
		if(webRaw.Count==1){method=method.ReplaceNode(webRaw[0],(InvocationExpressionSyntax)SyntaxFactory.ParseExpression("global::Terraria.PortDiag.ProjectileBridge.ReferenceSpawnWebs(this)").WithTriviaFrom(webRaw[0]));edits++;}
		var lightning=method.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>i.Condition.ToString()=="type == 1122"||i.Condition.ToString()=="type == 1091 || type == 1117").ToList();
		var rawLightning=new List<IfStatementSyntax>();foreach(var branch in lightning)
		{
			bool marked=branch.Statement.ToString().Contains("ReferenceLightningDeath",StringComparison.Ordinal),raw=branch.Statement.ToString().Contains("LightningGenerator",StringComparison.Ordinal);
			if(marked==raw){Console.Error.WriteLine("projectile-kill-k01-tape: divergent lightning "+branch.Condition);return 4;}
			if(raw)rawLightning.Add(branch);
		}
		if(rawLightning.Count!=0){method=method.ReplaceNodes(rawLightning,(original,current)=>current.WithStatement(SyntaxFactory.ParseStatement("{ global::Terraria.PortDiag.ProjectileBridge.ReferenceLightningDeath(this,Damage,SelfHurtPlayers); }").WithTriviaFrom(current.Statement)));edits+=rawLightning.Count;}
		var type1080=method.DescendantNodes().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString()=="type == 1080"&&i.Statement.ToString().Contains("active = false",StringComparison.Ordinal));if(type1080==null){Console.Error.WriteLine("projectile-kill-k01-tape: type 1080 branch missing");return 4;}
		var buffRaw=type1080.Statement.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression is IdentifierNameSyntax n&&n.Identifier.ValueText=="ApplyBuffTo"&&i.ArgumentList.Arguments.Count==3).ToList();
		var buffMarker=type1080.Statement.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferencePlayerBuff",StringComparison.Ordinal)).ToList();
		if(!((buffRaw.Count==1&&buffMarker.Count==0)||(buffRaw.Count==0&&buffMarker.Count==1))){Console.Error.WriteLine("projectile-kill-k01-tape: divergent 1080 buff raw="+buffRaw.Count+" marker="+buffMarker.Count);return 4;}
		if(buffRaw.Count==1){method=method.ReplaceNode(buffRaw[0],(InvocationExpressionSyntax)SyntaxFactory.ParseExpression("global::Terraria.PortDiag.ProjectileBridge.ReferencePlayerBuff(Main.player[Main.myPlayer],120,600)").WithTriviaFrom(buffRaw[0]));edits++;}
		bool hasPresentation=cls.Members.OfType<MethodDeclarationSyntax>().Any(m=>m.Identifier.ValueText=="KillK01Presentation"&&m.ParameterList.Parameters.Count==1);
		MemberDeclarationSyntax presentation=null;
		if(!hasPresentation)
		{
			string Whole(string condition){var branch=method.DescendantNodes().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString()==condition);if(branch==null)throw new InvalidOperationException("projectile-kill-k01-tape: presentation branch missing "+condition);return branch.Statement.ToString();}
			string Tail(string condition){var branch=method.DescendantNodes().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString()==condition);if(branch?.Statement is not BlockSyntax block)throw new InvalidOperationException("projectile-kill-k01-tape: damage presentation branch missing "+condition);var resize=block.Statements.Select((statement,index)=>(statement,index)).Where(pair=>pair.statement.DescendantNodesAndSelf().OfType<InvocationExpressionSyntax>().Any(i=>(i.Expression is IdentifierNameSyntax n&&n.Identifier.ValueText=="Resize")||(i.Expression is MemberAccessExpressionSyntax ma&&ma.Name.Identifier.ValueText=="Resize"))).Select(pair=>pair.index).ToList();if(resize.Count!=2)throw new InvalidOperationException("projectile-kill-k01-tape: expected two Resize calls in "+condition);return "{"+string.Join("\n",block.Statements.Skip(resize[1]+1).Select(s=>s.ToFullString()))+"}";}
			string source="internal void KillK01Presentation(int recipe){switch(recipe){"
				+"case 192:"+Tail("type == 79")+"return;"
				+"case 193:"+Tail("type == 16")+"return;"
				+"case 194:"+Tail("type == 34")+"return;"
				+"case 195:"+Whole("type == 985")+"return;"
				+"case 196:"+Whole("type == 932")+"return;"
				+"case 197:"+Whole("type == 931 || type == 1039")+"return;"
				+"case 198:"+Whole("type == 1047")+"return;"
				+"default: throw new global::System.ArgumentOutOfRangeException(nameof(recipe));}}";
			presentation=SyntaxFactory.ParseMemberDeclaration(source);if(presentation==null||presentation.ContainsDiagnostics){Console.Error.WriteLine("projectile-kill-k01-tape: generated presentation adapter did not parse: "+string.Join(" | ",presentation?.GetDiagnostics().Select(d=>d.ToString())??Array.Empty<string>()));return 4;}edits++;
		}
		if(edits==0){Console.WriteLine("projectile-kill-k01-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		var originalMethod=root.DescendantNodes().OfType<MethodDeclarationSyntax>().Single(m=>m.Identifier.ValueText=="KillCSharp"&&m.Parent is ClassDeclarationSyntax c&&c.Identifier.ValueText=="Projectile");var rewrittenRoot=root.ReplaceNode(originalMethod,method);if(presentation!=null){var rewrittenClass=rewrittenRoot.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");rewrittenRoot=rewrittenRoot.ReplaceNode(rewrittenClass,rewrittenClass.AddMembers(presentation));}
		var output=rewrittenRoot.ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-k01-tape "+(apply?"applied":"would apply")+": "+edits+" edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillK02K03Tape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-k02-k03-tape: KillCSharp missing");return 4;}
		bool hasService=cls.Members.OfType<MethodDeclarationSyntax>().Any(m=>m.Identifier.ValueText=="KillK23Service"),hasPresentation=cls.Members.OfType<MethodDeclarationSyntax>().Any(m=>m.Identifier.ValueText=="KillK23Presentation");
		if(hasService!=hasPresentation){Console.Error.WriteLine("projectile-kill-k02-k03-tape: partial helper transformation");return 4;}
		if(hasService)
		{
			int markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Count(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceK23Service",StringComparison.Ordinal));
			if(markers!=11){Console.Error.WriteLine("projectile-kill-k02-k03-tape: divergent service marker count "+markers);return 4;}
			Console.WriteLine("projectile-kill-k02-k03-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;
		}
		IfStatementSyntax Find(string condition,string contains=null)
		{
			var candidates=method.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>i.Condition.ToString()==condition&&(contains==null||i.Statement.ToString().Contains(contains,StringComparison.Ordinal))).ToList();
			if(candidates.Count!=1)throw new InvalidOperationException("projectile-kill-k02-k03-tape: expected one branch "+condition+"/"+contains+", got "+candidates.Count);return candidates[0];
		}
		// Capture the exact managed-service bodies before replacing them with recording facades.
		var b629=Find("type == 629 && Main.netMode != 1");string s1=b629.Statement.ToString();
		var b567=method.DescendantNodes().OfType<IfStatementSyntax>().Single(i=>i.Condition.ToString().Contains("type == 567 || type == 568",StringComparison.Ordinal)&&i.Statement.ToString().Contains("Main.rand.Next(569, 572)",StringComparison.Ordinal));string s2=b567.Statement.ToString();
		var b483=Find("type == 483");var i483=b483.Statement.DescendantNodes().OfType<IfStatementSyntax>().Single(i=>i.Condition.ToString()=="owner == Main.myPlayer"&&i.Statement.ToString().Contains("num343",StringComparison.Ordinal));string s3=i483.Statement.ToString();
		var b521=Find("type == 521");var i521=b521.Statement.DescendantNodes().OfType<IfStatementSyntax>().Single(i=>i.Condition.ToString()=="Main.myPlayer == owner");string s4=i521.Statement.ToString();
		var b709=Find("type == 459 || type == 709");var i709=b709.Statement.DescendantNodes().OfType<IfStatementSyntax>().Single(i=>i.Condition.ToString()=="type == 709 && Main.myPlayer == owner");string s5=i709.Statement.ToString();
		var b453=Find("owner != Main.myPlayer && type == 453 && Main.player[owner].mount.AbilityActive");string s6=b453.Statement.ToString();
		var b441=Find("type == 441");string s7=b441.Statement.ToString();
		var b444=Find("type == 444");var i444=b444.Statement.DescendantNodes().OfType<IfStatementSyntax>().Single(i=>i.Condition.ToString()=="owner == Main.myPlayer");string s8=i444.Statement.ToString();
		var b639=Find("type == 639 || type == 640");var i639=b639.Statement.DescendantNodes().OfType<IfStatementSyntax>().Single(i=>i.Condition.ToString()=="owner == Main.myPlayer && type == 639");string s9=i639.Statement.ToString().Replace("num + 1","originalTimeLeft + 1");
		var b442=Find("type == 442");var i442=b442.Statement.DescendantNodes().OfType<IfStatementSyntax>().Single(i=>i.Condition.ToString()=="Main.myPlayer == owner");string s10=i442.Statement.ToString();
		var b669=Find("type == 669");var block669=(BlockSyntax)b669.Statement;int serviceStart=block669.Statements.Select((s,i)=>(s,i)).Single(p=>p.s.ToString().StartsWith("Player player2",StringComparison.Ordinal)).i;int serviceEnd=block669.Statements.Select((s,i)=>(s,i)).Single(p=>p.s is IfStatementSyntax iff&&iff.Condition.ToString()=="Main.netMode != 1").i;string s11="{"+string.Join("\n",block669.Statements.Skip(serviceStart).Take(serviceEnd-serviceStart+1).Select(s=>s.ToFullString()))+"}";

		void ReplaceBranch(string condition,string contains,int service,string argument)
		{
			var branch=Find(condition,contains);method=method.ReplaceNode(branch.Statement,SyntaxFactory.ParseStatement("{global::Terraria.PortDiag.ProjectileBridge.ReferenceK23Service(this,"+service+","+argument+");}").WithTriviaFrom(branch.Statement));
		}
		ReplaceBranch("type == 629 && Main.netMode != 1",null,1,"num");
		var r567=method.DescendantNodes().OfType<IfStatementSyntax>().Single(i=>i.Condition.ToString().Contains("type == 567 || type == 568",StringComparison.Ordinal)&&i.Statement.ToString().Contains("Main.rand.Next(569, 572)",StringComparison.Ordinal));method=method.ReplaceNode(r567.Statement,SyntaxFactory.ParseStatement("{global::Terraria.PortDiag.ProjectileBridge.ReferenceK23Service(this,2,num);}").WithTriviaFrom(r567.Statement));
		void ReplaceNested(string parentCondition,string parentContains,string nestedCondition,string nestedContains,int service)
		{
			var parent=Find(parentCondition,parentContains);var nested=parent.Statement.DescendantNodes().OfType<IfStatementSyntax>().Single(i=>i.Condition.ToString()==nestedCondition&&(nestedContains==null||i.Statement.ToString().Contains(nestedContains,StringComparison.Ordinal)));method=method.ReplaceNode(nested.Statement,SyntaxFactory.ParseStatement("{global::Terraria.PortDiag.ProjectileBridge.ReferenceK23Service(this,"+service+",num);}").WithTriviaFrom(nested.Statement));
		}
		ReplaceNested("type == 483",null,"owner == Main.myPlayer","num343",3);
		ReplaceNested("type == 521",null,"Main.myPlayer == owner",null,4);
		ReplaceNested("type == 459 || type == 709",null,"type == 709 && Main.myPlayer == owner",null,5);
		ReplaceBranch("owner != Main.myPlayer && type == 453 && Main.player[owner].mount.AbilityActive",null,6,"num");
		ReplaceBranch("type == 441",null,7,"num");
		ReplaceNested("type == 444",null,"owner == Main.myPlayer",null,8);
		ReplaceNested("type == 639 || type == 640",null,"owner == Main.myPlayer && type == 639",null,9);
		ReplaceNested("type == 442",null,"Main.myPlayer == owner",null,10);
		b669=Find("type == 669");block669=(BlockSyntax)b669.Statement;serviceStart=block669.Statements.Select((s,i)=>(s,i)).Single(p=>p.s.ToString().StartsWith("Player player2",StringComparison.Ordinal)).i;serviceEnd=block669.Statements.Select((s,i)=>(s,i)).Single(p=>p.s is IfStatementSyntax iff&&iff.Condition.ToString()=="Main.netMode != 1").i;var statements669=block669.Statements.Take(serviceStart).Concat(new[]{SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceK23Service(this,11,num);")}).Concat(block669.Statements.Skip(serviceEnd+1));method=method.ReplaceNode(block669,block669.WithStatements(SyntaxFactory.List(statements669)));

		string serviceSource="internal void KillK23Service(int service,int originalTimeLeft){switch(service){"
			+"case 1:"+s1+"return;case 2:"+s2+"return;case 3:"+s3+"return;case 4:"+s4+"return;case 5:"+s5+"return;case 6:"+s6+"return;case 7:"+s7+"return;case 8:"+s8+"return;case 9:"+s9+"return;case 10:"+s10+"return;case 11:"+s11+"return;default:throw new global::System.ArgumentOutOfRangeException(nameof(service));}}";
		var serviceMember=SyntaxFactory.ParseMemberDeclaration(serviceSource);if(serviceMember==null||serviceMember.ContainsDiagnostics){Console.Error.WriteLine("projectile-kill-k02-k03-tape: service helper parse failed: "+string.Join(" | ",serviceMember?.GetDiagnostics().Select(d=>d.ToString())??Array.Empty<string>()));return 4;}
		string Whole(string condition,string contains=null){var branch=Find(condition,contains);return branch.Statement.ToString();}
		var type711=method.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>i.Condition.ToString()=="type == 711").ToList();if(type711.Count!=2){Console.Error.WriteLine("projectile-kill-k02-k03-tape: expected two type-711 branches");return 4;}string p711="{"+string.Join("\n",type711.Select(i=>i.Statement.ToString()))+"}";
		string p472=Whole("type == 472","Dust.NewDust(position, width, height, 30)");
		string presentationSource="internal void KillK23Presentation(int recipe){int num=0;switch(recipe){"
			+"case 199:"+p711+"return;case 200:"+Whole("type == 669")+"return;case 201:"+Whole("type == 405")+"return;case 202:"+Whole("type == 501")+"return;case 203:"+Whole("type == 410")+"return;"
			+"case 204:"+Whole("type == 452")+"return;case 205:"+Whole("type == 454")+"return;case 206:"+Whole("type == 467")+"return;case 207:"+Whole("type == 468")+"return;"
			+"case 208:"+Whole("type == 485")+"return;case 209:"+Whole("type == 484")+"return;case 210:"+Whole("type == 483")+"return;case 211:"+Whole("type == 523")+"return;"
			+"case 212:"+Whole("type == 522")+"return;case 213:"+Whole("type == 521")+"return;case 214:"+Whole("type == 520")+"return;case 215:"+Whole("type == 459 || type == 709")+"return;"
			+"case 216:"+Whole("type == 444")+"return;case 217:"+p472+"return;case 218:"+Whole("type == 639 || type == 640")+"return;case 219:"+Whole("type == 684")+"return;"
			+"case 220:"+Whole("type == 435")+"return;case 221:"+Whole("type == 732")+"return;case 222:"+Whole("type == 682")+"return;case 223:"+Whole("type == 436")+"return;"
			+"case 224:"+Whole("type == 462")+"return;case 225:"+Whole("type == 442")+"return;case 226:"+Whole("type == 440")+"return;case 227:"+Whole("type == 606")+"return;"
			+"case 228:"+Whole("type == 449")+"return;case 229:"+Whole("type == 495")+"return;case 230:"+Whole("type == 497")+"return;case 231:"+Whole("type == 448")+"return;"
			+"default:throw new global::System.ArgumentOutOfRangeException(nameof(recipe));}}";
		var presentationMember=SyntaxFactory.ParseMemberDeclaration(presentationSource);if(presentationMember==null||presentationMember.ContainsDiagnostics){Console.Error.WriteLine("projectile-kill-k02-k03-tape: presentation helper parse failed: "+string.Join(" | ",presentationMember?.GetDiagnostics().Select(d=>d.ToString())??Array.Empty<string>()));return 4;}
		var originalMethod=root.DescendantNodes().OfType<MethodDeclarationSyntax>().Single(m=>m.Identifier.ValueText=="KillCSharp"&&m.Parent is ClassDeclarationSyntax c&&c.Identifier.ValueText=="Projectile");var rewrittenRoot=root.ReplaceNode(originalMethod,method);var rewrittenClass=rewrittenRoot.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");rewrittenRoot=rewrittenRoot.ReplaceNode(rewrittenClass,rewrittenClass.AddMembers(serviceMember,presentationMember));
		var output=rewrittenRoot.ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-kill-k02-k03-tape "+(apply?"applied":"would apply")+": 13 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillGenericStateTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-generic-state-tape: KillCSharp missing");return 4;}
		bool hasSeraph=cls.Members.OfType<MethodDeclarationSyntax>().Any(m=>m.Identifier.ValueText=="KillSeraphPresentation"),hasBobber=cls.Members.OfType<MethodDeclarationSyntax>().Any(m=>m.Identifier.ValueText=="KillBobberReward");
		int seraphMarkers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Count(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceSeraphDeath",StringComparison.Ordinal));
		int bobberMarkers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Count(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceBobberReward",StringComparison.Ordinal));
		if(hasSeraph&&hasBobber&&seraphMarkers==1&&bobberMarkers==1){Console.WriteLine("projectile-kill-generic-state-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(hasSeraph||hasBobber||seraphMarkers!=0||bobberMarkers!=0){Console.Error.WriteLine("projectile-kill-generic-state-tape: partial/divergent helpers="+hasSeraph+"/"+hasBobber+" markers="+seraphMarkers+"/"+bobberMarkers);return 4;}
		var seraph=method.DescendantNodes().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString()=="aiStyle == 1 && new AI_001_Features(ai[2]).SeraphNecklaced");
		var bobber=method.DescendantNodes().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString()=="Main.myPlayer == owner && bobber");
		if(seraph?.Statement is not BlockSyntax seraphBody||bobber?.Statement is not BlockSyntax){Console.Error.WriteLine("projectile-kill-generic-state-tape: source branches missing");return 4;}
		var seraphHelper=SyntaxFactory.ParseMemberDeclaration("internal void KillSeraphPresentation()"+seraphBody.ToFullString());
		var bobberHelper=SyntaxFactory.ParseMemberDeclaration("internal void KillBobberReward(int item){PopupText.ClearSonarText();if(item>=0)AI_061_FishingBobber_GiveItemToPlayer(Main.player[owner],item);}");
		if(seraphHelper==null||seraphHelper.ContainsDiagnostics||bobberHelper==null||bobberHelper.ContainsDiagnostics){Console.Error.WriteLine("projectile-kill-generic-state-tape: generated helper did not parse");return 4;}
		var rewritten=method.ReplaceNodes(new[]{seraph,bobber},(original,current)=>
		{
			if(original==seraph)return current.WithStatement(SyntaxFactory.ParseStatement("{global::Terraria.PortDiag.ProjectileBridge.ReferenceSeraphDeath(this);}").WithTriviaFrom(current.Statement));
			return current.WithStatement(SyntaxFactory.ParseStatement("{global::Terraria.PortDiag.ProjectileBridge.ReferenceBobberReward(this);ai[1]=0f;}").WithTriviaFrom(current.Statement));
		});
		var rewrittenRoot=root.ReplaceNode(method,rewritten);var rewrittenClass=rewrittenRoot.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");rewrittenRoot=rewrittenRoot.ReplaceNode(rewrittenClass,rewrittenClass.AddMembers(seraphHelper,bobberHelper));
		if(apply)File.WriteAllText(tree.FilePath,rewrittenRoot.ToFullString());Console.WriteLine("projectile-kill-generic-state-tape "+(apply?"applied":"would apply")+": 4 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillTileHelperTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="Kill_ExplodeTiles"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-tile-helper-tape: Kill_ExplodeTiles missing");return 4;}
		string[] helperNames={"KillCrackedBrickReference","KillCrackedBrickPresentation","KillFallingTileReference"};bool[] helpers=helperNames.Select(n=>cls.Members.OfType<MethodDeclarationSyntax>().Any(m=>m.Identifier.ValueText==n)).ToArray();int crackedMarkers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Count(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceCrackedBrick",StringComparison.Ordinal)),fallingMarkers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Count(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceFallingTile",StringComparison.Ordinal));
		if(helpers.All(v=>v)&&crackedMarkers==1&&fallingMarkers==1){Console.WriteLine("projectile-kill-tile-helper-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(helpers.Any(v=>v)||crackedMarkers!=0||fallingMarkers!=0){Console.Error.WriteLine("projectile-kill-tile-helper-tape: partial/divergent transformation");return 4;}
		var cracked=method.DescendantNodes().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString()=="type >= 736 && type <= 738");if(cracked?.Statement is not BlockSyntax crackedBody||cracked.Else?.Statement is not IfStatementSyntax falling||falling.Condition.ToString()!="aiStyle == 10"||falling.Statement is not BlockSyntax fallingBody){Console.Error.WriteLine("projectile-kill-tile-helper-tape: source branches missing");return 4;}
		if(crackedBody.Statements.Count<5){Console.Error.WriteLine("projectile-kill-tile-helper-tape: cracked source shortened");return 4;}
		var presentationBody=SyntaxFactory.Block(crackedBody.Statements.Take(2));var presentation=SyntaxFactory.ParseMemberDeclaration("internal void KillCrackedBrickPresentation()"+presentationBody.ToFullString());
		var crackedReference=SyntaxFactory.ParseMemberDeclaration("internal void KillCrackedBrickReference(){global::Terraria.PortDiag.ProjectileBridge.ReferenceCrackedPresentation(this);int num13=(int)(Center.X/16f);int num14=(int)(Center.Y/16f)+1;if(global::Terraria.PortDiag.ProjectileBridge.ReferenceCrackedProbe(this,num13,num14)){global::Terraria.PortDiag.ProjectileBridge.ReferenceCrackedKillTile(this,num13,num14);}}");
		var transformed=fallingBody.WithStatements(fallingBody.Statements.Insert(2,SyntaxFactory.ParseStatement("int fallingRawX=num15,fallingRawY=num16;")));
		var targetIf=transformed.DescendantNodes().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString()=="!Main.tile[num15, num16].active() && num17 >= 0");if(targetIf?.Statement is not BlockSyntax){Console.Error.WriteLine("projectile-kill-tile-helper-tape: target block missing");return 4;}transformed=transformed.InsertNodesBefore(targetIf,new[]{SyntaxFactory.ParseStatement("global::Terraria.PortDiag.ProjectileBridge.ReferenceFallingProbeObserved(this,fallingRawX,fallingRawY,num15,num16,num17,num18);")});
		var place=transformed.DescendantNodes().OfType<InvocationExpressionSyntax>().SingleOrDefault(i=>i.Expression.ToString()=="WorldGen.PlaceTile");if(place==null){Console.Error.WriteLine("projectile-kill-tile-helper-tape: PlaceTile missing");return 4;}transformed=transformed.ReplaceNode(place,SyntaxFactory.ParseExpression("global::Terraria.PortDiag.ProjectileBridge.ReferenceFallingPlace(this,num15,num16,num17)").WithTriviaFrom(place));
		var shape=transformed.DescendantNodes().OfType<IfStatementSyntax>().SingleOrDefault(i=>i.Condition.ToString().Contains("Main.tile[num15, num16 + 1].halfBrick()",StringComparison.Ordinal)&&i.Condition.ToString().Contains("slope() != 0",StringComparison.Ordinal));if(shape==null){Console.Error.WriteLine("projectile-kill-tile-helper-tape: slope branch missing");return 4;}transformed=transformed.ReplaceNode(shape.Statement,SyntaxFactory.ParseStatement("{global::Terraria.PortDiag.ProjectileBridge.ReferenceFallingSlope(this,num15,num16+1);}").WithTriviaFrom(shape.Statement));
		var placementNet=transformed.DescendantNodes().OfType<IfStatementSyntax>().Where(i=>i.Condition.ToString()=="Main.netMode != 0"&&i.Statement.ToString().Contains("NetMessage.SendData(17",StringComparison.Ordinal)).ToList();if(placementNet.Count!=1){Console.Error.WriteLine("projectile-kill-tile-helper-tape: placement network count "+placementNet.Count);return 4;}transformed=transformed.ReplaceNode(placementNet[0].Statement,SyntaxFactory.ParseStatement("{global::Terraria.PortDiag.ProjectileBridge.ReferenceFallingNetwork(this,num15,num16,num17);}").WithTriviaFrom(placementNet[0].Statement));
		var drops=transformed.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString()=="Item.RequestNewItem").ToList();if(drops.Count!=2){Console.Error.WriteLine("projectile-kill-tile-helper-tape: drop count "+drops.Count);return 4;}transformed=transformed.ReplaceNodes(drops,(original,current)=>SyntaxFactory.ParseExpression("global::Terraria.PortDiag.ProjectileBridge.ReferenceFallingDrop(this,"+original.ArgumentList.Arguments[1].Expression+",num18)").WithTriviaFrom(current));
		var fallingReference=SyntaxFactory.ParseMemberDeclaration("internal void KillFallingTileReference()"+transformed.ToFullString());if(presentation==null||presentation.ContainsDiagnostics||crackedReference==null||crackedReference.ContainsDiagnostics||fallingReference==null||fallingReference.ContainsDiagnostics){Console.Error.WriteLine("projectile-kill-tile-helper-tape: generated helper parse failed");return 4;}
		var rewrittenCracked=cracked.WithStatement(SyntaxFactory.ParseStatement("{global::Terraria.PortDiag.ProjectileBridge.ReferenceCrackedBrick(this);}").WithTriviaFrom(cracked.Statement)).WithElse(cracked.Else.WithStatement(falling.WithStatement(SyntaxFactory.ParseStatement("{global::Terraria.PortDiag.ProjectileBridge.ReferenceFallingTile(this);}").WithTriviaFrom(falling.Statement))));
		var rewrittenMethod=method.ReplaceNode(cracked,rewrittenCracked);var rewrittenRoot=root.ReplaceNode(method,rewrittenMethod);var rewrittenClass=rewrittenRoot.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");rewrittenRoot=rewrittenRoot.ReplaceNode(rewrittenClass,rewrittenClass.AddMembers(crackedReference,presentation,fallingReference));
		if(apply)File.WriteAllText(tree.FilePath,rewrittenRoot.ToFullString());Console.WriteLine("projectile-kill-tile-helper-tape "+(apply?"applied":"would apply")+": 5 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileKillHelperItemTape(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null)return 4;
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");
		var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="Kill_ExplodeTiles"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-kill-helper-item-tape: Kill_ExplodeTiles missing");return 4;}
		var markers=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString().EndsWith("ProjectileBridge.ReferenceHelperItemReturn",StringComparison.Ordinal)).ToList();
		var calls=method.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString()=="Item.RequestNewItem").ToList();
		if(markers.Count==11&&calls.Count==0){Console.WriteLine("projectile-kill-helper-item-tape "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}
		if(markers.Count!=0||calls.Count!=11){Console.Error.WriteLine("projectile-kill-helper-item-tape: partial/divergent transformation markers="+markers.Count+" calls="+calls.Count);return 4;}
		var rewritten=method.ReplaceNodes(calls,(original,current)=>
		{
			var args=original.ArgumentList.Arguments;if(args.Count<3){throw new InvalidOperationException("short helper item request");}
			string position=args[1].Expression.ToString(),item=args[2].Expression.ToString(),stack=args.Count>3?args[3].Expression.ToString():"1",ownership=args.Count>5?args[5].Expression.ToString():"NewItemOwnership.None";
			return (InvocationExpressionSyntax)SyntaxFactory.ParseExpression("global::Terraria.PortDiag.ProjectileBridge.ReferenceHelperItemReturn(this,"+position+","+item+","+stack+","+ownership+")").WithTriviaFrom(current);
		});
		var rewrittenRoot=root.ReplaceNode(method,rewritten);if(apply)File.WriteAllText(tree.FilePath,rewrittenRoot.ToFullString());Console.WriteLine("projectile-kill-helper-item-tape "+(apply?"applied":"would apply")+": 11 edit(s) in 1 file(s)");return 0;
	}

	private static int RewriteProjectileBombPrepare(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree=trees.SingleOrDefault(t=>t.FilePath.Replace('\\','/').EndsWith("/Terraria/Projectile.cs"));if(tree==null){Console.Error.WriteLine("projectile-bomb-prepare: Projectile.cs missing");return 4;}
		var root=tree.GetRoot();var cls=root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile");int edits=0;
		foreach(string name in new[]{"PrepareBombToBlow","SelfHurtPlayers","Kill_ExplodeTiles"})
		{
			var method=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText==name&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(method==null){Console.Error.WriteLine("projectile-bomb-prepare: reviewed method missing: "+name);return 4;}
			bool isPrivate=method.Modifiers.Any(m=>m.IsKind(SyntaxKind.PrivateKeyword));bool isInternal=method.Modifiers.Any(m=>m.IsKind(SyntaxKind.InternalKeyword));if(!isPrivate&&!isInternal){Console.Error.WriteLine("projectile-bomb-prepare: divergent access modifier: "+name);return 4;}
			if(isPrivate){var rewritten=method.WithModifiers(SyntaxFactory.TokenList(method.Modifiers.Select(token=>token.IsKind(SyntaxKind.PrivateKeyword)?SyntaxFactory.Token(token.LeadingTrivia,SyntaxKind.InternalKeyword,token.TrailingTrivia):token)));cls=cls.ReplaceNode(method,rewritten);edits++;}
		}
		var spreadHelper=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks"&&m.ParameterList.Parameters.Count==3&&m.Body!=null);if(spreadHelper==null){Console.Error.WriteLine("projectile-bomb-prepare: world-spread helper missing");return 4;}
		if(spreadHelper.Modifiers.Any(m=>m.IsKind(SyntaxKind.PrivateKeyword))){var rewritten=spreadHelper.WithModifiers(SyntaxFactory.TokenList(spreadHelper.Modifiers.Select(token=>token.IsKind(SyntaxKind.PrivateKeyword)?SyntaxFactory.Token(token.LeadingTrivia,SyntaxKind.InternalKeyword,token.TrailingTrivia):token)));cls=cls.ReplaceNode(spreadHelper,rewritten);edits++;}
		else if(!spreadHelper.Modifiers.Any(m=>m.IsKind(SyntaxKind.InternalKeyword)||m.IsKind(SyntaxKind.PublicKeyword))){Console.Error.WriteLine("projectile-bomb-prepare: divergent world-spread helper access");return 4;}
		var bombHelper=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="Kill_Bombs_DoUsualKillCode"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(bombHelper==null){Console.Error.WriteLine("projectile-bomb-prepare: bomb helper missing");return 4;}
		var spreadCalls=bombHelper.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.ArgumentList.Arguments.Count==3&&i.Expression is IdentifierNameSyntax n&&n.Identifier.ValueText=="Kill_DirtAndFluidProjectiles_RunDelegateMethodPushUpForHalfBricks").ToList();
		if(spreadCalls.Count!=0)
		{
			var rewritten=bombHelper.ReplaceNodes(spreadCalls,(original,current)=>
			{
				string action=original.ArgumentList.Arguments[2].Expression.ToString();int variant=action.EndsWith("SpreadIceBlocksOverWater",StringComparison.Ordinal)?1:action.EndsWith("SpreadDirt",StringComparison.Ordinal)?2:action.EndsWith("SpreadWater",StringComparison.Ordinal)?3:action.EndsWith("SpreadLava",StringComparison.Ordinal)?4:action.EndsWith("SpreadHoney",StringComparison.Ordinal)?5:action.EndsWith("SpreadDry",StringComparison.Ordinal)?6:0;if(variant==0)throw new InvalidOperationException("unreviewed projectile world spread "+action);
				string expression="global::Terraria.PortDiag.ProjectileBridge.ReferenceWorldSpread(this,"+original.ArgumentList.Arguments[0].Expression+","+original.ArgumentList.Arguments[1].Expression+","+variant+")";
				return (InvocationExpressionSyntax)SyntaxFactory.ParseExpression(expression).WithTriviaFrom(original);
			});
			cls=cls.ReplaceNode(bombHelper,rewritten);edits+=spreadCalls.Count;
		}
		else if(!bombHelper.ToFullString().Contains("ProjectileBridge.ReferenceWorldSpread(this,")){Console.Error.WriteLine("projectile-bomb-prepare: world-spread calls missing");return 4;}
		var kill=cls.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m=>m.Identifier.ValueText=="KillCSharp"&&m.ParameterList.Parameters.Count==0&&m.Body!=null);if(kill==null){Console.Error.WriteLine("projectile-bomb-prepare: KillCSharp missing");return 4;}
		bool marker=kill.ToFullString().Contains("ProjectileBridge.ReferenceSelfHurt(this,SelfHurtPlayers)");var calls=kill.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.ArgumentList.Arguments.Count==0&&i.Expression is IdentifierNameSyntax n&&n.Identifier.ValueText=="SelfHurtPlayers").ToList();if(marker&&calls.Count!=0){Console.Error.WriteLine("projectile-bomb-prepare: partial self-hurt tape");return 4;}
		if(!marker){if(calls.Count==0){Console.Error.WriteLine("projectile-bomb-prepare: SelfHurtPlayers call missing");return 4;}var rewritten=kill.ReplaceNodes(calls,(o,r)=>(InvocationExpressionSyntax)SyntaxFactory.ParseExpression("global::Terraria.PortDiag.ProjectileBridge.ReferenceSelfHurt(this,SelfHurtPlayers)").WithTriviaFrom(o));cls=cls.ReplaceNode(kill,rewritten);edits+=calls.Count;}
		if(edits==0){Console.WriteLine("projectile-bomb-prepare "+(apply?"applied":"would apply")+": 0 edit(s) in 0 file(s)");return 0;}var output=root.ReplaceNode(root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c=>c.Identifier.ValueText=="Projectile"),cls).ToFullString();if(apply)File.WriteAllText(tree.FilePath,output);Console.WriteLine("projectile-bomb-prepare "+(apply?"applied":"would apply")+": "+edits+" edit(s) in 1 file(s)");return 0;
	}

	private static MethodDeclarationSyntax MakePrivate(MethodDeclarationSyntax method)
	{
		return method.WithModifiers(SyntaxFactory.TokenList(method.Modifiers.Select(token => token.IsKind(SyntaxKind.PublicKeyword)
			? SyntaxFactory.Token(token.LeadingTrivia, SyntaxKind.PrivateKeyword, token.TrailingTrivia)
			: token)));
	}

	private static int RewriteTileGridOwner(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Tile.cs"));
		if (tree == null) { Console.Error.WriteLine("tile-grid-owner: Tile.cs missing"); return 4; }
		string text = texts[tree.FilePath];
		bool marker = text.Contains("__TileGridReadNative()");
		bool complete = text.Contains("__TileGridExportBacking()") && text.Contains("__TileGridBindFromNative") && text.Contains("TileGridBridge.BindAlias");
		if (marker != complete) { Console.Error.WriteLine("tile-grid-owner: partial ownership transformation"); return 4; }
		if (marker) { Console.WriteLine("tile-grid-owner " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Tile");
		string[] names = { "type", "wall", "liquid", "sTileHeader", "bTileHeader", "bTileHeader2", "bTileHeader3", "frameX", "frameY" };
		string[] types = { "ushort", "ushort", "byte", "ushort", "byte", "byte", "byte", "short", "short" };
		string[] native = { "Type", "Wall", "Liquid", "SHeader", "BHeader", "BHeader2", "BHeader3", "FrameX", "FrameY" };
		var members = cls.Members;
		for (int i = 0; i < names.Length; i++)
		{
			var property = members.OfType<PropertyDeclarationSyntax>().SingleOrDefault(p => p.Identifier.ValueText == names[i]);
			if (property == null) { Console.Error.WriteLine("tile-grid-owner: write-through property missing: " + names[i]); return 4; }
			string source = "public " + types[i] + " " + names[i] + " { get => __tileGridBinding >= 0 && global::Terraria.PortDiag.TileGridBridge.Live ? __TileGridReadNative()." + native[i] + " : _" + names[i] + "; set { _" + names[i] + " = value; __TileGridChanged(); } }";
			members = members.Replace(property, SyntaxFactory.ParseMemberDeclaration(source).WithTriviaFrom(property));
		}
		string helpers = @"
	private ref global::Terraria.PortDiag.NativeTileRecord __TileGridReadNative()
	{
		return ref global::Terraria.PortDiag.TileGridBridge.At(__tileGridBinding);
	}

	internal global::Terraria.PortDiag.NativeTileRecord __TileGridExportBacking()
	{
		return new global::Terraria.PortDiag.NativeTileRecord { Type=_type, Wall=_wall, Liquid=_liquid, SHeader=_sTileHeader, BHeader=_bTileHeader, BHeader2=_bTileHeader2, BHeader3=_bTileHeader3, FrameX=_frameX, FrameY=_frameY, Present=1, Reserved=0 };
	}

	internal void __TileGridImport(global::Terraria.PortDiag.NativeTileRecord value)
	{
		_type=value.Type; _wall=value.Wall; _liquid=value.Liquid; _sTileHeader=value.SHeader; _bTileHeader=value.BHeader; _bTileHeader2=value.BHeader2; _bTileHeader3=value.BHeader3; _frameX=value.FrameX; _frameY=value.FrameY;
	}

	internal void __TileGridBindFromNative(int index, global::Terraria.PortDiag.NativeTileRecord value)
	{
		__tileGridBinding=index; __tileGridAliases=null; __TileGridImport(value);
	}

	internal void __TileGridDetachFromNative(int index)
	{
		bool multiple=__tileGridAliases!=null && __tileGridAliases.Count>0;
		if (multiple) global::Terraria.PortDiag.TileGridBridge.UnbindAlias(index);
		if (__tileGridBinding==index)
		{
			if (multiple) { __tileGridBinding=__tileGridAliases[0]; __tileGridAliases.RemoveAt(0); }
			else __tileGridBinding=-1;
		}
		else if (__tileGridAliases!=null) __tileGridAliases.Remove(index);
	}";
		members = members.AddRange(SyntaxFactory.ParseCompilationUnit("class C { " + helpers + " }").DescendantNodes().OfType<ClassDeclarationSyntax>().Single().Members);

		const string changedText = @"private void __TileGridChanged() { if (__tileGridBinding >= 0) { global::Terraria.PortDiag.TileGridBridge.WriteAt(this,__tileGridBinding); if (__tileGridAliases != null) for(int i=0;i<__tileGridAliases.Count;i++) global::Terraria.PortDiag.TileGridBridge.WriteAt(this,__tileGridAliases[i]); } }";
		const string bindText = @"internal void __TileGridBind(int index) { if (__tileGridBinding==index || (__tileGridAliases!=null && __tileGridAliases.Contains(index))) return; if (__tileGridBinding<0) { __tileGridBinding=index; global::Terraria.PortDiag.TileGridBridge.WriteAt(this,index); } else { global::Terraria.PortDiag.TileGridBridge.BindAlias(index,__tileGridBinding); if(__tileGridAliases==null)__tileGridAliases=new global::System.Collections.Generic.List<int>(1); __tileGridAliases.Add(index); } }";
		const string unbindText = @"internal void __TileGridUnbind(int index) { if (__tileGridBinding!=index && (__tileGridAliases==null || !__tileGridAliases.Contains(index))) return; __TileGridImport(global::Terraria.PortDiag.TileGridBridge.ReadRecord(index,false)); bool multiple=__tileGridAliases!=null && __tileGridAliases.Count>0; if(multiple)global::Terraria.PortDiag.TileGridBridge.UnbindAlias(index); if(__tileGridBinding==index) { if(multiple){__tileGridBinding=__tileGridAliases[0];__tileGridAliases.RemoveAt(0);}else __tileGridBinding=-1; } else __tileGridAliases.Remove(index); global::Terraria.PortDiag.TileGridBridge.ClearAt(index); }";
		const string cloneText = @"public object Clone() { global::Terraria.PortDiag.NativeTileRecord value=__tileGridBinding>=0 && global::Terraria.PortDiag.TileGridBridge.Live ? __TileGridReadNative() : __TileGridExportBacking(); Tile copy=(Tile)MemberwiseClone(); copy.__tileGridBinding=-1; copy.__tileGridAliases=null; copy.__TileGridImport(value); return copy; }";
		var changed = members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "__TileGridChanged");
		members = members.Replace(changed, SyntaxFactory.ParseMemberDeclaration(changedText).WithTriviaFrom(changed));
		var bind = members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "__TileGridBind");
		members = members.Replace(bind, SyntaxFactory.ParseMemberDeclaration(bindText).WithTriviaFrom(bind));
		var unbind = members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "__TileGridUnbind");
		members = members.Replace(unbind, SyntaxFactory.ParseMemberDeclaration(unbindText).WithTriviaFrom(unbind));
		var clone = members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "Clone" && m.ParameterList.Parameters.Count == 0);
		members = members.Replace(clone, SyntaxFactory.ParseMemberDeclaration(cloneText).WithTriviaFrom(clone));
		string output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("tile-grid-owner " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteTileGrid(CSharpCompilation compilation, List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tileSymbol = compilation.GetTypeByMetadataName("Terraria.Tile");
		if (tileSymbol == null) { Console.Error.WriteLine("tile-grid: Terraria.Tile not found; nothing written"); return 4; }
		string[] names = { "type", "wall", "liquid", "sTileHeader", "bTileHeader", "bTileHeader2", "bTileHeader3", "frameX", "frameY" };
		string[] types = { "ushort", "ushort", "byte", "ushort", "byte", "byte", "byte", "short", "short" };
		var instanceFields = tileSymbol.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic).ToList();
		bool already = names.All(n => tileSymbol.GetMembers(n).OfType<IPropertySymbol>().Any())
			&& instanceFields.Any(f => f.Name == "__tileGridBinding");
		if (already)
		{
			if (!texts.Values.Any(t => t.Contains("__TileGridChanged()")) || !texts.Values.Any(t => t.Contains("TileGridBridge.Assign"))
				|| texts.Values.Any(t => t.Contains("fixed (ushort* type = &tile[i, j].type)")))
			{
				Console.Error.WriteLine("tile-grid: property marker exists without complete setter/assignment hooks; refusing divergent transformation"); return 4;
			}
			Console.WriteLine("tile-grid " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)");
			return 0;
		}
		var reviewed = instanceFields.Where(f => names.Contains(f.Name)).ToList();
		if (reviewed.Count != 9 || instanceFields.Count != 9)
		{
			Console.Error.WriteLine("tile-grid: expected exactly the nine reviewed Tile fields, found " + instanceFields.Count + "; nothing written"); return 4;
		}

		var outputs = new Dictionary<string, string>();
		int assignmentEdits = 0;
		foreach (var tree in trees)
		{
			var path = tree.FilePath.Replace('\\', '/');
			var root = tree.GetRoot();
			if (!path.EndsWith("/PortDiag/TileGridBridge.cs"))
			{
				var assignmentRewriter = new TileArrayAssignmentRewriter(compilation.GetSemanticModel(tree), tileSymbol);
				root = assignmentRewriter.Visit(root);
				assignmentEdits += assignmentRewriter.Count;
				if (assignmentRewriter.Unsupported > 0)
				{
					Console.Error.WriteLine("tile-grid: " + assignmentRewriter.Unsupported + " unsupported Tile[,] element assignment(s) in " + path + "; nothing written"); return 4;
				}
			}

			if (path.EndsWith("/Terraria/Tile.cs"))
			{
				var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "Tile");
				var members = cls.Members;
				for (int i = 0; i < names.Length; i++)
				{
					string name = names[i], type = types[i];
					var field = members.OfType<FieldDeclarationSyntax>().SingleOrDefault(f => f.Declaration.Variables.Count == 1 && f.Declaration.Variables[0].Identifier.ValueText == name);
					if (field == null) { Console.Error.WriteLine("tile-grid: reviewed field " + name + " not found as a single declaration; nothing written"); return 4; }
					string replacement = "private " + type + " _" + name + ";\n\n\tpublic " + type + " " + name + " { get => _" + name + "; set { _" + name + " = value; __TileGridChanged(); } }";
					var parsed = SyntaxFactory.ParseCompilationUnit("class C { " + replacement + " }").DescendantNodes().OfType<ClassDeclarationSyntax>().Single().Members;
					var at = members.IndexOf(field);
					members = members.RemoveAt(at).InsertRange(at, parsed.Select((m, j) => j == 0 ? m.WithTriviaFrom(field) : m.WithLeadingTrivia(SyntaxFactory.CarriageReturnLineFeed, SyntaxFactory.Tab)));
				}
				const string bindingText = @"
	private int __tileGridBinding = -1;
	private global::System.Collections.Generic.List<int> __tileGridAliases;

	private void __TileGridChanged()
	{
		if (__tileGridBinding >= 0) global::Terraria.PortDiag.TileGridBridge.WriteAt(this, __tileGridBinding);
		if (__tileGridAliases != null) for (int i = 0; i < __tileGridAliases.Count; i++) global::Terraria.PortDiag.TileGridBridge.WriteAt(this, __tileGridAliases[i]);
	}

	internal void __TileGridBind(int index)
	{
		if (__tileGridBinding == index || (__tileGridAliases != null && __tileGridAliases.Contains(index))) return;
		if (__tileGridBinding < 0) __tileGridBinding = index;
		else
		{
			if (__tileGridAliases == null) __tileGridAliases = new global::System.Collections.Generic.List<int>(1);
			__tileGridAliases.Add(index);
		}
		global::Terraria.PortDiag.TileGridBridge.WriteAt(this, index);
	}

	internal void __TileGridUnbind(int index)
	{
		if (__tileGridBinding == index)
		{
			if (__tileGridAliases != null && __tileGridAliases.Count > 0)
			{
				__tileGridBinding = __tileGridAliases[0];
				__tileGridAliases.RemoveAt(0);
			}
			else __tileGridBinding = -1;
		}
		else if (__tileGridAliases != null) __tileGridAliases.Remove(index);
		global::Terraria.PortDiag.TileGridBridge.ClearAt(index);
	}";
				var bindingMembers = SyntaxFactory.ParseCompilationUnit("class C { " + bindingText + " }").DescendantNodes().OfType<ClassDeclarationSyntax>().Single().Members;
				members = members.AddRange(bindingMembers);
				var clone = members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "Clone" && m.ParameterList.Parameters.Count == 0);
				var cloneBody = SyntaxFactory.ParseStatement(@"{
		Tile copy = (Tile)MemberwiseClone();
		copy.__tileGridBinding = -1;
		copy.__tileGridAliases = null;
		return copy;
	}") as BlockSyntax;
				members = members.Replace(clone, clone.WithBody(cloneBody).WithExpressionBody(null).WithSemicolonToken(default));
				root = root.ReplaceNode(cls, cls.WithMembers(members));
			}
			else if (path.EndsWith("/Terraria/Testing/StateSnapshot.cs"))
			{
				var component = root.DescendantNodes().OfType<ClassDeclarationSyntax>().Single(c => c.Identifier.ValueText == "TilesComponent");
				var data = component.Members.OfType<StructDeclarationSyntax>().Single(s => s.Identifier.ValueText == "TileData");
				const string dataText = @"[global::System.Runtime.InteropServices.StructLayout(global::System.Runtime.InteropServices.LayoutKind.Sequential, Pack = 1)]
		private struct TileData
		{
			public ushort type, wall;
			public byte liquid;
			public ushort sTileHeader;
			public byte bTileHeader, bTileHeader2, bTileHeader3;
			public short frameX, frameY;
			private ushort padding;
		}";
				var newData = SyntaxFactory.ParseMemberDeclaration(dataText).WithTriviaFrom(data);
				const string backupText = @"private static void BackupRange(int x0, int x1, TileData[] data)
		{
			int maxTilesY = Main.maxTilesY;
			Tile[,] tile = Main.tile;
			int at = x0 * maxTilesY;
			for (int i = x0; i < x1; i++) for (int j = 0; j < maxTilesY; j++)
			{
				Tile t = tile[i, j];
				data[at++] = new TileData { type = t.type, wall = t.wall, liquid = t.liquid, sTileHeader = t.sTileHeader, bTileHeader = t.bTileHeader, bTileHeader2 = t.bTileHeader2, bTileHeader3 = t.bTileHeader3, frameX = t.frameX, frameY = t.frameY };
			}
		}";
				const string restoreText = @"private static void RestoreRange(int x0, int x1, TileData[] data)
		{
			int maxTilesY = Main.maxTilesY;
			Tile[,] tile = Main.tile;
			int at = x0 * maxTilesY;
			for (int i = x0; i < x1; i++) for (int j = 0; j < maxTilesY; j++)
			{
				TileData d = data[at++]; Tile t = tile[i, j];
				t.type = d.type; t.wall = d.wall; t.liquid = d.liquid; t.sTileHeader = d.sTileHeader; t.bTileHeader = d.bTileHeader; t.bTileHeader2 = d.bTileHeader2; t.bTileHeader3 = d.bTileHeader3; t.frameX = d.frameX; t.frameY = d.frameY;
			}
		}";
				var backup = component.Members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "BackupRange");
				var restore = component.Members.OfType<MethodDeclarationSyntax>().Single(m => m.Identifier.ValueText == "RestoreRange");
				var newBackup = (MethodDeclarationSyntax)SyntaxFactory.ParseMemberDeclaration(backupText).WithTriviaFrom(backup);
				var newRestore = (MethodDeclarationSyntax)SyntaxFactory.ParseMemberDeclaration(restoreText).WithTriviaFrom(restore);
				var newComponent = component.ReplaceNodes(new SyntaxNode[] { data, backup, restore }, (old, _) =>
				{
					if (old == data) return newData;
					if (old == backup) return newBackup;
					return newRestore;
				});
				root = root.ReplaceNode(component, newComponent);
			}
			else if (path.EndsWith("/Terraria/WorldGen.cs"))
			{
				var swap = root.DescendantNodes().OfType<InvocationExpressionSyntax>().SingleOrDefault(inv => inv.ToString() == "Utils.Swap(ref tile1.type, ref tile2.type)");
				if (swap == null) { Console.Error.WriteLine("tile-grid: reviewed ErrorWorldSwapTiles type swap not found; nothing written"); return 4; }
				var stmt = swap.Parent as ExpressionStatementSyntax;
				var replacement = SyntaxFactory.ParseStatement("{ ushort __tileType = tile1.type; tile1.type = tile2.type; tile2.type = __tileType; }").WithTriviaFrom(stmt);
				root = root.ReplaceNode(stmt, replacement);
			}

			var output = root.ToFullString();
			if (output != texts[tree.FilePath]) outputs[tree.FilePath] = output;
		}
		if (assignmentEdits < 300)
		{
			Console.Error.WriteLine("tile-grid: expected at least 300 Tile[,] assignment hooks, found " + assignmentEdits + "; nothing written"); return 4;
		}
		var edits = outputs.Select(kv => (kv.Key, 0, texts[kv.Key].Length, kv.Value)).ToList();
		return Apply(edits, texts, apply, "tile-grid");
	}

	// plan 69 (7a, question 3): the draw-record mode. In Main's NPC, projectile and dust draw methods, every
	// SpriteBatch.Draw call becomes Terraria.PortDiag.DrawRecorder.Draw(receiver, args...). The recorder logs the call
	// when DRAW_RECORD is set and then forwards to the same SpriteBatch overload, with the same arguments in the same
	// order, so the game does the same work. Only overloads listed in DrawRecordOverloads are rewritten; any other
	// shape is reported and refused. A second run finds no SpriteBatch.Draw left and changes nothing.
	private static readonly string[] DrawRecordOverloads =
	{
		"Microsoft.Xna.Framework.Graphics.Texture2D, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Rectangle?, Microsoft.Xna.Framework.Color, float, Microsoft.Xna.Framework.Vector2, float, Microsoft.Xna.Framework.Graphics.SpriteEffects, float",
		"Microsoft.Xna.Framework.Graphics.Texture2D, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Rectangle?, Microsoft.Xna.Framework.Color, float, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Graphics.SpriteEffects, float",
		"Microsoft.Xna.Framework.Graphics.Texture2D, Microsoft.Xna.Framework.Rectangle, Microsoft.Xna.Framework.Rectangle?, Microsoft.Xna.Framework.Color, float, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Graphics.SpriteEffects, float",
		// plan 69, 7f3: the background layers' draws without rotation or origin, and the black box's rectangle fill.
		"Microsoft.Xna.Framework.Graphics.Texture2D, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Rectangle?, Microsoft.Xna.Framework.Color",
		"Microsoft.Xna.Framework.Graphics.Texture2D, Microsoft.Xna.Framework.Rectangle, Microsoft.Xna.Framework.Color",
		// plan 70 (ui-record): the rectangle destination without rotation (the DrawInvBG and panel draws).
		"Microsoft.Xna.Framework.Graphics.Texture2D, Microsoft.Xna.Framework.Rectangle, Microsoft.Xna.Framework.Rectangle?, Microsoft.Xna.Framework.Color",
	};

	// plan 69, 7f3: the TileBatch quads of the background's dirt and old-texture layers (`TileBatch.Draw`, Graphics/TileBatch.cs):
	// the call may leave out the optional origin, scale and effects, which the recorder's defaults take as vanilla does.
	private const string DrawRecordTileKey = "Microsoft.Xna.Framework.Graphics.Texture2D, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Rectangle, Terraria.Graphics.VertexColors";

	private static bool IsDrawRecordMethod(string name) =>
		name == "DrawNPC" || name.StartsWith("DrawNPC", StringComparison.Ordinal)
		|| name == "DrawProj" || name.StartsWith("DrawProjDirect", StringComparison.Ordinal)
		|| name == "DrawDust" || name == "EntitySpriteDraw"
		|| name == "DrawGore" || name == "DrawGoreBehind" // plan 69, 7b part 2: the gore draws (Main.cs 22249-22310)
		// plan 69, 7d5a follow-up (user decision 2026-12-08): the whips (DrawWhip and its DrawWhip_* helpers, Main.cs
		// 36834-37855) and the two DrawProj_* methods DrawProjDirect calls for 927 and 917 (DrawProj_PiercingStarlight,
		// DrawProj_CoolWhipMinion: Main.cs 36572-36622, 36768-36795), which draw through spriteBatch.Draw.
		|| name == "DrawWhip" || name.StartsWith("DrawWhip_", StringComparison.Ordinal)
		|| name == "DrawProj_PiercingStarlight" || name == "DrawProj_CoolWhipMinion"
		// plan 69, 7d5b: the flail chains DrawProjDirect calls at 30156 (DrawProj_FlailChains, Main.cs 36072-36161), which
		// draw through spriteBatch.Draw (the same kind of change as the two above; not DrawProj_FlailChains_Old, never called).
		|| name == "DrawProj_FlailChains"
		// plan 69, 7d6 (decided with the user, 2026-12-08: one change for all of 7d6): the `DrawProj_*` swings, the fairy
		// queen lance and shot, `DrawProj_EmpressBlade` (called after its vertex-strip drawer, 946) and
		// `DrawProjWithStarryTrail` (1049, 764, 856, 857), which draw through spriteBatch.Draw or EntitySpriteDraw.
		|| name == "DrawProj_LightsBane" || name == "DrawProj_NightsEdge" || name == "DrawProj_DeadCellsFlintSlash"
		|| name == "DrawProj_Excalibur" || name == "DrawProj_TheHorsemansBlade" || name == "DrawProj_ChlorophyteClaymoreBlade"
		|| name == "DrawProj_TrueExcalibur" || name == "DrawProj_TrueNightsEdge" || name == "DrawProj_TerraBlade2"
		|| name == "DrawProj_TerraBlade2Shot" || name == "DrawProj_FairyQueenLance" || name == "DrawProj_FairyQueenRangedItemShot"
		|| name == "DrawProj_EmpressBlade" || name == "DrawProjWithStarryTrail"
		// plan 69, 7f3 (the background layers, Main.cs 53777-54916): `DrawBackground` and its `DrawBackground_*` layers, and the
		// underworld layers `DrawUnderworldBackgroundLayer` (its sky calls are not in it). `OldDrawBackground` is not in scope.
		|| name == "DrawBackground" || name.StartsWith("DrawBackground_", StringComparison.Ordinal)
		|| name == "DrawUnderworldBackgroundLayer"
		// plan 69, 7f5 (Main.cs 64225-64553): the sun and moon (`DrawSunAndMoon`) and the stars (`DrawStarsInBackground`, `DrawStar`).
		// The clouds draw through `HorizonRenderer` (not Main's sprite draws), so they are not in this set.
		|| name == "DrawSunAndMoon" || name == "DrawStarsInBackground" || name == "DrawStar"
		// plan 69, 7f6 (Main.cs 39833-39857): the rain draw, `DrawRain` (its Rain.Update runs inside the loop; Rain.cs as pristine).
		|| name == "DrawRain"
		// plan 69, 7f7a (Main.cs-independent: GameContent/Skies/AmbientSky.cs): the ambient sky entities' sprite draw (`CommonDraw`,
		// the only method of AmbientSky that draws; its subclasses' Draw overrides call it). Recorded as `Sheet::Ambient` draws.
		|| name == "CommonDraw"
		// plan 69, 7f4a (Main.cs 60628-62868): `DrawSurfaceBG` and its `DrawSurfaceBG_*` helpers (the back mountains, the forest
		// layers, the biome layers, the change overlay). Their sprite draws go to the surface digest in DrawRecorder (`[bg-surf]`).
		// The cloud sprites (`DrawClouds_*`, `DrawCloud`), `SkyManager` and `HorizonRenderer` are not in this scope (7f5, 7f7).
		|| name == "DrawSurfaceBG" || name.StartsWith("DrawSurfaceBG_", StringComparison.Ordinal);

	// plan 69, 7f7b (GameContent/Skies/): the event and boss skies whose `Draw` (and Lantern's `DrawLantern`) draw sprites.
	// plan 69, 7e1 (the player draw, Terraria/DataStructures/PlayerDrawLayers.cs, PlayerDrawHeadLayers.cs, Mount.cs,
	// Graphics/Renderers/LegacyPlayerRenderer.cs): every method of these classes; their draws go through spriteBatch.Draw or the
	// DrawData list (DrawData.Draw is in scope already).
	private static readonly HashSet<string> PlayerDrawClasses = new HashSet<string> { "PlayerDrawLayers", "PlayerDrawHeadLayers", "Mount", "LegacyPlayerRenderer" };

	private static readonly string[] EventSkyFiles = { "AuroraSky", "BlizzardSky", "LanternSky", "MartianSky", "MoonLordSky", "NebulaSky", "PartySky", "SandstormSky", "SlimeSky", "SolarSky", "StardustSky", "VortexSky" };
	private static readonly HashSet<string> EventSkyClasses = new HashSet<string>(EventSkyFiles);

	// plan 69, 7g4 s3: VertexStrip.DrawTrail (Graphics/VertexStrip.cs): the strip's vertices and indices are recorded just before
	// DrawUserIndexedPrimitives (the statement becomes a block: DrawRecorder.Strip, then the original statement).
	private sealed class StripHookRewriter : CSharpSyntaxRewriter
	{
		public int Hooks;

		public override SyntaxNode VisitMethodDeclaration(MethodDeclarationSyntax node)
		{
			if (node.Identifier.ValueText != "DrawTrail" || node.Body == null) return base.VisitMethodDeclaration(node);
			if (node.Body.ToString().Contains("DrawRecorder.Strip(")) return node;
			var es = node.DescendantNodes().OfType<ExpressionStatementSyntax>().FirstOrDefault(s => s.ToString().Contains("DrawUserIndexedPrimitives("));
			if (es == null) return node;
			var rec = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawRecorder.Strip(_vertices, _vertexAmountCurrentlyMaintained, _indices, _indicesAmountCurrentlyMaintained);");
			Hooks++;
			return node.ReplaceNode(es, SyntaxFactory.Block(rec, es));
		}
	}

	// plan 69, 7g4 s3: MiscShaderData.Apply (Graphics/Shaders/MiscShaderData.cs): the first statement tells the recorder which misc
	// shader the following strips use (DrawRecorder.SetMisc; the probe's record reads its parameters by reflection).
	private sealed class MiscApplyHookRewriter : CSharpSyntaxRewriter
	{
		public int Hooks;

		public override SyntaxNode VisitMethodDeclaration(MethodDeclarationSyntax node)
		{
			if (node.Identifier.ValueText != "Apply" || node.Body == null || node.Body.Statements.Count == 0) return base.VisitMethodDeclaration(node);
			if (node.Body.ToString().Contains("DrawRecorder.SetMisc(")) return node;
			var stmts = node.Body.Statements.Insert(0, SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawRecorder.SetMisc(this);"));
			Hooks++;
			return node.WithBody(node.Body.WithStatements(stmts));
		}
	}

	// plan 69, 7e1: the sprite buffer's DrawRange (DataStructures/SpriteDrawBuffer.cs): after its first statement (`vertexCount = 0;`),
	// the recorder's BufferRange call and the CPU-only return (DrawRecorder.BufferCpuOnly, set by PLAYER_SWEEP_ALL only).
	private sealed class SpriteBufferHookRewriter : CSharpSyntaxRewriter
	{
		public int Hooks;

		public override SyntaxNode VisitMethodDeclaration(MethodDeclarationSyntax node)
		{
			if (node.Identifier.ValueText != "DrawRange" || node.Body == null || node.Body.Statements.Count == 0) return base.VisitMethodDeclaration(node);
			if (node.Body.Statements.Any(st => st.ToString().Contains("BufferRange"))) return node;
			var stmts = node.Body.Statements
				.Insert(1, SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawRecorder.BufferRange(textures, vertices, index, count);"))
				.Insert(2, SyntaxFactory.ParseStatement("if (global::Terraria.PortDiag.DrawRecorder.BufferCpuOnly) return count;"));
			Hooks++;
			return node.WithBody(node.Body.WithStatements(stmts));
		}
	}

	// plan 69, 7e3: the layer calls of LegacyPlayerRenderer.DrawPlayer_UseNormalLayers. Each `PlayerDrawLayers.X(ref drawInfo);`
	// statement becomes a block that tells the recorder which draw cache entries the call added (DrawRecorder.LayerStart and
	// LayerEnd), so each queued quad of the record names its layer. Idempotent: a method that already has LayerStart is skipped.
	private sealed class LayerCallRewriter : CSharpSyntaxRewriter
	{
		public int Hooks;

		public override SyntaxNode VisitMethodDeclaration(MethodDeclarationSyntax node)
		{
			if (node.Identifier.ValueText != "DrawPlayer_UseNormalLayers" || node.Body == null) return base.VisitMethodDeclaration(node);
			if (node.Body.ToString().Contains("LayerStart")) return node;
			var calls = node.Body.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(IsLayerCall).ToList();
			Hooks += calls.Count;
			var body = node.Body.ReplaceNodes(calls, (orig, _) => Wrap(orig));
			return node.WithBody(body);
		}

		private static bool IsLayerCall(ExpressionStatementSyntax s)
		{
			var inv = s.Expression as InvocationExpressionSyntax;
			if (inv == null || !(inv.Expression is MemberAccessExpressionSyntax m)) return false;
			return m.Expression.ToString() == "PlayerDrawLayers" && inv.ArgumentList.Arguments.Count == 1
				&& inv.ArgumentList.Arguments[0].ToString() == "ref drawInfo";
		}

		private static StatementSyntax Wrap(ExpressionStatementSyntax s)
		{
			var inv = (InvocationExpressionSyntax)s.Expression;
			string name = ((MemberAccessExpressionSyntax)inv.Expression).Name.Identifier.ValueText;
			var block = SyntaxFactory.Block(
				SyntaxFactory.ParseStatement("int __layerStart = global::Terraria.PortDiag.DrawRecorder.LayerStart(drawInfo.DrawDataCache);"),
				s.WithoutTrivia(),
				SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawRecorder.LayerEnd(\"" + name + "\", drawInfo.DrawDataCache, __layerStart);"));
			return block.WithTriviaFrom(s);
		}
	}

	private sealed class DrawRecordRewriter : CSharpSyntaxRewriter
	{
		private readonly SemanticModel _model;
		private readonly INamedTypeSymbol _spriteBatch;
		private readonly INamedTypeSymbol _tileBatch;
		public readonly SortedDictionary<string, int> Counts = new SortedDictionary<string, int>();
		public readonly List<string> Manual = new List<string>();
		public int Edits;
		// plan 69, 7g1 a1 (user decision Q5, 2026-12-10): the batch blend. Each SpriteBatch.Begin statement of the file (any
		// method) becomes `{ DrawRecorder.SetBlend(<blendState>); Begin(...); }` and each End `{ DrawRecorder.SetBlend(null); End(); }`,
		// so each recorded row carries the blend of the batch it was drawn in. Idempotent: a statement already preceded by SetBlend is skipped.
		public int BlendHooks;
		// plan 70, 8b2 slice 1: DrawBatchProbe.Begin / End (the sampler, the rasterizer's scissor test and the transform of each batch).
		public int BatchHooks;
		private readonly string _file;

		// The argument of a SpriteBatch.Begin parameter: the named one, else the positional one at `index`, else the default text.
		// `plain` is false when any argument is a ref or out argument (the caller reports it).
		private static string BatchArg(SeparatedSyntaxList<ArgumentSyntax> args, string name, int index, string absent, out bool plain)
		{
			plain = true;
			foreach (var x in args) if (!x.RefKindKeyword.IsKind(SyntaxKind.None)) { plain = false; return absent; }
			var a = args.FirstOrDefault(x => x.NameColon != null && x.NameColon.Name.Identifier.ValueText == name);
			if (a == null && args.Count > index && args[index].NameColon == null) a = args[index];
			return a == null ? absent : a.Expression.ToString();
		}

		// plan 69, 7g3 g item 3 (the entity shader of the recorder rows): each `if (CurrentDrawnEntityShader > 0)` of Main's
		// EntitySpriteDraw becomes `{ DrawRecorder.SetShader(shader > 0 ? shader : 0); if (...) ...; DrawRecorder.SetShader(0); }`.
		// The draws in the block (GameShaders.Armor.Apply and DrawData.Draw) carry the dye id; the else branch and any other draw carry 0.
		// Idempotent: an if already preceded by SetShader is skipped.
		public int ShaderHooks;

		public override SyntaxNode VisitIfStatement(IfStatementSyntax node)
		{
			var visited = (IfStatementSyntax)base.VisitIfStatement(node);
			var method = node.Ancestors().OfType<MethodDeclarationSyntax>().FirstOrDefault();
			var cls = node.Ancestors().OfType<TypeDeclarationSyntax>().FirstOrDefault();
			if (method == null || cls == null || cls.Identifier.ValueText != "Main" || method.Identifier.ValueText != "EntitySpriteDraw") return visited;
			if (node.Condition.ToString().Replace(" ", "") != "CurrentDrawnEntityShader>0") return visited;
			if (node.Parent is BlockSyntax pb)
			{
				int at = pb.Statements.IndexOf(node);
				if (at > 0 && pb.Statements[at - 1].ToString().Contains("DrawRecorder.SetShader(")) return visited;
			}
			ShaderHooks++;
			var set = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawRecorder.SetShader(global::Terraria.Main.CurrentDrawnEntityShader > 0 ? global::Terraria.Main.CurrentDrawnEntityShader : 0);");
			var reset = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawRecorder.SetShader(0);");
			return SyntaxFactory.Block(set, visited.WithoutTrivia(), reset).WithTriviaFrom(node);
		}

		public override SyntaxNode VisitExpressionStatement(ExpressionStatementSyntax node)
		{
			var visited = (ExpressionStatementSyntax)base.VisitExpressionStatement(node);
			// plan 69, 7g3 g item 5 (dust dyes): in Main.DrawDust, `armorShaderData = dust.shader;` is followed by
			// DrawRecorder.SetShaderObject(armorShaderData) (the recorder maps the object to its registry index, 0 for null), and the
			// closing `TimeLogger.Dust.AddTime(...)` is preceded by SetShader(0), so the draws after the dust carry no dye.
			// Idempotent: a statement already next to its hook is skipped.
			var dm = node.Ancestors().OfType<MethodDeclarationSyntax>().FirstOrDefault();
			var dc = node.Ancestors().OfType<TypeDeclarationSyntax>().FirstOrDefault();
			if (dm != null && dc != null && dc.Identifier.ValueText == "Main" && dm.Identifier.ValueText == "DrawDust")
			{
				string txt = node.ToString().Replace(" ", "");
				BlockSyntax pbd = node.Parent as BlockSyntax;
				int atd = pbd == null ? -1 : pbd.Statements.IndexOf(node);
				if (txt == "armorShaderData=dust.shader;")
				{
					if (atd >= 0 && atd + 1 < pbd.Statements.Count && pbd.Statements[atd + 1].ToString().Contains("DrawRecorder.SetShaderObject(")) return visited;
					ShaderHooks++;
					var setObj = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawRecorder.SetShaderObject(armorShaderData);");
					return SyntaxFactory.Block(visited.WithoutTrivia(), setObj).WithTriviaFrom(node);
				}
				if (txt == "TimeLogger.Dust.AddTime(fromTimestamp);")
				{
					if (atd > 0 && pbd.Statements[atd - 1].ToString().Contains("DrawRecorder.SetShader(")) return visited;
					ShaderHooks++;
					var resetD = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawRecorder.SetShader(0);");
					return SyntaxFactory.Block(resetD, visited.WithoutTrivia()).WithTriviaFrom(node);
				}
			}
			var inv = node.Expression as InvocationExpressionSyntax;
			if (inv == null || !(inv.Expression is MemberAccessExpressionSyntax member)) return visited;
			string name = member.Name.Identifier.ValueText;
			if (name != "Begin" && name != "End") return visited;
			var sym = _model.GetSymbolInfo(inv).Symbol as IMethodSymbol;
			if (sym == null || !SymbolEqualityComparer.Default.Equals(sym.ContainingType.OriginalDefinition, _spriteBatch)) return visited;
			// plan 70, 8b2 slice 1: the batch probe (DrawBatchProbe.Begin / End) follows the blend hook. A Begin or End already
			// preceded by the probe is skipped; one preceded by a blend hook only gets the probe (the migration of the 8a and 7g
			// hooks, which carried the blend alone); otherwise both are added.
			bool hasBlend = false;
			if (node.Parent is BlockSyntax pb)
			{
				int at = pb.Statements.IndexOf(node);
				if (at > 0 && pb.Statements[at - 1].ToString().Contains("DrawBatchProbe.")) return visited;
				hasBlend = at > 0 && pb.Statements[at - 1].ToString().Contains("DrawRecorder.SetBlend(");
			}
			string arg;
			if (name == "End") arg = "null";
			else
			{
				var args = inv.ArgumentList.Arguments;
				if (args.Count == 0) arg = "global::Microsoft.Xna.Framework.Graphics.BlendState.AlphaBlend";
				else
				{
					var a = args.FirstOrDefault(x => x.NameColon != null && x.NameColon.Name.Identifier.ValueText == "blendState");
					if (a == null && args.Count >= 2 && args[1].NameColon == null) a = args[1];
					if (a == null || args.Any(x => !x.RefKindKeyword.IsKind(SyntaxKind.None)))
					{
						Manual.Add(_file + " line " + (node.GetLocation().GetLineSpan().StartLinePosition.Line + 1) + ": Begin without a plain blend argument");
						return visited;
					}
					arg = a.Expression.ToString();
				}
			}
			var stmts = new List<StatementSyntax>();
			if (!hasBlend)
			{
				BlendHooks++;
				stmts.Add(SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawRecorder.SetBlend(" + arg + ");"));
			}
			if (name == "End")
			{
				stmts.Add(SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawBatchProbe.End();"));
			}
			else
			{
				// The state the batch draws with: sampler (XNA: null is LinearClamp), rasterizer (the scissor test is its
				// ScissorTestEnable; null is no scissor) and transform (XNA: identity). Positional or named, else the default.
				var args = inv.ArgumentList.Arguments;
				bool plainS, plainR, plainM;
				string samplerArg = BatchArg(args, "samplerState", 2, "null", out plainS);
				string rasterArg = BatchArg(args, "rasterizerState", 4, "null", out plainR);
				string matrixArg = BatchArg(args, "transformMatrix", 6, "global::Microsoft.Xna.Framework.Matrix.Identity", out plainM);
				if (!plainS || !plainR || !plainM)
				{
					Manual.Add(_file + " line " + (node.GetLocation().GetLineSpan().StartLinePosition.Line + 1) + ": Begin with a ref argument (batch probe)");
					return visited;
				}
				stmts.Add(SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawBatchProbe.Begin(" + arg + ", " + samplerArg + ", " + rasterArg + ", " + matrixArg + ");"));
			}
			BatchHooks++;
			stmts.Add(visited.WithoutTrivia());
			return SyntaxFactory.Block(stmts).WithTriviaFrom(node);
		}

		public DrawRecordRewriter(SemanticModel model, INamedTypeSymbol spriteBatch, INamedTypeSymbol tileBatch, string file)
		{
			_model = model;
			_spriteBatch = spriteBatch;
			_tileBatch = tileBatch;
			_file = file;
		}

		public override SyntaxNode VisitInvocationExpression(InvocationExpressionSyntax node)
		{
			var member = node.Expression as MemberAccessExpressionSyntax;
			if (member == null || member.Name.Identifier.ValueText != "Draw") return base.VisitInvocationExpression(node);
			var sym = _model.GetSymbolInfo(node).Symbol as IMethodSymbol;
			if (sym == null || sym.Name != "Draw") return base.VisitInvocationExpression(node);
			bool isTile = _tileBatch != null && SymbolEqualityComparer.Default.Equals(sym.ContainingType.OriginalDefinition, _tileBatch);
			if (!isTile && !SymbolEqualityComparer.Default.Equals(sym.ContainingType.OriginalDefinition, _spriteBatch))
				return base.VisitInvocationExpression(node);

			var method = node.Ancestors().OfType<MethodDeclarationSyntax>().FirstOrDefault();
			var cls = node.Ancestors().OfType<TypeDeclarationSyntax>().FirstOrDefault();
			bool inScope = method != null && cls != null && ((cls.Identifier.ValueText == "Main" && IsDrawRecordMethod(method.Identifier.ValueText))
				|| (cls.Identifier.ValueText == "DrawData" && method.Identifier.ValueText == "Draw")
				// plan 69, 7g1 a1 (Q5): the laser and the notification icon draws (Utils.cs 440-470 and DrawLaser 2797-2840)
				|| (cls.Identifier.ValueText == "Utils" && (method.Identifier.ValueText == "DrawLaser" || method.Identifier.ValueText == "DrawNotificationIcon"))
				|| (cls.Identifier.ValueText == "EmoteBubble" && method.Identifier.ValueText == "Draw") // plan 69, 7c part 3: emotes (GameContent/UI/EmoteBubble.cs)
				|| (cls.Identifier.ValueText == "SkyEntity" && method.Identifier.ValueText == "CommonDraw") // plan 69, 7f7a: ambient sky sprites (AmbientSky.cs: SkyEntity.CommonDraw)
				|| (EventSkyClasses.Contains(cls.Identifier.ValueText) && (method.Identifier.ValueText == "Draw" || method.Identifier.ValueText == "DrawLantern")) // plan 69, 7f7b: the event and boss skies
				|| PlayerDrawClasses.Contains(cls.Identifier.ValueText)); // plan 69, 7e1: the player draw classes (any method)
			if (!inScope) return base.VisitInvocationExpression(node);

			string key = string.Join(", ", sym.Parameters.Select(p => p.Type.ToDisplayString()));
			string where = _file + " " + method.Identifier.ValueText + " line " + (node.GetLocation().GetLineSpan().StartLinePosition.Line + 1);
			var args = node.ArgumentList.Arguments;
			// Named arguments stay as written (same evaluation order); their names must be the overload's parameter names,
			// which the recorder's overloads share with FNA's SpriteBatch.Draw.
			bool plain = args.All(a => a.RefKindKeyword.IsKind(SyntaxKind.None)
				&& (a.NameColon == null || sym.Parameters.Any(p => p.Name == a.NameColon.Name.Identifier.ValueText)));
			string callee_ = "global::Terraria.PortDiag.DrawRecorder.Draw";
			if (isTile)
			{
				// TileBatch: the recorder's DrawTile takes the same leading parameters and defaults the rest as TileBatch does.
				bool tileOk = plain && args.Count >= 4 && args.Count <= sym.Parameters.Length && key.StartsWith(DrawRecordTileKey, StringComparison.Ordinal);
				if (!tileOk)
				{
					Manual.Add(where + ": TileBatch " + key);
					return base.VisitInvocationExpression(node);
				}
				callee_ = "global::Terraria.PortDiag.DrawRecorder.DrawTile";
				Counts[method.Identifier.ValueText + " | TileBatch " + key] = Counts.GetValueOrDefault(method.Identifier.ValueText + " | TileBatch " + key) + 1;
				Edits++;
				var tArgs = args.Select(a => (ArgumentSyntax)Visit(a)).ToList();
				var tReceiver = SyntaxFactory.Argument(((ExpressionSyntax)Visit(member.Expression)).WithoutTrivia());
				var tList = new List<ArgumentSyntax> { tReceiver };
				tList.AddRange(tArgs.Select(a => a.WithoutTrivia()));
				return SyntaxFactory.InvocationExpression(SyntaxFactory.ParseExpression(callee_), SyntaxFactory.ArgumentList(SyntaxFactory.SeparatedList(tList)))
					.WithTriviaFrom(node);
			}
			if (!plain || args.Count != sym.Parameters.Length || !DrawRecordOverloads.Contains(key))
			{
				Manual.Add(where + ": " + key);
				return base.VisitInvocationExpression(node);
			}
			Counts[method.Identifier.ValueText + " | " + key] = Counts.GetValueOrDefault(method.Identifier.ValueText + " | " + key) + 1;
			Edits++;

			var visitedArgs = args.Select(a => (ArgumentSyntax)Visit(a)).ToList();
			var receiver = SyntaxFactory.Argument(((ExpressionSyntax)Visit(member.Expression)).WithoutTrivia());
			var callee = SyntaxFactory.ParseExpression(callee_);
			var list = new List<ArgumentSyntax> { receiver };
			list.AddRange(visitedArgs.Select(a => a.WithoutTrivia()));
			return SyntaxFactory.InvocationExpression(callee, SyntaxFactory.ArgumentList(SyntaxFactory.SeparatedList(list)))
				.WithTriviaFrom(node);
		}
	}

	// plan 70 (8a, question ii): the audio decision trace (`--mode audio-trace [--apply]`, host tree). Each SoundEngine play overload
	// gets one recorder call as its first statement (AudioRecorder.<kind>(label, the parameters)); Main.UpdateAudio gets one call
	// before `audioSystem.UpdateAudioEngine();`. The recorder (csharp/client/PortDiag/AudioRecorder.cs) does nothing unless
	// AUDIO_TRACE is set and reads only its arguments, so the game does the same work. A second apply finds the calls and changes nothing.
	private sealed class AudioTraceRewriter : CSharpSyntaxRewriter
	{
		public int Hooks;
		public readonly List<string> Unmatched = new List<string>();
		private static readonly HashSet<string> SoundMethods = new HashSet<string> { "PlaySound", "PlayTrackedSound", "PlayTrackedLoopedSound" };
		// parameter types (joined with ",") -> the recorder method that takes the same parameters.
		private static readonly Dictionary<string, string> SoundKinds = new Dictionary<string, string>
		{
			{ "int,Vector2,int,float", "IntVec" },
			{ "int,int,int,int,float,float", "Int" },
			{ "LegacySoundStyle,Vector2,float,float", "LegacyVec" },
			{ "LegacySoundStyle,int,int,float,float", "Legacy" },
			{ "SoundStyle,Vector2,SoundPlayOverrides", "TrackedVec" },
			{ "SoundStyle", "Tracked" },
			{ "SoundStyle,Vector2,ActiveSound.LoopedPlayCondition,SoundPlayOverrides", "TrackedLooped" },
		};

		public override SyntaxNode VisitMethodDeclaration(MethodDeclarationSyntax node)
		{
			if (node.Body == null) return base.VisitMethodDeclaration(node);
			var cls = node.Ancestors().OfType<TypeDeclarationSyntax>().FirstOrDefault();
			string clsName = cls == null ? null : cls.Identifier.ValueText;
			string name = node.Identifier.ValueText;
			if (clsName == "SoundEngine" && SoundMethods.Contains(name))
			{
				if (node.Body.ToString().Contains("AudioRecorder.")) return node;
				string key = string.Join(",", node.ParameterList.Parameters.Select(p => p.Type.ToString()));
				string kind;
				if (!SoundKinds.TryGetValue(key, out kind)) { Unmatched.Add(name + "(" + key + ")"); return node; }
				string names = string.Join(", ", node.ParameterList.Parameters.Select(p => p.Identifier.ValueText));
				string label = "SoundEngine." + name + "(" + key + ")";
				var stmt = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.AudioRecorder." + kind + "(\"" + label + "\", " + names + ");");
				Hooks++;
				return node.WithBody(node.Body.WithStatements(InsertLine(node.Body.Statements, 0, stmt)));
			}
			if (clsName == "Main" && name == "UpdateAudio")
			{
				if (node.Body.ToString().Contains("AudioRecorder.")) return node;
				var target = node.Body.DescendantNodes().OfType<ExpressionStatementSyntax>()
					.FirstOrDefault(s => s.Expression.ToString() == "audioSystem.UpdateAudioEngine()");
				var block = target == null ? null : target.Parent as BlockSyntax;
				if (block == null) { Unmatched.Add("Main.UpdateAudio: audioSystem.UpdateAudioEngine() not found"); return node; }
				int at = block.Statements.IndexOf(target);
				var stmt = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.AudioRecorder.Music(curMusic, newMusic, musicFade, allowMusic);");
				var newBlock = block.WithStatements(InsertLine(block.Statements, at, stmt));
				Hooks++;
				return node.ReplaceNode(block, newBlock);
			}
			return base.VisitMethodDeclaration(node);
		}

		// The new statement takes the indentation and leading trivia of the statement it goes before, on its own line.
		internal static SyntaxList<StatementSyntax> InsertLine(SyntaxList<StatementSyntax> list, int at, StatementSyntax stmt)
		{
			if (list.Count == 0) return list.Add(stmt.WithTrailingTrivia(SyntaxFactory.EndOfLine("\n")));
			var before = list[at];
			var lead = before.GetLeadingTrivia();
			var indent = lead.LastOrDefault(t => t.IsKind(SyntaxKind.WhitespaceTrivia));
			var newStmt = stmt.WithLeadingTrivia(lead).WithTrailingTrivia(SyntaxFactory.EndOfLine("\n"));
			var oldStmt = before.WithLeadingTrivia(indent.IsKind(SyntaxKind.None) ? default(SyntaxTriviaList) : SyntaxFactory.TriviaList(indent));
			return list.Replace(before, oldStmt).Insert(at, newStmt);
		}
	}

	// plan 70 (8b-prep, question i, the UI recorder): `--mode ui-record [--apply]`. In the UI scope, SpriteBatch.Draw calls (the
	// overloads of DrawRecordOverloads) become DrawRecorder.Draw, and DynamicSpriteFontExtensionMethods.DrawString calls become
	// DrawRecorder.Text (the overloads listed in UiTextOverloads); each DrawInterface* method of Main starts with a layer mark
	// (DrawRecorder.Layer). The UI scope: Main's DrawInterface* methods, Utils' text and panel helpers (DrawBorderString*,
	// DrawSplicedPanel, DrawPanel (8b3b: the separators' edges), DrawInvBG, DrawNine*), and every method of ChatManager. Other shapes are reported and refused.
	private sealed class UiRecordRewriter : CSharpSyntaxRewriter
	{
		private readonly SemanticModel _model;
		private readonly INamedTypeSymbol _spriteBatch;
		private readonly string _file;
		public readonly SortedDictionary<string, int> Counts = new SortedDictionary<string, int>();
		public readonly List<string> Manual = new List<string>();
		public readonly List<string> Layers = new List<string>();
		public int Edits;
		public int Marks;

		public UiRecordRewriter(SemanticModel model, INamedTypeSymbol spriteBatch, string file)
		{
			_model = model;
			_spriteBatch = spriteBatch;
			_file = file;
		}

		// plan 70 (8a, widened): every method of the UI files the census lists (UI/, GameContent/UI/, Chat/, Map/, Minimap/),
		// the Main methods of the census ranges that draw (MainUiMethods, from pristine Main.cs), and the helper classes.
		private static readonly string[] UiDirs = { "/host/Terraria/UI/", "/host/Terraria/GameContent/UI/", "/host/Terraria/Chat/", "/host/Terraria/Map/", "/host/Terraria/Minimap/" };
		private static readonly HashSet<string> MainUiMethods = new HashSet<string>
		{
			"DrawBestiaryIcon", "DrawBlockReplacementIcon", "DrawBuffIcon", "DrawBuilderAccToggles", "DrawCapture", "DrawClothesWindow",
			"DrawDebugSectionsOnMap", "DrawDefenseCounter", "DrawEmoteBubblesButton", "DrawGuideCraftText", "DrawHairWindow", "DrawHealthBar",
			"DrawHotbarLockIcon", "DrawInfoAccs", "DrawInterface", "DrawInterface_10_CheckCaptureManager", "DrawInterface_11_IngameOptionsMenu",
			"DrawInterface_12_IngameFancyUI", "DrawInterface_15_InvasionProgressBars", "DrawInterface_17_DiagnoseNet", "DrawInterface_19_SignTileBubble",
			"DrawInterface_1_2_DrawEntityMarkersInWorld", "DrawInterface_20_MultiplayerPlayerNames", "DrawInterface_33_MouseText", "DrawInterface_35_YouDied",
			"DrawInterface_36_Cursor", "DrawInterface_38_MouseCarriedObject", "DrawInterface_3_LaserRuler", "DrawInterface_40_InteractItemIcon",
			"DrawInterface_4_Ruler", "DrawInterface_5_GamepadLockOn", "DrawInterface_6_TileGridOption", "DrawInterface_GolfBallIndicator",
			"DrawInterface_Resources_Breath", "DrawInterface_Resources_GolfPower", "DrawInvasionProgress", "DrawInventory", "DrawLoadoutButtons",
			"DrawMap", "DrawMapFullscreenBackground", "DrawMapIcons_LastGolfballHit", "DrawMapIcons_PotionOfReturnAppearAfterUsePosition",
			"DrawMapIcons_PotionOfReturnHomePosition", "DrawMenu", "DrawMouseOver", "DrawNPCChatBubble", "DrawNPCHousesInUI", "DrawPVPIcons",
			"DrawPageIcons", "DrawPlayerChat", "DrawPlayerDeathMarker", "DrawSettingButton", "DrawSimpleSurfaceBackground", "DrawSmartCursor",
			"DrawSmartInteract", "DrawSocialMediaButtons", "DrawTorchBiomeSwapIcon", "DrawTrashItemSlot", "DrawVersionNumber", "DrawWallOfBoulders",
			"DrawWallOfCopperShortswords", "DrawWallOfFish", "DrawWithOutlines", "GUIBarsDrawInner", "GUIHotbarDrawInner",
		};

		private bool UiScope(string cls, string name)
		{
			string file = _file.Replace('\\', '/');
			if (UiDirs.Any(d => file.Contains(d))) return true;
			return (cls == "Main" && (MainUiMethods.Contains(name) || name.StartsWith("DrawInterface", StringComparison.Ordinal) || name.StartsWith("GUI", StringComparison.Ordinal)))
				|| cls == "ItemSlot"
				|| (cls == "Utils" && (name.StartsWith("DrawBorderString", StringComparison.Ordinal) || name == "DrawSplicedPanel" || name == "DrawPanel" || name == "DrawInvBG" || name.StartsWith("DrawNine", StringComparison.Ordinal)))
				|| cls == "ChatManager";
		}

		public override SyntaxNode VisitMethodDeclaration(MethodDeclarationSyntax node)
		{
			var cls = node.Ancestors().OfType<TypeDeclarationSyntax>().FirstOrDefault();
			string clsName = cls == null ? null : cls.Identifier.ValueText;
			string name = node.Identifier.ValueText;
			if (node.Body == null || !UiScope(clsName, name)) return base.VisitMethodDeclaration(node);
			var visited = (MethodDeclarationSyntax)base.VisitMethodDeclaration(node);
			if (clsName == "Main" && name.StartsWith("DrawInterface", StringComparison.Ordinal) && visited.Body.Statements.Count > 0 && !visited.Body.ToString().Contains("DrawRecorder.Layer("))
			{
				var stmt = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.DrawRecorder.Layer(\"" + name + "\");");
				Layers.Add(name);
				Marks++;
				return visited.WithBody(visited.Body.WithStatements(AudioTraceRewriter.InsertLine(visited.Body.Statements, 0, stmt)));
			}
			return visited;
		}

		public override SyntaxNode VisitInvocationExpression(InvocationExpressionSyntax node)
		{
			var member = node.Expression as MemberAccessExpressionSyntax;
			if (member == null) return base.VisitInvocationExpression(node);
			var sym = _model.GetSymbolInfo(node).Symbol as IMethodSymbol;
			if (sym == null) return base.VisitInvocationExpression(node);
			var method = node.Ancestors().OfType<MethodDeclarationSyntax>().FirstOrDefault();
			var cls = node.Ancestors().OfType<TypeDeclarationSyntax>().FirstOrDefault();
			if (method == null || cls == null || !UiScope(cls.Identifier.ValueText, method.Identifier.ValueText)) return base.VisitInvocationExpression(node);
			string caller = method.Identifier.ValueText;
			string where = _file + " " + caller + " line " + (node.GetLocation().GetLineSpan().StartLinePosition.Line + 1);
			var args = node.ArgumentList.Arguments;
			bool plain = args.All(a => a.RefKindKeyword.IsKind(SyntaxKind.None)
				&& (a.NameColon == null || sym.Parameters.Any(p => p.Name == a.NameColon.Name.Identifier.ValueText)));
			string key = string.Join(", ", sym.Parameters.Select(p => p.Type.ToDisplayString()));
			if (sym.Name == "DrawString" && sym.ContainingType != null && sym.ContainingType.Name == "DynamicSpriteFontExtensionMethods")
			{
				// The text shim: the same arguments, in the same order, to DrawRecorder.Text (its overloads mirror ReLogic's).
				if (!plain || !UiTextOverloads.Contains(key) || args.Count != sym.Parameters.Length)
				{
					Manual.Add(where + ": DrawString " + key);
					return base.VisitInvocationExpression(node);
				}
				Counts["DrawString | " + key] = Counts.GetValueOrDefault("DrawString | " + key) + 1;
				Edits++;
				var visitedArgs = args.Select(a => ((ArgumentSyntax)Visit(a)).WithoutTrivia()).ToList();
				return SyntaxFactory.InvocationExpression(SyntaxFactory.ParseExpression("global::Terraria.PortDiag.DrawRecorder.Text"), SyntaxFactory.ArgumentList(SyntaxFactory.SeparatedList(visitedArgs)))
					.WithTriviaFrom(node);
			}
			if (sym.Name != "Draw" || !SymbolEqualityComparer.Default.Equals(sym.ContainingType.OriginalDefinition, _spriteBatch))
				return base.VisitInvocationExpression(node);
			if (!plain || args.Count != sym.Parameters.Length || (!DrawRecordOverloads.Contains(key) && !UiExtraDrawOverloads.Contains(key)))
			{
				Manual.Add(where + ": " + key);
				return base.VisitInvocationExpression(node);
			}
			Counts[caller + " | " + key] = Counts.GetValueOrDefault(caller + " | " + key) + 1;
			Edits++;
			var dArgs = args.Select(a => ((ArgumentSyntax)Visit(a)).WithoutTrivia()).ToList();
			var receiver = SyntaxFactory.Argument(((ExpressionSyntax)Visit(member.Expression)).WithoutTrivia());
			var list = new List<ArgumentSyntax> { receiver };
			list.AddRange(dArgs);
			return SyntaxFactory.InvocationExpression(SyntaxFactory.ParseExpression("global::Terraria.PortDiag.DrawRecorder.Draw"), SyntaxFactory.ArgumentList(SyntaxFactory.SeparatedList(list)))
				.WithTriviaFrom(node);
		}
	}

	// DynamicSpriteFontExtensionMethods.DrawString overloads the UI recorder shims (keys: the parameter types, as ToDisplayString).
	// plan 70 (8a, widened): the UI-only draw and text overloads (position and colour, no rotation or scale).
	private static readonly HashSet<string> UiExtraDrawOverloads = new HashSet<string>
	{
		"Microsoft.Xna.Framework.Graphics.Texture2D, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Color",
	};

	private static readonly HashSet<string> UiTextOverloads = new HashSet<string>
	{
		"Microsoft.Xna.Framework.Graphics.SpriteBatch, ReLogic.Graphics.DynamicSpriteFont, string, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Color, float, Microsoft.Xna.Framework.Vector2, float, Microsoft.Xna.Framework.Graphics.SpriteEffects, float, Microsoft.Xna.Framework.Vector2[], Microsoft.Xna.Framework.Color[]",
		"Microsoft.Xna.Framework.Graphics.SpriteBatch, ReLogic.Graphics.DynamicSpriteFont, string, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Color, float, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Graphics.SpriteEffects, float",
		"Microsoft.Xna.Framework.Graphics.SpriteBatch, ReLogic.Graphics.DynamicSpriteFont, string, Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework.Color",
	};

	private static int RewriteUiRecord(Compilation compilation, List<SyntaxTree> trees, bool apply)
	{
		var spriteBatch = compilation.GetTypeByMetadataName("Microsoft.Xna.Framework.Graphics.SpriteBatch");
		if (spriteBatch == null) { Console.Error.WriteLine("ui-record: SpriteBatch not found in the compilation; nothing written"); return 3; }
		var hostTrees = trees.Where(t => t.FilePath.Replace('\\', '/').Contains("/host/Terraria/")).OrderBy(t => t.FilePath, StringComparer.Ordinal).ToList();
		int edits = 0, marks = 0, manual = 0, files = 0;
		var layers = new List<string>();
		var counts = new SortedDictionary<string, int>();
		foreach (var tree in hostTrees)
		{
			string rel = Rel(tree.FilePath);
			var rewriter = new UiRecordRewriter(compilation.GetSemanticModel(tree), spriteBatch, rel);
			var outNode = rewriter.Visit(tree.GetRoot());
			foreach (var kv in rewriter.Counts) counts[kv.Key] = counts.GetValueOrDefault(kv.Key) + kv.Value;
			layers.AddRange(rewriter.Layers);
			foreach (var m in rewriter.Manual) Console.Error.WriteLine("  MANUAL (not rewritten): " + m);
			manual += rewriter.Manual.Count;
			if (rewriter.Manual.Count > 0 && apply) { Console.Error.WriteLine("ui-record: " + rewriter.Manual.Count + " MANUAL site(s) in " + rel + "; refusing to apply"); return 4; }
			if (apply && rewriter.Edits + rewriter.Marks > 0) File.WriteAllText(tree.FilePath, outNode.ToFullString());
			edits += rewriter.Edits;
			marks += rewriter.Marks;
			if (rewriter.Edits + rewriter.Marks > 0) files++;
		}
		foreach (var kv in counts) Console.WriteLine("  " + kv.Key + ": " + kv.Value);
		foreach (var l in layers) Console.WriteLine("  layer mark: " + l);
		Console.WriteLine("ui-record " + (apply ? "applied" : "would apply") + ": " + edits + " draw edit(s), " + marks + " layer mark(s) in " + files + " file(s), " + manual + " manual");
		return manual > 0 && apply ? 4 : 0;
	}

	// plan 69 (7g6 s2): the light recorder (`--mode light-record [--apply]`, host and server trees). The two `Lighting.AddLight`
	// overloads that reach the engine (the torch-colour one and the (i, j, r, g, b) one) start with one recorder call
	// (LightRecorder.Add, csharp/common/PortDiag/LightRecorder.cs), before the `gamePaused` / `netMode` guard, so a dedicated
	// server records too. The entity update methods (NPC.UpdateNPC, Projectile.Update, Player.Update, WorldItem.UpdateItem,
	// Dust.UpdateDust, Gore.Update) get `LightRecorder.Enter(kind, type, index)` first and `Leave()` in a finally, so each light
	// is logged under the entity that made it. The recorder reads only its arguments and changes nothing in the game; a second
	// apply finds the calls and changes nothing.
	private sealed class LightRecordRewriter : CSharpSyntaxRewriter
	{
		public int Hooks;
		public readonly List<string> Unmatched = new List<string>();
		private readonly bool _lighting;
		public LightRecordRewriter(bool lighting) { _lighting = lighting; }

		// (class, method, parameter count) -> the Enter arguments (kind, type, index).
		private static readonly Dictionary<string, string> Contexts = new Dictionary<string, string>
		{
			{ "NPC.UpdateNPC/1", "1, this.type, i" },
			{ "Projectile.Update/1", "2, this.type, i" },
			{ "Player.Update/1", "3, 0, i" },
			{ "WorldItem.UpdateItem/1", "4, this.type, i" },
			{ "Dust.UpdateDust/0", "5, 0, 0" },
			{ "Gore.Update/0", "6, this.type, 0" },
		};

		public override SyntaxNode VisitMethodDeclaration(MethodDeclarationSyntax node)
		{
			if (node.Body == null) return base.VisitMethodDeclaration(node);
			var cls = node.Parent as TypeDeclarationSyntax;
			string clsName = cls == null ? null : cls.Identifier.ValueText;
			string name = node.Identifier.ValueText;
			if (_lighting)
			{
				if (clsName != "Lighting" || name != "AddLight") return node;
				if (node.Body.ToString().Contains("LightRecorder.")) return node;
				string key = string.Join(",", node.ParameterList.Parameters.Select(p => p.Type.ToString()));
				if (key == "int,int,int,float")
				{
					// After the TorchID.TorchColor(...) line: the colour is R, G, B times the amount.
					var first = node.Body.Statements[0];
					var stmt = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.LightRecorder.Add(i, j, R * lightAmount, G * lightAmount, B * lightAmount);");
					Hooks++;
					return node.WithBody(node.Body.WithStatements(AudioTraceRewriter.InsertLine(node.Body.Statements, 1, stmt)));
				}
				if (key == "int,int,float,float,float")
				{
					var stmt = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.LightRecorder.Add(i, j, r, g, b);");
					Hooks++;
					return node.WithBody(node.Body.WithStatements(AudioTraceRewriter.InsertLine(node.Body.Statements, 0, stmt)));
				}
				return node;
			}
			string ctx;
			string ctxKey = clsName + "." + name + "/" + node.ParameterList.Parameters.Count;
			if (clsName != null && Contexts.TryGetValue(ctxKey, out ctx) && node.Parent is ClassDeclarationSyntax && !node.Modifiers.Any(m => m.IsKind(SyntaxKind.AbstractKeyword)))
			{
				if (node.Body.ToString().Contains("LightRecorder.")) return node;
				if (clsName == "Player" && node.ParameterList.Parameters[0].Type.ToString() != "int") return node;
				string args = node.Modifiers.Any(m => m.IsKind(SyntaxKind.StaticKeyword)) ? ctx.Replace("this.type", "0") : ctx;
				var enter = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.LightRecorder.Enter(" + args + ");");
				var leave = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.LightRecorder.Leave();");
				var tryStmt = SyntaxFactory.TryStatement(node.Body.WithoutTrivia(), default(SyntaxList<CatchClauseSyntax>), SyntaxFactory.FinallyClause(SyntaxFactory.Block(leave)));
				var body = SyntaxFactory.Block(enter, tryStmt).WithTriviaFrom(node.Body);
				Hooks++;
				return node.WithBody(body);
			}
			return node;
		}
	}

	// plan 69 (7g6 s6): `--mode dark-safe [--apply]`. `DontStarveDarknessDamageDealer.IsPlayerSafe(Player)` first asks
	// SimInput.ClientDarkSafe(player) for the client's reading of the light (the input bits DarkKnown / DarkSafe of this tick's
	// PlayerInput) and returns it when there is one; otherwise it reads the light as before.
	private static int RewriteDarkSafe(List<SyntaxTree> trees, bool apply)
	{
		int hooks = 0;
		// (1) IsPlayerSafe.
		const string suffix = "/Terraria/GameContent/DontStarveDarknessDamageDealer.cs";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
		if (tree == null) { Console.Error.WriteLine("dark-safe: expected exactly one " + suffix + "; nothing written"); return 4; }
		var method = tree.GetRoot().DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "IsPlayerSafe");
		if (method == null || method.Body == null) { Console.Error.WriteLine("dark-safe: IsPlayerSafe not found"); return 4; }
		if (!method.Body.ToString().Contains("SimInput."))
		{
			var stmt = SyntaxFactory.ParseStatement("{ int client = global::Terraria.PortDiag.SimInput.ClientDarkSafe(player); if (client >= 0) { return client == 1; } }");
			var inner = ((BlockSyntax)stmt).Statements[0];
			var inner2 = ((BlockSyntax)stmt).Statements[1];
			var body = method.Body.WithStatements(AudioTraceRewriter.InsertLine(AudioTraceRewriter.InsertLine(method.Body.Statements, 0, inner2), 0, inner));
			var outNode = tree.GetRoot().ReplaceNode(method, method.WithBody(body));
			if (apply) File.WriteAllText(tree.FilePath, outNode.ToFullString());
			hooks++;
		}
		// (2) Player.HeroicisWingDust: the remapped lightness comes from the owning client's reading when the input has one.
		var ptree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Player.cs"));
		if (ptree == null) { Console.Error.WriteLine("dark-safe: expected exactly one /Terraria/Player.cs; nothing written"); return 4; }
		var wing = ptree.GetRoot().DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "HeroicisWingDust");
		if (wing == null || wing.Body == null) { Console.Error.WriteLine("dark-safe: HeroicisWingDust not found"); return 4; }
		if (!wing.Body.ToString().Contains("SimInput."))
		{
			int at = -1;
			var stmts = wing.Body.Statements;
			for (int k = 0; k < stmts.Count; k++)
				if (stmts[k].ToString().Replace(" ", "").StartsWith("z=Utils.Remap(z,0.2f,0.4f,0f,1f);")) at = k;
			if (at < 0) { Console.Error.WriteLine("dark-safe: the Remap statement in HeroicisWingDust not found"); return 4; }
			var hook = SyntaxFactory.ParseStatement("{ float clientZ = global::Terraria.PortDiag.SimInput.ClientWingLight(this); if (clientZ >= 0f) { z = clientZ; } }");
			var a = ((BlockSyntax)hook).Statements[0];
			var b = ((BlockSyntax)hook).Statements[1];
			var nb = wing.Body.WithStatements(AudioTraceRewriter.InsertLine(AudioTraceRewriter.InsertLine(stmts, at + 1, b), at + 1, a));
			var pout = ptree.GetRoot().ReplaceNode(wing, wing.WithBody(nb));
			if (apply) File.WriteAllText(ptree.FilePath, pout.ToFullString());
			hooks++;
		}
		Console.WriteLine("dark-safe " + (apply ? "applied" : "would apply") + ": " + hooks + " hook(s)" + (hooks == 0 ? " (already present)" : ""));
		return 0;
	}

	// plan 70 (8i v59, user decision 2026-12-17): `--mode invasion-report [--apply]` (server and host trees). `Main.ReportInvasionProgress`
	// starts with `global::Terraria.PortDiag.SimHost.InvasionReported();`, which only adds 1 to the report counter the snapshot's UI
	// section carries (the client bar refills its display timer when the counter changes, as the report does in vanilla). The game
	// does the same work. A second apply finds the call and changes nothing.
	private static int RewriteInvasionReport(List<SyntaxTree> trees, bool apply)
	{
		const string suffix = "/Terraria/Main.cs";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
		if (tree == null) { Console.Error.WriteLine("invasion-report: expected exactly one " + suffix + "; nothing written"); return 4; }
		var method = tree.GetRoot().DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "ReportInvasionProgress" && m.Parent is ClassDeclarationSyntax c && c.Identifier.ValueText == "Main");
		if (method == null || method.Body == null) { Console.Error.WriteLine("invasion-report: Main.ReportInvasionProgress not found (or not unique)"); return 4; }
		int hooks = 0;
		if (!method.Body.ToString().Contains("SimHost.InvasionReported"))
		{
			var stmt = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.SimHost.InvasionReported();");
			var body = method.Body.WithStatements(AudioTraceRewriter.InsertLine(method.Body.Statements, 0, stmt));
			var outNode = tree.GetRoot().ReplaceNode(method, method.WithBody(body));
			if (apply) File.WriteAllText(tree.FilePath, outNode.ToFullString());
			hooks++;
		}
		Console.WriteLine("invasion-report " + (apply ? "applied" : "would apply") + ": " + hooks + " hook(s)" + (hooks == 0 ? " (already present)" : ""));
		return 0;
	}

	// plan 72 (10a.12 close-out 2a, no bump): `--mode save-guard [--apply]` (server and host trees, Terraria/Program.cs). After the
	// `SavePath = ...` statement of `Program.LaunchGame` it inserts `global::Terraria.PortDiag.SaveGuard.CheckStart(SavePath,
	// LaunchParameters);`: the process exits (code 97, a logged error) before anything is written when the save folder or a path
	// argument is inside the real saves (`~/.local/share/Terraria`) or the sandbox originals (`~/.cache/ref-sandbox-1`), unless
	// TRS_ALLOW_REAL_SAVES=1 (csharp/common/PortDiag/SaveGuard.cs). A second apply finds the call and changes nothing.
	private static int RewriteSaveGuard(List<SyntaxTree> trees, bool apply)
	{
		const string suffix = "/Terraria/Program.cs";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
		if (tree == null) { Console.Error.WriteLine("save-guard: expected exactly one " + suffix + "; nothing written"); return 4; }
		var root = tree.GetRoot();
		var method = root.DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "LaunchGame");
		if (method == null || method.Body == null) { Console.Error.WriteLine("save-guard: Program.LaunchGame not found (or not unique)"); return 4; }
		if (method.Body.ToString().Contains("SaveGuard.CheckStart(")) { Console.WriteLine("save-guard " + (apply ? "applied" : "would apply") + ": 0 hook(s) (already present)"); return 0; }
		var anchor = method.Body.Statements.OfType<ExpressionStatementSyntax>().Where(st => st.ToString().TrimStart().StartsWith("SavePath = ")).ToList();
		if (anchor.Count != 1) { Console.Error.WriteLine("save-guard: expected one `SavePath = ` statement, found " + anchor.Count + "; nothing written"); return 4; }
		int at = method.Body.Statements.IndexOf(anchor[0]) + 1;
		var stmt = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.SaveGuard.CheckStart(SavePath, LaunchParameters);");
		var body = method.Body.WithStatements(AudioTraceRewriter.InsertLine(method.Body.Statements, at, stmt));
		var outNode = root.ReplaceNode(method, method.WithBody(body));
		if (apply) File.WriteAllText(tree.FilePath, outNode.ToFullString());
		Console.WriteLine("save-guard " + (apply ? "applied" : "would apply") + ": 1 hook(s)");
		return 0;
	}

	// plan 72 (10a.9 item 2, bestiary entries, no bump): `--mode bestiary-dump [--apply]` (server and host trees, Terraria/Main.cs).
	// After `bestiaryDatabaseNPCsPopulator.AddDropOverrides(bestiaryDatabase);` in the Load method it inserts
	// `global::Terraria.PortDiag.BestiaryDump.Run(bestiaryDatabase);`. The call reads BESTIARY_DUMP and returns when it is unset
	// (csharp/common/PortDiag/BestiaryDump.cs). A second apply finds the call and changes nothing.
	private static int RewriteBestiaryDump(List<SyntaxTree> trees, bool apply)
	{
		const string suffix = "/Terraria/Main.cs";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
		if (tree == null) { Console.Error.WriteLine("bestiary-dump: expected exactly one " + suffix + "; nothing written"); return 4; }
		var root = tree.GetRoot();
		const string anchor = "bestiaryDatabaseNPCsPopulator.AddDropOverrides(bestiaryDatabase);";
		var found = root.DescendantNodes().OfType<ExpressionStatementSyntax>().Where(s => s.ToString().Trim() == anchor).ToList();
		if (found.Count != 1) { Console.Error.WriteLine("bestiary-dump: expected one anchor statement, found " + found.Count + "; nothing written"); return 4; }
		var anchorStmt = found[0];
		if (anchorStmt.Parent is not BlockSyntax block) { Console.Error.WriteLine("bestiary-dump: anchor is not in a block; nothing written"); return 4; }
		if (block.ToString().Contains("BestiaryDump.Run(")) { Console.WriteLine("bestiary-dump " + (apply ? "applied" : "would apply") + ": 0 hook(s) (already present)"); return 0; }
		int at = block.Statements.IndexOf(anchorStmt) + 1;
		var stmt = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.BestiaryDump.Run(bestiaryDatabase);");
		var newBlock = block.WithStatements(AudioTraceRewriter.InsertLine(block.Statements, at, stmt));
		var outNode = root.ReplaceNode(block, newBlock);
		if (apply) File.WriteAllText(tree.FilePath, outNode.ToFullString());
		Console.WriteLine("bestiary-dump " + (apply ? "applied" : "would apply") + ": 1 hook(s)");
		return 0;
	}

	// plan 72 (10a.7 item 2, popups, no bump): `--mode popup-feed [--apply]` (server and host trees, Terraria/PopupText.cs). Before
	// the `if (Main.netMode == 2)` check of each NewText overload (AdvancedPopupRequest, NPC, item) it inserts a call to
	// global::Terraria.PortDiag.PopupFeed.New{Advanced,Npc,Item} with the overload's own parameters. The call only records the
	// arguments (csharp/common/PortDiag/PopupFeed.cs); the netMode return and everything after it are unchanged. A second apply
	// finds the calls and changes nothing.
	private static int RewritePopupFeed(List<SyntaxTree> trees, bool apply)
	{
		const string suffix = "/Terraria/PopupText.cs";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
		if (tree == null) { Console.Error.WriteLine("popup-feed: expected exactly one " + suffix + "; nothing written"); return 4; }
		var root = tree.GetRoot();
		var methods = root.DescendantNodes().OfType<MethodDeclarationSyntax>()
			.Where(m => m.Identifier.ValueText == "NewText" && m.Body != null && m.Parent is ClassDeclarationSyntax c && c.Identifier.ValueText == "PopupText")
			.ToList();
		if (methods.Count != 3) { Console.Error.WriteLine("popup-feed: expected three PopupText.NewText overloads, found " + methods.Count + "; nothing written"); return 4; }
		var replacements = new Dictionary<MethodDeclarationSyntax, MethodDeclarationSyntax>();
		foreach (var m in methods)
		{
			var ps = m.ParameterList.Parameters;
			string kind;
			if (ps.Count == 2 && ps[0].Type.ToString() == "AdvancedPopupRequest") kind = "NewAdvanced";
			else if (ps.Count == 4 && ps[1].Type.ToString() == "int") kind = "NewNpc";
			else if (ps.Count == 6 && ps[1].Type.ToString() == "Item") kind = "NewItem";
			else { Console.Error.WriteLine("popup-feed: unexpected NewText signature " + m.ParameterList + "; nothing written"); return 4; }
			if (m.Body.ToString().Contains("PortDiag.PopupFeed.")) continue;
			int at = -1;
			for (int i = 0; i < m.Body.Statements.Count; i++)
			{
				if (m.Body.Statements[i] is IfStatementSyntax ifs && ifs.Condition.ToString().Replace(" ", "") == "Main.netMode==2") { at = i; break; }
			}
			if (at < 0) { Console.Error.WriteLine("popup-feed: " + kind + " has no netMode check; nothing written"); return 4; }
			string args = string.Join(", ", ps.Select(p => p.Identifier.ValueText));
			var stmt = SyntaxFactory.ParseStatement("global::Terraria.PortDiag.PopupFeed." + kind + "(" + args + ");");
			var body = m.Body.WithStatements(AudioTraceRewriter.InsertLine(m.Body.Statements, at, stmt));
			replacements[m] = m.WithBody(body);
		}
		int hooks = replacements.Count;
		if (hooks > 0)
		{
			var outNode = root.ReplaceNodes(replacements.Keys, (orig, _) => replacements[orig]);
			if (apply) File.WriteAllText(tree.FilePath, outNode.ToFullString());
		}
		Console.WriteLine("popup-feed " + (apply ? "applied" : "would apply") + ": " + hooks + " hook(s)" + (hooks == 0 ? " (already present)" : ""));
		return 0;
	}

	// plan 72 (10a visual follow-up round 2, no bump): `--mode linked-styles [--apply]` (server and host trees; Terraria/Player.cs).
	// The linked host is a dedicated server, and ItemCheck_ApplyUseStyle / ItemCheck_ApplyHoldStyle test `Main.dedServ` (return, or skip the
	// itemLocation / itemRotation / composite arm writes), so the linked local player never got its held-item pose (no arm over the
	// sword, held items at stale positions). Inside those two method bodies every `Main.dedServ` becomes
	// `global::Terraria.PortDiag.LinkedLocal.ServerOnly(this)` (Main.dedServ, except for the linked local player on the linked scope).
	// Unlinked it is Main.dedServ itself. Refuses unless both methods are found exactly once. A second apply changes nothing.
	// Plan 72 round 2 (torch pose): Item.GetDrawHitbox returns Rectangle.Empty on a dedicated server, so the linked host's hold and use styles
	// saw a zero-width item frame (the torch sat 7 px too close). First statement of GetDrawHitbox becomes
	// `if (global::Terraria.PortDiag.LinkedLocal.TryDrawHitbox(type, out Rectangle portFrame)) return portFrame;` (false unless the linked
	// scope has the item size table). Refuses unless the method is found exactly once; a second apply changes nothing.
	// Plan 72 round 2 (hover tooltips): Player.LookForTileInteractions returns at once on `Main.netMode == 2`, so the linked host never set
	// Main.signHover / signBubble (the sign tooltip and the "..." bubble) for the local player. In that method only, `Main.netMode == 2`
	// becomes `global::Terraria.PortDiag.LinkedLocal.NetServer(this)` (Main.netMode == 2 except for the linked local player). Refuses
	// unless the method is found exactly once; a second apply changes nothing.
	private static int RewriteLinkedTileLook(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(x => x.FilePath.Replace('\\', '/').EndsWith("/Terraria/Player.cs"));
		if (tree == null) { Console.Error.WriteLine("linked-tile-look: Player.cs missing; nothing written"); return 4; }
		string t = texts[tree.FilePath];
		const string sig = "public void LookForTileInteractions()\n\t{\n";
		int a = t.IndexOf(sig, StringComparison.Ordinal);
		if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("linked-tile-look: LookForTileInteractions not found exactly once; nothing written"); return 4; }
		int open = a + sig.Length - 3, depth = 0, end = -1;
		for (int i = open; i < t.Length; i++)
		{
			if (t[i] == '{') depth++;
			else if (t[i] == '}') { depth--; if (depth == 0) { end = i; break; } }
		}
		if (end < 0) { Console.Error.WriteLine("linked-tile-look: body not closed; nothing written"); return 4; }
		string body = t.Substring(open, end - open);
		int n = 0, k = 0;
		while ((k = body.IndexOf("Main.netMode == 2", k, StringComparison.Ordinal)) >= 0) { n++; k += 4; }
		bool guardMissing = body.Contains("Main.InGameUI.CurrentState == Main.BestiaryUI") && !body.Contains("CurrentState != null && Main.InGameUI.CurrentState");
		if (n > 0 || guardMissing)
		{
			body = body.Replace("Main.netMode == 2", "global::Terraria.PortDiag.LinkedLocal.NetServer(this)");
			// A dedicated server has no bestiary screen: CurrentState and BestiaryUI are both null there, and null == null would return.
			body = body.Replace("Main.InGameUI.CurrentState == Main.BestiaryUI", "(Main.InGameUI.CurrentState != null && Main.InGameUI.CurrentState == Main.BestiaryUI)");
			t = t.Substring(0, open) + body + t.Substring(end);
			if (apply) File.WriteAllText(tree.FilePath, t);
		}
		Console.WriteLine("linked-tile-look " + (apply ? "applied" : "would apply") + ": " + n + " edit(s) in " + (n > 0 ? 1 : 0) + " file(s)");
		return 0;
	}

	// Plan 72 round 2 (achievement popup): AchievementsHelper.NotifyProgressionEvent sends packet 98 on `Main.netMode == 2` and never calls
	// OnProgressionEvent, so the linked local player never completed event achievements (a town NPC arriving, bosses, invasions). On the
	// linked scope the gate becomes `Main.netMode == 2 && !global::Terraria.PortDiag.LinkedLocal.Active` (the local handler runs). One edit
	// in that method only; refuses unless it is found exactly once; a second apply changes nothing.
	private static int RewriteLinkedProgression(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(x => x.FilePath.Replace('\\', '/').EndsWith("/Achievements/AchievementsHelper.cs"));
		if (tree == null) { Console.Error.WriteLine("linked-progression: AchievementsHelper.cs missing; nothing written"); return 4; }
		string t = texts[tree.FilePath];
		const string sig = "public static void NotifyProgressionEvent(int eventID)\n\t{\n\t\tif (Main.netMode == 2)\n";
		const string done = "public static void NotifyProgressionEvent(int eventID)\n\t{\n\t\tif (Main.netMode == 2 && !global::Terraria.PortDiag.LinkedLocal.Active)\n";
		if (t.Contains(done)) { Console.WriteLine("linked-progression " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		int a = t.IndexOf(sig, StringComparison.Ordinal);
		if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("linked-progression: NotifyProgressionEvent not found exactly once; nothing written"); return 4; }
		t = t.Substring(0, a) + done + t.Substring(a + sig.Length);
		if (apply) File.WriteAllText(tree.FilePath, t);
		Console.WriteLine("linked-progression " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	// Plan 72 round 2 (the chat line of an achievement, arrival and death messages): RemadeChatMonitor.AddNewMessage adds nothing on a dedicated
	// server (`!Main.dedServ`), so the linked host's monitor never held a line for the UI feed. After its Trace line the method gets
	// `if (Main.dedServ && global::Terraria.PortDiag.LinkedLocal.AddChatLine(this, text, color, widthLimitInPixels)) return;` (false unless the
	// linked scope is on; the line is added without wrapping, the client wraps by the OriginalText). One edit; refuses unless the method is
	// found exactly once; a second apply changes nothing.
	private static int RewriteLinkedChat(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(x => x.FilePath.Replace('\\', '/').EndsWith("/UI/Chat/RemadeChatMonitor.cs"));
		if (tree == null) { Console.Error.WriteLine("linked-chat: RemadeChatMonitor.cs missing; nothing written"); return 4; }
		string t = texts[tree.FilePath];
		// ChatHelper.BroadcastChatMessageAs: on the linked host the broadcast also reaches the local chat (the death text), as the client's
		// DisplayMessage does in single player.
		int chatEdits = 0;
		{
			var ct = trees.SingleOrDefault(x => x.FilePath.Replace('\\', '/').EndsWith("/Chat/ChatHelper.cs"));
			if (ct != null)
			{
				string c = texts[ct.FilePath];
				const string csig = "\t\t\tif (Main.dedServ)\n\t\t\t{\n\t\t\t\tNetPacket packet = NetTextModule.SerializeServerMessage(text, color, messageAuthor);\n\t\t\t\tNetManager.Instance.Broadcast(";
				if (!c.Contains("LinkedLocal.Active") && c.IndexOf(csig, StringComparison.Ordinal) >= 0)
				{
					int ci = c.IndexOf(csig, StringComparison.Ordinal);
					c = c.Substring(0, ci) + "\t\t\tif (Main.dedServ && global::Terraria.PortDiag.LinkedLocal.Active)\n\t\t\t{\n\t\t\t\tMain.NewText(text.ToString(), color.R, color.G, color.B);\n\t\t\t}\n" + c.Substring(ci);
					if (apply) File.WriteAllText(ct.FilePath, c);
					chatEdits++;
				}
			}
		}
		if (t.Contains("LinkedLocal.AddChatLine")) { Console.WriteLine("linked-chat " + (apply ? "applied" : "would apply") + ": " + chatEdits + " edit(s) in " + chatEdits + " file(s)"); return 0; }
		const string sig = "public void AddNewMessage(string text, Color color, int widthLimitInPixels = -1)\n\t{\n\t\tTrace.WriteLine(\"[chat] \" + text);\n";
		int a = t.IndexOf(sig, StringComparison.Ordinal);
		if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("linked-chat: AddNewMessage not found exactly once; nothing written"); return 4; }
		int at = a + sig.Length;
		t = t.Substring(0, at) + "\t\tif (Main.dedServ && global::Terraria.PortDiag.LinkedLocal.AddChatLine(this, text, color, widthLimitInPixels))\n\t\t{\n\t\t\treturn;\n\t\t}\n" + t.Substring(at);
		if (apply) File.WriteAllText(tree.FilePath, t);
		Console.WriteLine("linked-chat " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteLinkedHitbox(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(x => x.FilePath.Replace('\\', '/').EndsWith("/Terraria/Item.cs"));
		if (tree == null) { Console.Error.WriteLine("linked-hitbox: Item.cs missing; nothing written"); return 4; }
		string t = texts[tree.FilePath];
		if (t.Contains("LinkedLocal.TryDrawHitbox")) { Console.WriteLine("linked-hitbox " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0; }
		const string sig = "public static Rectangle GetDrawHitbox(int type, Player user)\n\t{\n";
		int a = t.IndexOf(sig, StringComparison.Ordinal);
		if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("linked-hitbox: GetDrawHitbox not found exactly once; nothing written"); return 4; }
		int at = a + sig.Length;
		t = t.Substring(0, at) + "\t\tif (global::Terraria.PortDiag.LinkedLocal.TryDrawHitbox(type, out Rectangle portFrame))\n\t\t{\n\t\t\treturn portFrame;\n\t\t}\n" + t.Substring(at);
		if (apply) File.WriteAllText(tree.FilePath, t);
		Console.WriteLine("linked-hitbox " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	private static int RewriteLinkedStyles(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(x => x.FilePath.Replace('\\', '/').EndsWith("/Terraria/Player.cs"));
		if (tree == null) { Console.Error.WriteLine("linked-styles: Player.cs missing; nothing written"); return 4; }
		string t = texts[tree.FilePath];
		int edits = 0;
		foreach (string name in new[] { "ItemCheck_ApplyUseStyleCSharp", "ItemCheck_ApplyHoldStyleCSharp", "ItemCheck_ApplyUseStyle", "ItemCheck_ApplyHoldStyle" })
		{
			string sig = " void " + name + "(float mountOffset, Item sItem, Rectangle heldItemFrame)\n\t{\n";
			int a = t.IndexOf(sig, StringComparison.Ordinal);
			if (a < 0) { if (name.EndsWith("CSharp")) continue; else continue; }
			if (t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("linked-styles: " + name + " found twice; nothing written"); return 4; }
			int open = a + sig.Length - 3, depth = 0, end = -1;
			for (int i = open; i < t.Length; i++)
			{
				if (t[i] == '{') depth++;
				else if (t[i] == '}') { depth--; if (depth == 0) { end = i; break; } }
			}
			if (end < 0) { Console.Error.WriteLine("linked-styles: " + name + " body not closed; nothing written"); return 4; }
			string body = t.Substring(open, end - open);
			int n = 0, k = 0;
			while ((k = body.IndexOf("Main.dedServ", k, StringComparison.Ordinal)) >= 0) { n++; k += 4; }
			if (n == 0) continue;
			body = body.Replace("Main.dedServ", "global::Terraria.PortDiag.LinkedLocal.ServerOnly(this)");
			t = t.Substring(0, open) + body + t.Substring(end);
			edits += n;
		}
		var wrapperCount = 0;
		if (apply && edits > 0) File.WriteAllText(tree.FilePath, t);
		Console.WriteLine("linked-styles " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + (edits > 0 ? 1 : 0) + " file(s)" + (wrapperCount == 0 ? "" : ""));
		return 0;
	}

	// plan 72 (10a visual follow-up item 13, hits, no bump): `--mode hit-feed [--apply]` (server and host trees; Terraria/Dust.cs,
	// Gore.cs, CombatText.cs). (1) Dust.NewDust: first statement `if (HitFeed.Capturing && !HitFeed.InDust) { using (HitFeed.EnterDust()) return NewDust(...); }`
	// (the call runs again with the dedicated-server return and the screen test open and under the "Effects" random stream), and the two
	// tests read `&& !HitFeed.InDust`. (2) Gore.NewGore(Vector2, Vector2, int, float) and CombatText.NewText(Rectangle, Color, string, bool,
	// bool): first statement records the arguments (csharp/common/PortDiag/HitFeed.cs). Everything is inert unless HitFeed.Capturing /
	// the linked scope is on, so the unlinked server is unchanged. Refuses unless each anchor is found exactly once. A second apply
	// finds the hooks and changes nothing.
	private static int RewriteHitFeed(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		int edits = 0, files = 0;
		string Find(string suffix) { var t = trees.SingleOrDefault(x => x.FilePath.Replace('\\', '/').EndsWith(suffix)); return t?.FilePath; }
		string dustPath = Find("/Terraria/Dust.cs"), gorePath = Find("/Terraria/Gore.cs"), textPath = Find("/Terraria/CombatText.cs");
		if (dustPath == null || gorePath == null || textPath == null) { Console.Error.WriteLine("hit-feed: Dust.cs, Gore.cs or CombatText.cs missing; nothing written"); return 4; }
		var output = new Dictionary<string, string>();

		// Dust.NewDust
		{
			string t = texts[dustPath];
			if (!t.Contains("PortDiag.HitFeed."))
			{
				const string sig = "public static int NewDust(Vector2 Position, int Width, int Height, int Type, float SpeedX = 0f, float SpeedY = 0f, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)\n\t{\n";
				int a = t.IndexOf(sig, StringComparison.Ordinal);
				if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("hit-feed: Dust.NewDust not found exactly once; nothing written"); return 4; }
				int body = a + sig.Length;
				const string net = "\t\tif (Main.netMode == 2)\n\t\t{\n\t\t\treturn 6000;\n\t\t}\n";
				int n = t.IndexOf(net, body, StringComparison.Ordinal);
				const string rect = "if (!rectangle.Intersects(value))";
				int r = t.IndexOf(rect, body, StringComparison.Ordinal);
				if (n < 0 || r < 0 || n > r || r - body > 4000) { Console.Error.WriteLine("hit-feed: NewDust netMode or rectangle test not found; nothing written"); return 4; }
				t = t.Substring(0, r) + "if (!global::Terraria.PortDiag.HitFeed.InDust && !rectangle.Intersects(value))" + t.Substring(r + rect.Length);
				t = t.Substring(0, n) + "\t\tif (Main.netMode == 2 && !global::Terraria.PortDiag.HitFeed.InDust)\n\t\t{\n\t\t\treturn 6000;\n\t\t}\n" + t.Substring(n + net.Length);
				t = t.Substring(0, body) + "\t\tif (global::Terraria.PortDiag.HitFeed.Capturing && !global::Terraria.PortDiag.HitFeed.InDust)\n\t\t{\n\t\t\tusing (global::Terraria.PortDiag.HitFeed.EnterDust())\n\t\t\t{\n\t\t\t\treturn NewDust(Position, Width, Height, Type, SpeedX, SpeedY, Alpha, newColor, Scale);\n\t\t\t}\n\t\t}\n" + t.Substring(body);
				output[dustPath] = t; edits += 3; files++;
			}
		}
		// Gore.NewGore
		{
			string t = texts[gorePath];
			if (!t.Contains("PortDiag.HitFeed."))
			{
				const string sig = "public static int NewGore(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)\n\t{\n";
				int a = t.IndexOf(sig, StringComparison.Ordinal);
				if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("hit-feed: Gore.NewGore not found exactly once; nothing written"); return 4; }
				int body = a + sig.Length;
				t = t.Substring(0, body) + "\t\tglobal::Terraria.PortDiag.HitFeed.NewGore(Position, Velocity, Type, Scale);\n" + t.Substring(body);
				output[gorePath] = t; edits++; files++;
			}
		}
		// CombatText.NewText
		{
			string t = texts[textPath];
			if (!t.Contains("PortDiag.HitFeed."))
			{
				const string sig = "public static int NewText(Rectangle location, Color color, string text, bool dramatic = false, bool dot = false)\n\t{\n";
				int a = t.IndexOf(sig, StringComparison.Ordinal);
				if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("hit-feed: CombatText.NewText not found exactly once; nothing written"); return 4; }
				int body = a + sig.Length;
				t = t.Substring(0, body) + "\t\tglobal::Terraria.PortDiag.HitFeed.NewText(location, color, text, dramatic, dot);\n" + t.Substring(body);
				output[textPath] = t; edits++; files++;
			}
		}
		// NPC.HitEffect: the window of the outermost call in the linked scope (the dust it makes is captured, see HitFeed.cs).
		{
			string npcPath = Find("/Terraria/NPC.cs");
			if (npcPath == null) { Console.Error.WriteLine("hit-feed: NPC.cs missing; nothing written"); return 4; }
			string t = texts[npcPath];
			if (!t.Contains("PortDiag.HitFeed."))
			{
				const string sig = "public void HitEffect(int hitDirection = 0, double dmg = 10.0)\n\t{\n";
				int a = t.IndexOf(sig, StringComparison.Ordinal);
				if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("hit-feed: NPC.HitEffect not found exactly once; nothing written"); return 4; }
				int body = a + sig.Length;
				t = t.Substring(0, body) + "\t\tif (global::Terraria.PortDiag.HitFeed.OpenHit())\n\t\t{\n\t\t\ttry\n\t\t\t{\n\t\t\t\tHitEffect(hitDirection, dmg);\n\t\t\t}\n\t\t\tfinally\n\t\t\t{\n\t\t\t\tglobal::Terraria.PortDiag.HitFeed.CloseHit();\n\t\t\t}\n\t\t\treturn;\n\t\t}\n" + t.Substring(body);
				output[npcPath] = t; edits++; files++;
			}
		}
		// Player.KillMe (round 5, the death): the same window, so the blood burst (KillMe_DustExplosion's 100 dust) reaches the client.
		{
			string plPath = Find("/Terraria/Player.cs");
			if (plPath == null) { Console.Error.WriteLine("hit-feed: Player.cs missing; nothing written"); return 4; }
			string t = texts[plPath];
			if (!t.Contains("PortDiag.HitFeed."))
			{
				const string sig = "public void KillMe(PlayerDeathReason damageSource, double dmg, int hitDirection, bool pvp = false)\n\t{\n";
				int a = t.IndexOf(sig, StringComparison.Ordinal);
				if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("hit-feed: Player.KillMe not found exactly once; nothing written"); return 4; }
				int body = a + sig.Length;
				t = t.Substring(0, body) + "\t\tif (global::Terraria.PortDiag.HitFeed.OpenHit())\n\t\t{\n\t\t\ttry\n\t\t\t{\n\t\t\t\tKillMe(damageSource, dmg, hitDirection, pvp);\n\t\t\t}\n\t\t\tfinally\n\t\t\t{\n\t\t\t\tglobal::Terraria.PortDiag.HitFeed.CloseHit();\n\t\t\t}\n\t\t\treturn;\n\t\t}\n" + t.Substring(body);
				output[plPath] = t; edits++; files++;
			}
		}
		// Player.PickTile and ItemCheck_CutTiles (round 5): the tile-hit and cut dust of a tool swing (WorldGen.KillTile's dust).
		{
			string plPath = Find("/Terraria/Player.cs");
			string t = output.ContainsKey(plPath) ? output[plPath] : texts[plPath];
			// The check had "OpenHit()" for the inserted "OpenHit())", so every apply added another wrapper; a repeated wrapper is
			// folded back to one here (each wrapper is the same text right after the signature).
			foreach (string call in new[] { "PickTile(x, y, pickPower, dealDamageAsIfBaseNumberIs);", "ItemCheck_CutTiles(sItem, itemRectangle, shouldIgnore, cutExtraTiles);" })
			{
				string wrap = "\t\tif (global::Terraria.PortDiag.HitFeed.OpenHit())\n\t\t{\n\t\t\ttry\n\t\t\t{\n\t\t\t\t" + call + "\n\t\t\t}\n\t\t\tfinally\n\t\t\t{\n\t\t\t\tglobal::Terraria.PortDiag.HitFeed.CloseHit();\n\t\t\t}\n\t\t\treturn;\n\t\t}\n";
				while (t.Contains(wrap + wrap)) { t = t.Replace(wrap + wrap, wrap); output[plPath] = t; edits++; }
			}
			if (!t.Contains("HitFeed.OpenHit())\n\t\t{\n\t\t\ttry\n\t\t\t{\n\t\t\t\tPickTile("))
			{
				foreach (var (sig, call) in new[] {
					("public void PickTile(int x, int y, int pickPower, int dealDamageAsIfBaseNumberIs = -1)\n\t{\n", "PickTile(x, y, pickPower, dealDamageAsIfBaseNumberIs);"),
					("private void ItemCheck_CutTiles(Item sItem, Rectangle itemRectangle, bool[] shouldIgnore, bool cutExtraTiles = false)\n\t{\n", "ItemCheck_CutTiles(sItem, itemRectangle, shouldIgnore, cutExtraTiles);") })
				{
					int a = t.IndexOf(sig, StringComparison.Ordinal);
					if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("hit-feed: " + call + " signature not found exactly once; nothing written"); return 4; }
					int body = a + sig.Length;
					t = t.Substring(0, body) + "\t\tif (global::Terraria.PortDiag.HitFeed.OpenHit())\n\t\t{\n\t\t\ttry\n\t\t\t{\n\t\t\t\t" + call + "\n\t\t\t}\n\t\t\tfinally\n\t\t\t{\n\t\t\t\tglobal::Terraria.PortDiag.HitFeed.CloseHit();\n\t\t\t}\n\t\t\treturn;\n\t\t}\n" + t.Substring(body);
					edits++;
				}
				output[plPath] = t; files++;
			}
		}
		// Player.UpdateCSharp (2026-12-20 fix round): the dust the linked player's managed update makes (liquid splashes on entering and
		// leaving water, lava, honey and shimmer, and the rest of Update's dust) reaches the client; a dedicated server's NewDust returns at once.
		{
			string plPath = Find("/Terraria/Player.cs");
			string t = output.ContainsKey(plPath) ? output[plPath] : texts[plPath];
			if (!t.Contains("HitFeed.OpenPlayer(i)"))
			{
				const string sig = "private void UpdateCSharp(int i)\n\t{\n";
				int a = t.IndexOf(sig, StringComparison.Ordinal);
				if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("hit-feed: Player.UpdateCSharp not found exactly once; nothing written"); return 4; }
				int body = a + sig.Length;
				t = t.Substring(0, body) + "\t\tif (global::Terraria.PortDiag.HitFeed.OpenPlayer(i))\n\t\t{\n\t\t\ttry\n\t\t\t{\n\t\t\t\tUpdateCSharp(i);\n\t\t\t}\n\t\t\tfinally\n\t\t\t{\n\t\t\t\tglobal::Terraria.PortDiag.HitFeed.CloseHit();\n\t\t\t}\n\t\t\treturn;\n\t\t}\n" + t.Substring(body);
				output[plPath] = t; edits++; files++;
			}
		}
		// Projectile.CutTiles and CutTilesAt (2026-12-20 fix round): the cut plants' dust (a shortsword or whip cutting grass at the
		// player's feet) reaches the linked client. Its own check, as the tombstone block below tests the file for any HitFeed hook.
		{
			string prPath = Find("/Terraria/Projectile.cs");
			if (prPath == null) { Console.Error.WriteLine("hit-feed: Projectile.cs missing; nothing written"); return 4; }
			string t = output.ContainsKey(prPath) ? output[prPath] : texts[prPath];
			if (!t.Contains("HitFeed.OpenHit())\n\t\t{\n\t\t\ttry\n\t\t\t{\n\t\t\t\tCutTiles();"))
			{
				foreach (var (sig, call) in new[] {
					("private void CutTiles()\n\t{\n", "CutTiles();"),
					("private void CutTilesAt(Vector2 boxPosition, int boxWidth, int boxHeight)\n\t{\n", "CutTilesAt(boxPosition, boxWidth, boxHeight);") })
				{
					int a = t.IndexOf(sig, StringComparison.Ordinal);
					if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("hit-feed: Projectile." + call + " signature not found exactly once; nothing written"); return 4; }
					int body = a + sig.Length;
					t = t.Substring(0, body) + "\t\tif (global::Terraria.PortDiag.HitFeed.OpenHit())\n\t\t{\n\t\t\ttry\n\t\t\t{\n\t\t\t\t" + call + "\n\t\t\t}\n\t\t\tfinally\n\t\t\t{\n\t\t\t\tglobal::Terraria.PortDiag.HitFeed.CloseHit();\n\t\t\t}\n\t\t\treturn;\n\t\t}\n" + t.Substring(body);
					edits++;
				}
				output[prPath] = t; files++;
			}
		}
		// Projectile.Update for the tombstone (type 43): it breaks the rubble it lands on (60 stone dust in vanilla).
		{
			string prPath = Find("/Terraria/Projectile.cs");
			if (prPath == null) { Console.Error.WriteLine("hit-feed: Projectile.cs missing; nothing written"); return 4; }
			string t = output.ContainsKey(prPath) ? output[prPath] : texts[prPath];
			if (!t.Contains("type == 43 && global::Terraria.PortDiag.HitFeed.OpenHit()"))
			{
				const string sig = "private void UpdateCSharp(int i)\n\t{\n";
				int a = t.IndexOf(sig, StringComparison.Ordinal);
				if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("hit-feed: Projectile.UpdateCSharp not found exactly once; nothing written"); return 4; }
				int body = a + sig.Length;
				t = t.Substring(0, body) + "\t\tif (type == 43 && global::Terraria.PortDiag.HitFeed.OpenHit())\n\t\t{\n\t\t\ttry\n\t\t\t{\n\t\t\t\tUpdateCSharp(i);\n\t\t\t}\n\t\t\tfinally\n\t\t\t{\n\t\t\t\tglobal::Terraria.PortDiag.HitFeed.CloseHit();\n\t\t\t}\n\t\t\treturn;\n\t\t}\n" + t.Substring(body);
				output[prPath] = t; edits++; files++;
			}
		}
		// NPC.FindFrame (2026-12-23): muted inside the tick's window, the client's FindFrame port makes its dust and gore.
		{
			string npcPath = Find("/Terraria/NPC.cs");
			string t = output.ContainsKey(npcPath) ? output[npcPath] : texts[npcPath];
			if (!t.Contains("HitFeed.OpenFrame()"))
			{
				const string sig = "public void FindFrame()\n\t{\n";
				int a = t.IndexOf(sig, StringComparison.Ordinal);
				if (a < 0 || t.IndexOf(sig, a + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("hit-feed: NPC.FindFrame not found exactly once; nothing written"); return 4; }
				int body = a + sig.Length;
				t = t.Substring(0, body) + "\t\tif (global::Terraria.PortDiag.HitFeed.OpenFrame())\n\t\t{\n\t\t\ttry\n\t\t\t{\n\t\t\t\tFindFrame();\n\t\t\t}\n\t\t\tfinally\n\t\t\t{\n\t\t\t\tglobal::Terraria.PortDiag.HitFeed.CloseFrame();\n\t\t\t}\n\t\t\treturn;\n\t\t}\n" + t.Substring(body);
				output[npcPath] = t; edits++; files++;
			}
		}
		if (apply) foreach (var kv in output) File.WriteAllText(kv.Key, kv.Value);
		Console.WriteLine("hit-feed " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + files + " file(s)" + (edits == 0 ? " (already present)" : ""));
		return 0;
	}

	// plan 72 (10b-1 follow-up, user "Allow it"): `--mode tile-census [--apply]` (server tree). Each write-through Tile property
	// setter (the nine fields of tile-grid-owner) first calls CensusCounter.TileWrite(field) when TRS_CENSUS=1 (inert otherwise:
	// one static bool test). Counted by field and by the sim phase (CensusCounter.Origin). Writes that bypass the setters (the
	// bind and import helpers, the native side) are not counted. Refuses unless tile-grid-owner has run and each setter is found
	// exactly once with its reviewed text. A second apply finds the hook and changes nothing.
	private static int RewriteTileCensus(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Tile.cs"));
		if (tree == null) { Console.Error.WriteLine("tile-census: Terraria/Tile.cs missing; nothing written"); return 4; }
		string text = texts[tree.FilePath];
		if (!text.Contains("__TileGridChanged()")) { Console.Error.WriteLine("tile-census: tile-grid-owner has not run (no __TileGridChanged); nothing written"); return 4; }
		if (text.Contains("CensusCounter.TileWrite(")) { Console.WriteLine("tile-census " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s) (already present)"); return 0; }
		string[] names = { "type", "wall", "liquid", "sTileHeader", "bTileHeader", "bTileHeader2", "bTileHeader3", "frameX", "frameY" };
		int hooks = 0;
		for (int i = 0; i < names.Length; i++)
		{
			string old = "set { _" + names[i] + " = value; __TileGridChanged(); }";
			string neu = "set { if (global::Terraria.PortDiag.CensusCounter.On) global::Terraria.PortDiag.CensusCounter.TileWrite(" + i + "); _" + names[i] + " = value; __TileGridChanged(); }";
			int first = text.IndexOf(old, StringComparison.Ordinal);
			if (first < 0 || text.IndexOf(old, first + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("tile-census: setter for " + names[i] + " not found exactly once; nothing written"); return 4; }
			text = text.Replace(old, neu);
			hooks++;
		}
		if (apply) File.WriteAllText(tree.FilePath, text);
		Console.WriteLine("tile-census " + (apply ? "applied" : "would apply") + ": " + hooks + " setter hook(s) in 1 file(s)");
		return 0;
	}

	// plan 72, 10b-7: `--mode plates-native [--apply]` (server and host trees). The first statement of PressurePlateHelper's Update,
	// Reset, ResetPlayer, UpdatePlayerPosition and DestroyPlate, and of WorldFile's SaveWeightedPressurePlates and
	// LoadWeightedPressurePlates, becomes a call into `PlateBridge` under `PlateBridge.Live`; otherwise the managed bodies run
	// unchanged. Refuses unless every signature is found exactly once in its file. A second apply changes nothing.
	private static int RewritePlatesNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		const string B = "global::Terraria.PortDiag.PlateBridge";
		var files = new (string suffix, (string sig, string stmt)[] hooks)[] {
			("/Terraria/GameContent/PressurePlateHelper.cs", new[] {
				("public static void Update()\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\t" + B + ".Update();\n\t\t\treturn;\n\t\t}\n"),
				("public static void Reset()\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\t" + B + ".Reset();\n\t\t\treturn;\n\t\t}\n"),
				("public static void ResetPlayer(int player)\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\t" + B + ".ResetPlayer(player);\n\t\t\treturn;\n\t\t}\n"),
				("public static void UpdatePlayerPosition(Player player)\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\t" + B + ".UpdatePlayerPosition(player);\n\t\t\treturn;\n\t\t}\n"),
				("public static void DestroyPlate(Point location)\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\t" + B + ".DestroyPlate(location);\n\t\t\treturn;\n\t\t}\n"),
			}),
			("/Terraria/IO/WorldFile.cs", new[] {
				("public static int SaveWeightedPressurePlates(BinaryWriter writer)\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\treturn " + B + ".Save(writer);\n\t\t}\n"),
				("public static void LoadWeightedPressurePlates(BinaryReader reader)\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\t" + B + ".Load(reader);\n\t\t\treturn;\n\t\t}\n"),
			}),
		};
		var outTexts = new List<(string path, string text)>();
		int edits = 0;
		foreach (var (suffix, hooks) in files)
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
			if (tree == null) { Console.Error.WriteLine("plates-native: " + suffix + " missing; nothing written"); return 4; }
			string text = texts[tree.FilePath];
			if (text.Contains("PortDiag.PlateBridge.Live")) continue;
			foreach (var (sig, stmt) in hooks)
			{
				int at = text.IndexOf(sig, StringComparison.Ordinal);
				if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("plates-native: " + sig.Split('\n')[0] + " not found exactly once; nothing written"); return 4; }
				int body = at + sig.Length;
				text = text.Substring(0, body) + "\t\t" + stmt + text.Substring(body);
				edits++;
			}
			outTexts.Add((tree.FilePath, text));
		}
		if (apply) foreach (var (path, text) in outTexts) File.WriteAllText(path, text);
		Console.WriteLine("plates-native " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + outTexts.Count + " file(s)" + (edits == 0 ? " (already present)" : ""));
		return 0;
	}

	// plan 72, 10b-6: `--mode leashed-native [--apply]` (server and host trees). The first statement of LeashedEntity's
	// UpdateEntities and Clear, of the section list's Activate and Sync, and of TELeashedEntityAnchor's DespawnLeashedEntity and
	// RespawnLeashedEntity becomes a call into `LeashedBridge` under `LeashedBridge.Live` (RUST_LIVE=1 on a dedicated server with every
	// class ported); otherwise the managed bodies run unchanged. TELeashedEntityAnchorWithItem gets a public accessor for its item
	// type. Refuses unless every signature is found exactly once in its file. A second apply changes nothing.
	private static int RewriteLeashedNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		const string B = "global::Terraria.PortDiag.LeashedBridge";
		var files = new (string suffix, string marker, (string sig, string stmt)[] hooks)[] {
			("/Terraria/GameContent/LeashedEntity.cs", "PortDiag.LeashedBridge.Live", new[] {
				("public static void Clear(bool keepActiveSections = false)\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\t" + B + ".Clear(keepActiveSections);\n\t\t\treturn;\n\t\t}\n"),
				("public static void UpdateEntities()\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\t" + B + ".UpdateEntities();\n\t\t\treturn;\n\t\t}\n"),
				("public void Activate()\n\t\t{\n", "if (" + B + ".Live)\n\t\t\t{\n\t\t\t\t" + B + ".SectionActivated(coordinates);\n\t\t\t\treturn;\n\t\t\t}\n"),
				("public void Sync(int toClient)\n\t\t{\n", "if (" + B + ".Live)\n\t\t\t{\n\t\t\t\t" + B + ".SectionSync(coordinates, toClient);\n\t\t\t\treturn;\n\t\t\t}\n"),
			}),
			("/Terraria/GameContent/Tile_Entities/TELeashedEntityAnchor.cs", "PortDiag.LeashedBridge.Live", new[] {
				("protected void DespawnLeashedEntity()\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\t" + B + ".Despawn(this);\n\t\t\treturn;\n\t\t}\n"),
				("protected void RespawnLeashedEntity()\n\t{\n", "if (" + B + ".Live)\n\t\t{\n\t\t\t" + B + ".Respawn(this);\n\t\t\treturn;\n\t\t}\n"),
			}),
			("/Terraria/GameContent/Tile_Entities/TELeashedEntityAnchorWithItem.cs", "__BridgeItemType", new[] {
				("protected int itemType;\n", ""),
			}),
		};
		var outTexts = new List<(string path, string text)>();
		int edits = 0;
		foreach (var (suffix, marker, hooks) in files)
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
			if (tree == null) { Console.Error.WriteLine("leashed-native: " + suffix + " missing; nothing written"); return 4; }
			string text = texts[tree.FilePath];
			if (text.Contains(marker)) continue;
			foreach (var (sig, stmt) in hooks)
			{
				int at = text.IndexOf(sig, StringComparison.Ordinal);
				if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("leashed-native: " + sig.Split('\n')[0] + " not found exactly once; nothing written"); return 4; }
				int body = at + sig.Length;
				if (marker == "__BridgeItemType")
					text = text.Substring(0, body) + "\n\tpublic int __BridgeItemType => itemType;\n" + text.Substring(body);
				else
					text = text.Substring(0, body) + "\t\t" + stmt + text.Substring(body);
				edits++;
			}
			outTexts.Add((tree.FilePath, text));
		}
		if (apply) foreach (var (path, text) in outTexts) File.WriteAllText(path, text);
		Console.WriteLine("leashed-native " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + outTexts.Count + " file(s)" + (edits == 0 ? " (already present)" : ""));
		return 0;
	}

	// plan 72, 10b-7: `--mode revenge-native [--apply]` (server and host trees). The first statement of each public method of
	// `CoinLossRevengeSystem` that touches the markers becomes `if (RevengeBridge.Live) { RevengeBridge.X(...); return; }`: with
	// RUST_LIVE=1 the native store (`sim/revenge.rs`) owns the markers; otherwise the managed bodies run unchanged. `DrawMapIcons`
	// (the C# client's map) is left alone. Refuses unless every signature is found exactly once. A second apply changes nothing.
	private static int RewriteRevengeNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/GameContent/CoinLossRevengeSystem.cs"));
		if (tree == null) { Console.Error.WriteLine("revenge-native: CoinLossRevengeSystem.cs missing; nothing written"); return 4; }
		string text = texts[tree.FilePath];
		if (text.Contains("PortDiag.RevengeBridge.Live")) { Console.WriteLine("revenge-native " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s) (already present)"); return 0; }
		const string B = "global::Terraria.PortDiag.RevengeBridge";
		var hooks = new (string sig, string call)[] {
			("public void AddMarkerFromReader(BinaryReader reader)\n\t{\n", B + ".AddFromReader(reader);"),
			("public void DestroyMarker(int markerUniqueID)\n\t{\n", B + ".Destroy(markerUniqueID);"),
			("public void CacheEnemy(NPC npc)\n\t{\n", B + ".CacheEnemy(npc);"),
			("public void Reset()\n\t{\n", B + ".Reset();"),
			("public void Update()\n\t{\n", B + ".Update();"),
			("public void CheckRespawns()\n\t{\n", B + ".CheckRespawns();"),
			("public void SendAllMarkersToPlayer(int plr)\n\t{\n", B + ".SendAllToPlayer(plr);"),
		};
		foreach (var (sig, call) in hooks)
		{
			int at = text.IndexOf(sig, StringComparison.Ordinal);
			if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("revenge-native: " + sig.Split('\n')[0] + " not found exactly once; nothing written"); return 4; }
		}
		foreach (var (sig, call) in hooks)
		{
			int body = text.IndexOf(sig, StringComparison.Ordinal) + sig.Length;
			text = text.Substring(0, body) + "\t\tif (" + B + ".Live)\n\t\t{\n\t\t\t" + call + "\n\t\t\treturn;\n\t\t}\n" + text.Substring(body);
		}
		if (apply) File.WriteAllText(tree.FilePath, text);
		Console.WriteLine("revenge-native " + (apply ? "applied" : "would apply") + ": " + hooks.Length + " edit(s) in 1 file(s)");
		return 0;
	}

	// plan 72, 10b-9a: `--mode tile-dust-native [--apply]` (server and host trees). The first statement of `WorldGen.KillTile_MakeTileDust`
	// becomes `if (TileDustBridge.Live && TileDustBridge.TryNative(i, j, tileCache, out int r)) return r;`: with RUST_LIVE=1 the native choice
	// (`terraria_rs` `tile_dust`, every Main.rand draw in vanilla's order) runs and `TileDustSpawn.Run` makes the Dust.NewDust call as vanilla
	// does; otherwise the managed body runs unchanged. Refuses unless the signature is found exactly once. A second apply changes nothing.
	private static int RewriteTileDustNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/WorldGen.cs"));
		if (tree == null) { Console.Error.WriteLine("tile-dust-native: Terraria/WorldGen.cs missing; nothing written"); return 4; }
		string text = texts[tree.FilePath];
		if (text.Contains("TileDustBridge.Live")) { Console.WriteLine("tile-dust-native " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s) (already present)"); return 0; }
		const string sig = "public static int KillTile_MakeTileDust(int i, int j, Tile tileCache)\n\t{\n";
		int at = text.IndexOf(sig, StringComparison.Ordinal);
		if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("tile-dust-native: KillTile_MakeTileDust not found exactly once; nothing written"); return 4; }
		int body = at + sig.Length;
		text = text.Substring(0, body) + "\t\tif (global::Terraria.PortDiag.TileDustBridge.Live && global::Terraria.PortDiag.TileDustBridge.TryNative(i, j, tileCache, out int __tileDustResult)) return __tileDustResult;\n" + text.Substring(body);
		if (apply) File.WriteAllText(tree.FilePath, text);
		Console.WriteLine("tile-dust-native " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	// plan 72, 10b-9b: `--mode tile-drops-native [--apply]` (server and host trees). The first statement of `WorldGen.KillTile_GetItemDrops`
	// becomes `if (TileDropsBridge.Live && TileDropsBridge.TryNative(x, y, tileCache, includeLargeObjectDrops, out dropItem, ...)) return;`: with
	// RUST_LIVE=1 the native body (`terraria_rs` `tile_drops`, every Main.rand draw and side effect in vanilla's order) runs; otherwise the managed
	// body runs unchanged. Refuses unless the signature is found exactly once. A second apply changes nothing.
	private static int RewriteTileDropsNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/WorldGen.cs"));
		if (tree == null) { Console.Error.WriteLine("tile-drops-native: Terraria/WorldGen.cs missing; nothing written"); return 4; }
		string text = texts[tree.FilePath];
		if (text.Contains("TileDropsBridge.Live")) { Console.WriteLine("tile-drops-native " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s) (already present)"); return 0; }
		const string sig = "public static void KillTile_GetItemDrops(int x, int y, Tile tileCache, out int dropItem, out int dropItemStack, out int secondaryItem, out int secondaryItemStack, out bool noPrefix, bool includeLargeObjectDrops = false)\n\t{\n";
		int at = text.IndexOf(sig, StringComparison.Ordinal);
		if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("tile-drops-native: KillTile_GetItemDrops not found exactly once; nothing written"); return 4; }
		int body = at + sig.Length;
		text = text.Substring(0, body) + "\t\tif (global::Terraria.PortDiag.TileDropsBridge.Live && global::Terraria.PortDiag.TileDropsBridge.TryNative(x, y, tileCache, includeLargeObjectDrops, out dropItem, out dropItemStack, out secondaryItem, out secondaryItemStack, out noPrefix)) return;\n" + text.Substring(body);
		if (apply) File.WriteAllText(tree.FilePath, text);
		Console.WriteLine("tile-drops-native " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	// plan 72, 10b-9c: `--mode tile-place-native [--apply]` (server and host trees). The first statement of `WorldGen.PlaceTile` becomes
	// `if (TilePlaceBridge.Live && TilePlaceBridge.TryPlaceTile(...out bool r)) return r;` and the first statement of `WorldGen.KillTile_PlaySounds`
	// becomes `if (TilePlaceBridge.Live && TilePlaceBridge.TryPlaySounds(i, j, fail, tileCache)) return;`: with RUST_LIVE=1 the native bodies
	// (`terraria_rs` `tile_place`) run; otherwise the managed bodies run unchanged. Refuses unless both signatures are found exactly once.
	// A second apply changes nothing.
	private static int RewriteTilePlaceNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/WorldGen.cs"));
		if (tree == null) { Console.Error.WriteLine("tile-place-native: Terraria/WorldGen.cs missing; nothing written"); return 4; }
		string text = texts[tree.FilePath];
		if (text.Contains("TilePlaceBridge.Live")) { Console.WriteLine("tile-place-native " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s) (already present)"); return 0; }
		const string B = "global::Terraria.PortDiag.TilePlaceBridge";
		var hooks = new (string sig, string stmt)[] {
			("public static bool PlaceTile(int i, int j, int Type, bool mute = false, bool forced = false, int plr = -1, int style = 0)\n\t{\n", "if (" + B + ".Live && " + B + ".TryPlaceTile(i, j, Type, mute, forced, plr, style, out bool __placeResult)) return __placeResult;\n"),
			("public static void KillTile_PlaySounds(int i, int j, bool fail, Tile tileCache)\n\t{\n", "if (" + B + ".Live && " + B + ".TryPlaySounds(i, j, fail, tileCache)) return;\n"),
		};
		foreach (var (sig, stmt) in hooks)
		{
			int at = text.IndexOf(sig, StringComparison.Ordinal);
			if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("tile-place-native: " + sig.Split('\n')[0] + " not found exactly once; nothing written"); return 4; }
			int body = at + sig.Length;
			text = text.Substring(0, body) + "\t\t" + stmt + text.Substring(body);
		}
		if (apply) File.WriteAllText(tree.FilePath, text);
		Console.WriteLine("tile-place-native " + (apply ? "applied" : "would apply") + ": 2 edit(s) in 1 file(s)");
		return 0;
	}

	// plan 72, 10b-9d: `--mode tile-object-native [--apply]` (server and host trees). The first statement of `TileObject.CanPlace` and `TileObject.Place`
	// (Terraria/TileObject.cs) and of `WorldGen.IsTileReplaceable` (Terraria/WorldGen.cs) becomes a call into `TileObjectBridge` under `Live`: with RUST_LIVE=1
	// the native bodies (`terraria_rs` `tile_object`) run; otherwise the managed bodies run unchanged. Refuses unless every signature is found exactly once.
	// A second apply changes nothing.
	private static int RewriteTileObjectNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		const string B = "global::Terraria.PortDiag.TileObjectBridge";
		var files = new (string suffix, (string sig, string stmt)[] hooks)[] {
			("/Terraria/TileObject.cs", new[] {
				("public static bool Place(TileObject toBePlaced)\n\t{\n", "if (" + B + ".Live && " + B + ".TryPlace(toBePlaced, out bool __placeResult)) return __placeResult;\n"),
				("public static bool CanPlace(int x, int y, int type, int style, int dir, out TileObject objectData, bool onlyCheck = false, int? forcedRandom = null)\n\t{\n", "if (" + B + ".Live && " + B + ".TryCanPlace(x, y, type, style, dir, out objectData, onlyCheck, forcedRandom, out bool __canPlaceResult)) return __canPlaceResult;\n"),
			}),
			("/Terraria/WorldGen.cs", new[] {
				("public static bool IsTileReplaceable(int x, int y)\n\t{\n", "if (" + B + ".Live && " + B + ".TryIsTileReplaceable(x, y, out bool __replaceResult)) return __replaceResult;\n"),
			}),
		};
		var outTexts = new List<(string path, string text)>();
		int edits = 0;
		foreach (var (suffix, hooks) in files)
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
			if (tree == null) { Console.Error.WriteLine("tile-object-native: " + suffix + " missing; nothing written"); return 4; }
			string text = texts[tree.FilePath];
			if (text.Contains("TileObjectBridge.Live")) continue;
			foreach (var (sig, stmt) in hooks)
			{
				int at = text.IndexOf(sig, StringComparison.Ordinal);
				if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("tile-object-native: " + sig.Split('\n')[0] + " not found exactly once; nothing written"); return 4; }
				int body = at + sig.Length;
				text = text.Substring(0, body) + "\t\t" + stmt + text.Substring(body);
				edits++;
			}
			outTexts.Add((tree.FilePath, text));
		}
		if (apply) foreach (var (path, text) in outTexts) File.WriteAllText(path, text);
		Console.WriteLine("tile-object-native " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + outTexts.Count + " file(s)" + (edits == 0 ? " (already present)" : ""));
		return 0;
	}

	// plan 72, 10b-9g1: `--mode npc-new-native` and `--mode liquid-place-native` [--apply] (server and host trees). The first statement of
	// `NPC.NewNPC` and `NPC.ReleaseNPC` (Terraria/NPC.cs), and of `WorldGen.PlaceLiquid` (Terraria/WorldGen.cs) and `Liquid.AddWaterCSharp` (the
	// body behind the liquid module's admission gate, Terraria/Liquid.cs), becomes a call into `NpcNewBridge` / `LiquidPlaceBridge` under `Live`:
	// with RUST_LIVE=1 the native bodies (`terraria_rs` `npc_new`, `liquid_place`) run; otherwise the managed bodies run unchanged. Refuses unless
	// every signature is found exactly once; a file already hooked is left alone (a second apply changes nothing).
	private static readonly (string suffix, string sig, string stmt)[] NpcNewHooks = {
		("/Terraria/NPC.cs", "public static int NewNPC(IEntitySource source, int X, int Y, int Type, int Start = 0, float ai0 = 0f, float ai1 = 0f, float ai2 = 0f, float ai3 = 0f, int Target = 255)\n\t{\n",
			"if (global::Terraria.PortDiag.NpcNewBridge.Live && global::Terraria.PortDiag.NpcNewBridge.TryNewNPC(source, X, Y, Type, Start, ai0, ai1, ai2, ai3, Target, out int __newNpcResult)) return __newNpcResult;\n"),
		("/Terraria/NPC.cs", "public static int ReleaseNPC(int x, int y, int Type, int Style, int who)\n\t{\n",
			"if (global::Terraria.PortDiag.NpcNewBridge.Live && global::Terraria.PortDiag.NpcNewBridge.TryReleaseNPC(x, y, Type, Style, who, out int __releaseResult)) return __releaseResult;\n"),
	};
	private static readonly (string suffix, string sig, string stmt)[] LiquidPlaceHooks = {
		("/Terraria/WorldGen.cs", "public static bool PlaceLiquid(int x, int y, byte liquidType, byte amount)\n\t{\n",
			"if (global::Terraria.PortDiag.LiquidPlaceBridge.Live && global::Terraria.PortDiag.LiquidPlaceBridge.TryPlaceLiquid(x, y, liquidType, amount, out bool __placeLiquidResult)) return __placeLiquidResult;\n"),
		("/Terraria/Liquid.cs", "private static void AddWaterCSharp(int x, int y)\n\t{\n",
			"if (global::Terraria.PortDiag.LiquidPlaceBridge.Live && global::Terraria.PortDiag.LiquidPlaceBridge.TryAddWater(x, y)) return;\n"),
	};

	// plan 72, 10b-9g2: `--mode golf-native [--apply]` (server and host trees): `Player.TryPlacingAGolfBallNearANearbyTee` and
	// `GolfHelper.IsPlayerHoldingClub` call `GolfTeeBridge`, the nested `GolfHelper.ContactListener.PutBallInCup_TextAndEffects` and
	// `EmitGolfballExplosion` call `ProjBurstBridge`, each under its bridge's `Live`. The marker is GolfTeeBridge.Live (per file: Player.cs and
	// GolfHelper.cs are hooked in one pass).
	private static readonly (string suffix, string sig, string stmt)[] GolfHooks = {
		("/Terraria/Player.cs", "public bool TryPlacingAGolfBallNearANearbyTee(Vector2 placePosition)\n\t{\n",
			"if (global::Terraria.PortDiag.GolfTeeBridge.Live && global::Terraria.PortDiag.GolfTeeBridge.TryPlaceBall(this, placePosition, out bool __teeResult)) return __teeResult;\n"),
		("/Terraria/GameContent/Golf/GolfHelper.cs", "public static bool IsPlayerHoldingClub(Player player)\n\t{\n",
			"if (global::Terraria.PortDiag.GolfTeeBridge.Live) return global::Terraria.PortDiag.GolfTeeBridge.IsHoldingClub(player);\n"),
		("/Terraria/GameContent/Golf/GolfHelper.cs", "public static void PutBallInCup_TextAndEffects(Point hitLocation, int plr, int numberOfHits, int projid)\n\t\t{\n",
			"\tif (global::Terraria.PortDiag.GolfTeeBridge.Live && global::Terraria.PortDiag.ProjBurstBridge.Live && global::Terraria.PortDiag.ProjBurstBridge.CupTextAndEffects(hitLocation, plr, numberOfHits, projid)) return;\n"),
		("/Terraria/GameContent/Golf/GolfHelper.cs", "public static void EmitGolfballExplosion(Vector2 Center)\n\t\t{\n",
			"\tif (global::Terraria.PortDiag.GolfTeeBridge.Live && global::Terraria.PortDiag.ProjBurstBridge.Live && global::Terraria.PortDiag.ProjBurstBridge.GolfExplosion(Center)) return;\n"),
	};

	// plan 72, 10b-9h1: `--mode tile-kill-native [--apply]` (server and host trees): the first statement of `WorldGen.KillTile` calls `TileKillBridge`
	// under `Live` (the native body, `terraria_rs` `tile_kill`); while a world is generated or loaded the managed body runs.
	private static readonly (string suffix, string sig, string stmt)[] TileKillHooks = {
		("/Terraria/WorldGen.cs", "public static void KillTile(int i, int j, bool fail = false, bool effectOnly = false, bool noItem = false)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryKillTile(i, j, fail, effectOnly, noItem)) return;\n"),
		// 10b-9h2c: CanKillTile, the wire tools and Wiring.Actuate.
		("/Terraria/WorldGen.cs", "public static bool CanKillTile(int i, int j, SpecialKillTileContext context)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryCanKillTileCtx(i, j, context, out bool __canKill)) return __canKill;\n"),
		("/Terraria/WorldGen.cs", "public static bool CanKillTile(int i, int j, out bool blockDamaged)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryCanKillTile(i, j, out bool __canKill, out blockDamaged)) return __canKill;\n"),
		("/Terraria/WorldGen.cs", "public static bool PlaceWire(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryWireTool(0, true, i, j, out bool __wireResult)) return __wireResult;\n"),
		("/Terraria/WorldGen.cs", "public static bool PlaceWire2(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryWireTool(1, true, i, j, out bool __wireResult)) return __wireResult;\n"),
		("/Terraria/WorldGen.cs", "public static bool PlaceWire3(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryWireTool(2, true, i, j, out bool __wireResult)) return __wireResult;\n"),
		("/Terraria/WorldGen.cs", "public static bool PlaceWire4(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryWireTool(3, true, i, j, out bool __wireResult)) return __wireResult;\n"),
		("/Terraria/WorldGen.cs", "public static bool PlaceActuator(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryWireTool(4, true, i, j, out bool __wireResult)) return __wireResult;\n"),
		("/Terraria/WorldGen.cs", "public static bool KillWire(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryWireTool(0, false, i, j, out bool __wireResult)) return __wireResult;\n"),
		("/Terraria/WorldGen.cs", "public static bool KillWire2(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryWireTool(1, false, i, j, out bool __wireResult)) return __wireResult;\n"),
		("/Terraria/WorldGen.cs", "public static bool KillWire3(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryWireTool(2, false, i, j, out bool __wireResult)) return __wireResult;\n"),
		("/Terraria/WorldGen.cs", "public static bool KillWire4(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryWireTool(3, false, i, j, out bool __wireResult)) return __wireResult;\n"),
		("/Terraria/WorldGen.cs", "public static bool KillActuator(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryWireTool(4, false, i, j, out bool __wireResult)) return __wireResult;\n"),
		("/Terraria/Wiring.cs", "public static bool Actuate(int i, int j)\n\t{\n",
			"if (global::Terraria.PortDiag.TileKillBridge.Live && global::Terraria.PortDiag.TileKillBridge.TryActuate(i, j, out bool __actuated)) return __actuated;\n"),
	};
	// plan 72, 10b-9h2c: `--mode hit-tile-native [--apply]` (server and host trees): the first statement of eight `HitTile` methods calls
	// `HitTileBridge` under `Live` (`terraria_rs` `hit_tile`, working on the pinned managed buffer).
	private static readonly (string suffix, string sig, string stmt)[] HitTileHooks = {
		("/Terraria/HitTile.cs", "public int TryFinding(int x, int y, int hitType)\n\t{\n",
			"if (global::Terraria.PortDiag.HitTileBridge.Live && global::Terraria.PortDiag.HitTileBridge.TryFinding(this, x, y, hitType, out int __hitResult)) return __hitResult;\n"),
		("/Terraria/HitTile.cs", "public void TryClearingAndPruning(int x, int y, int hitType)\n\t{\n",
			"if (global::Terraria.PortDiag.HitTileBridge.Live && global::Terraria.PortDiag.HitTileBridge.TryClearingAndPruning(this, x, y, hitType)) return;\n"),
		("/Terraria/HitTile.cs", "public int HitObject(int x, int y, int hitType)\n\t{\n",
			"if (global::Terraria.PortDiag.HitTileBridge.Live && global::Terraria.PortDiag.HitTileBridge.HitObject(this, x, y, hitType, out int __hitResult)) return __hitResult;\n"),
		("/Terraria/HitTile.cs", "public void UpdatePosition(int tileId, int x, int y)\n\t{\n",
			"if (global::Terraria.PortDiag.HitTileBridge.Live && global::Terraria.PortDiag.HitTileBridge.UpdatePosition(this, tileId, x, y)) return;\n"),
		("/Terraria/HitTile.cs", "public int AddDamage(int tileId, int damageAmount, bool updateAmount = true)\n\t{\n",
			"if (global::Terraria.PortDiag.HitTileBridge.Live && global::Terraria.PortDiag.HitTileBridge.AddDamage(this, tileId, damageAmount, updateAmount, out int __hitResult)) return __hitResult;\n"),
		("/Terraria/HitTile.cs", "public void Clear(int tileId)\n\t{\n",
			"if (global::Terraria.PortDiag.HitTileBridge.Live && global::Terraria.PortDiag.HitTileBridge.Clear(this, tileId)) return;\n"),
		("/Terraria/HitTile.cs", "public void Prune()\n\t{\n",
			"if (global::Terraria.PortDiag.HitTileBridge.Live && global::Terraria.PortDiag.HitTileBridge.Prune(this)) return;\n"),
		("/Terraria/HitTile.cs", "public void ClearThisTile(int x, int y)\n\t{\n",
			"if (global::Terraria.PortDiag.HitTileBridge.Live && global::Terraria.PortDiag.HitTileBridge.ClearThisTile(this, x, y)) return;\n"),
	};

	// plan 72, 10b-9h2: `--mode wall-kill-native [--apply]` (server and host trees): the first statement of the private `WorldGen.KillWall_MakeWallDust`
	// and `KillWall_PlaySounds` calls `WallKillBridge` under `Live` (`terraria_rs` `wall_kill`). 9h2b adds the wall drops and `KillWall` itself.
	private static readonly (string suffix, string sig, string stmt)[] WallKillHooks = {
		("/Terraria/WorldGen.cs", "private static void KillWall_MakeWallDust(int i, int j, Tile tileCache)\n\t{\n",
			"if (global::Terraria.PortDiag.WallKillBridge.Live && global::Terraria.PortDiag.WallKillBridge.TryMakeWallDust(i, j, tileCache)) return;\n"),
		("/Terraria/WorldGen.cs", "private static void KillWall_PlaySounds(int i, int j, Tile tileCache)\n\t{\n",
			"if (global::Terraria.PortDiag.WallKillBridge.Live && global::Terraria.PortDiag.WallKillBridge.TryPlaySounds(i, j, tileCache)) return;\n"),
		("/Terraria/WorldGen.cs", "public static void KillWall(int i, int j, bool fail = false)\n\t{\n",
			"if (global::Terraria.PortDiag.WallKillBridge.Live && global::Terraria.PortDiag.WallKillBridge.TryKillWall(i, j, fail)) return;\n"),
		("/Terraria/WorldGen.cs", "private static bool KillWall_CheckFailure(bool fail, Tile tileCache)\n\t{\n",
			"if (global::Terraria.PortDiag.WallKillBridge.Live && global::Terraria.PortDiag.WallKillBridge.TryCheckFailure(fail, tileCache, out bool __wallFail)) return __wallFail;\n"),
		("/Terraria/WorldGen.cs", "private static void KillWall_DropItems(int i, int j, Tile tileCache)\n\t{\n",
			"if (global::Terraria.PortDiag.WallKillBridge.Live && global::Terraria.PortDiag.WallKillBridge.TryDropItems(i, j, tileCache)) return;\n"),
		("/Terraria/WorldGen.cs", "private static int KillWall_GetItemDrops(Tile tileCache)\n\t{\n",
			"if (global::Terraria.PortDiag.WallKillBridge.Live && global::Terraria.PortDiag.WallKillBridge.TryGetItemDrops(tileCache, out int __wallDrop)) return __wallDrop;\n"),
	};

	// plan 72, 10b-9h2d: `--mode player-visuals-native [--apply]` (server and host trees): five Player methods call `PlayerVisualsBridge` under `Live`
	// (`terraria_rs` `player_visuals`).
	private static readonly (string suffix, string sig, string stmt)[] PlayerVisualsHooks = {
		("/Terraria/Player.cs", "private void UpdateVisibleAccessories()\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerVisualsBridge.Live && global::Terraria.PortDiag.PlayerVisualsBridge.UpdateVisibleAccessories(this)) return;\n"),
		("/Terraria/Player.cs", "public void SetArmorEffectVisuals(Player drawPlayer)\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerVisualsBridge.Live && global::Terraria.PortDiag.PlayerVisualsBridge.SetArmorEffectVisuals(this, drawPlayer)) return;\n"),
		("/Terraria/Player.cs", "public void ApplyArmorSoundAndDustChanges()\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerVisualsBridge.Live && global::Terraria.PortDiag.PlayerVisualsBridge.ApplyArmorSoundAndDustChanges(this)) return;\n"),
		("/Terraria/Player.cs", "public bool ShouldDrawFootball()\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerVisualsBridge.Live && global::Terraria.PortDiag.PlayerVisualsBridge.ShouldDrawFootball(this, out bool __football)) return __football;\n"),
		("/Terraria/Player.cs", "public static int SetMatch(SetMatchRequest request, ref bool somethingSpecial)\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerVisualsBridge.Live && global::Terraria.PortDiag.PlayerVisualsBridge.SetMatch(request, ref somethingSpecial, out int __setMatch)) return __setMatch;\n"),
	};

	// Plan 72 10b-9h2e: the small player, mount and chest methods run natively (PlayerMiscBridge); ChangeDir and RemoveAllGrapplingHooks
	// already enter the player module through PlayerBridge.Wants, so their managed fallback bodies (the ...CSharp methods) are hooked.
	private static readonly (string suffix, string sig, string stmt)[] PlayerMiscHooks = {
		("/Terraria/Player.cs", "private void ChangeDirCSharp(int dir)\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerMiscBridge.Live && global::Terraria.PortDiag.PlayerMiscBridge.ChangeDir(this, dir)) return;\n"),
		("/Terraria/Player.cs", "private void RemoveAllGrapplingHooksCSharp()\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerMiscBridge.Live && global::Terraria.PortDiag.PlayerMiscBridge.RemoveAllGrapplingHooks(this)) return;\n"),
		("/Terraria/Player.cs", "public void PlayerNoSpaceTeleport()\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerMiscBridge.Live && global::Terraria.PortDiag.PlayerMiscBridge.PlayerNoSpaceTeleport(this)) return;\n"),
		("/Terraria/Player.cs", "private void QuickMinecart()\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerMiscBridge.Live && global::Terraria.PortDiag.PlayerMiscBridge.QuickMinecart(this)) return;\n"),
		("/Terraria/Player.cs", "private bool QuickMinecartSnap()\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerMiscBridge.Live && global::Terraria.PortDiag.PlayerMiscBridge.QuickMinecartSnap(this, out bool __snap)) return __snap;\n"),
		("/Terraria/WorldGen.cs", "public static bool IsRope(int x, int y, out int topRopeY, out int bottomRopeY, int rangeToCheck = 5)\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerMiscBridge.Live && global::Terraria.PortDiag.PlayerMiscBridge.IsRope(x, y, rangeToCheck, out bool __rope, out topRopeY, out bottomRopeY)) return __rope;\n"),
		("/Terraria/Mount.cs", "public bool CanMount(int m, Player mountingPlayer)\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerMiscBridge.Live && global::Terraria.PortDiag.PlayerMiscBridge.CanMount(this, m, mountingPlayer, out bool __canMount)) return __canMount;\n"),
		("/Terraria/Mount.cs", "public DismountCheckResult TryDismountWithResult(Player mountedPlayer)\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerMiscBridge.Live && global::Terraria.PortDiag.PlayerMiscBridge.TryDismountWithResult(this, mountedPlayer, out DismountCheckResult __dismount)) return __dismount;\n"),
		("/Terraria/NPC.cs", "public static bool BigMimicSummonCheck(int x, int y, Player user)\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerMiscBridge.Live && global::Terraria.PortDiag.PlayerMiscBridge.BigMimicSummonCheck(x, y, user, out bool __mimic)) return __mimic;\n"),
		("/Terraria/Projectile.cs", "public static bool GasTrapCheck(int x, int y, Player user)\n\t{\n",
			"if (global::Terraria.PortDiag.PlayerMiscBridge.Live && global::Terraria.PortDiag.PlayerMiscBridge.GasTrapCheck(x, y, user, out bool __gas)) return __gas;\n"),
	};

	// Plan 72 10b-10a: NPC.HitEffect runs natively for the covered NPC types (NpcHitBridge). The call goes after the method's `active` test, so
	// on the dedicated host it sits inside the hit-feed wrapper (the `hit-feed` mode's re-entry) and the linked client still gets the dust and gore.
	private static readonly (string suffix, string sig, string stmt)[] NpcHitHooks = {
		("/Terraria/NPC.cs", "\t\t//IL_2743: Unknown result type (might be due to invalid IL or missing references)\n\t\tif (!active)\n\t\t{\n\t\t\treturn;\n\t\t}\n",
			"if (global::Terraria.PortDiag.NpcHitBridge.Live && global::Terraria.PortDiag.NpcHitBridge.HitEffect(this, hitDirection, dmg)) return;\n"),
	};

	// Plan 72 10b-10c/d: `--mode npc-vfx-native [--apply]` (server and host trees): the first statement of the NPC per-tick effect methods and
	// of `NPCLoot` runs the native body (NpcVfxBridge).
	private static readonly (string suffix, string sig, string stmt)[] NpcVfxHooks = {
		("/Terraria/NPC.cs", "private void UpdateNPC_BuffApplyVFX()\n\t{\n", "if (global::Terraria.PortDiag.NpcVfxBridge.Live && global::Terraria.PortDiag.NpcVfxBridge.BuffApplyVfx(this)) return;\n"),
		("/Terraria/NPC.cs", "private void UpdateNPC_TeleportVisuals()\n\t{\n", "if (global::Terraria.PortDiag.NpcVfxBridge.Live && global::Terraria.PortDiag.NpcVfxBridge.TeleportVisuals(this)) return;\n"),
		("/Terraria/NPC.cs", "private void UpdateNPC_CritterSounds()\n\t{\n", "if (global::Terraria.PortDiag.NpcVfxBridge.Live && global::Terraria.PortDiag.NpcVfxBridge.CritterSounds(this)) return;\n"),
		("/Terraria/NPC.cs", "private void UpdateNPC_CastLights()\n\t{\n", "if (global::Terraria.PortDiag.NpcVfxBridge.Live && global::Terraria.PortDiag.NpcVfxBridge.CastLights(this)) return;\n"),
		("/Terraria/NPC.cs", "public void IdleSounds()\n\t{\n", "if (global::Terraria.PortDiag.NpcVfxBridge.Live && global::Terraria.PortDiag.NpcVfxBridge.IdleSounds(this)) return;\n"),
		("/Terraria/NPC.cs", "public void UpdateAltTexture()\n\t{\n", "if (global::Terraria.PortDiag.NpcVfxBridge.Live && global::Terraria.PortDiag.NpcVfxBridge.UpdateAltTexture(this)) return;\n"),
		("/Terraria/NPC.cs", "public void NPCLoot()\n\t{\n", "if (global::Terraria.PortDiag.NpcVfxBridge.Live && global::Terraria.PortDiag.NpcVfxBridge.NpcLoot(this)) return;\n"),
	};

	// Plan 72 10b-11: `--mode item-fx-native [--apply]` (server and host trees): the first statement of the item services, `Player.ItemSpace`,
	// `Item.Prefix`, `CraftingRequests.CraftItem` and `Main.ReforgeItemInReforgeSlot` runs the native body (ItemFxBridge).
	private static readonly (string suffix, string sig, string stmt)[] ItemFxHooks = {
		("/Terraria/WorldItem.cs", "private void GetPickedUpByMonsters_Special()\n\t{\n", "if (global::Terraria.PortDiag.ItemFxBridge.Live && global::Terraria.PortDiag.ItemFxBridge.Special(this)) return;\n"),
		("/Terraria/WorldItem.cs", "private void GetPickedUpByMonsters_Money()\n\t{\n", "if (global::Terraria.PortDiag.ItemFxBridge.Live && global::Terraria.PortDiag.ItemFxBridge.Money(this)) return;\n"),
		("/Terraria/WorldItem.cs", "private void UpdateItem_VisualEffects()\n\t{\n", "if (global::Terraria.PortDiag.ItemFxBridge.Live && global::Terraria.PortDiag.ItemFxBridge.Visuals(this)) return;\n"),
		("/Terraria/WorldItem.cs", "public static void ShimmerEffect(Vector2 shimmerPositon)\n\t{\n", "if (global::Terraria.PortDiag.ItemFxBridge.Live && global::Terraria.PortDiag.ItemFxBridge.ShimmerEffect(shimmerPositon)) return;\n"),
		("/Terraria/WorldItem.cs", "public void GetShimmered()\n\t{\n", "if (global::Terraria.PortDiag.ItemFxBridge.Live && global::Terraria.PortDiag.ItemFxBridge.GetShimmered(this)) return;\n"),
		("/Terraria/Player.cs", "public ItemSpaceStatus ItemSpace(Item newItem)\n\t{\n", "if (global::Terraria.PortDiag.ItemFxBridge.Live && global::Terraria.PortDiag.ItemFxBridge.ItemSpace(this, newItem, out ItemSpaceStatus __space)) return __space;\n"),
		("/Terraria/Item.cs", "public bool Prefix(int prefixWeWant, out bool rolledPrefixIsTopTier)\n\t{\n", "if (global::Terraria.PortDiag.ItemFxBridge.Live && global::Terraria.PortDiag.ItemFxBridge.Prefix(this, prefixWeWant, out rolledPrefixIsTopTier, out bool __prefixed)) return __prefixed;\n"),
		("/Terraria/GameContent/CraftingRequests.cs", "public static void CraftItem(Recipe recipe, int qty = 1, bool quickCraft = false)\n\t{\n", "if (global::Terraria.PortDiag.ItemFxBridge.Live && global::Terraria.PortDiag.ItemFxBridge.CraftItem(recipe, qty, quickCraft)) return;\n"),
		("/Terraria/Main.cs", "private static void ReforgeItemInReforgeSlot()\n\t{\n", "if (global::Terraria.PortDiag.ItemFxBridge.Live && global::Terraria.PortDiag.ItemFxBridge.Reforge()) return;\n"),
	};

	// Plan 72 10b-12a: `--mode tile-use-native [--apply]` (server and host trees): the first statement of `Player.TileInteractionsUse` runs the
	// native body (TileUseBridge); it answers false for the tiles that stay managed.
	private static readonly (string suffix, string sig, string stmt)[] TileUseHooks = {
		("/Terraria/Player.cs", "private void TileInteractionsUse(int myX, int myY)\n\t{\n", "if (global::Terraria.PortDiag.TileUseBridge.Live && global::Terraria.PortDiag.TileUseBridge.Use(this, myX, myY)) return;\n"),
	};

	// Plan 72 10b-12c and 10b-5: `--mode town-smart-native [--apply]` (server and host trees): the town room manager, the smart cursor lookup and the
	// smart interact lookup.
	private static readonly (string suffix, string sig, string stmt)[] TownSmartHooks = {
		// 10b-13: the linked player's chat output, as single player's (`ChatHelper` sends packets on a dedicated server).
		("/Terraria/Chat/ChatHelper.cs", "\tpublic static void DisplayMessageOnClient(NetworkText text, Color color, int playerId)\n\t{\n", "if (Main.dedServ && global::Terraria.PortDiag.LinkedLocal.Active) { global::Terraria.PortDiag.ClientActions.Display(text, color, byte.MaxValue); return; }\n"),
		("/Terraria/Chat/ChatHelper.cs", "\tpublic static void SendChatMessageToClientAs(byte messageAuthor, NetworkText text, Color color, int playerId)\n\t{\n", "if (Main.dedServ && global::Terraria.PortDiag.LinkedLocal.Active) { if (playerId == Main.myPlayer) global::Terraria.PortDiag.ClientActions.Display(text, color, messageAuthor); return; }\n"),
		("/Terraria/Chat/ChatHelper.cs", "\tpublic static void BroadcastChatMessageAs(byte messageAuthor, NetworkText text, Color color, int excludedPlayer = -1)\n\t{\n", "if (Main.dedServ && global::Terraria.PortDiag.LinkedLocal.Active) { if (excludedPlayer != Main.myPlayer) global::Terraria.PortDiag.ClientActions.Display(text, color, messageAuthor); return; }\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic void AddOccupantsToList(Point tilePosition, List<int> occupants)\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) { global::Terraria.PortDiag.TownRoomsBridge.Occupants(tilePosition, occupants); return; }\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic bool HasRoomQuick(int npcID)\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) return global::Terraria.PortDiag.TownRoomsBridge.HasQuick(npcID);\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic bool HasRoom(int npcID, out Point roomPosition)\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) return global::Terraria.PortDiag.TownRoomsBridge.Room(npcID, out roomPosition);\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic void SetRoom(int npcID, int x, int y)\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) { global::Terraria.PortDiag.TownRoomsBridge.Set(npcID, x, y, true); return; }\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic void SetRoom(int npcID, Point pt)\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) { global::Terraria.PortDiag.TownRoomsBridge.Set(npcID, pt.X, pt.Y, false); return; }\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic void KickOut(NPC n)\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) { global::Terraria.PortDiag.TownRoomsBridge.Kick(n.type, true); return; }\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic void KickOut(int npcType)\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) { global::Terraria.PortDiag.TownRoomsBridge.Kick(npcType, false); return; }\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic void DisplayRooms()\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) { global::Terraria.PortDiag.TownRoomsBridge.Display(); return; }\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic void Save(BinaryWriter writer)\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) { global::Terraria.PortDiag.TownRoomsBridge.Save(writer); return; }\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic void Load(BinaryReader reader)\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) { global::Terraria.PortDiag.TownRoomsBridge.Load(reader); return; }\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic void Clear()\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) { global::Terraria.PortDiag.TownRoomsBridge.Clear(); return; }\n"),
		("/Terraria/GameContent/TownRoomManager.cs", "\tpublic byte GetHouseholdStatus(NPC n)\n\t{\n", "if (global::Terraria.PortDiag.TownRoomsBridge.Live) return global::Terraria.PortDiag.TownRoomsBridge.Household(n);\n"),
		("/Terraria/GameContent/SmartCursorHelper.cs", "public static void SmartCursorLookup(Player player)\n\t{\n", "if (global::Terraria.PortDiag.SmartCursorOracle.TryNative(player)) return;\n"),
		("/Terraria/Player.cs", "public void SmartInteractLookup()\n\t{\n", "if (global::Terraria.PortDiag.SmartInteractBridge.Live && global::Terraria.PortDiag.SmartInteractBridge.Run(this)) return;\n"),
	};

	// Plan 72 10b-12b: `--mode chest-use-native [--apply]` (server and host trees): the chest writers of the world, the merchant's arrival and the track
	// switches run their native bodies (ChestUseBridge).
	private static readonly (string suffix, string sig, string stmt)[] ChestUseHooks = {
		("/Terraria/GameContent/ExtractinatorHelper.cs", "public static void RollExtractinatorDrop(int extractionMode, int extractinatorBlockType, out int itemType, out int stack)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.RollDrop(extractionMode, extractinatorBlockType, out itemType, out stack); return; }\n"),
		("/Terraria/WorldGen.cs", "public static void SpawnTravelNPC()\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.Run(1); return; }\n"),
		("/Terraria/WorldGen.cs", "public static void Place3x2(int x, int y, ushort type, int style = 0)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.Run(2, x, y, type, style); return; }\n"),
		("/Terraria/WorldGen.cs", "public static int PlaceChest(int x, int y, ushort type = 21, bool notNearOtherChests = false, int style = 0)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) return global::Terraria.PortDiag.ChestUseBridge.Run(3, x, y, type, notNearOtherChests ? 1 : 0, style);\n"),
		("/Terraria/WorldGen.cs", "public static void PlaceChestDirect(int x, int y, ushort type, int style, int id)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.Run(4, x, y, type, style, id); return; }\n"),
		("/Terraria/Chest.cs", "public static bool Unlock(int X, int Y)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) return global::Terraria.PortDiag.ChestUseBridge.Run(5, X, Y) != 0;\n"),
		("/Terraria/Chest.cs", "public static bool Lock(int X, int Y)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) return global::Terraria.PortDiag.ChestUseBridge.Run(6, X, Y) != 0;\n"),
		("/Terraria/Chest.cs", "public static int FindEmptyChest(int x, int y, int type = 21, int style = 0, int direction = 1, int alternate = 0)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) return global::Terraria.PortDiag.ChestUseBridge.Run(7, x, y);\n"),
		("/Terraria/Chest.cs", "public static bool NearOtherChests(int x, int y)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) return global::Terraria.PortDiag.ChestUseBridge.Run(8, x, y) != 0;\n"),
		("/Terraria/Chest.cs", "public static int AfterPlacement_Hook(int x, int y, int type = 21, int style = 0, int direction = 1, int alternate = 0)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) return global::Terraria.PortDiag.ChestUseBridge.Run(9, x, y, type, style);\n"),
		("/Terraria/Chest.cs", "public static int CreateChest(int X, int Y, int id = -1)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) return global::Terraria.PortDiag.ChestUseBridge.Run(10, X, Y, id);\n"),
		("/Terraria/Chest.cs", "public static bool CanDestroyChest(int X, int Y)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) return global::Terraria.PortDiag.ChestUseBridge.Run(11, X, Y) != 0;\n"),
		("/Terraria/Chest.cs", "public static bool DestroyChest(int X, int Y)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) return global::Terraria.PortDiag.ChestUseBridge.Run(12, X, Y) != 0;\n"),
		("/Terraria/Chest.cs", "public static void DestroyChestDirect(int X, int Y, int id)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.DestroyDirect(X, Y, id); return; }\n"),
		("/Terraria/GameContent/Events/DD2Event.cs", "public static void ClearAllDD2EnergyCrystalsInChests()\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.Run(14); return; }\n"),
		("/Terraria/Projectile.cs", "public static void UseGasTrapInChest(int chestIndex, Chest theChest, int gasTrapIndex, int gasOffsetX, int gasOffsetY)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.GasTrap(chestIndex, theChest, gasTrapIndex, gasOffsetX, gasOffsetY); return; }\n"),
		("/Terraria/Wiring.cs", "private static void Extractinator(int sourceX, int sourceY)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.Run(16, sourceX, sourceY); return; }\n"),
		("/Terraria/Wiring.cs", "private static void Hopper(int sourceX, int sourceY)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.Run(18, sourceX, sourceY); return; }\n"),
		("/Terraria/Minecart.cs", "public static void HitTrackSwitch(Vector2 Position, int Width, int Height, Customization settings)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.TrackSwitch(Position, Width, Height, settings); return; }\n"),
		("/Terraria/Minecart.cs", "public static void FlipSwitchTrack(int i, int j)\n\t{\n", "if (global::Terraria.PortDiag.ChestUseBridge.Live) { global::Terraria.PortDiag.ChestUseBridge.Run(20, i, j); return; }\n"),
	};

	private static int RewriteFirstStatements(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply, string mode, string marker, (string suffix, string sig, string stmt)[] hooks)
	{
		var outTexts = new Dictionary<string, string>();
		int edits = 0;
		foreach (var (suffix, sig, stmt) in hooks)
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
			if (tree == null) { Console.Error.WriteLine(mode + ": " + suffix + " missing; nothing written"); return 4; }
			string text = outTexts.TryGetValue(tree.FilePath, out string t0) ? t0 : texts[tree.FilePath];
			// Per hook: a statement already in place is left alone (a mode can gain hooks later, e.g. 9h2b on top of 9h2a). `marker` names the
			// bridge for the messages.
			if (text.Contains(stmt.Trim())) continue;
			int at = text.IndexOf(sig, StringComparison.Ordinal);
			if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine(mode + ": " + sig.Split('\n')[0] + " not found exactly once; nothing written"); return 4; }
			int body = at + sig.Length;
			outTexts[tree.FilePath] = text.Substring(0, body) + "\t\t" + stmt + text.Substring(body);
			edits++;
		}
		if (apply) foreach (var kv in outTexts) File.WriteAllText(kv.Key, kv.Value);
		Console.WriteLine(mode + " " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + outTexts.Count + " file(s)" + (edits == 0 ? " (already present)" : ""));
		return 0;
	}

	// plan 72, 10b-9f part 2: `--mode proj-burst-native [--apply]` (server and host trees). The first statement of `Projectile.AI_147_Explosion`,
	// `CreateGroundExplosion` and `DoRainbowCrystalStaffExplosion` (Terraria/Projectile.cs) becomes a call into `ProjBurstBridge` under `Live`: with
	// RUST_LIVE=1 the native bodies (`terraria_rs` `proj_burst`) run; otherwise the managed bodies run unchanged. `AI_147_Explosion` is accepted as
	// `internal` or `private`. Refuses unless every signature is found exactly once. A second apply changes nothing.
	private static int RewriteProjBurstNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		const string B = "global::Terraria.PortDiag.ProjBurstBridge";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Projectile.cs"));
		if (tree == null) { Console.Error.WriteLine("proj-burst-native: /Terraria/Projectile.cs missing; nothing written"); return 4; }
		string text = texts[tree.FilePath];
		if (text.Contains("ProjBurstBridge.Live")) { Console.WriteLine("proj-burst-native would apply: 0 edit(s) in 0 file(s) (already present)"); return 0; }
		string aiSig = text.Contains("internal void AI_147_Explosion()\n\t{\n") ? "internal void AI_147_Explosion()\n\t{\n" : "private void AI_147_Explosion()\n\t{\n";
		var hooks = new (string sig, string stmt)[] {
			(aiSig, "if (" + B + ".Live && " + B + ".Ai147Explosion(this)) return;\n"),
			("private void CreateGroundExplosion(float MAX_SPREAD, int fluff, int distFluff, int layerStart, int layerEnd, int layerJump)\n\t{\n", "if (" + B + ".Live && " + B + ".GroundExplosion(this, MAX_SPREAD, fluff, distFluff, layerStart, layerEnd, layerJump)) return;\n"),
			("private void DoRainbowCrystalStaffExplosion()\n\t{\n", "if (" + B + ".Live && " + B + ".RainbowExplosion(this)) return;\n"),
		};
		int edits = 0;
		foreach (var (sig, stmt) in hooks)
		{
			int at = text.IndexOf(sig, StringComparison.Ordinal);
			if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("proj-burst-native: " + sig.Split('\n')[0] + " not found exactly once; nothing written"); return 4; }
			int body = at + sig.Length;
			text = text.Substring(0, body) + "\t\t" + stmt + text.Substring(body);
			edits++;
		}
		if (apply) File.WriteAllText(tree.FilePath, text);
		Console.WriteLine("proj-burst-native " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in 1 file(s)");
		return 0;
	}

	// plan 72, 10b-9f part 1: `--mode proj-explode-native [--apply]` (server and host trees). The first statement of `Projectile.Kill_ExplodeTiles`,
	// `ExplodeTiles`, `ShouldWallExplode`, `CanExplodeTile` and `ExplodeCrackedTiles` (Terraria/Projectile.cs) becomes a call into `ProjExplodeBridge`
	// under `Live`: with RUST_LIVE=1 the native bodies (`terraria_rs` `proj_explode`) run; otherwise the managed bodies run unchanged.
	// `Kill_ExplodeTiles` is `internal` after the projectile kill modes and `private` in a tree without them; both are accepted. Refuses unless every
	// signature is found exactly once. A second apply changes nothing.
	private static int RewriteProjExplodeNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		const string B = "global::Terraria.PortDiag.ProjExplodeBridge";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Projectile.cs"));
		if (tree == null) { Console.Error.WriteLine("proj-explode-native: /Terraria/Projectile.cs missing; nothing written"); return 4; }
		string text = texts[tree.FilePath];
		if (text.Contains("ProjExplodeBridge.Live")) { Console.WriteLine("proj-explode-native would apply: 0 edit(s) in 0 file(s) (already present)"); return 0; }
		string killSig = text.Contains("internal void Kill_ExplodeTiles()\n\t{\n") ? "internal void Kill_ExplodeTiles()\n\t{\n" : "private void Kill_ExplodeTiles()\n\t{\n";
		var hooks = new (string sig, string stmt)[] {
			(killSig, "if (" + B + ".Live && " + B + ".KillExplodeTiles(this)) return;\n"),
			("public bool ShouldWallExplode(Vector2 compareSpot, int radius, int minI, int maxI, int minJ, int maxJ)\n\t{\n", "if (" + B + ".Live && " + B + ".TryShouldWallExplode(this, compareSpot, radius, minI, maxI, minJ, maxJ, out bool __wallResult)) return __wallResult;\n"),
			("public bool CanExplodeTile(int x, int y, bool explodeHardmodeOres = false)\n\t{\n", "if (" + B + ".Live && " + B + ".TryCanExplodeTile(this, x, y, explodeHardmodeOres, out bool __canResult)) return __canResult;\n"),
			("public void ExplodeTiles(Vector2 compareSpot, int radius, int minI, int maxI, int minJ, int maxJ, bool wallSplode, bool explodeHardmodeOres = false)\n\t{\n", "if (" + B + ".Live && " + B + ".ExplodeTiles(this, compareSpot, radius, minI, maxI, minJ, maxJ, wallSplode, explodeHardmodeOres)) return;\n"),
			("public void ExplodeCrackedTiles(Vector2 compareSpot, int radius, int minI, int maxI, int minJ, int maxJ)\n\t{\n", "if (" + B + ".Live && " + B + ".ExplodeCrackedTiles(this, compareSpot, radius, minI, maxI, minJ, maxJ)) return;\n"),
		};
		int edits = 0;
		foreach (var (sig, stmt) in hooks)
		{
			int at = text.IndexOf(sig, StringComparison.Ordinal);
			if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("proj-explode-native: " + sig.Split('\n')[0] + " not found exactly once; nothing written"); return 4; }
			int body = at + sig.Length;
			text = text.Substring(0, body) + "\t\t" + stmt + text.Substring(body);
			edits++;
		}
		if (apply) File.WriteAllText(tree.FilePath, text);
		Console.WriteLine("proj-explode-native " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in 1 file(s)");
		return 0;
	}

	// plan 72, 10b-9e: `--mode proj-status-native [--apply]` (server and host trees). The first statement of `Projectile.StatusPlayer`,
	// `Projectile.StatusPvP` and `Projectile.SelfHurtPlayers` (Terraria/Projectile.cs) becomes a call into `ProjStatusBridge` under `Live`:
	// with RUST_LIVE=1 the native bodies (`terraria_rs` `proj_status`) run; otherwise the managed bodies run unchanged. `SelfHurtPlayers`
	// is `internal` after `projectile-kill-foundation` and `private` in a tree without it; both are accepted. Refuses unless every signature
	// is found exactly once. A second apply changes nothing.
	private static int RewriteProjStatusNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		const string B = "global::Terraria.PortDiag.ProjStatusBridge";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Projectile.cs"));
		if (tree == null) { Console.Error.WriteLine("proj-status-native: /Terraria/Projectile.cs missing; nothing written"); return 4; }
		string text = texts[tree.FilePath];
		if (text.Contains("ProjStatusBridge.Live")) { Console.WriteLine("proj-status-native would apply: 0 edit(s) in 0 file(s) (already present)"); return 0; }
		string selfSig = text.Contains("internal void SelfHurtPlayers()\n\t{\n") ? "internal void SelfHurtPlayers()\n\t{\n" : "private void SelfHurtPlayers()\n\t{\n";
		var hooks = new (string sig, string stmt)[] {
			("public void StatusPlayer(Player player)\n\t{\n", "if (" + B + ".Live && " + B + ".StatusPlayer(this, player)) return;\n"),
			("public void StatusPvP(int i)\n\t{\n", "if (" + B + ".Live && " + B + ".StatusPvP(this, i)) return;\n"),
			(selfSig, "if (" + B + ".Live && " + B + ".SelfHurtPlayers(this)) return;\n"),
		};
		int edits = 0;
		foreach (var (sig, stmt) in hooks)
		{
			int at = text.IndexOf(sig, StringComparison.Ordinal);
			if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("proj-status-native: " + sig.Split('\n')[0] + " not found exactly once; nothing written"); return 4; }
			int body = at + sig.Length;
			text = text.Substring(0, body) + "\t\t" + stmt + text.Substring(body);
			edits++;
		}
		if (apply) File.WriteAllText(tree.FilePath, text);
		Console.WriteLine("proj-status-native " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in 1 file(s)");
		return 0;
	}

	// plan 74, 15-9: `--mode worldgen-native [--apply]` (server and host trees). The two `GenerateWorld` calls that make a player's world
	// ask `WorldGenBridge.TryGenerate` first, and `InternalSaveWorld` asks `TryWrite` before `SaveWorld_Version2`: a world the native
	// generator made is saved with vanilla's own folder, backup and validation steps. Refuses unless each place is found exactly once. A
	// second apply changes nothing.
	private static int RewriteWorldGenNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		const string bridge = "global::Terraria.PortDiag.WorldGenBridge.";
		var edits = new[]
		{
			new[] { "/Terraria/WorldGen.cs", "bool flag = GenerateWorld(customProgressObject, customGenController);", "bool flag = " + bridge + "TryGenerate(customProgressObject, customGenController) || GenerateWorld(customProgressObject, customGenController);" },
			new[] { "/Terraria/IO/WorldFile.cs", "if (WorldGen.GenerateWorld(Main.AutogenProgress))", "if (" + bridge + "TryGenerate(Main.AutogenProgress, null) || WorldGen.GenerateWorld(Main.AutogenProgress))" },
			new[] { "/Terraria/IO/WorldFile.cs", "\t\t\t\tSaveWorld_Version2(writer);", "\t\t\t\tif (!" + bridge + "TryWrite(writer)) SaveWorld_Version2(writer);" },
		};
		var changed = new Dictionary<string, string>();
		int done = 0;
		foreach (string[] e in edits)
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(e[0]));
			if (tree == null) { Console.Error.WriteLine("worldgen-native: " + e[0] + " missing; nothing written"); return 4; }
			string text;
			if (!changed.TryGetValue(tree.FilePath, out text)) text = texts[tree.FilePath];
			if (text.Contains(e[2])) continue;
			int at = text.IndexOf(e[1], StringComparison.Ordinal);
			if (at < 0 || text.IndexOf(e[1], at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("worldgen-native: not found exactly once: " + e[1].Trim() + "; nothing written"); return 4; }
			changed[tree.FilePath] = text.Substring(0, at) + e[2] + text.Substring(at + e[1].Length);
			done++;
		}
		if (apply) foreach (var c in changed) File.WriteAllText(c.Key, c.Value);
		Console.WriteLine("worldgen-native " + (apply ? "applied" : "would apply") + ": " + done + " edit(s) in " + changed.Count + " file(s)");
		return 0;
	}

	// plan 72, 10b-4a part 1: `--mode world-time-native [--apply]` (server and host trees). The first statement of `Main.UpdateTime`
	// becomes `if (WorldTimeBridge.TryNative()) return;`: with RUST_LIVE=1 the native body (`sim/world_time.rs`) runs instead of the
	// managed one; otherwise TryNative returns false and the managed body runs unchanged. Refuses unless the signature is found
	// exactly once. A second apply changes nothing.
	private static int RewriteWorldTimeNative(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Main.cs"));
		if (tree == null) { Console.Error.WriteLine("world-time-native: Terraria/Main.cs missing; nothing written"); return 4; }
		string text = texts[tree.FilePath];
		if (text.Contains("WorldTimeBridge.TryNative()")) { Console.WriteLine("world-time-native " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s) (already present)"); return 0; }
		const string sig = "private static void UpdateTime()\n\t{\n";
		int at = text.IndexOf(sig, StringComparison.Ordinal);
		if (at < 0 || text.IndexOf(sig, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("world-time-native: UpdateTime not found exactly once; nothing written"); return 4; }
		int body = at + sig.Length;
		text = text.Substring(0, body) + "\t\tif (global::Terraria.PortDiag.WorldTimeBridge.TryNative()) return;\n" + text.Substring(body);
		if (apply) File.WriteAllText(tree.FilePath, text);
		Console.WriteLine("world-time-native " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	// plan 72, 10b-3a: `--mode tile-grid-native-write [--apply]` (server and host trees). With the native grid live (TILE_GRID_LIVE or
	// RUST_LIVE) a bound Tile's reads already come from the native record (tile-grid-owner); its writes still went to the managed
	// backing field and then copied the whole managed record over the native one (`__TileGridChanged` -> `WriteAt`), so a field Rust had
	// changed meanwhile was overwritten with a stale managed value, and every bound tile kept a second, authoritative-looking copy.
	// Each of the nine setters now writes only its own field into the native record of the binding and its aliases when the tile is
	// bound and the grid is live (`__TileGridSetNative`, `TileGridBridge.SetField`); unbound, detached and cloned tiles, and runs
	// without the live grid, keep the managed path unchanged. Works with or without the tile-census hook in front of the setter.
	// Refuses unless tile-grid-owner has run and each setter tail is found exactly once. A second apply changes nothing.
	private static int RewriteTileGridNativeWrite(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Tile.cs"));
		if (tree == null) { Console.Error.WriteLine("tile-grid-native-write: Terraria/Tile.cs missing; nothing written"); return 4; }
		string text = texts[tree.FilePath];
		if (!text.Contains("__TileGridChanged()") || !text.Contains("__TileGridReadNative()")) { Console.Error.WriteLine("tile-grid-native-write: tile-grid-owner has not run; nothing written"); return 4; }
		// Step 11-0: the getters read their field in place. Returning the record by value copied 16 bytes per property read through Mono's
		// byte-wise struct copy, a third of the host's tick.
		const string byValue = "private global::Terraria.PortDiag.NativeTileRecord __TileGridReadNative()", valueRead = "return global::Terraria.PortDiag.TileGridBridge.ReadRecord(__tileGridBinding);";
		if (text.Contains(byValue))
		{
			if (!text.Contains(valueRead)) { Console.Error.WriteLine("tile-grid-native-write: __TileGridReadNative has an unknown body; nothing written"); return 4; }
			text = text.Replace(byValue, "private ref global::Terraria.PortDiag.NativeTileRecord __TileGridReadNative()").Replace(valueRead, "return ref global::Terraria.PortDiag.TileGridBridge.At(__tileGridBinding);");
			if (text.Contains("__TileGridSetNative("))
			{
				if (apply) File.WriteAllText(tree.FilePath, text);
				Console.WriteLine("tile-grid-native-write " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s) (getters read in place)");
				return 0;
			}
		}
		if (text.Contains("__TileGridSetNative(")) { Console.WriteLine("tile-grid-native-write " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s) (already present)"); return 0; }
		string[] names = { "type", "wall", "liquid", "sTileHeader", "bTileHeader", "bTileHeader2", "bTileHeader3", "frameX", "frameY" };
		int edits = 0;
		for (int i = 0; i < names.Length; i++)
		{
			string old = "_" + names[i] + " = value; __TileGridChanged(); }";
			string neu = "if (__tileGridBinding >= 0 && global::Terraria.PortDiag.TileGridBridge.Live) __TileGridSetNative(" + i + ", value); else { _" + names[i] + " = value; __TileGridChanged(); } }";
			int first = text.IndexOf(old, StringComparison.Ordinal);
			if (first < 0 || text.IndexOf(old, first + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("tile-grid-native-write: setter tail for " + names[i] + " not found exactly once; nothing written"); return 4; }
			text = text.Replace(old, neu);
			edits++;
		}
		const string changed = "	private void __TileGridChanged() {";
		int at = text.IndexOf(changed, StringComparison.Ordinal);
		if (at < 0 || text.IndexOf(changed, at + 1, StringComparison.Ordinal) >= 0) { Console.Error.WriteLine("tile-grid-native-write: __TileGridChanged not found exactly once; nothing written"); return 4; }
		text = text.Substring(0, at) + "	private void __TileGridSetNative(int field, int value) { global::Terraria.PortDiag.TileGridBridge.SetField(__tileGridBinding, field, value); if (__tileGridAliases != null) for(int i=0;i<__tileGridAliases.Count;i++) global::Terraria.PortDiag.TileGridBridge.SetField(__tileGridAliases[i], field, value); }\n\n" + text.Substring(at);
		edits++;
		if (apply) File.WriteAllText(tree.FilePath, text);
		Console.WriteLine("tile-grid-native-write " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in 1 file(s)");
		return 0;
	}

	// plan 72 (10b-1 follow-up, user "Count direct draws first"): `--mode rand-census [--apply]` (server tree). Each public draw
	// entry of UnifiedRandom (Next(), Next(min, max), Next(max), NextDouble(), NextBytes) calls CensusCounter.RandDraw when
	// TRS_CENSUS=1 (inert otherwise). Peek is not a draw. The public entries do not call each other, so one draw is one count.
	// Refuses unless unified-random has run and each entry is found exactly once. A second apply changes nothing.
	private static int RewriteRandCensus(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Utilities/UnifiedRandom.cs"));
		if (tree == null) { Console.Error.WriteLine("rand-census: expected exactly one Terraria/Utilities/UnifiedRandom.cs; nothing written"); return 4; }
		string original = texts[tree.FilePath];
		if (!original.Contains("UnifiedRandomBridge.Register(this, Seed)")) { Console.Error.WriteLine("rand-census: unified-random has not run; nothing written"); return 4; }
		if (original.Contains("CensusCounter.RandDraw(")) { Console.WriteLine("rand-census " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s) (already present)"); return 0; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "UnifiedRandom");
		if (cls == null) { Console.Error.WriteLine("rand-census: UnifiedRandom class not found; nothing written"); return 4; }
		var entries = new (string Name, int Params, string Label)[] { ("Next", 0, "Next()"), ("Next", 2, "Next(min,max)"), ("Next", 1, "Next(max)"), ("NextDouble", 0, "NextDouble"), ("NextBytes", 1, "NextBytes") };
		var edits = new List<(int at, string text)>();
		foreach (var (name, parms, label) in entries)
		{
			var found = cls.Members.OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == name && m.ParameterList.Parameters.Count == parms && m.Modifiers.Any(x => x.IsKind(SyntaxKind.PublicKeyword))).ToList();
			if (found.Count != 1 || found[0].Body == null) { Console.Error.WriteLine("rand-census: public " + label + " not found exactly once; nothing written"); return 4; }
			int at = found[0].Body.OpenBraceToken.Span.End;
			edits.Add((at, " if (global::Terraria.PortDiag.CensusCounter.On) global::Terraria.PortDiag.CensusCounter.RandDraw(\"" + label + "\");"));
		}
		string output = original;
		foreach (var e in edits.OrderByDescending(e => e.at)) output = output.Insert(e.at, e.text);
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("rand-census " + (apply ? "applied" : "would apply") + ": " + edits.Count + " entry hook(s) in 1 file(s)");
		return 0;
	}

	// plan 72 (10a.1 pacing follow-up, user decision "Client sets 60 Hz"): `--mode dedserv-pace [--apply]` (server tree only).
	// Main.DedServ paces the server twice: the top of the loop runs Update only once per 16.67 ms frame
	// (`if (totalMilliseconds + num7 >= num6)`), and after the update it sleeps to the frame target (`if (num8 < num6)`
	// around Thread.Sleep). With the host transport on (HostTransport.SkipServerPacing, read once), both are skipped: the
	// tick gate waits for the client's up-frame instead, and the client paces the frame rate. Each hook is checked on its
	// own: a second apply finds both terms and changes nothing.
	private static int RewriteDedservPace(List<SyntaxTree> trees, bool apply)
	{
		const string suffix = "/Terraria/Main.cs";
		const string term = "global::Terraria.PortDiag.HostTransport.SkipServerPacing";
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
		if (tree == null) { Console.Error.WriteLine("dedserv-pace: expected exactly one " + suffix + "; nothing written"); return 4; }
		var method = tree.GetRoot().DescendantNodes().OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "DedServ" && m.Parent is ClassDeclarationSyntax c && c.Identifier.ValueText == "Main");
		if (method == null || method.Body == null) { Console.Error.WriteLine("dedserv-pace: Main.DedServ not found (or not unique)"); return 4; }
		var ifs = method.Body.DescendantNodes().OfType<IfStatementSyntax>().ToList();
		// Hook 1: the frame gate at the top of the loop (the one that runs Update).
		var gate = ifs.Where(i => i.Condition.ToString().StartsWith("totalMilliseconds + num7 >= num6") && i.Statement.ToString().Contains("Update(new GameTime())")).ToList();
		// Hook 2: the sleep after the update (num8 < num6, around Thread.Sleep), possibly already patched.
		var sleep = ifs.Where(i => i.Condition.ToString().StartsWith("num8 < num6") && i.Statement.ToString().Contains("Thread.Sleep")).ToList();
		if (gate.Count != 1 || sleep.Count != 1) { Console.Error.WriteLine("dedserv-pace: expected one frame gate and one pacing sleep in DedServ (found " + gate.Count + " and " + sleep.Count + "); nothing written"); return 4; }
		var root = tree.GetRoot();
		int hooks = 0;
		var replacements = new List<(SyntaxNode Old, SyntaxNode New)>();
		if (!gate[0].Condition.ToString().Contains(term))
		{
			var cond = SyntaxFactory.ParseExpression("totalMilliseconds + num7 >= num6 || " + term).WithTriviaFrom(gate[0].Condition);
			replacements.Add((gate[0], gate[0].WithCondition(cond)));
			hooks++;
		}
		if (!sleep[0].Condition.ToString().Contains(term))
		{
			if (sleep[0].Condition.ToString() != "num8 < num6") { Console.Error.WriteLine("dedserv-pace: pacing sleep condition is not the expected num8 < num6; nothing written"); return 4; }
			var cond = SyntaxFactory.ParseExpression("num8 < num6 && !" + term).WithTriviaFrom(sleep[0].Condition);
			replacements.Add((sleep[0], sleep[0].WithCondition(cond)));
			hooks++;
		}
		if (hooks > 0)
		{
			var outNode = root.ReplaceNodes(replacements.Select(r => r.Old), (orig, _) => replacements.First(r => r.Old == orig).New);
			if (apply) File.WriteAllText(tree.FilePath, outNode.ToFullString());
		}
		Console.WriteLine("dedserv-pace " + (apply ? "applied" : "would apply") + ": " + hooks + " hook(s)" + (hooks == 0 ? " (already present)" : ""));
		return 0;
	}

	// plan 71 (9a0a, T1): `--mode input-raw [--apply]` (server and host trees). Vanilla's XNA input reads are routed to
	// Terraria.PortDiag.InputRaw (csharp/common/PortDiag/InputRaw.cs), which returns the real XNA state when no source is
	// set, so the game is unchanged. Sites: every Keyboard.GetState, Mouse.GetState and GamePad.GetState in PlayerInput.cs
	// (6 in vanilla: 513-515, 984, 1403, 1406), and the Keyboard.GetState inside Main.GetInputText (1 in each tree). The mode refuses to apply when a count differs from the one above. A second apply
	// finds no XNA read left and changes nothing. Not applied to server/ or host/ in 9a0a: the user's go comes first.
	private static int RewriteInputRaw(List<SyntaxTree> trees, bool apply)
	{
		// Each file lists its methods (null: the whole file) with the expected number of XNA reads. Several methods of one
		// file are collected first and replaced in one pass (plan 71, 9b2: Main.cs GetInputText and DoUpdate_HandleInput).
		var targets = new (string Suffix, string Method, int Expected)[]
		{
			("/Terraria/GameInput/PlayerInput.cs", null, 6),
			("/Terraria/Main.cs", "GetInputText", 1),
			("/Terraria/Main.cs", "DoUpdate_HandleInput", 1),
		};
		int hooks = 0, files = 0;
		foreach (var suffix in targets.Select(t => t.Suffix).Distinct())
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
			if (tree == null) { Console.Error.WriteLine("input-raw: expected exactly one " + suffix + "; nothing written"); return 4; }
			var root = tree.GetRoot();
			var allSites = new List<MemberAccessExpressionSyntax>();
			var labels = new List<string>();
			foreach (var (_, methodName, expected) in targets.Where(t => t.Suffix == suffix))
			{
				SyntaxNode scope = root;
				if (methodName != null)
				{
					var found = root.DescendantNodes().OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == methodName).ToList();
					if (found.Count == 0) { Console.WriteLine("  " + Rel(tree.FilePath) + " " + methodName + " not present in this tree (no hook)"); continue; }
					if (found.Count != 1) { Console.Error.WriteLine("input-raw: " + methodName + " is not unique in " + suffix + "; nothing written"); return 4; }
					scope = found[0];
				}
				var sites = scope.DescendantNodes().OfType<MemberAccessExpressionSyntax>().Where(IsXnaInputRead).ToList();
				if (sites.Count == 0 && scope.ToString().Split(new[] { "global::Terraria.PortDiag.InputRaw." }, StringSplitOptions.None).Length - 1 == expected)
				{
					// Already applied (a second run): the hooks are present and no plain read is left. Nothing to do.
					Console.WriteLine("  " + Rel(tree.FilePath) + (methodName == null ? "" : " " + methodName) + " hooks already present: " + expected);
					continue;
				}
				if (sites.Count != expected)
				{
					Console.Error.WriteLine("input-raw: expected " + expected + " XNA read(s) in " + suffix + (methodName == null ? "" : " " + methodName) + ", found " + sites.Count + "; nothing written");
					return 4;
				}
				allSites.AddRange(sites);
				labels.Add(methodName ?? "(file)");
			}
			if (allSites.Count == 0) continue;
			var newRoot = root.ReplaceNodes(allSites, (orig, _) =>
				SyntaxFactory.ParseExpression(InputRawName(orig)).WithTriviaFrom(orig));
			Console.WriteLine("  " + Rel(tree.FilePath) + " " + string.Join(", ", labels) + " hooks: " + allSites.Count);
			if (apply) File.WriteAllText(tree.FilePath, newRoot.ToFullString());
			hooks += allSites.Count;
			files++;
		}
		Console.WriteLine("input-raw " + (apply ? "applied" : "would apply") + ": " + hooks + " hook(s) in " + files + " file(s)" + (hooks == 0 ? " (already present)" : ""));
		return 0;
	}

	private static bool IsXnaInputRead(MemberAccessExpressionSyntax m)
	{
		if (!(m.Expression is IdentifierNameSyntax owner) || !(m.Name is IdentifierNameSyntax call)) return false;
		if (call.Identifier.ValueText != "GetState") return false;
		var type = owner.Identifier.ValueText;
		return type == "Keyboard" || type == "Mouse" || type == "GamePad";
	}

	private static string InputRawName(MemberAccessExpressionSyntax m)
	{
		switch (((IdentifierNameSyntax)m.Expression).Identifier.ValueText)
		{
			case "Keyboard": return "global::Terraria.PortDiag.InputRaw.KeyboardGetState";
			case "Mouse": return "global::Terraria.PortDiag.InputRaw.MouseGetState";
			default: return "global::Terraria.PortDiag.InputRaw.GamePadGetState";
		}
	}

	private static int RewriteLightRecord(List<SyntaxTree> trees, bool apply)
	{
		var targets = new[] { "/Terraria/Lighting.cs", "/Terraria/NPC.cs", "/Terraria/Projectile.cs", "/Terraria/Player.cs", "/Terraria/WorldItem.cs", "/Terraria/Dust.cs", "/Terraria/Gore.cs" };
		int hooks = 0, files = 0;
		foreach (var suffix in targets)
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
			if (tree == null) { Console.Error.WriteLine("light-record: expected exactly one " + suffix + "; nothing written"); return 4; }
			var rewriter = new LightRecordRewriter(suffix == "/Terraria/Lighting.cs");
			var outNode = rewriter.Visit(tree.GetRoot());
			Console.WriteLine("  " + Rel(tree.FilePath) + " hooks: " + rewriter.Hooks);
			if (apply && rewriter.Hooks > 0) File.WriteAllText(tree.FilePath, outNode.ToFullString());
			hooks += rewriter.Hooks;
			if (rewriter.Hooks > 0) files++;
		}
		Console.WriteLine("light-record " + (apply ? "applied" : "would apply") + ": " + hooks + " hook(s) in " + files + " file(s)");
		return 0;
	}

	private static int RewriteAudioTrace(List<SyntaxTree> trees, bool apply)
	{
		var targets = new[] { "/Terraria/Audio/SoundEngine.cs", "/Terraria/Main.cs" };
		int hooks = 0, files = 0;
		foreach (var suffix in targets)
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
			if (tree == null) { Console.Error.WriteLine("audio-trace: expected exactly one " + suffix + "; nothing written"); return 4; }
			var rewriter = new AudioTraceRewriter();
			var outNode = rewriter.Visit(tree.GetRoot());
			foreach (var u in rewriter.Unmatched) Console.Error.WriteLine("  UNMATCHED (not hooked): " + Rel(tree.FilePath) + " " + u);
			if (rewriter.Unmatched.Count > 0 && apply) { Console.Error.WriteLine("audio-trace: unmatched site(s) in " + suffix + "; refusing to apply"); return 4; }
			Console.WriteLine("  " + Rel(tree.FilePath) + " hooks: " + rewriter.Hooks);
			if (apply && rewriter.Hooks > 0) File.WriteAllText(tree.FilePath, outNode.ToFullString());
			hooks += rewriter.Hooks;
			if (rewriter.Hooks > 0) files++;
		}
		Console.WriteLine("audio-trace " + (apply ? "applied" : "would apply") + ": " + hooks + " hook(s) in " + files + " file(s)");
		return 0;
	}

	private static int RewriteDrawRecord(Compilation compilation, List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var spriteBatch = compilation.GetTypeByMetadataName("Microsoft.Xna.Framework.Graphics.SpriteBatch");
		if (spriteBatch == null) { Console.Error.WriteLine("draw-record: SpriteBatch not found in the compilation; nothing written"); return 3; }
		var tileBatch = compilation.GetTypeByMetadataName("Terraria.Graphics.TileBatch");
		if (tileBatch == null) { Console.Error.WriteLine("draw-record: TileBatch not found in the compilation; nothing written"); return 3; }
		// Two files: Main.cs (the NPC, projectile and dust methods, EntitySpriteDraw) and DataStructures/DrawData.cs (DrawData.Draw).
		var targets = new[] { "/Terraria/Main.cs", "/Terraria/Utils.cs", "/Terraria/DataStructures/DrawData.cs", "/Terraria/GameContent/UI/EmoteBubble.cs", "/Terraria/GameContent/Skies/AmbientSky.cs", "/Terraria/DataStructures/PlayerDrawLayers.cs", "/Terraria/DataStructures/PlayerDrawHeadLayers.cs", "/Terraria/Mount.cs", "/Terraria/UI/IngameFancyUI.cs", "/Terraria/UI/AchievementAdvisor.cs", "/Terraria/UI/UIElement.cs", "/Terraria/UI/GameInterfaceLayer.cs", "/Terraria/GameContent/UI/LegacyMultiplayerClosePlayersOverlay.cs", "/Terraria/GameContent/UI/NewMultiplayerClosePlayersOverlay.cs", "/Terraria/GameContent/UI/States/UIWorldGenDebug.cs", "/Terraria/GameContent/UI/States/UIWorldCreation.cs", "/Terraria/GameContent/UI/Elements/UICharacter.cs", "/Terraria/Graphics/Renderers/LegacyPlayerRenderer.cs", "/Terraria/DataStructures/SpriteDrawBuffer.cs", "/Terraria/Graphics/VertexStrip.cs", "/Terraria/Graphics/Shaders/MiscShaderData.cs" }
			.Concat(EventSkyFiles.Select(f => "/Terraria/GameContent/Skies/" + f + ".cs")).ToArray(); // plan 69, 7f7b: the event and boss skies
		int edits = 0, manual = 0, files = 0;
		foreach (var suffix in targets)
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
			if (tree == null) { Console.Error.WriteLine("draw-record: expected exactly one " + suffix + "; nothing written"); return 4; }
			var rewriter = new DrawRecordRewriter(compilation.GetSemanticModel(tree), spriteBatch, tileBatch, Rel(tree.FilePath));
			var outNode = rewriter.Visit(tree.GetRoot());
			int hooks = rewriter.BlendHooks + rewriter.ShaderHooks + rewriter.BatchHooks; // plan 69, 7g1 a1: the SpriteBatch Begin/End blend hooks; 7g3 g item 3: the EntitySpriteDraw shader hooks
			if (suffix == "/Terraria/Graphics/VertexStrip.cs")
			{
				var strip = new StripHookRewriter();
				outNode = strip.Visit(outNode);
				hooks = strip.Hooks; // plan 69, 7g4 s3
				Console.WriteLine("  VertexStrip.DrawTrail hooks: " + hooks);
			}
			if (suffix == "/Terraria/Graphics/Shaders/MiscShaderData.cs")
			{
				var misc = new MiscApplyHookRewriter();
				outNode = misc.Visit(outNode);
				hooks = misc.Hooks; // plan 69, 7g4 s3
				Console.WriteLine("  MiscShaderData.Apply hooks: " + hooks);
			}
			if (suffix == "/Terraria/DataStructures/SpriteDrawBuffer.cs")
			{
				// plan 69, 7e1: the buffer's DrawRange records its quads and, in the player sweep's CPU-only mode, returns before the GPU.
				var hook = new SpriteBufferHookRewriter();
				outNode = hook.Visit(outNode);
				hooks = hook.Hooks;
				Console.WriteLine("  SpriteDrawBuffer.DrawRange hooks: " + hooks);
			}
			if (suffix == "/Terraria/Graphics/Renderers/LegacyPlayerRenderer.cs")
			{
				// plan 69, 7e3: the layer calls of DrawPlayer_UseNormalLayers record the cache entries they add.
				var layers = new LayerCallRewriter();
				outNode = layers.Visit(outNode);
				hooks = layers.Hooks;
				Console.WriteLine("  DrawPlayer_UseNormalLayers layer calls wrapped: " + hooks);
			}
			var output = outNode.ToFullString();
			foreach (var kv in rewriter.Counts) Console.WriteLine("  " + kv.Key + ": " + kv.Value);
			foreach (var m in rewriter.Manual) Console.Error.WriteLine("  MANUAL (not rewritten): " + m);
			manual += rewriter.Manual.Count;
			if (rewriter.Manual.Count > 0 && apply) { Console.Error.WriteLine("draw-record: " + rewriter.Manual.Count + " MANUAL site(s) in " + suffix + "; refusing to apply"); return 4; }
			if (apply && (rewriter.Edits > 0 || hooks > 0)) File.WriteAllText(tree.FilePath, output);
			edits += rewriter.Edits + hooks;
			if (rewriter.Edits + hooks > 0) files++;
		}
		Console.WriteLine("draw-record " + (apply ? "applied" : "would apply") + ": " + edits + " edit(s) in " + files + " file(s), " + manual + " manual");
		return 0;
	}

	private sealed class TileArrayAssignmentRewriter : CSharpSyntaxRewriter
	{
		private readonly SemanticModel _model;
		private readonly INamedTypeSymbol _tile;
		public int Count;
		public int Unsupported;
		public TileArrayAssignmentRewriter(SemanticModel model, INamedTypeSymbol tile) { _model = model; _tile = tile; }

		public override SyntaxNode VisitAssignmentExpression(AssignmentExpressionSyntax node)
		{
			if (!(node.Left is ElementAccessExpressionSyntax element)) return base.VisitAssignmentExpression(node);
			var array = _model.GetTypeInfo(element.Expression).Type as IArrayTypeSymbol;
			if (array == null || array.Rank != 2 || !SymbolEqualityComparer.Default.Equals(array.ElementType, _tile)) return base.VisitAssignmentExpression(node);
			if (!node.IsKind(SyntaxKind.SimpleAssignmentExpression) || element.ArgumentList.Arguments.Count != 2)
			{
				Unsupported++;
				return base.VisitAssignmentExpression(node);
			}
			Count++;
			var visitedArray = (ExpressionSyntax)Visit(element.Expression);
			var x = (ExpressionSyntax)Visit(element.ArgumentList.Arguments[0].Expression);
			var y = (ExpressionSyntax)Visit(element.ArgumentList.Arguments[1].Expression);
			var value = (ExpressionSyntax)Visit(node.Right);
			return SyntaxFactory.InvocationExpression(
				SyntaxFactory.ParseExpression("global::Terraria.PortDiag.TileGridBridge.Assign"),
				SyntaxFactory.ArgumentList(SyntaxFactory.SeparatedList(new[] { SyntaxFactory.Argument(visitedArray), SyntaxFactory.Argument(x), SyntaxFactory.Argument(y), SyntaxFactory.Argument(value) })))
				.WithTriviaFrom(node);
		}
	}

	private static int RewriteLiquid(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Liquid.cs"));
		if (tree == null) { Console.Error.WriteLine("liquid: expected exactly one Terraria/Liquid.cs; nothing written"); return 4; }
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<StructDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "Liquid");
		if (cls == null) { Console.Error.WriteLine("liquid: Liquid struct not found; nothing written"); return 4; }
		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		bool marker = texts[tree.FilePath].Contains("LiquidBridge.Capture(this)");
		bool reference = methods.Any(m => m.Identifier.ValueText == "UpdateCSharp");
		if (marker)
		{
			if (!reference || !texts[tree.FilePath].Contains("LiquidBridge.BeginReference(snapshot)") || !texts[tree.FilePath].Contains("LiquidBridge.RecordReferenceAddWater(x, y)") || !texts[tree.FilePath].Contains("LiquidBridge.NextRoundUp30()")) { Console.Error.WriteLine("liquid: bridge marker exists without the complete reference/queue/RNG hooks; refusing divergent transformation"); return 4; }
			Console.WriteLine("liquid " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0;
		}
		if (reference) { Console.Error.WriteLine("liquid: UpdateCSharp exists without bridge marker; refusing partial transformation"); return 4; }
		var update = methods.SingleOrDefault(m => m.Identifier.ValueText == "Update" && m.ParameterList.Parameters.Count == 0 && !m.Modifiers.Any(x => x.ValueText == "static"));
		if (update == null) { Console.Error.WriteLine("liquid: reviewed instance Update method not found; nothing written"); return 4; }
		var addWater = methods.SingleOrDefault(m => m.Identifier.ValueText == "AddWater" && m.Modifiers.Any(x => x.ValueText == "static") && m.ParameterList.Parameters.Count == 2);
		if (addWater?.Body == null) { Console.Error.WriteLine("liquid: reviewed AddWater method not found; nothing written"); return 4; }
		var firstGuard = addWater.Body.Statements.OfType<IfStatementSyntax>().FirstOrDefault();
		if (firstGuard == null) { Console.Error.WriteLine("liquid: AddWater entry guard not found; nothing written"); return 4; }
		var renamed = (MethodDeclarationSyntax)new LiquidRandomCallRewriter().Visit(update);
		renamed = renamed.WithIdentifier(SyntaxFactory.Identifier(renamed.Identifier.LeadingTrivia, "UpdateCSharp", renamed.Identifier.TrailingTrivia));
		const string wrapperText = @"public void Update()
	{
		global::Terraria.PortDiag.LiquidBridge.Snapshot snapshot = global::Terraria.PortDiag.LiquidBridge.Capture(this);
		if (global::Terraria.PortDiag.LiquidBridge.TryLive(ref this, snapshot)) return;
		global::Terraria.PortDiag.LiquidBridge.BeginReference(snapshot);
		UpdateCSharp();
		global::Terraria.PortDiag.LiquidBridge.Compare(this, snapshot);
	}";
		var wrapper = SyntaxFactory.ParseMemberDeclaration(wrapperText).WithTriviaFrom(update);
		var guardIndex = addWater.Body.Statements.IndexOf(firstGuard);
		var hookedAddWater = addWater.WithBody(addWater.Body.WithStatements(addWater.Body.Statements.Insert(guardIndex + 1,
			SyntaxFactory.ParseStatement("global::Terraria.PortDiag.LiquidBridge.RecordReferenceAddWater(x, y);"))));
		var members = cls.Members.Replace(update, renamed).Replace(addWater, hookedAddWater).Insert(cls.Members.IndexOf(update), wrapper);
		var output = root.ReplaceNode(cls, cls.WithMembers(members)).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("liquid " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)"); return 0;
	}

	private static int RewriteLiquidComplete(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var liquidTree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Liquid.cs"));
		var bufferTree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/LiquidBuffer.cs"));
		if (liquidTree == null || bufferTree == null) { Console.Error.WriteLine("liquid-complete: Liquid.cs and LiquidBuffer.cs are both required; nothing written"); return 4; }
		var liquidRoot = liquidTree.GetRoot();
		var liquidClass = liquidRoot.DescendantNodes().OfType<StructDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "Liquid");
		var bufferRoot = bufferTree.GetRoot();
		var bufferClass = bufferRoot.DescendantNodes().OfType<StructDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "LiquidBuffer");
		if (liquidClass == null || bufferClass == null) { Console.Error.WriteLine("liquid-complete: reviewed structs not found; nothing written"); return 4; }
		bool marker = texts[liquidTree.FilePath].Contains("LiquidBridge.TryLiveUpdateLiquid(ref wetCounter)");
		bool reference = liquidClass.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == "UpdateLiquidCSharp");
		bool helpers = texts[liquidTree.FilePath].Contains("LiquidBridgePanicFinished") && texts[liquidTree.FilePath].Contains("LiquidBridgeFlushNetwork");
		bool mergeMarker = texts[liquidTree.FilePath].Contains("LiquidBridge.SelectMergeTypes");
		bool mergeReference = liquidClass.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == "GetLiquidMergeTypesCSharp");
		bool addMarker = texts[liquidTree.FilePath].Contains("LiquidBridge.CaptureAdmission(x, y)");
		bool addReference = liquidClass.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == "AddWaterCSharp");
		bool deleteMarker = texts[liquidTree.FilePath].Contains("LiquidBridge.CaptureDelete(l)");
		bool deleteReference = liquidClass.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == "DelWaterCSharp");
		bool deleteHelpers = texts[liquidTree.FilePath].Contains("LiquidBridgeLavaDeleteEffects") && texts[liquidTree.FilePath].Contains("LiquidBridgePlantDeleteEffects");
		bool stateMarker = texts[liquidTree.FilePath].Contains("LiquidBridge.CaptureReInit()") && texts[liquidTree.FilePath].Contains("LiquidBridge.CaptureStartPanic(wetCounter)");
		bool stateReference = liquidClass.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == "ReInitCSharp") && liquidClass.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == "StartPanicCSharp");
		bool quickMarker = texts[liquidTree.FilePath].Contains("LiquidBridge.CaptureQuickSettle(originX, originY)");
		bool quickReference = liquidClass.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == "SettleWaterAtCSharp");
		bool quickHelper = texts[liquidTree.FilePath].Contains("LiquidBridgeQuickInteractions");
		bool bufferMarker = bufferClass.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == "AddBufferCSharp")
			&& bufferClass.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText == "DelBufferCSharp");
		if (marker || reference || helpers || bufferMarker || mergeMarker || mergeReference || addMarker || addReference || deleteMarker || deleteReference || deleteHelpers || stateMarker || stateReference || quickMarker || quickReference || quickHelper)
		{
			if (!(marker && reference && helpers && bufferMarker && mergeMarker && mergeReference && addMarker && addReference && deleteMarker && deleteReference && deleteHelpers && stateMarker && stateReference && quickMarker && quickReference && quickHelper)) { Console.Error.WriteLine("liquid-complete: partial scheduler/buffer/merge/admission/deletion/settlement transformation; refusing divergent rewrite"); return 4; }
			Console.WriteLine("liquid-complete " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)"); return 0;
		}
		if (!texts[liquidTree.FilePath].Contains("LiquidBridge.Capture(this)")) { Console.Error.WriteLine("liquid-complete: per-entry liquid mode must be applied first; nothing written"); return 4; }
		var update = liquidClass.Members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "UpdateLiquid" && m.Modifiers.Any(x => x.ValueText == "static"));
		if (update?.Body == null) { Console.Error.WriteLine("liquid-complete: UpdateLiquid not found; nothing written"); return 4; }
		var renamed = MakePrivate(update.WithIdentifier(SyntaxFactory.Identifier(update.Identifier.LeadingTrivia, "UpdateLiquidCSharp", update.Identifier.TrailingTrivia)));
	const string wrapperText = @"public static void UpdateLiquid()
	{
		if (global::Terraria.PortDiag.LiquidBridge.DemoSchedulerHeld) return;
		global::Terraria.PortDiag.LiquidBridge.SchedulerSnapshot snapshot = global::Terraria.PortDiag.LiquidBridge.CaptureScheduler(wetCounter);
		if (global::Terraria.PortDiag.LiquidBridge.TryLiveUpdateLiquid(ref wetCounter)) return;
		UpdateLiquidCSharp();
		global::Terraria.PortDiag.LiquidBridge.CompareScheduler(snapshot, wetCounter);
	}";
		const string panicText = @"internal static void LiquidBridgePanicFinished()
	{
		Console.WriteLine(Language.GetTextValue(""Misc.WaterSettled""));
		WorldGen.WaterCheck();
		if (Main.netMode == 2) for (int i = 0; i < 255; i++) for (int j = 0; j < Main.maxSectionsX; j++) for (int k = 0; k < Main.maxSectionsY; k++) Netplay.Clients[i].TileSections[j, k] = false;
	}";
		const string flushText = @"internal static void LiquidBridgeFlushNetwork()
	{
		if (!WorldGen.isGeneratingOrLoadingWorld && Main.netMode == 2 && _netChangeSet.Count > 0) { Utils.Swap(ref _netChangeSet, ref _swapNetChangeSet); NetLiquidModule.CreateAndBroadcastByChunk(_swapNetChangeSet); _swapNetChangeSet.Clear(); }
	}";
		var members = liquidClass.Members.Replace(update, renamed).Insert(liquidClass.Members.IndexOf(update), SyntaxFactory.ParseMemberDeclaration(wrapperText).WithTriviaFrom(update));
		members = members.Add(SyntaxFactory.ParseMemberDeclaration(panicText)).Add(SyntaxFactory.ParseMemberDeclaration(flushText));
		var merge = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "GetLiquidMergeTypes" && m.ParameterList.Parameters.Count == 7);
		if (merge?.Body == null) { Console.Error.WriteLine("liquid-complete: GetLiquidMergeTypes not found; nothing written"); return 4; }
		var mergeBody = MakePrivate(merge.WithIdentifier(SyntaxFactory.Identifier(merge.Identifier.LeadingTrivia, "GetLiquidMergeTypesCSharp", merge.Identifier.TrailingTrivia)));
		const string mergeWrapperText = @"public static void GetLiquidMergeTypes(int thisLiquidType, out int liquidMergeTileType, out int liquidMergeType, bool waterNearby, bool lavaNearby, bool honeyNearby, bool shimmerNearby)
	{
		GetLiquidMergeTypesCSharp(thisLiquidType, out int csharpTile, out int csharpType, waterNearby, lavaNearby, honeyNearby, shimmerNearby);
		global::Terraria.PortDiag.LiquidBridge.SelectMergeTypes(thisLiquidType, waterNearby, lavaNearby, honeyNearby, shimmerNearby, csharpTile, csharpType, out liquidMergeTileType, out liquidMergeType);
	}";
		int mergeAt = members.IndexOf(merge);
		members = members.Replace(merge, mergeBody).Insert(mergeAt, SyntaxFactory.ParseMemberDeclaration(mergeWrapperText).WithTriviaFrom(merge));
		var addWater = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "AddWater" && m.ParameterList.Parameters.Count == 2);
		if (addWater?.Body == null) { Console.Error.WriteLine("liquid-complete: AddWater not found; nothing written"); return 4; }
		var addBody = MakePrivate(addWater.WithIdentifier(SyntaxFactory.Identifier(addWater.Identifier.LeadingTrivia, "AddWaterCSharp", addWater.Identifier.TrailingTrivia)));
		const string addWrapperText = @"public static void AddWater(int x, int y)
	{
		global::Terraria.PortDiag.LiquidBridge.AdmissionSnapshot snapshot = global::Terraria.PortDiag.LiquidBridge.CaptureAdmission(x, y);
		if (!global::Terraria.PortDiag.LiquidBridge.AdmissionAllowsLive(snapshot)) return;
		AddWaterCSharp(x, y);
		global::Terraria.PortDiag.LiquidBridge.CompareAdmission(snapshot);
	}";
		int addAt = members.IndexOf(addWater);
		members = members.Replace(addWater, addBody).Insert(addAt, SyntaxFactory.ParseMemberDeclaration(addWrapperText).WithTriviaFrom(addWater));
		var delWater = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "DelWater" && m.ParameterList.Parameters.Count == 1);
		if (delWater?.Body == null) { Console.Error.WriteLine("liquid-complete: DelWater not found; nothing written"); return 4; }
		var delBody = MakePrivate(delWater.WithIdentifier(SyntaxFactory.Identifier(delWater.Identifier.LeadingTrivia, "DelWaterCSharp", delWater.Identifier.TrailingTrivia)));
		const string delWrapperText = @"public static void DelWater(int l)
	{
		global::Terraria.PortDiag.LiquidBridge.DeleteSnapshot snapshot = global::Terraria.PortDiag.LiquidBridge.CaptureDelete(l);
		if (global::Terraria.PortDiag.LiquidBridge.TryLiveDelete(l, snapshot)) return;
		DelWaterCSharp(l);
		global::Terraria.PortDiag.LiquidBridge.CompareDelete(snapshot);
	}";
		int delAt = members.IndexOf(delWater);
		members = members.Replace(delWater, delBody).Insert(delAt, SyntaxFactory.ParseMemberDeclaration(delWrapperText).WithTriviaFrom(delWater));
		const string lavaDeleteText = @"internal static void LiquidBridgeLavaDeleteEffects(int x, int y)
	{
		LavaCheck(x, y);
		for (int i = x - 1; i <= x + 1; i++) for (int j = y - 1; j <= y + 1; j++) { Tile tile = Main.tile[i, j]; if (!tile.active()) continue; if (tile.type == 2 || tile.type == 23 || tile.type == 109 || tile.type == 199 || tile.type == 477 || tile.type == 492) tile.type = 0; else if (tile.type == 60 || tile.type == 70 || tile.type == 661 || tile.type == 662) tile.type = 59; else continue; WorldGen.SquareTileFrame(i, j); if (Main.netMode == 2) NetMessage.SendTileSquare(-1, x, y, 3); }
	}";
		const string plantDeleteText = @"internal static void LiquidBridgePlantDeleteEffects(int x, int y)
	{
		Tile tile = Main.tile[x, y]; if (Main.tileAlch[tile.type]) WorldGen.CheckAlch(x, y); else if (tile.type == 518) { if (quickFall) WorldGen.CheckLilyPad(x, y); else if (Main.tile[x, y + 1].liquid < byte.MaxValue || Main.tile[x, y - 1].liquid > 0) WorldGen.SquareTileFrame(x, y); else WorldGen.CheckLilyPad(x, y); }
	}";
		members = members.Add(SyntaxFactory.ParseMemberDeclaration(lavaDeleteText)).Add(SyntaxFactory.ParseMemberDeclaration(plantDeleteText));
		var reinit = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "ReInit" && m.ParameterList.Parameters.Count == 0);
		var startPanic = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "StartPanic" && m.ParameterList.Parameters.Count == 0);
		var settle = members.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == "SettleWaterAt" && m.ParameterList.Parameters.Count == 2);
		if (reinit?.Body == null || startPanic?.Body == null || settle?.Body == null) { Console.Error.WriteLine("liquid-complete: ReInit, StartPanic, or SettleWaterAt not found; nothing written"); return 4; }
		const string reinitWrapper = @"public static void ReInit()
	{
		global::Terraria.PortDiag.LiquidBridge.StateSnapshot snapshot = global::Terraria.PortDiag.LiquidBridge.CaptureReInit();
		if (global::Terraria.PortDiag.LiquidBridge.TryLiveReInit(snapshot, ref wetCounter)) return;
		ReInitCSharp();
		global::Terraria.PortDiag.LiquidBridge.CompareReInit(snapshot, wetCounter);
	}";
		const string panicWrapper = @"public static void StartPanic()
	{
		global::Terraria.PortDiag.LiquidBridge.StateSnapshot snapshot = global::Terraria.PortDiag.LiquidBridge.CaptureStartPanic(wetCounter);
		if (global::Terraria.PortDiag.LiquidBridge.TryLiveStartPanic(snapshot, ref wetCounter)) { if (!snapshot.WasPanic) { GenVars.waterLine = Main.maxTilesY; if (Main.dedServ) Console.WriteLine(Language.GetTextValue(""Misc.ForceWaterSettling"")); } return; }
		StartPanicCSharp();
		global::Terraria.PortDiag.LiquidBridge.CompareStartPanic(snapshot, wetCounter);
	}";
		const string settleWrapper = @"private static void SettleWaterAt(int originX, int originY)
	{
		global::Terraria.PortDiag.LiquidBridge.QuickSnapshot snapshot = global::Terraria.PortDiag.LiquidBridge.CaptureQuickSettle(originX, originY);
		if (global::Terraria.PortDiag.LiquidBridge.TryLiveQuickSettle(snapshot)) return;
		SettleWaterAtCSharp(originX, originY);
		global::Terraria.PortDiag.LiquidBridge.CompareQuickSettle(snapshot);
	}";
		const string quickHelperText = @"internal static void LiquidBridgeQuickInteractions(int x, int y, int originalKind)
	{
		AttemptToMoveLava(x, y, originalKind == 1); AttemptToMoveHoney(x, y, originalKind == 2); AttemptToMoveShimmer(x, y, originalKind == 3); tilesIgnoreWater(ignoreSolids: false);
	}";
		int reinitAt = members.IndexOf(reinit); members = members.Replace(reinit, MakePrivate(reinit.WithIdentifier(SyntaxFactory.Identifier(reinit.Identifier.LeadingTrivia, "ReInitCSharp", reinit.Identifier.TrailingTrivia)))).Insert(reinitAt, SyntaxFactory.ParseMemberDeclaration(reinitWrapper).WithTriviaFrom(reinit));
		int panicAt = members.IndexOf(startPanic); members = members.Replace(startPanic, MakePrivate(startPanic.WithIdentifier(SyntaxFactory.Identifier(startPanic.Identifier.LeadingTrivia, "StartPanicCSharp", startPanic.Identifier.TrailingTrivia)))).Insert(panicAt, SyntaxFactory.ParseMemberDeclaration(panicWrapper).WithTriviaFrom(startPanic));
		int settleAt = members.IndexOf(settle); members = members.Replace(settle, MakePrivate(settle.WithIdentifier(SyntaxFactory.Identifier(settle.Identifier.LeadingTrivia, "SettleWaterAtCSharp", settle.Identifier.TrailingTrivia)))).Insert(settleAt, SyntaxFactory.ParseMemberDeclaration(settleWrapper).WithTriviaFrom(settle));
		members = members.Add(SyntaxFactory.ParseMemberDeclaration(quickHelperText));
		var liquidOutput = liquidRoot.ReplaceNode(liquidClass, liquidClass.WithMembers(members)).ToFullString();

		var bufferMembers = bufferClass.Members;
		foreach (string name in new[] { "AddBuffer", "DelBuffer" })
		{
			var method = bufferMembers.OfType<MethodDeclarationSyntax>().SingleOrDefault(m => m.Identifier.ValueText == name && m.ParameterList.Parameters.Count == (name == "AddBuffer" ? 2 : 1));
			if (method?.Body == null) { Console.Error.WriteLine("liquid-complete: " + name + " not found; nothing written"); return 4; }
			int at = bufferMembers.IndexOf(method);
			var body = MakePrivate(method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, name + "CSharp", method.Identifier.TrailingTrivia)));
			string args = name == "AddBuffer" ? "int x, int y" : "int l";
			string call = name == "AddBuffer" ? "AddBufferCSharp(x, y);" : "DelBufferCSharp(l);";
			var wrapper = SyntaxFactory.ParseMemberDeclaration("public static void " + name + "(" + args + ") { " + call + " }").WithTriviaFrom(method);
			bufferMembers = bufferMembers.Replace(method, body).Insert(at, wrapper);
		}
		var bufferOutput = bufferRoot.ReplaceNode(bufferClass, bufferClass.WithMembers(bufferMembers)).ToFullString();
		if (apply) { File.WriteAllText(liquidTree.FilePath, liquidOutput); File.WriteAllText(bufferTree.FilePath, bufferOutput); }
		Console.WriteLine("liquid-complete " + (apply ? "applied" : "would apply") + ": 2 edit(s) in 2 file(s)"); return 0;
	}

	private sealed class LiquidRandomCallRewriter : CSharpSyntaxRewriter
	{
		public override SyntaxNode VisitInvocationExpression(InvocationExpressionSyntax node)
		{
			node = (InvocationExpressionSyntax)base.VisitInvocationExpression(node);
			if (node.Expression.ToString() == "WorldGen.genRand.Next" && node.ArgumentList.Arguments.Count == 1 && node.ArgumentList.Arguments[0].Expression.ToString() == "30")
				return SyntaxFactory.InvocationExpression(SyntaxFactory.ParseExpression("Terraria.PortDiag.LiquidBridge.NextRoundUp30"), SyntaxFactory.ArgumentList()).WithTriviaFrom(node);
			return node;
		}
	}

	private static int RewriteUnifiedRandom(List<SyntaxTree> trees, Dictionary<string, string> texts, bool apply)
	{
		var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith("/Terraria/Utilities/UnifiedRandom.cs"));
		if (tree == null) { Console.Error.WriteLine("unified-random: expected exactly one Terraria/Utilities/UnifiedRandom.cs; nothing written"); return 4; }
		var original = texts[tree.FilePath];
		var root = tree.GetRoot();
		var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().SingleOrDefault(c => c.Identifier.ValueText == "UnifiedRandom");
		if (cls == null) { Console.Error.WriteLine("unified-random: UnifiedRandom class not found; nothing written"); return 4; }
		bool marker = original.Contains("UnifiedRandomBridge.Register(this, Seed)");
		bool renamed = cls.Members.OfType<MethodDeclarationSyntax>().Any(m => m.Identifier.ValueText.EndsWith("CSharp", StringComparison.Ordinal));
		if (marker)
		{
			if (!renamed) { Console.Error.WriteLine("unified-random: bridge marker exists without reference methods; refusing divergent transformation"); return 4; }
			Console.WriteLine("unified-random " + (apply ? "applied" : "would apply") + ": 0 edit(s) in 0 file(s)");
			return 0;
		}
		if (renamed) { Console.Error.WriteLine("unified-random: reference methods exist without bridge marker; refusing partial transformation"); return 4; }

		var methods = cls.Members.OfType<MethodDeclarationSyntax>().ToList();
		bool Exact(string name, int count) => methods.Count(m => m.Identifier.ValueText == name) == count;
		if (!Exact("SetSeed", 1) || !Exact("Sample", 1) || !Exact("InternalSample", 1) || !Exact("Peek", 1)
			|| !Exact("Next", 3) || !Exact("GetSampleForLargeRange", 1) || !Exact("NextDouble", 1) || !Exact("NextBytes", 1))
		{
			Console.Error.WriteLine("unified-random: method inventory differs from the reviewed class; nothing written"); return 4;
		}
		var seedCtor = cls.Members.OfType<ConstructorDeclarationSyntax>().SingleOrDefault(c => c.ParameterList.Parameters.Count == 1 && c.ParameterList.Parameters[0].Identifier.ValueText == "Seed");
		if (seedCtor == null || seedCtor.Body == null) { Console.Error.WriteLine("unified-random: seed constructor differs; nothing written"); return 4; }

		var rewrittenMembers = new List<MemberDeclarationSyntax>();
		foreach (var member in cls.Members)
		{
			if (member == seedCtor)
			{
				var body = SyntaxFactory.Block(
					SyntaxFactory.ParseStatement("SetSeedCSharp(Seed);"),
					SyntaxFactory.ParseStatement("global::Terraria.PortDiag.UnifiedRandomBridge.Register(this, Seed);"));
				rewrittenMembers.Add(seedCtor.WithBody(body).WithExpressionBody(null).WithSemicolonToken(default));
				continue;
			}
			if (member is MethodDeclarationSyntax method)
			{
				string newName = ReferenceName(method);
				if (newName != null)
				{
					method = (MethodDeclarationSyntax)new RngReferenceCallRewriter().Visit(method);
					method = method.WithIdentifier(SyntaxFactory.Identifier(method.Identifier.LeadingTrivia, newName, method.Identifier.TrailingTrivia));
					rewrittenMembers.Add(method);
					continue;
				}
			}
			rewrittenMembers.Add(member);
		}

		const string wrappers = @"
	public void SetSeed(int Seed) { SetSeedCSharp(Seed); global::Terraria.PortDiag.UnifiedRandomBridge.SetSeed(this, Seed); }
	protected double Sample() { double csharp = SampleCSharp(); return global::Terraria.PortDiag.UnifiedRandomBridge.NextDouble(this, csharp); }
	public int Peek() { int csharp = PeekCSharp(); return global::Terraria.PortDiag.UnifiedRandomBridge.Peek(this, csharp); }
	public int Next() { int csharp = NextCSharp(); return global::Terraria.PortDiag.UnifiedRandomBridge.Next(this, csharp); }
	public int Next(int minValue, int maxValue) { int csharp = NextRangeCSharp(minValue, maxValue); return global::Terraria.PortDiag.UnifiedRandomBridge.NextRange(this, minValue, maxValue, csharp); }
	public int Next(int maxValue) { int csharp = NextMaxCSharp(maxValue); return global::Terraria.PortDiag.UnifiedRandomBridge.NextMax(this, maxValue, csharp); }
	public double NextDouble() { double csharp = NextDoubleCSharp(); return global::Terraria.PortDiag.UnifiedRandomBridge.NextDouble(this, csharp); }
	public void NextBytes(byte[] buffer) { NextBytesCSharp(buffer); global::Terraria.PortDiag.UnifiedRandomBridge.NextBytes(this, buffer); }
";
		foreach (var wrapper in SyntaxFactory.ParseCompilationUnit("class C {" + wrappers + "}").DescendantNodes().OfType<ClassDeclarationSyntax>().Single().Members)
			rewrittenMembers.Add(wrapper.WithLeadingTrivia(SyntaxFactory.ElasticCarriageReturnLineFeed, SyntaxFactory.Tab));
		var newClass = cls.WithMembers(SyntaxFactory.List(rewrittenMembers));
		var output = root.ReplaceNode(cls, newClass).ToFullString();
		if (apply) File.WriteAllText(tree.FilePath, output);
		Console.WriteLine("unified-random " + (apply ? "applied" : "would apply") + ": 1 edit(s) in 1 file(s)");
		return 0;
	}

	private static string ReferenceName(MethodDeclarationSyntax method)
	{
		string name = method.Identifier.ValueText;
		if (name == "Next")
		{
			int n = method.ParameterList.Parameters.Count;
			return n == 0 ? "NextCSharp" : n == 1 ? "NextMaxCSharp" : n == 2 ? "NextRangeCSharp" : null;
		}
		if (name == "SetSeed" || name == "Sample" || name == "InternalSample" || name == "Peek"
			|| name == "GetSampleForLargeRange" || name == "NextDouble" || name == "NextBytes") return name + "CSharp";
		return null;
	}

	private sealed class RngReferenceCallRewriter : CSharpSyntaxRewriter
	{
		private static readonly HashSet<string> Names = new HashSet<string> { "Sample", "InternalSample", "GetSampleForLargeRange" };
		public override SyntaxNode VisitInvocationExpression(InvocationExpressionSyntax node)
		{
			node = (InvocationExpressionSyntax)base.VisitInvocationExpression(node);
			if (node.Expression is IdentifierNameSyntax id && Names.Contains(id.Identifier.ValueText))
				return node.WithExpression(id.WithIdentifier(SyntaxFactory.Identifier(id.Identifier.LeadingTrivia, id.Identifier.ValueText + "CSharp", id.Identifier.TrailingTrivia)));
			return node;
		}
	}

	private static bool IsBackingField(ClassDeclarationSyntax cls, FieldDeclarationSyntax decl)
	{
		return decl.Declaration.Variables.All(v =>
		{
			var name = v.Identifier.ValueText;
			return name.StartsWith("_") && cls.Members.OfType<PropertyDeclarationSyntax>()
				.Any(p => p.Identifier.ValueText == name.Substring(1) && p.ToString().Contains(name));
		});
	}

	private static string Rel(string p)
	{
		var i = p.IndexOf("/server/");
		return i >= 0 ? p.Substring(i + 1) : p;
	}

	private static string Indent(string text, int position)
	{
		int lineStart = position;
		while (lineStart > 0 && text[lineStart - 1] != '\n') lineStart--;
		int end = lineStart;
		while (end < text.Length && (text[end] == '\t' || text[end] == ' ')) end++;
		return text.Substring(lineStart, end - lineStart);
	}

	private static int Apply(List<(string file, int start, int length, string text)> edits, Dictionary<string, string> texts, bool apply, string stage)
	{
		var byFile = edits.GroupBy(e => e.file);
		// Refuse overlapping edits. Two edits on the same text corrupt the file silently; a failure here writes nothing.
		foreach (var g in byFile)
		{
			var ordered = g.OrderBy(e => e.start).ThenBy(e => e.length).ToList();
			for (int i = 1; i < ordered.Count; i++)
			{
				var prev = ordered[i - 1];
				var cur = ordered[i];
				if (prev.start + prev.length > cur.start)
				{
					Console.Error.WriteLine(stage + ": overlapping edits in " + g.Key + " at offsets " + prev.start + " and " + cur.start + "; nothing written");
					return 4;
				}
			}
		}
		int total = 0;
		foreach (var g in byFile)
		{
			var text = texts[g.Key];
			// Apply from the end so earlier offsets stay valid.
			foreach (var e in g.OrderByDescending(e => e.start))
			{
				text = text.Substring(0, e.start) + e.text + text.Substring(e.start + e.length);
			}
			total += g.Count();
			if (apply) File.WriteAllText(g.Key, text);
		}
		Console.WriteLine(stage + (apply ? " applied" : " would apply") + ": " + total + " edit(s) in " + byFile.Count() + " file(s)");
		// Names every edited file and counts the edits that are exactly a ManualEdits replacement in that file. The
		// lifecycle check compares this against the expected set: the server tree expects no edits, the pristine tree
		// expects exactly the one known manual edit. Pristine is a stock reference, not a rewrite target.
		foreach (var g in byFile)
		{
			int known = g.Count(e => ManualEdits.Any(me => g.Key.EndsWith(me.Item1) && e.text == me.Item3));
			Console.WriteLine("  file " + System.IO.Path.GetFileName(g.Key) + ": " + g.Count() + " edit(s), " + known + " known manual");
		}
		return 0;
	}

	private sealed class Site
	{
		public string Category;
		public string File;
		public int Line;
		public string Note;
		public int StmtStart;
		public int StmtLength;
		public string Replacement;
		public StatementSyntax Stmt;
		public ArgumentSyntax Arg;
		public string Receiver;
		public string Field;
	}

	private static Site ClassifyAccess(SimpleNameSyntax name, IFieldSymbol field)
	{
		var file = name.SyntaxTree.FilePath;
		var line = name.GetLocation().GetLineSpan().StartLinePosition.Line + 1;
		// The field-access expression: `recv.field` if the name is the Name of a member access, else the bare name.
		ExpressionSyntax access = name;
		if (name.Parent is MemberAccessExpressionSyntax ma && ma.Name == name) access = ma;
		var parent = access.Parent;

		// `field.Member` where the field is a struct: the member is the mutated part.
		if (parent is MemberAccessExpressionSyntax sub && sub.Expression == access && StructFieldNames.Contains(field.Name))
		{
			var member = sub.Parent;
			if (member is InvocationExpressionSyntax) return MakeSite("struct-method", file, line, field.Name + "." + sub.Name + "(...) on a struct field");
			var target = member as AssignmentExpressionSyntax;
			bool incdec = member is PrefixUnaryExpressionSyntax pu && (pu.IsKind(SyntaxKind.PreIncrementExpression) || pu.IsKind(SyntaxKind.PreDecrementExpression))
				|| member is PostfixUnaryExpressionSyntax po && (po.IsKind(SyntaxKind.PostIncrementExpression) || po.IsKind(SyntaxKind.PostDecrementExpression));
			if (target != null && target.Left == sub || incdec)
			{
				var stmt = member.Ancestors().OfType<ExpressionStatementSyntax>().FirstOrDefault();
				var direct = member.Parent is ExpressionStatementSyntax;
				if (!direct || stmt == null)
				{
					return MakeSite("struct-mutate-manual", file, line, field.Name + "." + sub.Name + " mutated in an expression or with a non-pure receiver");
				}
				bool simpleAssign = target != null && target.IsKind(SyntaxKind.SimpleAssignmentExpression);
				bool rhsOk = simpleAssign || incdec || (target != null && Pure(target.Right));
				if (!rhsOk) return MakeSite("struct-mutate-manual", file, line, field.Name + "." + sub.Name + " compound assignment with a right-hand side that has side effects");
				return StructMutation(access, sub, field, target, stmt, file, line);
			}
		}

		// A field passed by ref/out. Only the copy-in/copy-out form is accepted, and only for callees whose bodies were
		// checked (plans/15 decisions): they read the field only through the ref parameter, so a local copy written back
		// after the statement is exact. Anything else stays MANUAL.
		if (parent is ArgumentSyntax arg && arg.RefKindKeyword.Kind() != SyntaxKind.None)
		{
			var callee = CalleeName(arg);
			var stmt = arg.Ancestors().OfType<StatementSyntax>().FirstOrDefault();
			bool stmtOk = stmt is ExpressionStatementSyntax || stmt is LocalDeclarationStatementSyntax;
			stmtOk = stmtOk && (stmt.Parent is BlockSyntax || stmt.Parent is SwitchSectionSyntax);
			stmtOk = stmtOk && !stmt.DescendantTokens().Any(t => t.IsKind(SyntaxKind.ReturnKeyword) || t.IsKind(SyntaxKind.BreakKeyword) || t.IsKind(SyntaxKind.ContinueKeyword) || t.IsKind(SyntaxKind.ThrowKeyword) || t.IsKind(SyntaxKind.GotoKeyword) || t.IsKind(SyntaxKind.YieldKeyword));
			bool lambda = arg.Ancestors().Any(a => a is LambdaExpressionSyntax || a is AnonymousMethodExpressionSyntax);
			if (AllowedRefCallees.Contains(callee) && stmtOk && !lambda && PureReceiver(access))
			{
				var site = MakeSite("ref-out-copy", file, line, field.Name + " passed as " + arg.RefKindKeyword + " to " + callee);
				site.Stmt = stmt;
				site.Arg = arg;
				site.Receiver = access is MemberAccessExpressionSyntax rma ? RecvText(rma.Expression) : "this";
				site.Field = field.Name;
				return site;
			}
			return MakeSite("ref-out-manual", file, line, field.Name + " passed as " + arg.RefKindKeyword + " to " + callee + " (not allow-listed or not statement-level)");
		}
		if (parent is PrefixUnaryExpressionSyntax addr && addr.IsKind(SyntaxKind.AddressOfExpression))
		{
			return MakeSite("address-of", file, line, "&" + field.Name);
		}
		if (parent is AssignmentExpressionSyntax asg && asg.Left == access) return MakeSite("plain-assign", file, line, field.Name);
		if (parent is PrefixUnaryExpressionSyntax inc && (inc.IsKind(SyntaxKind.PreIncrementExpression) || inc.IsKind(SyntaxKind.PreDecrementExpression))) return MakeSite("plain-assign", file, line, field.Name);
		if (parent is PostfixUnaryExpressionSyntax inc2 && (inc2.IsKind(SyntaxKind.PostIncrementExpression) || inc2.IsKind(SyntaxKind.PostDecrementExpression))) return MakeSite("plain-assign", file, line, field.Name);
		return MakeSite("plain-read", file, line, field.Name);
	}

	private static Site MakeSite(string category, string file, int line, string note)
	{
		return new Site { Category = category, File = file, Line = line, Note = note };
	}

	private static Site StructMutation(ExpressionSyntax access, MemberAccessExpressionSyntax sub, IFieldSymbol field, AssignmentExpressionSyntax assign, StatementSyntax stmt, string file, int line)
	{
		var receiver = access is MemberAccessExpressionSyntax ma ? RecvText(ma.Expression) : "this";
		var member = sub.Name.Identifier.ValueText;
		string op;
		string rhs;
		if (assign != null)
		{
			op = assign.OperatorToken.ValueText;
			rhs = assign.Right.ToString();
		}
		else
		{
			var pu = sub.Parent;
			op = pu.IsKind(SyntaxKind.PreIncrementExpression) || pu.IsKind(SyntaxKind.PostIncrementExpression) ? "++" : "--";
			rhs = null;
		}
		var stmtNode = stmt;
		var lineStart = stmtNode.SpanStart;
		var text = stmtNode.SyntaxTree.GetText().ToString();
		string indent = Indent(text, lineStart);
		List<string> lines;
		if (assign != null && assign.IsKind(SyntaxKind.SimpleAssignmentExpression))
		{
			// Plain '=': the original evaluates the receiver, then the right-hand side, then stores into the field. So the
			// field is read after the right-hand side, and the same order is kept here.
			lines = new List<string>
			{
				"{",
				indent + "\tvar __rw_e = " + receiver + ";",
				indent + "\tvar __rw_v = " + rhs + ";",
				indent + "\tvar __rw_p = __rw_e." + field.Name + ";",
				indent + "\t__rw_p." + member + " = __rw_v;",
				indent + "\t__rw_e." + field.Name + " = __rw_p;",
				indent + "}",
			};
		}
		else
		{
			// Compound or ++/--: the original reads the member before the right-hand side, which must be pure (checked).
			lines = new List<string>
			{
				"{",
				indent + "\tvar __rw_e = " + receiver + ";",
				indent + "\tvar __rw_p = __rw_e." + field.Name + ";",
				indent + "\t__rw_p." + member + (rhs == null ? op + ";" : " " + op + " " + rhs + ";"),
				indent + "\t__rw_e." + field.Name + " = __rw_p;",
				indent + "}",
			};
		}
		return new Site
		{
			Category = "struct-mutate",
			File = file,
			Line = line,
			Note = receiver + "." + field.Name + "." + member + " " + op + (rhs != null ? " " + rhs : ""),
			StmtStart = stmtNode.SpanStart,
			StmtLength = stmtNode.Span.Length,
			Replacement = string.Join("\n", lines),
		};
	}

	// A receiver that evaluates the same way twice: names, this, member and element access over those.
	private static bool PureReceiver(ExpressionSyntax e)
	{
		if (e is MemberAccessExpressionSyntax ma) return PureReceiver(ma.Expression) || ma.Expression is IdentifierNameSyntax;
		if (e is ElementAccessExpressionSyntax ea) return PureReceiver(ea.Expression) && ea.ArgumentList.Arguments.All(a => Pure(a.Expression));
		if (e is ThisExpressionSyntax || e is BaseExpressionSyntax || e is IdentifierNameSyntax || e is LiteralExpressionSyntax) return true;
		return false;
	}

	// Calls that cannot write an entity field: RNG draws, pure math and helpers, and instance reads verified by body
	// (Entity.DirectionTo and DirectionFrom only read Center). Anything else is treated as impure.
	private static readonly string[] PureCallPrefixes =
	{
		"Main.rand.", "Math.", "MathF.", "MathHelper.", "Utils.", "Vector2.",
	};

	// Instance helpers verified by body (Entity.cs:205 and below): they read Center and write nothing.
	private static readonly string[] PureCallNames = { "DirectionTo", "DirectionFrom" };

	private static bool PureCall(InvocationExpressionSyntax inv)
	{
		var text = inv.Expression.ToString();
		return PureCallPrefixes.Any(p => text.StartsWith(p)) || PureCallNames.Contains(text);
	}

	// The receiver as the rewritten code spells it. `base` is the same object as `this`.
	private static string RecvText(ExpressionSyntax e)
	{
		return e is BaseExpressionSyntax ? "this" : e.ToString();
	}

	private static bool Pure(ExpressionSyntax e)
	{
		foreach (var n in e.DescendantNodesAndSelf())
		{
			if (n is InvocationExpressionSyntax inv && PureCall(inv)) continue;
			if (n is ObjectCreationExpressionSyntax vec && vec.Type.ToString() == "Vector2") continue;
			if (n is InvocationExpressionSyntax || n is AssignmentExpressionSyntax || n is ObjectCreationExpressionSyntax) return false;
			if (n is PrefixUnaryExpressionSyntax p && (p.IsKind(SyntaxKind.PreIncrementExpression) || p.IsKind(SyntaxKind.PreDecrementExpression))) return false;
			if (n is PostfixUnaryExpressionSyntax q && (q.IsKind(SyntaxKind.PostIncrementExpression) || q.IsKind(SyntaxKind.PostDecrementExpression))) return false;
		}
		return true;
	}
}
