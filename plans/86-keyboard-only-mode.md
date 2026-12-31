# Plan 86: a mode for the keyboard alone

Status, 2026-12-30: steps 1 and 2 are built and work (user). The jumps (F, letter, number), sending with Shift and all of step 3 are written; what the user has tried stands in the table at the end. Each step starts on the user's word.

**What it is for (user, 2026-12-30):** the whole game without a mouse. An option of its own, proposed as off by default: keyboard and mouse stay as they are.
It works like the editor Vim: modes that do not mix, and Escape goes back to normal. Labels with letters on the screen, as the browser extension Vimium C has them, show which key does what.

## For whoever takes this over

**State:** steps 1, 2 and 3 are written (`trs_client/src/keyboard_mode.rs`), not committed; parts of 6 and 8 too (shops, talk, F in the world). Next the user tries step 3, then step 4. After each step write into the table at the end what is done and what the user said.
"(user)" marks what the user decided; "(proposed)" is only a suggestion and can change after trying.

**The round of each step (user):** change the code, tell the user in a few lines what is new and which keys to try; the user plays it in a Journey
world; fix until the user says it is fine; begin the next step only when told. **No extensive automatic tests, no rounds of pictures.** That holds for this plan. Since step 2: only change the code; the user builds and tries it.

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
| Visual | labels on everything as in Vimium C; letters choose one | Space in a window (user); the letter of a row alone begins it too | a choice, or Escape to Normal |
| Typing | every key is text: chat, crafting's search, Magic Storage's search, names, signs | choosing a text field, or its key | Enter or Escape to Normal |

- **Every mode shows its keys (user):** nobody has to learn them or look them up in the settings. Normal shows the player's real key binds beside what they do;
  Visual's labels activate the element, as in Vimium C; Typing shows Enter and Escape.
- What Visual's activation does (proposed): a button or tab is pressed, a recipe chosen, an item slot does what I would. Selling, trashing and reforging only get the highlight.
- In the world only what fits the moment is shown (proposed): the key at the chest, door or townsperson that is near, a short line at the edge. Settings: all, few, none.
- One thing at a time (user): one area listens (bag, chest, crafting, equipment, talk, chat); the others are darker. No message can be written while crafting.
- Only VISUAL is told by a word, while the letters show (user, 2026-12-30; before, the mode always stood on the screen). The world goes on meanwhile: a blow is shown clearly, and one key leads straight back to the world.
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

- W A S D the highlight, Tab the next area, ~ (Shift+Tab until 2026-12-31) changes the hotbar and the row under it, also with the bag closed (user), Q and E tabs, G and O the two mouse buttons (G was U until 2026-12-30).
- Space shows the letters. The rows under the hotbar are A, S, D, F and count only after Space (user; H, J, K, L for a while): alone A, S, D walk and F does nothing. The hotbar is the numbers (user): 3 moves the highlight there, Shift+3 changes the items of that slot and the highlight, which stays. After Space, or a row, a number always changes the items: Space, F, 3. Only from or to a slot that cannot change (shop, trash, option) the highlight goes there. Q, E and in a chest or shop Z, X, C, V work without Space too. In the world F shows a letter on all in reach that can be used, and the letter uses it (user).
  To settle later: X (trash) and Q, E (tabs) are letters of rows now.
- On the item: I the obvious action (equip, move, buy, craft; it was F, then Space, until 2026-12-30), Alt+I favourite (user), Ctrl+I trash (user). U uses the item from where it lies (user). Shift varies, Ctrl means all of the kind, holding repeats.
- On the window: L loot all, B deposit all, K quick stack, R restock, T sort, N name (step 3; before: V, B, G, C, which are rows of slots now). In the bag K stacks into chests nearby.
- Shop: Tab to the shop, I buys one there (Shift+I ten), I sells the stack in the bag (user). Goblin Tinkerer: I puts the item in, I again reforges, the price stands there. Crafting: M opens and closes it, I makes one, Shift+I ten, / searches (user agreed). Q and E change its category. Tab goes through all menus (user), P to the equipment and back, G puts on and takes off there (user), Q and E change the page.
- Favourites are never sold, trashed or deposited.
- In the world as with a controller (user): U, H, J, K move the square up, left, down, right, one tile a press, held they go on; L is the left button there, whatever is in the hand, G the right one (user, 2026-12-31; before the other way round); both can stay held. ; changes what the four do (user; it was L), and a world begins with using the item (user, 2026-12-31): they move the cursor, or they use the item in the hand in their direction, as long as they are held; back to moving, the cursor is right in front of the character again. Who turns round by walking takes it to the other side (user). I locks on to the enemy that lies best in the direction of the square; again: another one there, or it lets go. With the smart cursor on the four keys are the stick, and W A S D aim too. E makes the four shoot the grappling hook in their direction, two together slanting, until E or ; is pressed (user). Healing, else on H, is on Z then. While the four use the item L heals and Z is the left button, but with something to build in the hand L places it and Z heals (user); mana, else on J, on X (proposed). In the bag G stays what it was.

## Keys that stay held (user: to build a long bridge without touching the keyboard)

- One key, Alt (user), keeps held what is held at that moment: walking, jumping, using the item: forward and use for a bridge, use alone for digging. (Not for fishing: a held button does not cast again.) The keys can then be let go.
- The aim stays where it is, seen from the character, so it moves along.
- A line on the screen says what is held. The same key, Escape or any of the held keys ends it.
- With something to build in the hand the walking waits at the edge until there is ground again, since one walks faster than one builds.
- It ends by itself when the character is hit or the material is used up (user): it just stops, no pause of the game and no setting. A sound tells it.
- It also ends when a window or the chat opens, or at death, since the keys mean something else there (proposed).
- Only keys are held: the game's rules, reach and speed stay as they are.

## To try out, each a setting while playing

| Question | A | B |
|---|---|---|
| Labels of slots | decided (user): row and column (A 3) | |
| After the choice of an item slot | decided (user): the items change places, the highlight stays | |
| Visual | closes after one choice (user: stays as it is for now) | |
| Labels of quick keys | always | while a key is held |
| Walking with the highlight | decided (user): W A S D | |

## Steps

The round of each step stands at the top. The mouse works beside it in every step. With the option off the game stays as before.

| Step | What is built | What the user tries | Good when |
|---|---|---|---|
| 1 | The option in Settings > Controls, kept; the word for the mode; the highlight in the bag: walk, pick up, place, take one, Escape (parts 1a to 1g below) | Put five items in other places without the mouse | the highlight is never lost, nothing is dropped by mistake |
| 2 | The chest: both areas, Tab, moving with F, the buttons reached by walking (parts 2a to 2f below) | Empty a chest and fill it again | the same as with the mouse, item by item |
| 3 | Quick keys with their labels, the line at the bottom, the place for tooltips | Quick stack, deposit all, loot all, sort, without having read the keys anywhere | nothing covered at 1280x720 and the largest scale |
| 4 | Visual: labels, letters, the variants of "To try out" as settings | One certain item out of a full chest, with each variant | the user chooses the variants; the others are removed |
| 5 | Typing: chat and the crafting search | A message and a search full of letters that are quick keys | no letter does anything but write |
| 6 | Shops, talk, Goblin Tinkerer | Buy, sell, reforge | no sale or reforge by mistake |
| 7 | Crafting, then equipment, Guide, housing, banks | Craft ten things, change the armor and a dye | every window without the mouse |
| 8 | The world: walking, aiming, use, hotbar, tile by tile | Build a small house, dig a tunnel | it feels good; else the aiming is tried anew |
| 9 | Lock-on and quick actions (heal, mana, mount) | Fight slimes at night, then a boss | |
| 10 | Keys that stay held | A bridge of 200 blocks from several stacks; be hit; run out | stops at once in both cases, never walks off the end |
| 11 | Changing the keys of this mode (the user wants it, later), a warning at a double one; titles, map, the menus outside the world | Change five keys | the labels show the new keys |
| 12 | A controller through the same highlight; windows of mods (Magic Storage) | | |

Before step 1: look at how far `trs_input`'s rules of the slots can be connected to the windows as they are. If much is missing, step 1 has the bag alone and says so.
Steps 1 to 4 decide whether the idea is good; 8 decides whether it works for the whole game. It can be moved forward if that question matters more.

## Step 1 in parts (proposed 2026-12-30; the user asked for them)

The bag alone: its 50 slots, then coins and ammunition. Each part goes through the round at the top. To try one: `quick-test.sh`, which now compiles only what changed.

| Part | What is built | What the user tries | Good when |
|---|---|---|---|
| 1a | The option "Keyboard only" in Settings > Controls, off at first and kept. While it is on, the word of the mode (NORMAL) stands on the screen when the bag is open | Switch it on, close the game, start it again; switch it off | it is remembered; off, everything is as before |
| 1b | The highlight: one slot has a bright frame, W A S D moves it, a held key repeats. The character does not walk while the bag is open, and the keys of the world (heal, buff, mount...) do nothing | Open the bag, go to all four corners, hold a direction, close, walk | the frame is always there and easy to see, no step is missed or doubled |
| 1c | What the item says (its tooltip) shows for the highlight, beside the bag | Read ten items | it never covers the bag or the frame |
| 1d | U picks up and puts down, as a left click: into an empty slot, on the same kind (they join), on another (they change places). What is carried is drawn at the highlight | Move five items, join two stacks, swap two | the same as with the mouse |
| 1e | O takes one, held it takes more, as a right click | Take 1, then about 20 from a stack of torches, and put them elsewhere | the number is easy to control |
| 1f | Escape: with something in the hand it goes back to the bag first, the next Escape closes. The bag opens again where the highlight was | Press Escape with an item in the hand, also with a full bag | nothing falls to the ground or is lost |
| 1g | Coins and ammunition beside the bag. The mouse and the keys take turns: what was used last leads | Put arrows and coins in their places; change to the mouse and back in the middle of it | the two never fight over the slot |

**Step 1 is done** when five items were put in other places without the mouse, nothing was lost, and the user says that it feels good.

- Order: 1a, 1b, then 1c or 1d; 1e and 1f need 1d; 1g is last. After 1d it can be judged whether the idea is worth going on.
- Not in step 1: trash, favourites, sort (step 3), chests (step 2), crafting and equipment (step 7). The trash slot cannot be reached until then, so nothing is lost by mistake.
- To decide before 1b: walking stops while the bag is open (proposed: yes). At the edge of the bag the highlight comes out on the other side (user, 2026-12-30).
- To decide before 1d: U and O for the two mouse buttons, or F and G beside W A S D for the left hand alone. It can be tried both ways.

Where in the code (read, nothing tried):

- `trs_client/src/main.rs`, "The slot under the mouse": `over` (context, slot, item) is what the pointer is on. With the option on it comes from the highlight. After it `slot_clicks::cursor` and
  `clicks` work as they are: 1d and 1e only give them other `Buttons`, and nothing new is sent to the game. `pointed` comes from it too, so Hotbar Swap's number keys work on the highlight.
- The tooltip (1c) comes from `grid_hover`, a few lines above, which asks for the mouse itself: it has to ask for the highlight as well. Where it is drawn follows the mouse today.
- Walking (1b): the words of `input_harness.rs` (`last_words`) are sent on in `main.rs` through `input_send::build_input`; there the directions and quick keys are left out while the bag is open.
- Escape (1f): `escape_rule.rs` decides what the window closes itself; the bag is closed by the game, so an item in the hand has to be put back before the key is passed on.
- Which slot is beside which: for the bag the numbers are enough (10 in a row), as in `trs_input/src/pages_inventory.rs`. Its `UiLinkNavigator` is not needed before step 2.

## Step 2 in parts (proposed 2026-12-30)

The chest, and what has the same window: piggy bank, safe, Defender's Forge, Void Vault.

| Part | What is built | What the user tries | Good when |
|---|---|---|---|
| 2a | F in the world opens the nearest chest within reach; it gets a mark, so that it is known which one. Escape closes it | Stand between two chests, open one, then the other | the one that opens is the marked one |
| 2b | The highlight goes on into the chest: down from the last row of the bag, up again. Tab jumps between bag and chest, each keeps its place. The other area is darker | Walk and jump between both, read items in the chest | it is always clear where one is |
| 2c | U and O in the chest as in the bag. Escape puts what is in the hand back where it came from, also into the chest | Put items by hand from one to the other, a part of a stack too | the same as with the mouse |
| 2d | F moves the whole stack to the other side at once | Empty a chest and fill it again, F and walking only | quick, and nothing goes to a wrong place |
| 2e | The chest's buttons (Loot All, Deposit All, Quick Stack, Restock, Sort): right of the chest's last column, W and S between them, F or U presses | Press each once | the highlighted button is easy to see |
| 2f | Chests with more than 4 rows (mods) scroll with the highlight; a chest that closes by itself (walking off, broken, somebody else) leaves the highlight in the bag | Break or leave a chest while it is open | the highlight is never lost |

**Step 2 is done** when a chest was emptied and filled again without the mouse, nothing was lost, and the user says that it feels good.

- Order: 2a, 2b, 2c, 2d, 2e, 2f. 2a stands alone; 2c, 2d and 2e need 2b.
- Not in step 2: quick keys for the buttons (V, B, G, C) and their labels (step 3), renaming a chest (step 5, it needs Typing; its button is passed over), shops (step 6), doors and townspeople with F (step 8).
- To decide before 2a: F opens the nearest chest (proposed), or the one the character looks at.
- To decide before 2d: F leaves favourites where they are (proposed), as the plan says for depositing.

Where in the code (read, nothing tried):

- **F is a left click with Shift** (`slot_clicks`, `SLOT_KEYS`): with a chest open the game moves the item to the other side by itself. **Only while a chest is open:** without one, Shift and
  click can throw the item into the trash. The client has to check that before it sends anything.
- `keyboard_mode.rs`: today a slot is a number from 0 to 57 of the bag. It becomes an area and a number; `place`, `step`, `follow`, `taken_from` and `put_back` go with it. `put_back` knows
  only the bag: something taken from a chest would now go into the bag.
- The chest's slots are 10 by 4 (`chest_slot_origin` in `trs_ui/src/inworld.rs`), and the pointer on the highlight gives hovering, clicks and buttons the old way, as in step 1.
  The buttons lie at x 506, 26 apart (`draw_chest_button`). Which is beside which: `chest_page` in `trs_input/src/pages_containers.rs`; copied by hand, the navigator is still not needed.
- More than 4 rows: `ChestUiState::starting_row`.
- 2a is the only part that is new in kind: the game opens what the pointer is on. Proposed: the client finds the chest among the tiles it has, puts the aim (`last_aim`) on it and sends the use key
  (`IN_USE_TILE`) for one press. The game's own rules decide about reach, locks and who has it open. The same way can serve doors and townspeople later.

## Step 3 in parts (proposed 2026-12-30)

Quick keys for the options of the chest (user: Loot All, Deposit All, Quick Stack, Restock, Sort Items, Rename), then for the bag, each with its key on the screen.

| Option | Key | Why |
|---|---|---|
| Loot All | L | Loot |
| Deposit All | B | from the Bag; D walks |
| Quick Stack | K | stacK; Q and S are taken |
| Restock | R | Restock |
| Sort Items | T | sorT; S walks |
| Rename | N | Name |

The key works alone, and also after F: the same letter both times, so there is one thing to learn. None of the six is a row of slots (A S D F G Z X C V Q E) or a key of Normal.

| Part | What is built | What the user tries | Good when |
|---|---|---|---|
| 3a | The keys L, B, K, R, T press the chest's options from anywhere in the window; the highlight stays where it is | Press each once, from the bag and from the chest | the same as with the mouse, nothing is pressed twice |
| 3b | The letter of each option in a small box beside it, always there; after F the boxes are bright with the others, and the letter presses the option | Press F, then L; read the letters without knowing them | the text of the options is not covered, it is clear which letter belongs to what |
| 3c | N renames: the text field opens and every key is text; Enter keeps the name, Escape gives it up. The word is TYPING meanwhile. Brought forward from step 5, for the field is there already | Name a chest "ABCDEF 123", then press L | no letter of the name does anything but write |
| 3d | The bag without a chest: K stacks into chests nearby, T sorts the bag. With a chest open T sorts the chest and Shift+T the bag. The letters stand at the two buttons | Sort the bag, stack into two chests | favourites and the hotbar stay as with the mouse |
| 3e | Ctrl+I puts the item into the trash (user; written); Alt+I makes it a favourite or takes that away (user; written). A favourite is never trashed | Trash one item, get it back out with the mouse, try it with a favourite | nothing is lost by mistake |
| 3f | A line at the bottom with the keys that fit the moment: other ones in the bag, in the chest, with something in the hand and after F | Do everything without reading this plan | short, read at a glance |
| 3g | Room: the text about the item, the line and all letters at 1280x720 and the largest interface scale. The letters of the bag no longer cover the two small icons at the left, the 0 of the chest not the trash | Look at all of it at the largest scale | nothing covers anything |

**Step 3 is done** when every option of the chest was used by its key without having read the keys anywhere, and the user says that it feels good.

- Order: 3a, 3b, 3c, 3d, 3e, 3f, 3g. 3a to 3c are what the user asked for and can be tried in one go; 3f needs the others.
- To decide before 3a: whether Loot All and Deposit All go at once (proposed, as with the mouse), or ask for the key a second time.
- To decide before 3f: the line always (proposed), or only for the first seconds.
- Not in step 3: changing the keys (step 11). So that this is easy later, all keys stay together at the top of `keyboard_mode.rs`.

Where in the code (read, nothing tried):

- The options are 0 to 5 in `chest_button` (`trs_ui/src/inworld.rs`), at x 506, 26 apart. A press today: the pointer lies on the option and `buttons()` gives a click. For 3a the pointer goes there for one frame
  and comes back; the highlight itself does not move. The option needs the pointer over it, so the text about an item must not flicker in that frame.
- Between the last column of the chest and the options are about 16 points: the box of a letter is 18 wide, so for 3b it goes to the right of the text (`chest_button_width`) or is made smaller.
- 3b: `choose` and `draw_labels` have the letters of the rows; the options come in there.
- 3c: `inv_state.chest.rename`, `GameText::rename_click`; `writing` in `main.rs` already counts the field, and Escape is already kept for it. A bank has no Rename.
- 3d: stacking nearby is the command 26 (`QuickStackAllChests`), sorting the bag 9 (`sort_inventory`). 3e: `slot_clicks`, `cursor_override` 6 is the trash, 3 the favourite; to be checked first.

## Done

| Step | Done | What the user said |
|---|---|---|
| 1a | Built 2026-12-30: "Keyboard Only" on the Controls page, a group of its own under the keys; off at first, kept in `Mods/settings.txt`; the word NORMAL over the open bag | "it worked fine" |
| 1b | Built 2026-12-30: `trs_client/src/keyboard_mode.rs`; the highlight moves with the keys set for walking, stays at the edge and keeps its place; the character stands still and the quick keys rest while the bag is open | "it worked fine" |
| 1c | Built 2026-12-30: the text about the item stands at the right of the bag (under it in a window narrower than 1100 points); the pointer is not drawn while the keys lead | "it worked fine" |
| 1d, 1e | Built 2026-12-30: U and O are the two mouse buttons: while the keys lead, the pointer of the interface lies on the highlight, so every click goes the old way. Shift and Ctrl do nothing with them yet (no trash by mistake) | "it worked fine" |
| 1f | Built 2026-12-30: Escape puts what is in the hand back (its slot, its kind, an empty slot); without room the bag stays open and says NO ROOM | "it worked fine" |
| 1g | Built 2026-12-30: right of the bag the coins, then the ammunition; the mouse leads when it moves, and the highlight goes with it | "it worked fine" |
| 2a | Built 2026-12-30: F opens the nearest chest, dresser or bank in reach (5 tiles to the side, 4 up and down); it has a frame and an F over it. The client aims at it and holds the use key for 0.1 s | "it worked great" |
| 2b, 2c | Built 2026-12-30: the highlight goes on into the chest (S from the last row) and starts there when one opens; Tab changes sides; U, O and Escape as in the bag; the other side is darker | "it worked great" |
| 2d, 2e | Built 2026-12-30: F sends a stack to the other side, only while a chest is open and only when the pointer of the game would show a move (so never into the trash, and favourites stay); F or U presses the chest's buttons | "it worked great" |
| 2f | Built 2026-12-30: more than 4 rows scroll (tested without the game only); a chest that closes leaves the highlight in the bag | "it worked great" |
| 2, wishes | 2026-12-30: the slot with the highlight is filled yellow as the chosen one of the hotbar (user); closing the bag on a hotbar slot chooses it (user) | "it worked great" |
| Jumps (user asked for a quick way) | Written 2026-12-30, **not compiled or tested by Claude (user builds)**: Shift and a number go to that hotbar slot from anywhere; F (first Space, changed by the user), a letter for the row and a number for the column go to any slot (bag A S D F G, chest Z X C V, coins Q, ammunition E), the word is VISUAL meanwhile. A first small version of step 4 | not tried yet |
| 3a, 3b, 3c | Written 2026-12-30, **not compiled or tested by Claude**: L, B, K, R, T, N press the chest's options (one frame of the pointer on the option), alone or after F; the letters stand right of the text, white, yellow after F; N opens the name's field, the word is TYPING, a bank has none | not tried yet |
| Sending from Visual (user asked) | Written 2026-12-30, **not compiled or tested by Claude**: after F and a row, Shift and a number send that stack to the other side; the letters stay, so several go one after the other | not tried yet |
| Hotbar and bag (user asked) | Written 2026-12-30, **not compiled or tested by Claude**: without a chest Space, and Shift and a number after F and a row, send an item from the hotbar to the rest of the bag or back (command 34, `quality::other_side`): onto its kind first, then into the first empty slot, else it stays; favourites keep their mark | not tried yet |
| Rules changed (user) | Written 2026-12-30, **not compiled or tested by Claude**: over an empty slot (bag, chest) a number brings the item of that hotbar slot (command 35, `quality::hotbar_here`); after F the hotbar has no letter any more (S D F G), Shift and a number go there also then; NORMAL and TYPING are gone, only VISUAL shows, and NO ROOM as a warning | not tried yet |
| Letter and number alone (user) | Written 2026-12-30, **not compiled or tested by Claude**: G, 1 goes there without another key before (nothing shows meanwhile, and the letter waits 1.5 s for its number); Space shows all the letters instead of F; sending the item under the highlight went from Space to I (Claude's choice, for Space was taken) | not tried yet |
| A S D F (user) | Written 2026-12-30, **not compiled or tested by Claude**: the four rows under the hotbar are A, S, D, F (before S, D, F, G); after Space a number alone goes to the hotbar | not tried yet |
| Numbers (user) | Written 2026-12-30, **not compiled or tested by Claude**: a number alone goes to that hotbar slot; Shift and a number change its item with the one under the highlight, empty or not, with Hotbar Swap on or off (command 35); after a row's letter Shift and a number still send | not tried yet |
| Shift is exchange (user) | Written 2026-12-30, **not compiled or tested by Claude**: also after a row's letter Shift and a number exchange: the item under the highlight and the one there (command 35 takes any two slots now, `quality::exchange`). Sending to the other side is I alone | not tried yet |
| Letters in the world (user) | Written 2026-12-30, **not compiled or tested by Claude**: F puts a letter on chests, banks, doors, stations, beds, signs, levers and townspeople in reach, the nearest gets F; the letter uses it (tile: aim and use key for 0.1 s; person: command 14). The character stands still while they show; Escape or another key ends it. The yellow frame on the nearest chest is gone. A first part of step 8 | not tried yet |
| Letters on the options of a talk (user) | Written 2026-12-30, **not compiled or tested by Claude**: while someone is spoken to or a sign is read, F puts the letters before the options (Close, Help, Shop...) in their order, and the letter presses the option. A first part of step 6 | not tried yet |
| Shops (user) | Written 2026-12-30, **not compiled or tested by Claude**: Tab goes to the shop and back, I buys one there (Shift+I ten) straight into the bag and sells the stack in the bag; no favourites, no coins; Escape closes. The square begins in the bag. Command 36 | not tried yet |
| F shows the letters in the bag too | Written and taken back 2026-12-30 (user): in the bag, a chest and a shop only Space shows the letters, F does nothing there | |
| Rows A, S, D, F only after Space (user) | Written 2026-12-30, **not compiled or tested by Claude**: H, J, K, L were there for a while; Loot All is L and Quick Stack K again; the square does not walk while the letters show | not tried yet |
| Rolling over at the edges (user) | Written 2026-12-30, **not compiled or tested by Claude**: a new press at an edge goes to the other end of the row (with coins, ammunition and options; the hotbar by itself) or of the column (bag and chest together); a held key stops at the edge | not tried yet |
| Alt+I marks a favourite (user) | Written 2026-12-30, **not compiled or tested by Claude**: the item under the highlight in the bag (also with a chest or shop open), a second time takes the mark away; command 2. The first half of 3e | not tried yet |
| Ctrl+I puts into the trash (user) | Written 2026-12-30, **not compiled or tested by Claude**: only what is in the bag, never a favourite, nothing while a shop is open; command 5. With Alt+I that is 3e. | not tried yet |
| The trash slot (user) | Written 2026-12-30, **not compiled or tested by Claude**: the highlight goes there from the last slot of the bag, or of the chest or shop, with down (or from the last slot of the hotbar with up); I takes the item back into the bag | not tried yet |
| 3d | Written 2026-12-30, **not compiled or tested by Claude**: without a chest K stacks into the chests nearby and T sorts the bag; with a chest Shift+T sorts the bag; in a shop neither. The two letters stand together at the right of the two buttons, there is no room beside each | not tried yet |
| 3f | Written 2026-12-30, **not compiled or tested by Claude**: the line at the bottom, always there while the keys lead (`KeyboardMode::line`), other keys in the bag, chest, shop, trash, with an item in the hand, with the letters and while a name is written; more rows on a narrow screen. English only | not tried yet |
| 3g | Written 2026-12-30 **from the numbers alone, nobody has looked at it**: 1280x720 at the largest scale is 1066x600 points; the letters of the rows stand in the corner of the first slot, the 0 of the chest left of the trash, the text about an item right of the bag from 1000 points on | not looked at yet |
| 4 | Decided by the user 2026-12-30, no settings: a number, alone or after a row, changes the items without Shift, the highlight stays; Visual stays as it is. Written, **not compiled or tested by Claude** | not tried yet |
| Quick use (user) | Written 2026-12-30, **not compiled or tested by Claude**: U, first G (command 37, `quality::use_from`) puts on what is worn, opens bags, and uses once from the bag what needs no aiming (potions, food, boss items, crystals, mirrors); the hotbar's slot is the chosen one again after it. No weapons, tools, blocks, bombs. From a chest only putting on | not tried yet |
| Shift and U (user) | Written 2026-12-30, **not compiled or tested by Claude**: Shift and a number, also after a row, move the highlight there; U uses, I interacts, so the left mouse button went from U to G | not tried yet |
| Numbers, after trying (user) | Written 2026-12-30, **not compiled or tested by Claude**: a number alone moves the highlight to the hotbar, Shift and a number change the items, after Space or a row a number changes them. This stands instead of what the rows above say | not tried yet |
| Shift+Tab (user) | Written 2026-12-30, **not compiled or tested by Claude**: the hotbar and the first row of the bag change places (command 38, `quality::turn_rows`), with the bag open or closed; the map does not get that Tab. Only in this mode; nothing while an item is in use or in the hand | not tried yet |
| 7a to 7c | Written 2026-12-30, **not compiled or tested by Claude**: M opens and closes the crafting window over the bag; W A S D walk on the recipes, which scroll, and the one under the highlight is the chosen one; I makes one, Shift+I up to ten, straight into the bag (command 39, `quality::make`; the game's quick craft refuses what does not stack); / searches anew, Enter goes back; Escape closes the window before the bag. The small list at the left is the mouse's | not tried yet |
| 7d, 7e | Written 2026-12-30, **not compiled or tested by Claude**: Q and E on the recipes change the category (between the last and the first: all); after Space every recipe that shows has a letter of its own, the last ones two when there are more than 26, and the highlight goes there (user), nothing is made | not tried yet |
| Equipment | Written 2026-12-30, **not compiled or tested by Claude**: P goes to what is worn and back (Tab too, see below); W A S D walk there; G takes off into the bag, or puts on what is in the hand; in the bag G puts on what can be worn, so one key does both (user), and Shift+G takes it into the hand; U and I take off too; the slot is yellow as in the bag (user); Space gives every slot a letter, and the tab of the equipment P, also from the bag (user); O on a vanity slot swaps; Q and E change between armor and pets, mounts, hook. Not yet: the eyes that hide an accessory, the loadouts | not tried yet |
| 7f | The Guide works with what is there (user, 2026-12-30) | tried by the user |
| 6, reforging | Written 2026-12-30, **not compiled or tested by Claude**: with the tinkerer's window open I in the bag puts the item in and the highlight goes there; I there reforges, once for each press (the click of the button, with its price); G or U takes it out, and the highlight goes back | not tried yet |
| Housing | Written 2026-12-30, **not compiled or tested by Claude**: on the page of the houses I (or G) lets an NPC move into the room where the player stands, on the first head it asks whether the room is good, O moves out; after Space every head has a letter, and the icon of the page H | not tried yet |
| Tab (user) | Tab goes through the menus: the bag, the window that is open, the armor, the equipment, the houses, the bag. P goes from the bag to what is worn and straight back. **Not compiled or tested by Claude** | not tried yet |
| 8a to 8c | Written 2026-12-30, **not compiled or tested by Claude**: `trs_client/src/keyboard_aim.rs`. The square is kept as tiles from the character, so it goes along; W A S D walk meanwhile. The pointer lies on the square (names and marks show there) and is not drawn; the mouse aims again when it moves or is pressed. G and O are `IN_USE_ITEM` and `IN_USE_TILE`, a short press lasts 0.05 s. The game tells the reach with the item in the hand (two bytes in `looks::own`), also with Journey's far placement. With the smart cursor on the game still picks the tile itself. Bows and staffs only aim as far as the reach, until step 9 | not tried yet |
| 8 and 9 as with a controller (user) | Written 2026-12-30, **not compiled or tested by Claude**; takes the place of the arrow keys and X of 8a to 8c. The square goes 10 tiles further with what shoots, a held key as fast as the block is placed. Lock-on: command 40 asks the game, which tells the enemies in kind 0x98 (`looks::targets`: vanilla's choice, the aim ahead, the height for what falls, what is in the way); the client chooses (`keyboard_aim::best`). Of a worm any part can be the target, not only its head. The own shot does not take the square to the other side. Keys of mods on these letters still work beside | not tried yet |
| The game's cursors (user) | Written 2026-12-30, **not compiled or tested by Claude**: no yellow square; the cursor of a controller (`GamepadCursor`, `Cursor_15`, with the smart cursor `Cursor_13`, which fades while no key is pressed), and around the locked enemy the turning marks of `LockOn_Cursor` (`world_marks::draw_lock`) | not tried yet |
| L, two modes (user) | Written 2026-12-30, **not compiled or tested by Claude**: while the four keys use the item the smart cursor and its placing of blocks are on, so that the game finds the tile in that direction (`Aim::smart_key` holds or presses its key and puts it back as it was). With an enemy locked on they use it on that one | not tried yet |
| 10, keys that stay held (user: on Alt) | Written 2026-12-30, **not compiled or tested by Claude**: `keyboard_aim::Hold`. Ends with Alt, Escape, one of its own keys, a loss of life (poison too), another item in the hand or none, the bag, a page, the chat, death, another window, and when he is suddenly elsewhere. `footing` looks as far ahead as he needs to stop | not tried yet |
| Quick recall (user) | Written 2026-12-30, **not compiled or tested by Claude**: a key of Quality of Life, V at first, under the quick actions of the Controls page, with and without this mode. Magic Mirror, Ice Mirror, Cell Phone, Shellphone (Home), then a potion of recall or of return, from the bag (`quality::quick_recall`). Who uses something stops first | not tried yet |
| G places blocks in the use mode (user: none were placed there) | Written 2026-12-30, **not compiled or tested by Claude**. Why: the smart cursor gives up when the tile it points at is filled, as it is with the ground below or a wall beside. For blocks and platforms `keyboard_aim::spots` finds the tile now, for G (ahead, or where a direction is held) and for the four keys: a gap in the floor, else a wall in front (not while walking that way), under the feet, at the ceiling. Torches, walls and seeds still go by the smart cursor; furniture is placed best in the move mode | not tried yet |
| G as a normal key (user) | Written 2026-12-30, **not compiled or tested by Claude**: it places where the cursor is while the four keys move that, too; with something to build in the hand only, else it heals | not tried yet |
| G is the left button while the cursor is moved (user) | Written 2026-12-30, **not compiled or tested by Claude**: with every item (`Aim::heals`); Z heals then | not tried yet |
| Effects are taken away (user) | Written 2026-12-31, **not compiled or tested by Claude**. In both modes: the right click on an icon under the hotbar, as in vanilla (command 41, `quality::remove_buff`), for summons, pets, mounts and potions, not for harmful ones. In this mode: Shift+F shows a letter on each icon, the letter takes it away (Space jumps there, and Alt keeps keys held). In the list on the equipment page of the bag it is not built, as that list itself is not | not tried yet |
| The use mode without the smart cursor (user) | Written 2026-12-31, **not compiled or tested by Claude**: L no longer switches the smart cursor on. When it is off, a direction uses the item on the nearest tile there that the item is for (`keyboard_aim::nearest`): to the side in all rows he is in, up and down in his columns, two keys together slanting; without one the tile beside him. Blocks and platforms go on with `spots`, what shoots is only aimed. When it is on, the game finds the tile as before. A short press keeps its direction until it is over | works for placing and for the pickaxe (user, 2026-12-31) |
| Block swap in the use mode (user) | Written 2026-12-31, **not compiled or tested by Claude**: with block swap on in the builder toggles and a pickaxe in the bag, a direction changes the block he touches there for the one in the hand (`keyboard_aim::Swap`); a gap in the floor comes first, a wall is built only when nothing is left to change. Walls change too, without the smart cursor. Not while keys are kept held (Alt) that walk. Torches, chests and the like: move mode | works without the smart cursor (user, 2026-12-31) |
| Block swap with the smart cursor on (user) | Written 2026-12-31, **not compiled or tested by Claude**: the smart cursor took another tile or none. The client says when its keys found the tile (`REQ_OWN_TILE`), and the host keeps the smart cursor off as long (`Host::own_tile`); for blocks, platforms and walls in the use mode | not tried yet |
| L right button, ; the two modes, E the hook (user) | Written 2026-12-31, **not compiled or tested by Claude**: O is free in the world; in the bag O stays the right button. The hook flies 0.05 s after the first key, so that a second one gives a slanting direction (`Aim::shoot`); jumping lets go of it as always. A line at the bottom says that the hook is on | not tried yet |
| I from the hotbar goes to the last free slot of the bag, not the first (user) | Written 2026-12-31, **not compiled or tested by Claude** (`quality::other_side`); stacks of its kind first, and to the hotbar still the first free one | not tried yet |
| Letters on the categories of the recipes (user: Space showed none there) | Written 2026-12-31, **not compiled or tested by Claude**: after Space the recipes have the 15 letters of the left hand (then two each), the 11 categories those of the right: H J K L U I O P N M Y; the same again shows all recipes. Q and E go on as before | not tried yet |
| Shift in the use mode: the nearest block, with the tool for it (user) | Written 2026-12-31, **not compiled or tested by Claude**: Shift is the game's own key for picking the tool; while it is down the four keys go to the nearest tile for a pickaxe, an axe or a hammer of the bag, whatever is in the hand, also with the smart cursor on. Where nothing is they do nothing (the game would place a torch); G places that one | not tried yet |
| U is the right click of the bag, also for staffs (user) | Written 2026-12-31, **not compiled or tested by Claude**: staffs of minions and sentries are used from the bag and what they call comes to the character (`quality::summons`, `at_him`), not whips; of what cannot be used U takes one into the hand, as O does. I stays the other click: to the hotbar, the chest or the bag | not tried yet |
| On the hook with jump held, A or D lets go (user: many keys at once were ignored) | Written 2026-12-31, **not compiled or tested by Claude**: the keyboard sends all five keys; the game lets go of a hook only with a new press of jump. A new press of A or D makes the held one count as let go for 0.05 s (`Aim::lets_jump_go`) | not tried yet |
| Two of U H J K at the same time in the use and the hook mode (user: they were ignored) | Written 2026-12-31, **not compiled or tested by Claude**: a tool takes the nearest tile of the slanting line and of both sides, not only of the line; a block goes to the side when there is no place up or down; for the hook the second key may come 0.1 s after the first, not 0.05 | not tried yet |
| G and L change places in the world (user) | Written 2026-12-31, **not compiled or tested by Claude**: L is the left button while the cursor is moved; in the use mode it places what is built with and heals otherwise; G is always the right button. In the bag G stays the hand. The rows above say it the old way | not tried yet |
| A message when the mode or the smart cursor changes (user) | Written 2026-12-31, **not compiled or tested by Claude**: the line at the bottom says for 2 s CURSOR MODE or USE MODE after ; (and after E, back from the hook), and SMART CURSOR On or Off after Ctrl (`Aim::tell`). Only in this mode, and not over the bag | not tried yet |
| O takes the whole stack in the bag and in a chest, and puts it down (user) | Written 2026-12-31, **not compiled or tested by Claude**: it is the left button there, also on what can be worn, where G puts it on; Shift+O takes one, held more, as O did before. In a shop, on what is worn, on the houses and the recipes O stays what it was. The rows above say it the old way | not tried yet |
| The lock-on aims also with something in the way (user: it did not aim at the enemy) | Written 2026-12-31, **not compiled or tested by Claude**: as in vanilla it let the cursor aim as long as a block was between; what shoots is now always aimed at the locked enemy, but for the rods that take him there (496, 1326, 5335). Tools and blocks as before. The cursor is still drawn where the keys put it, the marks turn around the enemy | not tried yet |
| ~ changes the hotbar and the row under it, no longer Shift+Tab (user) | Written 2026-12-31, **not compiled or tested by Claude**: in the world and in the bag (`SWAP`). Vein mining and its list, which had ~, are on Q at first; who set a key keeps it | not tried yet |
| Shift in the use mode places a torch on a wall (user: it was ignored) | Written 2026-12-31, **not compiled or tested by Claude**: where no block is to dig that way, a press of one of the four keys places a torch beside him, on a wall behind or a block beside it (`keyboard_aim::lights`); one for each press, and Shift does not dig torches out. A block in reach goes first | not tried yet |
| | | |
