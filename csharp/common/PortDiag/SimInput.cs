using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Platform step 1b (plans/63): every input that reaches a player is recorded as a typed PlayerInput (and the state part
// of MessageBuffer case 13 as a PlayerSync) on the simulation interface, at the point vanilla wrote the fields:
// * FromLocal: the end of Player.Update_ReadInput (the local player; rewriter mode `sim-input`);
// * FromNetwork: the end of MessageBuffer case 13 (a remote player's packet; rewriter mode `sim-input`);
// * FromScript: the oracle's scripts (PlayerCensus, ORACLE_INPUT), after they set the synthetic player's controls.
// Recording reads the fields only, so the game is unchanged. Apply writes a PlayerInput back into a Player: the path a
// native client's input takes (platform step 9); nothing calls it yet.
internal static unsafe class SimInput
{
	internal const byte Local = 0, Network = 1, Script = 2;

	internal const uint Up = 1u << 0, Down = 1u << 1, Left = 1u << 2, Right = 1u << 3, Jump = 1u << 4, UseItem = 1u << 5,
		UseTile = 1u << 6, Throw = 1u << 7, Hook = 1u << 8, Torch = 1u << 9, Smart = 1u << 10, Mount = 1u << 11,
		QuickHeal = 1u << 12, QuickMana = 1u << 13, Dash = 1u << 14, ArmorSetAbility = 1u << 15, Inv = 1u << 16,
		CreativeMenu = 1u << 17, MapZoomIn = 1u << 18, MapZoomOut = 1u << 19, MapAlphaUp = 1u << 20, MapAlphaDown = 1u << 21,
		MapFullScreen = 1u << 22, MapStyle = 1u << 23, Pulley = 1u << 24, Shield = 1u << 25, DownHold = 1u << 26,
		HoverUp = 1u << 27, HoverDown = 1u << 28,
		// Plan 69, 7g6 s6: the client's reading of DontStarveDarknessDamageDealer.IsPlayerSafe (a client-decided value).
		DarkKnown = 1u << 29, DarkSafe = 1u << 30,
		// Plan 70, 8c1 part 9 (decision 2026-12-12): the gamepad idle reading of the smart cursor (local player only).
		GamepadIdle = 1u << 31;
	// Plan 70, 8c1 part 9: WiresUI.Settings.ToolMode (MultiToolMode, 6 bits: Cutter = 32) as a value in `requests` bits 8 to 13 (part 12: 6 bits).
	internal const int ToolModeShift = 8;
	// Plan 70, 8c1 part 10: PlayerInput.UsingGamepad as `requests` bit 6 (REQ_USING_GAMEPAD).
	internal const uint UsingGamepadReq = 1u << 6;
	// Plan 70, 8c1 part 11 (decision A, 2026-12-12): Main.SmartCursorIsUsed as `requests` bit 7 (REQ_SMART_CURSOR_IS_USED).
	internal const uint SmartCursorIsUsedReq = 1u << 7;
	// Plan 70, 8d2a (decision 36, 2026-12-13): the shift and control keys held, as vanilla's Main.keyState reads (local player only).
	internal const uint ShiftHeldReq = 1u << 15, ControlHeldReq = 1u << 16;
	// Plan 71, 9f1 (decision D10, approved 2026-12-17): Player.mouseInterface as requests bit 17 (REQ_MOUSE_INTERFACE) and
	// Main.blockMouse as bit 18 (REQ_BLOCK_MOUSE), the local player only. Read-only, as the rest of Capture.
	internal const uint MouseInterfaceReq = 1u << 17, BlockMouseReq = 1u << 18;

	private static readonly sbyte[] _dark = new sbyte[256];
	private static readonly uint[] _darkTick = new uint[256];

	/// The darkness reading of this tick's input for `p` (DarkKnown and DarkSafe): 1 safe, 0 not safe, -1 none. The rewritten
	/// IsPlayerSafe (rewriter mode dark-safe) takes it before it reads the light itself.
	internal static int ClientDarkSafe(Player p)
	{
		int i = p.whoAmI;
		return i >= 0 && i < 256 && _darkTick[i] == Main.GameUpdateCount + 1 ? _dark[i] : -1;
	}

	// Plan 69, 7g6: the owning client's other light readings (the input's LightBits, CubeProj, WingLight).
	internal const byte LbPlayerKnown = 1, LbPlayerDark = 2, LbCubeKnown = 4, LbCubeDark = 8, LbWingKnown = 16;
	// Plan 70, 8c1 part 6 (decision 2026-12-12): the client's SmartAxeAfterPickaxe option and Main.IsCameraTrackingObject,
	// the local player's only. They are not readings: they never set the SetLights state (the known bits decide that).
	internal const byte LbSmartAxeAfterPickaxe = 32, LbCameraTrackingObject = 64;
	// Plan 70, 8c1 part 9 (decision 2026-12-12): SmartCursorSettings.SmartBlocksEnabled, the local player's only.
	internal const byte LbSmartBlocks = 128;
	private static readonly byte[] _lb = new byte[256];
	private static readonly short[] _cube = new short[256];
	private static readonly float[] _wing = new float[256];
	private static readonly uint[] _lbTick = new uint[256];

	private static void SetLights(int i, byte bits, short cube, float wing)
	{
		_lb[i] = bits; _cube[i] = cube; _wing[i] = wing; _lbTick[i] = Main.GameUpdateCount + 1;
	}

	/// The Companion Cube's reading for `proj` of this tick's input of its owner: true when present (cubeDark: the light at
	/// the cube is under 0.15, playerDark: the same at the owner).
	internal static bool ClientCubeDark(Projectile proj, out bool cubeDark, out bool playerDark)
	{
		cubeDark = playerDark = false;
		int o = proj.owner;
		if (o < 0 || o >= 256 || _lbTick[o] != Main.GameUpdateCount + 1) return false;
		byte b = _lb[o];
		if ((b & (LbPlayerKnown | LbCubeKnown)) != (LbPlayerKnown | LbCubeKnown) || _cube[o] != proj.whoAmI) return false;
		cubeDark = (b & LbCubeDark) != 0; playerDark = (b & LbPlayerDark) != 0;
		return true;
	}

	/// HeroicisWingDust's remapped light (0 to 1) of this tick's input of `p`, or -1 when there is none.
	internal static float ClientWingLight(Player p)
	{
		int i = p.whoAmI;
		return i >= 0 && i < 256 && _lbTick[i] == Main.GameUpdateCount + 1 && (_lb[i] & LbWingKnown) != 0 ? _wing[i] : -1f;
	}

	private static void SetDark(int i, bool safe)
	{
		_dark[i] = (sbyte)(safe ? 1 : 0);
		_darkTick[i] = Main.GameUpdateCount + 1;
	}

	internal static void FromLocal(Player p, int i)
	{
		if (!SimHost.On || i != Main.myPlayer || p.isControlledByFilm) return;
		Record(p, Local);
	}

	internal static void FromNetwork(Player p)
	{
		if (!SimHost.On) return;
		Record(p, Network);
		var s = new SimHost.NativePlayerSync
		{
			Player = p.whoAmI,
			PositionX = p.position.X, PositionY = p.position.Y, VelocityX = p.velocity.X, VelocityY = p.velocity.Y,
			Mount = p.mount.Active ? p.mount.Type : -1,
			Ghost = (byte)(p.ghost ? 1 : 0),
			VortexStealthActive = (byte)(p.vortexStealthActive ? 1 : 0),
		};
		SimHost.trs_sim_record_sync(&s);
	}

	internal static void FromScript(Player p)
	{
		if (!SimHost.On) return;
		Record(p, Script);
	}

	private static void Record(Player p, byte source)
	{
		var input = Capture(p, source);
		SimHost.trs_sim_record_input(&input);
	}

	internal static SimHost.NativePlayerInput Capture(Player p, byte source)
	{
		uint c = 0;
		void Bit(bool on, uint bit) { if (on) c |= bit; }
		Bit(p.controlUp, Up); Bit(p.controlDown, Down); Bit(p.controlLeft, Left); Bit(p.controlRight, Right);
		Bit(p.controlJump, Jump); Bit(p.controlUseItem, UseItem); Bit(p.controlUseTile, UseTile); Bit(p.controlThrow, Throw);
		Bit(p.controlHook, Hook); Bit(p.controlTorch, Torch); Bit(p.controlSmart, Smart); Bit(p.controlMount, Mount);
		Bit(p.controlQuickHeal, QuickHeal); Bit(p.controlQuickMana, QuickMana); Bit(p.controlDash, Dash);
		Bit(p.controlArmorSetAbility, ArmorSetAbility); Bit(p.controlInv, Inv); Bit(p.controlCreativeMenu, CreativeMenu);
		Bit(p.mapZoomIn, MapZoomIn); Bit(p.mapZoomOut, MapZoomOut); Bit(p.mapAlphaUp, MapAlphaUp); Bit(p.mapAlphaDown, MapAlphaDown);
		Bit(p.mapFullScreen, MapFullScreen); Bit(p.mapStyle, MapStyle); Bit(p.pulley, Pulley); Bit(p.shieldRaised, Shield);
		Bit(p.controlDownHold, DownHold); Bit(p.tryKeepingHoveringUp, HoverUp); Bit(p.tryKeepingHoveringDown, HoverDown);
		bool local = p.whoAmI == Main.myPlayer;
		// The local player's own client reads the light (the host client's engine, or the native client's light map).
		if (source == Local && !Main.dedServ)
		{
			bool safe = Lighting.GetColor((int)p.Center.X / 16, (int)p.Center.Y / 16).ToVector3().Length() >= 0.1f;
			c |= DarkKnown | (safe ? DarkSafe : 0u);
			SetDark(p.whoAmI, safe);
		}
		byte lb = 0; short cubeProj = -1; float wing = 0f;
		byte smart = 0;
		if (local)
		{
			if (Player.SmartCursorSettings.SmartAxeAfterPickaxe) smart |= LbSmartAxeAfterPickaxe;
			if (Main.IsCameraTrackingObject) smart |= LbCameraTrackingObject;
			if (Player.SmartCursorSettings.SmartBlocksEnabled) smart |= LbSmartBlocks;
		}
		// Step_Pickaxe_MineSolids' gamepad test (SmartCursorHelper.cs 2369-2374), read on the local player only.
		if (local && GameInput.PlayerInput.UsingGamepad)
		{
			Vector2 nav = GameInput.PlayerInput.Triggers.Current.GetNavigatorDirections();
			if (nav == Vector2.Zero && GameInput.PlayerInput.GamepadThumbstickLeft.Length() < 0.05f && GameInput.PlayerInput.GamepadThumbstickRight.Length() < 0.05f)
				c |= GamepadIdle;
		}
		uint requests = 0;
		if (local)
		{
			requests = ((uint)(int)Terraria.GameContent.UI.WiresUI.Settings.ToolMode & 0x3Fu) << ToolModeShift;
			// Plan 70, 8c1 part 10 (decision 2026-12-12): PlayerInput.UsingGamepad (vanilla's static; the local player only).
			if (GameInput.PlayerInput.UsingGamepad) requests |= UsingGamepadReq;
			// Plan 70, 8c1 part 11 (decision A): Main.SmartCursorIsUsed, the persistent smart cursor toggle (local player only).
			if (Main.SmartCursorIsUsed) requests |= SmartCursorIsUsedReq;
			// Plan 70, 8d2a (decision 36): Main.keyState.PressingShift() / PressingControl(), as ItemSlot.ShiftInUse and ControlInUse read them.
			if (Main.keyState.PressingShift()) requests |= ShiftHeldReq;
			if (Main.keyState.PressingControl()) requests |= ControlHeldReq;
			if (p.mouseInterface) requests |= MouseInterfaceReq;
			if (Main.blockMouse) requests |= BlockMouseReq;
		}
		if (source == Local && !Main.dedServ)
		{
			// The Companion Cube (type 653) of this player: the light at the cube and at the player (AI_067's reading).
			for (int k = 0; k < Main.maxProjectiles; k++)
			{
				Projectile q = Main.projectile[k];
				if (q.active && q.owner == p.whoAmI && q.type == 653)
				{
					bool here = Lighting.GetColor((int)q.Center.X / 16, (int)q.Center.Y / 16).ToVector3().Length() < 0.15f;
					bool there = Lighting.GetColor((int)p.Center.X / 16, (int)p.Center.Y / 16).ToVector3().Length() < 0.15f;
					lb |= (byte)(LbPlayerKnown | LbCubeKnown | (here ? LbCubeDark : 0) | (there ? LbPlayerDark : 0));
					cubeProj = (short)k;
					break;
				}
			}
			// HeroicisWingDust's lightness at the mounted centre.
			wing = Utils.Remap(Main.rgbToHsl(Lighting.GetColor(p.MountedCenter.ToTileCoordinates())).Z, 0.2f, 0.4f, 0f, 1f);
			lb |= LbWingKnown;
			SetLights(p.whoAmI, lb, cubeProj, wing);
		}
		// Plan 72, 10a.11: the linked player's client-decided words come from the wire (the host has no keyboard, no gamepad and no light map
		// of its own): the requests and light bits as sent, with the dark and gamepad-idle readings of the controls. Unlinked: unchanged.
		if (local && LinkedLocal.Active)
		{
			requests = LinkedLocal.WireRequests;
			c |= LinkedLocal.WireControls & (DarkKnown | DarkSafe | GamepadIdle);
			smart = LinkedLocal.WireLightBits;
			lb = 0;
		}
		var words = new SimHost.NativePlayerInput
		{
			Player = p.whoAmI,
			Source = source,
			Controls = c,
			Requests = requests,
			Direction = (sbyte)p.direction,
			PulleyDir = p.pulleyDir,
			GravDir = p.gravDir,
			SelectedItem = p.selectedItem,
			MouseWorldX = local ? Main.MouseWorld.X : 0f,
			MouseWorldY = local ? Main.MouseWorld.Y : 0f,
			LightBits = (byte)(lb | smart),
			CubeProj = cubeProj,
			WingLight = wing,
		};
		// 8d1a3 (plan 70, decision 29): the local player's words are also the player module's channel (BuildInput).
		if (source == Local && local) _localWords = words;
		return words;
	}

	// The last words Capture built for the local player (zero before the first capture). The player module's channel
	// (PlayerWorldInput.local) is packed from these, so it sees the same values as the sim's record of the tick.
	private static SimHost.NativePlayerInput _localWords;
	internal static SimHost.NativePlayerInput LocalWords => _localWords;

	// Write the control part of `input` into `p` (the fields Capture reads; requests and the shield are actions, left to
	// the caller).
	internal static void Apply(Player p, in SimHost.NativePlayerInput input)
	{
		uint c = input.Controls;
		bool B(uint bit) => (c & bit) != 0;
		if (B(DarkKnown) && p.whoAmI >= 0 && p.whoAmI < 256) SetDark(p.whoAmI, B(DarkSafe));
		if ((input.LightBits & (LbPlayerKnown | LbCubeKnown | LbWingKnown)) != 0 && p.whoAmI >= 0 && p.whoAmI < 256) SetLights(p.whoAmI, input.LightBits, input.CubeProj, input.WingLight);
		p.controlUp = B(Up); p.controlDown = B(Down); p.controlLeft = B(Left); p.controlRight = B(Right);
		p.controlJump = B(Jump); p.controlUseItem = B(UseItem); p.controlUseTile = B(UseTile); p.controlThrow = B(Throw);
		p.controlHook = B(Hook); p.controlTorch = B(Torch); p.controlSmart = B(Smart); p.controlMount = B(Mount);
		p.controlQuickHeal = B(QuickHeal); p.controlQuickMana = B(QuickMana); p.controlDash = B(Dash);
		p.controlArmorSetAbility = B(ArmorSetAbility); p.controlInv = B(Inv); p.controlCreativeMenu = B(CreativeMenu);
		p.mapZoomIn = B(MapZoomIn); p.mapZoomOut = B(MapZoomOut); p.mapAlphaUp = B(MapAlphaUp); p.mapAlphaDown = B(MapAlphaDown);
		p.mapFullScreen = B(MapFullScreen); p.mapStyle = B(MapStyle); p.pulley = B(Pulley); p.controlDownHold = B(DownHold);
		p.tryKeepingHoveringUp = B(HoverUp); p.tryKeepingHoveringDown = B(HoverDown);
		p.direction = input.Direction;
		p.pulleyDir = input.PulleyDir;
		p.gravDir = input.GravDir;
	}
}

// Plan 70 8d2e E-a, kind G `CHEST_BUTTON` (command kind 8, decision 43): the wire format of the local command record (player.rs
// PLAYER_LOCAL_CMD_CHEST_BUTTON; the Rust side is u56_slot.rs CHEST_BUTTON_* and chest_button_entry_args). ints[0] is the button
// id (0 loot all, 1 deposit all, 2 quick stack, 3 restock, 4 sort); ints[1] and ints[2] are reserved and zero. The command slot
// holds four records (PlayerLocalInput), so at most four are read per tick. No live sender yet (8d2e Q5).
internal static class ChestButtonCommand
{
	internal const ushort Kind = 8;
	internal const int LootAll = 0, DepositAll = 1, QuickStack = 2, Restock = 3, Sort = 4, Count = 5;
	internal const int ChannelSlots = 4;

	/// The record's three ints for `button`.
	internal static int[] Encode(int button) => new[] { button, 0, 0 };

	/// The button of a kind G record, or -1 when the record is malformed (another kind, an unknown id, a reserved word set).
	/// The entry declines a -1 before any write.
	internal static int Decode(int kind, int i0, int i1, int i2)
	{
		if (kind != Kind || i1 != 0 || i2 != 0) return -1;
		return i0 >= 0 && i0 < Count ? i0 : -1;
	}

	/// Round trip for the five ids, the unknown ids, reserved words, another kind and the four-slot channel. Null when all hold.
	internal static string SelfTest()
	{
		for (int b = 0; b < Count; b++) { int[] e = Encode(b); if (Decode(Kind, e[0], e[1], e[2]) != b) return "round trip " + b; }
		foreach (int bad in new[] { -1, 5, 9, 100 }) if (Decode(Kind, bad, 0, 0) != -1) return "unknown id " + bad + " accepted";
		if (Decode(Kind, Sort, 1, 0) != -1 || Decode(Kind, Sort, 0, 1) != -1) return "reserved word accepted";
		if (Decode(7, Sort, 0, 0) != -1) return "another kind accepted";
		// The channel reads min(commandCount, ChannelSlots) records (the Rust test covers the real reader).
		if (Math.Min(5, ChannelSlots) != 4 || Math.Min(2, ChannelSlots) != 2) return "channel limit";
		return null;
	}
}
