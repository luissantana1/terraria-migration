using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;
using Terraria.GameInput;

namespace Terraria.PortDiag;

// Plan 72 10b, user decision 2026-12-18 (linked host, temporary until 10b): with TRS_HOST_PORT set the headless host STAYS
// netMode 2 (dedicated). During each linked tick its local player is the client's player: slot 0 (SyntheticPlayer, a plain
// character, created once at start with no scripted actions), and Main.myPlayer names that slot from SimHost.BeginTick (after the
// transport read, so the client's input is in place) to SimHost.EndTick. The local-only actions then apply (PLAYER_WORLD_LINKED_LOCAL
// in BuildInput tells the sim the scope is on). Without TRS_HOST_PORT every method here is inert (Begin and End do nothing).
// The accepted differences of this mode are listed in plan 72, "## Accepted differences until 10b (dedicated host while linked)".
internal static class LinkedLocal
{
	private static bool _created;
	private static int _savedMyPlayer;

	// True between Begin and End (the linked tick's local scope).
	internal static bool Active { get; private set; }

	/// `Main.dedServ` as the held-item styles see it (rewriter mode `linked-styles`): the linked host is a dedicated server, but its local
	/// player is a single-player player and needs the use and hold styles' visual writes (itemLocation, itemRotation, composite arms).
	// Main.netMode == 2, except for the linked local player (LookForTileInteractions, rewriter mode linked-tile-look).
	internal static bool NetServer(Player p) => Main.netMode == 2 && !(Active && p != null && p.whoAmI == SyntheticPlayer.Slot);
	internal static bool ServerOnly(Player p) => Main.dedServ && !(Active && p != null && p.whoAmI == SyntheticPlayer.Slot);

	// Item.GetDrawHitbox on the linked dedicated host (rewriter mode linked-hitbox): the item's frame from the sheet sizes table
	// (TRS_ITEM_SIZES, lines "type width height", written by `trs_assets --example item_sizes` from the local install). Same cases as the
	// vanilla method; false (vanilla's Rectangle.Empty) when the table is not there.
	private static System.Collections.Generic.Dictionary<int, Point> _itemSizes;
	internal static bool TryDrawHitbox(int type, out Rectangle r)
	{
		r = Rectangle.Empty;
		if (!Main.dedServ || !Active) return false;
		if (_itemSizes == null)
		{
			_itemSizes = new System.Collections.Generic.Dictionary<int, Point>();
			string path = Environment.GetEnvironmentVariable("TRS_ITEM_SIZES");
			if (!string.IsNullOrEmpty(path) && System.IO.File.Exists(path))
				foreach (string line in System.IO.File.ReadAllLines(path))
				{
					string[] f = line.Split(' ');
					if (f.Length == 3) _itemSizes[int.Parse(f[0])] = new Point(int.Parse(f[1]), int.Parse(f[2]));
				}
		}
		if (!_itemSizes.TryGetValue(type, out Point sz)) return false;
		int frames = 1, frame = 0;
		if (ID.ItemID.Sets.IsFood[type]) { frames = 3; frame = 1; }
		else if (type == 75) frames = 8;
		else if (type == 520 || type == 521 || type == 547 || type == 548 || type == 549 || type == 575 || type == 3453 || type == 3454 || type == 3455 || type == 3580 || type == 3581 || type == 4068 || type == 4069 || type == 4070) frames = 4;
		else if (Main.itemAnimations[type] != null) { frames = Math.Max(1, Main.itemAnimations[type].FrameCount); frame = Main.itemAnimations[type].Frame; }
		int h = sz.Y / frames;
		r = new Rectangle(0, h * frame, sz.X, h);
		return true;
	}

	// Plan 72, 10a.7 follow-up item 1 (decision 1: achievements as single-player, linked scope only): true from the first linked tick.
	// The rewriter's `achievements-linked` edits read it: AchievementInitializer.Load's netMode gate opens, and the manager's Save and
	// Load return at once (the linked host neither writes nor reads achievements.dat; local saves are step 15b). Unlinked: never set.
	internal static bool AchievementsOn { get; private set; }

	// The visual clocks vanilla's client steps in DoUpdate (Main.cs 17017-17027 and 17356): a dedicated server returns before
	// timeForVisualEffects and updates with an empty GameTime, so both stood still and every draw that reads the snapshot's clocks
	// (shader passes, pulses, dyes) was frozen. One step per linked tick; the game time counts 1/60 s per tick.
	private static long _visualTicks;
	private static void StepVisualClocks()
	{
		if (!Main.dedServ) return;
		if (++Main.timeForVisualEffects >= 216000.0) Main.timeForVisualEffects = 0.0;
		_visualTicks++;
		if (!Main.GlobalTimerPaused) Main.GlobalTimeWrappedHourly = (float)(_visualTicks / 60.0 % 3600.0);
		if (_visualSteps == null)
		{
			const BindingFlags F = BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Static | BindingFlags.Instance;
			_visualSteps = _visualStepNames.Select(n =>
			{
				MethodInfo m = typeof(Main).GetMethod(n, F, null, Type.EmptyTypes, null) ?? throw new MissingMethodException("Main", n);
				return (Action)(m.IsStatic ? Delegate.CreateDelegate(typeof(Action), m) : Delegate.CreateDelegate(typeof(Action), Main.instance, m));
			}).ToArray();
		}
		foreach (Action step in _visualSteps) step();
		// Main.essScale (the souls' pulse): vanilla steps it in DoDraw (Main.cs 63847), once per drawn frame; here once per tick.
		Main.essScale += (float)Main.essDir * 0.01f;
		if (Main.essScale > 1f) { Main.essDir = -1; Main.essScale = 1f; }
		if ((double)Main.essScale < 0.7) { Main.essDir = 1; Main.essScale = 0.7f; }
	}

	// Vanilla's own steps of the values the host sends or its tick reads, in DoUpdate's order (Main.cs 17340-17343): cursor, mouse text
	// and master colour; demon torch and martian light; the disco colour; gFade. The rest of that block (waterfalls, walls, tiles, item
	// icons) is stepped by the client itself.
	private static readonly string[] _visualStepNames = { "DoUpdate_AnimateCursorColors", "DoUpdate_AnimateTileGlows", "DoUpdate_AnimateDiscoRGB", "DoUpdate_AnimateVisualPlayerAura" };
	private static Action[] _visualSteps;

	internal static void Begin()
	{
		if (!HostTransport.Enabled || Active) return;
		StepVisualClocks();
		if (!_created)
		{
			_created = true;
			long t0 = System.Diagnostics.Stopwatch.GetTimestamp();
			SyntheticPlayer.Activate();
			// A spawned character starts its fall at the spawn row (vanilla spawn). Without it, the first landing counts a fall from row 0
			// and kills the player (fall damage is local-only, so the oracle's remote synthetic player never saw it).
			Main.player[SyntheticPlayer.Slot].fallStart = (int)(Main.player[SyntheticPlayer.Slot].position.Y / 16f);
			Console.WriteLine("[HOST] linked local player: slot " + SyntheticPlayer.Slot + " active " + Main.player[SyntheticPlayer.Slot].active + " (netMode " + Main.netMode + ")");
			GiveStartingKit(Main.player[SyntheticPlayer.Slot]);
			// Frame-grab hook (visual follow-up items 13-15, linked scope only): TRS_LINKED_TELEPORT=tileX,tileY puts the player on that tile
			// (feet), TRS_LINKED_STRIKE=first,interval strikes the nearest hostile NPC from that linked tick on. Both are inert unset.
			ApplyGrabTeleport();
			// The headless host never builds Main.GameViewMatrix (no graphics device); ItemCheck_PlayInstruments reads
			// Main.Camera.SmallerScaledAxis every ItemCheck and threw a NullReferenceException each tick (the whole item use of the linked
			// player fell back to managed and threw again). A matrix over a fixed 1920 x 1080 viewport gives it the camera size (the value
			// only scales the instruments' musicDist). Linked scope only.
			if (Main.GameViewMatrix == null)
			{
				Main.GameViewMatrix = new Terraria.Graphics.SpriteViewMatrix(null);
				if (Main.screenWidth <= 0 || Main.screenHeight <= 0) { Main.screenWidth = 1920; Main.screenHeight = 1080; }
				Main.GameViewMatrix.SetViewportOverride(new Microsoft.Xna.Framework.Graphics.Viewport(0, 0, 1920, 1080));
			}
			long t1 = System.Diagnostics.Stopwatch.GetTimestamp();
			EnableAchievements();
			long t2 = System.Diagnostics.Stopwatch.GetTimestamp();
			// Plan 72, 10a.11 follow-up 7f: where the first linked tick's setup goes (the first-tick stall).
			Console.WriteLine("[HOST] first linked tick setup: player " + ((t1 - t0) * 1000.0 / System.Diagnostics.Stopwatch.Frequency).ToString("F1") + " ms, achievements " + ((t2 - t1) * 1000.0 / System.Diagnostics.Stopwatch.Frequency).ToString("F1") + " ms");
		}
		_savedMyPlayer = Main.myPlayer;
		Main.myPlayer = SyntheticPlayer.Slot;
		Active = true;
		InteractFeed.BeginTick(Main.player[SyntheticPlayer.Slot]);
		((System.Diagnostics.Stopwatch)_saveTime.GetValue(null)).Reset(); // the client says when to save (ProfileActions.SaveWorld)
		ProfileActions.Drain();
		ClientActions.Drain(Main.player[SyntheticPlayer.Slot]);
		ApplyInput();
		GrabStrike();
		// Capture kit: TRS_LINKED_NOON=1 pins the host's clock to noon each tick (the vanilla capture probe does the same), so the
		// host-side light colours (itemColor, the light feeds) are the daylight ones the client's pinned sky shows.
		if (_grabNoon == -1) _grabNoon = Environment.GetEnvironmentVariable("TRS_LINKED_NOON") == "1" ? 1 : 0;
		if (_grabNoon == 1) { Main.dayTime = true; Main.time = 27000.0; }
	}
	private static int _grabNoon = -1;
	private static readonly FieldInfo _saveTime = typeof(Main).GetField("saveTime", BindingFlags.NonPublic | BindingFlags.Static);

	private static void ApplyGrabTeleport()
	{
		string tp = Environment.GetEnvironmentVariable("TRS_LINKED_TELEPORT");
		if (string.IsNullOrEmpty(tp)) return;
		string[] a = tp.Split(',');
		if (a.Length != 2 || !int.TryParse(a[0], out int tx) || !int.TryParse(a[1], out int ty)) return;
		Player pl = Main.player[SyntheticPlayer.Slot];
		pl.position = new Vector2(tx * 16 + 8 - pl.width / 2, ty * 16 - pl.height);
		pl.velocity = Vector2.Zero;
		pl.fallStart = (int)(pl.position.Y / 16f);
		Console.WriteLine("[HOST] grab teleport: player at tile " + tx + "," + ty);
	}

	private static int _grabTick = -1, _grabFirst, _grabEvery;
	private static bool _grabPull;
	private static int _grabCount = int.MaxValue, _grabType = -1, _grabDone;
	private static void GrabStrike()
	{
		if (_grabTick == -1)
		{
			_grabTick = 0;
			string s = Environment.GetEnvironmentVariable("TRS_LINKED_STRIKE");
			string[] a = (s ?? "").Split(',');
			// first,interval[,pull]: pull = 1 moves the target to 60 px beside the player first (the grabs' scene).
			if (a.Length >= 2 && int.TryParse(a[0], out _grabFirst) && int.TryParse(a[1], out _grabEvery) && _grabEvery > 0) { _grabPull = a.Length > 2 && a[2] == "1"; if (a.Length > 3 && int.TryParse(a[3], out int cnt) && cnt > 0) _grabCount = cnt; if (a.Length > 4 && int.TryParse(a[4], out int ty)) _grabType = ty; } else { _grabFirst = -1; }
		}
		if (_grabFirst < 0) return;
		int tick = _grabTick++;
		if (tick < _grabFirst || (tick - _grabFirst) % _grabEvery != 0) return;
		if (_grabDone >= _grabCount) return;
		Player pl = Main.player[SyntheticPlayer.Slot];
		NPC best = null; float bd = 1e9f;
		// 4th and 5th fields (capture kit): strike count limit and a pinned NPC type, spawned beside the player at the first strike so
		// both runs of the vanilla compare hit the same type whatever the world's RNG spawned.
		if (_grabType > 0 && _grabDone == 0)
		{
			int sp = NPC.NewNPC(new Terraria.DataStructures.EntitySource_DebugCommand(), (int)pl.Center.X + 60, (int)(pl.position.Y + pl.height), _grabType);
			if (sp >= 0 && sp < Main.maxNPCs) Main.npc[sp].netUpdate = true;
		}
		for (int i = 0; i < Main.npc.Length; i++)
		{
			NPC n = Main.npc[i];
			if (_grabType > 0 && n != null && n.active && n.type != _grabType) continue;
			if (n == null || !n.active || n.friendly || n.townNPC || n.lifeMax <= 5 && n.damage == 0) continue;
			float d = Vector2.Distance(n.Center, pl.Center);
			if (d < bd) { bd = d; best = n; }
		}
		if (best == null) return;
		if (_grabPull)
		{
			best.position = new Vector2(pl.Center.X + 60f - best.width / 2f, pl.position.Y + pl.height - best.height);
			best.velocity = Vector2.Zero;
		}
		int dir = best.Center.X >= pl.Center.X ? 1 : -1;
		bool crit = ((tick - _grabFirst) / _grabEvery) % 2 == 1;
		best.StrikeNPC(9, 4f, dir, crit, false, SyntheticPlayer.Slot);
		_grabDone++;
		Console.WriteLine("[HOST] grab strike: npc " + best.whoAmI + " type " + best.type + " life " + best.life + " crit " + crit);
	}

	// Plan 72, 10a.12: true once a real character (a `.plr` of the profile) is the linked player; the stand-in kit is for the other case.
	internal static bool CharacterAdopted { get; private set; }

	/// `Main.SelectPlayer`'s effect for the linked slot: the file's character replaces the stand-in, placed at the world's spawn as a
	/// player entering the world (`Player.Spawn(SpawningIntoWorld)`), its play timer running.
	internal static void AdoptCharacter(Terraria.IO.PlayerFileData fd)
	{
		int slot = SyntheticPlayer.Slot;
		Player np = fd.Player;
		fd.SetAsActive();
		np.whoAmI = slot;
		np.active = true;
		np.dead = false;
		np.position = new Vector2(Main.spawnTileX * 16, (Main.spawnTileY - 3) * 16);
		np.velocity = Vector2.Zero;
		np.Spawn(Terraria.PlayerSpawnContext.SpawningIntoWorld);
		np.fallStart = (int)(np.position.Y / 16f);
		fd.StartPlayTimer();
		// `WorldGen.playWorldCallBack` of a single player: the angler already had today's fish from this character.
		if (Main.anglerWhoFinishedToday.Contains(np.name)) Main.anglerQuestFinished = true;
		CharacterAdopted = true;
	}

	// Plan 72, 10a.11 follow-up 0 (the user's first windowed run showed an empty hotbar): a new vanilla character starts with a copper
	// shortsword, pickaxe and axe in slots 0-2 (Player.DropItems restores the same three: 3507, 3509, 3506) and 100 life, 20 mana. The
	// stand-in character is linked scope only (the oracle's synthetic player is unchanged); a slot the SNAP_ITEM_FIXTURE already filled is
	// left alone. Until 10a.12 loads a real character this is the linked player's kit.
	private static void GiveStartingKit(Player p)
	{
		// TRS_LINKED_KIT=capture (the capture kit's fixture, copies only): no random prefixes (the vanilla run has none, so the use
		// speeds are comparable) and 99 torches in slot 3 for the cave scene's held light.
		bool capture = Environment.GetEnvironmentVariable("TRS_LINKED_KIT") == "capture";
		int[] kit = capture ? new[] { 3507, 3509, 3506, 8 } : new[] { 3507, 3509, 3506 };
		for (int i = 0; i < kit.Length; i++)
		{
			if (p.inventory[i].type != 0) continue;
			p.inventory[i].SetDefaults(kit[i]);
			if (!capture) p.inventory[i].Prefix(-1);
			else if (kit[i] == 8) p.inventory[i].stack = 99;
		}
		p.statLifeMax = 100; p.statLife = 100;
	}

	// ---- Plan 72, 10a.11 (b): the client's input of this tick, applied to the linked player ----------------------------------------
	// The words are the 80-byte PlayerLocalInput the transport read (HostTransport.Last): controls u32 at 4, requests u32 at 8, light
	// bits at 12, command count at 13 and four 16-byte records from 16. The pointer is the aim frame (HostTransport.Aim*).
	// The controls enter as vanilla's keyboard does: into PlayerInput.Triggers.Current (Player.Update_ReadInput then runs
	// ResetControls and CopyInto for the local player, so jump, items, the inventory key and the rest take vanilla's own path; the
	// edges come from Triggers.Update). The pointer sets Main.mouseX/mouseY, Main.screenPosition (so MouseWorld is the client's) and
	// the mouse buttons. Hotbar selection is the kind 24 record (below). Before the first up-frame the words are zero.
	internal static uint WireControls, WireRequests;
	internal static byte WireLightBits;
	private static bool _prevLeft, _prevRight;
	// Test hook (LINKED_APPLY_LOG=1): one line per tick that changes anything.
	private static readonly bool _log = PortDiagEnv.Get("LINKED_APPLY_LOG") == "1";

	private static void ApplyInput()
	{
		byte[] f = HostTransport.Last;
		uint controls = BitConverter.ToUInt32(f, 4), requests = BitConverter.ToUInt32(f, 8);
		WireControls = controls; WireRequests = requests; WireLightBits = f[12];
		Player p = Main.player[SyntheticPlayer.Slot];
		if (p == null) return;
		TriggersPack t = PlayerInput.Triggers;
		if (t.Current.KeyStatus.Count == 0) t.Initialize();
		t.Reset();
		TriggersSet c = t.Current;
		bool B(uint bit) => (controls & bit) != 0;
		c.Up = B(SimInput.Up); c.Down = B(SimInput.Down); c.Left = B(SimInput.Left); c.Right = B(SimInput.Right);
		c.Jump = B(SimInput.Jump); c.Grapple = B(SimInput.Hook); c.SmartSelect = B(SimInput.Torch); c.SmartCursor = B(SimInput.Smart);
		c.QuickMount = B(SimInput.Mount); c.QuickHeal = B(SimInput.QuickHeal); c.QuickMana = B(SimInput.QuickMana);
		c.Dash = B(SimInput.Dash); c.ArmorSetAbility = B(SimInput.ArmorSetAbility); c.Inventory = B(SimInput.Inv);
		c.Throw = B(SimInput.Throw); c.OpenCreativePowersMenu = B(SimInput.CreativeMenu);
		c.MapZoomIn = B(SimInput.MapZoomIn); c.MapZoomOut = B(SimInput.MapZoomOut); c.MapAlphaUp = B(SimInput.MapAlphaUp);
		c.MapAlphaDown = B(SimInput.MapAlphaDown); c.MapFull = B(SimInput.MapFullScreen); c.MapStyle = B(SimInput.MapStyle);
		// The use bits are the client's CopyInto result (mouse left past the interface gate, mouse right): back into the triggers.
		c.MouseLeft = B(SimInput.UseItem); c.MouseRight = B(SimInput.UseTile);
		t.Update();
		if (HostTransport.HasAim)
		{
			Main.mouseX = HostTransport.AimMouseX; Main.mouseY = HostTransport.AimMouseY;
			Main.screenPosition = new Vector2(HostTransport.AimWorldX - Main.mouseX, HostTransport.AimWorldY - Main.mouseY);
		}
		Main.mouseLeftRelease = !_prevLeft; Main.mouseRightRelease = !_prevRight;
		Main.mouseLeft = c.MouseLeft; Main.mouseRight = c.MouseRight;
		_prevLeft = c.MouseLeft; _prevRight = c.MouseRight;
		// Item 3: the client's shift and control keys as Main.keyState (linked scope only; ItemSlot.ShiftInUse and ControlInUse read it).
		var keys = new System.Collections.Generic.List<Microsoft.Xna.Framework.Input.Keys>();
		if ((requests & SimInput.ShiftHeldReq) != 0) keys.Add(Microsoft.Xna.Framework.Input.Keys.LeftShift);
		if ((requests & SimInput.ControlHeldReq) != 0) keys.Add(Microsoft.Xna.Framework.Input.Keys.LeftControl);
		Main.keyState = new Microsoft.Xna.Framework.Input.KeyboardState(keys.ToArray());
		Main.blockMouse = (requests & SimInput.BlockMouseReq) != 0;
		p.mouseInterface = (requests & SimInput.MouseInterfaceReq) != 0;
		int count = Math.Min((int)f[13], 4);
		for (int k = 0; k < count; k++) ApplyCommand(p, f, 16 + 16 * k);
		if (_log && (controls != 0 || count != 0)) Console.WriteLine("[LINKED] input controls 0x" + controls.ToString("x") + " requests 0x" + requests.ToString("x") + " commands " + count + " mouse " + Main.mouseX + "," + Main.mouseY + " world " + Main.MouseWorld);
	}

	// Kinds 3 and 4 (the left and right click of a slot, ItemSlot.LeftClick and RightClick on the owner's inventory or the open chest or
	// bank): the click's Main state is set from the record's flags and the managed ItemSlot method runs, as vanilla's draw would call it;
	// its rewritten wrapper then builds the entry's arguments from that state (PlayerSlotCalls.RunSlotLeft and RunSlotRight). Kind 4's third
	// int packs the flags (bits 0 to 8) and the client clocks superFastStack, stackDelay and stackSplit (u56_slot.rs pack_right_word).
	private static void ApplySlotClick(Player p, int kind, int context, int slot, int word)
	{
		Item[] inv = null;
		switch (context)
		{
		case 0: case 2: inv = p.inventory; break;
		case 3: if (p.chest >= 0 && p.chest < Main.chest.Length && Main.chest[p.chest] != null) inv = Main.chest[p.chest].item; break;
		case 4: inv = p.bank.item; break;
		case 32: inv = p.bank4.item; break;
		}
		if (inv == null || slot < 0 || slot >= inv.Length) { if (_log) Console.WriteLine("[LINKED] slot click kind " + kind + " context " + context + " slot " + slot + " ignored"); return; }
		bool l = Main.mouseLeft, r = Main.mouseRight, lr = Main.mouseLeftRelease, rr = Main.mouseRightRelease;
		if (kind == 3)
		{
			Main.mouseLeft = (word & SlotCall.LeftMouseLeft) != 0;
			Main.mouseLeftRelease = (word & SlotCall.LeftMouseLeftRelease) != 0;
			Terraria.UI.ItemSlot.LeftClick(inv, context, slot);
		}
		else
		{
			Main.mouseRight = (word & SlotCall.FlagMouseRight) != 0;
			Main.mouseRightRelease = (word & SlotCall.FlagMouseRightRelease) != 0;
			Main.superFastStack = (word >> 8) & 0xFF; Main.stackDelay = (word >> 16) & 0xFF; Main.stackSplit = (word >> 24) & 0xFF;
			Terraria.UI.ItemSlot.RightClick(inv, context, slot);
		}
		Main.mouseLeft = l; Main.mouseRight = r; Main.mouseLeftRelease = lr; Main.mouseRightRelease = rr;
		if (_log) Console.WriteLine("[LINKED] slot click kind " + kind + " context " + context + " slot " + slot + " mouseItem " + Main.mouseItem.type + "x" + Main.mouseItem.stack);
	}

	// Kinds 2 and 5 to 12 (favourite toggle, trash, equip, hide icons, chest buttons, inventory sort, shop buy, craft, reforge): the
	// native entry is run with the record's ints as the arguments (kind 5 unpacks its word as u56_slot.rs alt_entry_args does) and the
	// carried item (and the trash row for kind 5) as the loose rows, as the managed wrappers pack them. A decline does nothing here:
	// the client sent the record only for a click its own checks accepted, and vanilla's managed body needs the draw's mouse state.
	/// Capture-only (CensusEvents `craft`, `reforge`): one slot command as the up-frame's records bring it.
	internal static void SlotCommand(Player p, int kind, int i0, int i1, int i2)
	{
		byte[] f = new byte[16];
		BitConverter.TryWriteBytes(f.AsSpan(0), (ushort)kind);
		BitConverter.TryWriteBytes(f.AsSpan(4), i0); BitConverter.TryWriteBytes(f.AsSpan(8), i1); BitConverter.TryWriteBytes(f.AsSpan(12), i2);
		ApplyCommand(p, f, 0);
	}

	private static void ApplySlotEntry(Player p, int kind, int i0, int i1, int i2)
	{
		bool ran;
		switch (kind)
		{
		case 8: ran = PlayerBridge.RunChestButton(p, i0, () => { }); break;
		case 9: ran = PlayerBridge.RunInvSort(p, () => { }); break;
		default:
		{
			int entry = kind switch { 2 => PlayerEntry.SlotToggle, 5 => PlayerEntry.SlotAlt, 6 => PlayerEntry.SlotEquip, 7 => PlayerEntry.SlotHide, 10 => 904, 11 => 905, _ => 906 };
			PlayerArgs a = default;
			a.I(i0); a.I(i1);
			if (kind == 5) { a.I(i2 & 0xFF); a.I((i2 >> 8) & 0xFFFF); } else a.I(i2);
			a.Loose0 = Main.mouseItem;
			if (kind == 5) { a.Loose1 = p.trashItem; a.MaxRowPlus1 = PlayerBridge.ItemRowLoose0 + 2; }
			else a.MaxRowPlus1 = PlayerBridge.ItemRowLoose0 + 1;
			ran = PlayerBridge.Wants(p, entry) && PlayerBridge.RunEntry(p, entry, ref a);
			// Plan 72 10b-11: the crafts entry 905 declines (quick craft, rolls, banks, zones) run through the native CraftItem.
			if (!ran && kind == 11) ran = ItemFxBridge.LinkedCraft(p, i0, i1, i2);
			break;
		}
		}
		if (_log) Console.WriteLine("[LINKED] slot command kind " + kind + " -> " + (ran ? "ran" : "declined"));
	}

	// One command record: kind u16 at +0, ints i32 x 3 at +4. Kinds 13 to 27 are the entries 894 + kind, whose arguments are the three
	// ints as they are (respawn skip, NPC talk and the elder slime, hair, dresser, pylon, emote, power, sacrifice, clear-new, hotbar,
	// banner, quick stack, NPC interact). Kind 1 (hotbar lock) is read by the native player module from the record (BuildInput copies
	// the up-frame's records into Local). Kinds 2 to 12 (the slot clicks, chest buttons, sort, shop, craft, reforge) take the managed
	// wrappers' arguments (the carried item row) and are not dispatched here: named in plan 72 "10a.11 status".
	private static void ApplyCommand(Player p, byte[] f, int at)
	{
		int kind = f[at] | (f[at + 1] << 8);
		if (kind == 3 || kind == 4) { ApplySlotClick(p, kind, BitConverter.ToInt32(f, at + 4), BitConverter.ToInt32(f, at + 8), BitConverter.ToInt32(f, at + 12)); return; }
		if ((kind >= 5 && kind <= 12) || kind == 2) { ApplySlotEntry(p, kind, BitConverter.ToInt32(f, at + 4), BitConverter.ToInt32(f, at + 8), BitConverter.ToInt32(f, at + 12)); return; }
		if (kind == 28 || kind == 29) { ApplyHousing(kind, BitConverter.ToInt32(f, at + 4), BitConverter.ToInt32(f, at + 8), BitConverter.ToInt32(f, at + 12)); return; }
		if (kind < 13 || kind > 27) return;
		PlayerArgs a = default;
		a.I(BitConverter.ToInt32(f, at + 4)); a.I(BitConverter.ToInt32(f, at + 8)); a.I(BitConverter.ToInt32(f, at + 12));
		bool ran = PlayerBridge.RunEntry(p, 894 + kind, ref a);
		if (_log) Console.WriteLine("[LINKED] command kind " + kind + " entry " + (894 + kind) + " -> " + (ran ? "ran" : "declined"));
	}

	// Plan 72 10b-12c (user decision 2026-12-23). Kind 28: the right click on a house banner, `WorldGen.kickOut(npc)`; ints npc. Kind 29: a click
	// with an NPC on the cursor; ints x, y, npc: `Main.TryMovingNPC` (`MoveTownNPC`, then `moveRoom`; the client plays the sound and drops the NPC
	// when `TownFeed.Accepted` moves), or, for npc -1, `Main.PerformHousingCheck` without the check's particles.
	private static void ApplyHousing(int kind, int i0, int i1, int i2)
	{
		int n = kind == 28 ? i0 : i2;
		bool query = kind == 29 && n == -1;
		if (!query && (n < 0 || n >= Main.maxNPCs || !Main.npc[n].active || !Main.npc[n].townNPC)) return;
		if (kind == 28) WorldGen.kickOut(n);
		else if (!WorldGen.InWorld(i0, i1, 10)) return;
		else if (query)
		{
			if (WorldGen.MoveTownNPC(i0, i1, -1)) Main.NewText(Lang.inter[39].Value, Terraria.Chat.ChatColors.ServerMessage);
		}
		else if (WorldGen.MoveTownNPC(i0, i1, n)) { WorldGen.moveRoom(i0, i1, n); TownFeed.Accepted++; }
		if (_log) Console.WriteLine("[LINKED] housing command " + kind + " " + i0 + " " + i1 + " " + i2 + " accepted " + TownFeed.Accepted);
	}

	// The manager and the advisor are created as vanilla's client Initialize does (`Main.cs` 10811-10812; the dedicated host never runs
	// that code). AchievementInitializer.Load then registers the achievements (the netMode gate opens under AchievementsOn). The
	// completion event goes to the popup feed (0x86, record type 4); the chat line and the sound are vanilla's own subscription.
	private static void EnableAchievements()
	{
		AchievementsOn = true;
		const BindingFlags flags = BindingFlags.NonPublic | BindingFlags.Instance;
		typeof(Main).GetField("_achievements", flags).SetValue(Main.instance, new Terraria.Achievements.AchievementManager());
		typeof(Main).GetField("_achievementAdvisor", flags).SetValue(Main.instance, new Terraria.UI.AchievementAdvisor());
		Terraria.Initializers.AchievementInitializer.Load();
		Main.Achievements.OnAchievementCompleted += Terraria.PortDiag.PopupFeed.NewAchievement;
		Console.WriteLine("[HOST] linked achievements: manager on, registered in place of the netMode 2 gate");
	}

	// The tile hovers of this tick (Main.DoUpdate line 17603 runs LookForTileInteractions after the player update; the host's player update is
	// the native one, which does not call it): sign hover and bubble, the cursor icons. Main.MouseOversClear's sign part first (the client's
	// draw clears them in vanilla). Rewriter mode linked-tile-look opens the method's netMode 2 gate for the linked local player.
	// RemadeChatMonitor.AddNewMessage on the linked host (rewriter mode linked-chat): a ChatMessageContainer without SetContents' wrapping (that
	// needs the fonts a dedicated server does not have): OriginalText, colour, width limit and 600 ticks. The client wraps it for itself.
	private static readonly FieldInfo _cmMessages = typeof(Terraria.GameContent.UI.Chat.RemadeChatMonitor).GetField("_messages", BindingFlags.NonPublic | BindingFlags.Instance);
	private static readonly FieldInfo _cmColor = typeof(Terraria.UI.Chat.ChatMessageContainer).GetField("_color", BindingFlags.NonPublic | BindingFlags.Instance);
	private static readonly FieldInfo _cmWidth = typeof(Terraria.UI.Chat.ChatMessageContainer).GetField("_widthLimitInPixels", BindingFlags.NonPublic | BindingFlags.Instance);
	private static readonly FieldInfo _cmTime = typeof(Terraria.UI.Chat.ChatMessageContainer).GetField("_timeLeft", BindingFlags.NonPublic | BindingFlags.Instance);
	private static readonly FieldInfo _cmPrepared = typeof(Terraria.UI.Chat.ChatMessageContainer).GetField("_prepared", BindingFlags.NonPublic | BindingFlags.Instance);
	private static readonly FieldInfo _cmParsed = typeof(Terraria.UI.Chat.ChatMessageContainer).GetField("_parsedText", BindingFlags.NonPublic | BindingFlags.Instance);
	private static readonly FieldInfo _cmLastWidth = typeof(Terraria.GameContent.UI.Chat.RemadeChatMonitor).GetField("_lastChatWidthLimit", BindingFlags.NonPublic | BindingFlags.Instance);
	internal static string ChatLines(int max)
	{
		var l = (System.Collections.IList)_cmMessages.GetValue(Main.chatMonitor);
		var s = new System.Text.StringBuilder(l.Count + " lines");
		for (int i = 0; i < l.Count && i < max; i++) { var c = (Terraria.UI.Chat.ChatMessageContainer)l[i]; s.Append(" | " + c.OriginalText.Replace("\n", "\\n") + " " + _cmColor.GetValue(c)); }
		return s.ToString();
	}

	internal static bool AddChatLine(Terraria.GameContent.UI.Chat.RemadeChatMonitor monitor, string text, Color color, int widthLimit)
	{
		if (!Active || _cmMessages == null) return false;
		var list = (System.Collections.IList)_cmMessages.GetValue(monitor);
		var c = new Terraria.UI.Chat.ChatMessageContainer();
		c.OriginalText = text;
		// Main.DoUpdate runs monitor.Update on the host: the container is marked prepared with no lines (Refresh would wrap with a font the
		// server does not have), and the monitor's width-limit memory is current (a change would unprepare a width -1 line).
		_cmPrepared.SetValue(c, true); _cmParsed.SetValue(c, new System.Collections.Generic.List<Terraria.UI.Chat.TextSnippet[]>());
		_cmLastWidth.SetValue(monitor, Main.ChatLineWidthLimit);
		_cmColor.SetValue(c, color); _cmWidth.SetValue(c, widthLimit); _cmTime.SetValue(c, 600);
		list.Insert(0, c);
		while (list.Count > 500) list.RemoveAt(list.Count - 1);
		return true;
	}
	// Capture-only (census arena, plan 72 round 8): TRS_LINKED_EVENTS=<script> runs the events of a capture script on the host: `arena` at the first
	// tick, then `tele X Y`, `equip SLOT TYPE`, `buffs ID:TIME,...`, `kill`, `respawntimer N` at script tick T = N + 29 host ticks after the first
	// non-zero controls (the same alignment as TRS_LINKED_KILL_TICK; the probe applies the same lines at script tick T). Keys and grabs stay with
	// the client's TRS_INPUT_SCRIPT. No wire change.
	private static List<(int Tick, string[] Words)> _events;
	private static int _evCount, _evNext;
	private static bool _evArena;

	private static void RunScriptEvents()
	{
		if (_events == null)
		{
			_events = new List<(int, string[])>();
			string path = Environment.GetEnvironmentVariable("TRS_LINKED_EVENTS");
			if (!string.IsNullOrEmpty(path) && System.IO.File.Exists(path))
				foreach (string raw in System.IO.File.ReadAllLines(path))
				{
					string[] w = raw.Split('#')[0].Split((char[])null, StringSplitOptions.RemoveEmptyEntries);
					if (w.Length < 2 || !int.TryParse(w[0], out int t)) continue;
					if (CensusEvents.IsEvent(w[1])) _events.Add((t, w.Skip(1).ToArray()));
				}
			{ var sorted = _events.OrderBy(e => e.Tick).ToList(); _events.Clear(); _events.AddRange(sorted); } // stable: events of one tick keep the script order
		}
		if (_events.Count == 0) return;
		if (!_evArena) { _evArena = true; if (_events.Exists(e => e.Words[0] == "arena")) { CensusEvents.Run(Main.player[SyntheticPlayer.Slot], new[] { "arena" }); } }
		if (_evCount == 0 && WireControls == 0) return;
		_evCount++;
		// Events of a script tick land before the inputs of that tick take effect, as in the probe (VanillaCaptureProbe.Apply runs them
		// before the update). `+ 31 - 1` still left them one tick late (10b-0a: a tele showed at t0 + 1, a fall ran a tick behind, and
		// the wings, equipped a tick after the jump started, never got their flight time); `+ 31` lands them on vanilla's tick.
		int scriptTick = _evCount + 31;
		Player p = Main.player[SyntheticPlayer.Slot];
		while (_evNext < _events.Count && _events[_evNext].Tick <= scriptTick)
		{
			string[] a = _events[_evNext++].Words;
			Console.WriteLine("[HOST] event @" + scriptTick + " " + string.Join(" ", a) + " (life " + p.statLife + " dead " + p.dead + " pos " + p.position + ")");
			if (a[0] != "arena") CensusEvents.Run(p, a);
		}
	}

	private static int _achTick = -2, _achCount, _killTick = -2, _killCount;
	internal static void LookTiles()
	{
		if (!Active) return;
		Player p = Main.player[SyntheticPlayer.Slot];
		if (p == null || !p.active) return;
		Main.signHover = -1; Main.signBubble = false;
		// Capture kit only (TRS_LINKED_ACH_TICK=n, copies): the town-NPC-arrival progression event n ticks after the first key of the script (the vanilla run gets it
		// from its own random arrival), so the popup and its chat line can be compared.
		if (_achTick == -2) _achTick = int.TryParse(Environment.GetEnvironmentVariable("TRS_LINKED_ACH_TICK"), out int at) ? at : -1;
		if (_achTick >= 0 && Environment.GetEnvironmentVariable("TRS_DEBUG_SIGN") == "1") Console.WriteLine("[ach] count " + _achCount + " controls " + WireControls);
		if (_achTick >= 0 && (_achCount > 0 || WireControls != 0) && ++_achCount == _achTick) global::Terraria.GameContent.Achievements.AchievementsHelper.NotifyProgressionEvent(8);
		RunScriptEvents();
		// Capture-only (death scene): TRS_LINKED_KILL_TICK=N kills the linked player N ticks after the first non-zero controls (the vanilla
		// probe's CAP_KILL kills at a script tick), through the player's own KillMe (dust, gore, tombstone, coins, the death text).
		if (_killTick == -2) _killTick = int.TryParse(Environment.GetEnvironmentVariable("TRS_LINKED_KILL_TICK"), out int kt) ? kt : -1;
		if (_killTick >= 0 && (_killCount > 0 || WireControls != 0) && ++_killCount == _killTick)
		{
			Player kp = Main.player[SyntheticPlayer.Slot];
			kp.KillMe(global::Terraria.DataStructures.PlayerDeathReason.ByOther(0), 9999.0, 0);
			// Capture-only: fixed part velocities (vanilla draws them from Main.rand), so the two sides can be compared per tick.
			kp.headVelocity = new Vector2(1.5f, -3f); kp.bodyVelocity = new Vector2(-1.5f, -2f); kp.legVelocity = new Vector2(0.5f, -3.5f);
			Console.WriteLine("[HOST] grab kill: player dead " + kp.dead + " respawnTimer " + kp.respawnTimer + " difficulty " + kp.difficulty + " items " + System.Linq.Enumerable.Count(Main.item, it => it != null && it.active && it.type > 0) + " projectiles " + string.Join(",", System.Linq.Enumerable.Select(System.Linq.Enumerable.Where(Main.projectile, pr => pr.active), pr => pr.type)));
		}
		p.LookForTileInteractions();
	}

	internal static void End()
	{
		if (!Active) return;
		// Main.DoUpdate updates the chat right after this: a width that changed since a line came in would unprepare the line (see AddChatLine).
		// (A new world says something at its first tick, before the client's window size is known.)
		if (Main.chatMonitor is Terraria.GameContent.UI.Chat.RemadeChatMonitor chat) _cmLastWidth?.SetValue(chat, Main.ChatLineWidthLimit);
		Main.myPlayer = _savedMyPlayer;
		Active = false;
	}
}
