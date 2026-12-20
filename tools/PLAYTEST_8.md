# Step 8 play test (UI and audio), script for the quiet machine

Written 2026-12-17 (plan 70, "8i parity checklist"). NOT RUN. Nothing here starts until the user says so.
Mark each box `[x]` pass, `[F]` fail (write the note beside it), `[-]` not possible yet (the tooling is missing).

## Read this first: what can be run today

- The native client (`rust/target/release/trs_client`, `rust/crates/trs_client/src/main.rs`) draws no UI. `main.rs`
  has no `trs_ui` call: no layer driver, no input loop, no feed. The only step 8 thing it runs is the audio harness
  (`TRS_AUDIO=1`): the TITLE SCREEN's music at 60 ticks a second, nothing else (plan 70, `## 8h9 status`).
- So every screen row in part C is `[-]` today. The tooling that is missing is named in each row. Do not try to
  work around it with the managed client: that client draws vanilla's own UI, not the port's.
- Vanilla reference for a side-by-side look: your own vanilla install (the your own vanilla install (retired in 10a.14: the managed client is gone; compare against your own vanilla install) managed client was retired in 10a.14).

## Saves rule

Use only temp copies. Never `~/.local/share/Terraria`, never write `~/.cache/ref-sandbox-1`.
`TRS_WORLD` opens a `.wld` read-only. Config for the volumes comes from a COPY:

```
T=$(mktemp -d /tmp/trs-playtest8.XXXXXX)
cp ~/.cache/ref-sandbox-1/config.json "$T/config.json"
```

Note: the sandbox world is dry (no water; memory "sandbox world is dry"), so water and liquid ambience cannot be
judged on it.

## A. Setup (all boxes before anything else)

- [ ] A1. Machine quiet: no game, oracle or build running. A speaker or headphones on the default output.
- [ ] A2. Build with audio: `cd rust && cargo build --release -p trs_client --features audio`
      (the default build has audio off; `TRS_AUDIO=1` on a default build prints "needs a build with `--features audio`").
- [ ] A3. Content: the Terraria install is found (`TRS_CONTENT=<install or Content folder>` if not; else run
      `rust/target/release/trs-extract-assets` once, its default copy is used). The music needs `Wave Bank.xwb`
      (about 496 MB) in `Content/Wave Bank.xwb`.
- [ ] A4. Start (audio only): `cd rust && TRS_AUDIO=1 TRS_CONFIG="$T/config.json" TRS_AUDIO_SEED=1 ./target/release/trs_client`
      Expect on stderr: `[audio] stream open (driver ..., decoder thread true)`. If `music is off: ...` appears, fail A4 and
      stop part B.

Env vars that exist for this client (from `main.rs`): `TRS_AUDIO`, `TRS_CONFIG`, `TRS_AUDIO_SEED`, `TRS_CONTENT`,
`TRS_WINDOW`, `TRS_WINDOW_MODE`, `TRS_EXIT_AFTER_SECS`, `TRS_WORLD`, `TRS_TIME`. No env var or script exists for
"open screen X" or "start in a world with the UI".

## B. Audio you can check today (title screen only)

- [ ] B1. The title music starts within a few seconds, is not distorted, has no clicks or gaps for 60 seconds.
- [ ] B2. Volume: edit `$T/config.json` (`VolumeMusic`, `VolumeSound`, `VolumeAmbient`, 0 to 1), restart: music at 0 is
      silent, at 0.5 is audibly quieter than at 1.
- [ ] B3. Focus loss: click another window. Music behaviour follows vanilla's rule (`SettingPlayWhenUnfocused`, default
      off: quiet while unfocused; back to normal on focus). Compare with the vanilla reference run if unsure.
- [ ] B4. Quit with Escape: no hang, no crash, exit code 0.
- [ ] B5. 10-minute soak: leave it running 10 minutes. No dropout, no growing CPU, no `[audio]` error line. Record
      the `contended_blocks` figure if it is printed (it is not printed today: `[-]` for the figure, the listening part counts).

## C. Screens (all `[-]` until a layer driver exists in `trs_client`)

Missing tooling for every row: a UI driver in `trs_client` (layer table run per frame, `trs_ui` inputs filled from the
snapshot and the input layer, out events turned into commands). Step 9 (input) and step 10 (game loop) own it; the
8i part 1 registries are the table it will run. Per screen, what to look at once the driver exists:

| # | Screen | Look at | Pass | Fail |
|---|---|---|---|---|
| C1 | Main menu (modes 0..., settings, credits, language) | title, buttons, hover, fade, version line, no Workshop or social row | [ ] | [ ] |
| C2 | Character select and creation | list, favourite, rename, delete, difficulty; creation tabs, hair, colours, name, create | [ ] | [ ] |
| C3 | World select and creation | list, size, mode, evil, seed, advanced options, secret seeds; Create goes through the C# host (step 15) | [ ] | [ ] |
| C4 | Settings and controls | in-game options, sliders, resolution; controls page (rebinding is step 9: not expected) | [ ] | [ ] |
| C5 | Bestiary | grid, filters, sort, search, an entry page | [ ] | [ ] |
| C6 | Map (minimap, full map, 3 zooms, 2 styles, pings, pylons) | icons, colours, reveal as you walk, `.map` save | [ ] | [ ] |
| C7 | Emotes | menu groups, pick plays a bubble (kind 20 sender needed) | [ ] | [ ] |
| C8 | Creative powers (Journey) | power strip, sliders, research and sacrifice (kinds 21, 22 senders needed) | [ ] | [ ] |
| C9 | Achievements | menu list, in-game popup (event feed needed) | [ ] | [ ] |
| C10 | Chat | open, type, tags and glyphs, item tag, scroll (send needs the chat sender: no kind exists) | [ ] | [ ] |
| C11 | Inventory, hotbar, coins, ammo | 59 slots, armour, loadouts, equipment pages, hotbar at three UI scales | [ ] | [ ] |
| C12 | Chests, banks, shops | open, move, loot all, deposit, buy, sell back, custom currency | [ ] | [ ] |
| C13 | Crafting | list, grid, pips, craft, reforge (kinds 11 and 12 senders needed) | [ ] | [ ] |
| C14 | NPC chat, signs, hair and dresser windows | text, buttons, portrait, price, hair picker, dresser save | [ ] | [ ] |
| C15 | Tooltips, mouse text, cursor, death screen | item lines (20 fixture items), buff tooltip, respawn skip | [ ] | [ ] |
| C16 | HUD bars and in-world layers | life, mana, breath, buffs, info accessories, builder toggles, health bars, ruler | [ ] | [ ] |
| C17 | Boss bars, popups, tips, UI dust | each boss bar, popup text, game tips | [ ] | [ ] |

For each row also tick: [ ] text readable and in the right font, [ ] no flicker, [ ] same look as the vanilla reference
run (your own vanilla install (retired in 10a.14: the managed client is gone; compare against your own vanilla install)), [ ] hover and click feedback sounds (needs the sound feed).

## D. Audio in game (all `[-]` until the effect queue and scene feeds exist, step 10)

Missing tooling: the effect queue to `effect_sounds`, the `MusicScene` and `AmbienceEnv` feeds, `SceneMetrics` inputs
that are not in the snapshot (plan 70 `## 8h close-out`, open item 1).

- [ ] D1. Sound effects: swing, hit, hurt, death, coin pickup, door, chest, menu click: each is heard once, at the
      right moment (a few tens of milliseconds late is the announced difference), no doubles.
- [ ] D2. Pan and distance: a sound to the left is heard on the left; far sounds are quieter.
- [ ] D3. Music per biome: forest day and night, desert, snow, jungle, ocean, underground, caverns, hallow, corruption,
      crimson, dungeon, underworld, space, mushroom, a boss, an invasion, the music box. Cross-fade between two biomes
      is smooth.
- [ ] D4. Ambience: wind, rain, thunder, birds, crickets, waterfalls, lava (water is absent on the sandbox world).
- [ ] D5. Voices: a crowded fight (more than 64 sounds) does not cut the important sounds; no clipping.
- [ ] D6. 10-minute soak in game: no dropout, no leak.
