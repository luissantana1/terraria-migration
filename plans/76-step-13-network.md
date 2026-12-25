# Plan 76: step 13, the network

Written 2026-12-25, planning only; reworked the same day after two trial translations (below). **13-1 to 13-5 are done (2026-12-25, status at the end); every further sub-step needs the user's go.** Both decisions below: as recommended (user, 2026-12-25, "Start networking"). Decided before: own protocol, vanilla programs cannot join
(2026-12-02, `NETCODE_AND_WORLDGEN_GUIDE.md` Part 1); no Steam (15b); room for mods and for server-side mods in the handshake (`PLATFORM_ARCHITECTURE.md` 14f, 14h).

## What is there (measured 2026-12-25)

| | |
|---|---|
| Vanilla's network code | `MessageBuffer` 4,538 lines, `NetMessage` 3,013, `Netplay` + `RemoteClient` + `RemoteServer` 1,265, `Terraria/Net/` and the net modules about 2,000 (Steam, WeGame included) |
| Messages | 148 handlers with a body: 69 for the server, 43 for the client, 36 for both (rough count from the `netMode` test at their start). They hold game rules, not only copying: tiles 17/20, chests 31-34, bosses 61, teleports 65 |
| Sending | the game notes every `SendData` already (`trs_game/src/sync.rs`, 459 places); in single player the list is dropped. The section bookkeeping is only noted (`check_section`) |
| Server mode (`net_mode` 2) | translated, never compared through. The old recordings of it (the two compared ones stop early) have `Main.myPlayer = 0`, which no server has (255), so they prove little either way: new recordings, no hunting in the old ones |
| Client mode (`net_mode` 1) | not in the native game: the translator takes `netMode == 1` as false (`Known`, Translate.cs), although vanilla tests it about 1,000 times. **Trial with that rule off: 1,333 more lines, 8 more methods, 5 stops, all in `Main.UpdateClient` (the connection)** |
| Receiving messages | **Trial: `MessageBuffer.GetData` goes through the translator (3,607 lines) with about 640 stops, nearly all of one kind: the `reader` has no Rust type yet.** The rest are `Netplay.Clients[..]` and `RemoteServer` fields. The body of `SendData` was not in the trial |
| Client program | talks to `trs_host` on the same computer over TCP (`link.rs`), one player; command kinds 12, 13, 16, 17, 20-22 were built to decline in multiplayer; the menu has the Multiplayer entries without anything behind them |

## Architecture

**Each player's computer keeps running the game (`trs_host`), as vanilla's client does.** The renderer, the UI and the link stay as they are; only the host gets a second mode:

```
 player's computer                                    server
 trs_client <-- link (as today) --> trs_host, mode 1 <== network ==> trs_server, mode 2
```

Own player, own projectiles and own item use are worked out at home, as in vanilla: no ping in moving and hitting. The server owns NPCs, the world, dropped items, events.
"Host & Play" starts a server beside the player's own host, as vanilla does. **What** is told, **when** and to whom is vanilla's; how it travels is ours.

```
 game thread                              | one network thread pair per connection
 1. take what arrived, by player slot,    | read:  frame -> size and rate limits -> queue in
    then in its order; apply (GetData)    |
 2. the tick; SendData packs at the call -|-> queue out -> compress -> socket
 3. sections: copy the tiles              |        (a slow player's queue drops what is out of date)
```

| Part | Where | Knows |
|---|---|---|
| `trs_net` (new crate) | envelope, queues, limits, handshake, sockets, the in-memory connection | bytes and connections, nothing of the game |
| `trs_game/src/net/` | server and client side: slots, join order, who gets what, calls of the translated `SendData`/`GetData` | the game, no sockets |
| `trs_server` (new program) | its own 60 Hz clock, console, config, bans | no client link: `host.rs` waits for a window's input every tick and has "my player", a server has neither |

### Rules

1. **Pack at the call, not at the end of the tick.** `sync.rs` today notes only the numbers and leaves reading the state to whoever delivers. That is wrong for a network: an item, NPC or
   chest slot can change again, or be used anew, in the same tick, and the other side would get the later state under the earlier message. Vanilla packs inside `SendData`. In single player
   nothing is packed, as now.
2. **Pack once, share.** One call makes one block of bytes; each receiver's queue holds a reference to it. Vanilla copies it per player.
3. **One connection interface, two kinds:** memory (tests, delay and cuts made on purpose) and TCP. The game code cannot tell them apart.
4. **Two classes of message.** *Events* (tiles, chests, hits, chat, kills): each arrives, in order. *States* (player 13, NPC 23, projectile 27): a newer one makes the older one of the same
   slot worthless. Only when a player's queue is backed up is the older one dropped, the newer one keeps its place; on a normal line the stream is vanilla's. This replaces "only what
   changed" and stops the lag of a slow player from growing without end.
5. **No player can stall the server.** Queues have a limit in bytes: past it the connection ends with a reason. Compressing sections happens on the network thread; the game thread only copies
   tiles. (Vanilla compresses in the tick: a joining player costs everybody.)
6. **"Alive" is told by the network thread**, not by the tick, so loading, a covered window or a slow tick does not end the connection.
7. **Data from outside is hostile.** Limits on frame size, unpacked size, texts and messages per second; slots and coordinates checked where the reader is ours; the sender's own slot number is
   used, never the one it claims (vanilla does this for most messages). An exception while applying ends that connection, not the server.
8. **The handshake is ours and can grow:** protocol version, game version, a list of abilities, content fingerprint and ids by name (14f), room for content sent by the server (14h). Unknown
   abilities are ignored, so later versions need no new handshake. The password is never sent readable as in vanilla: the server sends a random number, the answer is a hash of both.
9. **States are explicit:** `Hello -> Password -> Character -> World -> Playing -> Closing`, on both sides, each with the messages it allows and a time limit.
10. **Finding differences is built in.** On request the server sends a short fingerprint per area and per slot kind, the client compares and logs the first difference. Used by 13-3's test and
    behind a switch in real games.

### Fit with later steps

- **Step 12:** packing only reads the state and writes bytes, so it can move to other threads when the state can be read from there. Nothing is prepared for that now beyond rules 1 and 2.
- **Step 14:** mods get their own message kind with the mod's name id; nothing else changes in the envelope.
- **UDP:** only another kind of rule 3's connection, with rule 4's classes already named.

### Considered and left out

- One process for "Host & Play" with the window linked straight to the server: saves one copy of the world in memory, but a server has no "my player"; the C# host needed patches in game code
  for exactly that (`LinkedLocal`), and its tests would not cover the case everyone else plays.
- An async runtime (`tokio`): two plain threads per connection do for vanilla's player counts, without a large dependency. The guide allows it, 13-8's 64 players will show.
- Encrypting everything: vanilla does not. Possible later as one more ability of the handshake.

## Sub-steps

Hand-written lines are estimates. The trials only translated; the result was not compiled.

| # | What | Lines | Needs | Done when |
|---|---|---|---|---|
| 13-1 | **Server and client mode.** Keep the `netMode == 1` branches; record scenes in both real roles (server: `myPlayer` 255; client: mode 1) with the original program | 200-400 + about 1,300 generated | - | both roles equal, single player still equal |
| 13-2 | **The messages.** A reader and a writer; the translated bodies of `GetData` and `SendData`, packed at the call (rule 1), world sections, net modules; bad data refused | 500-800 + about 6,000-8,000 generated | 13-1 | the same call writes the original's bytes; the same bytes give the original's state |
| 13-3 | **Two games in one program.** The connection interface with its memory kind, the states (rule 9), who gets what; join, world, play, chat, leave; delay added on purpose; the fingerprint compare (rule 10) | 500-800 | 13-2 | a repeatable test of some minutes: the same NPCs, tiles, chests and items on both sides |
| 13-4 | **The real connection.** TCP, threads, the two message classes, limits, handshake, password, timeout, kick; `trs_server` in its simplest form | 700-1,000 | 13-3 | join, leave, join again; a cut connection and broken data end cleanly |
| 13-5 | **First playable.** Menu: join by address, password, Host & Play, status texts, lost connection. In the game: other players, chat, smooth NPC movement | 500-800 | 13-4 | scripted: join by the menu, play, leave; **the user can try it** |
| 13-6 | **The rest of the client.** Teams, PvP, names, other players on the map, server history, a map file per server, no pausing; the command kinds that decline today | 400-600 | 13-5 | each action once by script, seen by the other side |
| 13-7 | **The server program.** Command line and config file, console commands, ban list, choosing or making a world, autosave | 400-700 | 13-4 | started from a config file, commands work, world saved |
| 13-8 | **Traffic.** Measure 4, 16 and 64 simulated players; batching and compression. Sending only what changed: only if the numbers ask for it | 200-400 | 13-5 | numbers per tick and player written down; a slow player stalls nobody |
| 13-9 | **Gate.** First the "Differences for later" list (end of this file), fixed and validated in one go. Then all scenes in the three modes, a long session with two clients, notes | - | all | report; then the user plays |

Hand-written in all: about 3,400-5,500 lines (first version: 4,300-6,800).

**Order:** 13-1 to 13-5 one after the other. 13-6 and 13-7 touch different files and can be written side by side.

**What changed against the first version, and why**

- Server and client mode are one step: the trial shows client mode is small, and both need the same new recordings.
- A server and a client in one program come before sockets. Mistakes in the game rules then show up in a test that runs the same every time, not mixed with ports and timing. `Game` owns its
  whole state, so two can stand in one program.
- "First playable" is a step of its own, in the middle: Host & Play and joining are enough to try it; teams, bans and the config file come after.
- Sending only what changed is no longer planned work: vanilla does without, and it is the part most likely to add errors.

**Risks left:** `SendData` (not tried yet; it is 13-2's first act). Other players' data may need new values on the link to the client: each needs the user's OK first (the NPCs' `netOffset`, for smooth movement, has its place there already).

## Decisions for the user

1. **Message contents from vanilla?** Recommended: yes, translated, inside our own envelope. The 2026-12-02 decision wanted to avoid moving 8,000 lines by hand; the trial shows the translator
   does it, and vanilla's bytes can be compared. The other way is designing every message anew, with nothing to compare against.
2. **Who works out a player's own movement and hits?** Recommended: their own computer, as in vanilla. The other way (the server works out everything) stops cheating better, but needs
   prediction and would play differently from vanilla.

TCP needs no decision now: start with it, as vanilla does; 13-8's numbers say whether anything else is worth it.

**Not in this step:** Steam invites and lobbies, finding servers automatically, opening the router's port, vanilla clients or servers, mods' own messages (14f), parallel packing (12).

## The trials (2026-12-25)

A copy of `Translate.cs` without the `netMode`/`== 1` line in `Known`, run with the normal `state.txt` and `play.txt` into a scratch folder: 483,171 lines instead of 481,838. Second run: besides, no
`out` for `NetMessage`, `MessageBuffer` and `BufferPool`, `NetMessage` not in `Silent`, `root Terraria.MessageBuffer.GetData`: 489,188 lines, 664 stops (22 without). `SendData` keeps its hand-written stand-in (`sync.rs`).

## 13-1 status (2026-12-25)

**Server and client mode are in the native game and equal to the original.**

- **Translator:** `netMode == 1` is a real question now (the rule in `Known` is gone). `Netplay`, `RemoteClient` and `RemoteServer` are part of the state (only their sockets, threads and
  buffers are not: `left_out_steps.txt`): slots, `State`, timeouts, spam counts, and `TileSections` / `TileSectionsCheckTime`, so the server knows what each player has of the world. The
  hand-written stand-ins for them are gone; `sync.rs` keeps `send_section`, `boot_player` and the two listeners of `NetSectionActivated` until 13-2. `Main.UpdateClient`, `UpdateServer`,
  `TrySyncingMyPlayer` are translated.
- **Found on the way:** `TileEntityType<T>.EntityTypeID` became one field, always 0. The messages 87 (an item frame, hat rack, pylon... is placed) would have named the wrong kind.
- **Scenes:** `MODE=1` and `MODE=2` of `tools/play-ticks.sh`. Server: `Main.myPlayer` 255, slot 0 joined, the controls set as message 13 sets them (`StatePlay.Told`, `input::told`). Client:
  `netMode` 1, NPCs and events are made as a server would, since they arrive from there. Recordings of mode 2 from before this step are worthless (they had an own player).

**Checked against the original program, new recordings:** server and client each on base (movement, items, armour, NPCs), shots, events, fights and armour sets, the client also on clicks: 362,194
and 362,459 ticks; single player on base, clicks, events and shots: 154,944 ticks. No difference, in the whole state after every group too. Unit tests of the changed crates: 2,820 passed. One smoke run
of the client: 19 pictures, no exception.

**Not compared yet:** what `SendData` is called with (13-2 compares the bytes), and `TrySyncingMyPlayer`, which runs before the tick and is only translated.

**For 13-2, from the user's question about mods (2026-12-25):** look at the width of every item, NPC, tile, projectile and buff number in the messages and make room for modded ones; leave a place for
a mod's own data in the player, NPC, projectile and item messages.

## 13-2 status (2026-12-25)

**The messages are in the native game: what it sends are the original's bytes, and what arrives does what it does in the original.** Nothing is connected yet (13-3, 13-4).

- **Translated** (`tools/worldgen-translate`): `NetMessage.SendData`, `MessageBuffer.GetData`, joining and leaving (`SyncConnectedPlayer`, `greetPlayer`, `SyncDisconnectedPlayer`), the parts of
  the world (`Compress`/`DecompressTileBlock_Inner`) and the net modules. `NetSource.cs` changes the few places that belong to sockets, buffers, Steam or the console before the translation; every
  rule says how often it must fit, so a rule that no longer fits stops the translation. `NetWire.cs` names what is written by hand.
- **By hand:** `rust/crates/trs_game/src/net.rs`. `Game::net` holds the packets; a message is packed once, at the call, and everybody shares the bytes. `Net::connect` says who has a
  connection (0-255 players, 256 the server), `Net::take` gives the packets, `net::receive` takes one message. The stand-ins of `sync.rs` are gone; it only keeps the lines of the chat at this computer
  and the listeners of `NetSectionActivated`. `chat.rs`: a client sends its line, the server answers the commands (`incoming`), alone it does both.
- **Texts** are plain strings in the port. `given::text` and `format` leave behind how a text was made (`net::made`), so it goes out as key and words and each player reads it in their own language.
- **Parts of the world** (message 10) are packed by another compressor (`flate2`); unpacked they are the original's bytes.
- **Checks:** `reference/recorder/StateWire.cs` gives the original a connection that writes down every packet (`sent.bin`). `game_play_check` compares them call by call. `PARTS=wire`: every message by
  itself with 15 choices of numbers, and joining and leaving. `PARTS=receive PACKETS=<sent.bin of another scene>`: those packets arrive in the original and here, the state is compared after every tick.
  `--broken=N`: N damaged or invented messages; `--more-bytes`: bytes behind every message.

**Numbers for mods:** item, NPC and projectile kinds travel as 16 bits with a sign (up to 32,767), tiles, walls, buffs and mounts as 16 bits (up to 65,535): room enough. One byte only: the item's prefix, hair,
hair dye, moon and invasion kind. They are one byte in the original's state too, so step 14 widens state and message together; both sides always run the same version, so the change breaks nothing.
**A mod's own data** goes behind the message: `receive` leaves what the original does not read (checked with `--more-bytes`).

**Bad data:** a message that ends too early, names something that does not exist or fails otherwise is dropped where it stopped, as in the original (`receive` gives the reason). Beyond the original,
numbers that are infinite or so large that adding 1 changes nothing are refused (`Stream::foreign`): with them some loops of the game never ended. An NPC, item or player that fails in a tick because of such data is
taken out of the world and the game goes on (`Main.ignoreErrors`, vanilla's own way).

**Found on the way:** entering a world as a client now runs what listens to `WorldGen.Hooks.OnWorldLoad` (it was only called by the host for a world of one's own), the time of the next bird is drawn when a world is
loaded, and a `throw` as the last arm of a `switch` expression throws (it gave an empty value).

**Known differences:** the report of the last boss fights
(`/bossdamage`) is not in the port. `Main.statusText` is not kept. The pings on the map and the birds of `NetAmbienceModule` arrive as notes for the client.

**Checked against the original program (final code):** eleven scenes, 258,479 ticks, the whole state after every tick and group; 142,848 messages sent (3.5 MB), the same bytes for the same players in the same calls; 14,582
messages arrived, the same state after them (every message kind by itself too). 60,000 damaged messages at the client on the final code, and 60,000 at the server just before the last change: nothing stopped or crashed, the slowest took 0.6 s
(message 11 with a range as large as the world, only a server can send it). Single player: one scene of 983 ticks. Unit tests of the changed crates: 2,820 passed. One smoke run of the client: 19 pictures.
The scenes were short (a minute each) and fought no full boss fights on the server side; 13-3 plays both sides together.

## 13-3 status (2026-12-25)

**A server and its players run in one program and stay the same.** They join, work, fight, chat and leave over a line with delay; while they play, the players' computers compare the world with the server's. Not a real connection yet (13-4), and not in the client's menus (13-5).

- **The line** (`rust/crates/trs_net`): the trait `Connection` (send, receive, open, close) and its memory kind `memory::pair`: delay and jitter in ticks, order kept, a cutter for the hard end. Messages are `Arc<[u8]>`, so one message to many players is one piece of memory.
- **The states** (`trs_game/src/net/stage.rs`, rule 9): Hello, Password, Character, World, Playing, Closing; each lists what it accepts and how long it may take. What does not belong is dropped before vanilla's code sees it.
- **The server** (`net/server.rs`): `Server::start`, `accept`, `tick`. The world stands still while nobody plays, as in vanilla. An error in a message drops the message; more than 50 of them end the connection (ours, vanilla goes on).
- **The player's side** (`net/client.rs`): `Joined` with `before` and `after` around the game's own tick, `password`, `leave`.
- **The compare** (`net/compare.rs`, rule 10): message kind 250. Per part of the world the player has: ground, liquid, chests, signs; per slot: NPCs, items, players; a few world values. A difference counts when two comparisons in a row find the same one.
- **The check:** `tools/pair-check.sh WORLD PLAYER [TICKS]` (`game_pair_check`, scenes `work`, `fight`, `doors`). The same arguments give the same run, to the bit (`given::FIXED` replaces the clock's seeds in checks only).

**Result:** three worlds, delays from 0 to 50 ticks each way, about 2.5 to 3 minutes of game per run: 11 runs of `work` and `fight` and 2 of `doors`, up to 66 NPCs at once, 650 to 2,300 changed tiles; everything equal, and a planted mistake is found. A server tick takes 0.2-0.3 ms in the middle, 1 in 100 over 4-15 ms.

**Found and fixed:** a client's tiles that have not arrived are `null` in vanilla; the port's grid is whole from the start. `WorldGen.IsTileLoaded` and the checks that hold other players and NPCs still there now ask which parts have arrived (`NetSource.cs`).

**Vanilla's own differences, kept, and left out of the compare** (each traced to vanilla's code):
- Trees, vines and furniture near the border of a part that has not arrived break at the player only.
- Dye plants, and thorns that come up instead of jungle grass, grow at the server without a word.
- Things on the ground: the place is told only when they change hands. NPCs whose target is dead: the direction 0 cannot be sent. Life of players and town NPCs: each computer regenerates by itself (10 points allowed).
- A chest placed twice by holding the button on a slow line: the refusal of the second removes the first from that player's screen. The test clicks once. Could be improved later if the user wants it.

Also: 17,220 ticks each as single player, client and server equal to the original's recordings after the change (`tools/play-ticks.sh`), a short client run, unit tests.

**Open:** birds and other things in the sky that vanilla's server sends (`AmbienceServer`) are not in the port; passwords travel readable, as in vanilla, until 13-4; the look of ground that has just arrived is checked with the client in 13-5.

## 13-4 status (2026-12-25): done

- **`trs_net`** (small, builds in seconds, `cargo test --release -p trs_net` 8 tests): `tcp.rs` (`Door`, `Joining`, `Tcp`: a reading and a writing thread per connection), `hello.rs` (the handshake), `sha.rs` (SHA-256 and HMAC, checked against the published examples; no new dependency).
- **On the line:** the game's messages as they are; length 0 marks ours (0 alive, 1 the end). Alive is told every 2 s by the writing thread, 30 s of silence end the connection. Vanilla's own time limit is off for such connections (`stopTimeOuts`).
- **Handshake:** protocol, game version (`net::VERSION`), abilities by name, passwords as HMAC over two random numbers. A wrong password, another version, another program: refused with its reason, 10 s at most. It is not encryption: who listens on the line can still try words against what they heard.
- **Limits:** a player may send 3,000 messages and 2 MB a second (four times that for a moment); 16 MB waiting to be sent ends a connection ("too slow"); 8 at the door from one address, 64 together.
- **States** (`net::slot_of`: 13, 23, 27) make older ones go away only when 64 KB wait. NPCs are told apart by generation too, and one that has just appeared counts as an event.
- **`trs_server`** (`src/bin/trs_server.rs`): `-world -port -ip -password -players -savedirectory`; console `playing, say, kick, save, exit, exit-nosave`; saves every ten minutes, when the last player leaves, at `exit` and on Ctrl+C. About 270 MB, 7 % of one core with two players.
- **Checks:** `tools/pair-check.sh` now also plays over TCP: `work --tcp`, `wire` (refusals, joining, leaving, cut, kick, joining again), `hostile` (guests sending random messages; 190 guests with 26,000 messages did no harm). `game_pair_check visit HOST:PORT PLAYER.plr` joins a `trs_server` from another program.
- **Left for their sub-steps:** bans and the console showing chat and who joins (13-7); parts of the world are still packed in the tick, not by the network thread (rule 5), about 25 ms at worst when somebody joins (13-8).

## 13-5 status (2026-12-25): done

- **Joining:** `trs_host -join HOST:PORT -character FILE -savedirectory DIR` (password in `TRS_JOIN_PASSWORD`; other programs can read a command line). `Host::join` keeps trying as vanilla does until the window goes away; `Host::run` is the same loop as alone, with `Joined::before` and `after` around the tick. Only the character is saved.
- **New frame down, kind 0x96** (approved by the user, no snapshot bump): stage (joining, password, in the world, ended) and a text; only sent with `-join`. Next free down kind: 0x97.
- **The window's player stays number 0** (`trs_client/src/online.rs`, `seat`): the numbers change places once, where a tick is read (by the creative feed's `local_player`). New player numbers in a frame have to be added there. Known and left: numbers inside `ai` values of projectiles and NPCs (targets) are not swapped.
- **Smooth movement:** NPCs are drawn beside their place by `NPC.netOffset` (in `seat`), players by `Player.netOffset` (in `Host::frames`). Not compared with vanilla by picture.
- **Menu:** the pages were there already (8g); `NetMenu` has their texts, `NetOrder` what the player wants. Password page, Cancel, "Lost connection" with the reason.
- **Host & Play:** the window starts `trs_server ... -autoshutdown` beside the host (port 7777; `TRS_SERVER_PORT`, `TRS_SERVER_BIN` for tests), joins it, and closes it on leaving: it saves. It also ends if the window breaks down, as its input closes.
- **Check:** `tools/join-check.sh` (scripts `join`, `hostplay`, `lost` in `tools/capture/`): joining with a password, chat, a second player in the picture, leaving; Host & Play with a visitor; a wrong password, a server that ends, Cancel, then a world alone. **By hand:** `tools/run-native-preview.sh`; a second window with `SLOT=second PORT=27200`.
- **Not tested:** between two computers.
- **Left for 13-6:** server history, a map file per server (a joined world's map is not kept).

## 13-6 status (2026-12-25): done

- **From the window to the game** (client action frame 0x93, approved by the user, no snapshot bump): 3 PvP on or off, 4 a team, 5 a ping on the map. **From the game to the window:** kind 0x97 (`host.rs`, `others`; `online.rs`, `others`): what the players say over their heads, and the pings of others; sent only in a tick that has some. The text of 0x96 "in the world" is the world's number, unique id, generator version and name. Next free down kind: 0x98.
- **Drawn:** the PvP and team icons (with `Main.teamCooldown`), names of the own team with head, life and distance for those out of view (`TeamNameplateDistance` of the config), chat over the heads, heads on the map with the team's border, pings on the full map and the minimap (alone too).
- **Actions that the server decides** (`commands.rs`): pylon, banner claims and the Journey powers go to the server as vanilla's packets; the rest already did (research, chests, housing, emotes).
- **`servers.dat`** as vanilla writes it (ten servers, the last one first), shown on the address page. **Map per server:** the same file name as vanilla (`Players/<character>/<unique id>.map`), saved on leaving and at the autosave.
- **No pausing:** nothing to do, the native client never pauses.
- **Checks:** `game_pair_check among` (new, in `tools/pair-check.sh`): two players at a Journey world, each action once, seen by the server and the other player. `tools/join-check.sh`: PvP, team, names, bubble, map, pings both ways, the server list, joining again with the map kept. Pictures looked at, not compared with vanilla's.
- **Not looked at in a picture:** the name, head and distance of a team member out of view; a server list with more than one server; using a pylon that works (only the server's refusal).

## 13-7 status (2026-12-25): done

- **`trs_server`** (`trs_game/src/bin/trs_server/`: `main.rs` settings and loop, `console.rs` commands, `worlds.rs` worlds). Vanilla's command line (`LaunchInitializer`) and `serverconfig.txt` (`files.rs`, `ServerConfig`, was there since 15b): the file wins, but for `-seed`, `-password` and `-forcepriority`.
- **Console:** all 23 commands of vanilla's `help`, in its words; who comes, goes and what players say is printed.
- **Bans:** `banlist.txt` in vanilla's form (`//name`, then the address), read at each joining. The whole address is banned, as in vanilla.
- **Worlds:** without `-world` the console lists the worlds, makes one (size, difficulty, evil, name, seed, secret seeds, special seeds), deletes one, and asks for players, port and password. `-autocreate` makes the world of the settings when its file is not there. The client's creation screen and the server share the code: `trs_worldgen/src/order.rs` (moved out of `trs_client/src/new_world.rs`; `seed_options_gen.rs` moved too).
- **Saving:** as before (ten minutes, the last player leaving, `exit`, Ctrl+C). Host & Play saves once at the end, no longer twice.
- **Otherwise than vanilla, on purpose:** the save folder is the current folder when `-savedirectory` does not name one (never the real saves by accident); progress lines at every tenth of a pass, not every tenth of a percent; `kick` and `ban` say when nobody has that name; the password is checked before the game starts talking (13-4), so a banned player with a wrong password hears of the password.
- **Not there:** other languages than English (no texts for them yet), the hidden `fps` command, the debug commands. The port in the router is not opened: vanilla on Linux does nothing there either.
- **Checks:** `tools/server-check.sh` (new, about a minute): a config file makes a world, commands, a visitor is banned and stays out, the server starts again with the world; a world made, one deleted and one chosen at the console. Also `tools/pair-check.sh`, `tools/join-check.sh`, `tools/new-world-check.sh`.
- **Not checked:** `journeypermission_` lines with a Journey player, the ten minutes' autosave in the running program, the process priority, the ban from another computer.

## 13-8 status (2026-12-25): done

`game_pair_check traffic WORLD PLAYER [--players=4,16,64] [--npcs=N] [--tcp] [--sleeper]` (`game_pair_check/traffic.rs`): one player is played for real and what their computer sends is recorded; N copies then join a fresh server, 4 ticks apart, and send the same. They all stand together, which is the most such a server has to send. Measured over 600 ticks, on the development machine.

| Players (about 140 NPCs, over TCP) | Server's tick: mean, worst | One player gets | On the line | Server sends (before squeezing) |
|---|---|---|---|---|
| 4 | 0.57 ms, 1.30 | 3.1 messages, 90 bytes a tick | 61%: 3.3 KB/s | 0.02 MB/s |
| 16 | 0.88 ms, 1.50 | 4.6 messages, 114 bytes a tick | 57%: 3.8 KB/s | 0.10 MB/s |
| 64 | 2.29 ms, 3.92 | 11.7 messages, 216 bytes a tick | 44%: 5.6 KB/s | 0.79 MB/s |

- **What it is made of (64):** NPCs (23) 45%, players' movement (13) 28%, tiles (17) 7%, items in slots (5) 5%. The whole program with all 64 players' ends uses 7.5 ms of processor a tick.
- **Batching:** a tick's messages go to the connection in one call (`Connection::send_all`), so into one write if the line is free.
- **Compression:** each direction of a TCP line is one deflate stream (level 3), done by the network threads. Both sides say in the handshake that they can (`Abilities`, "deflate"); without that the line is as before. Damaged data ends the connection ("broken data").
- **Parts of the world** (message 10) are no longer packed in the tick, only put in deflate's form; the connection squeezes them (rule 5). Above 60,000 bytes they are still packed in the tick, to fit in one message.
- **Joining:** the worst tick was 95 ms with 64 players and 33 ms with 16; now 44 and 16. Besides the packing, `item_set_defaults` copied two tables for every item. What is left is over a tick (16.7 ms) only when somebody joins a server with dozens of players: a short hitch then. It is not known in detail what it is made of (no profiler here).
- **Sending only what changed: not done**, the numbers do not ask for it. Nor is `tokio`.
- **A slow player:** one of 16 whose game never takes its messages: the server's tick stays as it was and the others stay in. That the server lets go of a line that is too slow is checked by the unit test in `tcp.rs`, not by this scene (its 11 seconds do not fill the queue).
- **Checks:** `tools/pair-check.sh` (now with 16 players over TCP) all equal; `tools/join-check.sh`; `tools/server-check.sh`; unit tests of `trs_net` and `trs_worldgen`.
- **Not checked:** a real line between two computers; players far apart, or in a boss fight.

## 13-9 status (2026-12-25)

**The nine differences are fixed, all checks pass, and two long sessions end with server and players equal to the last tile.** What is left of step 13 is that the user plays.

- **How:** D2 to D7 are source rules in `tools/worldgen-translate/NetSource.cs`, so the generated code stays generated and a rule that no longer fits stops the translator. None of them acts in single player.
- **D1, the sky:** the server decides what crosses it (`trs_game/src/net/sky.rs`, `AmbienceServer.Update` by hand) and tells everybody; the host passes it on in link message 0x97 (its spare byte is the number of
  sky things: player, kind, seed); `background.rs` draws it. The pictures' sizes were never loaded, so nothing of this was drawn in single player either; now it is. `TRS_TEST_SKY=1` lets one of each kind come in turn, for pictures.
- **D6:** message 23 uses two bits the original leaves empty (0x20, 0x40 of the second flag byte); `game_play_check` leaves them out of the comparison.
- **D4 was described wrongly:** WorldGen.cs:75428 is corrupt and crimson grass. Jungle thorns are untold too, by the second path for grass under the ground (WorldGen.cs:75213). Both are fixed.
- **Found only by the long sessions:** that second path, and the dye plant that hangs from a ceiling (one tile below the place, not above).

**Checks:** `tools/pair-check.sh` with the exceptions for D2 to D6 taken out; 72,000 ticks (20 minutes of play) of digging and building over TCP and 108,000 ticks (30 minutes) of fighting on a slow line, all equal; `tools/play-ticks.sh` in
the three modes (13,476 ticks each) and `tools/game-calls.sh` equal to the original; `tools/join-check.sh`, `tools/server-check.sh`; unit tests of `trs_net`, `trs_ui`, `trs_client`.

**Exceptions the comparison still makes, all vanilla's own ways:** which of three pictures a shut door shows is drawn by lot on every computer; a thing on the ground that is reserved for a player flies after them at the server and may lie still
on their own screen, until they have it or let go; things and NPCs may be up to 20 tiles from their place at the server; an NPC beside a part of the world that has not arrived stands still.

**Seen and left:** `tools/life-calls.sh` on the pair check's world: 2,786 calls equal, one group ends with another state of `SoundStyle._random` (3 draws; how far a sound's pitch varies). The port never draws from it, and nothing of 13-9 touches
it. In single player the client still decides the sky by itself with stand-ins (hard mode, wind and the player's biome).

**Not checked:** D8 (team hair dye) and D9 (the orb beside a watcher's head) were not looked at in a picture; D7 has no scene that shows it was needed (the scene that held the button no longer avoids it, and stays equal); a real line between two computers.

## Differences for later (user, 2026-12-25: fix and validate them together, in 13-9)

Rule for 13-4 to 13-8: a difference that does not stop the sub-step is written here with what was seen and how to repeat it, and not traced. Only what breaks joining, playing or saving, or loses data, is fixed at once.
The list is worked off in one round: read everything, change everything, one build, one check. What the check still finds goes into one second round, not one round each.

**All nine are done ("13-9 status").** The user's choice for D2 to D7: fix them all.

| # | Difference | Whose | To do |
|---|---|---|---|
| D1 | Birds and other things in the sky that the server sends (`AmbienceServer`) are missing | the port | add |
| D2 | Trees, vines and furniture at the edge of a part that has not arrived break on the player's screen | the original | user decides: keep or fix |
| D3 | Dye plants grow at the server without the players being told (`WorldGen.plantDye`) | the original | user decides; a fix is to send the tile |
| D4 | Thorns that come up instead of grass, the same (WorldGen.cs:75428 corrupt and crimson, 75213 jungle) | the original | user decides; a fix is to send the tile |
| D5 | Things on the ground lie in other places for each player (message 39 leaves out who lets go) | the original | user decides; a fix is to tell the place to everybody |
| D6 | An NPC whose target died flies on at the players (message 23 cannot say direction 0) | the original | user decides; a fix is to send the direction whole |
| D7 | A chest placed twice on a slow line disappears from that player's screen (message 34) | the original | user decides; a fix is that the refusal does not remove a chest that is there |
| D8 | The team hair dye shows the colour of "no team" in a game with others (`players.rs`, `hair_dye_colour`) | the port | give it the team |
| D9 | The orb beside the name of somebody who watches through one (item 5644) is not drawn | the port | add |

Not in this list because a sub-step has them: readable passwords (13-4, done). The look of ground that has just arrived was looked at in 13-5's pictures: nothing odd.
Validation of all together: `tools/pair-check.sh`, with the exceptions for what was fixed taken out of `net/compare.rs`.
