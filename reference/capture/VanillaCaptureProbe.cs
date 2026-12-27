// Plan 72, "10a vanilla-capture compare": the REAL vanilla client (pristine decompile, Main.Run) driven by the same capture script the
// port runs (tools/capture/<scene>.script), writing named frames from the back buffer and a per-tick CSV. Not part of any game build:
// tools/build-vanilla-capture.sh compiles a SCRATCH copy of pristine/ (with the rewriter's `input-raw` mode applied to the copy only, so
// vanilla's own PlayerInput reads the scripted keyboard and mouse) with this file as the entry point. Nothing of server/ or host/ is touched.
//
// Env: CAP_SCRIPT=<script> CAP_OUT=<dir for the PNGs and ticks.csv> CAP_WORLD=<.wld path (a copy)> CAP_SCENE=surface|cave
//      CAP_STRIKE=firstTick,interval,pull (script ticks; the port's TRS_LINKED_STRIKE helper's rule) CAP_TELEPORT=tileX,tileY
//      CAP_WARMUP=<updates after the world is up before script tick 0, default 150>.
// Script format: see rust/crates/trs_client/src/input_script.rs ("T key NAME down|up", "T mouse left|right down|up", "T move X Y",
// "T aim DX DY", "T grab NAME", "T end").
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Microsoft.Xna.Framework.Input;
using Terraria.Enums;
using Terraria.GameInput;
using Terraria.IO;
using Terraria.Utilities;

namespace Terraria.PortDiag;

public static class VanillaCaptureProgram
{
	private sealed class Act { public long Tick; public string Kind; public string[] A; }

	private static readonly List<Act> Acts = new List<Act>();
	private static readonly List<KeyValuePair<long, string>> Grabs = new List<KeyValuePair<long, string>>();
	private static long _end = -1;
	private static readonly HashSet<Keys> Held = new HashSet<Keys>();
	private static bool _left, _right;
	private static int _mx, _my;
	private static string _out, _world, _scene;
	private static StreamWriter _csv;
	private static long _tick = -1, _updates, _warm, _enteredAt = -1;
	private static int _nextAct, _warmup = 150;
	private static bool _entered, _standIn;
	private static int _strikeFirst = -1, _strikeEvery = 1; private static bool _strikePull; private static int _strikeCount = int.MaxValue, _strikeType = -1, _strikeDone;
	private static string _pendingGrab;
	private static int _tpx = -1, _tpy = -1;

	private static Keys KeyOf(string n)
	{
		if (n == "space") return Keys.Space;
		if (n.Length == 1 && n[0] >= 'a' && n[0] <= 'z') return (Keys)((int)Keys.A + (n[0] - 'a'));
		if (n.Length == 1 && n[0] >= '0' && n[0] <= '9') return (Keys)((int)Keys.D0 + (n[0] - '0'));
		throw new Exception("key " + n);
	}

	[STAThread]
	private static void Main(string[] args)
	{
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
		Environment.SetEnvironmentVariable("FNA_WORKAROUND_WINDOW_RESIZABLE", "1");
		Run(args);
	}

	[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
	private static void Run(string[] args)
	{
		string script = Environment.GetEnvironmentVariable("CAP_SCRIPT");
		_out = Environment.GetEnvironmentVariable("CAP_OUT");
		_world = Environment.GetEnvironmentVariable("CAP_WORLD");
		_scene = Environment.GetEnvironmentVariable("CAP_SCENE") ?? "surface";
		if (string.IsNullOrEmpty(script) || string.IsNullOrEmpty(_out) || string.IsNullOrEmpty(_world)) { Console.Error.WriteLine("CAP_SCRIPT, CAP_OUT and CAP_WORLD are required"); Environment.Exit(2); }
		int.TryParse(Environment.GetEnvironmentVariable("CAP_WARMUP"), out int w); if (w > 0) _warmup = w;
		string st = Environment.GetEnvironmentVariable("CAP_STRIKE");
		if (!string.IsNullOrEmpty(st)) { var p = st.Split(','); _strikeFirst = int.Parse(p[0]); _strikeEvery = int.Parse(p[1]); _strikePull = p.Length > 2 && p[2] == "1"; if (p.Length > 3 && int.TryParse(p[3], out int cnt) && cnt > 0) _strikeCount = cnt; if (p.Length > 4 && int.TryParse(p[4], out int ty)) _strikeType = ty; }
		string tp = Environment.GetEnvironmentVariable("CAP_TELEPORT");
		if (!string.IsNullOrEmpty(tp)) { var p = tp.Split(','); _tpx = int.Parse(p[0]); _tpy = int.Parse(p[1]); }
		Program.SavePath = Environment.GetEnvironmentVariable("CAP_SAVE");
		Directory.CreateDirectory(_out);
		_csv = new StreamWriter(Path.Combine(_out, "ticks.csv"));
		_csv.WriteLine("tick,update,selected,held_type,item_anim,item_anim_max,visual_type,visual_use_style,body_frame_y,x,y,mouse_left,front_arm_enabled,front_arm_stretch,front_arm_rotation,item_loc_x,item_loc_y,item_rotation,vel_x,control_left,gfx_off_y,step_speed,screen_x,screen_y,vel_y");
		foreach (string raw in File.ReadAllLines(script))
		{
			string line = raw.Split('#')[0].Trim();
			var t = line.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
			if (t.Length < 2 || !long.TryParse(t[0], out long tick)) continue;
			switch (t[1])
			{
				case "grab": Grabs.Add(new KeyValuePair<long, string>(tick, t[2])); break;
				case "end": _end = tick; break;
				default: Acts.Add(new Act { Tick = tick, Kind = t[1], A = t.Skip(2).ToArray() }); break;
			}
		}
		{ var sorted = Acts.OrderBy(a => a.Tick).ToList(); Acts.Clear(); Acts.AddRange(sorted); } // stable: events of one tick keep the script order
		InputRaw.KeyboardSource = () => new KeyboardState(Held.ToArray());
		InputRaw.MouseSource = () => new MouseState(_mx, _my, 0, _left ? ButtonState.Pressed : ButtonState.Released, ButtonState.Released, _right ? ButtonState.Pressed : ButtonState.Released, ButtonState.Released, ButtonState.Released);
		global::Terraria.Main.OnTickForThirdPartySoftwareOnly += Tick;
		global::Terraria.Main.OnPostDraw += PostDraw;
		string save = Environment.GetEnvironmentVariable("CAP_SAVE");
		Program.LaunchGame(new[] { "-savedirectory", save }, monoArgs: false);
		Console.WriteLine("[VC] Run returned");
	}

	private static void Fatal(string m, Exception e = null) { Console.WriteLine("[VC] FATAL " + m + (e != null ? " " + e : "")); try { _csv.Flush(); } catch { } Environment.Exit(5); }

	private static void EnterWorld()
	{
		if (global::Terraria.Main.menuMode != 0 || global::Terraria.Main.instance == null || global::Terraria.Main.instance.TilesRenderer == null || global::Terraria.Main.instance.WallsRenderer == null || Terraria.GameContent.TextureAssets.Item == null || Terraria.GameContent.TextureAssets.Item[0] == null) return;
		if (--_warm > 0) return;
		_entered = true;
		try
		{
			global::Terraria.Main.LoadPlayers();
			PlayerFileData pick = global::Terraria.Main.PlayerList.Find((PlayerFileData d) => d.Player.loadStatus == 0);
			if (pick == null) Fatal("no loadable character in " + global::Terraria.Main.PlayerPath);
			for (int i = 0; i < 256; i++) if (global::Terraria.Main.player[i] == null) { global::Terraria.Main.player[i] = new Player(); global::Terraria.Main.player[i].whoAmI = i; }
			global::Terraria.Main.SelectPlayer(pick);
			WorldFile.GetAllMetadata(_world, cloudSave: false).SetAsActive();
			WorldGen.playWorld();
			Console.WriteLine("[VC] entering " + _world);
		}
		catch (Exception e) { Fatal("world entry", e); }
	}

	// CAP_SCENE=title: the title screen. Each line of CAP_TITLE is one picture: "name day|night time x tree corrupt moon phase clouds wind",
	// the moments the port reported for its own pictures ("[menu scene] ..."). A moment is held for 120 updates before it is taken.
	private static string[] _titles;
	private static long _titleFrom = -1;
	private static void Title()
	{
		if (global::Terraria.Main.menuMode != 0 || global::Terraria.Main.showSplash) return;
		if (_titles == null) { _titles = File.ReadAllLines(Environment.GetEnvironmentVariable("CAP_TITLE")); _titleFrom = _updates; Console.WriteLine("[VC] title: worldSurface " + global::Terraria.Main.worldSurface + " maxTilesY " + global::Terraria.Main.maxTilesY + " drawToScreen " + global::Terraria.Main.drawToScreen + " wind " + global::Terraria.Main.windSpeedCurrent + " clouds " + global::Terraria.Main.numClouds); }
		long n = _updates - _titleFrom; int i = (int)(n / 120);
		if (i >= _titles.Length) { Console.WriteLine("[VC] title done"); Environment.Exit(0); }
		string[] t = _titles[i].Split(' ');
		double F(int k) => double.Parse(t[k], CultureInfo.InvariantCulture);
		global::Terraria.Main.lockMenuBGChange = true;
		if (n % 120 == 0) { WorldGen.setBG(0, (int)F(4)); WorldGen.setBG(1, (int)F(5)); global::Terraria.Main.numClouds = (int)F(8); global::Terraria.Main.windSpeedCurrent = (float)F(9); }
		global::Terraria.Main.dayTime = t[1] == "day"; global::Terraria.Main.time = F(2);
		global::Terraria.Main.screenPosition.X = (float)F(3);
		global::Terraria.Main.moonType = (int)F(6); global::Terraria.Main.moonPhase = (int)F(7);
		if (n % 120 == 119) _pendingGrab = t[0];
	}

	// The port's stand-in character (LinkedLocal.cs: SyntheticPlayer.Activate + GiveStartingKit): a plain `new Player()` in slot 0 with the
	// copper shortsword, pickaxe and axe, 100 life and 20 mana, at the spawn.
	private static void StandIn()
	{
		_standIn = true;
		Player p = new Player();
		p.whoAmI = 0; p.name = "PortDiag"; p.active = true; p.dead = false;
		p.statManaMax = 20; p.statMana = 20;
		p.position = new Vector2(global::Terraria.Main.spawnTileX * 16, (global::Terraria.Main.spawnTileY - 3) * 16);
		p.velocity = Vector2.Zero;
		int[] kit = { 3507, 3509, 3506, 8 }; // slot 3: 99 torches (the port's capture kit, TRS_LINKED_KIT=capture)
		for (int i = 0; i < kit.Length; i++) { p.inventory[i].SetDefaults(kit[i]); if (kit[i] == 8) p.inventory[i].stack = 99; }
		p.statLifeMax = 100; p.statLife = 100;
		p.fallStart = (int)(p.position.Y / 16f);
		global::Terraria.Main.player[0] = p;
		global::Terraria.Main.myPlayer = 0;
		global::Terraria.Main.ActivePlayerFileData.Player = p;
		global::Terraria.Main.autoSave = false;
		Console.WriteLine("[VC] stand-in player at " + p.position);
	}

	// DoUpdate calls the third-party tick event twice (start and end); a tick runs on the first call after each draw, so one tick is one
	// update/draw pair (the oracle's "one update per draw" rule).
	private static bool _drawn = true;

	private static uint _lastGameUpdate;
	private static int _killAt = int.TryParse(Environment.GetEnvironmentVariable("CAP_KILL"), out int _ck) ? _ck : -1;

	private static void Tick()
	{
		if (!_drawn) return;
		// One probe tick per game update: the hook fires at the start and the end of DoUpdate and the window draws faster than the 60 Hz
		// update, so counting draws ran the script at about 1.7 draws per update (a walk of 60 ticks was 35 game updates).
		if (!global::Terraria.Main.gameMenu && global::Terraria.Main.GameUpdateCount == _lastGameUpdate) return;
		_lastGameUpdate = global::Terraria.Main.GameUpdateCount;
		_drawn = false;
		_updates++;
		global::Terraria.Main.FrameSkipMode = FrameSkipMode.Off;
		global::Terraria.Main.ThrottleWhenInactive = false;
		if (_scene == "title") { Title(); return; }
		if (global::Terraria.Main.gameMenu)
		{
			if (!_entered) { if (_warm == 0) _warm = 120; EnterWorld(); if (!_entered && _updates % 120 == 1) Console.WriteLine("[VC] waiting: update " + _updates + " menuMode " + global::Terraria.Main.menuMode + " renderers " + (global::Terraria.Main.instance?.TilesRenderer != null)); }
			else if (_updates % 120 == 0) Console.WriteLine("[VC] on menu: menuMode " + global::Terraria.Main.menuMode + " loadFailed " + WorldGen.loadFailed);
			return;
		}
		Terraria.FocusHelper.IsSelectedApplication = true;
		if (!_standIn)
		{
			StandIn();
			_enteredAt = _updates;
			return;
		}
		// The sky is pinned to noon as the port's client clock is (TRS_TIME=12:00); CAP_CLOCK=free: the clock runs (daynight.script).
		if (Environment.GetEnvironmentVariable("CAP_CLOCK") != "free") { global::Terraria.Main.dayTime = true; global::Terraria.Main.time = 27000.0; }
		if (_updates - _enteredAt == 2 && _tpx >= 0)
		{
			Player pl = global::Terraria.Main.LocalPlayer;
			pl.position = new Vector2(_tpx * 16 + 8 - pl.width / 2, _tpy * 16 - pl.height);
			pl.velocity = Vector2.Zero; pl.fallStart = (int)(pl.position.Y / 16f);
			Console.WriteLine("[VC] teleport: player at tile " + _tpx + "," + _tpy);
		}
		if (_updates - _enteredAt < _warmup) return;
		_tick = _updates - _enteredAt - _warmup;
		while (_nextAct < Acts.Count && Acts[_nextAct].Tick <= _tick) { Apply(Acts[_nextAct]); _nextAct++; }
		Strike();
		if (_killAt >= 0 && _tick == _killAt) { Player kp = global::Terraria.Main.LocalPlayer; kp.KillMe(global::Terraria.DataStructures.PlayerDeathReason.ByOther(0), 9999.0, 0); kp.headVelocity = new Microsoft.Xna.Framework.Vector2(1.5f, -3f); kp.bodyVelocity = new Microsoft.Xna.Framework.Vector2(-1.5f, -2f); kp.legVelocity = new Microsoft.Xna.Framework.Vector2(0.5f, -3.5f); Console.WriteLine("[VC] kill: player dead " + kp.dead + " respawnTimer " + kp.respawnTimer + " difficulty " + kp.difficulty + " items " + global::Terraria.Main.item.Count(it => it != null && it.active && it.type > 0) + " projectiles " + string.Join(",", global::Terraria.Main.projectile.Where(pr => pr.active).Select(pr => pr.type)) + " dustActive " + global::Terraria.Main.dust.Count(d => d.active)); }
		if (_killAt >= 0 && _tick > _killAt && _tick < _killAt + 40) { Player dp = global::Terraria.Main.LocalPlayer; Console.WriteLine("[DEADPARTS] t " + (_tick - _killAt) + " pos " + dp.position + " vel " + dp.velocity + " head " + dp.headPosition + " v " + dp.headVelocity + " " + dp.headRotation + " body " + dp.bodyPosition + " v " + dp.bodyVelocity + " " + dp.bodyRotation + " leg " + dp.legPosition + " v " + dp.legVelocity + " " + dp.legRotation); }
		Player lp = global::Terraria.Main.LocalPlayer;
		_csv.WriteLine(string.Format(CultureInfo.InvariantCulture, "{0},{1},{2},{3},{4},{5},{6},{7},{8},{9:F1},{10:F1},{11},{12},{13},{14:F3},{15:F1},{16:F1},{17:F3},{18:F3},{19},{20:F2},{21:F2},{22:F2},{23:F2},{24:F3}", _tick, _updates, lp.selectedItem, lp.inventory[lp.selectedItem].type, lp.itemAnimation, lp.itemAnimationMax,
			lp.lastVisualizedSelectedItem?.type ?? -1, lp.lastVisualizedSelectedItem?.useStyle ?? -1, lp.bodyFrame.Y, lp.position.X, lp.position.Y, _left ? 1 : 0, lp.compositeFrontArm.enabled ? 1 : 0, (int)lp.compositeFrontArm.stretch, lp.compositeFrontArm.rotation, lp.itemLocation.X, lp.itemLocation.Y, lp.itemRotation, lp.velocity.X, lp.controlLeft ? 1 : 0, lp.gfxOffY, lp.stepSpeed, global::Terraria.Main.screenPosition.X, global::Terraria.Main.screenPosition.Y, lp.velocity.Y));
		_csv.Flush();
		foreach (var g in Grabs) if (g.Key == _tick) _pendingGrab = g.Value;
		if (_end >= 0 && _tick >= _end && _pendingGrab == null) { _csv.Close(); Console.WriteLine("[VC] done at tick " + _tick + ", updates " + _updates + ", draws " + _draws); Environment.Exit(0); }
	}

	private static void Apply(Act a)
	{
		switch (a.Kind)
		{
			case "arena": case "npc": case "pocket": case "tilerow": case "tileinfo": case "tele": case "equip": case "buffs": case "kill": case "respawntimer": case "give": case "stats": case "target": case "clear": case "mount": case "hook": case "killhook": case "place": case "wire": case "time": case "anchor": case "put": case "house": case "townnpc": case "chestput": case "leashedcount": case "pstate": case "drop": case "misc": case "mtarget": case "mrest": case "sit": case "sleepat": case "dye": case "killtile": case "randprobe": case "witems": case "placeobj": case "npckill":
				global::Terraria.PortDiag.CensusEvents.Run(global::Terraria.Main.LocalPlayer, new[] { a.Kind }.Concat(a.A).ToArray());
				break;
			case "key": { Keys k = KeyOf(a.A[0]); if (a.A[1] == "down") Held.Add(k); else Held.Remove(k); break; }
			case "mouse": { bool d = a.A[1] == "down"; if (a.A[0] == "left") _left = d; else _right = d; break; }
			case "move": _mx = (int)float.Parse(a.A[0], CultureInfo.InvariantCulture); _my = (int)float.Parse(a.A[1], CultureInfo.InvariantCulture); break;
			case "aim":
			{
				Player p = global::Terraria.Main.LocalPlayer;
				float dx = float.Parse(a.A[0], CultureInfo.InvariantCulture), dy = float.Parse(a.A[1], CultureInfo.InvariantCulture);
				_mx = (int)(p.Center.X + dx - global::Terraria.Main.screenPosition.X); _my = (int)(p.Center.Y + dy - global::Terraria.Main.screenPosition.Y);
				break;
			}
		}
	}

	private static int _sTick = 0;
	private static void Strike()
	{
		if (_strikeFirst < 0 || _tick < _strikeFirst || (_tick - _strikeFirst) % _strikeEvery != 0) return;
		if (_strikeDone >= _strikeCount) return;
		Player pl = global::Terraria.Main.LocalPlayer;
		NPC best = null; float bd = 1e9f;
		if (_strikeType > 0 && _strikeDone == 0)
			NPC.NewNPC(new global::Terraria.DataStructures.EntitySource_DebugCommand(), (int)pl.Center.X + 60, (int)(pl.position.Y + pl.height), _strikeType);
		for (int i = 0; i < global::Terraria.Main.npc.Length; i++)
		{
			NPC n = global::Terraria.Main.npc[i];
			if (_strikeType > 0 && n != null && n.active && n.type != _strikeType) continue;
			if (n == null || !n.active || n.friendly || n.townNPC || n.lifeMax <= 5 && n.damage == 0) continue;
			float d = Vector2.Distance(n.Center, pl.Center);
			if (d < bd) { bd = d; best = n; }
		}
		if (best == null) return;
		if (_strikePull)
		{
			best.position = new Vector2(pl.Center.X + 60f - best.width / 2f, pl.position.Y + pl.height - best.height);
			best.velocity = Vector2.Zero;
		}
		int dir = best.Center.X >= pl.Center.X ? 1 : -1;
		bool crit = ((_tick - _strikeFirst) / _strikeEvery) % 2 == 1;
		best.StrikeNPC(9, 4f, dir, crit, false, 0);
		_strikeDone++;
		Console.WriteLine("[VC] strike: npc " + best.whoAmI + " type " + best.type + " life " + best.life + " crit " + crit);
	}

	private static long _draws;

	private static void PostDraw(GameTime gt)
	{
		_drawn = true; _draws++;
		if (_pendingGrab == null) return;
		string name = _pendingGrab; _pendingGrab = null;
		GraphicsDevice device = global::Terraria.Main.instance.GraphicsDevice;
		int w = device.PresentationParameters.BackBufferWidth, h = device.PresentationParameters.BackBufferHeight;
		Color[] px = new Color[w * h];
		device.GetBackBufferData(px);
		for (int i = 0; i < px.Length; i++) px[i].A = 255;
		using (var tex = new Texture2D(device, w, h))
		{
			tex.SetData(px);
			using (var fs = File.Create(Path.Combine(_out, name + ".png"))) tex.SaveAsPng(fs, w, h);
		}
		Console.WriteLine("[VC] icon " + global::Terraria.Main.LocalPlayer.cursorItemIconEnabled + " id " + global::Terraria.Main.LocalPlayer.cursorItemIconID + " text [" + global::Terraria.Main.LocalPlayer.cursorItemIconText + "] smart " + global::Terraria.Main.SmartCursorShowing + " mouseItem " + global::Terraria.Main.mouseItem.type); Console.WriteLine("[VC] grab " + name + " tick " + _tick + " (" + w + "x" + h + ") screenPosition " + global::Terraria.Main.screenPosition + " mouse " + global::Terraria.Main.mouseX + "," + global::Terraria.Main.mouseY + " sky " + global::Terraria.Main.ColorOfTheSkies + " invBack " + global::Terraria.Main.inventoryBack + " mouseTextColor " + global::Terraria.Main.mouseTextColor + " cloudBGActive " + global::Terraria.Main.cloudBGActive + " wind " + global::Terraria.Main.windSpeedCurrent + " graveyardTiles " + global::Terraria.Main.SceneMetrics.GraveyardTileCount + " graveyardIntensity " + global::Terraria.Main.GraveyardVisualIntensity + " cloudAlpha " + global::Terraria.Main.cloudAlpha + " numClouds " + global::Terraria.Main.numClouds + " cloudsOnScreen " + global::Terraria.Main.cloud.Count(c => c.active) + " near " + string.Join(";", global::Terraria.Main.projectile.Where(pr => pr.active && System.Math.Abs(pr.Center.X - global::Terraria.Main.LocalPlayer.Center.X) < 200).Select(pr => pr.type + "@" + (int)pr.position.X + "," + (int)pr.position.Y + "v" + pr.velocity)) + " d1 " + string.Join(";", global::Terraria.Main.dust.Where(d => d.active && d.type == 1).Take(2).Select(d => d.position + "v" + d.velocity + "s" + d.scale)) + " dust " + string.Join(",", global::Terraria.Main.dust.Where(d => d.active).GroupBy(d => d.type).Select(g => g.Key + "x" + g.Count())));
	}
}
