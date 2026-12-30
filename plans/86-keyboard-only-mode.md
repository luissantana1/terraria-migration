# Plan 86: a mode for the keyboard alone

Status: plan, 2026-12-30. Nothing of it is built. The user is still planning; each step starts on the user's word.

**What it is for (user, 2026-12-30):** the whole game without a mouse. An option of its own, proposed as off by default: keyboard and mouse stay as they are.
It works like the editor Vim: modes that do not mix, and Escape goes back to normal. Labels with letters on the screen, as the browser extension Vimium C has them, show which key does what.

## For whoever takes this over

**State:** no code yet. Next is step 1, when the user says so. After each step write into the table at the end what is done and what the user said.
"(user)" marks what the user decided; "(proposed)" is only a suggestion and can change after trying.

**The round of each step (user):** change the code, make sure it compiles, tell the user in a few lines what is new and which keys to try; the user plays it in a Journey
world; fix until the user says it is fine; begin the next step only when told. **No extensive automatic tests, no rounds of pictures.** That holds for this plan.

**Building to try it (user: need not be optimized, only quick).** Builds all programs and starts them with the test saves:

```bash
cd rust && cargo build --features trs_client/audio && TRS_DATA=$HOME/.local/share/terraria-rs-test ./target/debug/terraria-rs
```

- Not `cargo run`: the game is a launcher (`terraria-rs`), a window (`trs_client`) and the rules (`trs_host`), and `cargo run` builds only the one it starts, so an old version would be tried.
- Not run yet as written here (2026-12-30). The folder `terraria-rs-test` is prepared by `quick-test.sh`, a script of the user's beside the repository, which builds and starts the
  optimized game in `rust/target/release`; leave that folder alone.
- If the game is so slow that the keys feel late: `CARGO_PROFILE_DEV_OPT_LEVEL=1` before `cargo build`.
- Without `TRS_DATA` it would play in the port's usual saves. Never write into Terraria's own (`~/.local/share/Terraria`).
- Commit and push only when the user says so, each time.

**Where to look** (searched 2026-12-30, nothing tried):

- `trs_client/src/input_harness.rs`: keys and controllers come in here each tick; `set_writing_text` is the start of Typing.
- `trs_input/src/pages_inventory.rs`, `pages_containers.rs` (chest, shop, reforge, housing), `pages_crafting.rs`, `pages_equipment.rs`: which slot is beside which, as in vanilla.
  They are registered with a `UiLinkNavigator` (`link_navigator.rs`, `update`). **The window seems never to make one:** only `trs_client/src/link_points.rs` knows it.
- `trs_client/src/inventory_layer.rs`, `slot_clicks.rs`, `click_router.rs`, `senders.rs`: the bag and chests as drawn, what a click does, what is sent to the rules. The highlight should go
  the same way as a click, so that nothing is decided twice.
- `trs_input/src/lock_on.rs`: lock-on, for step 9. `trs_input/src/presets_gen.rs`: vanilla's buttons of controllers.
- `trs_client/src/controls_client.rs`, `trs_ui/src/controls_screen*.rs`: Settings > Controls. `trs_game/src/quality.rs`: how the Quality of Life options are kept.

## Modes (settled by the user, 2026-12-30: these three)

| Mode | The keys | In | Out |
|---|---|---|---|
| Normal | key binds the player sets himself, alone or in combinations; one set for the world and one for windows | the start | in a window Escape closes it |
| Visual | labels on everything as in Vimium C; letters choose one | Space in a window (proposed) | a choice, or Escape to Normal |
| Typing | every key is text: chat, crafting's search, Magic Storage's search, names, signs | choosing a text field, or its key | Enter or Escape to Normal |

- **Every mode shows its keys (user):** nobody has to learn them or look them up in the settings. Normal shows the player's real key binds beside what they do;
  Visual's labels activate the element, as in Vimium C; Typing shows Enter and Escape.
- What Visual's activation does (proposed): a button or tab is pressed, a recipe chosen, an item slot does what F would. Selling, trashing and reforging only get the highlight.
- In the world only what fits the moment is shown (proposed): the key at the chest, door or townsperson that is near, a short line at the edge. Settings: all, few, none.
- One thing at a time (user): one area listens (bag, chest, crafting, equipment, talk, chat); the others are darker. No message can be written while crafting.
- The mode always stands on the screen. The world goes on meanwhile: a blow is shown clearly, and one key leads straight back to the world.
- Walking stops while a window is open (proposed, not decided).

## The screen fits the mode (user: labels must not break what is seen or how it works)

Only with this option on; without it every window stays as in vanilla. Proposed:

- Labels never cover an item's picture, its number, a price or a text. Normal's keys get room of their own: beside a button, or in the line at the bottom.
- Visual's labels may lie over a slot's corner, since they are there for a moment; the letters typed so far are marked, what does not fit goes away.
- What an item says (its tooltip) stands at a fixed place beside the window, not at a pointer that is not there, and never over the highlight or the labels.
- Long lists scroll with the highlight; only what is on the screen gets a label. A window that has no room becomes wider or gets pages, not smaller letters.
- The active area is bright with a frame, the others darker but readable. The mode is told by a word and a frame, not by color alone.
- Life, mana, buffs and the boss's life stay visible in every mode. The mouse pointer is hidden, and comes back when the mouse moves.
- Looked at by the user while playing, also once at the largest interface scale.

## Keys of Normal (proposed defaults; the player can change each)

- W A S D the highlight, Tab the next area, Q and R tabs, U and O the two mouse buttons.
- On the item: F the obvious action (equip, move, buy, craft), X trash, Shift+X favourite. Shift varies, Ctrl means all of the kind, holding repeats.
- On the window: V quick stack, B deposit all, G loot all, C sort. In the bag V stacks into chests nearby.
- Shop: F buys or sells. Goblin Tinkerer: F puts the item in, F again reforges, the price stands there. Crafting: F makes one, / searches.
- Favourites are never sold, trashed or deposited.

## Keys that stay held (user: to build a long bridge without touching the keyboard)

- One key (proposed: Caps Lock) keeps held what is held at that moment, any keys of the world: forward and use for a bridge, use alone for digging or fishing. The keys can then be let go.
- The aim stays where it is, seen from the character, so it moves along.
- A line on the screen says what is held. The same key, Escape or any of the held keys ends it.
- It ends by itself when the character is hit or the material is used up (user): it just stops, no pause of the game and no setting. A sound tells it.
- It also ends when a window or the chat opens, or at death, since the keys mean something else there (proposed).
- Only keys are held: the game's rules, reach and speed stay as they are.

## To try out, each a setting while playing

| Question | A | B |
|---|---|---|
| Labels of slots | row and column (B4) | letters (KJ) |
| After the choice of an item slot | the main action (user: labels activate) | only the highlight moves |
| Visual | closes after one choice | stays until Escape |
| Labels of quick keys | always | while a key is held |
| Walking with the highlight | W A S D | H J K L, as in Vim |

## Steps

The round of each step stands at the top. The mouse works beside it in every step. With the option off the game stays as before.

| Step | What is built | What the user tries | Good when |
|---|---|---|---|
| 1 | The option in Settings > Controls, kept; the word for the mode; the highlight in the bag: walk, pick up, place, take one, Escape | Put five items in other places without the mouse | the highlight is never lost, nothing is dropped by mistake |
| 2 | The chest: both areas, Tab, moving with F, the buttons reached by walking | Empty a chest and fill it again | the same as with the mouse, item by item |
| 3 | Quick keys with their labels, the line at the bottom, the place for tooltips | Quick stack, deposit all, loot all, sort, without having read the keys anywhere | nothing covered at 1280x720 and the largest scale |
| 4 | Visual: labels, letters, the variants of "To try out" as settings | One certain item out of a full chest, with each variant | the user chooses the variants; the others are removed |
| 5 | Typing: chat and the crafting search | A message and a search full of letters that are quick keys | no letter does anything but write |
| 6 | Shops, talk, Goblin Tinkerer | Buy, sell, reforge | no sale or reforge by mistake |
| 7 | Crafting, then equipment, Guide, housing, banks | Craft ten things, change the armor and a dye | every window without the mouse |
| 8 | The world: walking, aiming, use, hotbar, tile by tile | Build a small house, dig a tunnel | it feels good; else the aiming is tried anew |
| 9 | Lock-on and quick actions (heal, mana, mount) | Fight slimes at night, then a boss | |
| 10 | Keys that stay held | A bridge of 200 blocks from several stacks; be hit; run out | stops at once in both cases, never walks off the end |
| 11 | Changing the keys, a warning at a double one; titles, map, the menus outside the world | Change five keys | the labels show the new keys |
| 12 | A controller through the same highlight; windows of mods (Magic Storage) | | |

Before step 1: look at how far `trs_input`'s rules of the slots can be connected to the windows as they are. If much is missing, step 1 has the bag alone and says so.
Steps 1 to 4 decide whether the idea is good; 8 decides whether it works for the whole game. It can be moved forward if that question matters more.

| Step | Done | What the user said |
|---|---|---|
| | | |
