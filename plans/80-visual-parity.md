# 80 - Visual parity (planned 2026-12-26; nothing built yet)

**Goal:** the port shows what the original shows, for the same world, moment and actions, except where the user decided otherwise (`VALIDATION_RULES.md`).

**How the list was made:** the original's drawing order (`Main.DoDraw`, Main.cs 63055, and what it calls) went step by step against the client's code
(`trs_client/src/main.rs`, the interface's `mark_wired` list, `*-sweep-status.json`, the `unported` notes). "Seen" = shown by a picture pair on 2026-12-26
(`tools/capture/parity1.script`); all other rows come from reading the code and are confirmed by the pictures of their own step.

**Already equal, not repeated:** backgrounds at noon and night, sunrise and sunset colours, tiles, walls, paint, flames, tile dust, 692 of 696 NPC types and 1,106 of 1,135
projectile types (checked draw by draw, plan 69), dyes, most of the player, inventory, map, menus.

## Steps

Lines are a rough guess of new Rust, taken from the size of the original's code. Each step ends with a report and waits for the user's go.

| Step | What | Lines |
|---|---|---|
| **V-1** | **Missing everywhere in normal play.** Dropped items (seen: not drawn; `DrawItem`, 260 lines). Waterfalls and lavafalls (only their sound and light exist; `WaterfallManager.DrawWaterfall`, 660). Animated tiles stand still (`AnimateTiles`, 790), and liquids too. Which NPCs and projectiles are drawn behind tiles or over players (`CacheNPCDraws`, `CacheProjDraws`; now one fixed order) | 1,800 |
| **V-2** | **Bosses and events.** Moon Lord (396, 397, 398, 400; seen: not drawn) and his death. Wall of Flesh: body, ropes to the Hungry, tongue. Boss and event skies: built and checked in plan 69, but nothing switches them on (seen for the Moon Lord): pillars, Martians, blizzard, sandstorm, party, lanterns, slime rain, aurora | 1,000 |
| **V-3** | **The other projectiles and effects around players.** The 29 types without a checked draw (Last Prism, portal gun, Medusa head, charged blaster, vortex lightning, sandnados, rainbow phaseblades, minions 966, 1093, 1112, 1118 and others). Inferno rings, Paladin's Shield links, Potion of Return gates | 1,000 |
| **V-4** | **Tiles with their own draw.** Grass, vines, banners, chandeliers and plants moving in the wind and when walked through; pylon crystals, relics, void vault, Christmas tree, ropes behind platforms; Spelunker, Dangersense and Biome Sight colours; graveyard flames, sundial and moondial glow, tile 717's light | 1,500 |
| **V-5** | **Things put on furniture, and leashed critters.** Item frames, weapon racks, plates, display jars, mannequins, hat racks; kites and critters on anchors (the game runs them, the client never draws them) | 900 |
| **V-6** | **Particles.** The original's particle system and its 82 effects (`ParticleOrchestrator`, 3,840 lines): hit sparkles, Excalibur and Terra Blade flashes, shimmer, item transfer into chests, flies. The game already announces them; the client drops them. The largest step: may be split in two | 4,500 |
| **V-7** | **Water.** Waves and ripples (`WaterShaderData`, 470; the filter runs with empty images now), lava bubbles, the fade between water colours, per-corner colours (visible bands today), lava seen with the right accessory | 700 |
| **V-8** | **Player details.** The about 25 notes in `trs_present/src/player_*.rs`: wings 11, 38, 40, 44, 45, 47, 51; animated held items and glows (3476, 3779, 4049, 5670, 5671, 5462); mounts 50 and 54; balloons; held backpacks; heads of the special list | 700 |
| **V-9** | **Interface.** Drawn in `trs_ui` but not connected: rulers, building grid, smart cursor target, wire menu, radial menus, NPC markers. Texts with colours or glow per letter, Journey sliders and tooltips, emote window art, bestiary leftovers, player pictures in the character list, interact icon details (plan 72, round 10 "Still open") | 1,300 |
| **V-10** | **Sky and screen.** Sun flare and light on leaves, glow over the background, screen shake, the darkening and white-out of boss fights, stars in shimmer, first seconds of a world darker than the original | 800 |
| **V-11** | **Final comparison.** Every scene in `tools/capture/`, both programs, day and night, all biomes, one boss from start to end; remaining differences fixed in one go; then the packages for Linux and Windows are rebuilt | - |

Sum: about 14,000 lines. V-1 to V-3 come first because they are what a player notices at once. V-6 and V-7 stand alone; V-5 needs V-1's item draw.

## Rules for each step

1. **One read, one change, one build, one check** (user, 2026-12-25). Small differences found on the way are collected below and fixed in V-11.
2. **Check:** the step's scene as `tools/capture/parityN.script`, original and port side by side (two captures at once at most, about a minute), pictures compared by
   us before the user is asked; then the unit tests of the changed crates. Random things (clouds, sparks) are compared by kind and place, not by pixel.
3. **Code:** translated statement by statement from `pristine/`, in `trs_present` (what to draw) and `trs_client` (when). Random choices of the look never use the game's own
   random numbers (decision 2026-12-03).
4. **Speed:** time per frame before and after with `TRS_FRAME_CSV`; V-1, V-4 and V-6 can cost some.

## Needs the user's OK

- **A new message from the game to the client, for looks only** (no new snapshot version): what a dropped item's picture needs beyond its row, what is on furniture, leashed critters, particle effects,
  screen shake, which event is on. V-1 uses the first part if the item row is not enough; every later step adds its part and names it in its report.

**Left out unless the user wants them** (seldom used, about 6,800 lines of the original): photo mode (2,440), the credits (1,760), "background off" (1,050), the light modes Retro, White and Trippy (1,520).

## Differences found on the way

(none yet)
