using System;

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
		DarkKnown = 1u << 29, DarkSafe = 1u << 30;

	private static readonly sbyte[] _dark = new sbyte[256];
	private static readonly uint[] _darkTick = new uint[256];

	/// The darkness reading of this tick's input for `p` (DarkKnown and DarkSafe): 1 safe, 0 not safe, -1 none. The rewritten
	/// IsPlayerSafe (rewriter mode dark-safe) takes it before it reads the light itself.
	internal static int ClientDarkSafe(Player p)
	{
		int i = p.whoAmI;
		return i >= 0 && i < 256 && _darkTick[i] == Main.GameUpdateCount + 1 ? _dark[i] : -1;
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
		return new SimHost.NativePlayerInput
		{
			Player = p.whoAmI,
			Source = source,
			Controls = c,
			Direction = (sbyte)p.direction,
			PulleyDir = p.pulleyDir,
			GravDir = p.gravDir,
			SelectedItem = p.selectedItem,
			MouseWorldX = local ? Main.MouseWorld.X : 0f,
			MouseWorldY = local ? Main.MouseWorld.Y : 0f,
		};
	}

	// Write the control part of `input` into `p` (the fields Capture reads; requests and the shield are actions, left to
	// the caller).
	internal static void Apply(Player p, in SimHost.NativePlayerInput input)
	{
		uint c = input.Controls;
		bool B(uint bit) => (c & bit) != 0;
		if (B(DarkKnown) && p.whoAmI >= 0 && p.whoAmI < 256) SetDark(p.whoAmI, B(DarkSafe));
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
