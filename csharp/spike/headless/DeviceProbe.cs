// Plan 69, 7a spike, question (1): a headless FNA GraphicsDevice. Not part of any build (csharp/common and csharp/client
// are the build inputs). Run it from a scratch copy of the Steam Terraria runtime with a copy of this as Terraria.exe,
// SDL_VIDEODRIVER=offscreen, and LD_LIBRARY_PATH set to the install's lib64. Result: see plans/69, "7a spike result".
using System;
using System.Diagnostics;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;

// Spike question (1) (plan 69, 7a): can FNA create a GraphicsDevice with no visible window?
// Runs under SDL_VIDEODRIVER=offscreen (set by the caller). Exits after a few frames or a time cap.
internal class Probe : Game
{
	private readonly GraphicsDeviceManager _gdm;
	private int _frames;
	private readonly Stopwatch _clock = Stopwatch.StartNew();

	public Probe()
	{
		_gdm = new GraphicsDeviceManager(this);
		IsMouseVisible = false;
	}

	protected override void Initialize()
	{
		base.Initialize();
		Console.WriteLine("[probe] initialized: device status " + GraphicsDevice.GraphicsDeviceStatus
			+ ", adapter " + GraphicsDevice.Adapter.Description
			+ ", back buffer " + GraphicsDevice.PresentationParameters.BackBufferWidth + "x" + GraphicsDevice.PresentationParameters.BackBufferHeight);
	}

	protected override void Draw(GameTime gameTime)
	{
		_frames++;
		if (_frames == 3)
		{
			var tex = new Texture2D(GraphicsDevice, 4, 4);
			tex.SetData(new Color[16]);
			Console.WriteLine("[probe] texture 4x4 created and uploaded on the device");
			Console.WriteLine("[probe] RESULT: PASS after " + _clock.ElapsedMilliseconds + " ms");
			Exit();
		}
		else if (_clock.ElapsedMilliseconds > 20000)
		{
			Console.WriteLine("[probe] RESULT: FAIL, no third frame within 20 s");
			Exit();
		}
	}

	private static void Main()
	{
		Console.WriteLine("[probe] SDL_VIDEODRIVER=" + Environment.GetEnvironmentVariable("SDL_VIDEODRIVER"));
		using (var g = new Probe()) g.Run();
	}
}
