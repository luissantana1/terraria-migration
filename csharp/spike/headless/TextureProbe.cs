// Plan 69, 7a spike, question (2): the vanilla content pipeline loads one NPC texture, one projectile texture and the dust
// sheet. Built as the entry point of a spike copy of the host build (tools/build-host.sh's response file, with this file
// added and `-main:SpikeBoot`), with the embedded libraries under their file names beside it, `Content` linked to the
// install's Content, and MONO_IOMAP=all, SDL_VIDEODRIVER=offscreen and SPIKE_PROBE=textures set. Result: plans/69.
using System;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using ReLogic.Content;
using ReLogic.Content.Sources;
using Terraria.Initializers;


// Spike question (2), plan 69 7a: the vanilla content pipeline (AssetInitializer, the XNB and PNG readers) loads three
// textures on an offscreen device. It is the entry point of a spike build (csc -main), not Program.Main.
internal static class SpikeBoot
{
	// The entry point (csc -main:SpikeBoot.Boot in the spike's build), so the entry assembly is set for the platform code.
	internal static void Main()
	{
		if (Environment.GetEnvironmentVariable("SPIKE_PROBE") != "textures") { Console.WriteLine("[texture] SPIKE_PROBE not set"); return; }
		try
		{
			using (var g = new SpikeGame()) g.Run();
		}
		catch (Exception e)
		{
			Console.WriteLine("[texture] run failed: " + e.ToString());
		}
		Environment.Exit(0);
	}
}

internal class SpikeGame : Game
{
	private readonly GraphicsDeviceManager _gdm;
	private int _frames;

	public SpikeGame()
	{
		_gdm = new GraphicsDeviceManager(this);
		Content.RootDirectory = "Content"; // as Main.cs 6501
		IsMouseVisible = false;
	}

	protected override void Initialize()
	{
		base.Initialize();
		AssetInitializer.CreateAssetServices(Services);
		var repo = (IAssetRepository)Services.GetService(typeof(IAssetRepository));
		// Vanilla's static source (Main.cs 10948: XnaContentSource on Content.RootDirectory). Its resource packs are not
		// used: they live in the save folder, which the spike does not touch.
		repo.SetSources(new IContentSource[] { new XnaContentSource(Content.RootDirectory) }, AssetRequestMode.ImmediateLoad);
		Report(repo, "Images/NPC_1");
		Report(repo, "Images/Projectile_9");
		Report(repo, "Images/Dust");
	}

	private static void Report(IAssetRepository repo, string name)
	{
		try
		{
			Asset<Texture2D> asset = repo.Request<Texture2D>(name, AssetRequestMode.ImmediateLoad);
			Texture2D t = asset.Value;
			Console.WriteLine("[texture] " + name + " " + t.Width + "x" + t.Height + " loaded=" + asset.IsLoaded);
		}
		catch (Exception e)
		{
			Console.WriteLine("[texture] " + name + " FAILED: " + e.ToString());
		}
	}

	protected override void Draw(GameTime gameTime)
	{
		if (++_frames >= 2) Exit();
	}
}
