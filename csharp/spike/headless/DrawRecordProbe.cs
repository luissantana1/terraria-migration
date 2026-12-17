// Plan 69, 7a spike, question (3): vanilla's NPC, projectile and dust draw methods, run headless with the recording
// shim. Not part of the game build: tools/build-draw-probe.sh compiles it with the host sources and makes it the entry
// point (-main), so the Terraria.exe built for the probe runs this instead of the game. Nothing is shown on screen: run
// with SDL_VIDEODRIVER=offscreen. The recorded calls go to DRAW_RECORD (JSON lines, see DrawRecorder.cs).
using System;
using System.Collections;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.Win32;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Microsoft.Xna.Framework.Input;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using ReLogic.Content;
using ReLogic.Content.Sources;
using ReLogic.Graphics;
using ReLogic.Localization.IME;
using ReLogic.OS;
using ReLogic.Peripherals.RGB;
using ReLogic.Threading;
using ReLogic.Utilities;
using SDL3;
using Terraria.Achievements;
using Terraria.Audio;
using Terraria.Chat;
using Terraria.Cinematics;
using Terraria.DataStructures;
using Terraria.Enums;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Ambience;
using Terraria.GameContent.Animations;
using Terraria.GameContent.Bestiary;
using Terraria.GameContent.Creative;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.Events;
using Terraria.GameContent.FishDropRules;
using Terraria.GameContent.Golf;
using Terraria.GameContent.ItemDropRules;
using Terraria.GameContent.Liquid;
using Terraria.GameContent.NetModules;
using Terraria.GameContent.Shaders;
using Terraria.GameContent.Skies;
using Terraria.GameContent.UI;
using Terraria.GameContent.UI.BigProgressBar;
using Terraria.GameContent.UI.Chat;
using Terraria.GameContent.UI.Minimap;
using Terraria.GameContent.UI.ResourceSets;
using Terraria.GameContent.UI.States;
using Terraria.GameInput;
using Terraria.Graphics;
using Terraria.Graphics.CameraModifiers;
using Terraria.Graphics.Capture;
using Terraria.Graphics.Effects;
using Terraria.Graphics.Light;
using Terraria.Graphics.Renderers;
using Terraria.Graphics.Shaders;
using Terraria.ID;
using Terraria.IO;
using Terraria.Initializers;
using Terraria.Localization;
using Terraria.Map;
using Terraria.Net;
using Terraria.ObjectData;
using Terraria.Physics;
using Terraria.Social;
using Terraria.Social.Base;
using Terraria.Testing;
using Terraria.UI;
using Terraria.UI.Chat;
using Terraria.UI.Gamepad;
using Terraria.Utilities;
using Terraria.WorldBuilding;

namespace Terraria.PortDiag;

// Plan 69 (7f5): the probe's horizon renderer. Every call goes to vanilla's EmptyHorizonRenderer (the shader renderer is 7g1);
// DrawCloud also records its arguments, the cloud draw record of `[bg-sky-draw]`.
public static class ProbeDumpState { public static bool On; }

internal sealed class ProbeHorizon : Terraria.GameContent.Drawing.IHorizonRenderer
{
	private readonly Terraria.GameContent.Drawing.EmptyHorizonRenderer _inner = new Terraria.GameContent.Drawing.EmptyHorizonRenderer();

	public void DrawHorizon() { _inner.DrawHorizon(); }
	public void ModifyHorizonLight(ref Microsoft.Xna.Framework.Color color) { _inner.ModifyHorizonLight(ref color); }
	public void DrawSun(Microsoft.Xna.Framework.Vector2 sunPosition) { _inner.DrawSun(sunPosition); }
	public void CloudsStart() { _inner.CloudsStart(); }
	public void DrawCloud(float globalCloudAlpha, Terraria.Cloud theCloud, int cloudPass, float cY)
	{
		if (Environment.GetEnvironmentVariable("CLOUD_DUMP") == "1" && ProbeDumpState.On) Console.WriteLine("[bg-cloud-canon] alpha=" + Bits(globalCloudAlpha) + " pos=" + Bits(theCloud.position.X) + "," + Bits(theCloud.position.Y) + " scale=" + Bits(theCloud.scale) + " rot=" + Bits(theCloud.rotation) + " A=" + Bits(theCloud.Alpha) + " type=" + theCloud.type + " dir=" + (int)theCloud.spriteDir + " w=" + theCloud.width + " h=" + theCloud.height + " pass=" + cloudPass + " cY=" + Bits(cY));
		Microsoft.Xna.Framework.Color cc = CloudDrawColour(globalCloudAlpha, theCloud, cloudPass);
		DrawRecorder.FeedCloud("alpha=" + Bits(globalCloudAlpha) + " pos=" + Bits(theCloud.position.X) + "," + Bits(theCloud.position.Y)
			+ " scale=" + Bits(theCloud.scale) + " rot=" + Bits(theCloud.rotation) + " A=" + Bits(theCloud.Alpha) + " type=" + theCloud.type
			+ " dir=" + (int)theCloud.spriteDir + " w=" + theCloud.width + " h=" + theCloud.height + " pass=" + cloudPass + " cY=" + Bits(cY)
			+ " color=" + cc.R + "," + cc.G + "," + cc.B + "," + cc.A);
		_inner.DrawCloud(globalCloudAlpha, theCloud, cloudPass, cY);
	}
	// Plan 69 (7g1 e): the colour the draw of EmptyHorizonRenderer.DrawCloud gets (the same operations, in the same order:
	// cloudColor(ColorOfTheSkies), the pass-1 scaling, the atmosphere, then the draw's colour times the global alpha).
	// The port's cloud colour (trs_present::bg_cloud::cloud_colour) is checked against these bytes.
	private static Microsoft.Xna.Framework.Color CloudDrawColour(float globalCloudAlpha, Terraria.Cloud theCloud, int cloudPass)
	{
		Microsoft.Xna.Framework.Color c = theCloud.cloudColor(Terraria.Main.ColorOfTheSkies);
		if (cloudPass == 1)
		{
			float num = theCloud.scale * 0.8f;
			float num2 = (theCloud.scale + 1f) / 2f * 0.9f;
			c.R = (byte)((float)(int)c.R * num);
			c.G = (byte)((float)(int)c.G * num2);
		}
		if (Terraria.Main.atmo < 1f)
		{
			c *= Terraria.Main.atmo;
		}
		return c * globalCloudAlpha;
	}

	public void CloudsEnd() { _inner.CloudsEnd(); }
	public void DrawSurfaceLayer(int layerIndex) { _inner.DrawSurfaceLayer(layerIndex); }
	public void DrawLensFlare() { _inner.DrawLensFlare(); }

	private static string Bits(float f) => BitConverter.SingleToInt32Bits(f).ToString("x8");
}

public static class DrawProbeProgram
{
	[STAThread]
	private static void Main()
	{
		// The save folder is a scratch directory under the run folder, never the player's saves.
		string save = Path.Combine(Environment.CurrentDirectory, "save");
		Directory.CreateDirectory(save);
		Program.SavePath = save;
		// Plan 70 (8a): the embedded libraries (ReLogic etc.) load from the exe's manifest resources, as LinuxLaunch does; the
		// probe's entry point does not run LinuxLaunch, so it sets the same resolver here.
		AppDomain.CurrentDomain.AssemblyResolve += (object sender, ResolveEventArgs sargs) =>
		{
			string resourceName = new AssemblyName(sargs.Name).Name + ".dll";
			string text = Array.Find(typeof(Program).Assembly.GetManifestResourceNames(), (string element) => element.EndsWith(resourceName));
			if (text == null) return null;
			using Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(text);
			byte[] array = new byte[stream.Length];
			stream.Read(array, 0, array.Length);
			return Assembly.Load(array);
		};
		RunGame();
	}

	// Separate method: the JIT loads DrawProbeGame's base (Main, with ReLogic fields) when it compiles this method, so it must
	// run after the resolver above is set, not as part of Main.
	[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
	private static void RunGame()
	{
		using (var game = new DrawProbeGame()) game.Run();
	}
}

// Main with no menu, no world and no simulation. Initialize sets up what the draw path reads, in the order vanilla's
// LoadContent sets it, minus two steps: UseResourcePacks (reads the save folder's packs; packs are not on the draw path)
// and Main.Initialize (starts the RGB peripheral SDKs, which need native libraries this run does not have). The first
// Draw calls the vanilla draw methods, then exits.
internal sealed class DrawProbeGame : Main
{
	private bool _done;

	// plan 71, run C: a probe that needs Main.Assets and the other services after Initialize (the UI link pages) sets this
	// before Run; Draw runs it once in place of Probe(). Nothing else sets it, so the other probes are unchanged.
	internal static System.Action PagesHook;

	protected override void Initialize()
	{
		if (rand == null) rand = new UnifiedRandom(20261206);
		AssetInitializer.CreateAssetServices(Services);
		Assets = XnaExtensions.Get<IAssetRepository>((IServiceProvider)Services);
		spriteBatch = new SpriteBatch(GraphicsDevice);
		spriteBuffer = new SpriteDrawBuffer(GraphicsDevice);
		tileBatch = new TileBatch(GraphicsDevice);
		DebugDrawer = new BasicDebugDrawer(GraphicsDevice);
		GameViewMatrix = new SpriteViewMatrix(GraphicsDevice);
		BackgroundViewMatrix = new SpriteViewMatrix(GraphicsDevice);
		AssetSourceController = new AssetSourceController(Assets, new IContentSource[1] { new XnaContentSource(Content.RootDirectory) });
		VanillaContentValidator.Instance = new VanillaContentValidator("Terraria.IO.Data.ResourcePacksDefaultInfo.tsv");
		// The content source the asset repository reads from, with the mode UseResourcePacks passes. Only the sources are
		// set here; UseResourcePacks also drives the language and audio sources.
		Assets.SetSources(new IContentSource[1] { new XnaContentSource(Content.RootDirectory) }, (AssetRequestMode)1);
		// The texture tables the draw path reads, loaded as vanilla's LoadTextures loads them (same names, same request mode).
		// LoadTextures itself is not run: it also needs Main's managers (waterfall, resource sets, minimap, achievements).
		for (int j = 0; j < TextureAssets.Npc.Length; j++) TextureAssets.Npc[j] = Assets.Request<Texture2D>("Images/NPC_" + j, (AssetRequestMode)1);
		for (int k = 0; k < TextureAssets.Projectile.Length; k++) TextureAssets.Projectile[k] = Assets.Request<Texture2D>("Images/Projectile_" + k, (AssetRequestMode)1);
		TextureAssets.Dust = Assets.Request<Texture2D>("Images\\Dust", (AssetRequestMode)1);
		// The extra textures: vanilla's AssetInitializer loads Images\Extra_0..ExtrasID.Count-1 (the same names). Projectile 9's
		// draw reads TextureAssets.Extra[91] (DrawProjDirect, its type 9 branch); without it the draw throws a
		// NullReferenceException at the first use of that texture (IL 0x0f19b, Main.cs line 32098 of the host build).
		for (int e = 0; e < TextureAssets.Extra.Length; e++) TextureAssets.Extra[e] = Assets.Request<Texture2D>("Images\\Extra_" + e, (AssetRequestMode)1);
		// The shader set LoadContent builds (the dye and effect paths of the entity draws read it).
		Typed("LoadContent_Shaders");
		// BEGIN MOUNT ASSETS (generated by tools/gen-probe-mount-assets.py)
		TextureAssets.MinecartMount = Assets.Request<Texture2D>("Images\\Mount_Minecart", (AssetRequestMode)1);
		TextureAssets.BunnyMount = Assets.Request<Texture2D>("Images\\Mount_Bunny", (AssetRequestMode)1);
		TextureAssets.PigronMount = Assets.Request<Texture2D>("Images\\Mount_Pigron", (AssetRequestMode)1);
		TextureAssets.SlimeMount = Assets.Request<Texture2D>("Images\\Mount_Slime", (AssetRequestMode)1);
		TextureAssets.TurtleMount = Assets.Request<Texture2D>("Images\\Mount_Turtle", (AssetRequestMode)1);
		TextureAssets.UnicornMount = Assets.Request<Texture2D>("Images\\Mount_Unicorn", (AssetRequestMode)1);
		TextureAssets.BasiliskMount = Assets.Request<Texture2D>("Images\\Mount_Basilisk", (AssetRequestMode)1);
		TextureAssets.MinecartMechMount[0] = Assets.Request<Texture2D>("Images\\Mount_MinecartMech", (AssetRequestMode)1);
		TextureAssets.MinecartMechMount[1] = Assets.Request<Texture2D>("Images\\Mount_MinecartMechGlow", (AssetRequestMode)1);
		TextureAssets.CuteFishronMount[0] = Assets.Request<Texture2D>("Images\\Mount_CuteFishron1", (AssetRequestMode)1);
		TextureAssets.CuteFishronMount[1] = Assets.Request<Texture2D>("Images\\Mount_CuteFishron2", (AssetRequestMode)1);
		TextureAssets.MinecartWoodMount = Assets.Request<Texture2D>("Images\\Mount_MinecartWood", (AssetRequestMode)1);
		TextureAssets.DesertMinecartMount = Assets.Request<Texture2D>("Images\\Mount_MinecartDesert", (AssetRequestMode)1);
		TextureAssets.FishMinecartMount = Assets.Request<Texture2D>("Images\\Mount_MinecartMineCarp", (AssetRequestMode)1);
		TextureAssets.BeeMount[0] = Assets.Request<Texture2D>("Images\\Mount_Bee", (AssetRequestMode)1);
		TextureAssets.BeeMount[1] = Assets.Request<Texture2D>("Images\\Mount_BeeWings", (AssetRequestMode)1);
		TextureAssets.UfoMount[0] = Assets.Request<Texture2D>("Images\\Mount_UFO", (AssetRequestMode)1);
		TextureAssets.UfoMount[1] = Assets.Request<Texture2D>("Images\\Mount_UFOGlow", (AssetRequestMode)1);
		TextureAssets.DrillMount[0] = Assets.Request<Texture2D>("Images\\Mount_DrillRing", (AssetRequestMode)1);
		TextureAssets.DrillMount[1] = Assets.Request<Texture2D>("Images\\Mount_DrillSeat", (AssetRequestMode)1);
		TextureAssets.DrillMount[2] = Assets.Request<Texture2D>("Images\\Mount_DrillDiode", (AssetRequestMode)1);
		TextureAssets.DrillMount[3] = Assets.Request<Texture2D>("Images\\Mount_Glow_DrillRing", (AssetRequestMode)1);
		TextureAssets.DrillMount[4] = Assets.Request<Texture2D>("Images\\Mount_Glow_DrillSeat", (AssetRequestMode)1);
		TextureAssets.DrillMount[5] = Assets.Request<Texture2D>("Images\\Mount_Glow_DrillDiode", (AssetRequestMode)1);
		TextureAssets.ScutlixMount[0] = Assets.Request<Texture2D>("Images\\Mount_Scutlix", (AssetRequestMode)1);
		TextureAssets.ScutlixMount[1] = Assets.Request<Texture2D>("Images\\Mount_ScutlixEyes", (AssetRequestMode)1);
		TextureAssets.ScutlixMount[2] = Assets.Request<Texture2D>("Images\\Mount_ScutlixEyeGlow", (AssetRequestMode)1);
		for (int rud = 0; rud < TextureAssets.RudolphMount.Length; rud++)
			TextureAssets.RudolphMount[rud] = Assets.Request<Texture2D>("Images\\Rudolph_" + rud, (AssetRequestMode)1);
		// END MOUNT ASSETS
		// vanilla's static tables that the draw code reads: projFrames (animation frame counts per projectile type) and the
		// tile glow masks, set by Initialize_TileAndNPCData1 at the start of Main.Initialize. Pure table fills.
		typeof(Main).GetMethod("Initialize_TileAndNPCData1", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, null);
		// Plan 69 (7e6-c1): MOUNT_DUMP=1 runs vanilla Mount.Initialize and prints every MountData field as "[mount-data] <type> <field>=<value>"
		// (arrays joined with commas), then exits. tools/gen-mount-data.py builds the Rust table from that dump.
		if (Environment.GetEnvironmentVariable("MOUNT_DUMP") == "1")
		{
			// The glow masks of the mounts (TextureAssets.GlowMask[N] = "Images\\Glow_N", AssetInitializer 653) need their names here.
			for (int gm = 0; gm < TextureAssets.GlowMask.Length; gm++)
				TextureAssets.GlowMask[gm] = Assets.Request<Texture2D>("Images/Glow_" + gm, (AssetRequestMode)1);
			typeof(Terraria.Mount).GetMethod("Initialize", BindingFlags.Public | BindingFlags.Static).Invoke(null, null);
			var mf = typeof(Terraria.Mount).GetField("mounts", BindingFlags.NonPublic | BindingFlags.Static);
			var arr = (Terraria.Mount.MountData[])mf.GetValue(null);
			for (int mi = 0; mi < arr.Length; mi++)
			{
				if (arr[mi] == null) { Console.WriteLine("[mount-data] " + mi + " null=1"); continue; }
				foreach (var fi in typeof(Terraria.Mount.MountData).GetFields(BindingFlags.Public | BindingFlags.Instance))
				{
					if (fi.FieldType == typeof(Terraria.Mount.MountDelegatesData)) continue;
					object v = fi.GetValue(arr[mi]);
					// Plan 69 (7e6-c3): the texture assets print their asset names ("[mount-tex] <type> <field>=<name>", "" for Empty).
					if (fi.FieldType.IsGenericType && fi.FieldType.GetGenericTypeDefinition().Name == "Asset`1")
					{
						object nmv = v == null ? null : v.GetType().GetProperty("Name")?.GetValue(v);
						Console.WriteLine("[mount-tex] " + mi + " " + fi.Name + "=" + (nmv == null ? "" : nmv.ToString()));
						continue;
					}
					string txt = v is Array av ? string.Join(",", av.Cast<object>().Select(o => Convert.ToString(o, System.Globalization.CultureInfo.InvariantCulture))) : Convert.ToString(v, System.Globalization.CultureInfo.InvariantCulture);
					if (v is float fv) txt = BitConverter.SingleToInt32Bits(fv).ToString();
					Console.WriteLine("[mount-data] " + mi + " " + fi.Name + "=" + txt);
				}
			}
			Console.Out.Flush();
			Environment.Exit(0);
		}
		// Item.staff: the case list of Main.Initialize_Items (Main.cs 6898-6937, 39 ids; generated STAFF_IDS matches). The method
		// itself calls SetDefaults on every item, which needs assets this headless host does not load, so only its staff fill runs here.
		foreach (int st in new[] { 683, 723, 726, 739, 740, 741, 742, 743, 744, 788, 1296, 1308, 1326, 1444, 1445, 1446, 1801, 1930, 1931, 2188, 2750, 3006, 3051, 3209, 3210, 3377, 3476, 3569, 3571, 3787, 3852, 3870, 4062, 5065, 6152, 6153, 6154, 6155, 6173 }) Terraria.Item.staff[st] = true;
		// Item.claw is filled by Main.Initialize_Items (Main.cs 6940) for item 1827 only: set it here (the glove 30 reads it).
		Terraria.Item.claw[1827] = true;
	}

	private void Typed(string method)
	{
		typeof(Main).GetMethod(method, BindingFlags.NonPublic | BindingFlags.Instance).Invoke(this, null);
	}

	protected override void Update(GameTime gameTime)
	{
	}

	protected override void Draw(GameTime gameTime)
	{
		if (_done) return;
		_done = true;
		try
		{
			if (Environment.GetEnvironmentVariable("DUST_DUMP") != null) ProbeDust();
			else if (Environment.GetEnvironmentVariable("GORE_DUMP") != null) ProbeGore();
			else if (Environment.GetEnvironmentVariable("DRAW_CHECK") != null) ProbeDrawCheck();
			else if (Environment.GetEnvironmentVariable("EMOTE_CHECK") != null) ProbeEmoteCheck();
			else if (Environment.GetEnvironmentVariable("EMOTE_PICK") != null) ProbeEmotePick();
			else if (Environment.GetEnvironmentVariable("NPC_DEFAULTS") != null) ProbeNpcDefaults();
			else if (Environment.GetEnvironmentVariable("NPC_SWEEP_ALL") != null) ProbeNpcSweepAll();
			else if (Environment.GetEnvironmentVariable("PROJ_SWEEP_ALL") != null) ProbeProjSweepAll();
			else if (Environment.GetEnvironmentVariable("BG_SWEEP_ALL") != null) ProbeBgSweepAll();
			else if (Environment.GetEnvironmentVariable("PLAYER_SWEEP_ALL") != null) ProbePlayerSweepAll();
			else if (Environment.GetEnvironmentVariable("WX_SWEEP") != null) ProbeWeatherSweep();
			else if (Environment.GetEnvironmentVariable("FILTER_SWEEP") != null) ProbeFilterSweep();
			else if (Environment.GetEnvironmentVariable("HEADER_DUMP") != null) ProbeHeaderDump();
			else if (Environment.GetEnvironmentVariable("DYE_DUMP") != null) ProbeDyeDump();
			else if (Environment.GetEnvironmentVariable("AUDIO_TRACE") != null) ProbeAudioTrace();
			else if (Environment.GetEnvironmentVariable("UI_RECORD") != null) ProbeUiRecord();
			else if (Environment.GetEnvironmentVariable("UI_WIDGET_SPEC") != null) Terraria.PortDiag.UiLayoutProbeProgram.Widgets(Environment.GetEnvironmentVariable("UI_WIDGET_SPEC"));
			else if (Environment.GetEnvironmentVariable("UI_TEXT_DRAW_SPEC") != null) Terraria.PortDiag.UiLayoutProbeProgram.TextDraws(Environment.GetEnvironmentVariable("UI_TEXT_DRAW_SPEC"));
			else if (Environment.GetEnvironmentVariable("UI_TEXT_SPEC") != null) Terraria.PortDiag.UiLayoutProbeProgram.Texts(Environment.GetEnvironmentVariable("UI_TEXT_SPEC"));
			else if (PagesHook != null) PagesHook();
			else Probe();
			Console.WriteLine("[draw-probe] done");
		}
		catch (Exception e)
		{
			Console.WriteLine("[draw-probe] FAIL " + e.GetType().Name + ": " + e.Message + "\n" + e.StackTrace);
			Environment.ExitCode = 1;
		}
		// Environment.Exit, not Exit(): vanilla's Main_Exiting teardown fails on this partly set-up state.
		Environment.Exit(Environment.ExitCode);
	}

	// Plan 69, 7b part 2 (DRAW_CHECK=<dir>): vanilla's DrawDust and DrawGore / DrawGoreBehind on one dust per type (two each,
	// the second with alpha, scale and a different colour) and one gore per gore type, under the constant light of
	// Main.gameMenu (Lighting.GetColor returns White, the stub the port uses). The spawns run with the menu off (NewDust
	// returns at once on a menu), the draws with it on. The state before the draws goes to dust.jsonl and gore.jsonl (the
	// port reads these), the dust state after DrawDust to dust_after.jsonl (active flags). The record (DRAW_RECORD) gets a
	// mark before each draw call: "dust", "gore", "gore behind".
	private void ProbeDrawCheck()
	{
		string dir = Environment.GetEnvironmentVariable("DRAW_CHECK");
		Directory.CreateDirectory(dir);
		SetupDustWindow();
		for (int x = 340; x < 460; x++)
			for (int y = 240; y < 340; y++)
				if (Main.tile[x, y] == null) Main.tile[x, y] = new Tile();
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		for (int i = 0; i < npc.Length; i++) if (npc[i] == null) npc[i] = new NPC();
		for (int i = 0; i < projectile.Length; i++) if (projectile[i] == null) projectile[i] = new Projectile();
		for (int l = 0; l < TextureAssets.Gore.Length; l++)
		{
			try { TextureAssets.Gore[l] = Assets.Request<Texture2D>("Images/Gore_" + l, (AssetRequestMode)1); }
			catch (Exception) { TextureAssets.Gore[l] = Assets.Request<Texture2D>("Images/Gore_" + l, (AssetRequestMode)0); }
			try { var forced = TextureAssets.Gore[l].Value; } catch (Exception) { }
		}
		for (int i = 0; i < gore.Length; i++) if (gore[i] == null) gore[i] = new Gore();
		for (int i = 0; i < Main.dust.Length; i++) Main.dust[i] = new Dust();
		Dust.dCount = 0f;
		Dust.lavaBubbles = 0;
		Main.snowDust = 0;
		Dust.SandStormCount = 0;
		maxDustToDraw = 6000;
		rand = new UnifiedRandom(20261208);
		gameMenu = false;
		int typeCount = DustID.Count;
		for (int t = 0; t < typeCount; t++)
		{
			var c1 = new Microsoft.Xna.Framework.Color((t * 37) & 255, (t * 91) & 255, (t * 53) & 255, 255);
			Dust.NewDust(new Vector2(6000f + (t % 40) * 9f, 4500f + (t / 40) * 9f), 4, 4, t, 0f, 0f, 0, c1, 1f);
			var c2 = new Microsoft.Xna.Framework.Color((t * 13) & 255, (t * 29) & 255, (t * 7) & 255, 180);
			Dust.NewDust(new Vector2(6000f + (t % 40) * 9f, 4700f + (t / 40) * 9f), 4, 4, t, 0.5f, -0.75f, 100, c2, 1.7f);
		}
		// Plan 69, 7g3 g item 5 (dust dyes): after the plain dust, one dust per armour dye (registry index 1..N), each with
		// `Dust.shader = GameShaders.Armor.GetSecondaryShader(index, player)` as the spawners set it (a team player 0: the team
		// armour's secondary is a per-team object outside the registry, recorded as -1), separated by one plain dust so DrawDust's
		// batch switch (Immediate with the dye, Deferred without) runs both ways. The state dump carries "shader".
		try { DyeInitializer.Load(); } catch (Exception) { }
		PixelShaderRef = Assets.Request<Effect>("PixelShader", (AssetRequestMode)1);
		int dyedDust = 0;
		{
			var dyePlayer = new Player();
			int dyeCount = 0;
			for (int di = 1; di < 400; di++) { if (GameShaders.Armor.GetSecondaryShader(di, dyePlayer) != null) dyeCount = di; }
			for (int di = 1; di <= dyeCount; di++)
			{
				int tt = (di * 7) % 100 + 1;
				int a = Dust.NewDust(new Vector2(6000f + (di % 40) * 9f, 5000f + (di / 40) * 9f), 4, 4, tt, 0f, 0f, 0, new Microsoft.Xna.Framework.Color(200, 120, 60, 255), 1.2f);
				Main.dust[a].shader = GameShaders.Armor.GetSecondaryShader(di, dyePlayer);
				DustDyeOf[a] = di;
				dyedDust++;
				int b = Dust.NewDust(new Vector2(6000f + (di % 40) * 9f + 4f, 5000f + (di / 40) * 9f), 4, 4, tt, 0f, 0f, 0, new Microsoft.Xna.Framework.Color(50, 180, 220, 255), 1f);
			}
		}
		Console.WriteLine("[draw-check] dyed dust " + dyedDust);
		int goreTypes = Terraria.ID.GoreID.Count;
		// Drip types first (pass 0), then the rest (pass 1): the 600 slots would otherwise fill with the low types.
		for (int pass = 0; pass < 2; pass++)
		for (int t = 1; t < goreTypes; t++)
		{
			if ((pass == 0) != Terraria.ID.GoreID.Sets.IsDrip[t]) continue;
			// Only types whose sheet loaded: vanilla's DrawGore reads the texture of each active gore (a null one stops the loop).
			bool sheet = t < TextureAssets.Gore.Length && TextureAssets.Gore[t] != null && TextureAssets.Gore[t].IsLoaded && TextureAssets.Gore[t].Value != null;
			if (!sheet) continue;
			try { Gore.NewGore(new Vector2(6000f + (t % 40) * 14f, 4900f + (t / 40) * 14f), Vector2.Zero, t, 1f); }
			catch (Exception e) { Console.WriteLine("[draw-check] gore " + t + " spawn failed: " + e.GetType().Name); }
		}
		// Drip gores on the first rows (frame 0-6) are the ones DrawGoreBehind draws (vanilla's drawBackGore path): the even
		// slots among the active drips are moved to row 0, the others keep the frame NewGore gave them (7-9: DrawGore).
		int dripBehind = 0;
		for (int i = 1; i <= 600; i++)
			if (gore[i] != null && gore[i].active && gore[i].type > 0 && gore[i].type < Terraria.ID.GoreID.Count
				&& Terraria.ID.GoreID.Sets.IsDrip[gore[i].type] && i % 2 == 0)
			{
				gore[i].frame = 0;
				dripBehind++;
			}
		Console.WriteLine("[draw-check] drip gores moved to row 0 (behind pass): " + dripBehind);
		// Vanilla's Main.mouseTextColor and Main.dayTime are read by Dust.GetAlpha (types 157 and 327): the header carries them.
		using (var h = new StreamWriter(Path.Combine(dir, "dust.jsonl")))
		{
			h.WriteLine("{\"header\":{\"screen_position\":[" + Fb(6000f) + "," + Fb(4500f) + "],\"screen_width\":800,\"screen_height\":600,\"max_dust_to_draw\":" + maxDustToDraw
				+ ",\"mouse_text_color\":" + Main.mouseTextColor + ",\"day_time\":" + B(Main.dayTime) + "}}");
			for (int i = 0; i < 6000; i++) if (dust[i] != null && dust[i].active) h.WriteLine(DustJson(i, dust[i]));
		}
		using (var g = new StreamWriter(Path.Combine(dir, "gore.jsonl")))
		{
			g.WriteLine("{\"header\":{\"gore_types\":" + TextureAssets.Gore.Length + "}}");
			for (int t = 0; t < TextureAssets.Gore.Length; t++)
			{
				bool loaded = TextureAssets.Gore[t].IsLoaded;
				Texture2D tex = TextureAssets.Gore[t].Value;
				g.WriteLine("{\"tex\":" + t + ",\"size\":" + (loaded ? "[" + tex.Width + "," + tex.Height + "]" : "null") + "}");
			}
			for (int i = 0; i <= 600; i++) if (gore[i] != null && gore[i].active) g.WriteLine(GoreJson(i, gore[i]));
		}
		// DRAW_LIGHT=1: the engine's light instead of the constant white (the menu path). The light of the window goes to
		// light.jsonl, so the port reads the same values per tile (the colour conversions show only with non-white light).
		bool lightStub = Environment.GetEnvironmentVariable("DRAW_LIGHT") == null;
		gameMenu = lightStub;
		if (!lightStub)
		{
			using (var lf = new StreamWriter(Path.Combine(dir, "light.jsonl")))
				for (int x = 360; x < 420; x++)
					for (int y = 270; y < 345; y++)
					{
						Microsoft.Xna.Framework.Color lc = Lighting.GetColor(x, y);
						lf.WriteLine("{\"x\":" + x + ",\"y\":" + y + ",\"color\":[" + lc.R + "," + lc.G + "," + lc.B + "," + lc.A + "]}");
					}
		}
		DrawRecorder.Mark("dust");
		try { DrawDust(); }
		catch (Exception e) { Console.WriteLine("[draw-check] dust draw failed: " + e.GetType().Name + " at " + FirstFrames(e)); }
		using (var a = new StreamWriter(Path.Combine(dir, "dust_after.jsonl")))
			for (int i = 0; i < 6000; i++) if (dust[i] != null && dust[i].active) a.WriteLine(DustJson(i, dust[i]));
		// DrawGore and DrawGoreBehind draw inside the caller's Begin/End (vanilla's Main.Draw); one batch each here.
		DrawRecorder.Mark("gore");
		spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
		try { DrawGore(); }
		catch (Exception e) { Console.WriteLine("[draw-check] gore draw failed: " + e.GetType().Name + " at " + FirstFrames(e)); }
		spriteBatch.End();
		DrawRecorder.Mark("gore behind");
		spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
		try { DrawGoreBehind(); }
		catch (Exception e) { Console.WriteLine("[draw-check] gore behind draw failed: " + e.GetType().Name + " at " + FirstFrames(e)); }
		spriteBatch.End();
		Console.WriteLine("[draw-check] dust " + typeCount * 2 + " spawned, gore types " + goreTypes + ", dir " + dir);
	}

	// Plan 69, 7c part 4 (EMOTE_PICK=<spec>, EMOTE_PICK_OUT=<file>, EMOTE_PICK_SEEDS, default 300): vanilla's NewBubbleNPC
	// (which runs PickNPCEmote) on each fixture of <spec> (csharp/spike/headless/emote_pick_fixtures.txt: one fixture per line,
	// `name key=value ...`; missing keys are 0). Each fixture runs with Main.rand = new UnifiedRandom(seed) for seed 1..N.
	// Output line: `name seed emote next`, where emote is the bubble's emote (0 when the list is empty) and next is Main.rand.Next()
	// after the call (the random stream's position). Only the fixture's keys are set; the downed flags are reset first.
	private void ProbeEmotePick()
	{
		string spec = Environment.GetEnvironmentVariable("EMOTE_PICK");
		string outPath = Environment.GetEnvironmentVariable("EMOTE_PICK_OUT");
		int seeds = int.TryParse(Environment.GetEnvironmentVariable("EMOTE_PICK_SEEDS"), out int sd) ? sd : 300;
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		for (int i = 0; i < npc.Length; i++) if (npc[i] == null) npc[i] = new NPC();
		for (int i = 0; i < player.Length; i++) player[i].active = false;
		using (var h = new StreamWriter(outPath))
		{
			foreach (string raw in File.ReadAllLines(spec))
			{
				string line = raw.Trim();
				if (line.Length == 0 || line.StartsWith("#")) continue;
				string[] parts = line.Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries);
				string name = parts[0];
				var kv = new Dictionary<string, string>();
				for (int k = 1; k < parts.Length; k++)
				{
					int eq = parts[k].IndexOf('=');
					kv[parts[k].Substring(0, eq)] = parts[k].Substring(eq + 1);
				}
				SetupEmotePickFixture(kv);
				WorldUIAnchor other = kv.ContainsKey("other") ? new WorldUIAnchor(npc[1]) : null;
				for (int s = 1; s <= seeds; s++)
				{
					rand = new UnifiedRandom(s);
					int id = EmoteBubble.NewBubbleNPC(new WorldUIAnchor(npc[0]), 180, other);
					int emote = EmoteBubble.byID[id].emote;
					h.WriteLine(name + " " + s + " " + emote + " " + rand.Next());
				}
			}
		}
	}

	private static int EPI(Dictionary<string, string> kv, string k)
	{
		return kv.TryGetValue(k, out string v) ? int.Parse(v, System.Globalization.CultureInfo.InvariantCulture) : 0;
	}

	private static double EPD(Dictionary<string, string> kv, string k)
	{
		return kv.TryGetValue(k, out string v) ? double.Parse(v, System.Globalization.CultureInfo.InvariantCulture) : 0.0;
	}

	private static string[] EPL(Dictionary<string, string> kv, string k)
	{
		return kv.TryGetValue(k, out string v) ? v.Split('+') : new string[0];
	}

	private void SetupEmotePickFixture(Dictionary<string, string> kv)
	{
		Main.dayTime = EPI(kv, "day") != 0;
		Main.time = EPD(kv, "time");
		Main.bloodMoon = EPI(kv, "blood") != 0;
		Main.eclipse = EPI(kv, "eclipse") != 0;
		Main.hardMode = EPI(kv, "hard") != 0;
		Main.pumpkinMoon = EPI(kv, "pumpkin") != 0;
		Main.snowMoon = EPI(kv, "snow") != 0;
		WorldGen.crimson = EPI(kv, "crimson") != 0;
		WorldGen.spawnMeteor = EPI(kv, "meteor") != 0;
		DD2Event.Ongoing = EPI(kv, "dd2") != 0;
		Main.worldSurface = EPD(kv, "surface");
		Main.rockLayer = EPD(kv, "rock");
		Main.maxTilesX = EPI(kv, "maxx");
		Main.maxTilesY = EPI(kv, "maxy");
		Main.cloudAlpha = (float)EPD(kv, "cloud_alpha");
		Main.cloudBGActive = (float)EPD(kv, "cloud_bg");
		foreach (FieldInfo f in typeof(NPC).GetFields(BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static))
		{
			if (f.FieldType == typeof(bool) && f.Name.StartsWith("downed")) f.SetValue(null, false);
		}
		foreach (string n in kv.Keys)
		{
			if (!n.StartsWith("downed")) continue;
			FieldInfo f = typeof(NPC).GetField(n, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static);
			if (f == null) throw new Exception("no NPC static field " + n);
			f.SetValue(null, EPI(kv, n) != 0);
		}
		Player pl = player[myPlayer];
		pl.active = true;
		pl.width = 20;
		pl.height = 42;
		pl.position = new Vector2((float)EPD(kv, "px"), (float)EPD(kv, "py"));
		pl.zone1 = (byte)0;
		pl.zone2 = (byte)0;
		foreach (string z in EPL(kv, "zones"))
		{
			switch (z)
			{
				case "snow": pl.zone1[5] = true; break;
				case "hallow": pl.zone1[2] = true; break;
				case "corrupt": pl.zone1[1] = true; break;
				case "crimson": pl.zone1[6] = true; break;
				case "jungle": pl.zone1[4] = true; break;
				case "desert": pl.zone2[5] = true; break;
				case "": break;
				default: throw new Exception("zone " + z);
			}
		}
		pl.onFire = EPI(kv, "pfire") != 0;
		pl.onFire2 = EPI(kv, "pfire2") != 0;
		pl.poisoned = EPI(kv, "ppoison") != 0;
		pl.statLife = EPI(kv, "life");
		pl.statLifeMax2 = EPI(kv, "life_max2");
		if (pl.inventory[pl.selectedItem] == null) pl.inventory[pl.selectedItem] = new Item();
		pl.inventory[pl.selectedItem].type = EPI(kv, "item");

		for (int i = 0; i < npc.Length; i++) npc[i].active = false;
		SetEmotePickNpc(0, EPI(kv, "npc"), EPD(kv, "cx"), EPD(kv, "cy"), kv.ContainsKey("ptop") ? EPD(kv, "ptop") : double.NaN, false);
		npc[0].onFire = EPI(kv, "npcfire") != 0;
		npc[0].poisoned = EPI(kv, "npcpoison") != 0;
		if (kv.ContainsKey("other")) SetEmotePickNpc(1, EPI(kv, "other"), 100.0, 100.0, double.NaN, false);
		int slot = 2;
		foreach (string t in EPL(kv, "others"))
		{
			if (t.Length == 0) continue;
			SetEmotePickNpc(slot++, int.Parse(t), 100.0, 100.0, double.NaN, false);
		}
		foreach (string t in EPL(kv, "bosses"))
		{
			if (t.Length == 0) continue;
			SetEmotePickNpc(slot++, int.Parse(t), 100.0, 100.0, double.NaN, true);
		}
	}

	// An active NPC slot of type `type` whose Center is (cx, cy). For the anchored NPC `ptop` (position.Y) sets the top edge
	// and the height is 2 * (cy - ptop), so the Center stays (cx, cy) and position.Y is the fixture's value.
	private void SetEmotePickNpc(int slot, int type, double cx, double cy, double ptop, bool boss)
	{
		NPC n = npc[slot];
		n.SetDefaults(type);
		n.active = true;
		n.boss = boss;
		if (!double.IsNaN(ptop))
		{
			n.height = (int)(2 * (cy - ptop));
			n.position = new Vector2((float)(cx - n.width / 2), (float)ptop);
		}
		else
		{
			n.position = new Vector2((float)(cx - n.width / 2), (float)(cy - n.height / 2));
		}
	}

	// Plan 69, 7c part 3 (EMOTE_CHECK=<dir>): vanilla's EmoteBubble (NewBubble, UpdateAll, DrawAll) on a fixed set of
	// bubbles, the fixture the port's check mirrors (`rust/crates/trs_present/examples/emote_check.rs`, which holds the same
	// spawn list). Two NPCs (type 22, directions 1 and -1), one player, a screen position. Spawn order: 89 on NPC 0 (90 ticks),
	// 3 on the player (180), 16 on NPC 1 (120), 87 on NPC 0 (100), 5 at a point (60), 2 on a tile box (45), 89 on the player
	// (360, which sets the first player bubble to 6 ticks). Then, per tick t: at t > 0 UpdateAll, then the state
	// goes to emote.jsonl, then DrawAll inside a Begin/End with a DRAW_RECORD mark "emote <t>". Floats as IEEE bits.
	// EMOTE_GRAV=1 sets the player's gravDir to -1 (the reversed-gravity path). EMOTE_TICKS (default 200).
	private void ProbeEmoteCheck()
	{
		string dir = Environment.GetEnvironmentVariable("EMOTE_CHECK");
		Directory.CreateDirectory(dir);
		SetupDustWindow();
		bool reverse = Environment.GetEnvironmentVariable("EMOTE_GRAV") != null;
		int ticks = int.TryParse(Environment.GetEnvironmentVariable("EMOTE_TICKS"), out int tk) ? tk : 200;
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		for (int i = 0; i < npc.Length; i++) if (npc[i] == null) npc[i] = new NPC();
		npc[0].SetDefaults(22);
		npc[0].active = true;
		npc[0].position = new Vector2(6000f, 4400f);
		npc[0].direction = 1;
		npc[1].SetDefaults(22);
		npc[1].active = true;
		npc[1].position = new Vector2(6200f, 4400f);
		npc[1].direction = -1;
		Player pl = player[myPlayer];
		pl.position = new Vector2(6400f, 4400f);
		pl.direction = 1;
		pl.gravDir = reverse ? -1f : 1f;
		DrawRecorder.Name(TextureAssets.Extra[48].Value, "Images/Extra_48");
		EmoteBubble.NewBubble(89, new WorldUIAnchor(npc[0]), 90);
		EmoteBubble.NewBubble(3, new WorldUIAnchor(pl), 180);
		EmoteBubble.NewBubble(16, new WorldUIAnchor(npc[1]), 120);
		EmoteBubble.NewBubble(87, new WorldUIAnchor(npc[0]), 100);
		EmoteBubble.NewBubble(5, new WorldUIAnchor(new Vector2(6000f, 4300f)), 60);
		EmoteBubble.NewBubble(2, new WorldUIAnchor(380, 270, 2, 2), 45);
		EmoteBubble.NewBubble(89, new WorldUIAnchor(pl), 360);
		using (var h = new StreamWriter(Path.Combine(dir, "emote.jsonl")))
		{
			h.WriteLine("{\"header\":{\"screen_position\":[" + Fb(screenPosition.X) + "," + Fb(screenPosition.Y) + "],\"screen_width\":" + screenWidth
				+ ",\"screen_height\":" + screenHeight + ",\"reverse_gravity\":" + B(reverse) + ",\"ticks\":" + ticks
				+ ",\"entities\":{\"npc0\":" + PoseJson(new WorldUIAnchor(npc[0])) + ",\"npc1\":" + PoseJson(new WorldUIAnchor(npc[1]))
				+ ",\"player\":" + PoseJson(new WorldUIAnchor(pl)) + "}}}");
			for (int t = 0; t < ticks; t++)
			{
				if (t > 0) EmoteBubble.UpdateAll();
				foreach (var kv in EmoteBubble.byID)
				{
					EmoteBubble b = kv.Value;
					h.WriteLine("{\"tick\":" + t + ",\"id\":" + kv.Key + ",\"emote\":" + b.emote + ",\"life\":" + b.lifeTime
						+ ",\"life_start\":" + b.lifeTimeStart + ",\"frame\":" + b.frame + ",\"frame_counter\":" + b.frameCounter + "}");
				}
				DrawRecorder.Mark("emote " + t);
				spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
				try { EmoteBubble.DrawAll(spriteBatch); }
				catch (Exception e) { Console.WriteLine("[emote-check] draw failed at tick " + t + ": " + e.GetType().Name + " at " + FirstFrames(e)); }
				spriteBatch.End();
			}
		}
		Console.WriteLine("[emote-check] " + EmoteBubble.byID.Count + " bubbles left after " + ticks + " ticks, dir " + dir);
	}

	// Plan 69, 7c part 3, step 2 (NPC_DEFAULTS=<file>): vanilla's NPC.SetDefaults(type) for every type, one line per type:
	// "type townNPC aiStyle isLikeATownNPC IsTownPet" (0/1). tools/gen-npc-cantalk.py's table is checked against it.
	private void ProbeNpcDefaults()
	{
		string file = Environment.GetEnvironmentVariable("NPC_DEFAULTS");
		int count = NPCID.Count;
		using (var w = new StreamWriter(file))
			for (int t = 0; t < count; t++)
			{
				try
				{
					var n = new NPC();
					n.SetDefaults(t);
					w.WriteLine(t + " " + (n.townNPC ? 1 : 0) + " " + n.aiStyle + " " + (n.isLikeATownNPC ? 1 : 0) + " " + (NPCID.Sets.IsTownPet[t] ? 1 : 0));
				}
				catch (Exception e) { w.WriteLine(t + " error " + e.GetType().Name); }
			}
		Console.WriteLine("[npc-defaults] " + count + " types, file " + file);
	}

	// Plan 69 (7g5 s5, FILTER_SWEEP=1): the screen filters and overlays driven by vanilla's own code. For each input state: a fresh
	// FilterManager and OverlayManager, ScreenEffectInitializer.Load, then FILTER_TICKS ticks of the frame's order (Main.cs 17229:
	// Filters.Scene.Update, Overlays.Scene.Update; then SceneState.ApplyVisuals, Main.cs 18015). Lines: [fs-in] the state's inputs
	// (floats as hex bits), [fs-f] one per filter in the active list after each tick (name, flags, the ScreenShaderData fields read
	// by reflection), [fs-o] the same for the overlays, [fs-s] the scene state (the smoothed values). The sky half of
	// ManageSpecialBiomeVisuals (SkyManager) runs too and is not recorded.
	private static object FsGet(object o, string name)
	{
		for (Type t = o.GetType(); t != null; t = t.BaseType)
		{
			FieldInfo fi = t.GetField(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static);
			if (fi != null) return fi.GetValue(o);
		}
		return null;
	}

	private static void FsSetProp(object o, string name, object v)
	{
		for (Type t = o.GetType(); t != null; t = t.BaseType)
		{
			FieldInfo fi = t.GetField("<" + name + ">k__BackingField", BindingFlags.NonPublic | BindingFlags.Instance);
			if (fi != null) { fi.SetValue(o, v); return; }
			fi = t.GetField(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
			if (fi != null) { fi.SetValue(o, v); return; }
		}
		throw new Exception("no member " + name);
	}

	private static string FsF(float f) => FBits(f).ToString("x8");
	private static string FsV2(Vector2 v) => FsF(v.X) + "," + FsF(v.Y);
	private static string FsV3(Vector3 v) => FsF(v.X) + "," + FsF(v.Y) + "," + FsF(v.Z);

	private static string FsShader(Terraria.Graphics.Shaders.ScreenShaderData d)
	{
		return " uop=" + FsF((float)FsGet(d, "_uOpacity")) + " gop=" + FsF((float)FsGet(d, "_globalOpacity")) + " int=" + FsF((float)FsGet(d, "_uIntensity"))
			+ " prog=" + FsF((float)FsGet(d, "_uProgress")) + " col=" + FsV3((Vector3)FsGet(d, "_uColor")) + " sec=" + FsV3((Vector3)FsGet(d, "_uSecondaryColor"))
			+ " tgt=" + FsV2((Vector2)FsGet(d, "_uTargetPosition")) + " dir=" + FsV2((Vector2)FsGet(d, "_uDirection")) + " img=" + FsV2((Vector2)FsGet(d, "_uImageOffset"))
			+ " tpos=" + (FsGet(d, "_texturePosition") is Vector2 tp ? FsV2(tp) : "-") + " wind=" + (FsGet(d, "windSpeed") is float ws ? FsF(ws) : "-");
	}

	private void ProbeFilterSweep()
	{
		int ticks = EnvInt("FILTER_TICKS", 150);
		int from = EnvInt("FILTER_FROM", 0), to = EnvInt("FILTER_TO", int.MaxValue);
		gameMenu = false;
		screenWidth = 800;
		screenHeight = 600;
		maxTilesX = 4200;
		maxTilesY = 1200;
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		for (int i = 0; i < npc.Length; i++) if (npc[i] == null) npc[i] = new NPC();
		// The texture tables the skies' constructors read (the NPC sweep's preface).
		if (waterfallManager == null) waterfallManager = new WaterfallManager();
		try { typeof(AssetInitializer).GetMethod("LoadTextures", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 }); }
		catch (Exception e) { Console.WriteLine("[sweep] LoadTextures stopped: " + (e.InnerException ?? e).GetType().Name); }
		DyeInitializer.Load();
		var gameTime = new GameTime(TimeSpan.FromSeconds(1.0), TimeSpan.FromSeconds(1.0 / 60.0));
		Console.WriteLine("[fs-world] dt=" + FsF((float)gameTime.ElapsedGameTime.TotalSeconds) + " ticks=" + gameTime.ElapsedGameTime.Ticks + " gameplayActive=" + (FocusHelper.GameplayActive ? 1 : 0) + " updateVisualEffects=" + (FocusHelper.UpdateVisualEffects ? 1 : 0));
		var rng = new Random(20261210);
		Func<double> r = () => rng.NextDouble();
		Func<double, double> chance = p => r() < p ? 1.0 : 0.0;
		int nStates = EnvInt("FILTER_STATES", 120);
		int stateNo = 0, throws = 0;
		var scene = typeof(Main).GetField("_playerSceneMetrics", BindingFlags.NonPublic | BindingFlags.Static);
		var applyVisuals = typeof(SceneState).GetMethod("ApplyVisuals", BindingFlags.NonPublic | BindingFlags.Instance);
		// Plan 69, 7g5: states past nStates add the event-driven filters (ev 1 MoonLordShake, 2 CrystalDestruction, 3 CrystalWin: the
		// activation snippets of Main.Update, Projectile.cs 37016 and Main.cs 24310, run each tick).
		int nEvents = EnvInt("FILTER_EVENTS", 4);
		for (int sn = 0; sn < nStates + nEvents; sn++)
		{
			int evKind = sn >= nStates ? sn - nStates + 1 : 0;
			// The input state. States 0-39 are one feature each (the lists below); the rest are random mixes.
			var m = new SceneMetrics();
			string label = "s" + sn;
			var pl = new Player();
			bool b(double p) => chance(p) > 0;
			bool single = sn < 40;
			int feature = single ? sn : -1;
			float rf(float lo, float hi) => (float)(lo + (hi - lo) * r());
			double worldSurface = 280.0, rockLayer = 460.0;
			int tcy = single && (feature == 3 || feature == 21) ? 500 : (int)rf(100f, 1150f);
			int tcx = (int)rf(200f, 4000f);
			if (feature == 4) tcy = 1100; // heat: near the underworld
			Vector2 center = new Vector2(tcx * 16f + 8f, tcy * 16f + 8f);
			bool Pick(int f, double p) => single ? feature == f : b(p);
			// towers: a position near or far from the centre, or none
			Vector2 TowerPos(int f) { if (!Pick(f, 0.12)) return Vector2.Zero; float d = b(0.5) ? rf(100f, 3900f) : rf(4100f, 6000f); return center + new Vector2(d, rf(-300f, 300f)); }
			Vector2 st = TowerPos(5), ne = TowerPos(6), vo = TowerPos(7), so = TowerPos(8);
			Vector2 ml = Pick(9, 0.08) ? center + new Vector2(rf(-5000f, 5000f), rf(-500f, 500f)) : Vector2.Zero;
			int monolith = Pick(10, 0.2) ? (int)rf(0f, 4.99f) : -1;
			if (single && feature >= 11 && feature <= 15) monolith = feature - 11;
			bool rain = Pick(16, 0.3), snow = Pick(17, 0.3), desert = Pick(18, 0.25);
			if (single && feature == 16) snow = true; if (single && feature == 17) { snow = true; rain = true; }
			bool sandVisible = Pick(19, 0.15);
			bool bloodMoonMonolith = Pick(20, 0.1), noirMonolith = Pick(21, 0.1), crtMonolith = Pick(22, 0.1), retroMonolith = Pick(23, 0.1), radioMonolith = Pick(24, 0.1);
			pl.vortexMonolithShader = Pick(25, 0.08); pl.nebulaMonolithShader = Pick(26, 0.08); pl.stardustMonolithShader = Pick(27, 0.08); pl.solarMonolithShader = Pick(28, 0.08);
			pl.moonLordMonolithShader = Pick(29, 0.08); pl.bloodMoonMonolithShader = Pick(30, 0.08); pl.dontStarveShader = Pick(31, 0.08); pl.noirShader = Pick(32, 0.08);
			pl.CRTMonolithShader = Pick(33, 0.08); pl.retroMonolithShader = Pick(34, 0.08);
			pl.sunScorchCounter = Pick(35, 0.15) ? (int)rf(1f, 300f) : 0;
			bool behind = b(0.4);
			int graveTiles = Pick(36, 0.15) ? (int)rf(16f, 36f) : 0;
			bool zoneShimmer = Pick(37, 0.08);
			float shimmerAlpha0 = zoneShimmer ? 0f : (b(0.1) ? rf(0f, 1f) : 0f);
			bool bloodMoon = Pick(38, 0.15), dayTime = single ? feature != 39 : b(0.5);
			double time = dayTime ? rf(0f, 54000f) : rf(0f, 32400f);
			float windSpeed = (float)Math.Round(rf(-1.2f, 1.2f), 2), cloud = b(0.4) ? rf(0f, 1f) : 0f, raining = b(0.3) ? rf(0f, 1f) : 0f;
			float severity = b(0.5) ? rf(0.1f, 1f) : 0f;
			bool storm = b(0.9), heat = b(0.9), dontStarveWorld = b(0.1), remix = b(0.05);
			int waveQuality = b(0.8) ? 3 : (int)rf(0f, 3f);
			int moonPhase = (int)rf(0f, 7.99f);
			bool star = false;
			Vector2 screenPos = new Vector2(rf(0f, 60000f), rf(0f, 17000f));
			Microsoft.Xna.Framework.Color tile = new Microsoft.Xna.Framework.Color((int)rf(40f, 255f), (int)rf(40f, 255f), (int)rf(40f, 255f), 255);
			if (from > sn || to < sn) continue;
			// inputs onto the statics and the metrics
			maxTilesX = 4200; maxTilesY = 1200; Main.worldSurface = worldSurface; Main.rockLayer = rockLayer;
			Main.bloodMoon = bloodMoon; Main.dayTime = dayTime; Main.time = time; Main.windSpeedCurrent = windSpeed; Main.cloudAlpha = cloud; Main.maxRaining = raining;
			Main.UseStormEffects = storm; Main.UseHeatDistortion = heat; Main.WaveQuality = waveQuality; Main.moonPhase = moonPhase; Main.remixWorld = remix;
			Main.dontStarveWorld = dontStarveWorld; Main.starGame = star; Main.tileColor = tile; Main.shimmerAlpha = shimmerAlpha0; Main.shimmerDarken = 0f;
			Main.screenPosition = screenPos; Main.GraveyardVisualIntensity = 0f; Main.GlobalTimeWrappedHourly = 45.5f;
			Sandstorm.Happening = sandVisible; Sandstorm.Severity = severity; Main.bgStyle = sandVisible ? 2 : 0; Main.bgDelay = 0;
			m.ZoneRain = rain; m.ZoneSnow = snow; m.ZoneDesert = desert; m.ZoneSandstorm = sandVisible; m.ZoneShimmer = zoneShimmer;
			FsSetProp(m, "Center", center); FsSetProp(m, "TileCenter", new Microsoft.Xna.Framework.Point(tcx, tcy)); FsSetProp(m, "ActiveMonolithType", monolith); FsSetProp(m, "BloodMoonMonolith", bloodMoonMonolith);
			FsSetProp(m, "NoirMonolith", noirMonolith); FsSetProp(m, "CRTMonolith", crtMonolith); FsSetProp(m, "RetroMonolith", retroMonolith); FsSetProp(m, "RadioThingMonolith", radioMonolith);
			FsSetProp(m, "BehindBackwall", behind); FsSetProp(m, "GraveyardTileCount", graveTiles); FsSetProp(m, "PerspectivePlayer", pl); FsSetProp(m, "TownNPCCount", 0); FsSetProp(m, "ShimmerMonolithState", 0);
			m.ClosestNPCPosition[493] = st; m.ClosestNPCPosition[507] = ne; m.ClosestNPCPosition[422] = vo; m.ClosestNPCPosition[517] = so; m.ClosestNPCPosition[398] = ml;
			// Odd states run with gameplay active (the sandstorm and blizzard textures drift); even states do not (FocusHelper).
			FocusHelper.IsSelectedApplication = (sn & 1) == 1; Main.gamePaused = false;
			scene.SetValue(null, m);
			string inputs = "[fs-in] " + label + " tc=" + tcx + "," + tcy + " center=" + FsV2(center) + " rain=" + (rain ? 1 : 0) + " snow=" + (snow ? 1 : 0) + " desert=" + (desert ? 1 : 0)
				+ " sandvis=" + (sandVisible ? 1 : 0) + " st=" + FsV2(st) + " ne=" + FsV2(ne) + " vo=" + FsV2(vo) + " so=" + FsV2(so) + " ml=" + FsV2(ml) + " monolith=" + monolith
				+ " bmm=" + (bloodMoonMonolith ? 1 : 0) + " nm=" + (noirMonolith ? 1 : 0) + " crt=" + (crtMonolith ? 1 : 0) + " retro=" + (retroMonolith ? 1 : 0) + " radio=" + (radioMonolith ? 1 : 0)
				+ " pv=" + (pl.vortexMonolithShader ? 1 : 0) + " pn=" + (pl.nebulaMonolithShader ? 1 : 0) + " ps=" + (pl.stardustMonolithShader ? 1 : 0) + " psol=" + (pl.solarMonolithShader ? 1 : 0)
				+ " pml=" + (pl.moonLordMonolithShader ? 1 : 0) + " pbm=" + (pl.bloodMoonMonolithShader ? 1 : 0) + " pds=" + (pl.dontStarveShader ? 1 : 0) + " pnoir=" + (pl.noirShader ? 1 : 0)
				+ " pcrt=" + (pl.CRTMonolithShader ? 1 : 0) + " pretro=" + (pl.retroMonolithShader ? 1 : 0) + " scorch=" + pl.sunScorchCounter + " behind=" + (behind ? 1 : 0) + " grave=" + graveTiles
				+ " zshimmer=" + (zoneShimmer ? 1 : 0) + " shalpha=" + FsF(shimmerAlpha0) + " bloodmoon=" + (bloodMoon ? 1 : 0) + " day=" + (dayTime ? 1 : 0) + " time=" + FBits((float)time).ToString("x8") + " timeD=" + time.ToString("R", System.Globalization.CultureInfo.InvariantCulture)
				+ " wind=" + FsF(windSpeed) + " cloud=" + FsF(cloud) + " raining=" + FsF(raining) + " severity=" + FsF(severity) + " storm=" + (storm ? 1 : 0) + " heat=" + (heat ? 1 : 0)
				+ " dsworld=" + (dontStarveWorld ? 1 : 0) + " remix=" + (remix ? 1 : 0) + " wq=" + waveQuality + " moon=" + moonPhase + " spos=" + FsV2(screenPos) + " sh=" + screenHeight
				+ " tile=" + tile.R + "," + tile.G + "," + tile.B + " mx=" + maxTilesX + " my=" + maxTilesY + " ws=" + worldSurface.ToString("R", System.Globalization.CultureInfo.InvariantCulture) + " rl=" + rockLayer.ToString("R", System.Globalization.CultureInfo.InvariantCulture)
				+ " gt=" + FsF(GlobalTimeWrappedHourly) + " active=" + (FocusHelper.UpdateVisualEffects ? 1 : 0) + " ev=" + evKind;
			Console.WriteLine(inputs);
			try
			{
				Terraria.Graphics.Effects.Filters.Scene = new FilterManager();
				Terraria.Graphics.Effects.Overlays.Scene = new OverlayManager();
				Terraria.Initializers.ScreenEffectInitializer.Load();
				var state = new SceneState();
				state.Reset();
				var filters = Terraria.Graphics.Effects.Filters.Scene;
				var afField = typeof(FilterManager).GetField("_activeFilters", BindingFlags.NonPublic | BindingFlags.Instance);
				var aoField = typeof(OverlayManager).GetField("_activeOverlays", BindingFlags.NonPublic | BindingFlags.Instance);
				var names = new List<string>();
				foreach (var kv in (Dictionary<string, Filter>)FsGet(filters, "_effects")) names.Add(kv.Key);
				var onames = new List<string>();
				foreach (var kv in (Dictionary<string, Overlay>)FsGet(Terraria.Graphics.Effects.Overlays.Scene, "_effects")) onames.Add(kv.Key);
				int moonCountdown = 100;
				for (int k = 0; k < ticks; k++)
				{
					var fsc = Terraria.Graphics.Effects.Filters.Scene;
					if (evKind == 1)
					{
						if (moonCountdown > 0)
						{
							float num5 = MathHelper.Clamp((float)Math.Sin((float)moonCountdown / 60f * 0.5f) * 2f, 0f, 1f);
							num5 *= 0.75f - 0.5f * ((float)moonCountdown / (float)NPC.MaxMoonLordCountdown);
							if (!fsc["MoonLordShake"].IsActive()) fsc.Activate("MoonLordShake", center);
							fsc["MoonLordShake"].GetShader().UseIntensity(num5);
						}
						else if (fsc["MoonLordShake"].IsActive()) fsc.Deactivate("MoonLordShake");
						if (moonCountdown > 0) moonCountdown--;
					}
					if (evKind == 2)
					{
						if (!fsc["CrystalDestructionVortex"].IsActive()) fsc.Activate("CrystalDestructionVortex", default(Vector2));
						if (!fsc["CrystalDestructionColor"].IsActive()) fsc.Activate("CrystalDestructionColor", default(Vector2));
						float num1018 = Math.Min(1f, (float)k / 120f);
						fsc["CrystalDestructionColor"].GetShader().UseIntensity(num1018);
						fsc["CrystalDestructionVortex"].GetShader().UseIntensity(num1018 * 2f).UseProgress(0f).UseTargetPosition(center);
					}
					if (evKind == 3 && k < 120)
					{
						float progress = MathHelper.Clamp((float)(k * 4) / 450f, 0f, 1f);
						if (!fsc["CrystalWin"].IsActive()) fsc.Activate("CrystalWin", center);
						else fsc["CrystalWin"].GetShader().UseProgress(progress);
						fsc["CrystalWin"].GetShader().UseTargetPosition(center);
					}
					if (evKind == 4)
					{
						// The pillar's draw (Main.cs 24541-24593): the shield strength 0..max over ticks 0-59, then ai[3] 1..120 with no shield, then quiet.
						if (k == 0) fsc.Activate("Vortex", center);
						int strength = k < 60 ? (k < 20 ? 0 : (k * 7) % 150 + 1) : 0;
						float ai3 = k >= 60 && k < 120 ? (float)(k - 59) : (k < 30 && k >= 10 ? (float)(k - 9) : 0f);
						float num318 = (float)strength / (float)NPC.ShieldStrengthTowerMax;
						if (strength > 0)
						{
							float num319 = 0f;
							if (ai3 > 0f && ai3 <= 30f) num319 = 1f - ai3 / 30f;
							fsc["Vortex"].GetShader().UseIntensity(1f + num319).UseProgress(0f);
						}
						else if (ai3 > 0f)
						{
							float num320 = ai3 / 120f;
							fsc["Vortex"].GetShader().UseIntensity(Math.Min(5f, 15f * num320) + 1f).UseProgress(num320);
						}
						else fsc["Vortex"].GetShader().UseIntensity(0f).UseProgress(0f);
					}
					Terraria.Graphics.Effects.Filters.Scene.Update(gameTime);
					Terraria.Graphics.Effects.Overlays.Scene.Update(gameTime);
					applyVisuals.Invoke(state, new object[] { m });
					state.skipTransitions = false;
					foreach (string nm in names)
					{
						Filter f = Terraria.Graphics.Effects.Filters.Scene[nm];
						var list = (LinkedList<Filter>)afField.GetValue(filters);
						if (!list.Contains(f)) continue;
						Console.WriteLine("[fs-f] " + label + " t=" + k + " pos=" + Array.IndexOf(list.ToArray(), f) + " name=" + nm + " act=" + (f.Active ? 1 : 0) + " op=" + FsF(f.Opacity) + " hid=" + (f.IsHidden ? 1 : 0)
							+ " vis=" + (f.IsVisible() ? 1 : 0) + FsShader(f.GetShader()));
					}
					foreach (string nm in onames)
					{
						Overlay o = Terraria.Graphics.Effects.Overlays.Scene[nm];
						if (o.Mode == OverlayMode.Inactive && o.Opacity == 0f) continue;
						Console.WriteLine("[fs-o] " + label + " t=" + k + " name=" + nm + " mode=" + (int)o.Mode + " op=" + FsF(o.Opacity) + " vis=" + (o.IsVisible() ? 1 : 0) + FsShader(((SimpleOverlay)o).GetShader()));
					}
					Console.WriteLine("[fs-s] " + label + " t=" + k + " outside=" + FsF(state.outsideWeatherEffectIntensity) + " grave=" + FsF(Main.GraveyardVisualIntensity) + " shalpha=" + FsF(Main.shimmerAlpha)
						+ " darken=" + FsF(Main.shimmerDarken) + " deer=" + FsF((float)FsGet(state, "_deerclopsBlizzardSmoothedEffect")));
				}
				stateNo++;
			}
			catch (Exception e)
			{
				throws++;
				Exception inner = e is TargetInvocationException && e.InnerException != null ? e.InnerException : e;
				Console.WriteLine("[sweep-throw] filter state " + label + " " + inner.GetType().Name + " " + inner.Message + " at " + FirstFrames(inner));
			}
		}
		Console.WriteLine("[sweep] filter states " + stateNo + " ticks " + ticks + " throws " + throws);
	}

	// Plan 69, 7c part 5 step 1 (NPC_SWEEP_ALL=1): every NPC type (0 .. NPCID.Count-1), one scratch NPC each in three fixed draw
	// states, "<type>f0" (frame 0 facing right), "<type>fm" (the middle frame facing left) and "<type>fl" (the last frame facing
	// right), each drawn by vanilla's DrawNPCDirect in its own Begin/End with a DRAW_RECORD mark "npc <label>" and a [draw-state]
	// line (the format of the batch's lines: npc_draw_check reads it). Then one 120-tick FindFrame sequence per type with the
	// scripted inputs of the walk and airborne checks ([frame-seq] lines, the format of npc_frame_check, no scen=). The lighting
	// is the no-lights stub (Lighting.Initialize, no lights) and the clocks are fixed. A call that throws is printed as
	// [sweep-throw] and that draw or frame is skipped; the type is then listed as throwing, not compared.
	private void ProbeNpcSweepAll()
	{
		int count = NPCID.Count;
		var ic = System.Globalization.CultureInfo.InvariantCulture;
		gameMenu = false;
		screenWidth = 800;
		screenHeight = 600;
		screenPosition = new Vector2(6000f, 4500f);
		// As the base probe: vanilla's draw reads Main.player[myPlayer] (the name-over distance test), so the array is filled.
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		for (int x = 380; x < 640; x++)
			for (int y = 280; y < 340; y++)
				if (tile[x, y] == null) tile[x, y] = new Tile();
		Lighting.Initialize();
		for (int i = 0; i < npc.Length; i++) if (npc[i] == null) npc[i] = new NPC();
		for (int gi = 0; gi < gore.Length; gi++) if (gore[gi] == null) gore[gi] = new Gore();
		// FindFrame of 23, 60 and 151 spawns dust (Dust.NewDust reads every slot of Main.dust): the slots exist, as in vanilla.
		for (int di = 0; di < dust.Length; di++) if (dust[di] == null) dust[di] = new Dust();
		for (int j = 0; j < TextureAssets.Npc.Length; j++)
			if (TextureAssets.Npc[j] != null) DrawRecorder.Name(TextureAssets.Npc[j].Value, "Images/NPC_" + j);
		// Vanilla's texture table, all of it (AssetInitializer.LoadTextures, the mode of Load(false)): the chains, the boss parts
		// and the extras that the NPC draws read. Main.Initialize creates the waterfall manager (Main.cs 6611) that the method
		// calls half-way (AssetInitializer.cs 771); without it the method stopped there, before BoneArm, Chain(s), Golem, Probe,
		// PumpkingArm and the other tables the boss draws read. Its last steps (Main's resource-set and minimap managers) still
		// stop it, after every texture assignment.
		if (waterfallManager == null) waterfallManager = new WaterfallManager();
		try
		{
			typeof(AssetInitializer).GetMethod("LoadTextures", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 });
			Console.WriteLine("[sweep] LoadTextures done");
		}
		catch (Exception e)
		{
			Exception inner = e.InnerException ?? e;
			Console.WriteLine("[sweep] LoadTextures stopped: " + inner.GetType().Name + " at " + inner.StackTrace.Split('\n')[0].Trim());
		}
		// The misc and dye shaders (Main.Initialize calls DyeInitializer.Load, Main.cs 6777): Queen Slime's, the Empress's and
		// the town slimes' draws read GameShaders.Misc by name.
		try
		{
			DyeInitializer.Load();
			Console.WriteLine("[sweep] DyeInitializer done");
		}
		catch (Exception e)
		{
			Console.WriteLine("[sweep] DyeInitializer stopped: " + e.GetType().Name + " at " + e.StackTrace.Split('\n')[0].Trim());
		}
		// Plan 69, 7g5 s6: the screen filters, overlays and skies (Main.cs 11032 runs this in PostContentLoadInitialize, which the
		// probe never reaches): the lunar pillar shields (422, 493, 507, 517) set `Filters.Scene[key]` in their draw and threw
		// without it.
		try
		{
			Terraria.Initializers.ScreenEffectInitializer.Load();
			Console.WriteLine("[sweep] ScreenEffectInitializer done");
		}
		catch (Exception e)
		{
			Console.WriteLine("[sweep] ScreenEffectInitializer stopped: " + e.GetType().Name + " at " + e.StackTrace.Split('\n')[0].Trim());
		}
		// The sizes of the extra and glow sheets, for the port's special draws (`[tex-size] Images/Extra_N WxH`).
		for (int q = 0; q < TextureAssets.Extra.Length; q++)
		{
			try { if (TextureAssets.Extra[q] != null && TextureAssets.Extra[q].Value != null) Console.WriteLine("[tex-size] Images/Extra_" + q + " " + TextureAssets.Extra[q].Width() + "x" + TextureAssets.Extra[q].Height()); } catch (Exception) { }
		}
		for (int q = 0; q < TextureAssets.GlowMask.Length; q++)
		{
			try { if (TextureAssets.GlowMask[q] != null && TextureAssets.GlowMask[q].Value != null) Console.WriteLine("[tex-size] Images/Glow_" + q + " " + TextureAssets.GlowMask[q].Width() + "x" + TextureAssets.GlowMask[q].Height()); } catch (Exception) { }
		}
		// The sizes of the pulley, flying carpet and frozen sheets (plan 69, 7e6-b layers 24, 03_Carpet and 33).
		try { Console.WriteLine("[tex-size] Images/Pulley " + TextureAssets.Pulley.Width() + "x" + TextureAssets.Pulley.Height()); } catch (Exception) { }
		try { Console.WriteLine("[tex-size] Images/FlyingCarpet " + TextureAssets.FlyingCarpet.Width() + "x" + TextureAssets.FlyingCarpet.Height()); } catch (Exception) { }
		try { Console.WriteLine("[tex-size] Images/Frozen " + TextureAssets.Frozen.Width() + "x" + TextureAssets.Frozen.Height()); } catch (Exception) { }
		Main.timeForVisualEffects = 1234.0;
		Main.GlobalTimeWrappedHourly = 45.5f;
		// The UI pulse (Main.DoUpdate_AnimateCursorColors, 190-255 once running; the probe runs no update, so it would read 0):
		// Golem's head lights and overlays (246, 249) draw in it. A value inside the pulse, printed on the `[sweep] world` line.
		Main.mouseTextColor = 222;
		int setupThrows = 0, drawThrows = 0, frameThrows = 0;
		for (int t = 0; t < count; t++)
		{
			Vector2 pos = new Vector2(6400f + 96f * (t % 40), 4800f + 96f * (t / 40));
			int frames = 1;
			try
			{
				// Vanilla loads an NPC's sheet on its first use (LoadNPC, as its spawn does); the probe's Initialize does not.
				LoadNPC(t);
				var probeNpc = new NPC();
				probeNpc.SetDefaults(t);
				probeNpc.SetFrameSize();
				frames = Math.Max(1, Main.npcFrameCount[t]);
			}
			catch (Exception e)
			{
				setupThrows++;
				Console.WriteLine("[sweep-throw] type " + t + " setup " + e.GetType().Name + " at " + FirstFrames(e));
				continue;
			}
			// Six draw states: frame 0 facing right, the middle frame facing left, the last frame facing right, `fw`: frame 0
			// facing right while `wet` (626, 627 and 692 read it in the draw), and two AI draw states: `fa` (the middle frame,
			// left, ai[] = 2, 30, 30, 0, localAI[0] = 30, localAI[3] = 30) and `fb` (the last frame, right, ai[] = 1, 10, 0, 0,
			// localAI[0] = 90, localAI[3] = 120). The compare notes the AI draw states' mismatches without a status.
			// Plan 69, L4 part 2 (new run letters): 548 has a seventh state, `fs`: frame 0 facing right with `dontTakeDamageFromHostiles`
			// set (the squash of its flare, NPC.cs 6291). Every other type keeps the six states.
			// Plan 69, L4 part 4: the lunar pillars (422, 493, 507, 517) have two more states: `fh` (the shield up: the four
			// `NPC.ShieldStrengthTower*` statics at 60, `ai[3]` 0) and `fk` (breaking: no shield, `ai[3]` 10). The statics are
			// reset after the type's states.
			bool pillarType = t == 422 || t == 493 || t == 507 || t == 517;
			for (int v = 0; v < (t == 548 ? 7 : (pillarType ? 9 : 6)); v++)
			{
				if (pillarType)
				{
					int shieldSet = v == 7 ? 60 : 0;
					NPC.ShieldStrengthTowerSolar = shieldSet;
					NPC.ShieldStrengthTowerVortex = shieldSet;
					NPC.ShieldStrengthTowerNebula = shieldSet;
					NPC.ShieldStrengthTowerStardust = shieldSet;
				}
				string label = t + "f" + "0mlwabshk"[v];
				NPC s = new NPC();
				try
				{
					s.SetDefaults(t);
					s.SetFrameSize();
					s.whoAmI = t;
					s.active = true;
					s.position = pos;
					int k = v == 0 || v == 3 || v == 6 ? 0 : (v == 1 || v == 4 ? frames / 2 : frames - 1);
					s.wet = v == 3;
					if (v == 6) s.dontTakeDamageFromHostiles = true;
					if (v == 8) s.ai[3] = 10f;
					if (v == 4) { s.ai[0] = 2f; s.ai[1] = 30f; s.ai[2] = 30f; s.localAI[0] = 30f; s.localAI[3] = 30f; }
					if (v == 5) { s.ai[0] = 1f; s.ai[1] = 10f; s.localAI[0] = 90f; s.localAI[3] = 120f; }
					s.frame.Y = k * s.frame.Height;
					s.spriteDirection = v == 1 || v == 4 ? -1 : 1;
					s.direction = s.spriteDirection;
					for (int q = 0; q < s.oldPos.Length; q++) s.oldPos[q] = pos - new Vector2(3f * q, 0f);
				}
				catch (Exception e)
				{
					setupThrows++;
					Console.WriteLine("[sweep-throw] type " + t + " state " + label + " setup " + e.GetType().Name + " at " + FirstFrames(e));
					continue;
				}
				DrawRecorder.Mark("npc " + label);
				// plan 69, 7g1 a1: the sweep batch is tagged for the recorder (this file is not rewritten)
				DrawRecorder.SetBlend(BlendState.AlphaBlend);
				spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
				try
				{
					s.SetFrameSize();
					// 696's draw jitters its copies with `Utils.RandomInt` on `Main.TileFrameSeed` (Main.cs 24129), which vanilla starts
					// from a Guid per session and steps every fifth `DoDraw`: a fixed seed per draw state, printed below, so two runs agree.
					Main.TileFrameSeed = (ulong)(20261207 + t * 8 + v);
					Microsoft.Xna.Framework.Color lc = Lighting.GetColor((int)((double)s.position.X + (double)s.width * 0.5) / 16, (int)(((double)s.position.Y + (double)s.height * 0.5) / 16.0));
					Console.WriteLine("[draw-state] npc " + label
						+ " type=" + s.type + " aiStyle=" + s.aiStyle
						+ " pos=" + s.position.X.ToString("R", ic) + "," + s.position.Y.ToString("R", ic)
						+ " size=" + s.width + "," + s.height
						+ " scale=" + s.scale.ToString("R", ic) + " rot=" + s.rotation.ToString("R", ic)
						+ " dir=" + s.spriteDirection + " gfxOffY=" + s.gfxOffY.ToString("R", ic)
						+ " alpha=" + s.alpha
						+ " color=" + s.color.R + "," + s.color.G + "," + s.color.B + "," + s.color.A
						+ " frame=" + s.frame.X + "," + s.frame.Y + "," + s.frame.Width + "," + s.frame.Height
						+ " light=" + lc.R + "," + lc.G + "," + lc.B + "," + lc.A
						+ " npcFrameCount=" + frames
						+ " tex=" + TextureAssets.Npc[t].Width() + "x" + TextureAssets.Npc[t].Height()
						+ " screen=" + screenPosition.X.ToString("R", ic) + "," + screenPosition.Y.ToString("R", ic)
						+ " shimmer=" + s.shimmerTransparency.ToString("R", ic) + " wet=" + (s.wet ? 1 : 0)
						+ " ai0=" + s.ai[0].ToString("R", ic) + " ai1=" + s.ai[1].ToString("R", ic)
						+ " localAI3=" + s.localAI[3].ToString("R", ic)
						+ " ai2=" + s.ai[2].ToString("R", ic) + " ai3=" + s.ai[3].ToString("R", ic) + " localAI0=" + s.localAI[0].ToString("R", ic)
						+ " localAI1=" + s.localAI[1].ToString("R", ic) + " localAI2=" + s.localAI[2].ToString("R", ic)
						+ " whoAmI=" + s.whoAmI + " tileFrameSeed=" + Main.TileFrameSeed
						+ " dontTakeDamageFromHostiles=" + (s.dontTakeDamageFromHostiles ? 1 : 0)
						+ " shieldSolar=" + NPC.ShieldStrengthTowerSolar + " shieldVortex=" + NPC.ShieldStrengthTowerVortex
						+ " shieldNebula=" + NPC.ShieldStrengthTowerNebula + " shieldStardust=" + NPC.ShieldStrengthTowerStardust
						+ " shieldMax=" + NPC.ShieldStrengthTowerMax
						+ " tnvi=" + s.townNpcVariationIndex + " alt=" + s.altTexture
						+ " townNPC=" + (s.townNPC ? 1 : 0) + " townSlime=" + (NPCID.Sets.IsTownSlime[t] ? 1 : 0)
						+ " tfve=" + Main.timeForVisualEffects.ToString("R", ic) + " gt=" + Main.GlobalTimeWrappedHourly.ToString("R", ic)
						+ " oldpos=" + string.Join(";", Array.ConvertAll(s.oldPos, vv => vv.X.ToString("R", ic) + ":" + vv.Y.ToString("R", ic))));
					// Vanilla's draw of some types draws from Main.rand (a jitter): each draw gets its own seeded stream, so the
					// record is the same on every run.
					rand = new UnifiedRandom(20261207 + t * 8 + v);
					DrawNPCDirect(spriteBatch, s, false, screenPosition);
				}
				catch (Exception e)
				{
					drawThrows++;
					Console.WriteLine("[sweep-throw] type " + t + " draw " + label + " " + e.GetType().Name + " at " + e.StackTrace.Split('\n')[0].Trim());
				}
				// plan 69, 7g1 a1: the sweep batch is tagged for the recorder (this file is not rewritten)
				DrawRecorder.SetBlend(null);
				spriteBatch.End();
			}
			if (pillarType) { NPC.ShieldStrengthTowerSolar = 0; NPC.ShieldStrengthTowerVortex = 0; NPC.ShieldStrengthTowerNebula = 0; NPC.ShieldStrengthTowerStardust = 0; }
			// The frame sequence: 120 ticks of vanilla's FindFrame (then the AI-state phase below) with scripted velocity, facing and airborne ticks.
			NPC fn = new NPC();
			try { fn.SetDefaults(t); fn.SetFrameSize(); fn.whoAmI = t; fn.position = pos; fn.active = true; }
			catch (Exception e)
			{
				setupThrows++;
				Console.WriteLine("[sweep-throw] type " + t + " frame setup " + e.GetType().Name + " at " + FirstFrames(e));
				continue;
			}
			int frameThrewAt = -1;
			for (int tk = 0; tk < 120; tk++)
			{
				fn.velocity = new Vector2(tk % 40 < 20 ? 1.5f : 0f, (tk / 10) % 3 == 0 ? -2f : ((tk / 10) % 3 == 1 ? 2f : 0f));
				fn.aiAction = (tk >= 30 && tk < 38) ? 1 : 0;
				fn.direction = (tk / 25) % 2 == 0 ? 1 : -1;
				// Plan 69, 7g5: Queen Slime's FindFrame reads life (half) and noGravity: both alternate in the plain phase.
				if (t == 657) { fn.life = (tk / 30) % 2 == 0 ? fn.lifeMax : fn.lifeMax / 2; fn.noGravity = (tk / 15) % 2 == 1; }
				int pre = fn.spriteDirection;
				string preLai = PreLocalAI(fn);
				int dustB = CountActiveDust(139, 142) + CountActiveDust(216, 216);
				int goreB = CountActiveGore(580, 582);
				int emoteB = EmoteBubble.byID.Count;
				rand = new UnifiedRandom(20261207 + t);
				try { fn.FindFrame(); }
				catch (Exception e)
				{
					frameThrows++;
					frameThrewAt = tk;
					Console.WriteLine("[sweep-throw] type " + t + " frame tk " + tk + " " + e.GetType().Name + " at " + FirstFrames(e));
					break;
				}
				Console.WriteLine("[frame-seq] npc " + t + " t=" + tk + " vx=" + fn.velocity.X.ToString("R", ic) + " vy=" + fn.velocity.Y.ToString("R", ic) + " ai=" + fn.aiAction + " dirIn=" + fn.direction + " pre=" + pre + " dir=" + fn.spriteDirection + " index=" + (fn.frame.Height > 0 ? fn.frame.Y / fn.frame.Height : -1) + " fy=" + fn.frame.Y + " counter=" + fn.frameCounter.ToString("R", ic) + " ai2=" + fn.ai[2].ToString("R", ic) + " ai0=" + fn.ai[0].ToString("R", ic) + " wet=0" + preLai + PostState(fn)
					+ " fxdust=" + (CountActiveDust(139, 142) + CountActiveDust(216, 216) - dustB) + " fxgore=" + (CountActiveGore(580, 582) - goreB) + " fxemote=" + (EmoteBubble.byID.Count - emoteB));
			}
			if (frameThrewAt >= 0) continue;
			// The AI-state phase (ticks 120-389, `ph=ai`): nine 30-tick segments with one AI field set each tick (the rest 0),
			// mostly grounded, so the attack, throw and state frames run: 0 ai[2] = 1..30; 1 ai[2] = -1..-30; 2 ai[2] = 5 and
			// ai[1] = 0, 2, ..58; 3, 4, 5 ai[0] = 1, 2, 5 with ai[1] = 0..29; 6 ai[3] = 1 then -1; 7 localAI[0] = 2, 3, 4 with
			// localAI[2] = localAI[3] = 1; 8 `wet` (ai[] 0). A throw here is listed as [sweep-throw-ai] and ends the phase for the type.
			for (int tk = 120; tk < 390; tk++)
			{
				int seg = (tk - 120) / 30, k = (tk - 120) % 30;
				fn.velocity = new Vector2(k % 20 < 14 ? 1.5f : 0f, k / 10 == 2 ? -2f : 0f);
				fn.aiAction = 0;
				fn.direction = (k / 15) % 2 == 0 ? 1 : -1;
				for (int q = 0; q < 4; q++) { fn.ai[q] = 0f; fn.localAI[q] = 0f; }
				fn.wet = seg == 8;
				switch (seg)
				{
					case 0: fn.ai[2] = k + 1; break;
					case 1: fn.ai[2] = -(k + 1); break;
					case 2: fn.ai[2] = 5f; fn.ai[1] = 2 * k; break;
					case 3: fn.ai[0] = 1f; fn.ai[1] = k; break;
					case 4: fn.ai[0] = 2f; fn.ai[1] = k; break;
					case 5: fn.ai[0] = 5f; fn.ai[1] = k; break;
					case 6: fn.ai[3] = k < 15 ? 1f : -1f; break;
					case 8: break;
					default: fn.localAI[0] = 2 + k / 10; fn.localAI[2] = 1f; fn.localAI[3] = 1f; break;
				}
				float a0 = fn.ai[0], a1 = fn.ai[1], a2 = fn.ai[2], a3 = fn.ai[3], l0 = fn.localAI[0], l2 = fn.localAI[2], l3 = fn.localAI[3];
				int pre = fn.spriteDirection;
				string preLai = PreLocalAI(fn);
				int dustB = CountActiveDust(139, 142) + CountActiveDust(216, 216);
				int goreB = CountActiveGore(580, 582);
				int emoteB = EmoteBubble.byID.Count;
				rand = new UnifiedRandom(20261207 + t);
				try { fn.FindFrame(); }
				catch (Exception e)
				{
					Console.WriteLine("[sweep-throw-ai] type " + t + " frame tk " + tk + " " + e.GetType().Name + " at " + FirstFrames(e));
					break;
				}
				Console.WriteLine("[frame-seq] npc " + t + " t=" + tk + " ph=ai vx=" + fn.velocity.X.ToString("R", ic) + " vy=" + fn.velocity.Y.ToString("R", ic) + " ai=" + fn.aiAction + " dirIn=" + fn.direction + " pre=" + pre + " dir=" + fn.spriteDirection + " index=" + (fn.frame.Height > 0 ? fn.frame.Y / fn.frame.Height : -1) + " fy=" + fn.frame.Y + " counter=" + fn.frameCounter.ToString("R", ic)
					+ " ai0=" + a0.ToString("R", ic) + " ai1=" + a1.ToString("R", ic) + " ai2=" + a2.ToString("R", ic) + " ai3=" + a3.ToString("R", ic) + " lai0=" + l0.ToString("R", ic) + " lai2=" + l2.ToString("R", ic) + " lai3=" + l3.ToString("R", ic) + " wet=" + (seg == 8 ? 1 : 0) + preLai + PostState(fn)
					+ " fxdust=" + (CountActiveDust(139, 142) + CountActiveDust(216, 216) - dustB) + " fxgore=" + (CountActiveGore(580, 582) - goreB) + " fxemote=" + (EmoteBubble.byID.Count - emoteB));
			}
		}
		Console.WriteLine("[sweep] world getGoodWorld=" + (Main.getGoodWorld ? 1 : 0) + " mechQueenUp=" + (NPC.IsMechQueenUp ? 1 : 0) + " wind=" + Main.WindForVisuals.ToString("R", System.Globalization.CultureInfo.InvariantCulture)
			+ " mouseTextColor=" + Main.mouseTextColor + " golemBoss=" + NPC.golemBoss);
		Console.WriteLine("[sweep] types " + count + " setup-throws " + setupThrows + " draw-throws " + drawThrows + " frame-throws " + frameThrows);
	}

	// Plan 69 (7d1, PROJ_SWEEP_ALL=1): every projectile type (0 .. ProjectileID.Count-1), one scratch projectile each in four fixed
	// draw states, each drawn by vanilla's DrawProjDirect in its own Begin/End with a DRAW_RECORD mark "proj <type><state>" and a
	// [draw-state] proj line with the fields the draw reads (the port's examples/proj_sweep_check reads it):
	//   s0: frame 0, spriteDirection 1, rotation 0, velocity (3, -1.5), ai[] and localAI[] 0, the SetDefaults alpha, the no-lights
	//       stub (black light);
	//   sm: the middle frame (projFrames / 2), spriteDirection -1, rotation 0.75, velocity (-2, 1), white light (Main.gameMenu on:
	//       Lighting.GetColor returns White; DrawProjDirect itself never reads gameMenu);
	//   sl: the last frame, spriteDirection 1, rotation -0.5, velocity (0, 4), alpha 100, white light;
	//   sa: the AI state: the middle frame, spriteDirection -1, rotation 0.75, velocity (-2, 1), ai[] = 1, 12, 0, localAI[] = 20, 40,
	//       3, white light.
	// oldPos[q] = position - (3q, 0), oldRot[q] = rotation - 0.1q, oldSpriteDirection[q] = spriteDirection. The projectile is
	// Main.projectile[0] (whoAmI 0, owner 0: Main.player[0], a fresh Player). Main.rand and Main.TileFrameSeed are seeded per state
	// (20261208 + type * 8 + state) and printed. A call that throws is printed as [sweep-throw] and that state is skipped.
	// One `[proj-type]` line per type gives the per-type tables the draw reads (projFrames, the sets, the SetDefaults flags).
	// Plan 69 (7d5a follow-up, user decision 2026-12-08): the whips (aiStyle 165 after SetDefaults) get two more states with
	// an owner that holds the whip (the first item whose sample shoots the type, in ContentSamples order): `sw` and `sx`,
	// a fresh Player with that item in inventory[0] (selectedItem 0), itemAnimationMax = the sample's useAnimation,
	// itemAnimation half of it, whipRangeMultiplier 1, miscCounter 123; the projectile at velocity (4, -1), rotation
	// velocity.ToRotation() + pi/2, ai[] = 20, 0.8, 0 (`sw`, spriteDirection 1) or 45, -0.6, 0 (`sx`, spriteDirection -1),
	// localAI[1] 2, white light. Every state's line prints the owner's held type, its sample's useAnimation, itemAnimation,
	// itemAnimationMax, whipRangeMultiplier and miscCounter.
	// Plan 69 L3 part B (2026-12-11): PROJ_PORTAL_NETMODE=1|2 draws the portal types 600-602 with Main.netMode set to that value,
	// the multiplayer branch of PortalHelper.GetPortalColor (Main.cs netMode != 0). Unset (the default), netMode stays 0 as before.
	// Only these three draws see the value; netMode is restored after each draw.
	// Plan 70 (8c1 part 4, layer 20; UI_STATE=mpnames, env UI_MP_NETMODE): the overlay that DrawInterface_20 calls, with
	// Main.netMode set to the env value only while it draws (its netMode 0 return is the single player). Restored after.
	private sealed class ProbeNetModeOverlay : Terraria.GameContent.UI.IMultiplayerClosePlayersOverlay
	{
		private readonly Terraria.GameContent.UI.IMultiplayerClosePlayersOverlay _inner = new Terraria.GameContent.UI.NewMultiplayerClosePlayersOverlay();
		private readonly int _netMode;
		public ProbeNetModeOverlay(int netMode) { _netMode = netMode; }
		public void Draw()
		{
			int saved = Main.netMode;
			Main.netMode = _netMode;
			try { _inner.Draw(); }
			finally { Main.netMode = saved; }
		}
	}

	private void ProbeDrawProjAt(Projectile s, int type)
	{
		int saved = netMode;
		string pnm = Environment.GetEnvironmentVariable("PROJ_PORTAL_NETMODE");
		if (pnm != null && (type == 600 || type == 601 || type == 602)) netMode = int.Parse(pnm);
		try { DrawProjDirect(s); }
		finally { netMode = saved; }
	}

	private void ProbeProjSweepAll()
	{
		// Plan 69, 7g3 g item 3: Main.Initialize's loop (Main.cs 6762-6768) sets projHook for aiStyle 7 (the cGrapple rule of
		// GetProjectileDesiredShader); the probe does not run Initialize, so the same loop runs here.
		for (int hi = 1; hi < ProjectileID.Count; hi++)
		{
			var hp = new Projectile();
			hp.SetDefaults(hi);
			if (hp.aiStyle == 7) Main.projHook[hi] = true;
		}
		int count = ProjectileID.Count;
		var ic = System.Globalization.CultureInfo.InvariantCulture;
		gameMenu = false;
		screenWidth = 800;
		screenHeight = 600;
		screenPosition = new Vector2(6000f, 4500f);
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		for (int x = 380; x < 640; x++)
			for (int y = 280; y < 400; y++)
				if (tile[x, y] == null) tile[x, y] = new Tile();
		Lighting.Initialize();
		for (int i = 0; i < npc.Length; i++) if (npc[i] == null) npc[i] = new NPC();
		for (int i = 0; i < projectile.Length; i++) if (projectile[i] == null) projectile[i] = new Projectile();
		for (int gi = 0; gi < gore.Length; gi++) if (gore[gi] == null) gore[gi] = new Gore();
		for (int di = 0; di < dust.Length; di++) if (dust[di] == null) dust[di] = new Dust();
		// The texture table, as the NPC sweep loads it (AssetInitializer.LoadTextures, mode 1; it stops at its minimap step, after
		// every texture assignment), and the dye and misc shaders.
		if (waterfallManager == null) waterfallManager = new WaterfallManager();
		try
		{
			typeof(AssetInitializer).GetMethod("LoadTextures", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 });
			Console.WriteLine("[sweep] LoadTextures done");
		}
		catch (Exception e)
		{
			Exception inner = e.InnerException ?? e;
			Console.WriteLine("[sweep] LoadTextures stopped: " + inner.GetType().Name + " at " + inner.StackTrace.Split('\n')[0].Trim());
		}
		try
		{
			DyeInitializer.Load();
			Console.WriteLine("[sweep] DyeInitializer done");
		}
		catch (Exception e)
		{
			Console.WriteLine("[sweep] DyeInitializer stopped: " + e.GetType().Name + " at " + e.StackTrace.Split('\n')[0].Trim());
		}
		// Plan 69, L4 (995): `_stardewAnimation` is created in PostContentLoadInitialize (Main.cs 11035), which the probe never
		// runs; projectile 995's draw (Main.cs 28693) reads it. Created here by reflection, as vanilla's constructor does.
		try
		{
			typeof(Main).GetField("_stardewAnimation", BindingFlags.NonPublic | BindingFlags.Static).SetValue(null, new Terraria.GameContent.Animations.StardewValleyAnimation());
			Console.WriteLine("[sweep] StardewValleyAnimation created");
		}
		catch (Exception e)
		{
			Console.WriteLine("[sweep] StardewValleyAnimation stopped: " + e.GetType().Name + " at " + e.StackTrace.Split('\n')[0].Trim());
		}
		// Plan 69 (7d5a): the content samples, as `Main.Initialize` builds them (Main.cs 6620) before any draw. The whips'
		// `Projectile.FillWhipControlPoints` reads `ContentSamples.ItemsByType[owner.HeldItem.type]`; without the samples the
		// 18 whips threw `KeyNotFoundException` in 7d1-7d4.
		try
		{
			ContentSamples.Initialize();
			Console.WriteLine("[sweep] ContentSamples done items=" + ContentSamples.ItemsByType.Count);
		}
		catch (Exception e)
		{
			Exception inner = e.InnerException ?? e;
			Console.WriteLine("[sweep] ContentSamples stopped: " + inner.GetType().Name + " at " + inner.StackTrace.Split('\n')[0].Trim());
		}
		for (int q = 0; q < TextureAssets.Extra.Length; q++)
		{
			try { if (TextureAssets.Extra[q] != null && TextureAssets.Extra[q].Value != null) Console.WriteLine("[tex-size] Images/Extra_" + q + " " + TextureAssets.Extra[q].Width() + "x" + TextureAssets.Extra[q].Height()); } catch (Exception) { }
		}
		for (int q = 0; q < TextureAssets.GlowMask.Length; q++)
		{
			try { if (TextureAssets.GlowMask[q] != null && TextureAssets.GlowMask[q].Value != null) Console.WriteLine("[tex-size] Images/Glow_" + q + " " + TextureAssets.GlowMask[q].Width() + "x" + TextureAssets.GlowMask[q].Height()); } catch (Exception) { }
		}
		Main.timeForVisualEffects = 1234.0;
		Main.GlobalTimeWrappedHourly = 45.5f;
		Main.mouseTextColor = 222;
		int setupThrows = 0, drawThrows = 0;
		var whipItem = new Dictionary<int, int>();
		foreach (var kv in ContentSamples.ItemsByType.OrderBy(kv => kv.Key))
			if (kv.Value.shoot > 0 && !whipItem.ContainsKey(kv.Value.shoot)) whipItem[kv.Value.shoot] = kv.Key;
		for (int t = 0; t < count; t++)
		{
			Vector2 pos = new Vector2(6400f + 96f * (t % 40), 4800f + 96f * (t / 40 % 2));
			int frames = 1;
			int nStates = 4;
			try
			{
				LoadProjectile(t);
				DrawRecorder.Name(TextureAssets.Projectile[t].Value, "Images/Projectile_" + t);
				var d = new Projectile();
				d.SetDefaults(t);
				frames = Math.Max(1, projFrames[t]);
				Console.WriteLine("[proj-type] " + t + " projFrames=" + projFrames[t] + " aiStyle=" + d.aiStyle + " glowMask=" + d.glowMask
					+ " bobber=" + (d.bobber ? 1 : 0) + " ownerHitCheck=" + (d.ownerHitCheck ? 1 : 0) + " usesOwnerLight=" + (d.usesOwnerLight ? 1 : 0)
					+ " alpha=" + d.alpha + " scale=" + d.scale.ToString("R", ic) + " size=" + d.width + "," + d.height + " hide=" + (d.hide ? 1 : 0)
					+ " trail=" + d.oldPos.Length + " golf=" + (ProjectileID.Sets.IsAGolfBall[t] ? 1 : 0) + " phaseblade=" + (ProjectileID.Sets.IsAPhaseblade[t] ? 1 : 0)
					+ " despawnIcon=" + ProjectileID.Sets.DespawnItemIcon[t]
					// Plan 69, 7g3 g item 3: the flags of GetProjectileDesiredShader (minion, damage, projHook, projPet, LightPet).
					+ " minion=" + (d.minion ? 1 : 0) + " damage=" + d.damage + " projHook=" + (Main.projHook[t] ? 1 : 0)
					+ " projPet=" + (Main.projPet[t] ? 1 : 0) + " lightPet=" + (ProjectileID.Sets.LightPet[t] ? 1 : 0)
					+ " tex=" + TextureAssets.Projectile[t].Width() + "x" + TextureAssets.Projectile[t].Height());
				if (d.aiStyle == 165 && whipItem.ContainsKey(t)) nStates = 6;
			}
			catch (Exception e)
			{
				setupThrows++;
				Console.WriteLine("[sweep-throw] type " + t + " setup " + e.GetType().Name + " at " + FirstFrames(e));
				continue;
			}
			for (int v = 0; v < nStates; v++)
			{
				string label = t + "s" + "0mlawx"[v];
				Projectile s = new Projectile();
				bool white = v != 0;
				Player savedOwner = player[0];
				// 2026-12-11 (plan 69 L3 part D): the laser drill's owner holds the Laser Drill (ItemID 2798, `shoot` 445), so the
				// held item draw (Main.cs 34817) has its item sheet and `held_item_scale`; restored with `savedOwner` below.
				if (t == 445)
				{
					Player drillOwner = new Player();
					drillOwner.inventory[0] = new Item();
					drillOwner.inventory[0].SetDefaults(2798);
					player[0] = drillOwner;
				}
				try
				{
					s.SetDefaults(t);
					s.whoAmI = 0;
					s.owner = 0;
					s.active = true;
					s.position = pos;
					int k = v == 0 ? 0 : (v == 2 ? frames - 1 : frames / 2);
					s.frame = k;
					s.spriteDirection = v == 0 || v == 2 ? 1 : -1;
					s.direction = s.spriteDirection;
					s.rotation = v == 0 ? 0f : (v == 2 ? -0.5f : 0.75f);
					s.velocity = v == 0 ? new Vector2(3f, -1.5f) : (v == 2 ? new Vector2(0f, 4f) : new Vector2(-2f, 1f));
					if (v == 2) s.alpha = 100;
					if (v == 3) { s.ai[0] = 1f; s.ai[1] = 12f; s.ai[2] = 0f; s.localAI[0] = 20f; s.localAI[1] = 40f; s.localAI[2] = 3f; }
					// Plan 69, L4 (995): its animation time is ai[0]; the states sit inside the animation's window (128-548: the
					// first segment starts at 128, both end at 548), so the draws are not empty. Other types keep their states.
					if (t == 995) s.ai[0] = new[] { 128f, 200f, 400f, 540f }[v];
					if (v >= 4)
					{
						Player holder = new Player();
						holder.inventory[0] = new Item();
						holder.inventory[0].SetDefaults(whipItem[t]);
						// selectedItem is 0 on a fresh Player (selectedItemState).
						holder.itemAnimationMax = ContentSamples.ItemsByType[whipItem[t]].useAnimation;
						holder.itemAnimation = holder.itemAnimationMax / 2;
						holder.whipRangeMultiplier = 1f;
						holder.miscCounter = 123;
						player[0] = holder;
						s.spriteDirection = v == 4 ? 1 : -1;
						s.direction = s.spriteDirection;
						s.velocity = new Vector2(4f, -1f);
						s.rotation = s.velocity.ToRotation() + MathF.PI / 2f;
						s.ai[0] = v == 4 ? 20f : 45f;
						s.ai[1] = v == 4 ? 0.8f : -0.6f;
						s.ai[2] = 0f;
						s.localAI[1] = 2f;
					}
					for (int q = 0; q < s.oldPos.Length; q++) s.oldPos[q] = pos - new Vector2(3f * q, 0f);
					for (int q = 0; q < s.oldRot.Length; q++) s.oldRot[q] = s.rotation - 0.1f * q;
					for (int q = 0; q < s.oldSpriteDirection.Length; q++) s.oldSpriteDirection[q] = s.spriteDirection;
					projectile[0] = s;
				}
				catch (Exception e)
				{
					setupThrows++;
					Console.WriteLine("[sweep-throw] type " + t + " state " + label + " setup " + e.GetType().Name + " at " + FirstFrames(e));
					player[0] = savedOwner;
					continue;
				}
				DrawRecorder.Mark("proj " + label);
				// plan 69, 7g1 a1: the sweep batch is tagged for the recorder (this file is not rewritten)
				DrawRecorder.SetBlend(BlendState.AlphaBlend);
				spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
				try
				{
					int seed = 20261208 + t * 8 + v;
					Main.TileFrameSeed = (ulong)seed;
					gameMenu = white;
					Player o = player[s.owner];
					// Plan 69, 7g3 g item 3: the owner's dye ids, one per GetProjectileDesiredShader source (cMinion 1, cGrapple 2,
					// cPet 3, cLight 4), so each rule's rows carry its own id in the record's "shader".
					o.cMinion = 1; o.cGrapple = 2; o.cPet = 3; o.cLight = 4;
					Microsoft.Xna.Framework.Color lc = Lighting.GetColor((int)((double)s.position.X + (double)s.width * 0.5) / 16, (int)(((double)s.position.Y + (double)s.height * 0.5) / 16.0));
					Vector2 mc = o.MountedCenter;
					Microsoft.Xna.Framework.Color lo = Lighting.GetColor((int)mc.X / 16, (int)(mc.Y / 16f));
					Console.WriteLine("[draw-state] proj " + label
						+ " type=" + s.type + " aiStyle=" + s.aiStyle
						+ " pos=" + s.position.X.ToString("R", ic) + "," + s.position.Y.ToString("R", ic)
						+ " size=" + s.width + "," + s.height
						+ " vel=" + s.velocity.X.ToString("R", ic) + "," + s.velocity.Y.ToString("R", ic)
						+ " scale=" + s.scale.ToString("R", ic) + " rot=" + s.rotation.ToString("R", ic)
						+ " dir=" + s.spriteDirection + " direction=" + s.direction + " gfxOffY=" + s.gfxOffY.ToString("R", ic)
						+ " alpha=" + s.alpha + " frame=" + s.frame + " frameCounter=" + s.frameCounter + " projFrames=" + projFrames[t]
						+ " light=" + lc.R + "," + lc.G + "," + lc.B + "," + lc.A
						+ " ownerLight=" + lo.R + "," + lo.G + "," + lo.B + "," + lo.A
						+ " tex=" + TextureAssets.Projectile[t].Width() + "x" + TextureAssets.Projectile[t].Height()
						+ " screen=" + screenPosition.X.ToString("R", ic) + "," + screenPosition.Y.ToString("R", ic)
						+ " ai0=" + s.ai[0].ToString("R", ic) + " ai1=" + s.ai[1].ToString("R", ic) + " ai2=" + s.ai[2].ToString("R", ic)
						+ " localAI0=" + s.localAI[0].ToString("R", ic) + " localAI1=" + s.localAI[1].ToString("R", ic) + " localAI2=" + s.localAI[2].ToString("R", ic)
						+ " cMinion=" + o.cMinion + " cGrapple=" + o.cGrapple + " cPet=" + o.cPet + " cLight=" + o.cLight
						+ " owner=" + s.owner + " whoAmI=" + s.whoAmI + " timeLeft=" + s.timeLeft + " glowMask=" + s.glowMask
						+ " bobber=" + (s.bobber ? 1 : 0) + " ownerHitCheck=" + (s.ownerHitCheck ? 1 : 0) + " usesOwnerLight=" + (s.usesOwnerLight ? 1 : 0)
						+ " hide=" + (s.hide ? 1 : 0) + " wet=" + (s.wet ? 1 : 0) + " numUpdates=" + s.numUpdates + " extraUpdates=" + s.extraUpdates
						+ " ownerDir=" + o.direction + " ownerGrav=" + o.gravDir.ToString("R", ic) + " ownerMounted=" + mc.X.ToString("R", ic) + "," + mc.Y.ToString("R", ic)
						// Plan 69 (7d5a): the owner's GetArmPosition() (the kites' anchor) and Main.WindForVisuals (the kites).
						+ " ownerArm=" + o.GetArmPosition().X.ToString("R", ic) + "," + o.GetArmPosition().Y.ToString("R", ic)
						// Plan 69 (7d5a follow-up): the owner state of the whips' FillWhipControlPoints and DrawWhip_RainbowWhip.
						+ " ownerHeld=" + o.HeldItem.type
						+ " ownerHeldUseAnim=" + (ContentSamples.ItemsByType.TryGetValue(o.HeldItem.type, out Item heldSample) ? heldSample.useAnimation : 0)
						+ " ownerAnim=" + o.itemAnimation + " ownerAnimMax=" + o.itemAnimationMax
						+ " ownerWhipRange=" + o.whipRangeMultiplier.ToString("R", ic) + " ownerMisc=" + o.miscCounter
						// 2026-12-11 (plan 69 L3 part A): the local player's miscCounter (1025, 1101/1102 read it), for the sweep's local_misc_counter.
						+ " localMisc=" + Main.LocalPlayer.miscCounter
						// 2026-12-11 (plan 69 L3 part D): the owner's held item scale (`inventory[selectedItem].scale`, 445's item draw).
						+ " ownerHeldScale=" + o.HeldItem.scale.ToString("R", ic)
						+ " wind=" + Main.WindForVisuals.ToString("R", ic)
						+ " gameMenu=" + (gameMenu ? 1 : 0) + " rand=" + seed + " tileFrameSeed=" + Main.TileFrameSeed
						+ " tfve=" + Main.timeForVisualEffects.ToString("R", ic) + " gt=" + Main.GlobalTimeWrappedHourly.ToString("R", ic) + " mtc=" + Main.mouseTextColor
						+ " oldpos=" + string.Join(";", Array.ConvertAll(s.oldPos, vv => vv.X.ToString("R", ic) + ":" + vv.Y.ToString("R", ic)))
						+ " oldrot=" + string.Join(";", Array.ConvertAll(s.oldRot, vv => vv.ToString("R", ic))));
					rand = new UnifiedRandom(seed);
					ProbeDrawProjAt(s, t);
				}
				catch (Exception e)
				{
					drawThrows++;
					Console.WriteLine("[sweep-throw] type " + t + " draw " + label + " " + e.GetType().Name + " at " + e.StackTrace.Split('\n')[0].Trim());
				}
				gameMenu = false;
				// plan 69, 7g1 a1: the sweep batch is tagged for the recorder (this file is not rewritten)
				DrawRecorder.SetBlend(null);
				spriteBatch.End();
				projectile[0] = new Projectile();
				player[0] = savedOwner;
			}
		}
		Console.WriteLine("[sweep] world mouseTextColor=" + Main.mouseTextColor + " getGoodWorld=" + (Main.getGoodWorld ? 1 : 0));
		Console.WriteLine("[sweep] proj types " + count + " setup-throws " + setupThrows + " draw-throws " + drawThrows);
	}

	// Plan 69 (7e1, diagnostic, PLAYER_SWEEP_TRACE=1): the same calls as LegacyPlayerRenderer.DrawPlayer (its layer list in
	// order, conditions left out), each preceded by a `[trace]` line, so a layer that faults natively shows as the last line.
	// Plan 69 (7e8-s3): the id of the first item whose headSlot is `slot` (the hat and full-hair shampoo states), -1 when none.
	private static Dictionary<int, int> _headIds;
	private static int ShampooHeadId(int slot)
	{
		if (_headIds == null)
		{
			_headIds = new Dictionary<int, int>();
			for (int id = 1; id < ItemID.Count; id++)
			{
				Item it = new Item();
				it.SetDefaults(id);
				if (it.headSlot >= 0 && !_headIds.ContainsKey(it.headSlot)) _headIds[it.headSlot] = id;
			}
		}
		int found;
		return _headIds.TryGetValue(slot, out found) ? found : -1;
	}

	// Plan 69 (7e8-s3): runs DrawPlayer_07_LeinforsHairShampoo on a fresh PlayerDrawSet and the state's stream, then prints the
	// dust slots of its DustCache: `[draw-dust-n] player <label> n=<count>` (the layer ran), then one `[draw-dust]` line per slot.
	private void ProbeShampooDust(Player p, Vector2 pos, Vector2 origin, int seed, string label)
	{
		var keep = rand;
		var savedSuspend = DrawRecorder.Suspend;
		DrawRecorder.Suspend = true;
		rand = new UnifiedRandom(seed);
		for (int di = 0; di <= 6000; di++) Terraria.Main.dust[di] = new Dust();
		PlayerDrawSet ds = default;
		ds.BoringSetup(p, new List<DrawData>(), new List<int>(), new List<int>(), pos, 0f, 0f, origin, null);
		// BoringSetup adds its own dust (the debuff dust, PlayerDrawSet.cs 993-1117) to the cache: only the entries the layer adds count.
		// The draw passes `pos` (the probe's screen-relative draw position) as Position, which puts the dust off the screen, so
		// NewDust returns the dummy and draws nothing. Vanilla's Position is the world position (LegacyPlayerRenderer 299-305:
		// drawPlayer.position + netOffset), so after BoringSetup (whose debuff dust then stays as in the draw) Position is set to
		// the world position, and the torso bracket that precedes layer 07 runs first (DrawPlayer_extra_TorsoPlus).
		int before = ds.DustCache.Count;
		ds.Position = new Vector2(p.position.X + p.netOffset.X, p.position.Y + p.netOffset.Y);
		Vector2 basePos = ds.Position;
		var args = new object[] { ds };
		typeof(PlayerDrawLayers).GetMethod("DrawPlayer_extra_TorsoPlus", BindingFlags.Public | BindingFlags.Static).Invoke(null, args);
		typeof(PlayerDrawLayers).GetMethod("DrawPlayer_07_LeinforsHairShampoo", BindingFlags.Public | BindingFlags.Static).Invoke(null, args);
		List<int> cache = ((PlayerDrawSet)args[0]).DustCache.GetRange(before, ((PlayerDrawSet)args[0]).DustCache.Count - before);
		DrawRecorder.Suspend = savedSuspend;
		rand = keep;
		Console.WriteLine("[draw-dust-n] player " + label + " n=" + cache.Count + " base=" + FloatBitsPair(basePos.X, basePos.Y));
		var ic2 = System.Globalization.CultureInfo.InvariantCulture;
		foreach (int idx in cache)
		{
			Dust d = Terraria.Main.dust[idx];
			string shaderId = d.shader == null ? "-1" : (ReferenceEquals(d.shader, GameShaders.Armor.GetSecondaryShader(p.cLeinShampoo, p)) ? p.cLeinShampoo.ToString() : "-2");
			Console.WriteLine("[draw-dust] player " + label + " idx=" + idx + " type=" + d.type
				+ " pos=" + FloatBitsPair(d.position.X, d.position.Y)
				+ " vel=" + FloatBitsPair(d.velocity.X, d.velocity.Y)
				+ " scale=" + BitConverter.SingleToInt32Bits(d.scale).ToString("x8", ic2)
				+ " alpha=" + d.alpha + " color=" + d.color.PackedValue
				+ " fadeIn=" + BitConverter.SingleToInt32Bits(d.fadeIn).ToString("x8", ic2)
				+ " noLight=" + (d.noLight ? 1 : 0) + " shader=" + shaderId);
		}
	}

	private void TracePlayerDraw(Player p, Vector2 pos, Vector2 origin)
	{
		PlayerDrawSet ds = default;
		ds.BoringSetup(p, new List<DrawData>(), new List<int>(), new List<int>(), pos, 0f, 0f, origin, null);
		object box = ds;
		string[] names = { "DrawPlayer_extra_TorsoPlus", "DrawPlayer_01_2_JimsCloak", "DrawPlayer_extra_TorsoMinus", "DrawPlayer_02_MountBehindPlayer", "DrawPlayer_03_Carpet", "DrawPlayer_03_PortableStool", "DrawPlayer_extra_TorsoPlus", "DrawPlayer_04_ElectrifiedDebuffBack", "DrawPlayer_05_ForbiddenSetRing", "DrawPlayer_05_2_SafemanSun", "DrawPlayer_06_WebbedDebuffBack", "DrawPlayer_07_LeinforsHairShampoo", "DrawPlayer_extra_TorsoMinus", "DrawPlayer_08_Backpacks", "DrawPlayer_extra_TorsoPlus", "DrawPlayer_08_1_Tails", "DrawPlayer_extra_TorsoMinus", "DrawPlayer_09_Wings", "DrawPlayer_extra_TorsoPlus", "DrawPlayer_01_BackHair", "DrawPlayer_10_BackAcc", "DrawPlayer_01_3_BackHead", "DrawPlayer_extra_TorsoMinus", "DrawPlayer_11_Balloons", "DrawPlayer_27_HeldItem", "DrawPlayer_13_ArmorBackCoat", "DrawPlayer_12_Skin", "DrawPlayer_14_Shoes", "DrawPlayer_13_Leggings", "DrawPlayer_13_Leggings", "DrawPlayer_14_Shoes", "DrawPlayer_extra_TorsoPlus", "DrawPlayer_15_SkinLongCoat", "DrawPlayer_16_ArmorLongCoat", "DrawPlayer_17_Torso", "DrawPlayer_18_OffhandAcc", "DrawPlayer_19_WaistAcc", "DrawPlayer_20_NeckAcc", "DrawPlayer_21_Head", "DrawPlayer_21_1_Magiluminescence", "DrawPlayer_22_FaceAcc", "DrawPlayer_extra_TorsoMinus", "DrawPlayer_32_FrontAcc_FrontPart", "DrawPlayer_extra_TorsoPlus", "DrawPlayer_23_MountFront", "DrawPlayer_24_Pulley", "DrawPlayer_JimsDroneRadio", "DrawPlayer_32_FrontAcc_BackPart", "DrawPlayer_25_Shield", "DrawPlayer_extra_MountPlus", "DrawPlayer_26_SolarShield", "DrawPlayer_extra_MountMinus", "DrawPlayer_27_HeldItem", "DrawPlayer_28_ArmOverItem", "DrawPlayer_29_OnhandAcc", "DrawPlayer_30_BladedGlove", "DrawPlayer_32_FrontAcc_FrontPart", "DrawPlayer_extra_TorsoMinus", "DrawPlayer_27_HeldItem", "DrawPlayer_31_ProjectileOverArm", "DrawPlayer_33_FrozenOrWebbedDebuff", "DrawPlayer_34_ElectrifiedDebuffFront", "DrawPlayer_35_IceBarrier", "DrawPlayer_36_CTG", "DrawPlayer_37_BeetleBuff", "DrawPlayer_38_EyebrellaCloud", "DrawPlayer_MakeIntoFirstFractalAfterImage" };
		foreach (string n in names)
		{
			Console.WriteLine("[trace] " + n);
			Console.Out.Flush();
			var args = new object[] { box };
			typeof(PlayerDrawLayers).GetMethod(n, BindingFlags.Public | BindingFlags.Static).Invoke(null, args);
			box = args[0];
		}
		Console.WriteLine("[trace] TransformDrawData");
		Console.Out.Flush();
		var at = new object[] { box };
		typeof(PlayerDrawLayers).GetMethod("DrawPlayer_TransformDrawData").Invoke(null, at);
		box = at[0];
		Console.WriteLine("[trace] state spriteBuffer=" + (spriteBuffer == null ? "null" : "set") + " pixelShaderRef=" + (PixelShaderRef == null ? "null" : (PixelShaderRef.IsLoaded ? "loaded" : "notloaded")) + " count=" + ((List<DrawData>)box.GetType().GetField("DrawDataCache").GetValue(box)).Count);
		Console.Out.Flush();
		var ef = pixelShader;
		Console.WriteLine("[trace] pixelShader=" + (ef == null ? "null" : "set"));
		Console.Out.Flush();
		Console.WriteLine("[trace] RenderAllLayers");
		Console.Out.Flush();
		var a2 = new object[] { box };
		typeof(PlayerDrawLayers).GetMethod("DrawPlayer_RenderAllLayers", BindingFlags.Public | BindingFlags.Static).Invoke(null, a2);
		Console.WriteLine("[trace] done");
	}

	// Plan 69 (7e1, probe only): vanilla PlayerDataInitializer.Load (the same variant table) with the pieces requested in
	// ImmediateLoad mode (1). Vanilla requests them with mode 2, which leaves them in the Loading state for good (the probe
	// found this: the draw faulted on the null Value). The table and the copies are vanilla's, the mode is the only change.
	// Plan 69 (7e3): the armour, accessory and glow sheets of the body layers, requested in immediate mode before LoadTextures
	// (PLAYER_SWEEP_ALL only). LoadTextures requests them in DoNotLoad mode, where they stay in the Loading state (as the player
	// pieces did), so their draws would be skipped and the record would hold none of the armour quads.
	private void ProbeLoadBodyTextures()
	{
		void Req(string path) { try { Main.Assets.Request<Texture2D>(path, (AssetRequestMode)1); } catch (Exception) { } }
		for (int i = 0; i < TextureAssets.ArmorBody.Length; i++) Req("Images/Armor_Body_" + i);
		for (int i = 0; i < TextureAssets.ArmorBodyComposite.Length; i++) Req("Images/Armor/Armor_" + i);
		for (int i = 0; i < TextureAssets.ArmorArm.Length; i++) Req("Images/Armor_Arm_" + i);
		for (int i = 0; i < TextureAssets.ArmorLeg.Length; i++) Req("Images/Armor_Legs_" + i);
		for (int i = 0; i < TextureAssets.AccHandsOnComposite.Length; i++) Req("Images/Accessories/Acc_HandsOn_" + i);
		for (int i = 0; i < TextureAssets.AccHandsOffComposite.Length; i++) Req("Images/Accessories/Acc_HandsOff_" + i);
		for (int i = 0; i < TextureAssets.AccShoes.Length; i++) Req("Images/Acc_Shoes_" + i);
		for (int i = 0; i < GlowMaskID.Count; i++) Req("Images\\Glow_" + i);
		for (int i = 0; i < ExtrasID.Count; i++) Req("Images\\Extra_" + i);
		for (int i = 0; i < TextureAssets.FemaleBody.Length; i++) Req("Images/Female_Body_" + i);
	}

	private void ProbeLoadPlayerTextures()
	{
		TextureAssets.Players = new Asset<Texture2D>[PlayerVariantID.Count, PlayerTextureID.Count];
		PT_LoadStarterMale();
		PT_LoadStarterFemale();
		PT_LoadStickerMale();
		PT_LoadStickerFemale();
		PT_LoadGangsterMale();
		PT_LoadGangsterFemale();
		PT_LoadCoatMale();
		PT_LoadDressFemale();
		PT_LoadDressMale();
		PT_LoadCoatFemale();
		PT_LoadDisplayDollMale();
		PT_LoadDisplayDollFemale();
	}

	private static void PT_LoadVariant(int ID, int[] pieceIDs)
	{
		for (int i = 0; i < pieceIDs.Length; i++)
		{
			TextureAssets.Players[ID, pieceIDs[i]] = Main.Assets.Request<Texture2D>("Images\\Player_" + ID + "_" + pieceIDs[i], (AssetRequestMode)1);
		}
	}

	private static void PT_CopyVariant(int to, int from)
	{
		for (int i = 0; i < PlayerTextureID.Count; i++)
		{
			TextureAssets.Players[to, i] = TextureAssets.Players[from, i];
		}
	}

	private static void PT_LoadStarterMale()
	{
		PT_LoadVariant(0, new int[15]
		{
			0, 1, 2, 3, 4, 5, 6, 7, 8, 9,
			10, 11, 12, 13, 15
		});
		TextureAssets.Players[0, 14] = Asset<Texture2D>.Empty;
	}

	private static void PT_LoadStickerMale()
	{
		PT_CopyVariant(1, 0);
		PT_LoadVariant(1, new int[6] { 4, 6, 8, 11, 12, 13 });
	}

	private static void PT_LoadGangsterMale()
	{
		PT_CopyVariant(2, 0);
		PT_LoadVariant(2, new int[6] { 4, 6, 8, 11, 12, 13 });
	}

	private static void PT_LoadCoatMale()
	{
		PT_CopyVariant(3, 0);
		PT_LoadVariant(3, new int[7] { 4, 6, 8, 11, 12, 13, 14 });
	}

	private static void PT_LoadDressMale()
	{
		PT_CopyVariant(8, 0);
		PT_LoadVariant(8, new int[7] { 4, 6, 8, 11, 12, 13, 14 });
	}

	private static void PT_LoadStarterFemale()
	{
		PT_CopyVariant(4, 0);
		PT_LoadVariant(4, new int[11]
		{
			3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
			13
		});
	}

	private static void PT_LoadStickerFemale()
	{
		PT_CopyVariant(5, 4);
		PT_LoadVariant(5, new int[6] { 4, 6, 8, 11, 12, 13 });
	}

	private static void PT_LoadGangsterFemale()
	{
		PT_CopyVariant(6, 4);
		PT_LoadVariant(6, new int[6] { 4, 6, 8, 11, 12, 13 });
	}

	private static void PT_LoadCoatFemale()
	{
		PT_CopyVariant(7, 4);
		PT_LoadVariant(7, new int[7] { 4, 6, 8, 11, 12, 13, 14 });
	}

	private static void PT_LoadDressFemale()
	{
		PT_CopyVariant(9, 4);
		PT_LoadVariant(9, new int[6] { 4, 6, 8, 11, 12, 13 });
	}

	private static void PT_LoadDisplayDollMale()
	{
		PT_CopyVariant(10, 0);
		PT_LoadVariant(10, new int[7] { 0, 2, 3, 5, 7, 9, 10 });
		Asset<Texture2D> val = TextureAssets.Players[10, 2];
		TextureAssets.Players[10, 2] = val;
		TextureAssets.Players[10, 1] = val;
		TextureAssets.Players[10, 4] = val;
		TextureAssets.Players[10, 6] = val;
		TextureAssets.Players[10, 11] = val;
		TextureAssets.Players[10, 12] = val;
		TextureAssets.Players[10, 13] = val;
		TextureAssets.Players[10, 8] = val;
		TextureAssets.Players[10, 15] = val;
	}

	private static void PT_LoadDisplayDollFemale()
	{
		PT_CopyVariant(11, 10);
		PT_LoadVariant(11, new int[5] { 3, 5, 7, 9, 10 });
		Asset<Texture2D> val = TextureAssets.Players[10, 2];
		TextureAssets.Players[11, 2] = val;
		TextureAssets.Players[11, 1] = val;
		TextureAssets.Players[11, 4] = val;
		TextureAssets.Players[11, 6] = val;
		TextureAssets.Players[11, 11] = val;
		TextureAssets.Players[11, 12] = val;
		TextureAssets.Players[11, 13] = val;
		TextureAssets.Players[11, 8] = val;
		TextureAssets.Players[11, 15] = val;
	}
	// Plan 69 (7e1, PLAYER_SWEEP_ALL=1; PLAYER_SWEEP_FROM / PLAYER_SWEEP_TO slice the state list): vanilla's player draw, one
	// fixed player state per draw. Each state is a fresh Player at a fixed position (whoAmI 0, Main.player[0]), given its
	// look, then vanilla's own equip update (`UpdateEquips(0)`, `UpdateDyes()`), then drawn by vanilla's
	// `Main.PlayerRenderer.DrawPlayer` (LegacyPlayerRenderer) in its own Begin/End with a DRAW_RECORD mark "player <label>".
	// `x:y:w:h` for a Rectangle in the [draw-comp] line (plan 69, 7e1 part 2).
	static string RectText(Microsoft.Xna.Framework.Rectangle r)
	{
		return r.X + ":" + r.Y + ":" + r.Width + ":" + r.Height;
	}

	// Per state, two lines: `[draw-set]` (the PlayerDrawSet that BoringSetup builds for the state: the fields the layers read)
	// and `[draw-state]` (the player fields the state sets). The states (labels, in this order):
	//   skin<v>    bare body, skinVariant v (0 .. PlayerVariantID.Count - 1), hair 0;
	//   hair<h>    bare body, skinVariant 0, hair h, every hair style h with a texture (TextureAssets.PlayerHair);
	//   armor<k>   armour set k (head, body, legs items: copper, iron, shadow, hallowed, solar flare);
	//   vanity<k>  the vanity head in armor[10] (vanity slot) over the bare body, plus vanity sets 1 and 2;
	//   acc<k>     accessory k in armor[3] (Cloud in a Bottle, Hermes Boots, Angel Wings, Shark Tooth, Obsidian Shield, balloon);
	//   held<k>    held item k in inventory[0], selected (copper shortsword, wooden bow, torch, musket, terra blade);
	//   mount<t>   mount type t, every 5th type from 1 (MountID.Count = 66).
	// A call that throws is printed as [sweep-throw] and that state is skipped. Main.TileFrameSeed is seeded per state (20261209
	// + state index) and printed, gameMenu is off.

	// Plan 69 (7e1 part 2b): the lighting the colours read. Per state the probe lights a block of tiles around the sample
	// tiles of BoringSetup's Lighting.GetColorClamped calls (the draw position's tiles: x = (int)(X + width/2) / 16, the y of
	// the eyes, the body and the legs) and around the player's own tile (GetHairColor), with vanilla's light engine (AddLight,
	// LightTiles). The light colour changes with the state index, so the colours differ between states.
	private const int ProbeLightW = 420;
	private const int ProbeLightH = 320;

	private void ProbeLightForState(int si)
	{
		Lighting.Initialize();
		for (int x = 0; x < ProbeLightW + 50; x++)
			for (int y = 0; y < ProbeLightH + 50; y++)
				if (tile[x, y] == null) tile[x, y] = new Tile();
		// The engine's lights of the previous state are dropped (ILightingEngine.Clear), so each state's light is its own.
		object engine = typeof(Lighting).GetField("_activeEngine", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
		engine.GetType().GetMethod("Clear", Type.EmptyTypes).Invoke(engine, null);
		float r = (((si * 37) % 200) + 40) / 255f;
		float g = (((si * 73) % 200) + 40) / 255f;
		float b = (((si * 151) % 200) + 40) / 255f;
		int[][] centres = { new[] { 25, 20 }, new[] { 400, 300 } };
		foreach (var c in centres)
			for (int dx = -3; dx <= 3; dx++)
				for (int dy = -3; dy <= 3; dy++)
				{
					float f = 1f - 0.08f * (Math.Abs(dx) + Math.Abs(dy));
					Lighting.AddLight(c[0] + dx, c[1] + dy, r * f, g * f, b * f);
				}
		// The engine advances one step of its four-step cycle (minimap, metrics, scan, blur) per LightTiles call; the light
		// is presented after a scan and a blur, so four calls light the area once.
		// The per-frame lights are applied only when Main.GameUpdateCount differs from the engine's swap count, which the probe
		// never advances; the counter is set for this light step alone (a private field, by reflection) and restored after it.
		var countField = typeof(Main).GetField("_gameUpdateCount", BindingFlags.NonPublic | BindingFlags.Static);
		uint savedCount = (uint)countField.GetValue(null);
		countField.SetValue(null, savedCount + 1u + (uint)si);
		for (int k = 0; k < 4; k++) Lighting.LightTiles(new Microsoft.Xna.Framework.Rectangle(0, 0, ProbeLightW, ProbeLightH));
		countField.SetValue(null, savedCount);
	}

	// The raw light vector of the engine at a tile (vanilla's ILightingEngine.GetColor, the value GetColorClamped reads).
	private static Vector3 ProbeRawLight(int x, int y)
	{
		object engine = typeof(Lighting).GetField("_activeEngine", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
		return (Vector3)engine.GetType().GetMethod("GetColor", new[] { typeof(int), typeof(int) }).Invoke(engine, new object[] { x, y });
	}

	// The IEEE bit patterns of two floats, `x:y` (signed 32-bit integers), for the [draw-loc] line.
	private static string FloatBitsPair(float x, float y)
	{
		return BitConverter.ToInt32(BitConverter.GetBytes(x), 0) + ":" + BitConverter.ToInt32(BitConverter.GetBytes(y), 0);
	}

	private static string ProbeVec(Vector3 v)
	{
		var ic = System.Globalization.CultureInfo.InvariantCulture;
		return v.X.ToString("R", ic) + ":" + v.Y.ToString("R", ic) + ":" + v.Z.ToString("R", ic);
	}

	private void ProbePlayerSweepAll()
	{
		var ic = System.Globalization.CultureInfo.InvariantCulture;
		gameMenu = false;
		screenWidth = 800;
		screenHeight = 600;
		screenPosition = new Vector2(6000f, 4500f);
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		for (int x = 380; x < 640; x++)
			for (int y = 280; y < 400; y++)
				if (tile[x, y] == null) tile[x, y] = new Tile();
		Lighting.Initialize();
		for (int i = 0; i < npc.Length; i++) if (npc[i] == null) npc[i] = new NPC();
		for (int i = 0; i < projectile.Length; i++) if (projectile[i] == null) projectile[i] = new Projectile();
		for (int gi = 0; gi < gore.Length; gi++) if (gore[gi] == null) gore[gi] = new Gore();
		for (int di = 0; di < dust.Length; di++) if (dust[di] == null) dust[di] = new Dust();
		if (waterfallManager == null) waterfallManager = new WaterfallManager();
		// Plan 69 (7e1): the player pieces first. LoadTextures calls PlayerDataInitializer.Load, which requests them in DoNotLoad
		// mode; the asset cache returns the piece already loaded here, so they keep their value.
		try { ProbeLoadPlayerTextures(); ProbeLoadBodyTextures(); Console.WriteLine("[sweep] player textures (immediate) done variants=" + PlayerVariantID.Count + " pieces=" + PlayerTextureID.Count);
			int stillLoading = 0;
			for (int guard = 0; guard < 2500; guard++)
			{
				stillLoading = 0;
				foreach (var pa in TextureAssets.Players) if (pa != null && pa != Asset<Texture2D>.Empty && pa.State == AssetState.Loading) stillLoading++;
				if (stillLoading == 0) break;
				System.Threading.Thread.Sleep(2);
			}
			Console.WriteLine("[sweep] player textures still loading=" + stillLoading + " loaded00=" + TextureAssets.Players[0, 0].State); }
		catch (Exception e) { Console.WriteLine("[sweep] player textures stopped: " + e.GetType().Name); }
		try
		{
			typeof(AssetInitializer).GetMethod("LoadTextures", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 });
			Console.WriteLine("[sweep] LoadTextures done");
		}
		catch (Exception e)
		{
			Exception inner = e.InnerException ?? e;
			Console.WriteLine("[sweep] LoadTextures stopped: " + inner.GetType().Name + " at " + inner.StackTrace.Split('\n')[0].Trim());
		}
		try { DyeInitializer.Load(); Console.WriteLine("[sweep] DyeInitializer done"); }
		catch (Exception e) { Console.WriteLine("[sweep] DyeInitializer stopped: " + e.GetType().Name); }
		// The pixel shader (Main.cs 10967, as the game loads it): RenderAllLayers applies it (`Main.pixelShader`); unloaded it faults natively.
		PixelShaderRef = Assets.Request<Effect>("PixelShader", (AssetRequestMode)1);
		Console.WriteLine("[sweep] PixelShader requested");
		try
		{
			ContentSamples.Initialize();
			Console.WriteLine("[sweep] ContentSamples done items=" + ContentSamples.ItemsByType.Count);
		}
		catch (Exception e)
		{
			Exception inner = e.InnerException ?? e;
			Console.WriteLine("[sweep] ContentSamples stopped: " + inner.GetType().Name + " at " + inner.StackTrace.Split('\n')[0].Trim());
		}
		// The mount table (Main.cs 11040, vanilla's own Mount.Initialize): SetMount reads mounts[type]; without it every mount state threw.
		Mount.Initialize();
		Main.timeForVisualEffects = 1234.0;
		Main.GlobalTimeWrappedHourly = 45.5f;
		Main.mouseTextColor = 222;

		// The state list: (label, what to set). Built before any draw, so the list is the same in every run.
		var states = new List<KeyValuePair<string, Action<Player>>>();
		for (int v = 0; v < PlayerVariantID.Count; v++)
		{
			int vv = v;
			states.Add(new KeyValuePair<string, Action<Player>>("skin" + vv, p => { p.skinVariant = vv; p.hair = 0; }));
		}
		for (int h = 0; h < TextureAssets.PlayerHair.Length; h++)
		{
			if (TextureAssets.PlayerHair[h] == null) continue;
			int hh = h;
			states.Add(new KeyValuePair<string, Action<Player>>("hair" + hh, p => { p.skinVariant = 0; p.hair = hh; }));
		}
		short[][] armourSets = {
			new[] { ItemID.CopperHelmet, ItemID.CopperChainmail, ItemID.CopperGreaves },
			new[] { ItemID.IronHelmet, ItemID.IronChainmail, ItemID.IronGreaves },
			new[] { ItemID.ShadowHelmet, ItemID.ShadowScalemail, ItemID.ShadowGreaves },
			new[] { ItemID.HallowedHeadgear, ItemID.HallowedPlateMail, ItemID.HallowedGreaves },
			new[] { ItemID.SolarFlareHelmet, ItemID.SolarFlareBreastplate, ItemID.SolarFlareLeggings },
		};
		for (int k = 0; k < armourSets.Length; k++)
		{
			short[] set = armourSets[k];
			states.Add(new KeyValuePair<string, Action<Player>>("armor" + k, p =>
			{
				p.armor[0].SetDefaults(set[0]); p.armor[1].SetDefaults(set[1]); p.armor[2].SetDefaults(set[2]);
			}));
		}
		for (int k = 0; k < 3; k++)
		{
			short[] set = armourSets[k];
			states.Add(new KeyValuePair<string, Action<Player>>("vanity" + k, p =>
			{
				p.armor[10].SetDefaults(set[0]); p.armor[11].SetDefaults(set[1]); p.armor[12].SetDefaults(set[2]);
			}));
		}
		short[] accs = { ItemID.CloudinaBottle, ItemID.HermesBoots, ItemID.AngelWings, ItemID.SharkToothNecklace, ItemID.ObsidianShield, ItemID.BalloonHorseshoeSharkron };
		for (int k = 0; k < accs.Length; k++)
		{
			short acc = accs[k];
			states.Add(new KeyValuePair<string, Action<Player>>("acc" + k, p => { p.armor[3].SetDefaults(acc); }));
		}
		short[] held = { ItemID.CopperShortsword, ItemID.WoodenBow, ItemID.Torch, ItemID.Musket, ItemID.TerraBlade };
		for (int k = 0; k < held.Length; k++)
		{
			short hi = held[k];
			states.Add(new KeyValuePair<string, Action<Player>>("held" + k, p => { p.inventory[0].SetDefaults(hi); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); }));  // selectedItem is 0 on a fresh Player (selectedItemState)
		}
		for (int t = 1; t < MountID.Count; t += 5)
		{
			int tt = t;
			states.Add(new KeyValuePair<string, Action<Player>>("mount" + tt, p => { p.mount.SetMount(tt, p); }));
		}
		// Plan 69 (7e1 part 2b), appended after the states above (their labels and seeds are unchanged): sitting (a chair, a seat
		// with reversed gravity), sleeping (a bed), the mounts that force a sitting pose (17, 23, 45) and the mounts that the
		// adjustments of the wolf (52), the velociraptor (54) and the rat (55) read, with held items and a swing.
		states.Add(new KeyValuePair<string, Action<Player>>("sit0", p => { p.sitting.isSitting = true; p.sitting.sittingIndex = 1; p.sitting.offsetForSeat = new Vector2(2f, 4f); }));
		states.Add(new KeyValuePair<string, Action<Player>>("sit1", p => { p.gravDir = -1f; p.sitting.isSitting = true; p.sitting.sittingIndex = 0; p.sitting.offsetForSeat = new Vector2(-3f, -6f); }));
		states.Add(new KeyValuePair<string, Action<Player>>("sleep0", p => { p.sleeping.isSleeping = true; p.sleeping.sleepingIndex = 1; p.sleeping.visualOffsetOfBedBase = new Vector2(-10f, 6f); }));
		states.Add(new KeyValuePair<string, Action<Player>>("sleep1", p => { p.gravDir = -1f; p.sleeping.isSleeping = true; p.sleeping.sleepingIndex = 0; p.sleeping.visualOffsetOfBedBase = new Vector2(4f, -8f); }));
		foreach (int mt in new[] { 17, 23, 45, 52, 54, 55 })
		{
			int mm = mt;
			states.Add(new KeyValuePair<string, Action<Player>>("mount" + mm, p => { p.mount.SetMount(mm, p); }));
		}
		short[] swordAndBow = { ItemID.CopperShortsword, ItemID.WoodenBow, ItemID.Torch, ItemID.Musket };
		states.Add(new KeyValuePair<string, Action<Player>>("wolfSword", p => { p.mount.SetMount(52, p); p.inventory[0].SetDefaults(swordAndBow[0]); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); }));
		states.Add(new KeyValuePair<string, Action<Player>>("wolfSwing", p => { p.mount.SetMount(52, p); p.inventory[0].SetDefaults(swordAndBow[0]); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); p.itemAnimation = 10; p.itemAnimationMax = 20; }));
		states.Add(new KeyValuePair<string, Action<Player>>("wolfBow", p => { p.mount.SetMount(52, p); p.inventory[0].SetDefaults(swordAndBow[1]); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); }));
		states.Add(new KeyValuePair<string, Action<Player>>("velBow", p => { p.mount.SetMount(54, p); p.inventory[0].SetDefaults(swordAndBow[1]); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); }));
		states.Add(new KeyValuePair<string, Action<Player>>("velSwing", p => { p.mount.SetMount(54, p); p.inventory[0].SetDefaults(swordAndBow[0]); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); p.itemAnimation = 10; p.itemAnimationMax = 20; }));
		states.Add(new KeyValuePair<string, Action<Player>>("velTorch", p => { p.mount.SetMount(54, p); p.inventory[0].SetDefaults(swordAndBow[2]); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); }));
		states.Add(new KeyValuePair<string, Action<Player>>("velMusket", p => { p.mount.SetMount(54, p); p.inventory[0].SetDefaults(swordAndBow[3]); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); }));
		states.Add(new KeyValuePair<string, Action<Player>>("face1", p => { p.armor[0].SetDefaults(ItemID.CopperHelmet); p.face = 1; }));
		// Plan 69 (7e1 part 2b, item 4), appended after face1: body and leg frame rows other than 0 (the frame rectangles are set
		// directly, as the animation would), the composite arm at several itemAnimation values (sword, staff, bow), and a robe
		// body (bodySlot 21 is one of the hidesTopSkin bodies, found at run time). Labels are new; earlier labels are unchanged.
		int[] rowsB = { 3, 7, 12 };
		foreach (int rb in rowsB)
		{
			int rr = rb;
			states.Add(new KeyValuePair<string, Action<Player>>("bodyRow" + rr, p => { p.bodyFrame = new Microsoft.Xna.Framework.Rectangle(0, 56 * rr, 40, 56); }));
		}
		states.Add(new KeyValuePair<string, Action<Player>>("legRow5", p => { p.legFrame = new Microsoft.Xna.Framework.Rectangle(0, 56 * 5, 40, 56); }));
		foreach (int sa in new[] { 2, 5, 15, 18 })
		{
			int sw = sa;
			states.Add(new KeyValuePair<string, Action<Player>>("swing" + sw, p => { p.inventory[0].SetDefaults(ItemID.CopperShortsword); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); p.itemAnimation = sw; p.itemAnimationMax = 20; }));
		}
		states.Add(new KeyValuePair<string, Action<Player>>("staff", p => { p.inventory[0].SetDefaults(ItemID.AmethystStaff); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); p.itemAnimation = 10; p.itemAnimationMax = 20; }));
		states.Add(new KeyValuePair<string, Action<Player>>("staffIdle", p => { p.inventory[0].SetDefaults(ItemID.AmethystStaff); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); }));
		states.Add(new KeyValuePair<string, Action<Player>>("bowSwing", p => { p.inventory[0].SetDefaults(ItemID.WoodenBow); p.lastVisualizedSelectedItem = p.inventory[0].Clone(); p.itemAnimation = 10; p.itemAnimationMax = 20; }));
		states.Add(new KeyValuePair<string, Action<Player>>("robe", p =>
		{
			Item robe = ContentSamples.ItemsByType.Values.FirstOrDefault(i => i.bodySlot == 21);
			if (robe != null) { p.armor[1].SetDefaults(robe.type); }
		}));
		states.Add(new KeyValuePair<string, Action<Player>>("robeRow7", p =>
		{
			Item robe = ContentSamples.ItemsByType.Values.FirstOrDefault(i => i.bodySlot == 21);
			if (robe != null) { p.armor[1].SetDefaults(robe.type); }
			p.bodyFrame = new Microsoft.Xna.Framework.Rectangle(0, 56 * 7, 40, 56);
		}));
		states.Add(new KeyValuePair<string, Action<Player>>("robeSwing", p =>
		{
			Item robe = ContentSamples.ItemsByType.Values.FirstOrDefault(i => i.bodySlot == 21);
			if (robe != null) { p.armor[1].SetDefaults(robe.type); }
			p.inventory[0].SetDefaults(ItemID.CopperShortsword); p.itemAnimation = 10; p.itemAnimationMax = 20;
		}));
		// Plan 69 (7e3 part 3), appended after robeSwing (labels and seeds of the states above are unchanged): the shoe layer
		// (14: shoe 1-23, 22 and 23 use the flame waker colour), the long coat bodies (16 reads the body's leg sheet, 200 ->
		// 149, 73 -> 170, 52 -> 171 or 172), a back coat (13: coat 251 -> 239), and the seated shoe and long coat (the
		// DrawSittingLegs branches, copied from sit0).
		foreach (int sh in new[] { 1, 2, 3, 5, 8, 12, 17, 22, 23 })
		{
			int shh = sh;
			states.Add(new KeyValuePair<string, Action<Player>>("shoe" + shh, p => { p.shoe = (sbyte)shh; }));
		}
		foreach (int lb in new[] { 200, 73, 52 })
		{
			int lbb = lb;
			states.Add(new KeyValuePair<string, Action<Player>>("longBody" + lbb, p => { p.body = lbb; }));
		}
		states.Add(new KeyValuePair<string, Action<Player>>("backCoat", p => { p.coat = 251; }));
		states.Add(new KeyValuePair<string, Action<Player>>("shoeSit", p => { p.shoe = 3; p.sitting.isSitting = true; p.sitting.sittingIndex = 1; p.sitting.offsetForSeat = new Vector2(2f, 4f); }));
		states.Add(new KeyValuePair<string, Action<Player>>("longBodySit", p => { p.body = 200; p.sitting.isSitting = true; p.sitting.sittingIndex = 1; p.sitting.offsetForSeat = new Vector2(2f, 4f); }));
		// Plan 69 (7e4), appended after longBodySit (labels and seeds of the states above are unchanged): one state per head id
		// that an item provides (the helmet's headSlot + 1, so a head id h is the item with headSlot h - 1), for the head layer
		// (21: the special heads, the hair under hats and the full hair). The head ids the sweep lacked are added here.
		for (int hid = 1; hid < 300; hid++)
		{
			int hh = hid;
			states.Add(new KeyValuePair<string, Action<Player>>("head" + hh, p =>
			{
				Item helm = ContentSamples.ItemsByType.Values.FirstOrDefault(i => i.headSlot == hh - 1);
				if (helm != null) { p.armor[0].SetDefaults(helm.type); }
			}));
		}
		// Plan 69 (7e4-e), appended after the head states (labels and seeds of the states above are unchanged): the face
		// accessory layer 22_FaceAcc (the face, the face mask and the face flower, one state per id 1..23), and the
		// Magiluminescence layer 21_1 (neck 11 over a body armour, with and without the armour).
		for (int fa = 1; fa < 24; fa++)
		{
			int ff = fa;
			states.Add(new KeyValuePair<string, Action<Player>>("faceAcc" + ff, p => { p.face = (sbyte)ff; }));
			states.Add(new KeyValuePair<string, Action<Player>>("faceMask" + ff, p => { p.faceMask = (sbyte)ff; }));
			states.Add(new KeyValuePair<string, Action<Player>>("faceFlower" + ff, p => { p.faceFlower = (sbyte)ff; }));
		}
		states.Add(new KeyValuePair<string, Action<Player>>("magi", p => { p.neck = 11; p.armor[1].SetDefaults(ItemID.CopperChainmail); }));
		states.Add(new KeyValuePair<string, Action<Player>>("magiNoBody", p => { p.neck = 11; }));
		// Plan 69 (7e4-e2), appended after the magi states (earlier labels and seeds unchanged):
		// (a) Chippy's headband (face 23, drawn from 01_3) with a shadow history: the count of advanced shadows, the miscCounter,
		// the direction and the gravity direction, and Main.windSpeedCurrent (set per state; only these states read it).
		int[] bandCounts = { 0, 1, 2, 5, 12, 31 };
		float[] bandWinds = { -0.7f, 0f, 0.4f };
		int[] bandMisc = { 3, 40 };
		for (int bc = 0; bc < bandCounts.Length; bc++)
		for (int bw = 0; bw < bandWinds.Length; bw++)
		for (int bm = 0; bm < bandMisc.Length; bm++)
		for (int bd = 0; bd < 2; bd++)
		for (int bg = 0; bg < 2; bg++)
		{
			int cc = bandCounts[bc]; float ww = bandWinds[bw]; int mm = bandMisc[bm]; int dd = bd == 0 ? 1 : -1; float gg = bg == 0 ? 1f : -1f;
			string bl = "band_c" + cc + "_w" + bw + "_m" + mm + "_d" + (dd > 0 ? "p" : "n") + "_g" + (gg > 0 ? "p" : "n");
			states.Add(new KeyValuePair<string, Action<Player>>(bl, p =>
			{
				p.face = 23; p.miscCounter = mm; p.direction = dd; p.gravDir = gg;
				for (int i = 0; i < cc; i++) { p.position = new Vector2(6400f + 3f * i + (i % 3) * 0.75f, 4800f + (i % 5) * 1.5f); p.UpdateAdvancedShadows(); }
				p.position = new Vector2(6400f + 2f * cc, 4800f - cc * 0.5f);
				Terraria.Main.windSpeedCurrent = ww;
			}));
		}
		// (b) The horn (item 4563), the halo (item 1987), with and without a dye in the accessory's dye slot (dye[3]).
		states.Add(new KeyValuePair<string, Action<Player>>("horn", p => { p.armor[3].SetDefaults(4563); }));
		states.Add(new KeyValuePair<string, Action<Player>>("horn_dye", p => { p.armor[3].SetDefaults(4563); p.dye[3] = new Item(); p.dye[3].SetDefaults(ItemID.RedDye); }));
		states.Add(new KeyValuePair<string, Action<Player>>("halo", p => { p.armor[3].SetDefaults(1987); }));
		states.Add(new KeyValuePair<string, Action<Player>>("halo_dye", p => { p.armor[3].SetDefaults(1987); p.dye[3] = new Item(); p.dye[3].SetDefaults(ItemID.RedDye); }));
		// (c) The neck accessories (neckSlot 1..14, 20_NeckAcc), each with a dye.
		for (int nn = 1; nn < 15; nn++)
		{
			int nk = nn;
			Item neckItem = ContentSamples.ItemsByType.Values.FirstOrDefault(i => i.neckSlot == nk);
			if (neckItem == null) continue;
			int neckType = neckItem.type;
			states.Add(new KeyValuePair<string, Action<Player>>("neck" + nk, p => { p.armor[3].SetDefaults(neckType); }));
			states.Add(new KeyValuePair<string, Action<Player>>("neck" + nk + "_dye", p => { p.armor[3].SetDefaults(neckType); p.dye[3] = new Item(); p.dye[3].SetDefaults(ItemID.RedDye); }));
		}
		// (d) The face accessories by faceSlot (the face, the mask or the flower by the layer sets), each with a dye.
		for (int ff = 1; ff < 24; ff++)
		{
			int fk = ff;
			Item faceItem = ContentSamples.ItemsByType.Values.FirstOrDefault(i => i.faceSlot == fk);
			if (faceItem == null) continue;
			int faceType = faceItem.type;
			states.Add(new KeyValuePair<string, Action<Player>>("faceItem" + fk + "_dye", p => { p.armor[3].SetDefaults(faceType); p.dye[3] = new Item(); p.dye[3].SetDefaults(ItemID.RedDye); }));
		}
		// (e) A helmet dye (dye[0]) on the head states' helmets, and face masks under the head layer (flag5 of 21_Head).
		int[] underHead = { 26, 51, 289, 81, 92, 106, 291, 10, 12, 178, 198, 267, 279, 160, 52, 53, 71, 55, 166, 167, 278, 203 };
		foreach (int hh in underHead)
		{
			int hk = hh;
			Item helm = ContentSamples.ItemsByType.Values.FirstOrDefault(i => i.headSlot == hk - 1);
			if (helm == null) continue;
			int helmType = helm.type;
			states.Add(new KeyValuePair<string, Action<Player>>("mhead" + hk, p => { p.armor[0].SetDefaults(helmType); p.faceMask = 1; }));
			states.Add(new KeyValuePair<string, Action<Player>>("mheadDye" + hk, p => { p.armor[0].SetDefaults(helmType); p.dye[0] = new Item(); p.dye[0].SetDefaults(ItemID.RedDye); p.faceMask = 1; }));
		}
		// Plan 69 (7e5-s2), appended after the states above: every wing item (wingSlot > 0), grounded and airborne (the airborne
		// state makes ShouldDrawWingsThatAreAlwaysAnimated true, so the always-animated branches run).
		// The headless probe does not run the asset initializers; GetWingStats reads the wing table that WingStatsInitializer fills
		// (its null table threw in every wing state, and in acc2, the Angel Wings state, before this line was added).
		Terraria.Initializers.WingStatsInitializer.Load();
		for (int wi = 0; wi < ItemID.Count; wi++)
		{
			Item wproto = new Item();
			wproto.SetDefaults(wi);
			if (wproto.wingSlot <= 0) continue;
			int wid = wi;
			states.Add(new KeyValuePair<string, Action<Player>>("wing" + wid, p => { p.armor[3].SetDefaults(wid); }));
			states.Add(new KeyValuePair<string, Action<Player>>("wingAir" + wid, p => { p.armor[3].SetDefaults(wid); p.velocity = new Vector2(0f, -2f); }));
		}
		// Plan 69 (7e5-s3), appended after the wing states: every back item (backSlot > 0: the back, backpack or tail layer by
		// DrawInBackpackLayer / DrawInTailLayer), the held backpack items (1178, 779, 5134, 1295, 1910, 4818), the owned 902
		// count, turtle armour, and a female tail state.
		for (int bi = 0; bi < ItemID.Count; bi++)
		{
			Item bproto = new Item();
			bproto.SetDefaults(bi);
			if (bproto.backSlot <= 0) continue;
			int bid = bi;
			states.Add(new KeyValuePair<string, Action<Player>>("back" + bid, p => { p.armor[3].SetDefaults(bid); int bs = p.armor[3].backSlot; if (bs > 0 && bs < ArmorIDs.Back.Count) { if (ArmorIDs.Back.Sets.DrawInBackpackLayer[bs]) p.backpack = (sbyte)bs; else if (ArmorIDs.Back.Sets.DrawInTailLayer[bs]) p.tail = (sbyte)bs; else { p.back = (sbyte)bs; p.front = -1; } } }));
		}
		foreach (int ht in new[] { 1178, 779, 5134, 1295, 1910, 4818 })
		{
			int hh = ht;
			states.Add(new KeyValuePair<string, Action<Player>>("heldbp" + hh, p => { p.inventory[0].SetDefaults(hh); }));
		}
		states.Add(new KeyValuePair<string, Action<Player>>("own902", p => { p.inventory[0].SetDefaults(4818); p.ownedProjectileCounts[902] = 1; }));
		states.Add(new KeyValuePair<string, Action<Player>>("turtle", p => { p.turtleArmor = true; p.inventory[0].SetDefaults(1178); }));
		states.Add(new KeyValuePair<string, Action<Player>>("femaleTail", p => { p.Male = false; p.armor[3].SetDefaults(ItemID.FoxTail); }));
		// Plan 69 (7e5-s4), appended after the back states: the balloon items with balloonSlot 18 (UsesTorsoFraming: no clock).
		for (int li = 0; li < ItemID.Count; li++)
		{
			Item lproto = new Item();
			lproto.SetDefaults(li);
			if (lproto.balloonSlot != 18) continue;
			int lid = li;
			states.Add(new KeyValuePair<string, Action<Player>>("balloon18_" + lid, p => { p.armor[3].SetDefaults(lid); p.balloon = 18; }));
		}
		// Plan 69 (7e5-s5), appended after the balloon states: shield items (shieldSlot > 0) as set, raised and parrying (the
		// shield, shieldRaised, shieldParryTimeLeft set directly, as the back states), solar shields 1-3, and the cloak (legs 60).
		for (int si2 = 0; si2 < ItemID.Count; si2++)
		{
			Item sproto = new Item();
			sproto.SetDefaults(si2);
			if (sproto.shieldSlot <= 0) continue;
			int sid = si2;
			int ssl = sproto.shieldSlot;
			states.Add(new KeyValuePair<string, Action<Player>>("shield" + sid, p => { p.armor[3].SetDefaults(sid); p.shield = (sbyte)ssl; }));
			states.Add(new KeyValuePair<string, Action<Player>>("shieldRaise" + sid, p => { p.armor[3].SetDefaults(sid); p.shield = (sbyte)ssl; p.shieldRaised = true; }));
			states.Add(new KeyValuePair<string, Action<Player>>("shieldParry" + sid, p => { p.armor[3].SetDefaults(sid); p.shield = (sbyte)ssl; p.shieldRaised = true; p.shieldParryTimeLeft = 10; }));
		}
		for (int sk = 1; sk <= 3; sk++)
		{
			int skk = sk;
			states.Add(new KeyValuePair<string, Action<Player>>("solar" + skk, p => { p.solarShields = skk; p.solarShieldPos[0] = new Vector2(5f, 3f); }));
		}
		for (int ci = 0; ci < ItemID.Count; ci++)
		{
			Item cproto = new Item();
			cproto.SetDefaults(ci);
			if (cproto.legSlot != 60) continue;
			int cid = ci;
			states.Add(new KeyValuePair<string, Action<Player>>("cloak" + cid, p => { p.armor[2].SetDefaults(cid); }));
		}
		// Plan 69 (7e5-s6), appended after the cloak states: the hand-on, hand-off and waist accessories by their slot ids (set directly).
		for (int hi = 0; hi < ItemID.Count; hi++)
		{
			Item hproto = new Item();
			hproto.SetDefaults(hi);
			if (hproto.handOnSlot > 0)
			{
				int hs = hproto.handOnSlot; int hid = hi;
				states.Add(new KeyValuePair<string, Action<Player>>("handon" + hid, p => { p.armor[3].SetDefaults(hid); p.handon = (sbyte)hs; }));
			}
			if (hproto.handOffSlot > 0)
			{
				int hs2 = hproto.handOffSlot; int hid2 = hi;
				states.Add(new KeyValuePair<string, Action<Player>>("handoff" + hid2, p => { p.armor[3].SetDefaults(hid2); p.handoff = (sbyte)hs2; }));
			}
			if (hproto.waistSlot > 0)
			{
				int ws = hproto.waistSlot; int wid = hi;
				states.Add(new KeyValuePair<string, Action<Player>>("waist" + wid, p => { p.armor[3].SetDefaults(wid); p.waist = (sbyte)ws; }));
			}
		}
		// Plan 69 (7e5-s6), appended after the hand and waist states: the front accessories by frontSlot (set directly).
		for (int fi = 0; fi < ItemID.Count; fi++)
		{
			Item fproto = new Item();
			fproto.SetDefaults(fi);
			if (fproto.frontSlot <= 0) continue;
			int fs = fproto.frontSlot; int fid = fi;
			states.Add(new KeyValuePair<string, Action<Player>>("front" + fid, p => { p.armor[3].SetDefaults(fid); p.front = (sbyte)fs; }));
		}
		// Plan 69 (7e5-s6c): hand-on ids that use the old walking framing (8, 12, 17) at body frame 6 (vanilla PlayerDrawSet
		// 1957-2038: frame cases 6-19 keep flag3 = !UsesOldFramingTexturesForWalking, so 29_OnhandAcc draws, not the composite).
		foreach (int nc in new int[] { 8, 12, 17 })
		{
			int ncid = nc;
			states.Add(new KeyValuePair<string, Action<Player>>("handonNC" + ncid, p => { p.handon = (sbyte)ncid; p.bodyFrame = new Microsoft.Xna.Framework.Rectangle(0, 56 * 6, 40, 56); }));
		}
		// Plan 69 (7e5-s6c, bladed glove 30): the claw 1827 held (itemAnimation active / idle / frozen / pulley).
		states.Add(new KeyValuePair<string, Action<Player>>("glove", p => { p.inventory[p.selectedItem].SetDefaults(1827); p.lastVisualizedSelectedItem = p.inventory[p.selectedItem].Clone(); p.itemAnimation = 5; p.itemAnimationMax = 10; }));
		states.Add(new KeyValuePair<string, Action<Player>>("gloveIdle", p => { p.inventory[p.selectedItem].SetDefaults(1827); p.lastVisualizedSelectedItem = p.inventory[p.selectedItem].Clone(); p.itemAnimation = 0; }));
		states.Add(new KeyValuePair<string, Action<Player>>("gloveFrozen", p => { p.inventory[p.selectedItem].SetDefaults(1827); p.lastVisualizedSelectedItem = p.inventory[p.selectedItem].Clone(); p.itemAnimation = 5; p.itemAnimationMax = 10; p.frozen = true; }));
		states.Add(new KeyValuePair<string, Action<Player>>("glovePulley", p => { p.inventory[p.selectedItem].SetDefaults(1827); p.lastVisualizedSelectedItem = p.inventory[p.selectedItem].Clone(); p.itemAnimation = 5; p.itemAnimationMax = 10; p.pulley = true; }));
		// Plan 69 (7e6-b), appended last so earlier indices are unchanged: the frozen and webbed debuffs (33), the flying carpet (03),
		// the portable stool (03) and the pulley (24). Each state sets only the field its layer reads.
		states.Add(new KeyValuePair<string, Action<Player>>("frozenOnly", p => { p.frozen = true; }));
		states.Add(new KeyValuePair<string, Action<Player>>("frozenShimmer", p => { p.frozen = true; p.shimmering = true; }));
		states.Add(new KeyValuePair<string, Action<Player>>("webbed", p => { p.webbed = true; }));
		states.Add(new KeyValuePair<string, Action<Player>>("webbedAir", p => { p.webbed = true; p.velocity.Y = -2f; }));
		states.Add(new KeyValuePair<string, Action<Player>>("carpet0", p => { p.carpetFrame = 0; }));
		states.Add(new KeyValuePair<string, Action<Player>>("carpet3Down", p => { p.carpetFrame = 3; p.gravDir = -1f; }));
		states.Add(new KeyValuePair<string, Action<Player>>("stool", p => { p.portableStoolInfo.IsInUse = true; p.portableStoolInfo.HasAStool = true; }));
		states.Add(new KeyValuePair<string, Action<Player>>("pulley1", p => { p.pulley = true; p.pulleyDir = 1; p.pulleyFrame = 2; }));
		states.Add(new KeyValuePair<string, Action<Player>>("pulley2", p => { p.pulley = true; p.pulleyDir = 2; p.pulleyFrame = 0; }));
		states.Add(new KeyValuePair<string, Action<Player>>("pulleyAnim", p => { p.pulley = true; p.pulleyDir = 1; p.itemAnimation = 5; p.itemAnimationMax = 10; }));
		// Plan 69 (7e6-c2): every mount type once (the labels "mtall<N>" are new; the mount states above keep theirs), and the drill
		// with two beams targeted (the beams are private DrillBeam objects of the mount's _mountSpecificData: set by reflection).
		for (int mall = 1; mall < Terraria.ID.MountID.Count; mall++)
		{
			int ma = mall;
			states.Add(new KeyValuePair<string, Action<Player>>("mtall" + ma, p => { p.mount.SetMount(ma, p); }));
		}
		states.Add(new KeyValuePair<string, Action<Player>>("drillBeams", p =>
		{
			p.mount.SetMount(63, p);
			var md = typeof(Terraria.Mount).GetField("_mountSpecificData", BindingFlags.NonPublic | BindingFlags.Instance).GetValue(p.mount);
			if (md == null) return;
			var beams = (Array)md.GetType().GetField("beams", BindingFlags.Public | BindingFlags.Instance).GetValue(md);
			var b0 = beams.GetValue(0); b0.GetType().GetField("curTileTarget").SetValue(b0, new Terraria.DataStructures.Point16(30, 40));
			var b3 = beams.GetValue(3); b3.GetType().GetField("curTileTarget").SetValue(b3, new Terraria.DataStructures.Point16(12, 7));
		}));
		// Plan 69 (7e7-a, 7e7-b), appended last: the electrified debuff (04 and 34) at seven miscCounter values (its frame is
		// miscCounter / 5 mod 7, so the seven cover every branch), and the ice barrier (35) at three frames.
		foreach (int mc in new[] { 0, 5, 10, 15, 20, 25, 30 })
		{
			int mcv = mc;
			states.Add(new KeyValuePair<string, Action<Player>>("electri" + mcv, p => { p.electrified = true; p.miscCounter = mcv; }));
		}
		states.Add(new KeyValuePair<string, Action<Player>>("iceBarrier0", p => { p.iceBarrier = true; p.iceBarrierFrame = 0; }));
		states.Add(new KeyValuePair<string, Action<Player>>("iceBarrier5", p => { p.iceBarrier = true; p.iceBarrierFrame = 5; }));
		states.Add(new KeyValuePair<string, Action<Player>>("iceBarrier11", p => { p.iceBarrier = true; p.iceBarrierFrame = 11; }));
		// Plan 69 (7e7-c, 7e7-d, 7e7-f, 7e7-h, 7e7-e): the forbidden set ring (05), Safeman's sun (05_2, head 238), the beetle orbs
		// (37), Jim's drone radio (held 5451 or 5738, not while in use), and the owned large gems (36, CTG).
		states.Add(new KeyValuePair<string, Action<Player>>("forbidden0", p => { p.setForbidden = true; p.miscCounter = 0; }));
		states.Add(new KeyValuePair<string, Action<Player>>("forbiddenM150", p => { p.setForbidden = true; p.miscCounter = 150; }));
		states.Add(new KeyValuePair<string, Action<Player>>("forbiddenM75", p => { p.setForbidden = true; p.miscCounter = 75; }));
		states.Add(new KeyValuePair<string, Action<Player>>("forbiddenLocked", p => { p.setForbidden = true; p.setForbiddenCooldownLocked = true; p.miscCounter = 150; }));
		states.Add(new KeyValuePair<string, Action<Player>>("forbiddenHead238", p => { p.setForbidden = true; p.head = 238; p.miscCounter = 150; }));
		states.Add(new KeyValuePair<string, Action<Player>>("safemanHead238", p => { p.head = 238; p.miscCounter = 150; }));
		states.Add(new KeyValuePair<string, Action<Player>>("safemanHead238M0", p => { p.head = 238; p.miscCounter = 0; }));
		states.Add(new KeyValuePair<string, Action<Player>>("safemanMount55", p => { p.head = 238; p.miscCounter = 150; p.mount.SetMount(55, p); }));
		states.Add(new KeyValuePair<string, Action<Player>>("safemanMount61", p => { p.head = 238; p.miscCounter = 75; p.mount.SetMount(61, p); }));
		states.Add(new KeyValuePair<string, Action<Player>>("beetleOff1", p => { p.beetleOffense = true; p.beetleOrbs = 1; p.beetleFrame = 0; p.beetlePos[0] = new Vector2(3f, -2f); p.beetleVel[0] = new Vector2(1.5f, 0.5f); }));
		states.Add(new KeyValuePair<string, Action<Player>>("beetleDef3", p => { p.beetleDefense = true; p.beetleOrbs = 3; p.beetleFrame = 2; p.beetlePos[0] = new Vector2(3f, -2f); p.beetleVel[0] = new Vector2(1.5f, 0.5f); p.beetlePos[1] = new Vector2(-4f, 6f); p.beetleVel[1] = new Vector2(-0.5f, 2f); p.beetlePos[2] = new Vector2(0f, 9f); p.beetleVel[2] = new Vector2(0.25f, -1f); }));
		states.Add(new KeyValuePair<string, Action<Player>>("beetleNone", p => { p.beetleOrbs = 2; p.beetlePos[0] = new Vector2(3f, -2f); }));
		states.Add(new KeyValuePair<string, Action<Player>>("drone5451", p => { p.inventory[p.selectedItem].SetDefaults(5451); p.lastVisualizedSelectedItem = p.inventory[p.selectedItem].Clone(); }));
		states.Add(new KeyValuePair<string, Action<Player>>("drone5738", p => { p.inventory[p.selectedItem].SetDefaults(5738); p.lastVisualizedSelectedItem = p.inventory[p.selectedItem].Clone(); }));
		states.Add(new KeyValuePair<string, Action<Player>>("droneAnim", p => { p.inventory[p.selectedItem].SetDefaults(5451); p.lastVisualizedSelectedItem = p.inventory[p.selectedItem].Clone(); p.itemAnimation = 5; p.itemAnimationMax = 10; }));
		states.Add(new KeyValuePair<string, Action<Player>>("gems1", p => { p.ownedLargeGems[0] = true; p.miscCounter = 0; }));
		states.Add(new KeyValuePair<string, Action<Player>>("gems3M150", p => { p.ownedLargeGems[0] = true; p.ownedLargeGems[2] = true; p.ownedLargeGems[4] = true; p.miscCounter = 150; }));
		states.Add(new KeyValuePair<string, Action<Player>>("gemsAll", p => { for (int g = 0; g < 7; g++) p.ownedLargeGems[g] = true; p.miscCounter = 30; }));
		// Plan 69 (7e7-l): the mount brackets (MountPlus, 26_SolarShield, MountMinus): a solar shield on a mount with a height offset.
		states.Add(new KeyValuePair<string, Action<Player>>("solarMount", p => { p.solarShields = 3; p.solarShieldPos[0] = new Vector2(5f, 3f); p.mount.SetMount(6, p); }));
		states.Add(new KeyValuePair<string, Action<Player>>("solarMountCart", p => { p.solarShields = 2; p.solarShieldPos[0] = new Vector2(-4f, 2f); p.mount.SetMount(55, p); }));
		// Plan 69 (7e7-m): a held projectile (slot 900) with draw layer 8 (DrawPlayer_31_ProjectileOverArm sets the index) and 7 (27_HeldItem
		// draws it, 31 does not). The probe sets drawLayer; the game sets it in the projectile's AI.
		states.Add(new KeyValuePair<string, Action<Player>>("projL8", p => { var pr = Main.projectile[900]; pr.SetDefaults(1); pr.active = true; pr.owner = p.whoAmI; pr.position = p.Center; pr.drawLayer = 8; p.heldProj = 900; }));
		states.Add(new KeyValuePair<string, Action<Player>>("projL7", p => { var pr = Main.projectile[900]; pr.SetDefaults(1); pr.active = true; pr.owner = p.whoAmI; pr.position = p.Center; pr.drawLayer = 7; p.heldProj = 900; }));
		// Plan 69 (7e8-s3): leinforsHair states for the shampoo layer 07 (dust). Appended at the end; the labels and seeds above are unchanged.
		// The head of a hat or full-hair state is the first item whose headSlot is the slot (ShampooHeadId).
		foreach (int hh in new[] { 51, 52, 53, 54, 55, 12 })
		{
			foreach (int vv in new[] { 2, -3, 0 })
			{
				int h = hh, v = vv;
				states.Add(new KeyValuePair<string, Action<Player>>("lein" + h + "v" + v, p => { p.leinforsHair = true; p.hair = h; p.velocity = new Vector2(v, 0f); }));
			}
		}
		// More draws of the same three branches (each state has a fresh seed): 30 back-hair states with velocity, 15 hat states, 15 with reversed gravity.
		for (int k = 0; k < 30; k++)
		{
			int kk = k;
			states.Add(new KeyValuePair<string, Action<Player>>("leinB" + kk, p => { p.leinforsHair = true; p.hair = 52 + (kk % 3); p.velocity = new Vector2(kk % 2 == 0 ? 2f : -2f, 0f); }));
		}
		{
			int hatHelm = ShampooHeadId(13);
			for (int k = 0; k < 15; k++)
			{
				int kk = k;
				states.Add(new KeyValuePair<string, Action<Player>>("leinH" + kk, p => { p.leinforsHair = true; p.hair = 52; p.velocity = new Vector2(kk % 2 == 0 ? 2f : -2f, 0f); p.armor[0].SetDefaults(hatHelm); }));
				states.Add(new KeyValuePair<string, Action<Player>>("leinG" + kk, p => { p.leinforsHair = true; p.hair = 53; p.velocity = new Vector2(2f, 0f); p.gravDir = -1f; }));
			}
		}
		states.Add(new KeyValuePair<string, Action<Player>>("leinDir", p => { p.leinforsHair = true; p.hair = 52; p.velocity = new Vector2(2f, 0f); p.direction = -1; }));
		states.Add(new KeyValuePair<string, Action<Player>>("leinGrav", p => { p.leinforsHair = true; p.hair = 53; p.velocity = new Vector2(-2f, 0f); p.gravDir = -1f; }));
		{
			int hatId = ShampooHeadId(13), fullId = ShampooHeadId(10);
			states.Add(new KeyValuePair<string, Action<Player>>("leinHat", p => { p.leinforsHair = true; p.hair = 52; p.velocity = new Vector2(2f, 0f); p.armor[0].SetDefaults(hatId); }));
			states.Add(new KeyValuePair<string, Action<Player>>("leinHatGrav", p => { p.leinforsHair = true; p.hair = 53; p.velocity = new Vector2(-3f, 0f); p.gravDir = -1f; p.armor[0].SetDefaults(hatId); }));
			states.Add(new KeyValuePair<string, Action<Player>>("leinFull", p => { p.leinforsHair = true; p.hair = 52; p.velocity = new Vector2(2f, 0f); p.armor[0].SetDefaults(fullId); }));
		}
		// Plan 69 item 4 (7e8-s4): the baby bird (21_Head babyBird, PlayerDrawLayers.cs 2487): the bird with no mount, on head 137,
		// and on mounts 52 and 54 (its colour is the light sample at the mounted centre). Appended after every state above.
		states.Add(new KeyValuePair<string, Action<Player>>("bird", p => { p.babyBird = true; }));
		states.Add(new KeyValuePair<string, Action<Player>>("birdH137", p => { p.babyBird = true; p.head = 137; }));
		states.Add(new KeyValuePair<string, Action<Player>>("birdM52", p => { p.babyBird = true; p.mount.SetMount(52, p); }));
		states.Add(new KeyValuePair<string, Action<Player>>("birdM54", p => { p.babyBird = true; p.mount.SetMount(54, p); }));
		states.Add(new KeyValuePair<string, Action<Player>>("birdM54H137", p => { p.babyBird = true; p.head = 137; p.mount.SetMount(54, p); }));
		// Plan 69 (7g3 f), appended after birdM54H137 (labels and seeds of the states above are unchanged): the dyes of the
		// player draws, from real dye items of the registry (1007 ArmorColored, 1031 ArmorColoredGradient, 1066
		// ArmorColoredRainbow; hair 3259 = hair dye 12, Twilight; 1977 = hair dye 1, legacy). The dye slots feed cHead
		// (dye[0]), cBody (dye[1]), cLegs (dye[2]), cMount (miscDyes[3]) and the hair dye (p.hairDye) as UpdateDyes does.
		{
			Item dyeHelm = ContentSamples.ItemsByType.Values.FirstOrDefault(i => i.headSlot == 25);
			Item dyeBodyItem = ContentSamples.ItemsByType.Values.FirstOrDefault(i => i.bodySlot == 199);
			Item dyeLegsItem = ContentSamples.ItemsByType.Values.FirstOrDefault(i => i.legSlot > 0);
			if (dyeHelm != null)
			{
				int hType = dyeHelm.type;
				foreach (int dItem in new[] { 1007, 1031, 1066 })
				{
					int di = dItem;
					states.Add(new KeyValuePair<string, Action<Player>>("dyeH" + di, p => { p.armor[0].SetDefaults(hType); p.faceMask = 1; p.dye[0] = new Item(); p.dye[0].SetDefaults(di); }));
				}
				states.Add(new KeyValuePair<string, Action<Player>>("dyeHair3259", p => { p.armor[0].SetDefaults(hType); p.faceMask = 1; p.hairDye = 12; }));
				states.Add(new KeyValuePair<string, Action<Player>>("dyeHair1977", p => { p.armor[0].SetDefaults(hType); p.faceMask = 1; p.hairDye = 1; }));
				// Plan 69 7g3 g item 2: the martian hair dye 2863 (index 11), whose light is the tile sample at the player.
				states.Add(new KeyValuePair<string, Action<Player>>("dyeHair2863", p => { p.armor[0].SetDefaults(hType); p.faceMask = 1; p.hairDye = 11; }));
				states.Add(new KeyValuePair<string, Action<Player>>("dyeHair3259H1007", p => { p.armor[0].SetDefaults(hType); p.faceMask = 1; p.hairDye = 12; p.dye[0] = new Item(); p.dye[0].SetDefaults(1007); }));
			}
			// No head: the hair draw takes the head dye (cHead) when player.head is 0.
			states.Add(new KeyValuePair<string, Action<Player>>("dyeHeadless1007", p => { p.hairDye = 12; p.dye[0] = new Item(); p.dye[0].SetDefaults(1007); }));
			states.Add(new KeyValuePair<string, Action<Player>>("dyeHeadlessNone", p => { p.hairDye = 12; }));
			if (dyeBodyItem != null)
			{
				int bType = dyeBodyItem.type;
				states.Add(new KeyValuePair<string, Action<Player>>("dyeBody1007", p => { p.armor[1].SetDefaults(bType); p.dye[1] = new Item(); p.dye[1].SetDefaults(1007); }));
			}
			if (dyeLegsItem != null)
			{
				int lType = dyeLegsItem.type;
				states.Add(new KeyValuePair<string, Action<Player>>("dyeLegs1007", p => { p.armor[2].SetDefaults(lType); p.dye[2] = new Item(); p.dye[2].SetDefaults(1007); }));
			}
			states.Add(new KeyValuePair<string, Action<Player>>("dyeMount1007", p => { p.mount.SetMount(54, p); p.miscDyes[3] = new Item(); p.miscDyes[3].SetDefaults(1007); }));
		}
		// Plan 69, 7g3 g item 4: the carpet (934), the portable stool (4341) and the long coat (5587) items. UpdateDyes reads their
		// dyes from their own armour slot (Player.cs 9813-9841); the earlier carpet, stool and coat states had no such item.
		states.Add(new KeyValuePair<string, Action<Player>>("carpetItem", p => { p.armor[3].SetDefaults(934); p.carpetFrame = 0; }));
		states.Add(new KeyValuePair<string, Action<Player>>("stoolItem", p => { p.armor[3].SetDefaults(4341); p.portableStoolInfo.IsInUse = true; p.portableStoolInfo.HasAStool = true; }));
		states.Add(new KeyValuePair<string, Action<Player>>("longBodyCoatItem", p => { p.armor[3].SetDefaults(5587); }));
		// Plan 69, 7g3 g item 4: the dyed variants of the layers that draw plain with TRS_DYES=1 (wings, back accessories, backpacks,
		// tails, carpets, stools, shampoo, long coats and the armour glow masks): each state of these families again, with dye 1007 in
		// every dye slot (UpdateDyes then sets cWings, cBack, cBackpack, cTail, cCarpet, cPortableStool, cLeinShampoo, cCoat and the
		// armour dyes). Appended after the other states, so the earlier labels, seeds and indices are unchanged (labels end in "D").
		{
			string[] dyeFamilies = { "wing", "back", "heldbp", "turtle", "carpet", "stool", "lein", "longBody", "backCoat", "femaleTail", "magi", "forbidden", "gems", "robe", "solar", "cloak" };
			int baseCount = states.Count;
			for (int si = 0; si < baseCount; si++)
			{
				string lb = states[si].Key;
				bool inFamily = false;
				foreach (string fam in dyeFamilies) if (lb.StartsWith(fam, StringComparison.Ordinal)) { inFamily = true; break; }
				if (!inFamily) continue;
				Action<Player> orig = states[si].Value;
				states.Add(new KeyValuePair<string, Action<Player>>(lb + "D", p => { orig(p); for (int di = 0; di < p.dye.Length; di++) { p.dye[di] = new Item(); p.dye[di].SetDefaults(1007); } }));
			}
		}
		string fromS = Environment.GetEnvironmentVariable("PLAYER_SWEEP_FROM");
		string toS = Environment.GetEnvironmentVariable("PLAYER_SWEEP_TO");
		int from = fromS == null ? 0 : int.Parse(fromS);
		int to = toS == null ? states.Count : Math.Min(states.Count, int.Parse(toS));
		Console.WriteLine("[sweep] player states total=" + states.Count + " from=" + from + " to=" + to);
		int drawn = 0, throws = 0;
		for (int si = from; si < to; si++)
		{
			string label = states[si].Key;
			Vector2 pos = new Vector2(400f, 300f);
			Player p = new Player();
			p.whoAmI = 0;
			p.active = true;
			p.name = "sweep";
			p.width = 20;
			p.height = 42;
			p.position = new Vector2(6400f, 4800f);
			p.direction = 1;
			p.statLife = 400;
			p.statLifeMax = 400;
			player[0] = p;
			try
			{
				// Plan 69 (7e8-s2): Main.mouseTextColor varies per state (0..255, the whole byte), so the mouse pulse reaches the
				// CTG gems and the armour tints in more than one value. The labels and seeds are unchanged.
				Main.mouseTextColor = (byte)((si * 37) % 256);
				states[si].Value(p);
				p.UpdateEquips(0);
				// Plan 69 (7e4-e2): the visible accessories (neck, horn and halo) are set by the private UpdateVisibleAccessories,
				// which the probe does not otherwise run. Only the new neck, horn and halo states call it (earlier labels unchanged).
				if (label.StartsWith("neck") || label.StartsWith("horn") || label.StartsWith("halo") || label.StartsWith("longBodyCoat")) // 7g3 g item 6: item 5587 sets `coat` there (Player.cs 37348)
				{
					System.Reflection.MethodInfo uva = typeof(Player).GetMethod("UpdateVisibleAccessories", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
					uva.Invoke(p, null);
				}
				p.UpdateDyes();
				// Plan 69 (7e3): the visible head, body and leg ids that vanilla's PlayerFrame sets (Player.cs 36115-36117, vanity
				// over the armour). The probe never runs PlayerFrame, so the armour states had body -1 and drew no armour (7e1 record).
				p.head = (p.GetEffectiveArmor(10).headSlot >= 0) ? p.GetEffectiveArmor(10).headSlot : p.GetEffectiveArmor(0).headSlot;
				p.body = (p.GetEffectiveArmor(11).bodySlot >= 0) ? p.GetEffectiveArmor(11).bodySlot : p.GetEffectiveArmor(1).bodySlot;
				p.legs = (p.GetEffectiveArmor(12).legSlot >= 0) ? p.GetEffectiveArmor(12).legSlot : p.GetEffectiveArmor(2).legSlot;
			}
			catch (Exception e)
			{
				throws++;
				Console.WriteLine("[sweep-throw] player " + label + " setup " + e.GetType().Name + " at " + FirstFrames(e));
				continue;
			}
			Vector2 origin = new Vector2(p.width / 2f, p.height / 2f);
			int seed = 20261209 + si;
			Main.TileFrameSeed = (ulong)seed;
			// Plan 69 (7e3): the draw-time Main.rand of the body layers (jitter draws) is seeded per state, as the frame seed is.
			rand = new UnifiedRandom(seed);
			ProbeLightForState(si);
			try
			{
				PlayerDrawSet ds = default;
				ds.BoringSetup(p, new List<DrawData>(), new List<int>(), new List<int>(), pos, 0f, 0f, origin, null);
				// Plan 69 (7e6-a): the held item layer's inputs, from the item the draw uses (PlayerDrawSet.heldItem, set from
				// lastVisualizedSelectedItem by BoringSetup). The checker merges this line into the state's inputs.
				{
					Item hv = ds.heldItem;
					int hbits = 0;
					if (p.JustDroppedAnItem || !p.IsAllowedToHoldItems) hbits |= 1 << 0;
					if (p.CanVisuallyHoldItem(hv)) hbits |= 1 << 1;
					if (p.happyFunTorchTime && p.inventory[p.selectedItem].createTile == 4 && p.itemAnimation == 0) hbits |= 1 << 2;
					if (hv.flame) hbits |= 1 << 3;
					if (hv.ranged) hbits |= 1 << 4;
					if (p.shroomiteStealth) hbits |= 1 << 5;
					if (p.setVortex) hbits |= 1 << 6;
					int hdraw = hv.type;
					if (p.UsingBiomeTorches)
					{
						if (hdraw == 8) hdraw = p.BiomeTorchHoldStyle(hdraw);
						else if (hdraw == 966) hdraw = p.BiomeCampfireHoldStyle(hdraw);
					}
					// The layer's own itemColor (PlayerDrawLayers.cs 3186): Lighting.GetColor at the player's centre, in the draw.
					Microsoft.Xna.Framework.Color gic = Lighting.GetColor((int)((double)ds.Position.X + (double)p.width * 0.5) / 16, (int)(((double)ds.Position.Y + (double)p.height * 0.5) / 16.0));
					var flamePosBits = new List<string>();
					for (int fi = 0; fi < 7; fi++)
					{
						flamePosBits.Add(BitConverter.SingleToInt32Bits(p.itemFlamePos[fi].X).ToString());
						flamePosBits.Add(BitConverter.SingleToInt32Bits(p.itemFlamePos[fi].Y).ToString());
					}
					Console.WriteLine("[draw-held] player " + label
						+ " gUse=" + hv.useStyle + " gHold=" + hv.holdStyle + " gDraw=" + hdraw + " gGlow=" + hv.glowMask
						+ " gColR=" + hv.color.R + " gColG=" + hv.color.G + " gColB=" + hv.color.B + " gColA=" + hv.color.A
						+ " gShoot=" + hv.shoot + " gBits=" + hbits
						+ " gEss=" + BitConverter.SingleToInt32Bits(Terraria.Main.essScale)
						+ " gDiscoR=" + Terraria.Main.DiscoR + " gDiscoG=" + Terraria.Main.DiscoG + " gDiscoB=" + Terraria.Main.DiscoB
						+ " gGFade=" + Terraria.Main.gFade
						+ " gIcR=" + gic.R + " gIcG=" + gic.G + " gIcB=" + gic.B + " gIcA=" + gic.A
						+ " gFlame=" + string.Join(",", flamePosBits));
					// Plan 69 (7e6-b): the inputs of the carpet, stool, pulley and frozen/webbed layers (the checker merges this line).
					Console.WriteLine("[draw-misc] player " + label
						+ " carpetFrame=" + p.carpetFrame + " gravDirBits=" + BitConverter.SingleToInt32Bits(p.gravDir).ToString()
						+ " pulleyDir=" + p.pulleyDir + " pulleyFrame=" + p.pulleyFrame + " pulley=" + (p.pulley ? 1 : 0)
						+ " stoolInUse=" + (p.portableStoolInfo.IsInUse ? 1 : 0) + " webbed=" + (p.webbed ? 1 : 0)
						+ " shimmering=" + (p.shimmering ? 1 : 0) + " frozen=" + (p.frozen ? 1 : 0)
						+ " velYBits=" + BitConverter.SingleToInt32Bits(p.velocity.Y).ToString() + " stoolDye=" + p.cPortableStool
						+ " itemAnimation=" + p.itemAnimation
						// Plan 69 (7e7-s1): the overlay inputs (the checker's overlay_of reads these keys).
						+ " electrified=" + (p.electrified ? 1 : 0) + " iceBarrier=" + (p.iceBarrier ? 1 : 0) + " iceBarrierFrame=" + p.iceBarrierFrame
						+ " ownedLargeGems=" + (byte)p.ownedLargeGems + " setForbidden=" + (p.setForbidden ? 1 : 0)
						+ " setForbiddenCooldownLocked=" + (p.setForbiddenCooldownLocked ? 1 : 0) + " eyebrellaCloud=" + (p.eyebrellaCloud ? 1 : 0)
						+ " beetleOffense=" + (p.beetleOffense ? 1 : 0) + " beetleDefense=" + (p.beetleDefense ? 1 : 0)
						+ " beetleOrbs=" + p.beetleOrbs + " beetleFrame=" + p.beetleFrame
						+ " beetlePos0=" + FloatBitsPair(p.beetlePos[0].X, p.beetlePos[0].Y) + " beetlePos1=" + FloatBitsPair(p.beetlePos[1].X, p.beetlePos[1].Y)
						+ " beetlePos2=" + FloatBitsPair(p.beetlePos[2].X, p.beetlePos[2].Y)
						+ " beetleVel0=" + FloatBitsPair(p.beetleVel[0].X, p.beetleVel[0].Y) + " beetleVel1=" + FloatBitsPair(p.beetleVel[1].X, p.beetleVel[1].Y)
						+ " beetleVel2=" + FloatBitsPair(p.beetleVel[2].X, p.beetleVel[2].Y)
						+ " heldProjDrawLayer=" + (p.heldProj != -1 ? Terraria.Main.projectile[p.heldProj].drawLayer : -1)
						+ " leinforsHair=" + (p.leinforsHair ? 1 : 0));
					// Plan 69 (7e6-c3): the inputs of Mount.Draw (the checker merges this line). The mount's private draw state is read by
					// reflection (as SimHost reads it); the extra-frame and drill data come from _mountSpecificData.
					{
						const BindingFlags mpf = BindingFlags.NonPublic | BindingFlags.Instance;
						object mo = p.mount;
						Func<string, object> mget = n => mo.GetType().GetField(n, mpf).GetValue(mo);
						object msd = mget("_mountSpecificData");
						string msdT = msd == null ? "" : msd.GetType().Name;
						int exFrame = 0; float exCounter = 0f, diode = 0f, outer = 0f;
						var beams = new List<string>();
						if (msdT == "ExtraFrameMountData")
						{
							exFrame = (int)msd.GetType().GetField("frame").GetValue(msd);
							exCounter = (float)msd.GetType().GetField("frameCounter").GetValue(msd);
						}
						Array beamArr = null;
						if (msdT == "DrillMountData")
						{
							diode = (float)msd.GetType().GetField("diodeRotation").GetValue(msd);
							outer = (float)msd.GetType().GetField("outerRingRotation").GetValue(msd);
							beamArr = (Array)msd.GetType().GetField("beams").GetValue(msd);
						}
						for (int bi = 0; bi < 8; bi++)
						{
							int bx = -1, by = -1;
							if (beamArr != null)
							{
								object bo = beamArr.GetValue(bi);
								object tt = bo.GetType().GetField("curTileTarget").GetValue(bo);
								int tx = Convert.ToInt32(tt.GetType().GetField("X").GetValue(tt));
								int ty = Convert.ToInt32(tt.GetType().GetField("Y").GetValue(tt));
								if (tx != -1 || ty != -1) { bx = tx; by = ty; }
							}
							beams.Add(bx.ToString()); beams.Add(by.ToString());
						}
						int broom = Terraria.WorldGen.InAPlaceWithWind((int)(p.Center.X / 16f), (int)(p.Center.Y / 16f), 1, 1) ? 1 : 0;
						var liq = new List<string>();
						foreach (float la in Terraria.Main.liquidAlpha) liq.Add(BitConverter.SingleToInt32Bits(la).ToString());
						Console.WriteLine("[draw-mount] player " + label
							+ " mtType=" + (int)mget("_type") + " mtFrame=" + (int)mget("_frame") + " mtFrameExtra=" + (int)mget("_frameExtra")
							+ " mtIdle=" + (int)mget("_idleTime") + " mtIdleNext=" + (int)mget("_idleTimeNext") + " mtCharge=" + (int)mget("_abilityCharge")
							+ " mtSuperCart=" + ((bool)mget("_shouldSuperCart") ? 1 : 0)
							+ " mtFishron=" + BitConverter.SingleToInt32Bits(p.MountFishronSpecialCounter)
							+ " mtCart=" + (p.mount.Cart ? 1 : 0) + " mtPlayerOffset=" + p.mount.PlayerOffset
							+ " mtExFrame=" + exFrame + " mtExCounter=" + BitConverter.SingleToInt32Bits(exCounter)
							+ " mtDiode=" + BitConverter.SingleToInt32Bits(diode) + " mtOuter=" + BitConverter.SingleToInt32Bits(outer)
							+ " mtBeams=" + string.Join(",", beams)
							+ " mtBroom=" + broom + " mtLiq=" + string.Join(",", liq)
							+ " mtLiqColor=" + Terraria.ID.Colors.CurrentLiquidColor.PackedValue
							+ " mtPetting=" + ((p.petting.isPetting && p.petting.mount) ? 1 : 0)
							+ " mtUse=" + p.lastVisualizedSelectedItem.useStyle + " mtHold=" + p.lastVisualizedSelectedItem.holdStyle
							+ " mtFullRot=" + BitConverter.SingleToInt32Bits(p.fullRotation)
							+ " mtMcX=" + BitConverter.SingleToInt32Bits(p.MountedCenter.X) + " mtMcY=" + BitConverter.SingleToInt32Bits(p.MountedCenter.Y)
							+ " mtNameId=" + Terraria.PortDiag.ProjTrailReaders.NameId(p.name)
							+ " mtWhoAmI=" + p.whoAmI + " mtActive=" + (p.active ? 1 : 0));
					}
				}
				// Plan 69 item 4 (7e8-s4): the light samples of 38_EyebrellaCloud (Lighting.GetColor at Top + (0,-30), the tile
				// by (int)(x/16f)), and of the mount-54 eyelid and 21_Head babyBird (GetColorClamped at the mounted centre's tile,
				// (int)X/16). Raw engine vectors (ProbeVec) feed the port; the vanilla Color bytes check its derivation.
				{
					Vector2 topPt = p.Top + new Vector2(0f, -30f);
					int tTx = (int)(topPt.X / 16f), tTy = (int)(topPt.Y / 16f);
					int mTx = (int)p.MountedCenter.X / 16, mTy = (int)p.MountedCenter.Y / 16;
					Microsoft.Xna.Framework.Color eb = Lighting.GetColor(new Microsoft.Xna.Framework.Point(tTx, tTy));
					Microsoft.Xna.Framework.Color mW = Lighting.GetColorClamped(mTx, mTy, Microsoft.Xna.Framework.Color.White);
					Microsoft.Xna.Framework.Color mM = Lighting.GetColorClamped(mTx, mTy, new Microsoft.Xna.Framework.Color(158, 92, 67));
					Console.WriteLine("[draw-light] player " + label
						+ " top=" + tTx + ":" + tTy + " topVec=" + ProbeVec(ProbeRawLight(tTx, tTy))
						+ " topBytes=" + eb.R + ":" + eb.G + ":" + eb.B + ":" + eb.A
						+ " mount=" + mTx + ":" + mTy + " mountVec=" + ProbeVec(ProbeRawLight(mTx, mTy))
						+ " mountWhite=" + mW.R + ":" + mW.G + ":" + mW.B + ":" + mW.A
						+ " mountMaroon=" + mM.R + ":" + mM.G + ":" + mM.B + ":" + mM.A);
				}
				// Plan 69 7g3 g item 2: the tile sample of the hair dye 2863 (GetHairColor's and LegacyHairShaderData's
				// Lighting.GetColor at (int)(X + W/2) / 16, (int)((Y + H/4) / 16)), the raw hair colour (player.hairColor, the
				// delegate's input) and the position and size the sample reads. The port takes the raw vector at the same tile.
				{
					int hTx = (int)((double)p.position.X + (double)p.width * 0.5) / 16;
					int hTy = (int)(((double)p.position.Y + (double)p.height * 0.25) / 16.0);
					Microsoft.Xna.Framework.Color hb = Lighting.GetColor(hTx, hTy);
					Console.WriteLine("[draw-hairlight] player " + label
						+ " hair=" + hTx + ":" + hTy + " hairVec=" + ProbeVec(ProbeRawLight(hTx, hTy))
						+ " hairBytes=" + hb.R + ":" + hb.G + ":" + hb.B + ":" + hb.A
						+ " hairX=" + p.position.X.ToString("R", ic) + " hairY=" + p.position.Y.ToString("R", ic)
						+ " hairW=" + p.width + " hairH=" + p.height + " hairRaw=" + p.hairColor.PackedValue);
				}
				// The inputs BoringSetup reads from the player, the mount and the held item (plan 69, 7e1 part 1): the Rust port's
				// explicit input struct is parsed from this line (tools/player-sweep-status.json, examples/player_drawset_check.rs).
				Console.WriteLine("[draw-input] player " + label
					+ " direction=" + p.direction + " gravDir=" + p.gravDir.ToString("R", ic)
					+ " male=" + (p.Male ? 1 : 0) + " wearsRobe=" + (p.wearsRobe ? 1 : 0)
					+ " skinVariant=" + p.skinVariant + " hair=" + p.hair + " hairDye=" + p.hairDye + " skinDyePacked=" + p.skinDyePacked + " cMount=" + p.cMount
					+ " head=" + p.head + " body=" + p.body + " legs=" + p.legs + " handon=" + p.handon + " handoff=" + p.handoff + " waist=" + p.waist + " frozen=" + (p.frozen ? 1 : 0) + " pulley=" + (p.pulley ? 1 : 0) + " itemRot=" + BitConverter.SingleToInt32Bits(p.itemRotation) + " noUseG=" + (p.HeldItem.noUseGraphic ? 1 : 0) + " noWet=" + (p.HeldItem.noWet ? 1 : 0) + " claw=" + (p.HeldItem.type > -1 && Terraria.Item.claw[p.HeldItem.type] ? 1 : 0) + " gScale=" + BitConverter.SingleToInt32Bits(p.GetAdjustedItemScale(p.HeldItem)) + " gAlpha=" + p.HeldItem.alpha + " gWet=" + (p.wet ? 1 : 0) + " icR=" + (Terraria.Lighting.GetColor((int)((double)p.position.X + (double)p.width * 0.5) / 16, (int)(((double)p.position.Y + (double)p.height * 0.5) / 16.0))).R + " icG=" + (Terraria.Lighting.GetColor((int)((double)p.position.X + (double)p.width * 0.5) / 16, (int)(((double)p.position.Y + (double)p.height * 0.5) / 16.0))).G + " icB=" + (Terraria.Lighting.GetColor((int)((double)p.position.X + (double)p.width * 0.5) / 16, (int)(((double)p.position.Y + (double)p.height * 0.5) / 16.0))).B + " icA=" + (Terraria.Lighting.GetColor((int)((double)p.position.X + (double)p.width * 0.5) / 16, (int)(((double)p.position.Y + (double)p.height * 0.5) / 16.0))).A
					+ " back=" + p.back + " front=" + p.front + " shoe=" + p.shoe + " waist=" + p.waist + " shield=" + p.shield
					+ " neck=" + p.neck + " face=" + p.face + " balloon=" + p.balloon + " coat=" + p.coat + " backpack=" + p.backpack
					+ " tail=" + p.tail + " faceHead=" + p.faceHead + " faceFlower=" + p.faceFlower + " faceMask=" + p.faceMask
					+ " balloonFront=" + p.balloonFront + " beard=" + p.beard
					+ " mountActive=" + (p.mount.Active ? 1 : 0) + " mountType=" + (p.mount.Active ? p.mount.Type : -1)
					+ " mountPlayerOffset=" + p.HeightOffsetVisual.ToString("R", ic) + " mountXOffset=" + p.MountXOffset.ToString("R", ic)
					+ " isSitting=" + (p.sitting.isSitting ? 1 : 0) + " sittingIndex=" + p.sitting.sittingIndex
					+ " isSleeping=" + (p.sleeping.isSleeping ? 1 : 0)
					+ " heldType=" + p.lastVisualizedSelectedItem.type + " heldUseStyle=" + p.lastVisualizedSelectedItem.useStyle
					+ " heldHoldStyle=" + p.lastVisualizedSelectedItem.holdStyle + " heldFishingPole=" + p.lastVisualizedSelectedItem.fishingPole
					+ " itemAnimation=" + p.itemAnimation + " itemAnimationMax=" + p.itemAnimationMax
					+ " holdingClub=" + (GolfHelper.IsPlayerHoldingClub(p) ? 1 : 0) + " heldProj=" + p.heldProj
					+ " cHead=" + p.cHead + " cBody=" + p.cBody + " cLegs=" + p.cLegs + " cHandOn=" + p.cHandOn + " cHandOff=" + p.cHandOff
					+ " cBack=" + p.cBack + " cFront=" + p.cFront + " cShoe=" + p.cShoe + " cWaist=" + p.cWaist + " cShield=" + p.cShield
					+ " cNeck=" + p.cNeck + " cFace=" + p.cFace + " cBalloon=" + p.cBalloon + " cWings=" + p.cWings
					+ " cCarpet=" + p.cCarpet + " cBackpack=" + p.cBackpack + " cTail=" + p.cTail + " cBeard=" + p.cBeard + " cCoat=" + p.cCoat
					+ " cFaceHead=" + p.cFaceHead + " cFaceFlower=" + p.cFaceFlower + " cFaceMask=" + p.cFaceMask
					+ " cBalloonFront=" + p.cBalloonFront + " cLeinShampoo=" + p.cLeinShampoo + " cFlameWaker=" + p.cFlameWaker
					+ " cPortableStool=" + p.cPortableStool + " cFloatingTube=" + p.cFloatingTube + " cUnicornHorn=" + p.cUnicornHorn
					+ " cAngelHalo=" + p.cAngelHalo + " cWingsMirror=" + p.cWings
					+ " bodyFrameX=" + p.bodyFrame.X + " bodyFrameY=" + p.bodyFrame.Y + " bodyFrameW=" + p.bodyFrame.Width + " bodyFrameH=" + p.bodyFrame.Height
					+ " frontArmEnabled=" + (p.compositeFrontArm.enabled ? 1 : 0) + " frontArmStretch=" + (int)p.compositeFrontArm.stretch
					+ " frontArmRotation=" + p.compositeFrontArm.rotation.ToString("R", ic)
					+ " backArmEnabled=" + (p.compositeBackArm.enabled ? 1 : 0) + " backArmStretch=" + (int)p.compositeBackArm.stretch
					+ " backArmRotation=" + p.compositeBackArm.rotation.ToString("R", ic)
					// Plan 69 (7e1 part 2b): the colour inputs. The sample tiles use BoringSetup's own expressions (the eyes, body and
					// legs ones divide the double by 16.0; the armour ones divide the int cast by 16); the light vectors are the engine's.
					+ " globalBrightness=" + Lighting.GlobalBrightness.ToString("R", ic)
					+ " eyeColor=" + p.eyeColor.PackedValue + " skinColor=" + p.skinColor.PackedValue + " shirtColor=" + p.shirtColor.PackedValue
					+ " underShirtColor=" + p.underShirtColor.PackedValue + " pantsColor=" + p.pantsColor.PackedValue + " shoeColor=" + p.shoeColor.PackedValue
					+ " hairColorIn=" + p.GetHairColor().PackedValue
					+ " immune=" + (p.immune ? 1 : 0) + " immuneAlpha=" + p.immuneAlpha + " shimmerTransparency=" + p.shimmerTransparency.ToString("R", ic)
					+ " mouseTextColor=" + Main.mouseTextColor + " ghostFade=" + p.ghostFade.ToString("R", ic)
					+ " isDisplayDoll=" + (p.isDisplayDollOrInanimate ? 1 : 0) + " isFullbright=" + (p.isFullbright ? 1 : 0) + " isHatRackDoll=" + (p.isHatRackDoll ? 1 : 0)
					+ " sampleX=" + ((int)((double)ds.Position.X + (double)p.width * 0.5) / 16)
					+ " sampleEyeY=" + ((int)(((double)ds.Position.Y + (double)p.height * 0.25) / 16.0))
					+ " sampleBodyY=" + ((int)(((double)ds.Position.Y + (double)p.height * 0.5) / 16.0))
					+ " sampleLegsY=" + ((int)(((double)ds.Position.Y + (double)p.height * 0.75) / 16.0))
					+ " sampleArmorHeadY=" + ((int)((double)ds.Position.Y + (double)p.height * 0.25) / 16)
					+ " sampleArmorBodyY=" + ((int)((double)ds.Position.Y + (double)p.height * 0.5) / 16)
					+ " sampleArmorLegsY=" + ((int)((double)ds.Position.Y + (double)p.height * 0.75) / 16)
					+ " lightEye=" + ProbeVec(ProbeRawLight((int)((double)ds.Position.X + (double)p.width * 0.5) / 16, (int)(((double)ds.Position.Y + (double)p.height * 0.25) / 16.0)))
					+ " lightBody=" + ProbeVec(ProbeRawLight((int)((double)ds.Position.X + (double)p.width * 0.5) / 16, (int)(((double)ds.Position.Y + (double)p.height * 0.5) / 16.0)))
					+ " lightLegs=" + ProbeVec(ProbeRawLight((int)((double)ds.Position.X + (double)p.width * 0.5) / 16, (int)(((double)ds.Position.Y + (double)p.height * 0.75) / 16.0)))
					+ " lightArmorHead=" + ProbeVec(ProbeRawLight((int)((double)ds.Position.X + (double)p.width * 0.5) / 16, (int)((double)ds.Position.Y + (double)p.height * 0.25) / 16))
					+ " lightArmorBody=" + ProbeVec(ProbeRawLight((int)((double)ds.Position.X + (double)p.width * 0.5) / 16, (int)((double)ds.Position.Y + (double)p.height * 0.5) / 16))
					+ " lightArmorLegs=" + ProbeVec(ProbeRawLight((int)((double)ds.Position.X + (double)p.width * 0.5) / 16, (int)((double)ds.Position.Y + (double)p.height * 0.75) / 16))
					// Plan 69 (7e1 part 2b): the size, position and sitting, sleeping and item inputs of the front section, the
					// flags that hide the player, and the held item's yoyo and kite sets (the wolf and velociraptor offsets read them).
					+ " width=" + p.width + " height=" + p.height
					+ " playerX=" + p.position.X.ToString("R", ic) + " playerY=" + p.position.Y.ToString("R", ic)
					+ " centerX=" + p.Center.X.ToString("R", ic) + " centerY=" + p.Center.Y.ToString("R", ic)
					+ " itemLocationX=" + p.itemLocation.X.ToString("R", ic) + " itemLocationY=" + p.itemLocation.Y.ToString("R", ic)
					+ " offsetForSeatX=" + p.sitting.offsetForSeat.X.ToString("R", ic) + " offsetForSeatY=" + p.sitting.offsetForSeat.Y.ToString("R", ic)
					+ " sleepingIndex=" + p.sleeping.sleepingIndex
					+ " visualBedX=" + p.sleeping.visualOffsetOfBedBase.X.ToString("R", ic) + " visualBedY=" + p.sleeping.visualOffsetOfBedBase.Y.ToString("R", ic)
					+ " heldIsYoyo=" + (ds.heldItem != null && ds.heldItem.type > 0 && ItemID.Sets.Yoyo[ds.heldItem.type] ? 1 : 0)
					+ " heldIsKite=" + (ds.heldItem != null && ds.heldItem.type > 0 && ItemID.Sets.IsAKite[ds.heldItem.type] ? 1 : 0)
					+ " socialGhost=" + (p.socialGhost ? 1 : 0) + " socialIgnoreLight=" + (p.socialIgnoreLight ? 1 : 0)
					+ " opacityForAnimation=" + p.opacityForAnimation.ToString("R", ic)
					+ " shroomiteStealth=" + (p.shroomiteStealth ? 1 : 0) + " setVortex=" + (p.setVortex ? 1 : 0)
					// HeldItem (inventory[selectedItem]): the velociraptor's ApplyItemPositionOffsetFromMount reads this item, not
					// lastVisualizedSelectedItem (the fields above).
					+ " holdType=" + p.HeldItem.type + " holdUseStyle=" + p.HeldItem.useStyle + " holdHoldStyle=" + p.HeldItem.holdStyle
					+ " holdFishingPole=" + p.HeldItem.fishingPole
					+ " holdIsYoyo=" + (p.HeldItem.type > 0 && ItemID.Sets.Yoyo[p.HeldItem.type] ? 1 : 0)
					+ " holdIsKite=" + (p.HeldItem.type > 0 && ItemID.Sets.IsAKite[p.HeldItem.type] ? 1 : 0));
				Console.WriteLine("[draw-set] player " + label
					+ " pos=" + ds.Position.X.ToString("R", ic) + "," + ds.Position.Y.ToString("R", ic)
					+ " rot=" + ds.rotation.ToString("R", ic) + " shadow=" + ds.shadow.ToString("R", ic)
					+ " skinVar=" + ds.skinVar + " weaponDrawOrder=" + (int)ds.weaponDrawOrder
					+ " missingHand=" + (ds.missingHand ? 1 : 0) + " missingArm=" + (ds.missingArm ? 1 : 0)
					+ " armorAdjust=" + ds.armorAdjust + " torsoOffset=" + ds.torsoOffset.ToString("R", ic)
					+ " fullHair=" + (ds.fullHair ? 1 : 0) + " hatHair=" + (ds.hatHair ? 1 : 0) + " hideHair=" + (ds.hideHair ? 1 : 0)
					+ " backHairDraw=" + (ds.backHairDraw ? 1 : 0) + " drawsBackHairWithoutHeadgear=" + (ds.drawsBackHairWithoutHeadgear ? 1 : 0)
					+ " hairDye=" + ds.hairDyePacked + " skinDye=" + ds.skinDyePacked
					+ " isSitting=" + (ds.isSitting ? 1 : 0) + " sittingIndex=" + ds.sittingIndex + " isSleeping=" + (ds.isSleeping ? 1 : 0)
					+ " seatY=" + ds.seatYOffset.ToString("R", ic) + " mountOffSet=" + ds.mountOffSet.ToString("R", ic)
					+ " cHead=" + ds.cHead + " cBody=" + ds.cBody + " cLegs=" + ds.cLegs + " cHandOn=" + ds.cHandOn + " cHandOff=" + ds.cHandOff
					+ " cBack=" + ds.cBack + " cFront=" + ds.cFront + " cShoe=" + ds.cShoe + " cWaist=" + ds.cWaist + " cShield=" + ds.cShield
					+ " cNeck=" + ds.cNeck + " cFace=" + ds.cFace + " cBalloon=" + ds.cBalloon + " cWings=" + ds.cWings
					+ " cCarpet=" + ds.cCarpet + " cBackpack=" + ds.cBackpack + " cTail=" + ds.cTail + " cBeard=" + ds.cBeard + " cCoat=" + ds.cCoat
					+ " cFaceHead=" + ds.cFaceHead + " cFaceFlower=" + ds.cFaceFlower + " cFaceMask=" + ds.cFaceMask
					+ " cBalloonFront=" + ds.cBalloonFront + " cLeinShampoo=" + ds.cLeinShampoo
					+ " usesCompositeTorso=" + (ds.usesCompositeTorso ? 1 : 0) + " usesCompositeFrontHandAcc=" + (ds.usesCompositeFrontHandAcc ? 1 : 0)
					+ " usesCompositeBackHandAcc=" + (ds.usesCompositeBackHandAcc ? 1 : 0) + " hidesTopSkin=" + (ds.hidesTopSkin ? 1 : 0)
					+ " hidesBottomSkin=" + (ds.hidesBottomSkin ? 1 : 0)
					+ " drawFrontAccInNeckAccLayer=" + (ds.drawFrontAccInNeckAccLayer ? 1 : 0)
					+ " mountHandlesHeadDraw=" + (ds.mountHandlesHeadDraw ? 1 : 0)
					+ " colorHair=" + ds.colorHair.PackedValue + " colorBodySkin=" + ds.colorBodySkin.PackedValue
					+ " colorArmorHead=" + ds.colorArmorHead.PackedValue + " colorArmorBody=" + ds.colorArmorBody.PackedValue
					+ " colorArmorLegs=" + ds.colorArmorLegs.PackedValue + " colorMount=" + ds.colorMount.PackedValue
					+ " heldType=" + (ds.heldItem == null ? -1 : ds.heldItem.type)
					+ " rand=" + seed);
				// Composite data (plan 69, 7e1 part 2): the frames, shoulder offsets and arm rotations of CreateCompositeData.
				Console.WriteLine("[draw-comp] player " + label
					+ " compShoulderOverFrontArm=" + (ds.compShoulderOverFrontArm ? 1 : 0) + " hideCompositeShoulders=" + (ds.hideCompositeShoulders ? 1 : 0)
					+ " frontShoulderOffset=" + ds.frontShoulderOffset.X.ToString("R", ic) + "," + ds.frontShoulderOffset.Y.ToString("R", ic)
					+ " backShoulderOffset=" + ds.backShoulderOffset.X.ToString("R", ic) + "," + ds.backShoulderOffset.Y.ToString("R", ic)
					+ " compositeFrontArmRotation=" + ds.compositeFrontArmRotation.ToString("R", ic)
					+ " compositeBackArmRotation=" + ds.compositeBackArmRotation.ToString("R", ic)
					+ " compBackShoulderFrame=" + RectText(ds.compBackShoulderFrame) + " compFrontShoulderFrame=" + RectText(ds.compFrontShoulderFrame)
					+ " compBackArmFrame=" + RectText(ds.compBackArmFrame) + " compFrontArmFrame=" + RectText(ds.compFrontArmFrame)
					+ " compTorsoFrame=" + RectText(ds.compTorsoFrame));
				// Plan 69 (7e1 part 2b): the colours that are not in [draw-set] (the six colour fields there: colorHair, colorBodySkin,
				// colorArmorHead/Body/Legs, colorMount).
				Console.WriteLine("[draw-color] player " + label
					+ " colorHead=" + ds.colorHead.PackedValue + " colorEyeWhites=" + ds.colorEyeWhites.PackedValue + " colorEyes=" + ds.colorEyes.PackedValue
					+ " colorLegs=" + ds.colorLegs.PackedValue + " colorShirt=" + ds.colorShirt.PackedValue + " colorUnderShirt=" + ds.colorUnderShirt.PackedValue
					+ " colorPants=" + ds.colorPants.PackedValue + " colorShoes=" + ds.colorShoes.PackedValue
					+ " floatingTubeColor=" + ds.floatingTubeColor.PackedValue + " colorDisplayDollSkin=" + ds.colorDisplayDollSkin.PackedValue);
				// Plan 69 (7e1 part 2b): the item location (the wolf and velociraptor offsets), the bed rotation origin, the flags
				// that hide the player (the mounts) and the stealth they set.
				Console.WriteLine("[draw-loc] player " + label
					+ " itemLocation=" + ds.ItemLocation.X.ToString("R", ic) + "," + ds.ItemLocation.Y.ToString("R", ic)
					+ " rotationOrigin=" + ds.rotationOrigin.X.ToString("R", ic) + "," + ds.rotationOrigin.Y.ToString("R", ic)
					+ " hideEntirePlayer=" + (ds.hideEntirePlayer ? 1 : 0)
					+ " hideEntirePlayerExceptHelmetsAndFaceAccessories=" + (ds.hideEntirePlayerExceptHelmetsAndFaceAccessories ? 1 : 0)
					+ " stealth=" + ds.stealth.ToString("R", ic)
					+ " selectedDrawnProjectile=" + (ds.SelectedDrawnProjectile != null ? 1 : 0)
					// The float bits of the values that can be a negative zero (the printed text of -0 is not reliable here).
					+ " itemLocationBits=" + FloatBitsPair(ds.ItemLocation.X, ds.ItemLocation.Y)
					+ " rotationOriginBits=" + FloatBitsPair(ds.rotationOrigin.X, ds.rotationOrigin.Y)
					+ " frontShoulderOffsetBits=" + FloatBitsPair(ds.frontShoulderOffset.X, ds.frontShoulderOffset.Y)
					+ " backShoulderOffsetBits=" + FloatBitsPair(ds.backShoulderOffset.X, ds.backShoulderOffset.Y));
				// Plan 69 (7e3): the body layers' inputs that the lines above do not print: the leg frame and the body and leg
				// positions and rotations (drawPlayer), invis, the effect and the vectors (BoringSetup 1700-1760), and the body,
				// arm and leg glows (BoringSetup 460-811). Floats as IEEE bits.
				Console.WriteLine("[draw-body] player " + label
					+ " legFrame=" + RectText(p.legFrame) + " bodyFrame=" + RectText(p.bodyFrame)
					+ " bodyPositionBits=" + FloatBitsPair(p.bodyPosition.X, p.bodyPosition.Y)
					+ " legPositionBits=" + FloatBitsPair(p.legPosition.X, p.legPosition.Y)
					+ " bodyRotationBits=" + BitConverter.SingleToInt32Bits(p.bodyRotation).ToString("x8", ic)
					+ " legRotationBits=" + BitConverter.SingleToInt32Bits(p.legRotation).ToString("x8", ic)
					+ " invis=" + (p.invis ? 1 : 0)
					+ " playerEffect=" + (int)ds.playerEffect
					+ " bodyVectBits=" + FloatBitsPair(ds.bodyVect.X, ds.bodyVect.Y)
					+ " legVectBits=" + FloatBitsPair(ds.legVect.X, ds.legVect.Y)
					+ " bodyGlowMask=" + ds.bodyGlowMask + " armGlowMask=" + ds.armGlowMask + " legsGlowMask=" + ds.legsGlowMask
					+ " bodyGlowColor=" + ds.bodyGlowColor.PackedValue + " armGlowColor=" + ds.armGlowColor.PackedValue
					+ " legsGlowColor=" + ds.legsGlowColor.PackedValue
					+ " hasFloatingTube=" + (p.hasFloatingTube ? 1 : 0) + " drawFloatingTube=" + (ds.drawFloatingTube ? 1 : 0)
					+ " drawingFootball=" + (p.drawingFootball ? 1 : 0) + " miscCounter=" + p.miscCounter + " wings=" + p.wings + " wingFrame=" + p.wingFrame + " wingsAlways=" + (p.ShouldDrawWingsThatAreAlwaysAnimated() ? 1 : 0) + " grap0=" + p.grappling[0] + " velXBits=" + BitConverter.SingleToInt32Bits(p.velocity.X) + " velYBits=" + BitConverter.SingleToInt32Bits(p.velocity.Y) + " back=" + p.back + " backpack=" + p.backpack + " tail=" + p.tail + " front=" + p.front + " heldType=" + p.inventory[p.selectedItem].type + " balloon=" + p.balloon + " balloonFront=" + p.balloonFront + " shieldId=" + p.shield + " shieldRaised=" + (p.shieldRaised ? 1 : 0) + " parry=" + p.shieldParryTimeLeft + " solarShields=" + p.solarShields + " solarX=" + BitConverter.SingleToInt32Bits(p.solarShieldPos[0].X) + " solarY=" + BitConverter.SingleToInt32Bits(p.solarShieldPos[0].Y) + " cart=" + (p.mount.Cart ? 1 : 0) + " frozen=" + (p.frozen ? 1 : 0) + " pulley=" + (p.pulley ? 1 : 0) + " itemRot=" + BitConverter.SingleToInt32Bits(p.itemRotation) + " noUseG=" + (p.HeldItem.noUseGraphic ? 1 : 0) + " noWet=" + (p.HeldItem.noWet ? 1 : 0) + " claw=" + (p.HeldItem.type > -1 && Terraria.Item.claw[p.HeldItem.type] ? 1 : 0) + " gScale=" + BitConverter.SingleToInt32Bits(p.GetAdjustedItemScale(p.HeldItem)) + " gAlpha=" + p.HeldItem.alpha + " gWet=" + (p.wet ? 1 : 0) + " icR=" + (Terraria.Lighting.GetColor((int)((double)p.position.X + (double)p.width * 0.5) / 16, (int)(((double)p.position.Y + (double)p.height * 0.5) / 16.0))).R + " icG=" + (Terraria.Lighting.GetColor((int)((double)p.position.X + (double)p.width * 0.5) / 16, (int)(((double)p.position.Y + (double)p.height * 0.5) / 16.0))).G + " icB=" + (Terraria.Lighting.GetColor((int)((double)p.position.X + (double)p.width * 0.5) / 16, (int)(((double)p.position.Y + (double)p.height * 0.5) / 16.0))).B + " icA=" + (Terraria.Lighting.GetColor((int)((double)p.position.X + (double)p.width * 0.5) / 16, (int)(((double)p.position.Y + (double)p.height * 0.5) / 16.0))).A + " own902=" + p.ownedProjectileCounts[902] + " mountActive=" + (p.mount.Active ? 1 : 0) + " turtle=" + (p.turtleArmor ? 1 : 0) + " dead=" + (p.dead ? 1 : 0)
					+ " legsOffsetBits=" + FloatBitsPair(ds.legsOffset.X, ds.legsOffset.Y)
					+ " randSeed=" + seed
					+ " headPositionBits=" + FloatBitsPair(p.headPosition.X, p.headPosition.Y)
					+ " globalTimeBits=" + BitConverter.SingleToInt32Bits(Terraria.Main.GlobalTimeWrappedHourly)
					+ " timeForVisualEffectsBits=" + BitConverter.DoubleToInt64Bits(Terraria.Main.timeForVisualEffects)
					+ " stealthBits=" + BitConverter.SingleToInt32Bits(ds.stealth) + " hideEntire=" + (ds.hideEntirePlayer ? 1 : 0) + " hideExcept=" + (ds.hideEntirePlayerExceptHelmetsAndFaceAccessories ? 1 : 0)
					+ " tvStatLife=" + p.statLife + " tvStatLifeMax=" + p.statLifeMax2 + " tvWet=" + (p.wet ? 1 : 0)
					+ " tvZoneCorrupt=" + (p.ZoneCorrupt ? 1 : 0) + " tvZoneCrimson=" + (p.ZoneCrimson ? 1 : 0) + " tvZoneGraveyard=" + (p.ZoneGraveyard ? 1 : 0)
					+ " tvTownNpcs=" + p.townNPCs + " tvAnyDanger=" + (Terraria.NPC.AnyDanger() ? 1 : 0)
					+ " tvLanternUp=" + (Terraria.GameContent.Events.LanternNight.LanternsUp ? 1 : 0) + " tvPartyUp=" + (Terraria.GameContent.Events.BirthdayParty.PartyIsUp ? 1 : 0)
					+ " faceMask=" + p.faceMask + " faceFlower=" + p.faceFlower + " neck=" + p.neck + " hasUnicornHorn=" + (p.hasUnicornHorn ? 1 : 0) + " hasAngelHalo=" + (p.hasAngelHalo ? 1 : 0)
					+ " itemFlamePosBits=" + string.Join(",", new int[] {BitConverter.SingleToInt32Bits(p.itemFlamePos[0].X), BitConverter.SingleToInt32Bits(p.itemFlamePos[0].Y), BitConverter.SingleToInt32Bits(p.itemFlamePos[1].X), BitConverter.SingleToInt32Bits(p.itemFlamePos[1].Y), BitConverter.SingleToInt32Bits(p.itemFlamePos[2].X), BitConverter.SingleToInt32Bits(p.itemFlamePos[2].Y), BitConverter.SingleToInt32Bits(p.itemFlamePos[3].X), BitConverter.SingleToInt32Bits(p.itemFlamePos[3].Y), BitConverter.SingleToInt32Bits(p.itemFlamePos[4].X), BitConverter.SingleToInt32Bits(p.itemFlamePos[4].Y), BitConverter.SingleToInt32Bits(p.itemFlamePos[5].X), BitConverter.SingleToInt32Bits(p.itemFlamePos[5].Y), BitConverter.SingleToInt32Bits(p.itemFlamePos[6].X), BitConverter.SingleToInt32Bits(p.itemFlamePos[6].Y)})
					+ " advShadowCount=" + p.availableAdvancedShadowsCount + " advShadowPosBits=" + string.Join(",", new int[] {(p.availableAdvancedShadowsCount > 0 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(0).Position.X) : 0), (p.availableAdvancedShadowsCount > 0 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(0).Position.Y) : 0), (p.availableAdvancedShadowsCount > 1 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(1).Position.X) : 0), (p.availableAdvancedShadowsCount > 1 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(1).Position.Y) : 0), (p.availableAdvancedShadowsCount > 2 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(2).Position.X) : 0), (p.availableAdvancedShadowsCount > 2 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(2).Position.Y) : 0), (p.availableAdvancedShadowsCount > 3 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(3).Position.X) : 0), (p.availableAdvancedShadowsCount > 3 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(3).Position.Y) : 0), (p.availableAdvancedShadowsCount > 4 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(4).Position.X) : 0), (p.availableAdvancedShadowsCount > 4 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(4).Position.Y) : 0), (p.availableAdvancedShadowsCount > 5 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(5).Position.X) : 0), (p.availableAdvancedShadowsCount > 5 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(5).Position.Y) : 0), (p.availableAdvancedShadowsCount > 6 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(6).Position.X) : 0), (p.availableAdvancedShadowsCount > 6 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(6).Position.Y) : 0), (p.availableAdvancedShadowsCount > 7 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(7).Position.X) : 0), (p.availableAdvancedShadowsCount > 7 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(7).Position.Y) : 0), (p.availableAdvancedShadowsCount > 8 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(8).Position.X) : 0), (p.availableAdvancedShadowsCount > 8 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(8).Position.Y) : 0), (p.availableAdvancedShadowsCount > 9 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(9).Position.X) : 0), (p.availableAdvancedShadowsCount > 9 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(9).Position.Y) : 0), (p.availableAdvancedShadowsCount > 10 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(10).Position.X) : 0), (p.availableAdvancedShadowsCount > 10 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(10).Position.Y) : 0), (p.availableAdvancedShadowsCount > 11 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(11).Position.X) : 0), (p.availableAdvancedShadowsCount > 11 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(11).Position.Y) : 0), (p.availableAdvancedShadowsCount > 12 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(12).Position.X) : 0), (p.availableAdvancedShadowsCount > 12 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(12).Position.Y) : 0), (p.availableAdvancedShadowsCount > 13 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(13).Position.X) : 0), (p.availableAdvancedShadowsCount > 13 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(13).Position.Y) : 0), (p.availableAdvancedShadowsCount > 14 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(14).Position.X) : 0), (p.availableAdvancedShadowsCount > 14 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(14).Position.Y) : 0), (p.availableAdvancedShadowsCount > 15 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(15).Position.X) : 0), (p.availableAdvancedShadowsCount > 15 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(15).Position.Y) : 0), (p.availableAdvancedShadowsCount > 16 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(16).Position.X) : 0), (p.availableAdvancedShadowsCount > 16 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(16).Position.Y) : 0), (p.availableAdvancedShadowsCount > 17 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(17).Position.X) : 0), (p.availableAdvancedShadowsCount > 17 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(17).Position.Y) : 0), (p.availableAdvancedShadowsCount > 18 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(18).Position.X) : 0), (p.availableAdvancedShadowsCount > 18 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(18).Position.Y) : 0), (p.availableAdvancedShadowsCount > 19 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(19).Position.X) : 0), (p.availableAdvancedShadowsCount > 19 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(19).Position.Y) : 0), (p.availableAdvancedShadowsCount > 20 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(20).Position.X) : 0), (p.availableAdvancedShadowsCount > 20 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(20).Position.Y) : 0), (p.availableAdvancedShadowsCount > 21 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(21).Position.X) : 0), (p.availableAdvancedShadowsCount > 21 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(21).Position.Y) : 0), (p.availableAdvancedShadowsCount > 22 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(22).Position.X) : 0), (p.availableAdvancedShadowsCount > 22 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(22).Position.Y) : 0), (p.availableAdvancedShadowsCount > 23 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(23).Position.X) : 0), (p.availableAdvancedShadowsCount > 23 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(23).Position.Y) : 0), (p.availableAdvancedShadowsCount > 24 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(24).Position.X) : 0), (p.availableAdvancedShadowsCount > 24 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(24).Position.Y) : 0), (p.availableAdvancedShadowsCount > 25 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(25).Position.X) : 0), (p.availableAdvancedShadowsCount > 25 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(25).Position.Y) : 0), (p.availableAdvancedShadowsCount > 26 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(26).Position.X) : 0), (p.availableAdvancedShadowsCount > 26 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(26).Position.Y) : 0), (p.availableAdvancedShadowsCount > 27 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(27).Position.X) : 0), (p.availableAdvancedShadowsCount > 27 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(27).Position.Y) : 0), (p.availableAdvancedShadowsCount > 28 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(28).Position.X) : 0), (p.availableAdvancedShadowsCount > 28 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(28).Position.Y) : 0), (p.availableAdvancedShadowsCount > 29 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(29).Position.X) : 0), (p.availableAdvancedShadowsCount > 29 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(29).Position.Y) : 0), (p.availableAdvancedShadowsCount > 30 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(30).Position.X) : 0), (p.availableAdvancedShadowsCount > 30 ? BitConverter.SingleToInt32Bits(p.GetAdvancedShadow(30).Position.Y) : 0)})
					+ " cHead=" + p.cHead + " cFace=" + p.cFace + " cFaceHead=" + p.cFaceHead + " cFaceMask=" + p.cFaceMask + " cFaceFlower=" + p.cFaceFlower
					+ " cNeck=" + p.cNeck + " cUnicornHorn=" + p.cUnicornHorn + " cAngelHalo=" + p.cAngelHalo
					+ " windBits=" + BitConverter.SingleToInt32Bits(Terraria.Main.windSpeedCurrent)
					+ " playerPosBits0=" + BitConverter.SingleToInt32Bits(p.position.X) + " playerPosBits1=" + BitConverter.SingleToInt32Bits(p.position.Y)
					+ " headRotationBits=" + BitConverter.SingleToInt32Bits(p.headRotation).ToString("x8", ic)
					+ " eyeFrame=" + p.eyeHelper.EyeFrameToShow
					+ " yoraiz0rDarkness=" + (p.yoraiz0rDarkness ? 1 : 0)
					+ " effHead0Type=" + (p.GetEffectiveArmor(0) != null ? p.GetEffectiveArmor(0).type : 0)
					+ " effHead0Stack=" + (p.GetEffectiveArmor(0) != null ? p.GetEffectiveArmor(0).stack : 0)
					+ " effHead10Type=" + (p.GetEffectiveArmor(10) != null ? p.GetEffectiveArmor(10).type : 0)
					+ " effHead10Stack=" + (p.GetEffectiveArmor(10) != null ? p.GetEffectiveArmor(10).stack : 0)
					+ " babyBird=" + (p.babyBird ? 1 : 0)
					+ " rabbitOrderFrame=" + p.rabbitOrderFrame.DisplayFrame
					+ " mountFrame=" + (p.mount.Active ? p.mount.Frame : 0)
					+ " displayDoll=" + (p.isDisplayDollOrInanimate ? 1 : 0));
			}
			catch (Exception e)
			{
				throws++;
				Console.WriteLine("[sweep-throw] player " + label + " boring " + e.GetType().Name + " at " + FirstFrames(e));
				continue;
			}
			Console.WriteLine("[draw-state] player " + label
				+ " skinVariant=" + p.skinVariant + " hair=" + p.hair + " head=" + p.head + " body=" + p.body + " legs=" + p.legs
				+ " direction=" + p.direction + " mount=" + (p.mount.Active ? p.mount.Type : -1)
				+ " heldType=" + p.HeldItem.type + " selectedItem=" + p.selectedItem
				+ " wings=" + p.wings + " balloon=" + p.balloon + " hairDye=" + p.hairDye
				+ " hairColor=" + p.hairColor.PackedValue + " skinColor=" + p.skinColor.PackedValue
				+ " rand=" + seed);
			DrawRecorder.Mark("player " + label);
			spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
			try
			{
				if (Environment.GetEnvironmentVariable("PLAYER_SWEEP_TRACE") != null) TracePlayerDraw(p, pos, origin);
				else PlayerRenderer.DrawPlayer(Camera, p, pos, 0f, origin, 0f, 1f);
				drawn++;
			}
			catch (Exception e)
			{
				throws++;
				Console.WriteLine("[sweep-throw] player " + label + " draw " + e.GetType().Name + " at " + FirstFrames(e));
			}
			spriteBatch.End();
			// Plan 69 (7e8-s3): the shampoo layer 07's dust. The layer runs alone on a fresh stream seeded as the state (the layers before
			// it draw none), with Main.dust cleared, and its DustCache is read here; the draw's own stream and dust are left as they were.
			ProbeShampooDust(p, pos, origin, seed, label);
			// Plan 69 (7e4-g): the head-only draw (LegacyPlayerRenderer.DrawPlayerHead without its outlines): PlayerDrawHeadSet.BoringSetup,
			// then PlayerDrawHeadLayers 00-08 with each layer's entries attributed to HeadOnly_<layer>, then the quads drawn in list order
			// (DrawPlayer_RenderAllLayers without its pixel shader step: Main.pixelShader is null headless). Mark line: "headonly <label>".
			DrawRecorder.Mark("headonly " + label + " hmo=" + p.HeightMapOffset + " hairU=" + p.GetHairColor(false).PackedValue + " skin=" + p.skinColor.PackedValue + " eye=" + p.eyeColor.PackedValue + " hpx=" + BitConverter.SingleToInt32Bits(p.headPosition.X) + " hpy=" + BitConverter.SingleToInt32Bits(p.headPosition.Y) + " hrot=" + BitConverter.SingleToInt32Bits(p.headRotation));
			spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
			try
			{
				var hl = new List<DrawData>();
				PlayerDrawHeadSet hs = default;
				hs.BoringSetup(p, hl, new List<int>(), new List<int>(), pos.X, pos.Y, 1f, 1f);
				int hs0;
				hs0 = DrawRecorder.LayerStart(hl); PlayerDrawHeadLayers.DrawPlayer_00_BackHelmet(ref hs); DrawRecorder.LayerEnd("HeadOnly_00_BackHelmet", hl, hs0);
				hs0 = DrawRecorder.LayerStart(hl); PlayerDrawHeadLayers.DrawPlayer_01_FaceSkin(ref hs); DrawRecorder.LayerEnd("HeadOnly_01_FaceSkin", hl, hs0);
				hs0 = DrawRecorder.LayerStart(hl); PlayerDrawHeadLayers.DrawPlayer_02_DrawArmorWithFullHair(ref hs); DrawRecorder.LayerEnd("HeadOnly_02_ArmorFullHair", hl, hs0);
				hs0 = DrawRecorder.LayerStart(hl); PlayerDrawHeadLayers.DrawPlayer_03_HelmetHair(ref hs); DrawRecorder.LayerEnd("HeadOnly_03_HelmetHair", hl, hs0);
				hs0 = DrawRecorder.LayerStart(hl); PlayerDrawHeadLayers.DrawPlayer_04_HatsWithFullHair(ref hs); DrawRecorder.LayerEnd("HeadOnly_04_HatsFullHair", hl, hs0);
				hs0 = DrawRecorder.LayerStart(hl); PlayerDrawHeadLayers.DrawPlayer_05_TallHats(ref hs); DrawRecorder.LayerEnd("HeadOnly_05_TallHats", hl, hs0);
				hs0 = DrawRecorder.LayerStart(hl); PlayerDrawHeadLayers.DrawPlayer_06_NormalHats(ref hs); DrawRecorder.LayerEnd("HeadOnly_06_NormalHats", hl, hs0);
				hs0 = DrawRecorder.LayerStart(hl); PlayerDrawHeadLayers.DrawPlayer_07_JustHair(ref hs); DrawRecorder.LayerEnd("HeadOnly_07_JustHair", hl, hs0);
				hs0 = DrawRecorder.LayerStart(hl); PlayerDrawHeadLayers.DrawPlayer_08_FaceAcc(ref hs); DrawRecorder.LayerEnd("HeadOnly_08_FaceAcc", hl, hs0);
				for (int hi = 0; hi < hl.Count; hi++)
				{
					DrawData hcdd = hl[hi];
					if (!hcdd.sourceRect.HasValue) hcdd.sourceRect = hcdd.texture.Frame();
					PlayerDrawHelper.SetShaderForData(p, hs.cHead, ref hcdd);
					if (hcdd.texture != null) hcdd.Draw(spriteBatch);
				}
			}
			catch (Exception e)
			{
				Console.WriteLine("[sweep-throw] headonly " + label + " " + e.GetType().Name + " at " + FirstFrames(e));
			}
			spriteBatch.End();
		}
		Console.WriteLine("[sweep] player states drawn=" + drawn + " throws=" + throws);
	}

	// Plan 69 (7f1a, BG_SWEEP_ALL=1): vanilla's background state, ticked by vanilla's own code, one [bg-state] line per tick.
	// States: four times of day (dawn: dayTime, time 0; noon: 27000; dusk: 50400; midnight: night, time 16200); five camera
	// depths (the screen's top at tile rows 20 space, 150 surface, 200 underground, 300 cavern, maxTilesY - 120 underworld;
	// worldSurface 150 and rockLayer 230 fixed); three camera columns (tiles 150, 320, 600, against treeX 250/400/550 and
	// caveBackX 200/400/600/800, fixed); ten zone sets (forest, desert, snow, jungle, corruption, crimson, hallow, beach,
	// glowshroom, underground desert: the zone flags and tile counts of Main.PlayerSceneMetrics, the counts with a private
	// setter through their backing fields). 600 states, 40 ticks each. Per state: the forest sets reset (WorldGen.setBG 0, 10,
	// 11, 12 to style 0), jungleBG and hallowBG 0, the style and transition fields at vanilla's start (bgStyle 0, bgDelay 0,
	// instantBGTransitionCounter 2, the underground style 0), the alpha layers 0, ColorOfTheSkies (90, 120, 200), and
	// Main.rand seeded 20261209 + state. Each tick in vanilla's order: DoUpdate_AnimateBackgrounds, then the sky's background
	// (DrawBG in the Begin/End its caller uses, Main.cs 63473) and DrawBackground (the underground style pick and layers).
	// DRAW_RECORD is not set: the state is the record, and the surface draws would fill a disk. Each line: the state's
	// label, the tick, the time of day, depth, zone set and column, Main.GetPreferredBGStyleForPlayer, then the fields of
	// BgFields (`missing` if vanilla has no such field).
	private static readonly string[] BgFields =
	{
		"bgStyle", "bgDelay", "instantBGTransitionCounter", "backgroundLayerTransitionSpeed", "undergroundBackground",
		"oldUndergroundBackground", "ugBackTransition", "bgAlphaFrontLayer", "bgAlphaFarBackLayer", "bgTopY", "bgStartX",
		"bgStartY", "bgScale", "bgParallax", "bgWidthScaled", "bgScroll", "treeMntBGSet1", "treeMntBGSet2", "treeMntBGSet3",
		"treeMntBGSet4", "_drawBackground_backTexture", "_drawBackground_oldBackTexture", "ColorOfTheSkies",
		"ColorOfSurfaceBackgroundsModified", "ColorOfSurfaceBackgroundsBase",
		// Plan 69 (7f1b-geo-layers): the layers' own state, as DrawBackground leaves it.
		"bgLoops", "bgLoopsY", "hellBlackBoxBottom",
	};

	private static int bgThrowCount;
	private static readonly HashSet<string> bgThrowSeen = new HashSet<string>();
	private static readonly FieldInfo BgBeginCalled = typeof(SpriteBatch).GetField("beginCalled", BindingFlags.NonPublic | BindingFlags.Instance);

	// FNA's SpriteBatch keeps its Begin/End state in `beginCalled`; End of a closed batch throws.
	private void BgEndIfOpen()
	{
		if (BgBeginCalled != null && (bool)BgBeginCalled.GetValue(spriteBatch)) spriteBatch.End();
	}

	// Plan 69 (7f2): the world header rows of .wld files as vanilla's loader reads them (WorldFile.LoadFileFormatHeader and
	// LoadHeader, which runs LoadWorldFlags with the setBG calls). Prints `[header] <file> <key>=<value>` lines for the Rust
	// check (trs_world/examples/header_check.rs). HEADER_DUMP names the files, separated by ';'. Nothing else is set up.
	// Plan 69 (7g3 a, DYE_DUMP=<path>): the armour and hair dye registries as DyeInitializer.Load binds them. One line per
	// registry index (the packed local shader id, GameShaders.*.GetShaderIdFromItemId): the item id, the shader class, the
	// pass, the colours, saturation, opacity and image path, read from the private fields. Floats as bit patterns. Read-only.
	private void ProbeDyeDump()
	{
		string path = Environment.GetEnvironmentVariable("DYE_DUMP");
		Main.PixelShaderRef = Main.Assets.Request<Effect>("PixelShader", (AssetRequestMode)1);
		try { DyeInitializer.Load(); Console.WriteLine("[dye-dump] DyeInitializer done"); }
		catch (Exception e) { Console.WriteLine("[dye-dump] DyeInitializer stopped: " + e.GetType().Name); }
		var sb = new StringBuilder();
		DyeDumpArmor(sb);
		DyeDumpHair(sb);
		File.WriteAllText(path, sb.ToString());
		Console.WriteLine("[dye-dump] wrote " + path);
	}

	private static readonly BindingFlags DyeField = BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Instance;

	private static object DyeGet(object o, string name)
	{
		for (Type t = o.GetType(); t != null; t = t.BaseType)
		{
			FieldInfo f = t.GetField(name, DyeField);
			if (f != null) return f.GetValue(o);
		}
		return null;
	}

	private static string DyeBits(float f) { return BitConverter.SingleToInt32Bits(f).ToString("x8"); }

	private static string DyeVec3(Vector3 v) { return DyeBits(v.X) + ":" + DyeBits(v.Y) + ":" + DyeBits(v.Z); }

	private static string DyeImage(object img)
	{
		var a = img as Asset<Texture2D>;
		return a == null ? "-" : a.Name;
	}

	private static void DyeDumpArmor(StringBuilder sb)
	{
		var set = GameShaders.Armor;
		var list = (System.Collections.IList)DyeGet(set, "_shaderData");
		var lookup = (System.Collections.IDictionary)DyeGet(set, "_shaderLookupDictionary");
		var itemOf = new Dictionary<int, int>();
		foreach (System.Collections.DictionaryEntry kv in lookup) itemOf[Convert.ToInt32(kv.Value)] = Convert.ToInt32(kv.Key);
		sb.Append("armor count ").Append(list.Count).Append('\n');
		for (int i = 0; i < list.Count; i++)
		{
			object d = list[i];
			int item = itemOf.ContainsKey(i + 1) ? itemOf[i + 1] : -1;
			sb.Append("armor ").Append(i + 1).Append(" item=").Append(item)
				.Append(" class=").Append(d.GetType().Name)
				.Append(" pass=").Append((string)DyeGet(d, "_passName"))
				.Append(" color=").Append(DyeVec3((Vector3)DyeGet(d, "_uColor")))
				.Append(" secondary=").Append(DyeVec3((Vector3)DyeGet(d, "_uSecondaryColor")))
				.Append(" saturation=").Append(DyeBits((float)DyeGet(d, "_uSaturation")))
				.Append(" opacity=").Append(DyeBits((float)DyeGet(d, "_uOpacity")))
				.Append(" image=").Append(DyeImage(DyeGet(d, "_uImage")))
				.Append('\n');
		}
	}

	private static void DyeDumpHair(StringBuilder sb)
	{
		var set = GameShaders.Hair;
		var list = (System.Collections.IList)DyeGet(set, "_shaderData");
		var lookup = (System.Collections.IDictionary)DyeGet(set, "_shaderLookupDictionary");
		var itemOf = new Dictionary<int, int>();
		foreach (System.Collections.DictionaryEntry kv in lookup) itemOf[Convert.ToInt32(kv.Value)] = Convert.ToInt32(kv.Key);
		sb.Append("hair count ").Append(list.Count).Append('\n');
		for (int i = 0; i < list.Count; i++)
		{
			object d = list[i];
			int item = itemOf.ContainsKey(i + 1) ? itemOf[i + 1] : -1;
			sb.Append("hair ").Append(i + 1).Append(" item=").Append(item)
				.Append(" class=").Append(d.GetType().Name)
				.Append(" pass=").Append((string)DyeGet(d, "_passName") ?? "-")
				.Append(" color=").Append(DyeVec3((Vector3)DyeGet(d, "_uColor")))
				.Append(" secondary=").Append(DyeVec3((Vector3)DyeGet(d, "_uSecondaryColor")))
				.Append(" saturation=").Append(DyeBits((float)DyeGet(d, "_uSaturation")))
				.Append(" opacity=").Append(DyeBits((float)DyeGet(d, "_uOpacity")))
				.Append(" image=").Append(DyeImage(DyeGet(d, "_uImage")))
				.Append('\n');
		}
	}

	private void ProbeHeaderDump()
	{
		foreach (string path in Environment.GetEnvironmentVariable("HEADER_DUMP").Split(';'))
		{
			if (path.Length == 0) continue;
			string name = Path.GetFileName(path);
			Main.ActiveWorldFileData = new WorldFileData(path, false);
			using (var reader = new BinaryReader(File.OpenRead(path)))
			{
				reader.BaseStream.Position = 0L;
				int version = reader.ReadInt32();
				reader.BaseStream.Position = 0L;
				if (!WorldFile.LoadFileFormatHeader(reader, out bool[] importance, out int[] positions)) throw new InvalidDataException("bad section pointers: " + name);
				// WorldFile.LoadHeader (WorldFile.cs 1978-2005) in its order, without its WorldGen.clearWorld() call: clearWorld
				// touches the world's managers (particles, pings, town rooms), which this headless probe does not set up.
				// LoadWorldFlags, which holds the header rows and the setBG calls, is vanilla's.
				Main.worldName = reader.ReadString();
				if (version >= 179)
				{
					string seed = version != 179 ? reader.ReadString() : reader.ReadInt32().ToString();
					Main.ActiveWorldFileData.SetSeed(seed);
					Main.ActiveWorldFileData.WorldGeneratorVersion = reader.ReadUInt64();
				}
				Main.ActiveWorldFileData.UniqueId = version >= 181 ? new Guid(reader.ReadBytes(16)) : Guid.NewGuid();
				Main.ActiveWorldFileData.WorldId = reader.ReadInt32();
				Main.leftWorld = reader.ReadInt32();
				Main.rightWorld = reader.ReadInt32();
				Main.topWorld = reader.ReadInt32();
				Main.bottomWorld = reader.ReadInt32();
				Main.maxTilesY = reader.ReadInt32();
				Main.maxTilesX = reader.ReadInt32();
				// LoadWorldFlags ends with Main.UpdateTimeRate, which reads the creative powers: vanilla's own registration.
				Terraria.GameContent.Creative.CreativePowerManager.Initialize();
				WorldFile.LoadWorldFlags(reader, version);
			}
			void Line(string key, object value) => Console.WriteLine("[header] " + name + " " + key + "=" + value);
			Line("worldID", Main.worldID);
			Line("moonType", Main.moonType);
			Line("treeX", Main.treeX[0] + "," + Main.treeX[1] + "," + Main.treeX[2]);
			Line("treeStyle", Main.treeStyle[0] + "," + Main.treeStyle[1] + "," + Main.treeStyle[2] + "," + Main.treeStyle[3]);
			Line("caveBackX", Main.caveBackX[0] + "," + Main.caveBackX[1] + "," + Main.caveBackX[2]);
			Line("caveBackStyle", Main.caveBackStyle[0] + "," + Main.caveBackStyle[1] + "," + Main.caveBackStyle[2] + "," + Main.caveBackStyle[3]);
			Line("iceBackStyle", Main.iceBackStyle);
			Line("jungleBackStyle", Main.jungleBackStyle);
			Line("hellBackStyle", Main.hellBackStyle);
			// setBG(bg, style) stores the style in one WorldGen field per bg (WorldGen.cs 7176-7600, the direct `= style;` cases).
			int[] setBg = { WorldGen.treeBG1, WorldGen.corruptBG, WorldGen.jungleBG, WorldGen.snowBG, WorldGen.hallowBG, WorldGen.crimsonBG,
				WorldGen.desertBG, WorldGen.oceanBG, WorldGen.mushroomBG, WorldGen.underworldBG, WorldGen.treeBG2, WorldGen.treeBG3, WorldGen.treeBG4 };
			for (int i = 0; i < setBg.Length; i++) Line("setBG" + i, setBg[i]);
		}
	}

	private void ProbeBgSweepAll()
	{
		const int ticks = 40;
		// Rethrow what the background code throws (vanilla's ignoreErrors = true would swallow it into the timing log).
		ignoreErrors = false;
		gameMenu = false;
		screenWidth = 800;
		screenHeight = 600;
		worldSurface = 150.0;
		rockLayer = 230.0;
		caveBackX[0] = 200; caveBackX[1] = 400; caveBackX[2] = 600; caveBackX[3] = 800;
		caveBackStyle[0] = 0; caveBackStyle[1] = 1; caveBackStyle[2] = 2; caveBackStyle[3] = 3;
		treeX[0] = 250; treeX[1] = 400; treeX[2] = 550; treeX[3] = 700;
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		if (waterfallManager == null) waterfallManager = new WaterfallManager();
		Lighting.Initialize();
		int[] depthRows = { 20, 150, 200, 300, Math.Max(0, maxTilesY - 120) };
		string[] depthNames = { "space", "surface", "underground", "cavern", "underworld" };
		for (int di = 0; di < depthRows.Length; di++)
			for (int x = 100; x < 760 && x < maxTilesX; x++)
				for (int y = Math.Max(0, depthRows[di] - 40); y < Math.Min(maxTilesY, depthRows[di] + 80); y++)
				{
					if (tile[x, y] == null) tile[x, y] = new Tile();
					BgPattern(x, y);
				}
		// The textures and the dye shaders, as the projectile sweep loads them (the surface draws read the background sheets).
		try
		{
			typeof(AssetInitializer).GetMethod("LoadTextures", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 });
			Console.WriteLine("[sweep] LoadTextures done");
		}
		catch (Exception e)
		{
			Exception inner = e.InnerException ?? e;
			Console.WriteLine("[sweep] LoadTextures stopped: " + inner.GetType().Name + " at " + inner.StackTrace.Split('\n')[0].Trim());
		}
		try { ContentSamples.Initialize(); } catch (Exception e) { Console.WriteLine("[sweep] ContentSamples stopped: " + (e.InnerException ?? e).GetType().Name); }
		Main.timeForVisualEffects = 1234.0;
		Main.GlobalTimeWrappedHourly = 45.5f;
		Main.mouseTextColor = 222;
		// The cloud array as Main.Initialize fills it (Main.cs 6866); the clouds reset on the first DrawBG of each state
		// (resetClouds, seeded with the state's random stream).
		for (int c = 0; c < cloud.Length; c++) if (cloud[c] == null) cloud[c] = new Cloud();
		// The sky registry entry that DrawSurfaceBG reads (`SkyManager.Instance["Martian"]`, Main.cs 60667); the other skies are
		// 7f7a. The horizon renderer's draws are not the record (the native one needs the HorizonClouds shader, 7g1): the
		// vanilla empty renderer draws nothing, and the cloud and sky state is unchanged by it.
		SkyManager.Instance["Martian"] = new MartianSky();
		HorizonRenderer = new ProbeHorizon();
		// Plan 69 (7f3): the underworld layers' sheets (`underworldBG`, set once: the style values are fixed for the sweep) and
		// their names for the draw record; the black tile's name.
		underworldBG[0] = 10; underworldBG[1] = 11; underworldBG[2] = 12; underworldBG[3] = 13; underworldBG[4] = 9;
		Console.WriteLine("[bg-uw] underworldBG=" + underworldBG[0] + "," + underworldBG[1] + "," + underworldBG[2] + "," + underworldBG[3] + "," + underworldBG[4] + " GameZoomTarget=" + GameZoomTarget);
		for (int u = 0; u < TextureAssets.Underworld.Length; u++)
		{
			try
			{
				var asset = TextureAssets.Underworld[u];
				if (!asset.IsLoaded) Assets.Request<Texture2D>(asset.Name, (AssetRequestMode)1);
				DrawRecorder.Name(asset.Value, "Images/Underworld_" + u);
				Console.WriteLine("[bg-uw-size] " + u + " " + asset.Value.Width + " " + asset.Value.Height);
			}
			catch (Exception e) { Console.WriteLine("[bg-uw-size] " + u + " " + (e.InnerException ?? e).GetType().Name); }
		}
		try { DrawRecorder.Name(TextureAssets.BlackTile.Value, "Images/BlackTile"); } catch (Exception e) { Console.WriteLine("[bg-black] " + (e.InnerException ?? e).GetType().Name); }
		// Plan 69 (7f4a): the change overlay's texture (`DrawSurfaceBG_DrawChangeOverlay`, a black fill of the screen).
		try { DrawRecorder.Name(TextureAssets.MagicPixel.Value, "Images/MagicPixel"); } catch (Exception e) { Console.WriteLine("[bg-magic] " + (e.InnerException ?? e).GetType().Name); }
		// The background sheets and their sizes, as the world load loads them (LoadBackground fills backgroundWidth and
		// backgroundHeight; DrawBG reads the width at its start, so a lazy fill would differ on the first draw of a process).
		for (int b = 0; b < TextureAssets.Background.Length; b++)
		{
			try { LoadBackground(b); }
			catch (Exception e) { Console.WriteLine("[sweep] LoadBackground " + b + " " + (e.InnerException ?? e).GetType().Name); }
		}
		// Plan 69 (7f1b-geo, surface part): the sheet sizes the surface geometry reads (backgroundWidth / backgroundHeight).
		for (int b = 0; b < TextureAssets.Background.Length; b++)
		{
			try { DrawRecorder.Name(TextureAssets.Background[b].Value, "Images/Background_" + b); } catch (Exception e) { Console.WriteLine("[bg-name] " + b + " " + (e.InnerException ?? e).GetType().Name); }
			Console.WriteLine("[bg-size] " + b + " " + backgroundWidth[b] + " " + backgroundHeight[b]);
		}
		ProbeSkySizes();
		var animate = typeof(Main).GetMethod("DoUpdate_AnimateBackgrounds", BindingFlags.NonPublic | BindingFlags.Static);
		var drawBg = typeof(Main).GetMethod("DrawBG", BindingFlags.NonPublic | BindingFlags.Instance);
		string[] timeNames = { "dawn", "noon", "dusk", "midnight" };
		double[] timeValues = { 0.0, 27000.0, 50400.0, 16200.0 };
		bool[] timeDay = { true, true, true, false };
		string[] biomeNames = { "forest", "desert", "snow", "jungle", "corruption", "crimson", "hallow", "beach", "glowshroom", "undergroundDesert" };
		int[] columns = { 150, 320, 600 };
		if (Environment.GetEnvironmentVariable("BG_AMB") != null) BgAmbSetup();
		int stateNo = 0;
		int bgFrom = int.TryParse(Environment.GetEnvironmentVariable("BG_SWEEP_FROM"), out int fromV) ? fromV : 0;
		int bgTo = int.TryParse(Environment.GetEnvironmentVariable("BG_SWEEP_TO"), out int toV) ? toV : int.MaxValue;
		for (int ti = 0; ti < timeNames.Length; ti++)
			for (int di = 0; di < depthRows.Length; di++)
				for (int bi = 0; bi < biomeNames.Length; bi++)
					for (int ci = 0; ci < columns.Length; ci++)
					{
						int sn = stateNo++;
						// BG_SWEEP_FROM / BG_SWEEP_TO (optional, state numbers): run a slice; each state is seeded and reset alone.
						if (sn < bgFrom || sn >= bgTo) continue;
						string label = timeNames[ti] + "." + depthNames[di] + "." + biomeNames[bi] + ".x" + columns[ci];
						dayTime = timeDay[ti];
						time = timeValues[ti];
						screenPosition = new Vector2(columns[ci] * 16f - screenWidth / 2f, depthRows[di] * 16f - screenHeight / 2f);
						var sm = PlayerSceneMetrics;
						sm.ZoneCorrupt = false; sm.ZoneCrimson = false; sm.ZoneHallow = false; sm.ZoneJungle = false;
						sm.ZoneSnow = false; sm.ZoneDesert = false; sm.ZoneGlowshroom = false; sm.ZoneBeach = false;
						sm.ZoneUndergroundDesert = false; sm.ZoneDungeon = false; sm.ZoneMarble = false;
						sm.EvilTileCount = 0; sm.HolyTileCount = 0; sm.HoneyBlockCount = 0;
						SetBgBacking(sm, "BloodTileCount", 0); SetBgBacking(sm, "SnowTileCount", 0); SetBgBacking(sm, "JungleTileCount", 0);
						switch (bi)
						{
						case 1: sm.ZoneDesert = true; break;
						case 2: sm.ZoneSnow = true; SetBgBacking(sm, "SnowTileCount", 500); break;
						case 3: sm.ZoneJungle = true; SetBgBacking(sm, "JungleTileCount", 500); break;
						case 4: sm.ZoneCorrupt = true; sm.EvilTileCount = 500; break;
						case 5: sm.ZoneCrimson = true; SetBgBacking(sm, "BloodTileCount", 500); break;
						case 6: sm.ZoneHallow = true; sm.HolyTileCount = 500; break;
						case 7: sm.ZoneBeach = true; break;
						case 8: sm.ZoneGlowshroom = true; break;
						case 9: sm.ZoneUndergroundDesert = true; sm.ZoneDesert = true; break;
						}
						WorldGen.setBG(0, 0); WorldGen.setBG(10, 0); WorldGen.setBG(11, 0); WorldGen.setBG(12, 0);
						WorldGen.jungleBG = 0; WorldGen.hallowBG = 0;
						bgStyle = 0; bgDelay = 0; instantBGTransitionCounter = 2;
						undergroundBackground = 0; oldUndergroundBackground = 0; ugBackTransition = 0f; bgScroll = 0;
						Array.Clear(bgAlphaFrontLayer, 0, bgAlphaFrontLayer.Length);
						Array.Clear(bgAlphaFarBackLayer, 0, bgAlphaFarBackLayer.Length);
						ColorOfTheSkies = new Microsoft.Xna.Framework.Color(90, 120, 200);
						rand = new UnifiedRandom(20261209 + sn);
						ProbeSkyStateSeed(sn);
						resetClouds = true;
						Lighting.GlobalBrightness = 1f;
						// Plan 69 (7f7a part D1b, BG_AMB=1): the ambient sky on for this state. The type and the seed are fixed per state (the
						// state's random stream is not used); the inputs are logged once per state ([bg-amb-in]), then the sky ticks per tick.
						bool bgAmb = Environment.GetEnvironmentVariable("BG_AMB") != null;
						SkyEntityType bgAmbType = AmbTypes[sn % AmbTypes.Length];
						int bgAmbSeed = 20263009 + sn;
						if (bgAmb)
						{
							if (player[myPlayer] == null) player[myPlayer] = new Player();
							player[myPlayer].active = true;
							Console.WriteLine(BgAmbInLine(label, bgAmbType, bgAmbSeed));
							SkyManager.Instance.Reset();
							var bgAmbSky = new AmbientSky();
							SkyManager.Instance["Ambience"] = bgAmbSky;
							try
							{
								bgAmbSky.Spawn(player[myPlayer], bgAmbType, bgAmbSeed);
								Console.WriteLine("[bg-amb-spawn] " + label + " seed=" + bgAmbSeed + " type=" + (int)bgAmbType + " active=" + (SkyManager.Instance["Ambience"].IsActive() ? 1 : 0));
							}
							catch (Exception e) { Console.WriteLine("[bg-amb-throw] " + label + " spawn " + (e.InnerException ?? e).GetType().Name + " " + (e.InnerException ?? e).Message + " at " + ((e.InnerException ?? e).StackTrace ?? "").Replace("\n", " | ")); }
						}
						for (int k = 0; k < ticks; k++)
						{
							try { animate.Invoke(null, null); }
							catch (Exception e) { BgThrow(label, k, "animate", e); }
							// Plan 69 (7f7a part D1b): the ambient sky's update of this tick (before DrawBG, as DoUpdate runs it).
							if (bgAmb)
							{
								try { SkyManager.Instance.Update(null); }
								catch (Exception e) { BgThrow(label, k, "skyupdate", e); }
								Console.WriteLine("[bg-amb-state] " + label + " t=" + k + " active=" + (SkyManager.Instance["Ambience"].IsActive() ? 1 : 0));
							}
							// Plan 69 (7f5): DoUpdate steps the stars and the clouds only at the surface (Main.cs 17444-17453).
							if ((double)screenPosition.Y < worldSurface * 16.0 + 16.0)
							{
								try { Star.UpdateStars(); Cloud.UpdateClouds(); }
								catch (Exception e) { BgThrow(label, k, "clouds", e); }
							}
							// The batch is closed at each call's start and end (BgEndIfOpen), so a call that leaves it open or
							// closed does not stop the next one; the state the call wrote is what the record reads.
							BgEndIfOpen();
							// Plan 69 (7f3): the magma frame the layers read (Main.Draw advances it once per drawn frame; the sweep sets it), and
							// the draw record of this tick: DrawBG (its underworld layers) and DrawBackground are both in it.
							magmaBGFrame = (sn + k) % 3;
							// Plan 69 (7f4b): a nonzero GameUpdateCount (the animated sheets' frames: GetBackgroundCounter reads it) and a
							// varying change-overlay flash per area (BackgroundChangeFlashInfo's private _flashPower), set per state and tick.
							SetBgUpdateCount((uint)(sn * 37 + k * 11 + 1));
							SetBgFlash(sn, k);
							DrawRecorder.TakeCloudDigest(out _, out _);
							DrawRecorder.Suspend = k != 0;
							if (k == 0) DrawRecorder.Mark("bg " + label + " t=" + k);
							// Plan 69 (7f5): vanilla's resetClouds body (pristine Cloud.cs), run here at DrawBG's point of tick 0. The host's
							// Cloud.resetClouds carries a reference hook (rand = new UnifiedRandom(12346)) that would make every state's layout the
							// same; the probe performs the pristine reset itself so the per-state seed applies.
							if (k == 0 && resetClouds) { ProbeCloudReset(); resetClouds = false; }
							ProbeDumpState.On = (sn == 0 && k == 0);
							try
							{
								var parent = new SpriteBatchBeginner(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Matrix.Identity);
								parent.Begin(spriteBatch);
								try { drawBg.Invoke(this, new object[] { parent }); }
								finally { BgEndIfOpen(); }
							}
							catch (Exception e) { BgThrow(label, k, "DrawBG", e); }
							BgEndIfOpen();
							// Plan 69 (7f5): the cloud draws of this DrawBG (DrawSurfaceBG's clouds), as their own digest.
							DrawRecorder.TakeCloudDigest(out long cloudCount, out ulong cloudHash);
							// Plan 69 (7f4a): the surface draws (every DrawSurfaceBG* call of this DrawBG) as their own digest, with the
							// inputs the port reads that the state lines do not carry: GameUpdateCount (the animated sheets' frame),
							// SceneMetrics.HolyTileCount (the hallow block's gate) and the change overlay's flash power per area (bits).
							DrawRecorder.TakeSurfaceDigest(out long surfCount, out ulong surfHash);
							var flashBits = new List<string>();
							for (int fa = 0; fa < 13; fa++) flashBits.Add(BitConverter.SingleToInt32Bits(WorldGen.BackgroundsCache.GetFlashPower(fa)).ToString("x8"));
							Console.WriteLine("[bg-surf] " + label + " t=" + k + " n=" + surfCount + " fnv=" + surfHash.ToString("x16")
								+ " counter=" + GameUpdateCount + " holy=" + SceneMetrics.HolyTileCount + " flash=" + string.Join(",", flashBits));
							// Plan 69 (7f1b-geo): the surface geometry as DrawBG leaves it (before DrawBackground's layers write theirs), with its inputs.
							Console.WriteLine("[bg-surface] " + label + " t=" + k + SurfaceDump() + " magmaBGFrame=" + magmaBGFrame);
							// Plan 69 (7f3): [bg-draws] digests every tick's draws (the count and the FNV-1a hash of the canonical draw text,
							// from DrawBG's underworld layers on through DrawBackground); tick 0 of each state is also written in full.
							try
							{
								spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
								try { DrawBackground(); }
								finally { BgEndIfOpen(); }
							}
							catch (Exception e) { BgThrow(label, k, "DrawBackground", e); }
							long bgJsonLines = DrawRecorder.JsonLines;
							DrawRecorder.TakeDigest(out long bgDrawCount, out ulong bgDrawHash);
							DrawRecorder.Suspend = false;
							Console.WriteLine("[bg-draws] " + label + " t=" + k + " n=" + bgDrawCount + " fnv=" + bgDrawHash.ToString("x16") + " json=" + bgJsonLines);
							Console.WriteLine("[bg-state] " + label + " t=" + k + " tod=" + timeNames[ti] + " depth=" + depthNames[di] + " biome=" + biomeNames[bi]
								+ " col=" + columns[ci] + " pref=" + GetPreferredBGStyleForPlayer() + BgDump());
							ProbeSkyTick(label, sn, k, ti, di, cloudCount, cloudHash);
						}
					}
		Console.WriteLine("[sweep] bg states " + stateNo + " ticks " + (stateNo * ticks) + " throws " + bgThrowCount);
		if (Environment.GetEnvironmentVariable("AMB_SWEEP") != null) ProbeAmbientSweep();
		if (Environment.GetEnvironmentVariable("EVT_SWEEP") != null) ProbeEventSweep();
	}

	// Plan 69 (7f7a, AMB_SWEEP=1, run after the BG states of ProbeBgSweepAll; BG_SWEEP_TO=0 skips them): vanilla's AmbientSky,
	// registered as Terraria.Initializers.ScreenEffectInitializer.Load binds the sky lines (the filters and overlays are not
	// bound here: their shaders are 7g5). Each state binds a fresh AmbientSky and spawns one entity type with
	// AmbientSky.Spawn(player, type, seed), the seed drawn as NetAmbienceModule.SerializeSkyEntitySpawn draws it (Main.rand.Next()).
	// Per state: [amb-in] the inputs (bits), [amb-spawn], then per tick: [amb-e] one line per entity in the slot enumeration's
	// order (after SkyManager.Update), [amb-draw] the digest of the sky draws (DrawToDepth at 6, 4.5, 3 and DrawRemainingDepth,
	// as DrawRecorder digests them). Textures: [amb-size] per asset. Fields are read by reflection (the entity classes are private).
	private static readonly string[] AmbTextures =
	{
		"Images/Backgrounds/Ambience/ButterflySwarm1", "Images/Backgrounds/Ambience/ButterflySwarm2", "Images/Backgrounds/Ambience/LostKite",
		"Images/Backgrounds/Ambience/Pegasus", "Images/Backgrounds/Ambience/Vulture", "Images/Backgrounds/Ambience/PixiePosse1",
		"Images/Backgrounds/Ambience/PixiePosse2", "Images/Backgrounds/Ambience/BirdsVShape", "Images/Backgrounds/Ambience/Seagull",
		"Images/Backgrounds/Ambience/Gastropod", "Images/Backgrounds/Ambience/SlimeBalloons", "Images/Backgrounds/Ambience/HellBat1",
		"Images/Backgrounds/Ambience/HellBat2", "Images/Backgrounds/Ambience/Bat1", "Images/Backgrounds/Ambience/Bat2",
		"Images/Backgrounds/Ambience/Bat3", "Images/Backgrounds/Ambience/Wyvern", "Images/Backgrounds/Ambience/FlyingShip",
		"Images/Backgrounds/Ambience/AirBalloons_Large", "Images/Backgrounds/Ambience/AirBalloons_Small", "Images/Backgrounds/Ambience/Crimera1",
		"Images/Backgrounds/Ambience/Crimera2", "Images/Backgrounds/Ambience/Crimera3", "Images/Backgrounds/Ambience/EOS1",
		"Images/Backgrounds/Ambience/EOS2", "Images/Backgrounds/Ambience/EOS3", "Images/Backgrounds/Ambience/EOC", "Images/Backgrounds/Ambience/Meteor",
	};

	private static readonly SkyEntityType[] AmbTypes =
	{
		SkyEntityType.BirdsV, SkyEntityType.Wyvern, SkyEntityType.Airship, SkyEntityType.AirBalloon, SkyEntityType.Eyeball, SkyEntityType.Meteor,
		SkyEntityType.Bats, SkyEntityType.Butterflies, SkyEntityType.LostKite, SkyEntityType.Vulture, SkyEntityType.PixiePosse,
		SkyEntityType.Seagulls, SkyEntityType.SlimeBalloons, SkyEntityType.Gastropods, SkyEntityType.Pegasus, SkyEntityType.EaterOfSouls,
		SkyEntityType.Crimera, SkyEntityType.Hellbats,
	};

	private static object AmbField(object o, string name)
	{
		for (Type t = o.GetType(); t != null; t = t.BaseType)
		{
			FieldInfo fi = t.GetField(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
			if (fi != null) return fi.GetValue(o);
		}
		return null;
	}

	private static string AmbF(object o, string name)
	{
		object v = AmbField(o, name);
		if (v == null) return "missing";
		if (v is Vector2 vv) return FBits(vv.X).ToString("x8") + "," + FBits(vv.Y).ToString("x8");
		if (v is float f) return FBits(f).ToString("x8");
		if (v is bool b) return b ? "1" : "0";
		return Convert.ToString(v, System.Globalization.CultureInfo.InvariantCulture);
	}

	private static string AmbEntityLine(string label, int k, int idx, object e)
	{
		var sb = new StringBuilder();
		sb.Append("[amb-e] ").Append(label).Append(" t=").Append(k).Append(" i=").Append(idx).Append(" kind=").Append(e.GetType().Name);
		object tex = AmbField(e, "Texture");
		string texName = "null";
		if (tex != null) { var p = tex.GetType().GetProperty("Name"); texName = p == null ? "?" : (string)p.GetValue(tex); }
		sb.Append(" tex=").Append(texName);
		sb.Append(" pos=").Append(AmbF(e, "Position")).Append(" depth=").Append(AmbF(e, "Depth")).Append(" fx=").Append(AmbField(e, "Effects"))
			.Append(" act=").Append(AmbF(e, "IsActive")).Append(" rot=").Append(AmbF(e, "Rotation"));
		object fr = AmbField(e, "Frame");
		if (fr != null)
		{
			sb.Append(" fr=").Append(AmbField(fr, "_currentColumn")).Append(',').Append(AmbField(fr, "_currentRow")).Append(',').Append(AmbField(fr, "ColumnCount")).Append(',').Append(AmbField(fr, "RowCount"));
		}
		sb.Append(" life=").Append(AmbF(e, "LifeTime")).Append(" vel=").Append(AmbF(e, "Velocity")).Append(" framing=").Append(AmbF(e, "FramingSpeed"))
			.Append(" tspawn=").Append(AmbF(e, "TimeEntitySpawnedIn")).Append(" op=").Append(AmbF(e, "Opacity")).Append(" bright=").Append(AmbF(e, "BrightnessLerper"))
			.Append(" final=").Append(AmbF(e, "FinalOpacityMultiplier")).Append(" fin=").Append(AmbF(e, "OpacityNormalizedTimeToFadeIn"))
			.Append(" fout=").Append(AmbF(e, "OpacityNormalizedTimeToFadeOut")).Append(" foff=").Append(AmbF(e, "FrameOffset"))
			.Append(" mag=").Append(AmbF(e, "_magnetAccelerations")).Append(" mt=").Append(AmbF(e, "_magnetPointTarget"))
			.Append(" pvm=").Append(AmbF(e, "_positionVsMagnet")).Append(" vvm=").Append(AmbF(e, "_velocityVsMagnet"))
			.Append(" est=").Append(AmbF(e, "_state")).Append(" edir=").Append(AmbF(e, "_direction")).Append(" wav=").Append(AmbF(e, "_waviness"))
			.Append(" ptype=").Append(AmbF(e, "pixieType"));
		return sb.ToString();
	}

	private void ProbeAmbientSweep()
	{
		int from = int.TryParse(Environment.GetEnvironmentVariable("AMB_FROM"), out int af) ? af : 0;
		int to = int.TryParse(Environment.GetEnvironmentVariable("AMB_TO"), out int at) ? at : int.MaxValue;
		const int ticks = 30;
		// ScreenEffectInitializer.Load's sky lines (the same constructors; MoonLord and MonolithMoonLord take forPlayer).
		SkyManager.Instance["Party"] = new PartySky();
		SkyManager.Instance["Martian"] = new MartianSky();
		SkyManager.Instance["Nebula"] = new NebulaSky();
		SkyManager.Instance["Stardust"] = new StardustSky();
		SkyManager.Instance["Vortex"] = new VortexSky();
		SkyManager.Instance["Solar"] = new SolarSky();
		SkyManager.Instance["Slime"] = new SlimeSky();
		SkyManager.Instance["MoonLord"] = new MoonLordSky(forPlayer: false);
		SkyManager.Instance["CreditsRoll"] = new CreditsRollSky();
		SkyManager.Instance["Aurora"] = new AuroraSky();
		SkyManager.Instance["MonolithNebula"] = new NebulaSky();
		SkyManager.Instance["MonolithStardust"] = new StardustSky();
		SkyManager.Instance["MonolithVortex"] = new VortexSky();
		SkyManager.Instance["MonolithSolar"] = new SolarSky();
		SkyManager.Instance["MonolithMoonLord"] = new MoonLordSky(forPlayer: true);
		SkyManager.Instance["Sandstorm"] = new SandstormSky();
		SkyManager.Instance["Blizzard"] = new BlizzardSky();
		SkyManager.Instance["Lantern"] = new LanternSky();
		foreach (string tex in AmbTextures)
		{
			try
			{
				var asset = Main.Assets.Request<Texture2D>(tex, (AssetRequestMode)1);
				DrawRecorder.Name(asset.Value, tex);
				Console.WriteLine("[amb-size] " + tex + " " + asset.Value.Width + " " + asset.Value.Height);
			}
			catch (Exception e) { Console.WriteLine("[amb-size] " + tex + " " + (e.InnerException ?? e).GetType().Name); }
		}
		if (player[myPlayer] == null) player[myPlayer] = new Player();
		player[myPlayer].active = true;
		int sn = -1;
		for (int ti = 0; ti < AmbTypes.Length; ti++)
			for (int day = 0; day < 2; day++)
				for (int wind = 0; wind < 2; wind++)
				{
					sn++;
					if (sn < from || sn >= to) continue;
					SkyEntityType ty = AmbTypes[ti];
					string label = "amb." + ty + ".d" + day + ".w" + wind;
					// Inputs: the time of day, the rain, the moons, the windy and storm flags, the wind, the zone-free centre.
					dayTime = day == 0;
					time = day == 0 ? 27000.0 : 16200.0;
					cloudAlpha = (sn % 3 == 0) ? 0.5f : 0f;
					eclipse = false;
					bloodMoon = false;
					pumpkinMoon = false;
					snowMoon = false;
					hardMode = (sn % 2) == 1;
					SetAmbFlag("_shouldUseWindyDayMusic", (sn % 4) < 2);
					SetAmbFlag("_shouldUseStormMusic", (sn % 5) == 0);
					windSpeedCurrent = wind == 0 ? 1.5f : -1.5f;
					windSpeedTarget = windSpeedCurrent;
					atmo = (sn % 2 == 0) ? 1f : 0.75f;
					ColorOfTheSkies = new Microsoft.Xna.Framework.Color(90, 120, 200);
					for (int i = 0; i < bgAlphaFrontLayer.Length; i++) bgAlphaFrontLayer[i] = ((sn + i) % 5) / 4f;
					AmbientSkyDrawCache.Instance.SetOceanLineInfo(200f + (sn * 7) % 200, 0.5f);
					dayRate = 1;
					gamePaused = false;
					gameMenu = false;
					netMode = 0;
					BackgroundEnabled = true;
					remixWorld = false;
					tenthAnniversaryWorld = false;
					Vector2 center = ty == SkyEntityType.Hellbats ? new Vector2(maxTilesX / 2f * 16f, (UnderworldLayer + 10) * 16f) : new Vector2(maxTilesX / 2f * 16f, (float)(worldSurface * 16.0) - 300f);
					Vector2 off = player[myPlayer].Center - player[myPlayer].position;
					player[myPlayer].position = center - off;
					screenPosition = new Vector2(center.X - screenWidth / 2f, center.Y - screenHeight / 2f);
					rand = new UnifiedRandom(20262409 + sn);
					Console.WriteLine("[amb-in] " + label + " sn=" + sn + " dayTime=" + (dayTime ? 1 : 0) + " time=" + BitConverter.DoubleToInt64Bits(time).ToString("x16")
						+ " cloudAlpha=" + FBits(cloudAlpha).ToString("x8") + " eclipse=0 blood=0 pumpkin=0 snow=0 hm=" + (hardMode ? 1 : 0)
						+ " happy=" + (IsItAHappyWindyDay ? 1 : 0) + " storm=" + (IsItStorming ? 1 : 0) + " wind=" + FBits(WindForVisuals).ToString("x8")
						+ " windTarget=" + FBits(windSpeedTarget).ToString("x8") + " ws=" + BitConverter.DoubleToInt64Bits(worldSurface).ToString("x16")
						+ " under=" + UnderworldLayer + " maxW=" + maxScreenW + " maxH=" + maxScreenH
						+ " camC=" + FBits(Main.Camera.Center.X).ToString("x8") + "," + FBits(Main.Camera.Center.Y).ToString("x8")
						+ " camU=" + FBits(Main.Camera.UnscaledPosition.X).ToString("x8") + "," + FBits(Main.Camera.UnscaledPosition.Y).ToString("x8")
						+ " plC=" + FBits(player[myPlayer].Center.X).ToString("x8") + "," + FBits(player[myPlayer].Center.Y).ToString("x8")
						+ " color=" + ColorOfTheSkies.PackedValue + " atmo=" + FBits(atmo).ToString("x8")
						+ " alpha=" + string.Join(",", bgAlphaFrontLayer.Select(v => FBits(v).ToString("x8")))
						+ " ocean=" + FBits(AmbientSkyDrawCache.Instance.OceanLineInfo.YScreenPosition).ToString("x8") + "," + FBits(AmbientSkyDrawCache.Instance.OceanLineInfo.OceanOpacity).ToString("x8")
						+ " tooWindy=" + (NPC.TooWindyForButterflies ? 1 : 0) + " butterfly=" + NPC.butterflyChance + " dayRate=" + dayRate + " bgEnabled=1 remix=0 tenth=0 type=" + (int)ty);
					SkyManager.Instance.Reset();
					var amb = new AmbientSky();
					SkyManager.Instance["Ambience"] = amb;
					int seed = rand.Next();
					try
					{
						// AmbientSky.Spawn through the spawn packet's path: NetAmbienceModule.Deserialize queues the spawn on the
						// main thread (`Spawn(Main.player[playerId], type, seed)`), which the probe runs at once.
						amb.Spawn(player[myPlayer], ty, seed);
						Console.WriteLine("[amb-spawn] " + label + " seed=" + seed + " type=" + (int)ty + " active=" + (SkyManager.Instance["Ambience"].IsActive() ? 1 : 0));
					}
					catch (Exception e) { Console.WriteLine("[amb-throw] " + label + " spawn " + (e.InnerException ?? e).GetType().Name + " " + (e.InnerException ?? e).Message); }
					for (int k = 0; k < ticks; k++)
					{
						try { SkyManager.Instance.Update(null); }
						catch (Exception e) { Console.WriteLine("[amb-throw] " + label + " t=" + k + " update " + (e.InnerException ?? e).GetType().Name + " " + (e.InnerException ?? e).Message); }
						int idx = 0;
						foreach (object item in (IEnumerable)AmbField(amb, "_entities"))
						{
							object value = item.GetType().GetField("Value") != null ? item.GetType().GetField("Value").GetValue(item) : item.GetType().GetProperty("Value").GetValue(item, null);
							Console.WriteLine(AmbEntityLine(label, k, idx, value));
							idx++;
						}
						Console.WriteLine("[amb-ent] " + label + " t=" + k + " n=" + idx + " active=" + (SkyManager.Instance["Ambience"].IsActive() ? 1 : 0));
						DrawRecorder.TakeDigest(out _, out _);
						DrawRecorder.Suspend = false;
						try
						{
							spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
							try
							{
								SkyManager.Instance.ResetDepthTracker();
								SkyManager.Instance.DrawToDepth(spriteBatch, 6f);
								SkyManager.Instance.DrawToDepth(spriteBatch, 4.5f);
								SkyManager.Instance.DrawToDepth(spriteBatch, 3f);
								SkyManager.Instance.DrawRemainingDepth(spriteBatch);
							}
							finally { BgEndIfOpen(); }
						}
						catch (Exception e) { Console.WriteLine("[amb-throw] " + label + " t=" + k + " draw " + (e.InnerException ?? e).GetType().Name + " " + (e.InnerException ?? e).Message); }
						BgEndIfOpen();
						DrawRecorder.TakeDigest(out long dn, out ulong dh);
						Console.WriteLine("[amb-draw] " + label + " t=" + k + " n=" + dn + " fnv=" + dh.ToString("x16"));
					}
				}
		Console.WriteLine("[amb-sweep] states " + (sn + 1) + " ticks " + ticks);
	}

	// Plan 69 (7f7a part D1b, BG_AMB=1): the sky registrations of ProbeAmbientSweep (ScreenEffectInitializer's list, the same
	// constructors) and the ambient texture sizes ([amb-size]). Once per run, before the states.
	private void BgAmbSetup()
	{
		SkyManager.Instance["Party"] = new PartySky();
		SkyManager.Instance["Martian"] = new MartianSky();
		SkyManager.Instance["Nebula"] = new NebulaSky();
		SkyManager.Instance["Stardust"] = new StardustSky();
		SkyManager.Instance["Vortex"] = new VortexSky();
		SkyManager.Instance["Solar"] = new SolarSky();
		SkyManager.Instance["Slime"] = new SlimeSky();
		SkyManager.Instance["MoonLord"] = new MoonLordSky(forPlayer: false);
		SkyManager.Instance["CreditsRoll"] = new CreditsRollSky();
		SkyManager.Instance["Aurora"] = new AuroraSky();
		SkyManager.Instance["MonolithNebula"] = new NebulaSky();
		SkyManager.Instance["MonolithStardust"] = new StardustSky();
		SkyManager.Instance["MonolithVortex"] = new VortexSky();
		SkyManager.Instance["MonolithSolar"] = new SolarSky();
		SkyManager.Instance["MonolithMoonLord"] = new MoonLordSky(forPlayer: true);
		SkyManager.Instance["Sandstorm"] = new SandstormSky();
		SkyManager.Instance["Blizzard"] = new BlizzardSky();
		SkyManager.Instance["Lantern"] = new LanternSky();
		foreach (string tex in AmbTextures)
		{
			try
			{
				var asset = Main.Assets.Request<Texture2D>(tex, (AssetRequestMode)1);
				DrawRecorder.Name(asset.Value, tex);
				Console.WriteLine("[amb-size] " + tex + " " + asset.Value.Width + " " + asset.Value.Height);
			}
			catch (Exception e) { Console.WriteLine("[amb-size] " + tex + " " + (e.InnerException ?? e).GetType().Name); }
		}
	}

	// Plan 69 (7f7a part D1b): the ambient inputs of a BG state (the fields of [amb-in], read from this state).
	private string BgAmbInLine(string label, SkyEntityType ty, int seed)
	{
		return "[bg-amb-in] " + label + " dayTime=" + (dayTime ? 1 : 0) + " time=" + BitConverter.DoubleToInt64Bits(time).ToString("x16")
			+ " cloudAlpha=" + FBits(cloudAlpha).ToString("x8") + " eclipse=" + (eclipse ? 1 : 0) + " blood=" + (bloodMoon ? 1 : 0)
			+ " pumpkin=" + (pumpkinMoon ? 1 : 0) + " snow=" + (snowMoon ? 1 : 0) + " hm=" + (hardMode ? 1 : 0)
			+ " happy=" + (IsItAHappyWindyDay ? 1 : 0) + " storm=" + (IsItStorming ? 1 : 0) + " wind=" + FBits(WindForVisuals).ToString("x8")
			+ " windTarget=" + FBits(windSpeedTarget).ToString("x8") + " ws=" + BitConverter.DoubleToInt64Bits(worldSurface).ToString("x16")
			+ " under=" + UnderworldLayer + " maxW=" + maxScreenW + " maxH=" + maxScreenH
			+ " camC=" + FBits(Main.Camera.Center.X).ToString("x8") + "," + FBits(Main.Camera.Center.Y).ToString("x8")
			+ " camU=" + FBits(Main.Camera.UnscaledPosition.X).ToString("x8") + "," + FBits(Main.Camera.UnscaledPosition.Y).ToString("x8")
			+ " plC=" + FBits(player[myPlayer].Center.X).ToString("x8") + "," + FBits(player[myPlayer].Center.Y).ToString("x8")
			+ " color=" + ColorOfTheSkies.PackedValue + " atmo=" + FBits(atmo).ToString("x8")
			+ " alpha=" + string.Join(",", bgAlphaFrontLayer.Select(v => FBits(v).ToString("x8")))
			+ " ocean=" + FBits(AmbientSkyDrawCache.Instance.OceanLineInfo.YScreenPosition).ToString("x8") + "," + FBits(AmbientSkyDrawCache.Instance.OceanLineInfo.OceanOpacity).ToString("x8")
			+ " tooWindy=" + (NPC.TooWindyForButterflies ? 1 : 0) + " butterfly=" + NPC.butterflyChance + " dayRate=" + dayRate
			+ " bgEnabled=" + (BackgroundEnabled ? 1 : 0) + " remix=" + (remixWorld ? 1 : 0) + " tenth=" + (tenthAnniversaryWorld ? 1 : 0)
			+ " type=" + (int)ty + " seed=" + seed;
	}

	// Plan 69 (7f7b, EVT_SWEEP=1, after the AMB phase of ProbeBgSweepAll; BG_SWEEP_TO=0 skips the BG states): vanilla's event and
	// boss skies, each bound under its ScreenEffectInitializer name (the four Monolith names are the same classes) and activated
	// through SkyManager.Activate as the game does. Per state (name x 4 variants, EVT_FROM/EVT_TO slice): a fresh registry, the
	// sky's own Random (`_random`), Ufo.Random (Martian), Main.rand and the inputs are seeded or set; then 160 ticks: Activate before
	// tick 0, Deactivate at tick 110, SkyManager.Update with a GameTime of 166667 ticks (1/60 s) per tick, the state read by
	// reflection, the sky's draws at DrawToDepth 6, 4.5, 3 and DrawRemainingDepth. Lines: [evt-in] (the inputs), [evt-size] (the
	// textures), [evt-st] (the state fields, cloud and tile colour), [evt-arr] (the element digest: FNV-1a 64 over the canonical
	// element lines), [evt-e] (the canonical element lines, at FULL ticks only), [evt-draw] (the draw digest), [evt-throw].
	private static readonly string[] EvtNames =
	{
		"Aurora", "Blizzard", "Lantern", "Martian", "MoonLord", "MonolithMoonLord", "Nebula", "Party", "Sandstorm", "Slime", "Solar",
		"Stardust", "Vortex", "MonolithNebula", "MonolithSolar", "MonolithStardust", "MonolithVortex",
	};

	private static readonly string[] EvtTextures =
	{
		"Images/Misc/SolarSky/Planet", "Images/Misc/SolarSky/Background", "Images/Misc/SolarSky/Meteor",
		"Images/Misc/StarDustSky/Planet", "Images/Misc/StarDustSky/Background", "Images/Misc/StarDustSky/Star 0", "Images/Misc/StarDustSky/Star 1",
		"Images/Misc/VortexSky/Planet", "Images/Misc/VortexSky/Background", "Images/Misc/VortexSky/Bolt", "Images/Misc/VortexSky/Flash",
		"Images/Misc/NebulaSky/Planet", "Images/Misc/NebulaSky/Background", "Images/Misc/NebulaSky/Beam", "Images/Misc/NebulaSky/Rock_0",
		"Images/Misc/NebulaSky/Rock_1", "Images/Misc/NebulaSky/Rock_2",
		"Images/Misc/Sky_Slime_1", "Images/Misc/Sky_Slime_2", "Images/Misc/Sky_Slime_3", "Images/Misc/Sky_Slime_4",
	};

	private static CustomSky EvtMake(string name)
	{
		switch (name)
		{
		case "Aurora": return new AuroraSky();
		case "Blizzard": return new BlizzardSky();
		case "Lantern": return new LanternSky();
		case "Martian": return new MartianSky();
		case "MoonLord": return new MoonLordSky(forPlayer: false);
		case "MonolithMoonLord": return new MoonLordSky(forPlayer: true);
		case "Nebula": case "MonolithNebula": return new NebulaSky();
		case "Party": return new PartySky();
		case "Sandstorm": return new SandstormSky();
		case "Slime": return new SlimeSky();
		case "Solar": case "MonolithSolar": return new SolarSky();
		case "Stardust": case "MonolithStardust": return new StardustSky();
		case "Vortex": case "MonolithVortex": return new VortexSky();
		}
		throw new ArgumentException(name);
	}

	private static object EvtProp(object o, string name)
	{
		for (Type t = o.GetType(); t != null; t = t.BaseType)
		{
			PropertyInfo pi = t.GetProperty(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
			if (pi != null) return pi.GetValue(o, null);
		}
		return null;
	}

	private static string EvtV(object o, string name)
	{
		object v = AmbField(o, name) ?? EvtProp(o, name);
		if (v == null) return "missing";
		if (v is Vector2 vv) return FBits(vv.X).ToString("x8") + "," + FBits(vv.Y).ToString("x8");
		if (v is float f) return FBits(f).ToString("x8");
		if (v is bool b) return b ? "1" : "0";
		return Convert.ToString(v, System.Globalization.CultureInfo.InvariantCulture);
	}

	private static int EvtTexIndex(object texture, Asset<Texture2D>[] textures)
	{
		for (int i = 0; i < textures.Length; i++) if (textures[i] != null && ReferenceEquals(textures[i].Value, texture)) return i;
		return -1;
	}

	private static string EvtScalars(string name, CustomSky sky)
	{
		var sb = new StringBuilder();
		sb.Append("act=").Append(sky.IsActive() ? 1 : 0);
		string[] fields;
		switch (name)
		{
		case "Aurora": case "Blizzard": case "Sandstorm": fields = new[] { "_isActive", "_isLeaving", "_opacity" }; break;
		case "Lantern": fields = new[] { "_active", "_leaving", "_opacity", "_lanternsDrawing" }; break;
		case "Martian": fields = new[] { "_active", "_leaving", "_activeUfos", "_maxUfos" }; break;
		case "Party": fields = new[] { "_active", "_leaving", "_balloonsDrawing", "Opacity" }; break;
		case "Slime": fields = new[] { "_isActive", "_isLeaving", "_slimesRemaining" }; break;
		case "Vortex": case "MonolithVortex": fields = new[] { "_isActive", "_fadeOpacity", "_ticksUntilNextBolt" }; break;
		default: fields = new[] { "_isActive", "_fadeOpacity" }; break;
		}
		foreach (string f in fields) sb.Append(' ').Append(f).Append('=').Append(EvtV(sky, f));
		if (name == "Party" || name == "MonolithParty") sb.Append(" MultipleSkyWorkaroundFix=").Append(PartySky.MultipleSkyWorkaroundFix ? 1 : 0);
		sb.Append(" cloud=").Append(FBits(sky.GetCloudAlpha()).ToString("x8"));
		uint packed = sky.OnTileColor(new Microsoft.Xna.Framework.Color(100, 150, 200, 255)).PackedValue;
		sb.Append(" tile=").Append(packed.ToString(System.Globalization.CultureInfo.InvariantCulture));
		return sb.ToString();
	}

	// The canonical element lines of the sky's arrays (the port's canonical lines use the same tokens and bit patterns).
	private static List<string> EvtElements(string name, CustomSky sky)
	{
		var lines = new List<string>();
		switch (name)
		{
		case "Lantern":
		{
			object arr = AmbField(sky, "_lanterns");
			foreach (object l in (Array)arr)
				lines.Add("a=" + EvtV(l, "Active") + " v=" + EvtV(l, "Variant") + " p=" + EvtV(l, "Position") + " d=" + EvtV(l, "Depth") + " r=" + EvtV(l, "Rotation")
					+ " s=" + EvtV(l, "Speed") + " t=" + EvtV(l, "TimeUntilFloat") + "," + EvtV(l, "TimeUntilFloatMax"));
			break;
		}
		case "Martian":
		case "MonolithMartian":
		{
			object arr = AmbField(sky, "_ufos");
			Texture2D big = TextureAssets.Extra[5].Value, small = TextureAssets.Extra[6].Value;
			foreach (object u in (Array)arr)
			{
				object tex = EvtProp(u, "Texture");
				object ctl = AmbField(u, "_controller");
				string c = "-";
				if (ctl != null)
				{
					if (ctl.GetType().Name == "ZipBehavior") c = "z:" + EvtV(ctl, "_speed") + "," + EvtV(ctl, "_ticks") + "," + EvtV(ctl, "_maxTicks");
					else c = "h:" + EvtV(ctl, "_ticks") + "," + EvtV(ctl, "_maxTicks");
				}
				lines.Add("a=" + EvtV(u, "IsActive") + " f=" + EvtV(u, "_frame") + " sm=" + (ReferenceEquals(tex, small) ? 1 : 0)
					+ " gl=" + (ReferenceEquals(AmbField(u, "GlowTexture"), TextureAssets.GlowMask[91].Value) ? 91 : 90)
					+ " p=" + EvtV(u, "Position") + " d=" + EvtV(u, "Depth") + " o=" + EvtV(u, "Opacity") + " r=" + EvtV(u, "Rotation")
					+ " sc=" + EvtV(u, "Scale") + " c=" + c);
			}
			break;
		}
		case "Party":
		case "MonolithParty":
		{
			object arr = AmbField(sky, "_balloons");
			var texs = (Asset<Texture2D>[])AmbField(sky, "_textures");
			foreach (object b in (Array)arr)
				lines.Add("a=" + EvtV(b, "Active") + " v=" + EvtV(b, "Variant") + " p=" + EvtV(b, "Position") + " d=" + EvtV(b, "Depth") + " s=" + EvtV(b, "Speed")
					+ " f=" + EvtV(b, "_frameCounter") + " t=" + EvtTexIndex(EvtProp(b, "Texture") as Texture2D, texs));
			break;
		}
		case "Slime":
		{
			object arr = AmbField(sky, "_slimes");
			var texs = (Asset<Texture2D>[])AmbField(sky, "_textures");
			foreach (object s in (Array)arr)
				lines.Add("a=" + EvtV(s, "Active") + " p=" + EvtV(s, "Position") + " d=" + EvtV(s, "Depth") + " s=" + EvtV(s, "Speed")
					+ " f=" + EvtV(s, "_frame") + " t=" + EvtTexIndex(EvtProp(s, "Texture") as Texture2D, texs));
			break;
		}
		case "Solar": case "MonolithSolar":
		{
			foreach (object m in (Array)AmbField(sky, "_meteors"))
				lines.Add("p=" + EvtV(m, "Position") + " d=" + EvtV(m, "Depth") + " fc=" + EvtV(m, "FrameCounter") + " sc=" + EvtV(m, "Scale") + " sx=" + EvtV(m, "StartX"));
			break;
		}
		case "Stardust": case "MonolithStardust":
		{
			foreach (object s in (Array)AmbField(sky, "_stars"))
				lines.Add("p=" + EvtV(s, "Position") + " d=" + EvtV(s, "Depth") + " t=" + EvtV(s, "TextureIndex") + " sin=" + EvtV(s, "SinOffset")
					+ " af=" + EvtV(s, "AlphaFrequency") + " aa=" + EvtV(s, "AlphaAmplitude"));
			break;
		}
		case "Nebula": case "MonolithNebula":
		{
			foreach (object p in (Array)AmbField(sky, "_pillars"))
				lines.Add("p=" + EvtV(p, "Position") + " d=" + EvtV(p, "Depth"));
			break;
		}
		case "Vortex": case "MonolithVortex":
		{
			foreach (object b in (Array)AmbField(sky, "_bolts"))
				lines.Add("a=" + EvtV(b, "IsAlive") + " p=" + EvtV(b, "Position") + " d=" + EvtV(b, "Depth") + " l=" + EvtV(b, "Life"));
			break;
		}
		}
		return lines;
	}

	private static ulong EvtFnv(List<string> lines)
	{
		ulong h = 14695981039346656037UL;
		foreach (string line in lines)
			foreach (byte b in Encoding.UTF8.GetBytes(line + "\n"))
			{
				h ^= b;
				h *= 1099511628211UL;
			}
		return h;
	}

	private void ProbeEventSweep()
	{
		int from = int.TryParse(Environment.GetEnvironmentVariable("EVT_FROM"), out int ef) ? ef : 0;
		int to = int.TryParse(Environment.GetEnvironmentVariable("EVT_TO"), out int et) ? et : int.MaxValue;
		const int ticks = 160;
		const int deactivateAt = 110;
		int[] fullTicks = { 0, 1, 2, 5, 20, 60, 109, 110, 111, 130, 159 };
		FocusHelper.IsSelectedApplication = true;
		Console.WriteLine("[evt-focus] IsSelectedApplication=1 pauseSkies=" + (FocusHelper.PauseSkies ? 1 : 0));
		foreach (string tex in EvtTextures)
		{
			try
			{
				var asset = Main.Assets.Request<Texture2D>(tex, (AssetRequestMode)1);
				DrawRecorder.Name(asset.Value, tex);
				Console.WriteLine("[evt-size] " + tex + " " + asset.Value.Width + " " + asset.Value.Height);
			}
			catch (Exception e) { Console.WriteLine("[evt-size] " + tex + " " + (e.InnerException ?? e).GetType().Name); }
		}
		for (int e = 5; e <= 6; e++) { DrawRecorder.Name(TextureAssets.Extra[e].Value, "Images/Extra_" + e); Console.WriteLine("[evt-size] Images/Extra_" + e + " " + TextureAssets.Extra[e].Width() + " " + TextureAssets.Extra[e].Height()); }
		foreach (int e in new[] { 69, 70, 71, 134 }) { DrawRecorder.Name(TextureAssets.Extra[e].Value, "Images/Extra_" + e); Console.WriteLine("[evt-size] Images/Extra_" + e + " " + TextureAssets.Extra[e].Width() + " " + TextureAssets.Extra[e].Height()); }
		foreach (int g in new[] { 90, 91 })
		{
			if (TextureAssets.GlowMask[g] == null) TextureAssets.GlowMask[g] = Assets.Request<Texture2D>("Images\\Glow_" + g, (AssetRequestMode)1);
			DrawRecorder.Name(TextureAssets.GlowMask[g].Value, "Images/Glow_" + g);
			Console.WriteLine("[evt-size] Images/Glow_" + g + " " + TextureAssets.GlowMask[g].Width() + " " + TextureAssets.GlowMask[g].Height());
		}
		DrawRecorder.Name(TextureAssets.MagicPixel.Value, "Images/MagicPixel");
		DrawRecorder.Name(TextureAssets.BlackTile.Value, "Images/BlackTile");
		if (player[myPlayer] == null) player[myPlayer] = new Player();
		player[myPlayer].active = true;
		int sn = -1;
		double[] surfaceY = { worldSurface * 16.0 - 300.0, worldSurface * 16.0 + 1500.0, worldSurface * 16.0 - 2500.0, worldSurface * 16.0 + 4000.0 };
		bool[] dayOf = { true, false, true, false };
		float[] windOf = { 1.5f, -1.5f, 1.5f, 0f };
		float[] severityOf = { 0f, 0.6f, 0.9f, 0f };
		float[] cloudOf = { 0f, 0.5f, 0.5f, 0f };
		bool[] lanternsUpOf = { false, false, true, false };
		float[] distanceOf = { 0f, 4000f, 1000f, 0f };
		Microsoft.Xna.Framework.Color[] colorOf = { new Microsoft.Xna.Framework.Color(90, 120, 200), new Microsoft.Xna.Framework.Color(20, 20, 40), new Microsoft.Xna.Framework.Color(200, 160, 120), new Microsoft.Xna.Framework.Color(60, 60, 60) };
		for (int ni = 0; ni < EvtNames.Length; ni++)
			for (int v = 0; v < 4; v++)
			{
				sn++;
				if (sn < from || sn >= to) continue;
				string name = EvtNames[ni];
				string label = "evt." + name + ".v" + v;
				SkyManager.Instance.Reset();
				foreach (string n in EvtNames) SkyManager.Instance[n] = EvtMake(n);
				CustomSky sky = SkyManager.Instance[name];
				sky.Load();
				int seedMain = 20262509 + sn, seedSky = 20262609 + sn, seedUfo = 20262709 + sn;
				rand = new UnifiedRandom(seedMain);
				object skyRandom = AmbField(sky, "_random");
				if (skyRandom != null) AmbFieldSet(sky, "_random", new UnifiedRandom(seedSky));
				if (sky is MartianSky)
				{
					Type ufoType = typeof(MartianSky).GetNestedType("Ufo", BindingFlags.NonPublic);
					ufoType.GetField("Random", BindingFlags.Public | BindingFlags.Static).SetValue(null, new UnifiedRandom(seedUfo));
				}
				PartySky.MultipleSkyWorkaroundFix = false;
				dayTime = dayOf[v];
				time = dayOf[v] ? 27000.0 : 0.0;
				windSpeedCurrent = windOf[v];
				windSpeedTarget = windOf[v];
				cloudAlpha = cloudOf[v];
				Sandstorm.Severity = severityOf[v];
				GlobalTimeWrappedHourly = 0.25f + 0.01f * v;
				LanternNight.GenuineLanterns = false;
				LanternNight.ManualLanterns = lanternsUpOf[v];
				Vector2 clostNpc = distanceOf[v] == 0f ? Vector2.Zero : player[myPlayer].Center + new Vector2(distanceOf[v], 0f);
				Main.SceneMetrics.ClosestNPCPosition[398] = clostNpc;
				float? moonLordIntensity = Main.SceneMetrics.MoonLordSkyIntensity;
				ColorOfTheSkies = colorOf[v];
				gameMenu = false;
				gamePaused = false;
				netMode = 0;
				dayRate = 1;
				BackgroundEnabled = true;
				screenPosition = new Vector2(maxTilesX * 8f - screenWidth / 2f, (float)surfaceY[v] - screenHeight / 2f);
				string mlText = moonLordIntensity.HasValue ? FBits(moonLordIntensity.Value).ToString("x8") : "null";
				Console.WriteLine("[evt-in] " + label + " sn=" + sn + " sky=" + name + " day=" + (dayTime ? 1 : 0) + " time=" + BitConverter.DoubleToInt64Bits(time).ToString("x16")
					+ " wind=" + FBits(windSpeedCurrent).ToString("x8") + " cloud=" + FBits(cloudAlpha).ToString("x8") + " sev=" + FBits(Sandstorm.Severity).ToString("x8")
					+ " gtw=" + FBits(GlobalTimeWrappedHourly).ToString("x8") + " lup=" + (LanternNight.LanternsUp ? 1 : 0) + " mlint=" + mlText
					+ " mtx=" + maxTilesX + " mty=" + maxTilesY + " ws=" + BitConverter.DoubleToInt64Bits(worldSurface).ToString("x16")
					+ " camU=" + FBits(Main.Camera.UnscaledPosition.X).ToString("x8") + "," + FBits(Main.Camera.UnscaledPosition.Y).ToString("x8")
					+ " scrW=" + screenWidth + " scrH=" + screenHeight + " maxW=" + maxScreenW + " maxH=" + maxScreenH + " pause=" + (FocusHelper.PauseSkies ? 1 : 0) + " dayRate=" + dayRate
					+ " color=" + ColorOfTheSkies.PackedValue + " seedMain=" + seedMain + " seedSky=" + seedSky + " seedUfo=" + seedUfo);
				Console.WriteLine("[evt-camp] " + label + " sp=" + FBits(screenPosition.X).ToString("x8") + "," + FBits(screenPosition.Y).ToString("x8"));
				try { SkyManager.Instance.Activate(name); }
				catch (Exception e) { Console.WriteLine("[evt-throw] " + label + " activate " + (e.InnerException ?? e).GetType().Name + " " + (e.InnerException ?? e).Message); }
				var gt = new GameTime(TimeSpan.Zero, TimeSpan.FromTicks(166667));
				for (int k = 0; k < ticks; k++)
				{
					if (k == deactivateAt)
					{
						try { SkyManager.Instance.Deactivate(name); }
						catch (Exception e) { Console.WriteLine("[evt-throw] " + label + " deactivate " + (e.InnerException ?? e).GetType().Name); }
					}
					try { SkyManager.Instance.Update(gt); }
					catch (Exception e) { Console.WriteLine("[evt-throw] " + label + " t=" + k + " update " + (e.InnerException ?? e).GetType().Name + " " + (e.InnerException ?? e).Message); }
					Console.WriteLine("[evt-st] " + label + " t=" + k + " " + EvtScalars(name, sky));
					List<string> elements = EvtElements(name, sky);
					Console.WriteLine("[evt-arr] " + label + " t=" + k + " n=" + elements.Count + " fnv=" + EvtFnv(elements).ToString("x16"));
					if (Array.IndexOf(fullTicks, k) >= 0)
						for (int j = 0; j < elements.Count; j++) Console.WriteLine("[evt-e] " + label + " t=" + k + " i=" + j + " " + elements[j]);
					DrawRecorder.TakeDigest(out _, out _);
					DrawRecorder.Suspend = false;
					try
					{
						spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
						try
						{
							SkyManager.Instance.ResetDepthTracker();
							SkyManager.Instance.DrawToDepth(spriteBatch, 6f);
							SkyManager.Instance.DrawToDepth(spriteBatch, 4.5f);
							SkyManager.Instance.DrawToDepth(spriteBatch, 3f);
							SkyManager.Instance.DrawRemainingDepth(spriteBatch);
						}
						finally { BgEndIfOpen(); }
					}
					catch (Exception e) { Console.WriteLine("[evt-throw] " + label + " t=" + k + " draw " + (e.InnerException ?? e).GetType().Name + " " + (e.InnerException ?? e).Message); }
					BgEndIfOpen();
					DrawRecorder.TakeDigest(out long dn, out ulong dh);
					Console.WriteLine("[evt-draw] " + label + " t=" + k + " n=" + dn + " fnv=" + dh.ToString("x16"));
				}
			}
		Console.WriteLine("[evt-sweep] states " + (sn + 1) + " ticks " + ticks);
	}

	private static void AmbFieldSet(object o, string name, object value)
	{
		for (Type t = o.GetType(); t != null; t = t.BaseType)
		{
			FieldInfo fi = t.GetField(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
			if (fi != null) { fi.SetValue(o, value); return; }
		}
		throw new MissingFieldException(name);
	}

	private static void SetAmbFlag(string name, bool value)
	{
		typeof(Main).GetField(name, BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Public).SetValue(null, value);
	}

	// Plan 69 (7f6): the weather of the native client, vanilla's own calls per weather state and tick (WX_SWEEP=1; WX_FROM and
	// WX_TO slice the states). DoUpdate: Rain.MakeRain when FocusHelper.AllowRain and cloudAlpha > 0 (Main.cs 17414-17417);
	// then, in the netMode != 2 block, Main.snowing and Sandstorm.EmitDust (17426-17441). DoDraw: DrawRain (Main.cs 63647 and
	// 58278; its Rain.Update runs inside it). Not called by the probe: Main.UpdateWeather, Main.Ambience (sounds), Dust.UpdateDust
	// (so Main.snowDust and Dust.SandStormCount stay at the state's value). Each state seeds Main.rand with 20262209 + sn and clears
	// the rain and dust arrays. The tile grid is BgPattern over x < 800 and rows (depth - 60) .. (depth + 80).
	// Lines: [wx-const] (the constants), [wx-in] (the state's inputs), [wx-make] (the active rain after MakeRain), [wx-dust] (the
	// active dust after snowing and EmitDust), [wx-draw] (the DrawRain draws: count and digest), [wx-rain] (the active rain after
	// DrawRain), [wx-throw] (a call that threw), and [wx-sweep] at the end.
	private sealed class WxState
	{
		public string Label;
		public int Depth;
		public int Col;
		public float Ca;
		public bool Raining;
		public float Wind;
		public int Snow;
		public bool ZoneRain;
		public bool Surface;
		public bool Happening;
		public float Sev;
		public int DesertSand;
		public float PVelX;
		public float PVelY;
	}

	private static List<WxState> WxStates()
	{
		var list = new List<WxState>();
		float[] winds = { 0f, 0.6f, -0.9f };
		int[] cas = { 20, 50, 100 };
		foreach (int c in cas)
			foreach (float w in winds)
				list.Add(new WxState { Label = "rain.surf.c" + c + ".w" + (int)(w * 10), Depth = 150, Col = 320, Ca = c / 100f, Raining = true, Wind = w, ZoneRain = true, Surface = true });
		list.Add(new WxState { Label = "rain.surf.jump.c50", Depth = 150, Col = 320, Ca = 0.5f, Raining = true, Wind = 0.3f, ZoneRain = true, Surface = true, PVelX = 3f, PVelY = -4f });
		list.Add(new WxState { Label = "rain.surf.fall.c50", Depth = 150, Col = 600, Ca = 0.5f, Raining = true, Wind = -0.3f, ZoneRain = true, Surface = true, PVelX = -2f, PVelY = 2.5f });
		list.Add(new WxState { Label = "rain.under.c100", Depth = 200, Col = 320, Ca = 1f, Raining = true, Wind = 0f, ZoneRain = true, Surface = false });
		list.Add(new WxState { Label = "rain.zoneoff.c50", Depth = 150, Col = 150, Ca = 0.5f, Raining = false, Wind = 0.6f, ZoneRain = false, Surface = true });
		foreach (int c in new[] { 0, 30, 80 })
			foreach (float w in winds)
				list.Add(new WxState { Label = "snow.surf.c" + c + ".w" + (int)(w * 10), Depth = 150, Col = 150, Ca = c / 100f, Raining = false, Wind = w, Snow = 500, Surface = true });
		list.Add(new WxState { Label = "blizzard.c90.w8", Depth = 150, Col = 320, Ca = 0.9f, Raining = true, Wind = 0.8f, Snow = 500, ZoneRain = true, Surface = true });
		list.Add(new WxState { Label = "blizzard.c90.wm9", Depth = 150, Col = 600, Ca = 0.9f, Raining = true, Wind = -0.9f, Snow = 500, ZoneRain = true, Surface = true });
		foreach (float sev in new[] { 0.2f, 0.9f })
			foreach (float w in new[] { 0.8f, -0.8f, 0.5f })
				list.Add(new WxState { Label = "sand.surf.s" + (int)(sev * 10) + ".w" + (int)(w * 10), Depth = 150, Col = 320, Ca = 0f, Raining = false, Wind = w, Happening = true, Sev = sev, DesertSand = 500, Surface = true });
		list.Add(new WxState { Label = "sand.off.w8", Depth = 150, Col = 320, Ca = 0f, Raining = false, Wind = 0.8f, Happening = false, Sev = 0.5f, DesertSand = 500, Surface = true });
		list.Add(new WxState { Label = "sand.few.w8", Depth = 150, Col = 320, Ca = 0f, Raining = false, Wind = 0.8f, Happening = true, Sev = 0.5f, DesertSand = 50, Surface = true });
		list.Add(new WxState { Label = "dry.surf", Depth = 150, Col = 320, Ca = 0f, Raining = false, Wind = 0f, Surface = true });
		return list;
	}

	private static ulong WxHashRain()
	{
		ulong h = 14695981039346656037UL;
		int n = 0;
		for (int i = 0; i < maxRain; i++)
		{
			Rain r = rain[i];
			if (r == null || !r.active) continue;
			n++;
			h = FnvWord(h, (uint)i);
			h = FnvWord(h, r.type);
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(r.position.X));
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(r.position.Y));
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(r.velocity.X));
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(r.velocity.Y));
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(r.scale));
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(r.rotation));
			h = FnvWord(h, (uint)r.alpha);
		}
		WxCount = n;
		return h;
	}

	private static int WxCount;

	private static ulong WxHashDust(out int count)
	{
		ulong h = 14695981039346656037UL;
		int n = 0;
		for (int i = 0; i < 6000; i++)
		{
			Dust d = dust[i];
			if (d == null || !d.active) continue;
			n++;
			h = FnvWord(h, (uint)i);
			h = FnvWord(h, (uint)d.type);
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(d.position.X));
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(d.position.Y));
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(d.velocity.X));
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(d.velocity.Y));
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(d.fadeIn));
			h = FnvWord(h, d.noGravity ? 1u : 0u);
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(d.scale));
			h = FnvWord(h, (uint)BitConverter.SingleToInt32Bits(d.rotation));
			h = FnvWord(h, d.noLight ? 1u : 0u);
			h = FnvWord(h, d.noLightEmittance ? 1u : 0u);
			h = FnvWord(h, d.fullBright ? 1u : 0u);
			h = FnvWord(h, d.color.R);
			h = FnvWord(h, d.color.G);
			h = FnvWord(h, d.color.B);
			h = FnvWord(h, d.color.A);
			h = FnvWord(h, (uint)d.alpha);
			h = FnvWord(h, (uint)d.frame.X);
			h = FnvWord(h, (uint)d.frame.Y);
			h = FnvWord(h, (uint)d.frame.Width);
			h = FnvWord(h, (uint)d.frame.Height);
			h = FnvWord(h, d.firstFrame ? 1u : 0u);
		}
		count = n;
		return h;
	}

	private static void WxThrow(string label, int tick, string where, Exception e)
	{
		Exception inner = e.InnerException ?? e;
		Console.WriteLine("[wx-throw] " + label + " t=" + tick + " " + where + " " + inner.GetType().Name + " at " + inner.StackTrace.Split('\n')[0].Trim());
		wxThrowCount++;
	}

	private static int wxThrowCount;

	private void ProbeWeatherSweep()
	{
		const int ticks = 40;
		ignoreErrors = false;
		gameMenu = false;
		gamePaused = false;
		netMode = 0;
		FocusHelper.IsSelectedApplication = true;
		screenWidth = 800;
		screenHeight = 600;
		worldSurface = 150.0;
		rockLayer = 230.0;
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		if (waterfallManager == null) waterfallManager = new WaterfallManager();
		Lighting.Initialize();
		// The tile tables the collisions read (tileSolid, tileSolidTop, ...: Main.cs 6946-8579, set at Main.Initialize). Without them
		// the probe's dirt (type 1) is not solid. Pure table fills.
		try { typeof(Main).GetMethod("Initialize_TileAndNPCData2", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, null); }
		catch (Exception e) { Console.WriteLine("[wx-tiles] " + (e.InnerException ?? e).GetType().Name); }
		Console.WriteLine("[wx-tiles] tileSolid[1]=" + Main.tileSolid[1] + " tileSolidTop[1]=" + Main.tileSolidTop[1]);
		for (int x = 0; x < 800 && x < maxTilesX; x++)
			for (int y = 90; y < 280 && y < maxTilesY; y++)
			{
				if (tile[x, y] == null) tile[x, y] = new Tile();
				BgPattern(x, y);
			}
		try
		{
			typeof(AssetInitializer).GetMethod("LoadTextures", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 });
			Console.WriteLine("[sweep] LoadTextures done");
		}
		catch (Exception e)
		{
			Exception inner = e.InnerException ?? e;
			Console.WriteLine("[sweep] LoadTextures stopped: " + inner.GetType().Name + " at " + inner.StackTrace.Split('\n')[0].Trim());
		}
		try { ContentSamples.Initialize(); } catch (Exception e) { Console.WriteLine("[sweep] ContentSamples stopped: " + (e.InnerException ?? e).GetType().Name); }
		try { DrawRecorder.Name(TextureAssets.Rain.Value, "Images/Rain"); } catch (Exception e) { Console.WriteLine("[wx-rain-tex] " + (e.InnerException ?? e).GetType().Name); }
		Console.WriteLine("[wx-tex] rain " + (TextureAssets.Rain.IsLoaded ? TextureAssets.Rain.Value.Width + "x" + TextureAssets.Rain.Value.Height : "not loaded"));
		for (int i = 0; i < rain.Length; i++) if (rain[i] == null) rain[i] = new Rain();
		for (int i = 0; i <= 6000; i++) if (dust[i] == null) dust[i] = new Dust();
		var drawRain = typeof(Main).GetMethod("DrawRain", BindingFlags.NonPublic | BindingFlags.Instance);
		Console.WriteLine("[wx-const] maxRain=" + maxRain + " maxDustToDraw=" + maxDustToDraw + " maxScreenW=" + maxScreenW
			+ " maxWorldView=" + MaxWorldViewSize.X + "x" + MaxWorldViewSize.Y + " maxTiles=" + maxTilesX + "x" + maxTilesY
			+ " snowMax=" + SceneMetrics.SnowTileMax + " snowThreshold=" + SceneMetrics.SnowTileThreshold
			+ " desertThreshold=" + SceneMetrics.DesertTileThreshold + " waterStyle=" + waterStyle + " remix=" + (remixWorld ? 1 : 0)
			+ " shimmer=" + BitConverter.SingleToInt32Bits(shimmerAlpha).ToString("x8") + " tile=(" + maxTilesX + ")");
		var states = WxStates();
		int wxFrom = int.TryParse(Environment.GetEnvironmentVariable("WX_FROM"), out int fromV) ? fromV : 0;
		int wxTo = int.TryParse(Environment.GetEnvironmentVariable("WX_TO"), out int toV) ? toV : int.MaxValue;
		int ran = 0;
		for (int sn = 0; sn < states.Count; sn++)
		{
			if (sn < wxFrom || sn >= wxTo) continue;
			WxState s = states[sn];
			string label = s.Label;
			ran++;
			// The state's start: the arrays cleared (vanilla's ClearRain; the dust slots fresh), the stream seeded, the counters 0.
			Rain.ClearRain();
			for (int i = 0; i <= 6000; i++) dust[i] = new Dust();
			Dust.dCount = 0f;
			Dust.SandStormCount = 0;
			snowDust = 0;
			rand = new UnifiedRandom(20262209 + sn);
			gfxQuality = sn % 2 == 0 ? 1f : 0.5f;
			cloudAlpha = s.Ca;
			maxRaining = s.Ca;
			raining = s.Raining;
			windSpeedCurrent = s.Wind;
			windSpeedTarget = s.Wind;
			atmo = 1f;
			screenPosition = new Vector2(s.Col * 16f - screenWidth / 2f, s.Depth * 16f - screenHeight / 2f);
			player[myPlayer].velocity = new Vector2(s.PVelX, s.PVelY);
			var sm = PlayerSceneMetrics;
			sm.SurfaceAtmospherics = s.Surface;
			sm.ZoneRain = s.ZoneRain;
			sm.ZoneSandstorm = s.Happening && s.Surface && s.DesertSand > 0;
			SetBgBacking(sm, "SnowTileCount", s.Snow);
			SetBgBacking(sm, "DesertSandTileCount", s.DesertSand);
			int[] tileCounts = (int[])typeof(SceneMetrics).GetField("_tileCounts", BindingFlags.NonPublic | BindingFlags.Instance).GetValue(sm);
			Array.Clear(tileCounts, 0, tileCounts.Length);
			tileCounts[53] = s.DesertSand;
			Sandstorm.Happening = s.Happening;
			Sandstorm.Severity = s.Sev;
			bgStyle = 2;
			bgDelay = 0;
			bool sandVis = Sandstorm.ShowSandstormVisuals();
			bool danger = NPC.AnyDanger(quickBossNPCCheck: true);
			bool deerclops = NPC.IsADeerclopsNearScreen();
			Vector2 scaledSize = Camera.ScaledSize;
			Vector2 scaledPos = Camera.ScaledPosition;
			Console.WriteLine("[wx-in] " + label + " sn=" + sn + " ca=" + BitConverter.SingleToInt32Bits(cloudAlpha).ToString("x8")
				+ " mr=" + BitConverter.SingleToInt32Bits(maxRaining).ToString("x8") + " raining=" + (raining ? 1 : 0)
				+ " wsc=" + BitConverter.SingleToInt32Bits(windSpeedCurrent).ToString("x8") + " wst=" + BitConverter.SingleToInt32Bits(windSpeedTarget).ToString("x8")
				+ " atmo=" + BitConverter.SingleToInt32Bits(atmo).ToString("x8") + " gfx=" + BitConverter.SingleToInt32Bits(gfxQuality).ToString("x8")
				+ " allowRain=" + (FocusHelper.AllowRain ? 1 : 0) + " screen=" + screenWidth + "x" + screenHeight
				+ " screenPos=" + BitConverter.SingleToInt32Bits(screenPosition.X).ToString("x8") + "," + BitConverter.SingleToInt32Bits(screenPosition.Y).ToString("x8")
				+ " scaledSize=" + BitConverter.SingleToInt32Bits(scaledSize.X).ToString("x8") + "," + BitConverter.SingleToInt32Bits(scaledSize.Y).ToString("x8")
				+ " scaledPos=" + BitConverter.SingleToInt32Bits(scaledPos.X).ToString("x8") + "," + BitConverter.SingleToInt32Bits(scaledPos.Y).ToString("x8")
				+ " pvel=" + BitConverter.SingleToInt32Bits(player[myPlayer].velocity.X).ToString("x8") + "," + BitConverter.SingleToInt32Bits(player[myPlayer].velocity.Y).ToString("x8")
				+ " zoneRain=" + (sm.ZoneRain ? 1 : 0) + " surfAtmo=" + (sm.SurfaceAtmospherics ? 1 : 0) + " zoneSand=" + (sm.ZoneSandstorm ? 1 : 0)
				+ " snowTiles=" + sm.SnowTileCount + " desertSand=" + sm.DesertSandTileCount + " sandVis=" + (sandVis ? 1 : 0)
				+ " happening=" + (Sandstorm.Happening ? 1 : 0) + " sev=" + BitConverter.SingleToInt32Bits(Sandstorm.Severity).ToString("x8")
				+ " bgStyle=" + bgStyle + " bgDelay=" + bgDelay + " snowDust=" + snowDust + " sandCount=" + Dust.SandStormCount
				+ " dCount=" + BitConverter.SingleToInt32Bits(Dust.dCount).ToString("x8") + " danger=" + (danger ? 1 : 0) + " deerclops=" + (deerclops ? 1 : 0)
				+ " shimmer=" + BitConverter.SingleToInt32Bits(shimmerAlpha).ToString("x8") + " waterStyle=" + waterStyle + " cnt=" + sm.GetTileCount(53));
			for (int k = 0; k < ticks; k++)
			{
				BgEndIfOpen();
				// DoUpdate: Rain.MakeRain (Main.cs 17414-17417).
				if (FocusHelper.AllowRain && cloudAlpha > 0f)
				{
					try { Rain.MakeRain(); }
					catch (Exception e) { WxThrow(label, k, "MakeRain", e); }
				}
				ulong makeHash = WxHashRain();
				Console.WriteLine("[wx-make] " + label + " t=" + k + " n=" + WxCount + " fnv=" + makeHash.ToString("x16"));
				// DoUpdate: the netMode != 2 block (Main.cs 17425-17441): snowing, then Sandstorm.EmitDust.
				if (netMode != 2)
				{
					try { snowing(); }
					catch (Exception e) { WxThrow(label, k, "snowing", e); }
					try { Sandstorm.EmitDust(); }
					catch (Exception e) { WxThrow(label, k, "EmitDust", e); }
				}
				ulong dustHash = WxHashDust(out int dustCount);
				Console.WriteLine("[wx-dust] " + label + " t=" + k + " n=" + dustCount + " fnv=" + dustHash.ToString("x16") + " snowDust=" + snowDust + " sandCount=" + Dust.SandStormCount);
				// DoDraw: DrawRain (Main.cs 58278 and 63647): its draws are the digest; Rain.Update runs inside the loop.
				DrawRecorder.TakeDigest(out _, out _);
				try
				{
					spriteBatch.Begin();
					drawRain.Invoke(this, null);
				}
				catch (Exception e) { WxThrow(label, k, "DrawRain", e); }
				finally { BgEndIfOpen(); }
				DrawRecorder.TakeDigest(out long drawCount, out ulong drawHash);
				Console.WriteLine("[wx-draw] " + label + " t=" + k + " n=" + drawCount + " fnv=" + drawHash.ToString("x16"));
				ulong afterHash = WxHashRain();
				Console.WriteLine("[wx-rain] " + label + " t=" + k + " n=" + WxCount + " fnv=" + afterHash.ToString("x16"));
			}
		}
		Console.WriteLine("[wx-sweep] states " + ran + " of " + states.Count + " ticks " + (ran * ticks) + " throws " + wxThrowCount);
	}

	// Plan 69 (7f5): the sun, moon, stars and clouds of one tick. DoDraw's sky block (Main.cs 63400-63460) draws the stars behind
	// the surface gate and the sun and moon behind a second one; the clouds are drawn inside DrawSurfaceBG (through the DrawBG call).
	// Stars, sun and moon are invoked as vanilla's own methods (reflection), in one batch as DoDraw has them.
	private static void ProbeSkySizes()
	{
		ProbeSkyTexture("sun", () => TextureAssets.Sun.Value, "Images/Sun");
		ProbeSkyTexture("sun2", () => TextureAssets.Sun2.Value, "Images/Sun2");
		ProbeSkyTexture("sun3", () => TextureAssets.Sun3.Value, "Images/Sun3");
		ProbeSkyTexture("extra280", () => TextureAssets.Extra[280].Value, "Images/Extra_280");
		for (int m = 0; m < TextureAssets.Moon.Length; m++)
		{
			int mm = m;
			ProbeSkyTexture("moon" + mm, () => TextureAssets.Moon[mm].Value, "Images/Moon_" + mm);
		}
		ProbeSkyTexture("smiley", () => TextureAssets.SmileyMoon.Value, "Images/Moon_Smiley");
		ProbeSkyTexture("pumpkin", () => TextureAssets.PumpkinMoon.Value, "Images/Moon_Pumpkin");
		ProbeSkyTexture("snow", () => TextureAssets.SnowMoon.Value, "Images/Moon_Snow");
		for (int s = 0; s < TextureAssets.Star.Length; s++)
		{
			int ss = s;
			ProbeSkyTexture("star" + ss, () => TextureAssets.Star[ss].Value, "Images/Star_" + ss);
		}
		for (int c = 0; c < TextureAssets.Cloud.Length; c++)
		{
			int cc = c;
			ProbeSkyTexture("cloud" + cc, () => TextureAssets.Cloud[cc].Value, "Images/Cloud_" + cc);
		}
	}

	private static void ProbeSkyTexture(string key, Func<Texture2D> get, string asset)
	{
		try
		{
			Texture2D t = get();
			DrawRecorder.Name(t, asset);
			Console.WriteLine("[bg-sky-size] " + key + " " + t.Width + " " + t.Height);
		}
		catch (Exception e)
		{
			Console.WriteLine("[bg-sky-size] " + key + " " + (e.InnerException ?? e).GetType().Name);
		}
	}

	// The sweep's stars: vanilla's Star.SpawnStars(-1) (Star.cs, the world-start spawn) with the FastRandom seeded per state. The
	// vanilla call seeds from Guid.NewGuid(), so its stars differ between runs; the probe runs the same body with the seed.
	private static void ProbeCloudReset()
	{
		windSpeedCurrent = windSpeedTarget;
		for (int i = 0; i < 200; i++) cloud[i].active = false;
		for (int j = 0; j < numClouds; j++) { Cloud.addCloud(); cloud[j].Alpha = 1f; }
		for (int k = 0; k < 200; k++) cloud[k].Alpha = 1f;
	}

	private static void ProbeSpawnStars(ulong seed)
	{
		FastRandom fastRandom = new FastRandom(seed);
		int num = fastRandom.Next(200, 400);
		for (int i = 0; i < num; i++)
		{
			Main.star[i] = new Star();
			Main.star[i].position.X = fastRandom.Next(1921);
			Main.star[i].position.Y = fastRandom.Next(1201);
			Main.star[i].rotation = (float)fastRandom.Next(628) * 0.01f;
			Main.star[i].scale = (float)fastRandom.Next(70, 130) * 0.006f;
			Main.star[i].type = fastRandom.Next(0, 4);
			Main.star[i].twinkle = (float)fastRandom.Next(60, 101) * 0.01f;
			Main.star[i].twinkleSpeed = (float)fastRandom.Next(30, 110) * 0.0001f;
			Main.star[i].velocity *= 0f;
			if (fastRandom.Next(2) == 0)
			{
				Main.star[i].twinkleSpeed *= -1f;
			}
			Main.star[i].rotationSpeed = (float)fastRandom.Next(5, 50) * 0.0001f;
			if (fastRandom.Next(2) == 0)
			{
				Main.star[i].rotationSpeed *= -1f;
			}
			if (fastRandom.Next(40) == 0)
			{
				Main.star[i].scale *= 2f;
				Main.star[i].twinkleSpeed /= 2f;
				Main.star[i].rotationSpeed /= 2f;
			}
		}
		Main.numStars = num;
	}

	// The per-state seeds of the sky: the stars, the cloud array (fresh, as the sweep's states are), the cloud stream (Cloud.rand,
	// vanilla's private static UnifiedRandom, reseeded through reflection), the cloud count and the sun and moon inputs.
	private void ProbeSkyStateSeed(int sn)
	{
		Star.dayCheck = false;
		ProbeSpawnStars(20261209UL + (ulong)sn);
		for (int c = 0; c < cloud.Length; c++)
		{
			cloud[c] = new Cloud();
		}
		typeof(Cloud).GetField("rand", BindingFlags.NonPublic | BindingFlags.Static).SetValue(null, new UnifiedRandom(20261209 + sn));
		numClouds = 60;
		sunModY = (short)(sn % 11 - 5);
		moonModY = (short)(sn % 13 - 6);
		moonType = sn % 9;
		moonPhase = (sn / 9) % 8;
		starsHit = 0;
	}

	private static ulong FnvWord(ulong h, uint w)
	{
		for (int s = 0; s < 32; s += 8)
		{
			h ^= (byte)(w >> s);
			h *= 1099511628211UL;
		}
		return h;
	}

	private static uint FBits(float f) => (uint)BitConverter.SingleToInt32Bits(f);

	private static string PackC(Microsoft.Xna.Framework.Color c) => c.R + "," + c.G + "," + c.B + "," + c.A;

	private static void ProbeSkyStarLine(string label, int k)
	{
		const ulong off = 14695981039346656037UL;
		ulong pos = off, scale = off, rot = off, twk = off, typ = off, twkS = off, rotS = off, fall = off, hid = off, fade = off, vel = off, fspd = off, ftime = off;
		for (int i = 0; i < numStars; i++)
		{
			Star s = star[i];
			pos = FnvWord(FnvWord(pos, FBits(s.position.X)), FBits(s.position.Y));
			scale = FnvWord(scale, FBits(s.scale));
			rot = FnvWord(rot, FBits(s.rotation));
			twk = FnvWord(twk, FBits(s.twinkle));
			typ = FnvWord(typ, (uint)s.type);
			twkS = FnvWord(twkS, FBits(s.twinkleSpeed));
			rotS = FnvWord(rotS, FBits(s.rotationSpeed));
			fall = FnvWord(fall, s.falling ? 1u : 0u);
			hid = FnvWord(hid, s.hidden ? 1u : 0u);
			fade = FnvWord(fade, FBits(s.fadeIn));
			vel = FnvWord(FnvWord(vel, FBits(s.velocity.X)), FBits(s.velocity.Y));
			fspd = FnvWord(FnvWord(fspd, FBits(s.fallSpeed.X)), FBits(s.fallSpeed.Y));
			ftime = FnvWord(ftime, (uint)s.fallTime);
		}
		Console.WriteLine("[bg-sky-stars] " + label + " t=" + k + " n=" + numStars + " dc=" + (Star.dayCheck ? 1 : 0)
			+ " pos=" + pos.ToString("x16") + " scale=" + scale.ToString("x16") + " rot=" + rot.ToString("x16") + " twk=" + twk.ToString("x16")
			+ " typ=" + typ.ToString("x16") + " twkS=" + twkS.ToString("x16") + " rotS=" + rotS.ToString("x16") + " fall=" + fall.ToString("x16")
			+ " hid=" + hid.ToString("x16") + " fade=" + fade.ToString("x16") + " vel=" + vel.ToString("x16") + " fspd=" + fspd.ToString("x16")
			+ " ftime=" + ftime.ToString("x16"));
	}

	private static void ProbeSkyCloudLine(string label, int k)
	{
		const ulong off = 14695981039346656037UL;
		ulong pos = off, scale = off, rot = off, rS = off, sS = off, alpha = off, type = off, width = off, height = off, dir = off, kill = off, active = off;
		for (int i = 0; i < cloud.Length; i++)
		{
			Cloud c = cloud[i];
			pos = FnvWord(FnvWord(pos, FBits(c.position.X)), FBits(c.position.Y));
			scale = FnvWord(scale, FBits(c.scale));
			rot = FnvWord(rot, FBits(c.rotation));
			rS = FnvWord(rS, FBits(c.rSpeed));
			sS = FnvWord(sS, FBits(c.sSpeed));
			alpha = FnvWord(alpha, FBits(c.Alpha));
			type = FnvWord(type, (uint)c.type);
			width = FnvWord(width, (uint)c.width);
			height = FnvWord(height, (uint)c.height);
			dir = FnvWord(dir, (uint)(int)c.spriteDir);
			kill = FnvWord(kill, c.kill ? 1u : 0u);
			active = FnvWord(active, c.active ? 1u : 0u);
		}
		if (Environment.GetEnvironmentVariable("CLOUD_DUMP") == "1")
		{
			for (int i = 0; i < 24; i++)
			{
				Cloud c = cloud[i];
				Console.WriteLine("[bg-sky-cloud-dump] " + label + " t=" + k + " i=" + i + " pos=" + FBits(c.position.X).ToString("x8") + "," + FBits(c.position.Y).ToString("x8")
					+ " scale=" + FBits(c.scale).ToString("x8") + " type=" + c.type + " active=" + (c.active ? 1 : 0) + " alpha=" + FBits(c.Alpha).ToString("x8") + " w=" + c.width + " h=" + c.height);
			}
		}
		Console.WriteLine("[bg-sky-clouds] " + label + " t=" + k + " n=" + cloud.Length
			+ " pos=" + pos.ToString("x16") + " scale=" + scale.ToString("x16") + " rot=" + rot.ToString("x16") + " rS=" + rS.ToString("x16")
			+ " sS=" + sS.ToString("x16") + " alpha=" + alpha.ToString("x16") + " type=" + type.ToString("x16") + " width=" + width.ToString("x16")
			+ " height=" + height.ToString("x16") + " dir=" + dir.ToString("x16") + " kill=" + kill.ToString("x16") + " active=" + active.ToString("x16"));
	}

	private void ProbeSkyTick(string label, int sn, int k, int ti, int di, long cloudCount, ulong cloudHash)
	{
		bool gateSky = (double)screenPosition.Y < worldSurface * 16.0 + 16.0;
		bool gateSun = (double)(screenPosition.Y / 16f) < worldSurface + 2.0;
		Microsoft.Xna.Framework.Color savedSky = ColorOfTheSkies;
		// SetBackColor (Main.cs 64833) writes ColorOfTheSkies as well; the stand-in is put back after the sky draws (the bg lines keep it).
		var info = new InfoToSetBackColor
		{
			isInGameMenuOrIsServer = false,
			CorruptionBiomeInfluence = (float)SceneMetrics.EvilTileCount / (float)SceneMetrics.CorruptionTileMax,
			CrimsonBiomeInfluence = (float)SceneMetrics.BloodTileCount / (float)SceneMetrics.CrimsonTileMax,
			JungleBiomeInfluence = (float)SceneMetrics.JungleTileCount / (float)SceneMetrics.JungleTileMax,
			MushroomBiomeInfluence = 0f,
			GraveyardInfluence = GraveyardVisualIntensity,
			BloodMoonActive = bloodMoon || SceneMetrics.BloodMoonMonolith,
			LanternNightActive = LanternNight.LanternsUp
		};
		object[] setArgs = { info, Microsoft.Xna.Framework.Color.White, Microsoft.Xna.Framework.Color.White };
		typeof(Main).GetMethod("SetBackColor", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, setArgs);
		Microsoft.Xna.Framework.Color sunC = (Microsoft.Xna.Framework.Color)setArgs[1];
		Microsoft.Xna.Framework.Color moonC = (Microsoft.Xna.Framework.Color)setArgs[2];
		Microsoft.Xna.Framework.Color skyC = ColorOfTheSkies;
		float bgTop = (0f - screenPosition.Y) / ((float)worldSurface * 16f - 600f) * 200f;
		var sa = new SceneArea { bgTopY = (int)bgTop, totalHeight = screenHeight, totalWidth = screenWidth };
		bool head12 = !gameMenu && player[myPlayer].head == 12;
		Console.WriteLine("[bg-sky-in] " + label + " t=" + k + " time=" + BitConverter.DoubleToInt64Bits(time).ToString("x16") + " day=" + (dayTime ? 1 : 0)
			+ " sun=" + PackC(sunC) + " moon=" + PackC(moonC) + " sky=" + PackC(skyC) + " sunMod=" + sunModY + " moonMod=" + moonModY
			+ " moonType=" + moonType + " moonPhase=" + moonPhase + " pumpkin=" + (pumpkinMoon ? 1 : 0) + " snow=" + (snowMoon ? 1 : 0)
			+ " eclipse=" + (eclipse ? 1 : 0) + " head12=" + (head12 ? 1 : 0) + " cloudAlpha=" + FBits(cloudAlpha).ToString("x8")
			+ " atmo=" + FBits(atmo).ToString("x8") + " wind=" + FBits(windSpeedCurrent).ToString("x8") + " numStars=" + numStars
			+ " numClouds=" + numClouds + " gateSky=" + (gateSky ? 1 : 0) + " gateSun=" + (gateSun ? 1 : 0) + " sceneTop=" + sa.bgTopY
			+ " sceneW=" + sa.totalWidth + " sceneH=" + sa.totalHeight + " remix=" + (remixWorld ? 1 : 0) + " starsHit=" + starsHit
			+ " ws=" + worldSurface.ToString("R", System.Globalization.CultureInfo.InvariantCulture) + " pvx=" + FBits(player[myPlayer].velocity.X).ToString("x8")
			+ " cbg=" + FBits(cloudBGActive).ToString("x8") + " dayRate=" + dayRate + " grav=" + FBits(GraveyardVisualIntensity).ToString("x8")
			+ " maxw=" + MaxWorldViewSize.X + "," + MaxWorldViewSize.Y + " db=" + (NPC.downedBoss1 ? 1 : 0) + (NPC.downedBoss2 ? 1 : 0) + (NPC.downedBoss3 ? 1 : 0)
			+ " hm=" + (hardMode ? 1 : 0) + " crim=" + (WorldGen.crimson ? 1 : 0) + " dsw=" + (dontStarveWorld ? 1 : 0) + " tenth=" + (tenthAnniversaryWorld ? 1 : 0)
			+ " srcTime=" + time.ToString("R", System.Globalization.CultureInfo.InvariantCulture));
		DrawRecorder.Suspend = false;
		DrawRecorder.TakeDigest(out _, out _);
		long sunN = 0, starN = 0;
		ulong sunH = 0, starH = 0;
		spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
		try
		{
			if (gateSky)
			{
				typeof(Main).GetMethod("DrawStarsInBackground", BindingFlags.NonPublic | BindingFlags.Instance).Invoke(this, new object[] { sa, false });
				DrawRecorder.TakeDigest(out starN, out starH);
				if (gateSun)
				{
					typeof(Main).GetMethod("DrawSunAndMoon", BindingFlags.NonPublic | BindingFlags.Instance).Invoke(this, new object[] { sa, moonC, sunC, 0f });
					DrawRecorder.TakeDigest(out sunN, out sunH);
				}
			}
		}
		catch (Exception e)
		{
			BgThrow(label, k, "sky", e);
		}
		finally
		{
			BgEndIfOpen();
		}
		Console.WriteLine("[bg-sky-out] " + label + " t=" + k + " sunMod=" + sunModY + " moonMod=" + moonModY + " starsHit=" + starsHit);
		Console.WriteLine("[bg-sky-draw] " + label + " t=" + k + " sun=" + sunN + "/" + sunH.ToString("x16") + " stars=" + starN + "/" + starH.ToString("x16")
			+ " clouds=" + cloudCount + "/" + cloudHash.ToString("x16"));
		ProbeSkyStarLine(label, k);
		ProbeSkyCloudLine(label, k);
		ColorOfTheSkies = savedSky;
	}

	// Plan 69 (7f3): the fixed tile and wall pattern of the draw sweep, set on the cells the sweep creates (x 100..759 and the
	// rows of its five camera depths). Active tiles of type 1 on about one cell in six; the wall is 1 (not a light wall) on
	// one cell in three and 0 (a light wall, `wallLight[0]`) elsewhere. The port's checker (`BgDrawPattern`) uses the same rule.
	private static void BgPattern(int x, int y)
	{
		Tile t = tile[x, y];
		t.active((x * 5 + y * 11) % 6 == 0);
		t.type = 1;
		t.wall = (ushort)((x + y) % 3 == 0 ? 1 : 0);
	}

	// Plan 69 (7f4b): the counter and the flash are set through their private backing fields (the probe is not Main's own code).
	private static void SetBgUpdateCount(uint value)
	{
		FieldInfo fi = typeof(Main).GetField("_gameUpdateCount", BindingFlags.NonPublic | BindingFlags.Static);
		fi.SetValue(null, value);
	}

	private static void SetBgFlash(int sn, int k)
	{
		FieldInfo fi = typeof(BackgroundChangeFlashInfo).GetField("_flashPower", BindingFlags.NonPublic | BindingFlags.Instance);
		float[] arr = (float[])fi.GetValue(WorldGen.BackgroundsCache);
		for (int i = 0; i < arr.Length; i++) arr[i] = ((sn + 3 * i + k) % 6) / 5f;
	}

	private static void SetBgBacking(object o, string name, int value)
	{
		o.GetType().GetField("<" + name + ">k__BackingField", BindingFlags.NonPublic | BindingFlags.Instance).SetValue(o, value);
	}

	private static void BgThrow(string label, int tick, string where, Exception e)
	{
		Exception inner = e.InnerException ?? e;
		bgThrowCount++;
		Console.WriteLine("[bg-throw] " + label + " t=" + tick + " " + where + " " + inner.GetType().Name + " at " + inner.StackTrace.Split('\n')[0].Trim());
		string sig = where + " " + inner.GetType().Name + " " + inner.StackTrace.Split('\n')[0].Trim();
		if (bgThrowSeen.Add(sig)) Console.WriteLine("[bg-throw-stack] " + sig + " | " + inner.Message + " | " + string.Join(" | ", inner.StackTrace.Split('\n').Take(14).Select(x => x.Trim())));
	}

	private string BgDump()
	{
		var sb = new StringBuilder();
		sb.Append(" globalBrightness=").Append(BgValue(Lighting.GlobalBrightness));
		foreach (string name in BgFields)
		{
			sb.Append(' ').Append(name).Append('=');
			FieldInfo fi = typeof(Main).GetField(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Instance);
			if (fi == null) { sb.Append("missing"); continue; }
			sb.Append(BgValue(fi.GetValue(fi.IsStatic ? null : this)));
		}
		return sb.ToString();
	}

	// Plan 69 (7f1b-geo): the fields the surface geometry writes and reads (Main, then WorldGen as "WG.").
	private static readonly string[] SurfaceMainFields = {
		"bgTopY", "bgStartX", "bgStartY", "bgScale", "bgParallax", "bgWidthScaled", "ColorOfSurfaceBackgroundsModified",
		"cloudBGAlpha", "cloudBGX", "cloudBGActive", "scAdj", "atmo", "dayRate", "windSpeedCurrent", "cloudAlpha",
		"GraveyardVisualIntensity", "mouseTextColor", "invasionType", "gameMenu", "mapFullscreen", "remixWorld", "background",
		"treeBGSet1", "treeBGSet2", "treeBGSet3", "treeBGSet4", "cloudBG", "snowMntBG", "oceanBG", "mushroomBG",
		"corruptBG", "crimsonBG", "hallowBG", "snowBG", "jungleBG" };
	private static readonly string[] SurfaceWorldGenFields = { "drunkWorldGen", "remixWorldGen", "desertBG", "crimsonBG", "hallowBG", "corruptBG", "jungleBG", "snowBG", "mushroomBG", "treeBG1", "treeBG2", "treeBG3", "treeBG4" };

	private string SurfaceDump()
	{
		var sb = new StringBuilder();
		foreach (string name in SurfaceMainFields)
		{
			sb.Append(' ').Append(name).Append('=');
			FieldInfo fi = typeof(Main).GetField(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Instance);
			if (fi == null) { sb.Append("missing"); continue; }
			sb.Append(BgValue(fi.GetValue(fi.IsStatic ? null : this)));
		}
		foreach (string name in SurfaceWorldGenFields)
		{
			sb.Append(" WG.").Append(name).Append('=');
			FieldInfo fi = typeof(WorldGen).GetField(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Instance);
			if (fi == null) { sb.Append("missing"); continue; }
			sb.Append(BgValue(fi.GetValue(null)));
		}
		sb.Append(" desertPure=").Append(BgValue(desertBackgroundSet.Pure.Backgrounds)).Append(" desertPureAny=").Append(desertBackgroundSet.Pure.HasAny ? "1" : "0");
		sb.Append(" desertCorrupt=").Append(BgValue(desertBackgroundSet.Corrupt.Backgrounds)).Append(" desertCorruptAny=").Append(desertBackgroundSet.Corrupt.HasAny ? "1" : "0");
		sb.Append(" desertCrimson=").Append(BgValue(desertBackgroundSet.Crimson.Backgrounds)).Append(" desertCrimsonAny=").Append(desertBackgroundSet.Crimson.HasAny ? "1" : "0");
		sb.Append(" desertHallow=").Append(BgValue(desertBackgroundSet.Hallow.Backgrounds)).Append(" desertHallowAny=").Append(desertBackgroundSet.Hallow.HasAny ? "1" : "0");
		sb.Append(" holyTileCount=").Append(PlayerSceneMetrics.HolyTileCount).Append(" hallowTileThreshold=").Append(SceneMetrics.HallowTileThreshold).Append(" hallowTileMax=").Append(SceneMetrics.HallowTileMax);
		sb.Append(" allowSkyMovement=").Append(FocusHelper.AllowSkyMovement ? "1" : "0");
		sb.Append(" processCloudAlpha=").Append(BgValue(SkyManager.Instance.ProcessCloudAlpha()));
		// Plan 69 (7f1b-geo-layers): the layers' inputs that are not in the lines above. The camera's scaled position is
		// screenPosition plus the view matrix's translation (Camera.ScaledPosition, read by the dirt layer).
		sb.Append(" drawToScreen=").Append(drawToScreen ? "1" : "0");
		sb.Append(" offScreenRange=").Append(BgValue(offScreenRange));
		sb.Append(" caveParallax=").Append(BgValue(caveParallax));
		sb.Append(" camScaledX=").Append(BgValue(Main.Camera.ScaledPosition.X));
		sb.Append(" camScaledY=").Append(BgValue(Main.Camera.ScaledPosition.Y));
		return sb.ToString();
	}

	private static string BgValue(object v)
	{
		var ic = System.Globalization.CultureInfo.InvariantCulture;
		if (v is Array arr)
		{
			var parts = new List<string>();
			foreach (object item in arr) parts.Add(BgValue(item));
			return string.Join(",", parts);
		}
		if (v is float f) return f.ToString("R", ic);
		if (v is double d) return d.ToString("R", ic);
		if (v is Microsoft.Xna.Framework.Color c) return c.PackedValue.ToString(ic);
		if (v is bool b) return b ? "1" : "0";
		return Convert.ToString(v, ic);
	}

	// Plan 69 (7c part 5, snapshot data): the localAI[] on entry to FindFrame (`pa0`..`pa3`, the snapshot's `local_ai_pre`) and
	// after it (`pl0`..`pl3`), with life, lifeMax and Main.WindForVisuals, on every [frame-seq] line.
	private static string PreLocalAI(NPC n)
	{
		var ic = System.Globalization.CultureInfo.InvariantCulture;
		return " pa0=" + n.localAI[0].ToString("R", ic) + " pa1=" + n.localAI[1].ToString("R", ic) + " pa2=" + n.localAI[2].ToString("R", ic) + " pa3=" + n.localAI[3].ToString("R", ic);
	}

	private static string PostState(NPC n)
	{
		var ic = System.Globalization.CultureInfo.InvariantCulture;
		return " pl0=" + n.localAI[0].ToString("R", ic) + " pl1=" + n.localAI[1].ToString("R", ic) + " pl2=" + n.localAI[2].ToString("R", ic) + " pl3=" + n.localAI[3].ToString("R", ic)
			+ " ng=" + (n.noGravity ? 1 : 0) + " life=" + n.life + " lifeMax=" + n.lifeMax + " wind=" + Main.WindForVisuals.ToString("R", ic) + " rotOut=" + n.rotation.ToString("R", ic);
	}

	private static int CountActiveDust(int lo, int hi)
	{
		int c = 0;
		for (int i = 0; i < Main.dust.Length; i++)
			if (Main.dust[i] != null && Main.dust[i].active && Main.dust[i].type >= lo && Main.dust[i].type <= hi) c++;
		return c;
	}

	private static int CountActiveGore(int lo, int hi)
	{
		int c = 0;
		for (int i = 0; i < Main.gore.Length; i++)
			if (Main.gore[i] != null && Main.gore[i].active && Main.gore[i].type >= lo && Main.gore[i].type <= hi) c++;
		return c;
	}

	private static int frame_count_probe(int npcType)
	{
		return Main.npcFrameCount[npcType];
	}

	private static string PoseJson(WorldUIAnchor a)
	{
		Entity e = a.entity;
		return "{\"top_x\":" + Fb(e.Top.X) + ",\"visual_y\":" + Fb(e.VisualPosition.Y) + ",\"direction\":" + e.direction + ",\"width\":" + e.width + "}";
	}

	// Plan 70 (8c2a part 2; UI_STATE=barsclassic, barsfancy, barsfancytext, barshorizontal, barshorizontaltext, barshorizontalfull,
	// breath, lava, buffs): the resource bars (layer 25, GUIBarsDraw: the set chosen by its config key, then the breath and the
	// buffs), on the in-world fixture's screen (5900, 4400), mouse (300, 200). The local player: statLifeMax 420 (four fruit hearts:
	// (420 - 400) / 5), statLifeMax2 440 (20 bonus life), statLife 317; statManaMax2 200, statMana 130. Breath 60 of 200 (drowning,
	// state breath), or lavaWet with lavaTime 250 of 600 at full breath (state lava). Buffs 1, 3, 26, 28 in slots 0 to 3 with 7200,
	// 5400, 600 and 150 ticks (every state). The set is chosen through its private SetActive, as Configuration_OnLoad does, after
	// LoadContent (the default set is New). Main.CursorColor (the frame's own update) sets cursorScale; mouseTextColor is 230.
	private void ProbeBarsFixture(string state)
	{
		screenPosition = new Microsoft.Xna.Framework.Vector2(5900f, 4400f);
		mouseX = 300;
		mouseY = 200;
		Terraria.GameInput.PlayerInput.CacheZoomableValues();
		player[0].spectating = -1;
		ResourceSetsManager.LoadContent((AssetRequestMode)1);
		string setKey = "New";
		switch (state)
		{
			case "barsclassic": setKey = "Default"; break;
			case "barsfancy": setKey = "New"; break;
			case "barsfancytext": setKey = "NewWithText"; break;
			case "barshorizontal": setKey = "HorizontalBars"; break;
			case "barshorizontaltext": setKey = "HorizontalBarsWithText"; break;
			case "barshorizontalfull": setKey = "HorizontalBarsWithFullText"; break;
		}
		typeof(PlayerResourceSetsManager).GetMethod("SetActive", BindingFlags.NonPublic | BindingFlags.Instance).Invoke(ResourceSetsManager, new object[] { setKey });
		CursorColor();
		mouseTextColor = 230;
		Player p = player[0];
		p.statLifeMax = 420; p.statLifeMax2 = 440; p.statLife = 317;
		p.statManaMax2 = 200; p.statMana = 130;
		p.breath = 200; p.breathMax = 200; p.lavaTime = 0; p.lavaMax = 0; p.lavaWet = false; p.honeyWet = false;
		if (state == "breath") p.breath = 60;
		if (state == "lava") { p.lavaWet = true; p.lavaMax = 600; p.lavaTime = 250; }
		int[] buffTypes = { 1, 3, 26, 28 };
		int[] buffTimes = { 7200, 5400, 600, 150 };
		for (int k = 0; k < buffTypes.Length; k++) { p.buffType[k] = buffTypes[k]; p.buffTime[k] = buffTimes[k]; }
		Console.WriteLine("[ui-record] bars set=" + setKey + " cursorScale=" + cursorScale + " mouseTextColor=" + mouseTextColor
			+ " life=" + p.statLife + "/" + p.statLifeMax + "/" + p.statLifeMax2 + " mana=" + p.statMana + "/" + p.statManaMax2
			+ " breath=" + p.breath + "/" + p.breathMax + " lava=" + p.lavaTime + "/" + p.lavaMax + " lavaWet=" + p.lavaWet
			+ " ghost=" + p.ghost + " dead=" + p.dead + " gfxOffY=" + p.gfxOffY + " top=" + p.Top.X + "," + p.Top.Y + " height=" + p.height);
	}

	// Plan 70 (8c2b part 2; UI_STATE=settingsinv, ctrlhint, ctrlhintspec, ctrlhintearly, infoall, infohide, infoinv, infocal,
	// infoinvhover, builder, builderfew, builderhover): the settings button (layer 29), the control hints (29B), the info accessories
	// (28) and the builder toggles (31) on the in-world fixture's screen (5900, 4400); mouse (300, 200) unless UI_MOUSE=x,y.
	// settingsinv: the inventory open (the button's inventory branch). ctrlhint: the local player dead for 70 ticks (CanDeathSpectate)
	// with player 1 alive and active (the button's dead branch is in the same record); ctrlhintspec: alive, spectating player 1;
	// ctrlhintearly: dead for 10 ticks (no hint). infoall: every accessory, time 13500 (watch), moon phase 3, hideInfo all false;
	// infohide: hideInfo[0] and [3]; infoinv: the inventory open with six accessories and hideInfo[3] (the icons, dimmed when hidden);
	// infocal: night with a blood moon (the calendar's icon 8) and the watch; infoinvhover: infoinv with the mouse on UI_MOUSE.
	// builder: the inventory open with every toggle (ruler, grid, actuation device, paint sprayer, wires, torches), mixed statuses;
	// builderfew: ruler, grid and the block replacer only; builderhover: builder with the mouse on UI_MOUSE.
	private void ProbeInWorld2Fixture(string state)
	{
		screenPosition = new Microsoft.Xna.Framework.Vector2(5900f, 4400f);
		mouseX = 300;
		mouseY = 200;
		string um = Environment.GetEnvironmentVariable("UI_MOUSE");
		if (um != null) { var parts = um.Split(','); mouseX = int.Parse(parts[0]); mouseY = int.Parse(parts[1]); }
		Terraria.GameInput.PlayerInput.CacheZoomableValues();
		mouseTextColor = 230;
		Player p = player[0];
		p.spectating = -1;
		time = 13500.0; dayTime = true; moonPhase = 3; bloodMoon = false; eclipse = false;
		worldSurface = 300.0; rockLayer = 400.0;
		for (int k = 0; k < p.hideInfo.Length; k++) p.hideInfo[k] = false;
		if (state.StartsWith("ctrlhint"))
		{
			player[1] = new Player();
			player[1].active = true;
			player[1].whoAmI = 1;
			player[1].position = p.position + new Microsoft.Xna.Framework.Vector2(200f, 0f);
			if (state == "ctrlhintspec") p.spectating = 1;
			else { p.dead = true; p.ghost = false; p.deadTime = state == "ctrlhintearly" ? 10 : 70; }
		}
		if (state == "settingsinv") playerInventory = true;
		if (state.StartsWith("info"))
		{
			p.accWatch = 3; p.accWatchTime = 0.0; p.accCompass = 1; p.accDepthMeter = 1; p.accCalendar = true; p.accStopwatch = true;
			if (state == "infoall" || state == "infohide")
			{
				p.accWeatherRadio = true; p.accFishFinder = true; p.accOreFinder = true; p.accCritterGuide = true; p.accThirdEye = true;
				p.accJarOfSouls = true; p.accDreamCatcher = true;
			}
			if (state == "infoinv" || state == "infoinvhover") { playerInventory = true; p.accFishFinder = true; p.hideInfo[3] = true; }
			if (state == "infohide") { p.hideInfo[0] = true; p.hideInfo[3] = true; }
			if (state == "infocal") { dayTime = false; bloodMoon = true; time = 6000.0; p.accStopwatch = false; p.accCompass = 0; p.accDepthMeter = 0; }
		}
		if (state.StartsWith("builder"))
		{
			playerInventory = true;
			p.rulerLine = true; p.rulerGrid = true;
			for (int k = 0; k < 12; k++) p.builderAccStatus[k] = 0;
			if (state != "builderfew")
			{
				p.InfoAccMechShowWires = true; p.autoPaint = true; p.autoActuator = true; p.unlockedBiomeTorches = true;
				int[] st = { 0, 1, 0, 1, 1, 2, 3, 0, 1, 1, 1, 0 };
				for (int k = 0; k < 12; k++) p.builderAccStatus[k] = st[k];
			}
		}
		Console.WriteLine("[ui-record] inworld2 state=" + state + " mouse=" + mouseX + "," + mouseY + " dead=" + p.dead + " deadTime=" + p.deadTime + " spectating=" + p.spectating
			+ " CanDeathSpectate=" + p.CanDeathSpectate + " playerInventory=" + playerInventory + " extraSlots=" + p.GetAmountOfExtraAccessorySlotsToShow()
			+ " maxTilesX=" + maxTilesX + " maxTilesY=" + maxTilesY + " mouseTextColor=" + mouseTextColor + " pos=" + p.position.X + "," + p.position.Y + " size=" + p.width + "x" + p.height);
	}

	// Plan 70 (8d1a1; UI_STATE=hotbar1, env UI_INV_SCALE=<float>, default 0.85 = vanilla's Main.inventoryScale): the ten hotbar
	// slots with mixed items for ItemSlot.Draw contexts 13 and 36 (the selected slot, selectedItem 2, is also drawn as context 36 by
	// the hotbar layer). Probe-only fixture: vanilla's own fields, set the way the input does. Prints one [slot-fixture] line per
	// slot (the port's inputs, and the host's hotbar count from SimHost.HotbarCountOf on this inventory) and one [slot-client] line
	// (the client values the draw reads: inventoryScale, mouseTextColor, invAlpha, essScale, gFade, the disco colour, inventoryBack).
	private void ProbeHotbarFixture(string state)
	{
		string sc = Environment.GetEnvironmentVariable("UI_INV_SCALE");
		inventoryScale = sc == null ? 0.85f : float.Parse(sc, System.Globalization.CultureInfo.InvariantCulture);
		mouseTextColor = 230;
		Player p = player[0];
		p.spectating = -1;
		{
			// selectedItem is read-only: the struct's private `selected` is set by reflection (a probe-only fixture)
			object boxed = p.selectedItemState;
			boxed.GetType().GetField("selected", BindingFlags.NonPublic | BindingFlags.Instance).SetValue(boxed, HotbarSelSlot(state));
			p.selectedItemState = (Player.SelectedItemState)boxed;
		}
		if (state == "hotbar2")
		{
			// hotbar2: an active override (HasActiveOverride), so the hotbar layer draws the selected overlay (context 36) and
			// the selected slot's own flag is off (ItemSlot.cs 2101). The override is the struct's private `overridden` (probe-only).
			object boxed = p.selectedItemState;
			boxed.GetType().GetField("overridden", BindingFlags.NonPublic | BindingFlags.Instance).SetValue(boxed, 5);
			p.selectedItemState = (Player.SelectedItemState)boxed;
		}
		if (state == "hotbarover")
		{
			// hotbarover: an override from a selectedItem past the bar (12): the layer draws the selected overlay (context 36) and the
			// name of inventory[12] (an Iron Broadsword with prefix 3). The override is the struct's private `overridden` (probe-only).
			object boxed = p.selectedItemState;
			boxed.GetType().GetField("overridden", BindingFlags.NonPublic | BindingFlags.Instance).SetValue(boxed, 12);
			p.selectedItemState = (Player.SelectedItemState)boxed;
			p.inventory[12].SetDefaults(ItemID.IronBroadsword); p.inventory[12].prefix = 3;
		}
		// The hotbar lock (hbLocked): on for hotbarlock, off otherwise. hotbarlockhover puts the mouse on the lock icon (pivot 40,60).
		p.hbLocked = state == "hotbarlock";
		if (state == "hotbarlockhover") { mouseX = 45; mouseY = 90; Terraria.GameInput.PlayerInput.CacheZoomableValues(); }
		p.potionDelay = 30; p.potionDelayTime = 60; p.manaPotionDelay = 150;
		p.inventory[0].SetDefaults(ItemID.Torch); p.inventory[0].stack = 999; p.inventory[0].favorited = true;
		p.inventory[1].SetDefaults(ItemID.WoodenBow);
		p.inventory[20].SetDefaults(ItemID.WoodenArrow); p.inventory[20].stack = 150;
		p.inventory[2].SetDefaults(ItemID.ReinforcedFishingPole);
		p.inventory[21].SetDefaults(ItemID.Worm); p.inventory[21].stack = 15;
		p.inventory[3].SetDefaults(832);
		p.inventory[4].SetDefaults(1071);
		p.inventory[30].SetDefaults(ItemID.RedPaint); p.inventory[30].stack = 40;
		p.inventory[5].SetDefaults(ItemID.HealingPotion); p.inventory[5].stack = 30;
		p.inventory[6].SetDefaults(ItemID.ManaPotion); p.inventory[6].stack = 20;
		p.inventory[7].SetDefaults(ItemID.IronBroadsword); p.inventory[7].newAndShiny = true;
		p.inventory[8].SetDefaults(ItemID.CopperShortsword); p.inventory[8].prefix = 3; p.inventory[8].color = new Microsoft.Xna.Framework.Color(255, 128, 0, 255);
		if (state == "hotbar3")
		{
			// hotbar3: the count rules hotbar1 does not cover: a flexible tile wand (Coral, 275: the host's
			// TryGetFlexibleWandAvailableUsageCount) in slot 0, and a DD2 summon (DD2FlameburstTowerT1Popper, 3818, DecidesDD2Summon: the energy crystals 3822 in the
			// inventory, stack 7, plus one) in slot 9. Probe-only fixture.
			p.inventory[0].SetDefaults(275); p.inventory[0].favorited = true;
			p.inventory[9].SetDefaults(3818);
			p.inventory[40].SetDefaults(3822); p.inventory[40].stack = 7;
		}
		// slot 9 stays an empty Item (type 0) in hotbar1 and hotbar2
		for (int k = 0; k < 10; k++)
		{
			Item it = p.inventory[k];
			int hc = Terraria.PortDiag.SimHost.HotbarCountOf(p, p.inventory, k);
			Console.WriteLine("[slot-fixture] " + k + " type=" + it.type + " stack=" + it.stack + " favorited=" + (it.favorited ? 1 : 0)
				+ " newAndShiny=" + (it.newAndShiny ? 1 : 0) + " potion=" + (it.potion ? 1 : 0) + " healMana=" + it.healMana + " alpha=" + it.alpha
				+ " glowMask=" + it.glowMask + " shoot=" + it.shoot + " dye=" + it.dye + " color=" + it.color.R + "," + it.color.G + "," + it.color.B + "," + it.color.A
				+ " prefix=" + it.prefix + " hotbarCount=" + hc + " animated=" + (Main.itemAnimations[it.type] != null ? 1 : 0));
		}
		Console.WriteLine("[slot-client] inventoryScale=" + inventoryScale + " selected=" + p.selectedItemState.Selected + " override=" + (p.selectedItemState.HasActiveOverride ? 1 : 0)
			+ " hotbar=" + p.selectedItemState.Hotbar + " mouseTextColor=" + mouseTextColor + " invAlpha=" + invAlpha + " essScale=" + essScale
			+ " gFade=" + gFade + " disco=" + DiscoR + "," + DiscoG + "," + DiscoB + " inventoryBack=" + inventoryBack.R + "," + inventoryBack.G + "," + inventoryBack.B + "," + inventoryBack.A
			+ " miscCounter=" + p.miscCounter + " highlightNew=" + (Terraria.UI.ItemSlot.Options.HighlightNewItems ? 1 : 0) + " mouseItemAir=" + (mouseItem.IsAir ? 1 : 0)
			+ " potionDelay=" + p.potionDelay + "/" + p.potionDelayTime + " manaPotionDelay=" + p.manaPotionDelay + " doGlowingMouseItemDraw=" + (DoGlowingMouseItemDraw ? 1 : 0));
		// Plan 70 (8d1a2): the hotbar layer's own inputs (GUIHotbarDrawInner): every slot, the selected item, the frame's values, the
		// fallback name (Lang.inter[37]) and the hotbar gates. Read by tools/ui-hotbar-check.py into the test's fixture.
		for (int k = 0; k < 10; k++) PrintHbItem("[hb-slot] k=" + k, p.inventory[k], k);
		int hbSel = p.selectedItemState.Selected;
		PrintHbItem("[hb-sel] index=" + hbSel, p.inventory[hbSel], hbSel);
		Console.WriteLine("[hb-client] uiScale=" + UIScale.ToString("R", System.Globalization.CultureInfo.InvariantCulture) + " sel=" + hbSel + " override=" + (p.selectedItemState.HasActiveOverride ? 1 : 0) + " hotbar=" + p.selectedItemState.Hotbar
			+ " mouseText=" + mouseTextColor + " invBack=" + inventoryBack.R + "," + inventoryBack.G + "," + inventoryBack.B + "," + inventoryBack.A
			+ " essScale=" + essScale + " gFade=" + gFade + " disco=" + DiscoR + "," + DiscoG + "," + DiscoB + " doGlow=" + (DoGlowingMouseItemDraw ? 1 : 0)
			+ " mouse=" + mouseX + "," + mouseY + " mouseLeft=" + (mouseLeft ? 1 : 0) + " hbLocked=" + (p.hbLocked ? 1 : 0)
			+ " ignoreMouse=" + (Terraria.GameInput.PlayerInput.IgnoreMouseInterface ? 1 : 0) + " controlTorch=" + (p.controlTorch ? 1 : 0) + " channel=" + (p.channel ? 1 : 0)
			+ " blockMouse=" + (blockMouse ? 1 : 0) + " playerInventory=" + (playerInventory ? 1 : 0) + " ghost=" + (p.ghost ? 1 : 0) + " spectating=" + p.spectating
			+ " potionDelay=" + p.potionDelay + " potionDelayTime=" + p.potionDelayTime + " manaPotionDelay=" + p.manaPotionDelay
			+ " fallback=" + Lang.inter[37].Value);
		Console.WriteLine("[hb-frame] 0 sel=" + hbSel + " override=" + (p.selectedItemState.HasActiveOverride ? 1 : 0));
	}

	// Plan 70 (8d1a2): the helpers of the hotbar states. The selected slot of a state; a hotbar item's fixture line (the record's fields
	// as the slot print of the 8d1a1 fixture, the host's count, and AffixName, last on the line); the selected slot moved mid-run.
	private static int HotbarSelSlot(string state)
	{
		if (state.StartsWith("hotbarsel")) return int.Parse(state.Substring("hotbarsel".Length));
		return state == "hotbarover" ? 12 : 2;
	}

	private void PrintHbItem(string tag, Item it, int slot)
	{
		int hc = Terraria.PortDiag.SimHost.HotbarCountOf(player[0], player[0].inventory, slot);
		Console.WriteLine(tag + " type=" + it.type + " stack=" + it.stack + " favorited=" + (it.favorited ? 1 : 0)
			+ " newAndShiny=" + (it.newAndShiny ? 1 : 0) + " potion=" + (it.potion ? 1 : 0) + " healMana=" + it.healMana + " alpha=" + it.alpha
			+ " glowMask=" + it.glowMask + " shoot=" + it.shoot + " dye=" + it.dye + " color=" + it.color.R + "," + it.color.G + "," + it.color.B + "," + it.color.A
			+ " prefix=" + it.prefix + " rare=" + it.rare + " expert=" + (it.expert ? 1 : 0) + " hotbarCount=" + hc + " animated=" + (Main.itemAnimations[it.type] != null ? 1 : 0)
			+ " affix=" + it.AffixName());
	}

	private void SetHotbarSelected(int n)
	{
		object boxed = player[0].selectedItemState;
		boxed.GetType().GetField("selected", BindingFlags.NonPublic | BindingFlags.Instance).SetValue(boxed, n);
		player[0].selectedItemState = (Player.SelectedItemState)boxed;
	}

	// One layer of the list by its name, drawn as the layer loop draws it (its own zoom, Begin and End).
	private void DrawLayerNamed(string name)
	{
		var layers = (System.Collections.IList)typeof(Main).GetField("_gameInterfaceLayers", BindingFlags.NonPublic | BindingFlags.Instance).GetValue(this);
		foreach (object layer in layers)
		{
			if ((string)layer.GetType().GetField("Name").GetValue(layer) != name) continue;
			var scale = (Terraria.UI.InterfaceScaleType)layer.GetType().GetField("ScaleType").GetValue(layer);
			Matrix transform;
			if (scale == Terraria.UI.InterfaceScaleType.Game) { Terraria.GameInput.PlayerInput.SetZoom_World(); transform = GameViewMatrix.ZoomMatrix; }
			else if (scale == Terraria.UI.InterfaceScaleType.UI) { Terraria.GameInput.PlayerInput.SetZoom_UI(); transform = UIScaleMatrix; }
			else { Terraria.GameInput.PlayerInput.SetZoom_Unscaled(); transform = Matrix.Identity; }
			spriteBatch.Begin(SpriteSortMode.Deferred, Microsoft.Xna.Framework.Graphics.BlendState.AlphaBlend, Microsoft.Xna.Framework.Graphics.SamplerState.PointClamp, null, null, null, transform);
			layer.GetType().GetMethod("DrawSelf", BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Instance).Invoke(layer, null);
			spriteBatch.End();
			return;
		}
	}

	// Plan 70 (8d1a2; after the layer loop): hotbarlock, hotbarlockoff and hotbarlockhover draw the lock icon as its own record section
	// (DrawHotbarLockIcon(40, 60, false) under the UI zoom: the call is private, so by reflection); hotbarscale draws eight more frames
	// of the hotbar layer, with the selected slot moved from 2 to 7 at frame 5, so the client's hotbarScale carries between frames.
	private void ProbeHotbarExtras(string uiState)
	{
		if (uiState == "hotbarlock" || uiState == "hotbarlockoff" || uiState == "hotbarlockhover")
		{
			Terraria.PortDiag.DrawRecorder.Layer("DrawHotbarLockIcon");
			Terraria.GameInput.PlayerInput.SetZoom_UI();
			spriteBatch.Begin(SpriteSortMode.Deferred, Microsoft.Xna.Framework.Graphics.BlendState.AlphaBlend, Microsoft.Xna.Framework.Graphics.SamplerState.PointClamp, null, null, null, UIScaleMatrix);
			typeof(Main).GetMethod("DrawHotbarLockIcon", BindingFlags.NonPublic | BindingFlags.Instance).Invoke(this, new object[] { 40, 60, false });
			spriteBatch.End();
			Console.WriteLine("[hb-lock] pivot=40,60 push=0 hbLocked=" + (player[0].hbLocked ? 1 : 0) + " mouse=" + mouseX + "," + mouseY + " mouseLeft=" + (mouseLeft ? 1 : 0)
				+ " mouseLeftRelease=" + (mouseLeftRelease ? 1 : 0) + " ignoreMouse=" + (Terraria.GameInput.PlayerInput.IgnoreMouseInterface ? 1 : 0));
		}
		if (uiState == "hotbarscale")
		{
			for (int f = 1; f <= 8; f++)
			{
				if (f == 5) SetHotbarSelected(7);
				Console.WriteLine("[hb-frame] " + f + " sel=" + player[0].selectedItemState.Selected + " override=" + (player[0].selectedItemState.HasActiveOverride ? 1 : 0));
				DrawLayerNamed("Vanilla: Hotbar");
			}
		}
	}

	// Plan 70 (8d1b1; UI_STATE=invgrid, invammo, invtrash, invtrashfull): the inventory grid (ItemSlot contexts 0), the ammo row
	// (context 2) and the trash slot (context 6), each drawn as its own record section. The grid and ammo loops are the draw calls of
	// DrawInventory (Main.cs 41905-41926, 42652-42672) with the same positions, scales and order; the mouse branches there are input
	// (mouseInterface, Handle), so the mouse is kept off every slot and no Handle runs. The trash slot is vanilla's own
	// DrawTrashItemSlot(0, 0), called by reflection (it is private). The main loop draws no Inventory layer (playerInventory is off),
	// so the sections are the only inventory draws. Probe-only fixture: vanilla's own fields. Prints [inv-slot] lines (the port's
	// inputs, the same fields as [hb-slot]) and one [inv-client] line (the client values and layout flags the draws read).
	private void ProbeInvFixture(string state)
	{
		mouseX = 0; mouseY = 0;
		playerInventory = false;
		Player p = player[0];
		p.spectating = -1;
		p.potionDelay = 30; p.potionDelayTime = 60; p.manaPotionDelay = 150;
		if (state == "invgrid")
		{
			p.inventory[0].SetDefaults(ItemID.Torch); p.inventory[0].stack = 999; p.inventory[0].favorited = true;
			p.inventory[1].SetDefaults(ItemID.WoodenBow);
			p.inventory[2].SetDefaults(ItemID.ReinforcedFishingPole);
			p.inventory[3].SetDefaults(832);
			p.inventory[4].SetDefaults(1071);
			p.inventory[5].SetDefaults(ItemID.HealingPotion); p.inventory[5].stack = 30;
			p.inventory[6].SetDefaults(ItemID.ManaPotion); p.inventory[6].stack = 20;
			p.inventory[8].SetDefaults(ItemID.CopperShortsword); p.inventory[8].prefix = 3; p.inventory[8].color = new Microsoft.Xna.Framework.Color(255, 128, 0, 255);
			p.inventory[10].SetDefaults(ItemID.WoodenArrow); p.inventory[10].stack = 150; p.inventory[10].favorited = true;
			p.inventory[11].SetDefaults(ItemID.RedPaint); p.inventory[11].stack = 40;
			p.inventory[23].SetDefaults(ItemID.IronBroadsword); p.inventory[23].prefix = 3;
			p.inventory[34].SetDefaults(ItemID.Worm); p.inventory[34].stack = 15;
			p.inventory[45].SetDefaults(ItemID.CopperShortsword); p.inventory[45].stack = 1;
			p.inventory[49].SetDefaults(ItemID.Torch); p.inventory[49].stack = 2;
		}
		if (state == "invammo")
		{
			p.inventory[54].SetDefaults(ItemID.WoodenArrow); p.inventory[54].stack = 150;
			p.inventory[55].SetDefaults(ItemID.MusketBall); p.inventory[55].stack = 99; p.inventory[55].favorited = true;
			p.inventory[57].SetDefaults(ItemID.Worm); p.inventory[57].stack = 15; p.inventory[57].color = new Microsoft.Xna.Framework.Color(0, 200, 90, 255);
		}
		if (state == "invtrashfull") p.trashItem.SetDefaults(ItemID.WoodenBow);
		if (state == "invtrash") p.trashItem = new Item();
		Func<string, Item, int, string> line = (tag, it, k) => tag + " type=" + it.type + " stack=" + it.stack + " favorited=" + (it.favorited ? 1 : 0)
			+ " newAndShiny=" + (it.newAndShiny ? 1 : 0) + " potion=" + (it.potion ? 1 : 0) + " healMana=" + it.healMana + " alpha=" + it.alpha
			+ " glowMask=" + it.glowMask + " shoot=" + it.shoot + " dye=" + it.dye + " color=" + it.color.R + "," + it.color.G + "," + it.color.B + "," + it.color.A
			+ " prefix=" + it.prefix + " rare=" + it.rare + " expert=" + (it.expert ? 1 : 0) + " hotbarCount=-1 animated=" + (Main.itemAnimations[it.type] != null ? 1 : 0)
			+ " affix=" + it.AffixName();
		if (state == "invgrid") for (int k = 0; k < 50; k++) Console.WriteLine(line("[inv-slot] grid k=" + k, p.inventory[k], k));
		if (state == "invammo") for (int k = 54; k < 58; k++) Console.WriteLine(line("[inv-slot] ammo k=" + k, p.inventory[k], k));
		Console.WriteLine(line("[inv-slot] trash k=0", p.trashItem, 0));
		var glowTime = typeof(Terraria.UI.ItemSlot).GetField("inventoryGlowTime", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null) as int[];
		var pulses = typeof(Terraria.UI.ItemSlot).GetField("playerSlotPulseEffects", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null) as Array;
		int glowSet = 0, pulseSet = 0;
		foreach (int g in glowTime) if (g > 0) glowSet++;
		foreach (object pe in pulses) if ((bool)pe.GetType().GetProperty("IsActive").GetValue(pe)) pulseSet++;
		// GetBuilderAccsCountToShow (private: by reflection, probe only); its out value is the drawn icon count (pushSideToolsUp at >= 10).
		var gbac = typeof(Main).GetMethod("GetBuilderAccsCountToShow", BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Instance | BindingFlags.Static);
		object[] gbacArgs = { p, 0, 0, 0 };
		gbac.Invoke(gbac.IsStatic ? null : this, gbacArgs);
		int pushCount = (int)gbacArgs[3];
		Console.WriteLine("[inv-client] mouseTextColor=" + mouseTextColor + " invAlpha=" + invAlpha + " essScale=" + essScale + " gFade=" + gFade
			+ " disco=" + DiscoR + "," + DiscoG + "," + DiscoB + " inventoryBack=" + inventoryBack.R + "," + inventoryBack.G + "," + inventoryBack.B + "," + inventoryBack.A
			+ " mouseItemAir=" + (mouseItem.IsAir ? 1 : 0) + " doGlowingMouseItemDraw=" + (DoGlowingMouseItemDraw ? 1 : 0)
			+ " glowTimeSet=" + glowSet + " pulseActive=" + pulseSet + " highlightNew=" + (Terraria.UI.ItemSlot.Options.HighlightNewItems ? 1 : 0)
			+ " anyoneToSpectate=" + (p.AnyoneToSpectate() ? 1 : 0) + " builderCount=" + pushCount + " pushSideToolsUp=" + (pushCount >= 10 ? 1 : 0)
			+ " mouse=" + mouseX + "," + mouseY + " ghost=" + (p.ghost ? 1 : 0) + " playerInventory=" + (playerInventory ? 1 : 0));
	}

	// Plan 70 (8d1b1; after the layer loop): the three inventory sections (see ProbeInvFixture). Each draws under the UI zoom.
	private void ProbeInvExtras(string uiState)
	{
		if (!uiState.StartsWith("inv")) return;
		Item[] inv = player[0].inventory;
		// The client values at the sections (after the layer loop: the main Draw sets inventoryBack from invAlpha, Main.cs 46703).
		Console.WriteLine("[inv-draw] inventoryBack=" + inventoryBack.R + "," + inventoryBack.G + "," + inventoryBack.B + "," + inventoryBack.A
			+ " invAlpha=" + invAlpha + " mouseTextColor=" + mouseTextColor + " mouseItemAir=" + (mouseItem.IsAir ? 1 : 0)
			+ " chestOrShopVisible=" + (Main.ChestOrShopUIVisible ? 1 : 0) + " highlightNew=" + (Terraria.UI.ItemSlot.Options.HighlightNewItems ? 1 : 0));
		Terraria.GameInput.PlayerInput.SetZoom_UI();
		spriteBatch.Begin(SpriteSortMode.Deferred, Microsoft.Xna.Framework.Graphics.BlendState.AlphaBlend, Microsoft.Xna.Framework.Graphics.SamplerState.PointClamp, null, null, null, UIScaleMatrix);
		if (uiState == "invgrid")
		{
			// DrawInventory: inventoryScale 0.85, the grid's columns outer (i), rows inner (j), slot = i + 10 j.
			Terraria.PortDiag.DrawRecorder.Layer("DrawInventoryGrid");
			inventoryScale = 0.85f;
			for (int i = 0; i < 10; i++)
			{
				for (int j = 0; j < 5; j++)
				{
					int num7 = (int)(20f + (float)(i * 56) * inventoryScale) + 0;
					int num8 = (int)(20f + (float)(j * 56) * inventoryScale) + 0;
					Terraria.UI.ItemSlot.Draw(spriteBatch, inv, 0, i + j * 10, new Vector2(num7, num8));
				}
			}
		}
		if (uiState == "invammo")
		{
			// DrawInventory's ammo row (42652-42672): inventoryScale 0.6, context 2, slots 54-57 at x 534.
			Terraria.PortDiag.DrawRecorder.Layer("DrawInventoryAmmo");
			inventoryScale = 0.6f;
			for (int num73 = 0; num73 < 4; num73++)
			{
				int num75 = (int)(85f + (float)(num73 * 56) * inventoryScale + 20f);
				Terraria.UI.ItemSlot.Draw(spriteBatch, inv, 2, 54 + num73, new Vector2(534, num75));
			}
		}
		if (uiState.StartsWith("invtrash"))
		{
			// DrawTrashItemSlot(0, 0) (vanilla, private): the trash slot, context 6, with its own inventoryScale.
			Terraria.PortDiag.DrawRecorder.Layer("DrawTrashItemSlot");
			typeof(Main).GetMethod("DrawTrashItemSlot", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { 0, 0 });
		}
		spriteBatch.End();
	}

	// Plan 70 (8d1b2; UI_STATE=eqloadout0, eqloadout1, eqloadout2, eqhide, eqflash on EquipPage 0; eqmisc, eqmischide on EquipPage 2):
	// the equipment pages' slot loops with the same positions, contexts, backgrounds and tick icons as the page code. EquipPage 0
	// (the armour, accessory and dye loops, Main.cs 42257-42411) is drawn in the section "DrawEquipArmour"; EquipPage 2 (the misc
	// equips and dyes, Main.cs 42059-42177, without the buff icons) in "DrawEquipMisc". Not drawn here (not part of the section; named
	// in plan 70): DrawLoadoutButtons, DrawDefenseCounter, the achievement advisor, DrawPageIcons and the buff icons. Fixture: vanilla's
	// own fields. The loadout clock is set by reflection to vanilla's private static (eqflash: 100 now, 90 at the switch; the others:
	// 1000 now, 0 at the switch, so the flash term is 0).
	private void ProbeEquipFixture(string state)
	{
		mouseX = 0; mouseY = 0;
		playerInventory = false;
		Player p = player[0];
		p.spectating = -1;
		p.extraAccessory = false;
		// Plan 70 (8d1c part 2): the hover states. The cursor is on the icon's tick (the rectangle at (x + 34, y - 2) of misc slot 0, 1 or 2
		// at x 1828, y 174 + 47 m); the inventory layer (27) is drawn, so vanilla's DrawInventory sets hoverItemName and mouseInterface.
		// eqhover-tick: the pet toggle shown; eqhover-tickhid: hidden; eqhover-cart: the super cart enabled; eqhover-cartd: disabled;
		// eqhover-none: the cursor on the empty corner (no hover).
		if (state.StartsWith("eqhover-"))
		{
			playerInventory = true;
			Main.EquipPage = 2;
			mouseX = state == "eqhover-tick" || state == "eqhover-tickhid" ? 1866 : (state == "eqhover-none" ? 5 : 1866);
			mouseY = state == "eqhover-tick" || state == "eqhover-tickhid" ? 176 : (state == "eqhover-none" ? 5 : 270);
			if (state == "eqhover-tickhid") p.hideMisc[0] = true;
			if (state == "eqhover-cart" || state == "eqhover-cartd") { p.unlockedSuperCart = true; p.enabledSuperCart = state == "eqhover-cart"; }
			Terraria.GameInput.PlayerInput.CacheZoomableValues();
		}
		p.armor[1].SetDefaults(ItemID.IronChainmail);
		p.armor[2].SetDefaults(ItemID.IronGreaves);
		p.armor[3].SetDefaults(ItemID.HermesBoots);
		p.armor[5].SetDefaults(ItemID.BandofRegeneration);
		p.armor[10].SetDefaults(ItemID.CobaltHelmet);
		p.dye[0].SetDefaults(ItemID.RedDye);
		p.dye[3].SetDefaults(ItemID.RedDye); p.dye[3].stack = 1;
		p.miscEquips[0].SetDefaults(ItemID.ZephyrFish);
		p.miscEquips[2].SetDefaults(ItemID.ZephyrFish); p.miscEquips[2].favorited = true;
		p.miscDyes[1].SetDefaults(ItemID.RedDye);
		for (int k = 0; k < 3; k++)
		{
			p.Loadouts[k].Armor[3 + k].SetDefaults(ItemID.LavaCharm); p.Loadouts[k].Armor[3 + k].favorited = true;
		}
		p.Loadouts[0].Armor[0].SetDefaults(ItemID.IronHelmet); p.Loadouts[0].Armor[0].favorited = true;
		p.Loadouts[1].Armor[1].SetDefaults(ItemID.IronChainmail); p.Loadouts[1].Armor[1].favorited = true;
		p.Loadouts[2].Dye[2].SetDefaults(ItemID.RedDye); p.Loadouts[2].Dye[2].favorited = true;
		p.Loadouts[0].Dye[0].SetDefaults(ItemID.RedDye);
		p.CurrentLoadoutIndex = state == "eqloadout1" || state == "eqflash" ? 1 : (state == "eqloadout2" ? 2 : 0);
		if (state == "eqhide") { p.hideVisibleAccessory[3] = true; p.hideVisibleAccessory[5] = true; }
		if (state == "eqmischide") { p.hideMisc[0] = true; p.hideMisc[4] = true; }
		// Plan 70 (8d1c part B1): the carried item (Main.mouseItem, decision F: a copy of a row). eqcarryarmor: a helmet (highlights the armour
		// slots); eqcarryacc: a shield (the accessory slots); eqcarrydye: a dye (the dye slots and the misc dyes); eqcarryvanity: a vanity shirt.
		if (state.StartsWith("eqcarry"))
		{
			mouseItem = new Item();
			if (state == "eqcarryarmor") mouseItem.SetDefaults(ItemID.IronHelmet);
			if (state == "eqcarryacc") mouseItem.SetDefaults(ItemID.CobaltShield);
			if (state == "eqcarrydye") mouseItem.SetDefaults(ItemID.RedDye);
			if (state == "eqcarryvanity") mouseItem.SetDefaults(ItemID.FamiliarShirt);
			// Plan 70 (8d1c part 1, B2): the cursor is at (300, 200) and Main.CursorColor (the frame's own update, Main.cs 53581) has run
			// once, so cursorScale is vanilla's value after one frame (layer 38 draws the carried item at the cursor with it).
			// eqcarrymount: item 1914 (a mount, mountType 0, not a cart: context 17); eqcarrypet: ZephyrFish (a vanity pet, buff 191: context 19).
			if (state == "eqcarrymount") mouseItem.SetDefaults(1914);
			if (state == "eqcarrypet") mouseItem.SetDefaults(ItemID.ZephyrFish);
			// The layers read the mouse through SetZoom_UI, from the values CacheZoomableValues copies out of Main.mouseX (as ProbeBarsFixture does).
			mouseX = 300; mouseY = 200;
			Terraria.GameInput.PlayerInput.CacheZoomableValues();
			Main.CursorColor();
		}
		// Plan 70 (8d1c, decision 32): the super cart icon of EquipPage 2. eqcartu: unlocked and enabled (texture Extra 255); eqcartd: unlocked and disabled (Extra 256).
		if (state == "eqcartu" || state == "eqcartd") { p.unlockedSuperCart = true; p.enabledSuperCart = state == "eqcartu"; }
		// The window size is 0 in this run (no window): the fixture fixes the screen at 1920x1080, and the map is off (vanilla
		// DrawInterface_16_MapOrMinimap sets mH to 0 when the map is not drawn, and to 0 at 1080 high when the map style is not 1).
		timeForVisualEffects = state == "eqflash" ? 100.0 : 1000.0;
		typeof(Terraria.UI.ItemSlot).GetField("_lastTimeForVisualEffectsThatLoadoutWasChanged", BindingFlags.NonPublic | BindingFlags.Static).SetValue(null, state == "eqflash" ? 90.0 : 0.0);
		// the fixture lines (the same fields as [inv-slot], plus the equipment fields the draws read)
		Func<string, Item, string> line = (tag, it) => tag + " type=" + it.type + " stack=" + it.stack + " favorited=" + (it.favorited ? 1 : 0)
			+ " newAndShiny=" + (it.newAndShiny ? 1 : 0) + " potion=" + (it.potion ? 1 : 0) + " healMana=" + it.healMana + " alpha=" + it.alpha
			+ " glowMask=" + it.glowMask + " shoot=" + it.shoot + " dye=" + it.dye + " color=" + it.color.R + "," + it.color.G + "," + it.color.B + "," + it.color.A
			+ " prefix=" + it.prefix + " rare=" + it.rare + " expert=" + (it.expert ? 1 : 0) + " expertOnly=" + (it.expertOnly ? 1 : 0)
			+ " accessory=" + (it.accessory ? 1 : 0) + " vanity=" + (it.vanity ? 1 : 0) + " headSlot=" + it.headSlot + " bodySlot=" + it.bodySlot
			+ " legSlot=" + it.legSlot + " wingSlot=" + it.wingSlot + " animated=" + (Main.itemAnimations[it.type] != null ? 1 : 0)
			+ " affix=" + it.AffixName();
		if (!mouseItem.IsAir) Console.WriteLine(line("[eq-carried]", mouseItem) + " mountType=" + mouseItem.mountType + " buffType=" + mouseItem.buffType);
		for (int k = 0; k < 20; k++) Console.WriteLine(line("[eq-slot] armor k=" + k, p.armor[k]));
		for (int k = 0; k < 10; k++) Console.WriteLine(line("[eq-slot] dye k=" + k, p.dye[k]));
		for (int k = 0; k < 5; k++) Console.WriteLine(line("[eq-slot] misc k=" + k, p.miscEquips[k]));
		for (int k = 0; k < 5; k++) Console.WriteLine(line("[eq-slot] miscdye k=" + k, p.miscDyes[k]));
		for (int l = 0; l < 3; l++)
		{
			for (int k = 0; k < 20; k++) Console.WriteLine(line("[eq-slot] loadout" + l + "-armor k=" + k, p.Loadouts[l].Armor[k]));
			for (int k = 0; k < 10; k++) Console.WriteLine(line("[eq-slot] loadout" + l + "-dye k=" + k, p.Loadouts[l].Dye[k]));
		}
	}

	// Plan 70 (8d1b2): the equipment pages' draws (see ProbeEquipFixture). The client values line is printed first.
	private void ProbeEquipExtras(string uiState)
	{
		if (!uiState.StartsWith("eq")) return;
		// Plan 70 (8d1c part 2): the hover after the layers: vanilla's hoverItemName (its Lang key, or "none") and mouseInterface.
		if (uiState.StartsWith("eqhover-"))
		{
			// The replica of the icons' hover (Main.cs 42105-42180, the misc page): the layer 27 draw aborts in this probe (the crafting
			// `Recipe.CollectItems` reads the chests and throws, the known 8a inventory state), so vanilla's hover lines are copied here
			// (as the draws are), with the same rectangles: misc slots 0 and 1 (the pet and light toggles), slot 2 (the super cart).
			{
				Microsoft.Xna.Framework.Point mp = new Microsoft.Xna.Framework.Point(mouseX, mouseY);
				// The fixture's screen (1920 by 1080) and map push (mH 0), as the equipment draws below set them.
				int num20h = 174 + 0;
				int num23h = 1920 - 92;
				for (int m = 0; m < 3; m++)
				{
					int num25 = m < 2 ? m : -1;
					bool flag2 = m == 2 && player[0].unlockedSuperCart;
					Microsoft.Xna.Framework.Graphics.Texture2D tick = TextureAssets.InventoryTickOn.Value;
					Microsoft.Xna.Framework.Rectangle r2 = new Microsoft.Xna.Framework.Rectangle(num23h + 34, num20h + m * 47 - 2, tick.Width, tick.Height);
					if (num25 != -1 && mouseItem.IsAir && r2.Contains(mp) && !Terraria.GameInput.PlayerInput.IgnoreMouseInterface)
					{
						player[0].mouseInterface = true;
						int num26 = !player[0].hideMisc[num25] ? 1 : 2;
						Main.hoverItemName = Lang.inter[58 + num26].Value;
					}
					else if (flag2 && mouseItem.IsAir && r2.Contains(mp) && !Terraria.GameInput.PlayerInput.IgnoreMouseInterface)
					{
						player[0].mouseInterface = true;
						int num26 = !player[0].enabledSuperCart ? 1 : 2;
						Main.hoverItemName = Terraria.Localization.Language.GetTextValue(num26 == 1 ? "GameUI.SuperCartDisabled" : "GameUI.SuperCartEnabled");
					}
				}
			}
			string hn = Main.hoverItemName ?? "";
			string key = "none";
			if (hn.Length > 0 && hn == Lang.inter[59].Value) key = "inter:59";
			else if (hn.Length > 0 && hn == Lang.inter[60].Value) key = "inter:60";
			else if (hn.Length > 0 && hn == Terraria.Localization.Language.GetTextValue("GameUI.SuperCartDisabled")) key = "gameui:GameUI.SuperCartDisabled";
			else if (hn.Length > 0 && hn == Terraria.Localization.Language.GetTextValue("GameUI.SuperCartEnabled")) key = "gameui:GameUI.SuperCartEnabled";
			Console.WriteLine("[eq-hover] name=" + key + " mouseInterface=" + (player[0].mouseInterface ? 1 : 0) + " raw=" + hn.Replace(' ', '_'));
		}
		bool page2 = uiState == "eqmisc" || uiState == "eqmischide" || uiState == "eqcartu" || uiState == "eqcartd" || uiState.StartsWith("eqhover-");
		// Plan 70 (8d1c part B1): the carried-item states draw both equipment pages in one run (armour page, then misc page).
		bool carry = uiState.StartsWith("eqcarry");
		Player p = player[0];
		// SetZoom_UI resets the screen size (0 in this run, no window): the fixture sets it after the zoom, at 1920x1080, and mH at 0 (the map is
		// not drawn here; vanilla sets mH to 0 when the map is off).
		Terraria.GameInput.PlayerInput.SetZoom_UI();
		screenWidth = 1920; screenHeight = 1080;
		typeof(Main).GetField("mH", BindingFlags.NonPublic | BindingFlags.Static).SetValue(null, 0);
		spriteBatch.Begin(SpriteSortMode.Deferred, Microsoft.Xna.Framework.Graphics.BlendState.AlphaBlend, Microsoft.Xna.Framework.Graphics.SamplerState.PointClamp, null, null, null, UIScaleMatrix);
		inventoryScale = 0.85f;
		int mapPush = (int)typeof(Main).GetField("mH", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
		int num20 = 174 + mapPush;
		double lastChange = (double)typeof(Terraria.UI.ItemSlot).GetField("_lastTimeForVisualEffectsThatLoadoutWasChanged", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
		int hideMiscBits = 0, hideVisibleBits = 0;
		for (int k = 0; k < 5; k++) if (p.hideMisc[k]) hideMiscBits |= 1 << k;
		for (int k = 0; k < 10; k++) if (p.hideVisibleAccessory[k]) hideVisibleBits |= 1 << k;
		Console.WriteLine("[eq-cursor] mouseX=" + mouseX + " mouseY=" + mouseY + " cursorScale=" + cursorScale.ToString("R", CultureInfo.InvariantCulture) + " cursorAlpha=" + cursorAlpha.ToString("R", CultureInfo.InvariantCulture));
		Console.WriteLine("[eq-client] state=" + uiState + " currentLoadout=" + p.CurrentLoadoutIndex + " screenWidth=" + screenWidth + " screenHeight=" + screenHeight
			+ " mH=" + mapPush + " inventoryScale=0.85 inventoryBack=" + inventoryBack.R + "," + inventoryBack.G + "," + inventoryBack.B + "," + inventoryBack.A
			+ " mouseItemAir=" + (mouseItem.IsAir ? 1 : 0) + " mouseTextColor=" + mouseTextColor + " essScale=" + essScale + " gFade=" + gFade
			+ " disco=" + DiscoR + "," + DiscoG + "," + DiscoB + " flashy=" + (Main.FlashyEffectsInterface ? 1 : 0)
			+ " timeForVisualEffects=" + timeForVisualEffects.ToString("R", CultureInfo.InvariantCulture) + " lastLoadoutChange=" + lastChange.ToString("R", CultureInfo.InvariantCulture)
			+ " expertMode=" + (Main.expertMode ? 1 : 0) + " masterMode=" + (Main.masterMode ? 1 : 0) + " extraAccessory=" + (p.extraAccessory ? 1 : 0)
			+ " unlockedSuperCart=" + (p.unlockedSuperCart ? 1 : 0) + " enabledSuperCart=" + (p.enabledSuperCart ? 1 : 0)
			+ " hideMisc=" + hideMiscBits + " hideVisible=" + hideVisibleBits + " demonHeartShown=" + (p.CanDemonHeartAccessoryBeShown() ? 1 : 0)
			+ " masterShown=" + (p.CanMasterModeAccessoryBeShown() ? 1 : 0) + " ghost=" + (p.ghost ? 1 : 0));
		if (!page2 || carry)
		{
			// DrawInventory's EquipPage 0 (Main.cs 42257-42411), the three slot loops.
			Microsoft.Xna.Framework.Color color = inventoryBack;
			Microsoft.Xna.Framework.Color color2 = new Microsoft.Xna.Framework.Color(80, 80, 80, 80);
			bool flag4 = p.CanDemonHeartAccessoryBeShown();
			bool flag5 = p.CanMasterModeAccessoryBeShown();
			int num35 = 4;
			int num39 = -1;
			Terraria.PortDiag.DrawRecorder.Layer("DrawEquipArmour");
			for (int num40 = 0; num40 < 10; num40++)
			{
				if ((num40 == 8 && !flag4) || (num40 == 9 && !flag5)) continue;
				num39++;
				bool flag6 = p.IsItemSlotUnlockedAndUsable(num40);
				int num41 = screenWidth - 64 - 28;
				int num42 = (int)((float)num20 + (float)(num39 * 56) * inventoryScale);
				int num43 = screenWidth - 58;
				int num44 = (int)((float)(num20 - 2) + (float)(num39 * 56) * inventoryScale);
				int context2 = 8;
				if (num40 > 2) { num42 += num35; num44 += num35; context2 = 10; }
				Microsoft.Xna.Framework.Graphics.Texture2D value3 = TextureAssets.InventoryTickOn.Value;
				if (p.hideVisibleAccessory[num40]) value3 = TextureAssets.InventoryTickOff.Value;
				inventoryBack = (flag6 ? color : color2);
				Terraria.UI.ItemSlot.Draw(spriteBatch, p.armor, context2, num40, new Microsoft.Xna.Framework.Vector2(num41, num42));
				if (num40 > 2 && mouseItem.IsAir) Terraria.PortDiag.DrawRecorder.Draw(spriteBatch, value3, new Microsoft.Xna.Framework.Vector2(num43, num44), Microsoft.Xna.Framework.Color.White * 0.7f, caller: "DrawEquipTick");
			}
			num39 = -1;
			for (int num46 = 10; num46 < 20; num46++)
			{
				if ((num46 != 18 || flag4) && (num46 != 19 || flag5))
				{
					num39++;
					bool flag7 = p.IsItemSlotUnlockedAndUsable(num46);
					int num47 = screenWidth - 64 - 28 - 47;
					int num48 = (int)((float)num20 + (float)(num39 * 56) * inventoryScale);
					if (num46 > 12) num48 += num35;
					int context3 = 9;
					if (num46 > 12) context3 = 11;
					inventoryBack = (flag7 ? color : color2);
					Terraria.UI.ItemSlot.Draw(spriteBatch, p.armor, context3, num46, new Microsoft.Xna.Framework.Vector2(num47, num48));
				}
			}
			num39 = -1;
			for (int num49 = 0; num49 < 10; num49++)
			{
				if ((num49 != 8 || flag4) && (num49 != 9 || flag5))
				{
					num39++;
					bool flag8 = p.IsItemSlotUnlockedAndUsable(num49);
					int num50 = screenWidth - 64 - 28 - 47 - 47;
					int num51 = (int)((float)num20 + (float)(num39 * 56) * inventoryScale);
					if (num49 > 2) num51 += num35;
					inventoryBack = (flag8 ? color : color2);
					Terraria.UI.ItemSlot.Draw(spriteBatch, p.dye, 12, num49, new Microsoft.Xna.Framework.Vector2(num50, num51));
				}
			}
			inventoryBack = color;
		}
		if (page2 || carry)
		{
			// DrawInventory's EquipPage 2 (Main.cs 42059-42177), the misc loops: no per-slot inventoryBack; the buff icons are not drawn.
			Terraria.PortDiag.DrawRecorder.Layer("DrawEquipMisc");
			// The names of the super cart textures (vanilla TextureAssets.Extra 255 and 256), for the recorder.
			DrawRecorder.Name(TextureAssets.Extra[255].Value, "Images/Extra_255");
			DrawRecorder.Name(TextureAssets.Extra[256].Value, "Images/Extra_256");
			int num23 = screenWidth - 92;
			int num24 = num20;
			Microsoft.Xna.Framework.Rectangle r = new Microsoft.Xna.Framework.Rectangle(0, 0, (int)((float)TextureAssets.InventoryBack.Value.Width * inventoryScale), (int)((float)TextureAssets.InventoryBack.Value.Height * inventoryScale));
			for (int l = 0; l < 2; l++)
			{
				Item[] inv = l == 0 ? p.miscEquips : p.miscDyes;
				r.X = num23 + l * -47;
				for (int m = 0; m < 5; m++)
				{
					int context = 0;
					int num25 = -1;
					bool flag2 = false;
					switch (m)
					{
					case 0: context = 19; num25 = 0; break;
					case 1: context = 20; num25 = 1; break;
					case 2: context = 18; flag2 = p.unlockedSuperCart; break;
					case 3: context = 17; break;
					case 4: context = 16; break;
					}
					if (l == 1) { context = 33; num25 = -1; flag2 = false; }
					r.Y = num24 + m * 47;
					Microsoft.Xna.Framework.Graphics.Texture2D value2 = TextureAssets.InventoryTickOn.Value;
					Microsoft.Xna.Framework.Rectangle r2 = new Microsoft.Xna.Framework.Rectangle(r.Left + 34, r.Top - 2, value2.Width, value2.Height);
					Terraria.UI.ItemSlot.Draw(spriteBatch, inv, context, m, new Microsoft.Xna.Framework.Vector2(r.X, r.Y));
					if (num25 != -1 && mouseItem.IsAir)
					{
						if (p.hideMisc[num25]) value2 = TextureAssets.InventoryTickOff.Value;
						Terraria.PortDiag.DrawRecorder.Draw(spriteBatch, value2, new Microsoft.Xna.Framework.Vector2(r2.X, r2.Y), Microsoft.Xna.Framework.Color.White * 0.7f, caller: "DrawEquipTick");
					}
					// Main.cs 42118-42180: the super cart icon (context 18 only): after ItemSlot.Draw, when the mouse item is air. The
					// texture is Extra 255 when enabled, Extra 256 when disabled; drawn at the tick's position at full alpha. The cursor is at
					// (0,0) in this fixture, so the hover texture (256) is not taken.
					if (flag2 && mouseItem.IsAir)
					{
						Microsoft.Xna.Framework.Graphics.Texture2D cart = p.enabledSuperCart ? TextureAssets.Extra[255].Value : TextureAssets.Extra[256].Value;
						Terraria.PortDiag.DrawRecorder.Draw(spriteBatch, cart, new Microsoft.Xna.Framework.Vector2(r2.X, r2.Y), Microsoft.Xna.Framework.Color.White, caller: "DrawEquipSuperCart");
					}
				}
			}
		}
		spriteBatch.End();
	}

	// Plan 70 (8b-prep, question i; UI_RECORD=1, DRAW_RECORD=<path>): one frame of the HUD on a fixture: in the world (menu off),
	// the local player with a minimal inventory, no UIState open. The layers are set up as DrawInterface does (SetupDrawInterfaceLayers),
	// then each layer is drawn with GameInterfaceLayer.Draw's own zoom, Begin and End, calling its DrawSelf by reflection inside
	// its own try (the layer's Draw catches exceptions and drops them, so the probe prints them). The layer marks come from the
	// DrawInterface* methods (rewriter ui-record). A layer that throws prints "[ui-record] layer <name> threw <type>: <message>".
	// UI_RECORD_ALL=1 is not used: the Draw loop's early stop (a layer returning false) is not reproduced; every layer runs.
	private void ProbeUiRecord()
	{
		// Vanilla swallows the draw exceptions of the layers (ignoreErrors, true by default); the probe rethrows them so the report sees them.
		ignoreErrors = false;
		// Plan 70 (8a, the HUD fixture): the managers that Main.Initialize creates before the texture load (host Main.cs 6590-6700:
		// waterfall, sitting and sleeping, game tips, resource sets, minimap) and the achievement manager and advisor that
		// LoadContent creates (Main.cs 10805). Probe-only setup: the same constructors, no vanilla code changed. Then
		// PlayerInput.Initialize (the default keybinding profiles, PlayerInput.cs 725).
		if (waterfallManager == null) waterfallManager = new WaterfallManager();
		sittingManager = new AnchoredEntitiesCollection();
		sleepingManager = new AnchoredEntitiesCollection();
		gameTips = new GameTipsDisplay(new GameTipsProvider());
		ResourceSetsManager = new PlayerResourceSetsManager();
		MinimapFrameManagerInstance = new MinimapFrameManager();
		typeof(Main).GetField("_achievements", BindingFlags.NonPublic | BindingFlags.Instance).SetValue(this, new Terraria.Achievements.AchievementManager());
		typeof(Main).GetField("_achievementAdvisor", BindingFlags.NonPublic | BindingFlags.Instance).SetValue(this, new Terraria.UI.AchievementAdvisor());
		// The gamepad link points (vanilla's LoadContent, Main.cs 10808: UILinksInitializer.Load). The inventory and the hotbar
		// settings call UILinkPointNavigator.SetPosition by id, which needs the page registered.
		Terraria.Initializers.UILinksInitializer.Load();
		// The creative powers (vanilla's Main.Initialize calls CreativePowerManager.Initialize; the creative menu reads its powers).
		Terraria.GameContent.Creative.CreativePowerManager.Initialize();
		// The entity arrays (dust, items, NPCs, players, projectiles, gores, clouds, combat and popup texts): vanilla's
		// Initialize_Entities (Main.cs 6880s in host/Terraria/Main.cs, called from Initialize_AlmostEverything), by reflection.
		typeof(Main).GetMethod("Initialize_Entities", BindingFlags.NonPublic | BindingFlags.Instance).Invoke(this, null);
		// The legacy text tables (Lang.inter, misc, menu, ...): vanilla's Lang.InitializeLegacyLocalization, which Program.cs (228)
		// calls at launch. The hotbar reads Lang.inter[37] and the mouse text reads Lang.misc.
		// The active language: vanilla's Program.cs (199) sets the default culture before the game starts (text wrapping reads it).
		Terraria.Localization.LanguageManager.Instance.SetLanguage(Terraria.Localization.GameCulture.DefaultCulture);
		Lang.InitializeLegacyLocalization();
		// ContentSamples.Initialize is not called: its Item.SetDefaults reads the item tables that Initialize_Items (after the textures)
		// fills, and it throws NRE here. The HUD does not read it.
		Terraria.GameInput.PlayerInput.Initialize();
		// Screen size: vanilla's default (Main.cs 1728), fixed for the run.
		screenWidth = 1152;
		screenHeight = 864;
		// plan 70, 8b2 slice 1: vanilla sets UIScale from the configuration (Main.cs 4579; 1 on a 1x display, the field default).
		// The setter also fills UIScaleMatrix (Main.cs 2640-2657); without it the UI batches carry a zero matrix.
		// Plan 70 (8d1a2): UI_SCALE=<float> sets Main.UIScale (default 1, the value the earlier states use).
		{
			string us = Environment.GetEnvironmentVariable("UI_SCALE");
			UIScale = us == null ? 1f : float.Parse(us, System.Globalization.CultureInfo.InvariantCulture);
		}
		// The interface textures: vanilla's LoadTextures (the mode the NPC sweep uses). It may stop at its managers; the stop is printed.
		try { typeof(AssetInitializer).GetMethod("LoadTextures", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 }); Console.WriteLine("[ui-record] LoadTextures done"); }
		catch (TargetInvocationException tie) { var e = tie.InnerException ?? tie; Console.WriteLine("[ui-record] LoadTextures stopped: " + e.GetType().Name + " " + (e.StackTrace ?? "").Split('\n').FirstOrDefault(l => l.Contains(" at "))?.Trim()); }
		// Plan 70 (8b-prep, step b): vanilla's Load also loads the fonts (AssetInitializer.LoadFonts, after the textures): the hotbar
		// reads FontAssets.MouseText. Called by reflection, the same mode as the textures.
		try { typeof(AssetInitializer).GetMethod("LoadFonts", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 }); Console.WriteLine("[ui-record] LoadFonts done"); }
		catch (TargetInvocationException tie) { var e = tie.InnerException ?? tie; Console.WriteLine("[ui-record] LoadFonts stopped: " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
		gameMenu = false;
		myPlayer = 0;
		player[0] = new Player();
		player[0].name = "probe";
		player[0].statLife = 100;
		player[0].statLifeMax = 100;
		player[0].inventory[0].SetDefaults(Terraria.ID.ItemID.CopperShortsword);
		player[0].inventory[1].SetDefaults(Terraria.ID.ItemID.CopperPickaxe);
		// Item textures load on demand in vanilla (Main.LoadItem): ItemSlot.Draw reads TextureAssets.Item[type] for each slot.
		foreach (Item fixtureItem in player[0].inventory) if (fixtureItem.type > 0) LoadItem(fixtureItem.type);
		// The world window (as the other fixtures): empty tiles around the player, so the chest and crafting reads (NearbyChests,
		// Recipe.CollectItemsFromChests) find air. The player stands in the window (6000, 4500 px).
		// Plan 70 (8d2 part 0): the window covers the chest and bank rectangle of NearbyChests.GetBanksInRangeOf (range 600 px:
		// tiles 336-414 x, 242-320 y around the player at tile 375, 281). The old window (340-459, 240-339) left x 336-339 null,
		// and the NRE was `Main.tile[j, k].type` in that loop (the known 8a inventory throw).
		for (int x = 320; x < 480; x++)
			for (int y = 220; y < 360; y++)
				if (tile[x, y] == null) tile[x, y] = new Tile();
		player[0].position = new Microsoft.Xna.Framework.Vector2(6000f, 4500f);
		// The recipes: vanilla's Main.Initialize calls Recipe.SetupRecipes (Main.cs 6783). Crafting reads Main.recipe.
		try
		{
			// Vanilla's order (Main.cs 6756-6783): Initialize_Items, the recipe slots, the recipe groups, then SetupRecipes.
			// Plan 70 (8d2 part 0): the whole chain of Main.Initialize (Main.cs 6620, 6755-6790), in vanilla's order: the content
			// samples (ItemsByType, which RecipeGroup reads), the tile data 2, the items, the recipe groups, the dyes, the recipes,
			// then the post-recipe fixes and the sorting white lists. Each step is vanilla's own method, called as it is called there.
			try { ContentSamples.Initialize(); Console.WriteLine("[ui-record] ContentSamples done items=" + ContentSamples.ItemsByType.Count); }
			catch (Exception ex0) { Console.WriteLine("[ui-record] ContentSamples stopped: " + ex0.GetType().Name + " " + ex0.Message.Split('\n')[0] + " @" + string.Join(" <- ", (ex0.StackTrace ?? "").Split('\n').Where(l => l.Contains(" at ")).Take(3).Select(l => l.Trim()))); }
			typeof(Main).GetMethod("Initialize_TileAndNPCData2", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, null);
			typeof(Main).GetMethod("Initialize_Items", BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Instance).Invoke(this, null);
			// vanilla's Main.Initialize (Main.cs 6732, non-dedicated): the map tile lookup that the recipe environment check reads
			// (Recipe.GetRequiredTileName -> MapHelper.TileToLookup, the 8d2 part 0 throw).
			try { MapHelper.Initialize(); } catch (Exception exm) { Console.WriteLine("[ui-record] MapHelper stopped: " + exm.GetType().Name + " " + exm.Message.Split('\n')[0]); }
			for (int j = 0; j < Recipe.maxRecipes; j++) recipe[j] = new Recipe();
			Recipe.SetupRecipeGroups();
			try { DyeInitializer.Load(); } catch (Exception exd) { Console.WriteLine("[ui-record] DyeInitializer stopped: " + exd.GetType().Name + " " + exd.Message.Split('\n')[0]); }
			Recipe.SetupRecipes();
			ContentSamples.FixItemsAfterRecipesAreAdded();
			ItemSorting.SetupWhiteLists();
			ContentSamples.RebuildItemCreativeSortingIDsAfterRecipesAreSetUp();
			Console.WriteLine("[ui-record] recipes: " + Recipe.numRecipes);
		}
		catch (TargetInvocationException tie) { var ie = tie.InnerException ?? tie; Console.WriteLine("[ui-record] SetupRecipes stopped: " + ie.GetType().Name + " " + ie.Message.Split('\n')[0] + " @" + string.Join(" <- ", (ie.StackTrace ?? "").Split('\n').Where(l => l.Contains(" at ")).Take(3).Select(l => l.Trim()))); }
		catch (Exception ex) { Console.WriteLine("[ui-record] SetupRecipes stopped (outer): " + ex.GetType().Name + " " + ex.Message.Split('\n')[0] + " @" + string.Join(" <- ", (ex.StackTrace ?? "").Split('\n').Where(l => l.Contains(" at ")).Take(4).Select(l => l.Trim()))); }
		// Plan 70 (8b-prep, step b): which of the hotbar's inputs are null (ItemSlot.Draw context 13, slot 0; GUIHotbarDrawInner).
		Func<string, Func<object>, string> probeNull = (label, get) => { try { object o = get(); return label + "=" + (o == null ? "NULL" : "ok"); } catch (Exception ex) { return label + "=THREW " + ex.GetType().Name; } };
		var nullCheck = new List<string>
		{
			probeNull("InventoryBack", () => TextureAssets.InventoryBack.Value),
			probeNull("InventoryBack14", () => TextureAssets.InventoryBack14.Value),
			probeNull("InventoryBack20", () => TextureAssets.InventoryBack20.Value),
			probeNull("MouseText", () => FontAssets.MouseText.Value),
			probeNull("Item[copper sword]", () => TextureAssets.Item[Terraria.ID.ItemID.CopperShortsword].Value),
			probeNull("hotbarScale", () => hotbarScale),
			probeNull("inter", () => Lang.inter),
			probeNull("inter[37]", () => Lang.inter[37].Value),
			probeNull("retainFavoriteOnMoveAt", () => typeof(ItemSlot).GetField("retainFavoriteOnMoveAt", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null)),
			probeNull("spriteBatch", () => spriteBatch),
			probeNull("LocalPlayer", () => LocalPlayer),
			probeNull("Assets", () => Main.Assets),
			probeNull("Infinite_Powers", () => Main.Assets.Request<Texture2D>("Images/UI/Creative/Infinite_Powers", (AssetRequestMode)1).Value),
			probeNull("inventory[0]", () => player[0].inventory[0]),
		};
		Console.WriteLine("[ui-record] null-check: " + string.Join(" ", nullCheck));
		// Plan 70 (8c-prep, step d; UI_STATE=<name>): one UI state on the same fixture. hud (default): none. inventory: the inventory
		// open; chest: the inventory open with a chest (player.chest, Main.chest[0] with two items); crafting: the inventory open
		// with the crafting panel (recipes not set up: see the note); chat: the player chat open with two lines; npcchat: a
		// Guide in the world talking (talkNPC, npcChatText). Each state is one frame of the same layers. A state's setup is a
		// probe-only fixture (vanilla's own fields, set the way its input does).
		string uiState = Environment.GetEnvironmentVariable("UI_STATE") ?? "hud";
		Console.WriteLine("[ui-record] state=" + uiState);
		try
		{
			switch (uiState)
			{
				case "hud": break;
				case "inventory": playerInventory = true; break;
				case "chest":
					playerInventory = true;
					chest[0] = Chest.CreateBank(0);
					for (int ci = 0; ci < chest[0].item.Length; ci++) chest[0].item[ci] = new Item();
					chest[0].item[0].SetDefaults(Terraria.ID.ItemID.Wood);
					chest[0].item[0].stack = 20;
					chest[0].item[1].SetDefaults(Terraria.ID.ItemID.IronPickaxe);
					player[0].chest = 0;
					// Plan 70 (8d2 part 0): vanilla opens a chest on its tile. DrawInventory (Main.cs 42713) reads tile[chestX, chestY]
					// and closes the chest when the tile is not a container; (0, 0) is outside the window (the 8a chest throw).
					// The fixture puts a chest tile (TileID.Containers) at the player's window tile and the chest on it.
					player[0].chestX = 375;
					player[0].chestY = 281;
					tile[375, 281].type = Terraria.ID.TileID.Containers;
					tile[375, 281].active(true);
					break;
				case "crafting":
					playerInventory = true;
					craftingHide = false;
					break;
				case "chat":
					drawingPlayerChat = true;
					Main.NewText("probe chat line one", 255, 255, 255);
					Main.NewText("probe chat line two", 255, 255, 0);
					break;
				case "npcchat":
					ShopHelper = new ShopHelper(); // vanilla's Main.Initialize (Main.cs 6722); SetTalkNPC reads it
					BestiaryTracker = new BestiaryUnlocksTracker(); // vanilla's Main.Initialize (Main.cs 6711); SetTalkNPC registers the chat
					npc[0].SetDefaults(Terraria.ID.NPCID.Guide);
					npc[0].active = true;
					npc[0].position = player[0].position + new Microsoft.Xna.Framework.Vector2(64f, 0f);
					npc[0].whoAmI = 0;
					// The talk index by its private setter, not SetTalkNPC: SetTalkNPC reads the bestiary credit of the NPC, and the bestiary
					// database is not populated headless (7a's finding, the same populator). The chat window reads talkNPC and npcChatText.
					typeof(Player).GetProperty("talkNPC").GetSetMethod(true).Invoke(player[0], new object[] { 0 });
					npcChatText = "Hello from the probe.";
					break;
				case "inworld":
					// Plan 70 (8c1, slice 1-2; UI_STATE=inworld): the in-world layers' inputs as a fixture. The ruler (player.rulerLine,
					// velocity 3 px per tick, no builder toggle), the laser ruler (rulerGrid, shadowPos[2] 2 px behind the player), the
					// tile grid option (MouseShowBuildingGrid, alpha 0 before the lerp), the mouse at (300,200) on screen with the screen
					// position (5900,4400) (MouseWorld = mouse + screen position), and a sign bubble at (6100,4500) in world pixels.
					player[0].rulerLine = true;
					player[0].rulerGrid = true;
					player[0].spectating = -1;
					player[0].builderAccStatus[0] = 0; // the ruler toggle on (vanilla's new player has 1: the ruler is off)
					player[0].builderAccStatus[1] = 0; // the laser ruler (grid) toggle on
					player[0].velocity = new Microsoft.Xna.Framework.Vector2(3f, 0f);
					player[0].shadowPos[2] = player[0].position - new Microsoft.Xna.Framework.Vector2(2f, 0f);
					screenPosition = new Microsoft.Xna.Framework.Vector2(5900f, 4400f);
					mouseX = 300;
					mouseY = 200;
					// The layers read the mouse after PlayerInput's zoom setters, which copy the cached input (PlayerInput._originalMouseX,
					// filled by CacheOriginalInput). Without the cache the zoom setters put back 0 (the first trace of 8c1 showed mouseX 0).
					Terraria.GameInput.PlayerInput.CacheZoomableValues();
					MouseShowBuildingGrid = true;
					MouseBuildingGridAlpha = 0f;
					signBubble = true;
					signX = 6100;
					signY = 4500;
					break;
				case "wires":
				{
					// Plan 70 (8c1 part 2; UI_STATE=wires): layer 9 (WiresUI.HandleWiresUI, the wire tool's radial). UI_WIRE_ITEM is the held
					// item (3611 allows actuators, 3625 does not), UI_WIRE_MODE the WiresUI.Settings.ToolMode flags (1 red, 2 green, 4 blue,
					// 8 yellow, 16 actuator, 32 cutter), UI_WIRE_OPEN "x,y" opens the flower there (radial.active, radial.position: vanilla's own
					// private fields, set by reflection; the open-by-right-click path needs mouseRight and mouseRightRelease and would put the
					// flower under the mouse) and without it the cursor area shows. The mouse is (300,200), as in the in-world fixture.
					int wireItem = int.Parse(Environment.GetEnvironmentVariable("UI_WIRE_ITEM") ?? "3611");
					int wireMode = int.Parse(Environment.GetEnvironmentVariable("UI_WIRE_MODE") ?? "1");
					string wireOpen = Environment.GetEnvironmentVariable("UI_WIRE_OPEN") ?? "";
					player[0].inventory[player[0].selectedItem].SetDefaults(wireItem);
					player[0].spectating = -1;
					typeof(Player).GetProperty("talkNPC").GetSetMethod(true).Invoke(player[0], new object[] { -1 });
					Terraria.GameContent.UI.WiresUI.Settings.ToolMode = (Terraria.GameContent.UI.WiresUI.Settings.MultiToolMode)wireMode;
					mouseX = 300;
					mouseY = 200;
					Terraria.GameInput.PlayerInput.CacheZoomableValues();
					if (wireOpen != "")
					{
						var radial = typeof(Terraria.GameContent.UI.WiresUI).GetField("radial", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
						var xy = wireOpen.Split(',');
						radial.GetType().GetField("active").SetValue(radial, true);
						radial.GetType().GetField("position").SetValue(radial, new Microsoft.Xna.Framework.Vector2(float.Parse(xy[0], CultureInfo.InvariantCulture), float.Parse(xy[1], CultureInfo.InvariantCulture)));
					}
					// UI_WIRE_OPACITY sets the cursor area's fade (radial._lineOpacity, vanilla's private field): one frame of LineUpdate moves it
					// at most 0.05 from 0, so the cursor area would only be seen at 0.05.
					string wireOpacity = Environment.GetEnvironmentVariable("UI_WIRE_OPACITY") ?? "";
					if (wireOpacity != "")
					{
						var radial2 = typeof(Terraria.GameContent.UI.WiresUI).GetField("radial", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
						radial2.GetType().GetField("_lineOpacity", BindingFlags.NonPublic | BindingFlags.Instance).SetValue(radial2, float.Parse(wireOpacity, CultureInfo.InvariantCulture));
					}
					Console.WriteLine("[ui-record] wires item=" + wireItem + " mode=" + wireMode + " open=" + wireOpen + " opacity=" + wireOpacity);
					break;
				}
				case "fancyui":
				{
					// Plan 70 (8c1 part 2; UI_STATE=fancyui): layer 12 with the fancy UI open (Main.inFancyUI) and one window: a UIState with one
					// UIPanel (left 100, top 80, 300 x 200), set on Main.InGameUI. The layer also draws the bars and the cursor (8c2, 8e1).
					var fancy = new Terraria.UI.UIState();
					var fancyPanel = new Terraria.GameContent.UI.Elements.UIPanel();
					fancyPanel.Left.Set(100f, 0f);
					fancyPanel.Top.Set(80f, 0f);
					fancyPanel.Width.Set(300f, 0f);
					fancyPanel.Height.Set(200f, 0f);
					fancy.Append(fancyPanel);
					mouseX = 300;
					mouseY = 200;
					Terraria.GameInput.PlayerInput.CacheZoomableValues();
					inFancyUI = true;
					InGameUI.SetState(fancy);
					Console.WriteLine("[ui-record] fancyui: one UIPanel 100,80 300x200");
					break;
				}
				case "smartcursor":
				{
					// Plan 70 (8c1 part 3, v39 inputs; UI_STATE=smartcursor): layers 1_2 (Entity Markers) and 2 (Smart Cursor Targets). A
					// summon held (SlimeStaff 1309 in slot 0), NPC 7 a Blue Slime at (6060,4480) world pixels on screen and the local
					// player's MinionAttackTargetNPC = 7; the smart cursor on tile (376,281), the tile right of the player, with
					// LockedDesiredDirection (0,-1) set through SmartCursorHelper's private field (the lookup is not run here). The
					// screen is the in-world fixture's: position (5900,4400), mouse (300,200) after the zoom setter. The lighting colour
					// and the tile above the cursor (the locked target) are printed for the port's inputs.
					screenPosition = new Microsoft.Xna.Framework.Vector2(5900f, 4400f);
					mouseX = 300;
					mouseY = 200;
					Terraria.GameInput.PlayerInput.CacheZoomableValues();
					player[0].spectating = -1;
					player[0].inventory[0].SetDefaults(1309);
					npc[7].SetDefaults(1);
					npc[7].position = new Microsoft.Xna.Framework.Vector2(6060f, 4480f);
					npc[7].active = true;
					player[0].MinionAttackTargetNPC = 7;
					SmartCursorShowing = true;
					SmartCursorX = 376;
					SmartCursorY = 281;
					typeof(Terraria.GameContent.SmartCursorHelper).GetField("_lockedDesiredDirection", BindingFlags.NonPublic | BindingFlags.Static)
						.SetValue(null, (Microsoft.Xna.Framework.Point?)new Microsoft.Xna.Framework.Point(0, -1));
					// The no-lights stub (as the NPC sweep). It gives black (0,0,0,255) here, so the layer 2 colour is black: the RGB of its
					// draws is 0 in this fixture and the alpha, rectangles and order are what the check compares.
					Lighting.Initialize();
					Microsoft.Xna.Framework.Color lit = Lighting.GetColor(376, 281);
					Tile above = Main.tile[376, 280];
					Console.WriteLine("[ui-record] smartcursor lighting=" + lit.R + "," + lit.G + "," + lit.B + "," + lit.A
						+ " lockedTile active=" + above.active() + " type=" + above.type + " replaceable=" + LocalPlayer.PlaceThing_IsReplaceableBlock(above)
						+ " npc7 active=" + npc[7].active + " size=" + npc[7].width + "x" + npc[7].height + " center=" + npc[7].Center
						+ " held summon=" + player[0].HeldItem.summon + " minion=" + player[0].MinionAttackTargetNPC);
					break;
				}
				case "healthbars":
				{
					// Plan 70 (8c1 part 4, layer 14; UI_STATE=healthbars, env UI_HB_SETTINGS = 1 or 2, default 1): the health bars of
					// Main.DrawInterface_14_EntityHealthBars on the in-world fixture's screen (5900,4400). NPCs: 3 Blue Slime at half life with
					// netOffset (2,-3); 4 Eye of Cthulhu (scale 1.5) at a third of its life with nameOver 0.5; 5 a Blue Slime with
					// shimmerTransparency 0.5 (skipped); 6/7/8 a Destroyer head and two segments (realLife 6 on both segments); 9/10 a Giant
					// Worm head with its tail 9; 11 a homeless Guide near the player (the homeless icon). The probe prints the reads the
					// port takes as inputs: Lighting.Brightness at each bar's tile, Lighting.GetColor at the icons, Collision.CanHit from
					// the player to each Destroyer segment, and the player's centre.
					screenPosition = new Microsoft.Xna.Framework.Vector2(5900f, 4400f);
					mouseX = 300;
					mouseY = 200;
					Terraria.GameInput.PlayerInput.CacheZoomableValues();
					player[0].spectating = -1;
					string hbSetting = Environment.GetEnvironmentVariable("UI_HB_SETTINGS");
					HealthBarDrawSettings = (byte)(hbSetting == null ? 1 : int.Parse(hbSetting));
					npc[3].SetDefaults(1); npc[3].position = new Microsoft.Xna.Framework.Vector2(6340f, 4560f); npc[3].active = true;
					npc[3].life = npc[3].lifeMax / 2; npc[3].netOffset = new Microsoft.Xna.Framework.Vector2(2f, -3f);
					npc[4].SetDefaults(4); npc[4].position = new Microsoft.Xna.Framework.Vector2(6480f, 4420f); npc[4].active = true;
					npc[4].life = npc[4].lifeMax / 3; npc[4].nameOver = 0.5f;
					npc[5].SetDefaults(1); npc[5].position = new Microsoft.Xna.Framework.Vector2(6420f, 4600f); npc[5].active = true;
					npc[5].life = 5; npc[5].shimmerTransparency = 0.5f;
					npc[6].SetDefaults(134); npc[6].position = new Microsoft.Xna.Framework.Vector2(6600f, 4500f); npc[6].active = true;
					npc[6].life = npc[6].lifeMax / 2;
					npc[7].SetDefaults(135); npc[7].position = new Microsoft.Xna.Framework.Vector2(6640f, 4500f); npc[7].active = true;
					npc[7].life = npc[7].lifeMax - 1; npc[7].realLife = 6;
					npc[8].SetDefaults(136); npc[8].position = new Microsoft.Xna.Framework.Vector2(6680f, 4500f); npc[8].active = true;
					npc[8].life = npc[8].lifeMax - 1; npc[8].realLife = 6;
					npc[9].SetDefaults(7); npc[9].position = new Microsoft.Xna.Framework.Vector2(6300f, 4480f); npc[9].active = true;
					npc[9].life = npc[9].lifeMax / 2;
					npc[10].SetDefaults(9); npc[10].position = new Microsoft.Xna.Framework.Vector2(6320f, 4520f); npc[10].active = true;
					npc[10].life = npc[10].lifeMax - 1;
					npc[11].SetDefaults(22); npc[11].position = new Microsoft.Xna.Framework.Vector2(6040f, 4470f); npc[11].active = true;
					npc[11].life = npc[11].lifeMax - 1; npc[11].homeless = true;
					Lighting.Initialize();
					Microsoft.Xna.Framework.Vector2 pc = player[0].Center;
					Console.WriteLine("[ui-record] hb settings=" + HealthBarDrawSettings + " playerCenter=" + pc.X + "," + pc.Y);
					for (int k = 3; k <= 11; k++)
					{
						Microsoft.Xna.Framework.Vector2 q = npc[k].position;
						int tx = (int)((q.X + (float)(npc[k].width / 2)) / 16f), ty = (int)((q.Y + (float)(npc[k].height / 2) + npc[k].gfxOffY) / 16f);
						Console.WriteLine("[ui-record] hb npc " + k + " type=" + npc[k].type + " active=" + npc[k].active + " life=" + npc[k].life + "/" + npc[k].lifeMax
							+ " pos=" + q.X + "," + q.Y + " size=" + npc[k].width + "x" + npc[k].height + " gfx=" + npc[k].gfxOffY + " scale=" + npc[k].scale
							+ " ai0=" + npc[k].ai[0] + " showLife=" + npc[k].ShowLife + " nameOver=" + npc[k].nameOver + " netOffset=" + npc[k].netOffset.X + "," + npc[k].netOffset.Y
							+ " realLife=" + npc[k].realLife + " shimmer=" + npc[k].shimmerTransparency + " homeless=" + npc[k].homeless + " townNPC=" + npc[k].townNPC
							+ " brightness=" + Lighting.Brightness(tx, ty) + " canHit=" + Collision.CanHit(pc, 1, 1, npc[k].Center, 1, 1));
					}
					break;
				}
				case "mpnames":
				{
					// Plan 70 (8c1 part 4, layer 20; UI_STATE=mpnames, env UI_MP_NETMODE=1|2 wraps the overlay, see ProbeNetModeOverlay):
					// the local player (slot 0, team 1) and three others on screen at (6200,4500) "Anna" team 1, (6400,4480) "Ben" team 1,
					// and (6300,4520) "Cy" team 2 (not drawn: another team). The team colours are Main.cs 6802-6807. The plate distance is
					// the default 2000. The probe prints the rows the port takes as inputs.
					screenPosition = new Microsoft.Xna.Framework.Vector2(5900f, 4400f);
					mouseX = 300;
					mouseY = 200;
					Terraria.GameInput.PlayerInput.CacheZoomableValues();
					Main.teamColor[0] = Microsoft.Xna.Framework.Color.White;
					Main.teamColor[1] = new Microsoft.Xna.Framework.Color(218, 59, 59);
					Main.teamColor[2] = new Microsoft.Xna.Framework.Color(59, 218, 85);
					Main.teamColor[3] = new Microsoft.Xna.Framework.Color(59, 149, 218);
					Main.teamColor[4] = new Microsoft.Xna.Framework.Color(242, 221, 100);
					Main.teamColor[5] = new Microsoft.Xna.Framework.Color(224, 100, 242);
					player[0].spectating = -1;
					player[0].team = 1;
					player[1].active = true; player[1].spectating = -1; player[1].team = 1; player[1].name = "Anna";
					player[1].position = new Microsoft.Xna.Framework.Vector2(6200f, 4500f);
					player[2].active = true; player[2].spectating = -1; player[2].team = 1; player[2].name = "Ben";
					player[2].position = new Microsoft.Xna.Framework.Vector2(6400f, 4480f);
					player[3].active = true; player[3].spectating = -1; player[3].team = 2; player[3].name = "Cy";
					player[3].position = new Microsoft.Xna.Framework.Vector2(6300f, 4520f);
					string mpNetMode = Environment.GetEnvironmentVariable("UI_MP_NETMODE");
					if (mpNetMode != null) Main.ActiveClosePlayersTeamOverlay = new ProbeNetModeOverlay(int.Parse(mpNetMode));
					Lighting.Initialize();
					Console.WriteLine("[ui-record] mpnames netMode=" + Main.netMode + " plateDistance=" + Main.teamNamePlateDistance + " mouseTextColor=" + Main.mouseTextColor
						+ " overlay=" + Main.ActiveClosePlayersTeamOverlay.GetType().Name + " uiScale=" + Main.UIScale + " screenSize=" + Main.ScreenSize.X + "x" + Main.ScreenSize.Y + " screenWH=" + screenWidth + "x" + screenHeight + " gravDir=" + player[0].gravDir + " screenPosition=" + screenPosition.X + "," + screenPosition.Y);
					for (int k = 0; k < 4; k++)
						Console.WriteLine("[ui-record] mp player " + k + " active=" + player[k].active + " team=" + player[k].team + " name=" + player[k].name
							+ " pos=" + player[k].position.X + "," + player[k].position.Y + " size=" + player[k].width + "x" + player[k].height
							+ " spectating=" + player[k].spectating + " ghost=" + player[k].ghost + " dead=" + player[k].dead + " gfxOffY=" + player[k].gfxOffY
							+ " netOffset=" + player[k].netOffset.X + "," + player[k].netOffset.Y + " chatTime=" + player[k].chatOverhead.timeLeft + " emote=" + player[k].emoteTime);
					// Vanilla's GetDistance for each other player (private static; reflection, as the sweep prints): the plate position,
					// offScreen and the measurement. The port's inputs are checked against these.
					var gd = typeof(Terraria.GameContent.UI.NewMultiplayerClosePlayersOverlay).GetMethod("GetDistance", BindingFlags.NonPublic | BindingFlags.Static);
					var fontMouse = FontAssets.MouseText.Value;
					for (int k = 1; k <= 3; k++)
					{
						object[] ga = new object[] { fontMouse, player[k], player[k].name, null, false, null };
						gd.Invoke(null, ga);
						Console.WriteLine("[ui-record] mp getdistance " + k + " name=" + player[k].name + " plate=" + ((Microsoft.Xna.Framework.Vector2)ga[3]).X + "," + ((Microsoft.Xna.Framework.Vector2)ga[3]).Y
							+ " offScreen=" + ga[4] + " measure=" + ((Microsoft.Xna.Framework.Vector2)ga[5]).X + "," + ((Microsoft.Xna.Framework.Vector2)ga[5]).Y);
					}
					break;
				}
				case "settingsinv": case "ctrlhint": case "ctrlhintspec": case "ctrlhintearly":
				case "infoall": case "infohide": case "infoinv": case "infocal": case "infoinvhover":
				case "builder": case "builderfew": case "builderhover":
					ProbeInWorld2Fixture(uiState);
					break;
				case "barsclassic": case "barsfancy": case "barsfancytext": case "barshorizontal": case "barshorizontaltext": case "barshorizontalfull":
				case "breath": case "lava": case "buffs":
					ProbeBarsFixture(uiState);
					break;
				case "invgrid": case "invammo": case "invtrash": case "invtrashfull":
					ProbeInvFixture(uiState); break;
				case "eqloadout0": case "eqloadout1": case "eqloadout2": case "eqhide": case "eqflash": case "eqmisc": case "eqmischide": case "eqcartu": case "eqcartd": case "eqcarryarmor": case "eqcarryacc": case "eqcarrydye": case "eqcarryvanity": case "eqcarrymount": case "eqcarrypet":
				case "eqhover-tick": case "eqhover-tickhid": case "eqhover-cart": case "eqhover-cartd": case "eqhover-none":
					ProbeEquipFixture(uiState); break;
				case "hotbar1": case "hotbar2": case "hotbar3": case "hotbarover": case "hotbarlock": case "hotbarlockoff": case "hotbarlockhover": case "hotbarscale":
				case "hotbarsel0": case "hotbarsel1": case "hotbarsel2": case "hotbarsel3": case "hotbarsel4": case "hotbarsel5": case "hotbarsel6": case "hotbarsel7": case "hotbarsel8": case "hotbarsel9":
					ProbeHotbarFixture(uiState); break;
				default: throw new Exception("unknown UI_STATE " + uiState);
			}
		}
		catch (Exception ex) { Console.WriteLine("[ui-record] state setup stopped: " + ex.GetType().Name + " " + ex.Message.Split('\n')[0] + " @" + string.Join(" <- ", (ex.StackTrace ?? "").Split('\n').Where(l => l.Contains(" at ")).Take(4).Select(l => l.Trim()))); }
		typeof(Main).GetMethod("SetupDrawInterfaceLayers", BindingFlags.NonPublic | BindingFlags.Instance).Invoke(this, null);
		var layers = (System.Collections.IList)typeof(Main).GetField("_gameInterfaceLayers", BindingFlags.NonPublic | BindingFlags.Instance).GetValue(this);
		int ok = 0, threw = 0;
		foreach (object layer in layers)
		{
			string name = (string)layer.GetType().GetField("Name").GetValue(layer);
			var scale = (Terraria.UI.InterfaceScaleType)layer.GetType().GetField("ScaleType").GetValue(layer);
			Matrix transform;
			if (scale == Terraria.UI.InterfaceScaleType.Game) { Terraria.GameInput.PlayerInput.SetZoom_World(); transform = GameViewMatrix.ZoomMatrix; }
			else if (scale == Terraria.UI.InterfaceScaleType.UI) { Terraria.GameInput.PlayerInput.SetZoom_UI(); transform = UIScaleMatrix; }
			else { Terraria.GameInput.PlayerInput.SetZoom_Unscaled(); transform = Matrix.Identity; }
			spriteBatch.Begin(SpriteSortMode.Deferred, null, null, null, null, null, transform);
			// Plan 70 (8c1): the mouse at the start of each layer (the in-world layers read it; a layer may change it).
			if (name.Contains("Info Accessories") || name.Contains("Settings Button") || name.Contains("Builder Accessories"))
				Console.WriteLine("[ui-record] layout at " + name + " mH=" + typeof(Main).GetField("mH", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null) + " EquipPage=" + EquipPage + " horizontal=" + ShouldDrawInfoIconsHorizontally + " iconsPerColumn=" + Terraria.UI.Gamepad.UILinkPointNavigator.Shortcuts.NPCS_IconsPerColumn
					+ " iconsTotal=" + Terraria.UI.Gamepad.UILinkPointNavigator.Shortcuts.NPCS_IconsTotal + " playerInventory=" + playerInventory + " ingameOptionsWindow=" + ingameOptionsWindow + " mouseExit=" + mouseExit + " exitScale=" + exitScale
					+ " mouseText=" + mouseText + " mouseInterface=" + player[0].mouseInterface + " mouse=" + mouseX + "," + mouseY + " UIScreen=" + Terraria.GameInput.PlayerInput.UIScreenWidth + "x" + Terraria.GameInput.PlayerInput.UIScreenHeight + " MapStyle=" + mapStyle + " mapEnabled=" + mapEnabled);
			if (Environment.GetEnvironmentVariable("UI_MOUSE_TRACE") != null) Console.WriteLine("[ui-record] mouse at " + name + " mouseX=" + mouseX + " mouseY=" + mouseY + " screen=" + screenPosition.X + "," + screenPosition.Y);
			try
			{
				layer.GetType().GetMethod("DrawSelf", BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Instance).Invoke(layer, null);
				ok++;
			}
			catch (TargetInvocationException tie)
			{
				threw++;
				var e = tie.InnerException ?? tie;
				string frame = string.Join(" <- ", (e.StackTrace ?? "").Split('\n').Where(l => l.Contains(" at ")).Take(8).Select(l => l.Trim().Split(' ')[1].Split('(')[0] + (l.Contains(":") ? "" : "")));
				Console.WriteLine("[ui-record] layer " + name + " threw " + e.GetType().Name + ": " + e.Message.Split('\n')[0] + " @" + frame.Trim());
			}
			spriteBatch.End();
		}
		Console.WriteLine("[ui-record] layers=" + layers.Count + " drawn=" + ok + " threw=" + threw);
		ProbeHotbarExtras(uiState);
		ProbeInvExtras(uiState);
		ProbeEquipExtras(uiState);
	}

	// Plan 70 (8a, question ii; AUDIO_TRACE=<path>): the audio decision trace fixture. The audio system is set up as vanilla's
	// LoadContent does it (SoundEngine.Initialize, SoundEngine.Load, the music-loaded flag), then a fixed list of sound calls
	// (one per overload, at tick 0) and AUDIO_TICKS (default 120) UpdateAudio calls, with the menu flag on for the first half and
	// off for the second. Nothing is drawn. With SDL_AUDIODRIVER=dummy there is no output device. A call that throws is printed
	// as "[audio-trace] failed", and the run goes on (its line is already in the trace: the recorder logs before the call).
	private void ProbeAudioTrace()
	{
		int ticks = int.TryParse(Environment.GetEnvironmentVariable("AUDIO_TICKS"), out int tk) ? tk : 120;
		audioSystem = Terraria.Audio.SoundEngine.Initialize();
		try { Terraria.Audio.SoundEngine.Load(Services); } catch (Exception e) { Console.WriteLine("[audio-trace] load failed: " + e.GetType().Name); }
		typeof(Main).GetField("_musicLoaded", BindingFlags.NonPublic | BindingFlags.Instance).SetValue(this, true);
		Console.WriteLine("[audio-trace] audio supported=" + Terraria.Audio.SoundEngine.IsAudioSupported + " ticks=" + ticks);
		// The style variations and random pitches draw from two static UnifiedRandom fields seeded by the clock (vanilla). The
		// probe seeds them (reflection, probe only) so two runs give the same trace.
		typeof(Terraria.Audio.LegacySoundStyle).GetField("Random", BindingFlags.NonPublic | BindingFlags.Static).SetValue(null, new UnifiedRandom(20261210));
		typeof(Terraria.Audio.SoundStyle).GetField("_random", BindingFlags.NonPublic | BindingFlags.Static).SetValue(null, new UnifiedRandom(20261211));
		var update = typeof(Main).GetMethod("UpdateAudio", BindingFlags.NonPublic | BindingFlags.Instance);
		var pos = new Vector2(400f, 300f);
		var tracked = new Terraria.Audio.LegacySoundStyle(4, 1);
		var looping = new Terraria.Audio.LegacySoundStyle(5, 1);
		var overrides = default(Terraria.Audio.SoundPlayOverrides);
		var calls = new (string, Action)[]
		{
			("PlaySound(int,Vector2)", () => Terraria.Audio.SoundEngine.PlaySound(0, pos, 1, 0f)),
			("PlaySound(LegacySoundStyle,Vector2)", () => Terraria.Audio.SoundEngine.PlaySound(new Terraria.Audio.LegacySoundStyle(2, 1), pos)),
			("PlaySound(LegacySoundStyle,int,int)", () => Terraria.Audio.SoundEngine.PlaySound(new Terraria.Audio.LegacySoundStyle(3, 1, 2), 10, 20, 0.2f, 0.5f)),
			("PlaySound(int,int,int,...)", () => Terraria.Audio.SoundEngine.PlaySound(4, 10, 20, 1, 0.5f, 0.1f)),
			("PlayTrackedSound(SoundStyle,Vector2,overrides)", () => Terraria.Audio.SoundEngine.PlayTrackedSound(tracked, pos, overrides)),
			("PlayTrackedLoopedSound", () => Terraria.Audio.SoundEngine.PlayTrackedLoopedSound(looping, pos, null, overrides)),
			("PlayTrackedSound(SoundStyle)", () => Terraria.Audio.SoundEngine.PlayTrackedSound(tracked)),
		};
		foreach (var (label, call) in calls)
		{
			try { call(); } catch (Exception e) { Console.WriteLine("[audio-trace] failed " + label + ": " + e.GetType().Name + ": " + e.Message); }
		}
		// Plan 70 (8a, question ii, the world trace; AUDIO_WORLD=1, AUDIO_SCENE=day|night): the window has focus (FocusHelper's
		// IsSelectedApplication, which vanilla sets from the window; headless it stays false, so every line had allow false), the
		// game is not in the menu for any tick, and the fixture's world window and local player stand in the world at the surface.
		// The time of day is the scene's. Zones are not computed (no world tiles: the window is air), so the biome choice is the
		// default for a player in air; the scenes differ in time only.
		bool audioWorld = Environment.GetEnvironmentVariable("AUDIO_WORLD") != null;
		string audioScene = Environment.GetEnvironmentVariable("AUDIO_SCENE") ?? "day";
		if (audioWorld)
		{
			Terraria.FocusHelper.IsSelectedApplication = true;
			for (int x = 340; x < 460; x++)
				for (int y = 240; y < 340; y++)
					if (tile[x, y] == null) tile[x, y] = new Tile();
			if (player[0] == null) player[0] = new Player();
			player[0].position = new Vector2(6000f, 4500f);
			myPlayer = 0;
			dayTime = audioScene != "night";
			time = audioScene == "night" ? 0.0 : 13500.0;
			Console.WriteLine("[audio-trace] world=1 scene=" + audioScene + " dayTime=" + dayTime + " time=" + time);
		}
		for (int i = 0; i < ticks; i++)
		{
			gameMenu = !audioWorld && i < ticks / 2;
			try { update.Invoke(this, null); } catch (Exception e) { Console.WriteLine("[audio-trace] tick " + i + " failed: " + e.GetType().Name); }
		}
	}

	private void Probe()
	{
		LoadNPC(1);
		LoadProjectile(9);
		DrawRecorder.Name(TextureAssets.Npc[1].Value, "Images/NPC_1");
		DrawRecorder.Name(TextureAssets.Projectile[9].Value, "Images/Projectile_9");
		DrawRecorder.Name(TextureAssets.Dust.Value, "Images/Dust");

		// Screen: a fixed view; the entities sit inside it.
		screenWidth = 800;
		screenHeight = 600;
		screenPosition = new Vector2(6000f, 4500f);

		// Tiles and lighting: a window of air around the entities, and vanilla's lighting initialised with no light sources.
		for (int x = 380; x < 640; x++)
			for (int y = 280; y < 340; y++)
				if (tile[x, y] == null) tile[x, y] = new Tile();
		Lighting.Initialize();

		// Arrays: vanilla's element objects, all inactive except the seeded entities.
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		for (int i = 0; i < npc.Length; i++) if (npc[i] == null) npc[i] = new NPC();
		for (int i = 0; i < projectile.Length; i++) if (projectile[i] == null) projectile[i] = new Projectile();
		for (int i = 0; i < dust.Length; i++) if (dust[i] == null) dust[i] = new Dust();

		// Seeded instances. Each case is one entity at its own spot, drawn in its own Begin/End with a mark line in the record
		// (DrawRecorder.Mark). NPC slots are 0.., projectile slots are 0.. (vanilla's arrays, the others stay inactive).
		// NPC 1 (blue slime, the first case) and projectile 9 are the baseline. NPC 2 (multi-frame: FindFrame sets the frame
		// rectangle), NPC 668 (Deerclops) and 677 (Faeling) have special draws; projectile 408 (MiniSharkron, a trail: oldPos is
		// filled here with a straight trail, as the projectile's own AI would), 466 (CultistBossLightningOrbArc: its trail draws
		// through DelegateMethods, outside the shim, so it records nothing), 982 (DrawProj_Excalibur, a special draw).
		// Plan 69 (7c part 3 step 5): the fighter group of FindFrame's case 3 (types 3, 52, 132, 186) are drawn too; they get
		// one FindFrame at 20 units/tick, facing right, so their frame is not the seed's 0.
		// Plan 69 (7c part 3 step 7): the last entry is a second Deerclops (668h): a hit flash (localAI[3] 10), an attack with
		// echoes (ai[0] 7, ai[1] 40) and a non-zero frame index (frame.Y 7). Its mark and draw-state label are "668h".
		// Plan 69 (7c part 3 step 7b): the armed zombies 430 and 591 (the swing frames of `ai[2]`, seeded at 7: frame 4).
		// Plan 69 (7c part 3 step 2b): the town block's branch of types 21, 31 and 73 (a skeleton-type NPC, aiStyle 3): drawn
		// generic, at the seed frame 0.
		int[] baseTypes = { 1, 2, 668, 677, 16, 169, 3, 52, 132, 186, 668, 430, 591, 21, 31, 73 };
		string[] baseLabels = { "1", "2", "668", "677", "16", "169", "3", "52", "132", "186", "668h", "430", "591", "21", "31", "73" };
		// Plan 69 (7c part 4 step 1): the type batch. Each type is drawn in three frames: "f0" frame 0 facing right, "fm" the
		// middle frame facing left, "fl" the last frame facing right (the walk, the attack and the sit frames of a town
		// NPC are in that range). The fighter group (53 ... 691), the armed zombies (431-436), the town block's plain, pet,
		// slime and type-test types (a sample of each group, the 18 excluded types).
		int[] batchTypes = {
			53, 161, 187, 188, 189, 200, 223, 251, 254, 255, 319, 320, 321, 331, 332, 342, 536, 590, 691,
			431, 432, 433, 434, 435, 436,
			17, 18, 19, 20, 22, 26, 27, 28, 37, 38, 54, 107, 124, 142, 160, 178, 228, 229, 353, 368, 550, 588, 633,
			637, 638, 656, 670, 678, 679, 680, 681, 682, 683, 684,
			44, 77, 120, 140, 159, 167, 197, 201, 202, 294, 295, 296, 326, 462, 489, 534, 632 };
		var typeList = new List<int>(baseTypes);
		var labelList = new List<string>(baseLabels);
		for (int b = 0; b < batchTypes.Length; b++)
			for (int v = 0; v < 3; v++) { typeList.Add(batchTypes[b]); labelList.Add(batchTypes[b] + "f" + "0ml"[v]); }
		int[] npcTypes = typeList.ToArray();
		string[] npcLabels = labelList.ToArray();
		var seeded = new NPC[npcTypes.Length];
		int[] projTypes = { 9, 408, 466, 982 };
		gameMenu = false;
		for (int i = 0; i < npcTypes.Length; i++)
		{
			var n = new NPC();
			n.SetDefaults(npcTypes[i]);
			n.whoAmI = i;
			n.position = new Vector2(6400f + 96f * (i % 40), 4800f + 96f * (i / 40));
			n.active = true;
			if (i >= baseTypes.Length)
			{
				// A batch entry: its frame (0, the middle, the last) and facing (right, left, right), read by its draw.
				int v = (i - baseTypes.Length) % 3;
				n.SetFrameSize();
				int frames = Main.npcFrameCount[npcTypes[i]];
				int k = v == 0 ? 0 : (v == 1 ? frames / 2 : frames - 1);
				n.frame.Y = k * n.frame.Height;
				n.spriteDirection = v == 1 ? -1 : 1;
				n.direction = n.spriteDirection;
			}
			if (npcTypes[i] == 2) n.FindFrame();
			if (npcLabels[i] == "430" || npcLabels[i] == "591")
			{
				n.ai[2] = 7f; // the swing timer: the swing frame (index 4) on the first draw
				n.FindFrame();
			}
			if (npcLabels[i] == "668h")
			{
				n.SetFrameSize(); // the frame rectangle first (it is set once), then the fixture's frame index
				n.frame.Y = 7;
				n.ai[0] = 7f;
				n.ai[1] = 40f;
				n.localAI[3] = 10f;
			}
			// Plan 69 (7c part 3 step 6): Faeling's trail is oldPos (60 entries, TrailCacheLength[677]), which its draw reads
			// relative to the position. A fresh NPC has zeros there, so the trail landed far off screen (the 7a note). The
			// fixture fills it with a straight trail behind the NPC, as for projectile 408; the AI would fill it in play.
			if (npcTypes[i] == 677) for (int t = 0; t < n.oldPos.Length; t++) n.oldPos[t] = n.position - new Vector2(3f * t, 0f);
			if (npcTypes[i] == 3 || npcTypes[i] == 52 || npcTypes[i] == 132 || npcTypes[i] == 186)
			{
				n.velocity = new Vector2(20f, 0f);
				n.direction = 1;
				n.FindFrame();
			}
			seeded[i] = n;
		}
		for (int i = 0; i < projTypes.Length; i++)
		{
			var p = new Projectile();
			p.SetDefaults(projTypes[i]);
			p.whoAmI = i;
			p.position = new Vector2(6400f + 96f * i, 4900f);
			p.owner = 0;
			p.active = true;
			for (int t = 0; t < p.oldPos.Length; t++) p.oldPos[t] = p.position - new Vector2(3f * t, 0f);
			// DrawProj_Excalibur's swing state: ai[1] is the swing length and localAI[0] the swing time (its progress is their
			// ratio: 0/0 gave NaN geometry in the first run). ai[0] is the swing direction (1: not flipped). A seeded state.
			if (projTypes[i] == 982) { p.ai[0] = 1f; p.ai[1] = 30f; p.localAI[0] = 15f; }
			projectile[i] = p;
		}

		// Plan 69 (7c part 3 step 3b): vanilla's FindFrame for 120 ticks from a fresh NPC, with scripted inputs (velocity
		// and aiAction set before each call; nothing else changes). The walk group (type 1) and the flyer group (type 2).
		// Each tick prints the frame index (frame.Y / frame.Height) and frameCounter; the port's npc_frame::advance is run on
		// the same inputs by examples/npc_frame_check.
		// The fighter group (types 3, 52, 132, 186) also gets a scripted `direction` (it flips every 25 ticks, so the walk
		// turns against the velocity at times) and prints `spriteDirection` before and after each call (`pre`, `dir`).
		// Faeling (677) is in the list too: its frame.Y is the cell row (0..4), printed raw (not as pixels).
		// Plan 69 (7c part 3 town step 3): the Guide (22), the Demolitionist (38) and the Goblin Tinkerer (107), the town block's
		// plain types. Script (set below, per tick): walk at 1.5 on the ground (0-29, the frame wraps), idle (30-49), ai[0] 2
		// on the ground (50-99: the 40-tick hold, then the last frame and back to 0), ai[0] 5 (100-109: the hold frame), and
		// airborne at -2 with ai[0] 0 (110-119: frame 1).
		// Plan 69 (7c part 4 step 1): the rest of the fighter group (FindFrame case 3), so the batch's fighter types are checked too.
		foreach (int ft in new[] { 1, 2, 3, 52, 132, 186, 53, 161, 187, 188, 189, 200, 223, 251, 254, 255, 319, 320, 321, 331, 332, 342, 536, 590, 691, 677, 430, 431, 432, 433, 434, 435, 436, 591, 21, 31, 73, 22, 38, 107, 17, 18 })
		{
			NPC fn = new NPC();
			fn.SetDefaults(ft);
			fn.SetFrameSize();
			var fic = System.Globalization.CultureInfo.InvariantCulture;
			for (int tk = 0; tk < 120; tk++)
			{
				fn.velocity = new Vector2(tk % 40 < 20 ? 1.5f : 0f, (tk / 10) % 3 == 0 ? -2f : ((tk / 10) % 3 == 1 ? 2f : 0f));
				fn.aiAction = (tk >= 30 && tk < 38) ? 1 : 0;
				fn.direction = (tk / 25) % 2 == 0 ? 1 : -1;
				// The armed zombies' swing (ai[2], 1 to 20 over ticks 60-79, then 0), as their AI sets it.
				if ((ft >= 430 && ft <= 436) || ft == 591) fn.ai[2] = (tk >= 60 && tk < 80) ? (tk - 59) : 0f;
				// Types 21, 31, 73 (plan 69 7c part 3 step 2b): the fighter AI's ai[0] hold, 0 and then 1000 to 1002 cycling from
				// tick 60 to 99 (so 1001, the frame hold, falls on grounded ticks 82, 85 and 88), back to 0 after.
				if (ft == 21 || ft == 31 || ft == 73) fn.ai[0] = (tk >= 60 && tk < 100) ? 1000f + (tk % 3) : 0f;
				if (ft == 17 || ft == 18 || ft == 22 || ft == 38 || ft == 107)
				{
					fn.velocity = new Vector2(tk < 30 ? 1.5f : 0f, (tk >= 110 && tk < 120) ? -2f : 0f);
					fn.ai[0] = tk < 50 ? 0f : (tk < 100 ? 2f : (tk < 110 ? 5f : 0f));
				}
				int pre = fn.spriteDirection;
				fn.FindFrame();
				Console.WriteLine("[frame-seq] npc " + ft + " t=" + tk + " vx=" + fn.velocity.X.ToString("R", fic) + " vy=" + fn.velocity.Y.ToString("R", fic) + " ai=" + fn.aiAction + " dirIn=" + fn.direction + " pre=" + pre + " dir=" + fn.spriteDirection + " index=" + (ft == 677 ? fn.frame.Y : (fn.frame.Height > 0 ? fn.frame.Y / fn.frame.Height : -1)) + " counter=" + fn.frameCounter.ToString("R", fic) + " ai2=" + fn.ai[2].ToString("R", fic) + " ai0=" + fn.ai[0].ToString("R", fic));
			}
		}

		// Plan 69, 7c part 3 (step 3, branch 11): ai[0] 11 on the ground for 120 ticks, types 17, 18, 22, 38, 107 (the town
		// block's plain types; 17 and 18 have no type test in this branch). Per tick, before and after FindFrame: the index
		// and frameCounter, and what the call spawned: the new active dust of type 216, the new active gores of types 580-582,
		// and the new emote bubbles (EmoteBubble.byID). None of them expires inside FindFrame, so the difference is the spawn.
		// The reset at frameCounter >= 100 draws Main.rand (vanilla's stream): the check treats that tick as random.
		foreach (int ft in new[] { 17, 18, 22, 38, 107 })
		{
			NPC tn = new NPC();
			tn.SetDefaults(ft);
			tn.SetFrameSize();
			tn.position = new Vector2(6400f, 4900f);
			tn.direction = 1;
			tn.spriteDirection = 1;
			var tic = System.Globalization.CultureInfo.InvariantCulture;
			for (int tk = 0; tk < 120; tk++)
			{
				tn.velocity = Vector2.Zero;
				tn.ai[0] = 11f;
				int preIdx = tn.frame.Height > 0 ? tn.frame.Y / tn.frame.Height : -1;
				double preCnt = tn.frameCounter;
				int dustBefore = CountActiveDust(216, 216);
				int goreBefore = CountActiveGore(580, 582);
				int emoteBefore = EmoteBubble.byID.Count;
				tn.FindFrame();
				int dustNew = CountActiveDust(216, 216) - dustBefore;
				int goreNew = CountActiveGore(580, 582) - goreBefore;
				int emoteNew = EmoteBubble.byID.Count - emoteBefore;
				int postIdx = tn.frame.Height > 0 ? tn.frame.Y / tn.frame.Height : -1;
				Console.WriteLine("[town11] npc " + ft + " t=" + tk + " pre=" + preIdx + "," + preCnt.ToString("R", tic) + " post=" + postIdx + "," + tn.frameCounter.ToString("R", tic)
					+ " dust=" + dustNew + " gore=" + goreNew + " emote=" + emoteNew + " frames=" + frame_count_probe(ft));
			}
		}

		// Plan 69, 7c part 3 (town batch, 2026-12-07): the town block's branches for the plain types (the 2026-12-07 list in
		// npc_frame::TOWN_PLAIN_GROUP). Each scenario is one branch (`ai[0]` fixed for the scenario, 120 ticks; 320 for 6 and 24,
		// whose cycles run to 300 and 240) on a fresh NPC, grounded (velocity.Y 0) with scripted velocity.X, `ai[1]` (a ramp
		// 0 to 44: the thresholds of 9 and of 15 at NPCID.Sets.AttackTime), `ai[2]` (a ramp -0.5 to 0.475: GetShootingFrame's
		// thresholds) and `direction`. The lines are `[frame-seq]` with `scen=<name>` and the effects of the call: `fxdust`
		// (the new active dust of types 139-142 and 216), `fxgore` (580-582) and `fxemote` (`<id>,<time>` or `-`).
		const int NB_SLOT = 190;
		const int SELF_SLOT = 191;
		string[] scenNames = { "tail", "a2", "a5", "a6", "a9", "a10", "a11", "a12", "a14", "a15", "a18", "a20", "a21", "a22", "a23", "a24", "a25", "a1001" };
		int[] plainTypes = { 17, 18, 22, 38, 107, 19, 20, 26, 27, 28, 37, 54, 78, 79, 80, 104, 108, 124, 142, 160, 162, 178, 181, 185, 196, 198, 203, 207, 208, 209, 212, 213, 227, 228, 229, 287, 310, 311, 312, 313, 314, 322, 323, 324, 338, 339, 340, 353, 368, 369, 441, 453, 460, 463, 550, 588, 630, 635, 663 };
		var fic2 = System.Globalization.CultureInfo.InvariantCulture;
		// The gore pool: vanilla's NewGore reads each slot's `active`, so every slot needs an object (a 1 in 30 gore spawn of ai[0] 11).
		for (int gi = 0; gi < gore.Length; gi++) if (gore[gi] == null) gore[gi] = new Gore();
		// Plan 69, 7c part 3 (town step 2, 2026-12-07): the pets and the town slimes (IsTownPet: 637, 638, 656, 670, 678-684) take
		// the same scenarios, and the ai[0] 3, 4, 7, 16, 17 and 19 states too (CanTalk and the 7/19 branch leave them out).
		int[] petSlimeTypes = { 637, 638, 656, 670, 678, 679, 680, 681, 682, 683, 684 };
		string[] petExtra = { "a3", "a4", "a7", "a16", "a17", "a19" };
		// Plan 69, 7c part 3 (town step 3, 2026-12-07): the excluded types with a type test (npc_frame::TOWN_EXTRA_GROUP). Only 633
		// is town-like (CanTalk: its ai[0] 3/4/16/17 need the emote, so no ai[0] 3/4/16/17 here); the others take the tail for those.
		int[] extraTypes = { 44, 77, 120, 140, 159, 167, 197, 201, 202, 294, 295, 296, 326, 462, 489, 534, 632, 633 };
		string[] extraExtra = { "a3", "a4", "a16", "a17" };
		int total = plainTypes.Length + petSlimeTypes.Length + extraTypes.Length;
		int[] allTypes = new int[total];
		plainTypes.CopyTo(allTypes, 0);
		petSlimeTypes.CopyTo(allTypes, plainTypes.Length);
		extraTypes.CopyTo(allTypes, plainTypes.Length + petSlimeTypes.Length);
		foreach (int ft in allTypes)
		{
			bool pet = System.Array.IndexOf(petSlimeTypes, ft) >= 0;
			bool extra = System.Array.IndexOf(extraTypes, ft) >= 0;
			string[] scenList = scenNames;
			// Plan 69, 7c part 4 step 1 (2026-12-07): the plain types also take ai[0] 7 and 19 (the 7/19 frame cycle with its
			// bubbles at frameCounter 16 and 160; pets are excluded by IsTownPet and take them through petExtra).
			if (!pet && System.Array.IndexOf(extraTypes, ft) < 0)
			{
				scenList = new string[scenNames.Length + 2];
				scenNames.CopyTo(scenList, 0);
				scenList[scenNames.Length] = "a7";
				scenList[scenNames.Length + 1] = "a19";
			}
			if (pet)
			{
				scenList = new string[scenNames.Length + petExtra.Length];
				scenNames.CopyTo(scenList, 0);
				petExtra.CopyTo(scenList, scenNames.Length);
			}
			else if (extra)
			{
				// 633 has ai[0] 13 (its own cycle lengths, the same branch as 10); the others take the tail for 3, 4, 16 and 17.
				string[] ex = ft == 633 ? new string[] { "a13" } : extraExtra;
				scenList = new string[scenNames.Length + ex.Length];
				scenNames.CopyTo(scenList, 0);
				ex.CopyTo(scenList, scenNames.Length);
			}
			// Plan 69, 7c part 4 step 1 (2026-12-07): the emote exchange of ai[0] 3 and 4 with a neighbour in Main.npc[NB_SLOT]
			// (`n` scenarios: "a3n22" is ai[0] 3 with a Guide neighbour, "a3n1" with a blue slime that cannot talk). The scenario
			// NPC sits in Main.npc[SELF_SLOT] and its ai[2] is the neighbour's slot.
			// Plan 69, 7c part 4 side fix: "k16n22" and "m16n22" are ai[0] 16 pairs whose speaker starts with localAI[2] = 1 (k)
			// or localAI[3] = 1 (m): the side rule then has a side each way, so the counters on entry decide the pick.
			string[] nbScen = { "a3n22", "a4n22", "a3n1", "a16n22", "a17n22", "a16n1", "k16n22", "m16n22" };
			string[] withNb = new string[scenList.Length + nbScen.Length];
			scenList.CopyTo(withNb, 0);
			nbScen.CopyTo(withNb, scenList.Length);
			scenList = withNb;
			foreach (string scen in scenList)
			{
				int ticks = (scen == "a6" || scen == "a24" || scen == "a7" || scen == "a19" || scen.Contains("n")) ? 320 : 120;
				NPC pn = new NPC();
				pn.SetDefaults(ft);
				pn.SetFrameSize();
				pn.position = new Vector2(6400f, 4900f);
				pn.direction = 1;
				pn.spriteDirection = 1;
				if (scen.StartsWith("k")) pn.localAI[2] = 1f;
				if (scen.StartsWith("m")) pn.localAI[3] = 1f;
				NPC nbNpc = null;
				if (scen.Contains("n"))
				{
					int nbType = int.Parse(scen.Substring(scen.IndexOf('n') + 1), System.Globalization.CultureInfo.InvariantCulture);
					nbNpc = new NPC();
					nbNpc.SetDefaults(nbType);
					nbNpc.SetFrameSize();
					nbNpc.position = new Vector2(6400f, 4900f);
					nbNpc.whoAmI = NB_SLOT;
					nbNpc.active = true;
					Main.npc[NB_SLOT] = nbNpc;
					pn.whoAmI = SELF_SLOT;
					pn.active = true;
					Main.npc[SELF_SLOT] = pn;
				}
				for (int tk = 0; tk < ticks; tk++)
				{
					float vxs = tk % 40 < 20 ? 1.5f : 0f;
					pn.velocity = new Vector2(vxs, 0f);
					pn.aiAction = 0;
					pn.direction = (tk / 25) % 2 == 0 ? 1 : -1;
					pn.ai[0] = 0f;
					if (scen == "tail")
					{
						// The grounded tail with the airborne ticks (velocity.Y -2 and 2 in turn, then 0).
						pn.velocity = new Vector2(tk % 40 < 20 ? 1.5f : 0f, (tk / 10) % 3 == 0 ? -2f : ((tk / 10) % 3 == 1 ? 2f : 0f));
					}
					else
					{
						// The scenario name is "a" and the ai[0] value (a1001 is the ai[0] 1001 hold).
						pn.ai[0] = float.Parse(scen.Substring(1).Split('n')[0], System.Globalization.CultureInfo.InvariantCulture);
					}
					pn.ai[1] = tk % 45;
					pn.ai[2] = ((tk % 40) - 20) / 40f;
					if (nbNpc != null) pn.ai[2] = NB_SLOT;
					int pre = pn.spriteDirection;
					int dustBefore = CountActiveDust(139, 142) + CountActiveDust(216, 216);
					int goreBefore = CountActiveGore(580, 582);
					var emoteIds = new HashSet<int>(EmoteBubble.byID.Keys);
					// The fixture slots are placed before each call: the probe's neighbour must be the object `Main.npc[ai[2]]` reads.
					if (nbNpc != null) { Main.npc[NB_SLOT] = nbNpc; Main.npc[SELF_SLOT] = pn; }
					// The counters on entry to FindFrame (`slp`, `nblp`): what the snapshot's `emote_pre` carries (plan 69, 7c part 4).
					string slPre = pn.localAI[2].ToString("R", fic2) + "," + pn.localAI[3].ToString("R", fic2);
					string nblPre = nbNpc != null ? nbNpc.localAI[2].ToString("R", fic2) + "," + nbNpc.localAI[3].ToString("R", fic2) : "-";
					pn.FindFrame();
					int dustNew = CountActiveDust(139, 142) + CountActiveDust(216, 216) - dustBefore;
					int goreNew = CountActiveGore(580, 582) - goreBefore;
					string emoteText = "-";
					string ancText = "-1";
					// Every new bubble of the tick: `time@anchor` (anchor = the NPC's whoAmI, -1 for none) and its emote id.
					var newBubbles = new List<string>();
					var newIds = new List<string>();
					foreach (var kv in EmoteBubble.byID)
						if (!emoteIds.Contains(kv.Key))
						{
							emoteText = kv.Value.emote + "," + kv.Value.lifeTime;
							int anc = (kv.Value.anchor.entity as NPC) != null ? (kv.Value.anchor.entity as NPC).whoAmI : -1;
							ancText = anc.ToString();
							newBubbles.Add(kv.Value.lifeTime + "@" + anc);
							newIds.Add(kv.Value.emote.ToString());
						}
					string fxb = newBubbles.Count == 0 ? "-" : string.Join(";", newBubbles);
					string fxe = newIds.Count == 0 ? "-" : string.Join(";", newIds);
					Console.WriteLine("[frame-seq] npc " + ft + " scen=" + scen + " t=" + tk + " vx=" + pn.velocity.X.ToString("R", fic2) + " vy=" + pn.velocity.Y.ToString("R", fic2) + " ai=0 dirIn=" + pn.direction + " pre=" + pre + " dir=" + pn.spriteDirection + " index=" + (pn.frame.Height > 0 ? pn.frame.Y / pn.frame.Height : -1) + " counter=" + pn.frameCounter.ToString("R", fic2) + " ai2=" + pn.ai[2].ToString("R", fic2) + " ai0=" + pn.ai[0].ToString("R", fic2) + " ai1=" + pn.ai[1].ToString("R", fic2) + " fxdust=" + dustNew + " fxgore=" + goreNew + " fxemote=" + emoteText + " ct=" + (pn.CanTalk ? 1 : 0) + " nbt=" + (nbNpc != null ? nbNpc.type : -1) + " nbct=" + (nbNpc != null && nbNpc.CanTalk ? 1 : 0) + " fxanc=" + ancText + " fxb=" + fxb + " fxe=" + fxe + " slp=" + slPre + " nblp=" + nblPre + " sl=" + pn.localAI[2].ToString("R", fic2) + "," + pn.localAI[3].ToString("R", fic2) + " nbl=" + (nbNpc != null ? nbNpc.localAI[2].ToString("R", fic2) + "," + nbNpc.localAI[3].ToString("R", fic2) : "-"));
					if (nbNpc != null)
					{
						// Restore the slots: empty NPCs, as the other scenarios see them.
						Main.npc[NB_SLOT] = new NPC();
						Main.npc[SELF_SLOT] = new NPC();
					}
				}
			}
		}

		// Dust.NewDust does nothing on the menu; the probe is in the world state (the menu is not run).
		var saved = rand;
		rand = new UnifiedRandom(20261206);
		try
		{
			for (int k = 0; k < 24; k++)
			{
				Vector2 at = new Vector2(6000f + rand.Next(0, 400), 4500f + rand.Next(0, 300));
				Dust.NewDust(at, 4, 4, 6, 0f, 0f, 0, default(Microsoft.Xna.Framework.Color), 1f);
			}
		}
		finally
		{
			rand = saved;
		}

		// Plan 69, 7c part 4 step 3 (DRAW_LIGHT=1): vanilla's engine light at each NPC's centre instead of the no-lights black.
		// Each case gets an AddLight at its centre tile, the colour and strength from its slot (so the cases see different
		// levels and hues), then vanilla's LightTiles lights the window once. The state dump reads the same GetColor.
		if (Environment.GetEnvironmentVariable("DRAW_LIGHT") != null)
		{
			// The engine works in steps (its minimap, then the processed area in parts), so the window is lit as the main loop
			// does it: the lights are added and LightTiles runs once per frame, for a fixed number of frames.
			var area = new Microsoft.Xna.Framework.Rectangle(380, 280, 260, 60);
			// The engine swaps its per-frame light lists on Main.GameUpdateCount (private here): one update per frame, as the loop.
			FieldInfo updateCount = typeof(Main).GetField("_gameUpdateCount", BindingFlags.NonPublic | BindingFlags.Static);
			for (int frame = 0; frame < 400; frame++)
			{
				updateCount.SetValue(null, (uint)updateCount.GetValue(null) + 1u);
				for (int i = 0; i < npcTypes.Length; i++)
				{
					NPC dn = seeded[i];
					int tx = (int)((double)dn.position.X + (double)dn.width * 0.5) / 16;
					int ty = (int)((double)dn.position.Y + (double)dn.height * 0.5) / 16;
					float level = new[] { 0.25f, 0.5f, 0.75f, 1.0f }[i % 4];
					Lighting.AddLight(tx, ty, level * ((i * 37) % 100) / 100f, level * ((i * 53) % 100) / 100f, level * ((i * 71) % 100) / 100f);
				}
				Lighting.LightTiles(area);
			}
			int lit = 0;
			for (int i = 0; i < npcTypes.Length; i++)
			{
				NPC dn = seeded[i];
				Microsoft.Xna.Framework.Color lc = Lighting.GetColor((int)((double)dn.position.X + (double)dn.width * 0.5) / 16, (int)(((double)dn.position.Y + (double)dn.height * 0.5) / 16.0));
				if (lc.R + lc.G + lc.B > 0) lit++;
			}
			Console.WriteLine("[draw-light] " + npcTypes.Length + " NPC centres, " + lit + " lit after 400 frames");
		}

		// The vanilla draw calls, one Begin/End per entity (vanilla's loops use one Begin/End for each list). A failure inside
		// vanilla's draw of one case is recorded, and the next case still runs.
		// Plan 69 (7c part 4 step 6): the visual clocks are draw inputs of 668 (the glow), 677 (the hue) and 683 (the pulse). Each
		// case is drawn at four clock sets, set here as vanilla's own fields (the update does not run in the probe): the port's
		// check then covers several clock values. Labels carry the set index (`<case>@<k>`).
		double[] clockTfve = { 0.0, 1234.0, 215999.0, 77777.0 };
		float[] clockGt = { 0f, 45.5f, 3599.75f, 1800.25f };
		for (int ck = 0; ck < clockTfve.Length; ck++)
		{
			Main.timeForVisualEffects = clockTfve[ck];
			Main.GlobalTimeWrappedHourly = clockGt[ck];
			for (int i = 0; i < npcTypes.Length; i++)
			{
				string label = npcLabels[i] + "@" + ck;
				DrawRecorder.Mark("npc " + label);
				spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
				try
				{
					// Plan 69 (7c part 3 step 3): the state this draw reads, for the port's check (the same fields, the light
					// at the centre as DrawNPCDirect takes it, the screen position). Read before the draw; nothing is written.
					{
						NPC dn = seeded[i];
						dn.SetFrameSize(); // DrawNPCDirect's first step (idempotent): the frame the draw reads
						Microsoft.Xna.Framework.Color lc = Lighting.GetColor((int)((double)dn.position.X + (double)dn.width * 0.5) / 16, (int)(((double)dn.position.Y + (double)dn.height * 0.5) / 16.0));
						var ic = System.Globalization.CultureInfo.InvariantCulture;
						Console.WriteLine("[draw-state] npc " + label
							+ " type=" + dn.type + " aiStyle=" + dn.aiStyle
							+ " pos=" + dn.position.X.ToString("R", ic) + "," + dn.position.Y.ToString("R", ic)
							+ " size=" + dn.width + "," + dn.height
							+ " scale=" + dn.scale.ToString("R", ic) + " rot=" + dn.rotation.ToString("R", ic)
							+ " dir=" + dn.spriteDirection + " gfxOffY=" + dn.gfxOffY.ToString("R", ic)
							+ " alpha=" + dn.alpha
							+ " color=" + dn.color.R + "," + dn.color.G + "," + dn.color.B + "," + dn.color.A
							+ " frame=" + dn.frame.X + "," + dn.frame.Y + "," + dn.frame.Width + "," + dn.frame.Height
							+ " light=" + lc.R + "," + lc.G + "," + lc.B + "," + lc.A
							+ " npcFrameCount=" + Main.npcFrameCount[npcTypes[i]]
							+ " tex=" + TextureAssets.Npc[npcTypes[i]].Width() + "x" + TextureAssets.Npc[npcTypes[i]].Height()
							+ " screen=" + screenPosition.X.ToString("R", ic) + "," + screenPosition.Y.ToString("R", ic)
							+ " shimmer=" + dn.shimmerTransparency.ToString("R", ic)
							+ " ai0=" + dn.ai[0].ToString("R", ic) + " ai1=" + dn.ai[1].ToString("R", ic)
							+ " localAI3=" + dn.localAI[3].ToString("R", ic)
							+ " whoAmI=" + dn.whoAmI
							+ " townNPC=" + (dn.townNPC ? 1 : 0) + " townSlime=" + (NPCID.Sets.IsTownSlime[npcTypes[i]] ? 1 : 0)
							+ " tfve=" + Main.timeForVisualEffects.ToString("R", ic) + " gt=" + Main.GlobalTimeWrappedHourly.ToString("R", ic)
							+ " oldpos=" + string.Join(";", Array.ConvertAll(dn.oldPos, v => v.X.ToString("R", ic) + ":" + v.Y.ToString("R", ic))));
					}
					DrawNPCDirect(spriteBatch, seeded[i], false, screenPosition);
				}
				catch (Exception e)
				{
					Console.WriteLine("[draw-probe] npc " + label + " draw failed: " + e.GetType().Name + " at " + FirstFrames(e));
				}
				spriteBatch.End();
			}
		}
		for (int i = 0; i < projTypes.Length; i++)
		{
			DrawRecorder.Mark("proj " + projTypes[i]);
			spriteBatch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, DefaultSamplerState, DepthStencilState.None, Rasterizer, null, Transform);
			try
			{
				DrawProjDirect(projectile[i]);
			}
			catch (Exception e)
			{
				Console.WriteLine("[draw-probe] proj " + projTypes[i] + " draw failed: " + e.GetType().Name + " at " + FirstFrames(e));
			}
			spriteBatch.End();
		}

		int active = 0;
		for (int i = 0; i < dust.Length; i++) if (dust[i] != null && dust[i].active) active++;
		Console.WriteLine("[draw-probe] active dust before DrawDust: " + active + ", maxDustToDraw " + maxDustToDraw);
		DrawDust();
	}

	// Plan 69, 7b data check (DUST_DUMP=<dir>). Vanilla's Dust.NewDust and Dust.UpdateDust run on a fixed fixture and are
	// written as JSON lines: fixture.jsonl (tiles, player, the update's scalar state), spawn.jsonl (each NewDust call with its
	// arguments and the slot as it stands right after the call), update.jsonl (the dust after the spawns, then the dust and
	// the statics after each UpdateDust tick). Floats are written as their IEEE bits (int32), so the comparison is exact.
	// Light: Main.gameMenu makes Lighting.GetColor return Color.White (vanilla's own path), so the light is constant during
	// the update. NewDust returns at once on a menu, so the spawns run with the flag off and the update with it on.
	private void ProbeDust()
	{
		string dir = Environment.GetEnvironmentVariable("DUST_DUMP");
		Directory.CreateDirectory(dir);
		int ticks = EnvInt("DUST_TICKS", 120);
		int maxDraw = EnvInt("DUST_MAX", 6000);
		const int SeedSpawn = 20261206;
		const int SeedUpdate = 20261207;

		SetupDustWindow();

		using (var f = new StreamWriter(Path.Combine(dir, "fixture.jsonl")))
		{
			f.WriteLine("{\"header\":{\"seed_spawn\":" + SeedSpawn + ",\"seed_update\":" + SeedUpdate + ",\"ticks\":" + ticks
				+ ",\"capacity\":6000,\"max_dust_to_draw\":" + maxDraw + ",\"screen_position\":[" + Fb(6000f) + "," + Fb(4500f)
				+ "],\"screen_width\":800,\"screen_height\":600,\"light\":\"GetColor=White (gameMenu)\"}}");
			for (int x = 360; x < 440; x++)
				for (int y = 265; y < 335; y++)
				{
					Tile t = Main.tile[x, y];
					bool act = t.active();
					f.WriteLine("{\"tile\":[" + x + "," + y + "],\"active\":" + B(act) + ",\"in_active\":" + B(t.inActive())
						+ ",\"solid\":" + B(Main.tileSolid[t.type]) + ",\"solid_top\":" + B(Main.tileSolidTop[t.type])
						+ ",\"half_brick\":" + B(t.halfBrick()) + ",\"slope\":" + t.slope() + ",\"liquid\":" + t.liquid + "}");
				}
			var pl = new Player();
			pl.position = new Vector2(6400f, 4640f);
			pl.oldPosition = pl.position;
			Main.player[Main.myPlayer] = pl;
			f.WriteLine("{\"player\":{\"position\":[" + Fb(pl.position.X) + "," + Fb(pl.position.Y) + "],\"old_position\":["
				+ Fb(pl.oldPosition.X) + "," + Fb(pl.oldPosition.Y) + "],\"velocity\":[" + Fb(pl.velocity.X) + "," + Fb(pl.velocity.Y)
				+ "],\"center\":[" + Fb(pl.Center.X) + "," + Fb(pl.Center.Y) + "],\"wet\":" + B(pl.wet) + "}}");
		}

		// Spawns: every type 0..Count-1, two each, at fixed spots on the screen with fixed arguments. Each call's result is
		// written before the post-spawn tweaks (noGravity, noLight, fadeIn, ...), which the update's initial state keeps.
		int typeCount = DustID.Count;
		for (int i = 0; i < Main.dust.Length; i++) Main.dust[i] = new Dust();
		Dust.dCount = 0f;
		Dust.lavaBubbles = 0;
		Main.snowDust = 0;
		Dust.SandStormCount = 0;
		maxDustToDraw = maxDraw;
		rand = new UnifiedRandom(SeedSpawn);
		var tweakRecords = new List<Tuple<int, int, int>>();
		using (var sp = new StreamWriter(Path.Combine(dir, "spawn.jsonl")))
		{
			int call = 0;
			for (int t = 0; t < typeCount; t++)
			{
				for (int k = 0; k < 2; k++)
				{
					int px16 = 376 + (t * 13 + k * 5) % 49;
					int py16 = 282 + (t * 7 + k * 3) % 35;
					var pos = new Vector2(16f * px16 + (t % 8) * 2f, 16f * py16 + (t % 5) * 3f);
					int w = (t % 3) * 4;
					int h = (t % 4) * 4;
					float speedX = ((t * 3 + k) % 9 - 4) * 0.5f;
					float speedY = ((t + k * 2) % 7 - 3) * 0.6f;
					int alpha = (t * 17 + k * 40) % 200;
					var color = new Microsoft.Xna.Framework.Color((t * 37) % 256, (t * 73) % 256, (t * 151 + k * 50) % 256, 255);
					float scale = 0.6f + ((t + k) % 6) * 0.25f;
					int ret = Dust.NewDust(pos, w, h, t, speedX, speedY, alpha, color, scale);
					Dust d = Main.dust[ret];
					sp.WriteLine("{\"call\":" + call + ",\"type\":" + t + ",\"args\":{\"position\":[" + Fb(pos.X) + "," + Fb(pos.Y)
						+ "],\"width\":" + w + ",\"height\":" + h + ",\"speed\":[" + Fb(speedX) + "," + Fb(speedY) + "],\"alpha\":" + alpha
						+ ",\"color\":[" + color.R + "," + color.G + "," + color.B + "," + color.A + "],\"scale\":" + Fb(scale)
						+ "},\"ret\":" + ret + ",\"slot\":" + DustJson(ret, d) + "}");
					call++;
					tweakRecords.Add(Tuple.Create(ret, t, k));
				}
			}
		}
		// Post-spawn tweaks (the state the update starts from). They are not part of the spawn comparison.
		foreach (var rec in tweakRecords)
		{
			Dust d = Main.dust[rec.Item1];
			if (!d.active) continue;
			int t = rec.Item2;
			int k = rec.Item3;
			if (k == 1 && t % 2 == 1) d.noGravity = true;
			if (t % 5 == 0) d.noLight = true;
			if (t % 4 == 1 && k == 0) d.fadeIn = 0.5f;
			if (t % 7 == 2 && k == 1) d.noLightEmittance = true;
			if (t % 9 == 3) d.fullBright = true;
			// Type 235 with fadeIn in (0, 100) reads Main.player[fadeIn - 1].Center and normalizes (Dust.cs 2155-2168).
			if (t == 235) d.fadeIn = 1f;
		}

		// DUST_DCOUNT (optional) sets dCount before the update: vanilla resets it to 0 at each pass's end, so the
		// per-pass dCount branches are reached only from a start value. Unset: 0, as the game runs.
		string dcStart = Environment.GetEnvironmentVariable("DUST_DCOUNT");
		if (dcStart != null) Dust.dCount = float.Parse(dcStart, System.Globalization.CultureInfo.InvariantCulture);
		// The update: the light is constant (gameMenu on), the random stream is seeded, the dust is dumped after each tick.
		gameMenu = true;
		rand = new UnifiedRandom(SeedUpdate);
		var seen = new SortedSet<int>();
		using (var u = new StreamWriter(Path.Combine(dir, "update.jsonl")))
		{
			u.WriteLine("{\"init\":{\"dCount\":" + Fb(Dust.dCount) + ",\"lava_bubbles\":" + Dust.lavaBubbles + ",\"snow_dust\":"
				+ Main.snowDust + ",\"sandstorm_count\":" + Dust.SandStormCount + "}}");
			for (int i = 0; i < 6000; i++)
				if (Main.dust[i].active)
				{
					seen.Add(i);
					u.WriteLine("{\"tick\":0," + DustJson(i, Main.dust[i]).Substring(1));
				}
			for (int tick = 1; tick <= ticks; tick++)
			{
				global::Terraria.PortDiag.LightRecorder.TickOverride = tick;
				Dust.UpdateDust();
				int active = 0;
				for (int i = 0; i < 6000; i++)
					if (Main.dust[i].active) { seen.Add(i); active++; }
				u.WriteLine("{\"tick\":" + tick + ",\"active\":" + active + ",\"statics\":{\"dCount\":" + Fb(Dust.dCount)
					+ ",\"lava_bubbles\":" + Dust.lavaBubbles + ",\"snow_dust\":" + Main.snowDust + ",\"sandstorm_count\":"
					+ Dust.SandStormCount + "}}");
				foreach (int i in seen)
					u.WriteLine("{\"tick\":" + tick + "," + DustJson(i, Main.dust[i]).Substring(1));
			}
		}
		Console.WriteLine("[dust-dump] types " + typeCount + ", spawns " + tweakRecords.Count + ", ticks " + ticks
			+ ", slots seen " + seen.Count + ", dir " + dir);
	}

	// The dust and gore fixture's tiles, screen and lighting (plan 69, 7b): the same window for DUST_DUMP and GORE_DUMP.
	private void SetupDustWindow()
	{
		// Tiles: a window of 80 x 70 tiles around the screen (tiles x 360..439, y 265..334). A dirt floor at y 300, a ledge, a
		// half brick, a slope, a water pool (x 395..405, y 292..299), a lava pool (x 412..416, y 297..299), sand, a honey pool
		// (x 426..430) and a shimmer pool (x 432..436).
		gameMenu = false;
		screenWidth = 800;
		screenHeight = 600;
		screenPosition = new Vector2(6000f, 4500f);
		TorchID.Initialize();
		Lighting.Initialize();
		for (int x = 360; x < 440; x++)
			for (int y = 265; y < 335; y++)
				Main.tile[x, y] = new Tile();
		for (int x = 360; x < 440; x++)
			for (int y = 300; y < 335; y++)
				Main.tile[x, y].ResetToType(0);
		for (int x = 375; x < 386; x++) { Main.tile[x, 286].ResetToType(0); Main.tile[x, 287].ResetToType(0); }
		Main.tile[390, 299].ResetToType(0);
		Main.tile[390, 299].halfBrick(true);
		Main.tile[386, 285].ResetToType(0);
		Main.tile[386, 285].slope(1);
		for (int x = 395; x <= 405; x++)
			for (int y = 292; y <= 299; y++) { Main.tile[x, y].liquid = 255; Main.tile[x, y].liquidType(0); }
		for (int x = 412; x <= 416; x++)
			for (int y = 297; y <= 299; y++) { Main.tile[x, y].liquid = 255; Main.tile[x, y].liquidType(1); }
		for (int x = 420; x <= 424; x++)
			for (int y = 296; y <= 299; y++) Main.tile[x, y].ResetToType(53);
		for (int x = 426; x <= 430; x++)
			for (int y = 297; y <= 299; y++) { Main.tile[x, y].liquid = 255; Main.tile[x, y].liquidType(2); }
		for (int x = 432; x <= 436; x++)
			for (int y = 297; y <= 299; y++) { Main.tile[x, y].liquid = 255; Main.tile[x, y].liquidType(3); }
	}

	// Plan 69, 7b gore data check (GORE_DUMP=<dir>). Vanilla's NewGore, NewGoreDirect, NewGorePerfect and Gore.Update run on
	// the dust fixture's tiles (SetupDustWindow), with one random stream (seed 20261207), and are written in order to two
	// JSON-lines files: fixture.jsonl (header, texture sizes per gore type, tile window, tables, light per tile, player)
	// and run.jsonl (every event in order: spawn, clear, error, then per tick the gore slots that are or were active and the
	// dust slots that changed). Floats are written as IEEE bits. Waves: 600 types at tick 0 (plus 3 spawns into the full
	// pool, which return the dummy 600), types 600-1199 at tick 60 and 1200-1406 at tick 100, each after clearing the
	// active gores (the fixture's own action, mirrored by the check). GORE_TICKS (120), GORE_MAX_DUST (6000), GORE_MENU (0:
	// Main.gameMenu off, so NewDust runs and the light is the engine's; 1: the menu's constant white light).
	private void ProbeGore()
	{
		string dir = Environment.GetEnvironmentVariable("GORE_DUMP");
		Directory.CreateDirectory(dir);
		int ticks = EnvInt("GORE_TICKS", 120);
		int maxDraw = EnvInt("GORE_MAX_DUST", 6000);
		bool menu = EnvInt("GORE_MENU", 0) != 0;
		const int Seed = 20261207;
		const int Capacity = 600;

		SetupDustWindow();
		// The gore window is wider than the dust window: gores drift up to ~20 tiles, and a null tile in vanilla's update is
		// a NullReferenceException. Air fills the wider window (340..459, 240..339); outside it the tiles stay null.
		for (int x = 340; x < 460; x++)
			for (int y = 240; y < 340; y++)
				if (Main.tile[x, y] == null) Main.tile[x, y] = new Tile();
		Main.maxTilesX = 4200;
		Main.maxTilesY = 1200;
		// Vanilla's arrays hold an element object in every slot (the sheet gores 411-430 loop over all 255 players, Gore.cs 856).
		for (int i = 0; i < player.Length; i++) if (player[i] == null) player[i] = new Player();
		for (int i = 0; i < npc.Length; i++) if (npc[i] == null) npc[i] = new NPC();
		for (int i = 0; i < projectile.Length; i++) if (projectile[i] == null) projectile[i] = new Projectile();
		// The water ripple of a gore that falls in water (Gore.cs 1040) reads Filters.Scene["WaterDistortion"], registered as
		// ScreenEffectInitializer.cs 41 does. Nothing is drawn; the queue is only written.
		Terraria.Graphics.Effects.Filters.Scene["WaterDistortion"] = new Terraria.Graphics.Effects.Filter(new WaterShaderData("FilterWaterDistortion").UseIntensity(1f).UseImage("Images/Misc/noise"), EffectPriority.VeryHigh);
		gameMenu = menu;
		maxDustToDraw = maxDraw;
		worldSurface = 280.0;
		windSpeedCurrent = 0.25f;
		for (int l = 0; l < TextureAssets.Gore.Length; l++)
		{
			// As AssetInitializer (mode 0); the value is forced so IsLoaded is true where the file exists (vanilla's Width reads it).
			try { TextureAssets.Gore[l] = Assets.Request<Texture2D>("Images/Gore_" + l, (AssetRequestMode)1); }
			catch (Exception) { TextureAssets.Gore[l] = Assets.Request<Texture2D>("Images/Gore_" + l, (AssetRequestMode)0); }
			try { var forced = TextureAssets.Gore[l].Value; } catch (Exception) { }
		}
		for (int i = 0; i < gore.Length; i++) if (gore[i] == null) gore[i] = new Gore();
		for (int i = 0; i < Main.dust.Length; i++) Main.dust[i] = new Dust();
		Dust.dCount = 0f;
		Dust.lavaBubbles = 0;
		Main.snowDust = 0;
		Dust.SandStormCount = 0;
		var wasActive = new bool[Capacity];

		using (var f = new StreamWriter(Path.Combine(dir, "fixture.jsonl")))
		{
			int gt = TextureAssets.Gore.Length;
			f.WriteLine("{\"header\":{\"seed\":" + Seed + ",\"ticks\":" + ticks + ",\"capacity\":" + Capacity + ",\"max_dust_to_draw\":" + maxDraw
				+ ",\"screen_position\":[" + Fb(6000f) + "," + Fb(4500f) + "],\"game_menu\":" + B(gameMenu) + ",\"game_paused\":false,\"generating_world\":false"
				+ ",\"server\":false,\"child_safety\":false,\"max_tiles_x\":" + Main.maxTilesX + ",\"max_tiles_y\":" + Main.maxTilesY
				+ ",\"world_surface_bits\":\"" + BitConverter.DoubleToInt64Bits(worldSurface) + "\""
				+ ",\"wind\":" + Fb(WindForVisuals) + ",\"gore_time\":" + Gore.goreTime + ",\"gore_types\":" + gt + ",\"tile_types\":" + Main.tileSolid.Length + "}}");
			for (int t = 0; t < gt; t++)
			{
				Texture2D tex = TextureAssets.Gore[t].Value;
				bool loaded = TextureAssets.Gore[t].IsLoaded;
				f.WriteLine("{\"tex\":" + t + ",\"size\":" + (loaded ? "[" + tex.Width + "," + tex.Height + "]" : "null") + "}");
			}
			for (int t = 0; t < Main.tileSolid.Length; t++)
				f.WriteLine("{\"table\":" + t + ",\"solid\":" + B(Main.tileSolid[t]) + ",\"solid_top\":" + B(Main.tileSolidTop[t]) + "}");
			for (int x = 340; x < 460; x++)
				for (int y = 240; y < 340; y++)
				{
					Tile t = Main.tile[x, y];
					bool act = t.active();
					f.WriteLine("{\"tile\":[" + x + "," + y + "],\"active\":" + B(act) + ",\"in_active\":" + B(t.inActive())
						+ ",\"half_brick\":" + B(t.halfBrick()) + ",\"slope\":" + t.slope() + ",\"liquid\":" + t.liquid
						+ ",\"liquid_type\":" + t.liquidType() + ",\"lava\":" + B(t.lava()) + ",\"honey\":" + B(t.honey())
						+ ",\"type\":" + t.type + ",\"wall\":" + t.wall + ",\"frame_x\":" + t.frameX + ",\"frame_y\":" + t.frameY
						+ "}");
				}
			for (int x = 340; x < 460; x++)
				for (int y = 240; y < 340; y++)
				{
					Microsoft.Xna.Framework.Color c = Lighting.GetColor(x, y);
					f.WriteLine("{\"light\":[" + x + "," + y + "],\"color\":[" + c.R + "," + c.G + "," + c.B + "," + c.A + "]}");
				}
			var pl = new Player();
			pl.position = new Vector2(6400f, 4640f);
			pl.oldPosition = pl.position;
			Main.player[Main.myPlayer] = pl;
			f.WriteLine("{\"player\":{\"position\":[" + Fb(pl.position.X) + "," + Fb(pl.position.Y) + "],\"old_position\":["
				+ Fb(pl.oldPosition.X) + "," + Fb(pl.oldPosition.Y) + "],\"velocity\":[" + Fb(pl.velocity.X) + "," + Fb(pl.velocity.Y)
				+ "],\"center\":[" + Fb(pl.Center.X) + "," + Fb(pl.Center.Y) + "],\"wet\":" + B(pl.wet) + "}}");
		}

		rand = new UnifiedRandom(Seed);
		// The dust state before the first dump: inactive slots are not written until they change.
		var lastDust = new Dictionary<int, string>();
		for (int i = 0; i < 6000; i++) lastDust[i] = DustJson(i, Main.dust[i]);
		using (var r = new StreamWriter(Path.Combine(dir, "run.jsonl")))
		{
			int call = 0;
			// The spawns of one wave. The kind is chosen by the type: NewGoreDirect for every third type, NewGorePerfect for
			// every fifth (the others NewGore); the position and velocity vary with the type.
			Func<int, int, int> spawnWave = (lo, hi) =>
			{
				int n = 0;
				for (int t = lo; t < hi; t++)
				{
					Vector2 pos = new Vector2(16f * (376 + (t * 13) % 49) + (t % 8) * 2f, 16f * (282 + (t * 7) % 35) + (t % 5) * 3f);
					Vector2 vel = new Vector2(((t * 3) % 9 - 4) * 0.5f, ((t) % 7 - 3) * 0.6f);
					float scale = 0.6f + (t % 6) * 0.25f;
					string how = t % 5 == 0 ? "perfect" : t % 3 == 0 ? "direct" : "new";
					int ret;
					if (how == "perfect") { Gore g = Gore.NewGorePerfect(pos, vel, t, scale); ret = IndexOf(g); }
					else if (how == "direct") { Gore g = Gore.NewGoreDirect(pos, vel, t, scale); ret = IndexOf(g); }
					else ret = Gore.NewGore(pos, vel, t, scale);
					r.WriteLine("{\"ev\":\"spawn\",\"call\":" + call + ",\"how\":\"" + how + "\",\"type\":" + t + ",\"args\":{\"position\":[" + Fb(pos.X) + ","
						+ Fb(pos.Y) + "],\"velocity\":[" + Fb(vel.X) + "," + Fb(vel.Y) + "],\"scale\":" + Fb(scale) + "},\"ret\":" + ret
						+ ",\"slot\":" + GoreJson(ret, gore[ret]) + "}");
					call++;
					n++;
				}
				return n;
			};
			// Wave 1: the pool's 600 slots, then three spawns into the full pool (the dummy 600).
			spawnWave(0, 600);
			for (int t = 1; t <= 3; t++)
			{
				int ret = Gore.NewGore(new Vector2(6400f, 4640f), Vector2.Zero, t, 1f);
				r.WriteLine("{\"ev\":\"spawn\",\"call\":" + call + ",\"how\":\"new\",\"type\":" + t + ",\"args\":{\"position\":[" + Fb(6400f) + "," + Fb(4640f)
					+ "],\"velocity\":[" + Fb(0f) + "," + Fb(0f) + "],\"scale\":" + Fb(1f) + "},\"ret\":" + ret + ",\"slot\":" + GoreJson(ret, gore[ret]) + "}");
				call++;
			}
			for (int tick = 0; tick <= ticks; tick++)
			{
				if (tick == 60 || tick == 100)
				{
					// The fixture's clear: every active gore goes inactive (vanilla's state is otherwise kept).
					for (int i = 0; i < Capacity; i++) gore[i].active = false;
					r.WriteLine("{\"ev\":\"clear\",\"tick\":" + tick + "}");
					if (tick == 60) spawnWave(600, 1200); else spawnWave(1200, 1407);
				}
				if (tick > 0)
				{
					for (int i = 0; i < Capacity; i++)
					{
						try
						{
							gore[i].Update();
						}
						catch (Exception e)
						{
							r.WriteLine("{\"ev\":\"error\",\"tick\":" + tick + ",\"i\":" + i + ",\"type\":" + gore[i].type + ",\"msg\":\"" + e.GetType().Name + " at " + e.StackTrace.Split('\n')[0].Trim().Replace("\"", "'") + " | " + FirstFrames(e).Replace("\"", "'") + "\"}");
							gore[i] = new Gore(); // vanilla's UpdateWorld_Gores with ignoreErrors (Main.cs 18183-18190)
						}
					}
				}
				// The marker: this tick's update has run (the port's replay runs its update here).
				r.WriteLine("{\"ev\":\"tick\",\"tick\":" + tick + "}");
				// Gores: every slot that is active now or was active at the previous dump.
				for (int i = 0; i < Capacity; i++)
				{
					if (gore[i].active || wasActive[i]) r.WriteLine("{\"ev\":\"gore\",\"tick\":" + tick + "," + GoreJson(i, gore[i]).Substring(1));
					wasActive[i] = gore[i].active;
				}
				// Dust: the slots whose state changed since the previous dump (dust is only spawned here, never updated).
				for (int i = 0; i < 6000; i++)
				{
					string j = DustJson(i, Main.dust[i]);
					string prev;
					if (!lastDust.TryGetValue(i, out prev) || prev != j)
					{
						lastDust[i] = j;
						r.WriteLine("{\"ev\":\"dust\",\"tick\":" + tick + "," + j.Substring(1));
					}
				}
			}
		}
		Console.WriteLine("[gore-dump] types " + TextureAssets.Gore.Length + ", ticks " + ticks + ", dir " + dir);
	}

	private static int IndexOf(Gore g)
	{
		for (int i = 0; i <= 600; i++) if (ReferenceEquals(gore[i], g)) return i;
		return -1;
	}

	// One gore slot as a JSON object (the field names are the port's, see rust/crates/trs_present/src/gore.rs).
	private static string GoreJson(int i, Gore g)
	{
		return "{\"i\":" + i + ",\"active\":" + B(g.active) + ",\"type\":" + g.type + ",\"px\":" + Fb(g.position.X) + ",\"py\":" + Fb(g.position.Y)
			+ ",\"vx\":" + Fb(g.velocity.X) + ",\"vy\":" + Fb(g.velocity.Y) + ",\"rotation\":" + Fb(g.rotation) + ",\"scale\":" + Fb(g.scale)
			+ ",\"alpha\":" + g.alpha + ",\"light\":" + Fb(g.light) + ",\"sticky\":" + B(g.sticky) + ",\"time_left\":" + g.timeLeft
			+ ",\"behind_tiles\":" + B(g.behindTiles) + ",\"frame_counter\":" + g.frameCounter + ",\"frame\":[" + g.Frame.ColumnCount + ","
			+ g.Frame.RowCount + "," + g.Frame.CurrentColumn + "," + g.Frame.CurrentRow + "," + g.Frame.PaddingX + "," + g.Frame.PaddingY + "]}";
	}

	private static int EnvInt(string name, int fallback)
	{
		int v;
		string s = Environment.GetEnvironmentVariable(name);
		return s != null && int.TryParse(s, out v) ? v : fallback;
	}

	private static string Fb(float f)
	{
		return BitConverter.ToInt32(BitConverter.GetBytes(f), 0).ToString();
	}

	private static string B(bool b)
	{
		return b ? "true" : "false";
	}

	// One dust slot as a JSON object (the field names are the port's, see rust/crates/trs_present/src/dust.rs).
	// Plan 69, 7g3 g item 5: Dust.shader as its registry index (0 null, -1 outside the registry), as the recorder writes it.
	// The registry index each probe dust was given (a team dye's secondary object is outside the registry; the port needs the index).
	private static readonly Dictionary<int, int> DustDyeOf = new Dictionary<int, int>();

	private static int DustShaderId(Dust d)
	{
		if (d.shader == null) return 0;
		var f = typeof(Terraria.Graphics.Shaders.ArmorShaderDataSet).GetField("_shaderData", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
		int at = ((System.Collections.IList)f.GetValue(GameShaders.Armor)).IndexOf(d.shader);
		return at < 0 ? -1 : at + 1;
	}

	private static string DustJson(int i, Dust d)
	{
		Microsoft.Xna.Framework.Color c = d.color;
		Microsoft.Xna.Framework.Rectangle fr = d.frame;
		return "{\"i\":" + i + ",\"active\":" + B(d.active) + ",\"type\":" + d.type + ",\"px\":" + Fb(d.position.X)
			+ ",\"py\":" + Fb(d.position.Y) + ",\"vx\":" + Fb(d.velocity.X) + ",\"vy\":" + Fb(d.velocity.Y) + ",\"scale\":" + Fb(d.scale)
			+ ",\"alpha\":" + d.alpha + ",\"rotation\":" + Fb(d.rotation) + ",\"fade_in\":" + Fb(d.fadeIn) + ",\"frame\":[" + fr.X + ","
			+ fr.Y + "," + fr.Width + "," + fr.Height + "],\"no_gravity\":" + B(d.noGravity) + ",\"no_light\":" + B(d.noLight)
			+ ",\"no_light_emittance\":" + B(d.noLightEmittance) + ",\"full_bright\":" + B(d.fullBright) + ",\"color\":[" + c.R + ","
			+ c.G + "," + c.B + "," + c.A + "],\"first_frame\":" + B(d.firstFrame) + ",\"shader\":" + DustShaderId(d) + ",\"dye\":" + (DustDyeOf.TryGetValue(i, out int dyeIdx) ? dyeIdx : 0) + "}";
	}

	private static string FirstFrames(Exception e)
	{
		string[] lines = e.StackTrace.Split('\n');
		return lines.Length > 1 ? lines[1].Trim() : lines[0].Trim();
	}
}
