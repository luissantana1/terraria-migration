// plan 71, T1 (sub-step 9a0a): the raw-input seam. `tools/rewriter --mode input-raw` rewrites vanilla's XNA reads in
// PlayerInput (Keyboard.GetState, Mouse.GetState, GamePad.GetState) and Main.GetInputText (Keyboard.GetState) to these
// methods. With no source set (the game, every normal run) each method returns exactly what the XNA call returns, so the
// game is unchanged. The headless InputProbe sets the sources from input_script.tsv and reads back the Last* values, which
// are what PlayerInput actually received (the echo of the raw part of the dump).
//
// The rewrite is applied only on the user's go (plan 71, 9a0a). Until then these methods are compiled but never called.
using System;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Input;

namespace Terraria.PortDiag;

public static class InputRaw
{
	// Scripted sources. Null means the real device.
	public static Func<KeyboardState> KeyboardSource;
	public static Func<MouseState> MouseSource;
	public static Func<PlayerIndex, GamePadState> GamePadSource;

	// What the last reads returned. GamePad is recorded for player one only (PlayerInput reads four pads and takes the first
	// connected one; the probe scripts one pad, on index One).
	public static KeyboardState LastKeyboard;
	public static MouseState LastMouse;
	public static GamePadState LastGamePadOne;

	public static KeyboardState KeyboardGetState()
	{
		KeyboardState state = KeyboardSource != null ? KeyboardSource() : Keyboard.GetState();
		LastKeyboard = state;
		return state;
	}

	public static MouseState MouseGetState()
	{
		MouseState state = MouseSource != null ? MouseSource() : Mouse.GetState();
		LastMouse = state;
		return state;
	}

	public static GamePadState GamePadGetState(PlayerIndex index)
	{
		GamePadState state = GamePadSource != null ? GamePadSource(index) : GamePad.GetState(index);
		if (index == PlayerIndex.One)
		{
			LastGamePadOne = state;
		}
		return state;
	}
}
