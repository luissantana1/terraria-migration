using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Threading;
using Terraria.GameContent;

namespace Terraria.PortDiag;

// Plan 72, 10a.0 (decision Q1 option (a)): the local transport between the headless managed host and the native client.
// Enabled only when TRS_HOST_PORT names a port (default behaviour unchanged). The host listens on 127.0.0.1 at the first
// tick and waits for the client. Frames are a u32 little-endian length and the payload:
//   down (host to client), side block (plan 72, 10a.4, user decision 2026-12-18), one per tick BEFORE the snapshot: a
//     148-byte payload, kind u8 = 0x82 (SideKind), 3 zero bytes, dungeon_y i32 (Main.dungeonY), a flags byte (bit 0 drunkWorld,
//     1 remixWorld, 2 infectedSeed, 3 dualDungeonsSeed, 4 WorldGen.Skyblock.lowTiles, 5 tenthAnniversaryWorld, 6 moreLightningSeed,
//     7 noLightningSeed), a set_bg valid byte (1), moonType u8, worldID i32, treeX[3], treeStyle[4], caveBackX[3],
//     caveBackStyle[4], iceBackStyle, jungleBackStyle, hellBackStyle (i32 each), and setBG[13] as u8 (the raw styles of
//     WorldGen.treeBG1, corruptBG, jungleBG, snowBG, hallowBG, crimsonBG, desertBG, oceanBG, mushroomBG, underworldBG,
//     treeBG2, treeBG3, treeBG4 in that order), then WorldGen.TreeTops' 13 variations (i32 each, at offset 96). All little-endian; the offsets are in plan 72 ("10a.4 side block layout").
//     Since 10a.6 follow-up (item 3, no bump): 180 bytes; the four bank coin totals at offset 148 (i64 LE each: piggy, safe, forge,
//     void vault; `Utils.CoinsCount` over the local player's bank..bank4 items, as ItemSlot.DrawSavings reads them).
//     The client takes it by its type byte (0x82); its length (180) is checked by the decoder.
//   down (host to client), banner block (plan 72, 10a.6 side block 2, user decision 2026-12-18), one per tick BEFORE the snapshot and
//     after the side block: a 1799-byte payload, kind u8 = 0x83 (BannerKind): 3 zero bytes, claimableBanners u16 x 293 (offset 4),
//     the newBanner bits x 293 (offset 590), killCount i32 x 293 (offset 627). Layout and cites: plan 72 "## 10a.6 side block 2".
//     The client takes it by its type byte (0x83); its length (1799) is checked by the decoder.
//   down (host to client), one per tick, LAST: the snapshot payload, a type byte SnapKind 0x80, then an 8-byte header (the host's
//     sim tick, u64 little-endian, SimHost.Tick: Main.GameUpdateCount at the tick's start), then the snapshot dump bytes, the
//     layout of SIM_SNAPSHOT_DUMP (decode_dump, v60). The tick header was added at 10a.1; the type byte at 10a.6 A1 (plan 72,
//     "10a.6 A1 framing"). The dump itself is unchanged (snapshot v60 is not bumped by the framing).
//   down (host to client), nearby chests block (plan 72, 10a.6 A2, kind 0x84), at most one per tick, sent only when its bytes
//     change (and on the first tick): the frame's type byte 0x84, 3 zero bytes, a u32 container count, then per container a
//     key i32, flags u8, 3 zero bytes, a u32 row count and the rows (268 bytes each, encoded by Rust:
//     trs_sim_nearby_encode). Layout: rust/crates/terraria_rs/src/sim/nearby.rs.
//   down (host to client), UI feed (plan 72, 10a.7 item 1, decision 1), one per tick BEFORE the snapshot: kind 0x85 (UiFeedKind), a
//     20-byte header (flags bit 0 signBubble, signX and signY i32 at 8 and 12, the line count u16 at 16), then the chat monitor lines,
//     newest first (timeLeft i32, widthLimitInPixels i32, r g b a, text length u16 and the UTF-16 units). Layout: plan 72 "10a.7 batch".
//   Every down-frame payload starts with its type byte: 0x80 snapshot, 0x81 tile response, 0x82 side, 0x83 banners, 0x84 nearby, 0x85 UI feed.
//   The client dispatches on that byte, never on the length (plan 72, "10a.6 A1 framing").
//   up (client to host), one per tick after the first: the 80-byte PlayerLocalInput (terraria_rs player.rs): player i32,
//     controls u32, requests u32, light bits u8, command count u8, reserved 2 bytes, four command records of 16 bytes
//     (kind u16, reserved u16, ints i32 x 3).
//   up (client to host), tile request (plan 72, 10a.4), 0 or more per tick BEFORE the input frame: a 20-byte payload,
//     kind u8 = 1 (TILE_REQUEST_KIND), 3 zero bytes, then x, y, w, h as i32 (tile coordinates, w and h at least 1, at most
//     MaxTileSide (512) each, w*h at most MaxTileRequestTiles (262144): 4 MB of records). The length (20) tells it from the 80-byte input frame.
//   down (host to client), tile response (10a.4), one per tile request, sent at once while the host waits for the input:
//     a 28-byte header then w*h records of 16 bytes: kind u8 = 0x81, 3 zero bytes, x, y, w, h, world width and height
//     (Main.maxTilesX, maxTilesY) as i32. Records are column-major as the client's World: record k is tile
//     (x + k / h, y + k % h). A record is Main.tile[x,y] (managed fields, the same ones `Tile` exposes): type u16, wall u16,
//     liquid u8, sTileHeader u16, bTileHeader u8, bTileHeader2 u8, bTileHeader3 u8, frameX i16, frameY i16, present u8
//     (1 for a tile that exists, 0 for a null slot or a tile outside the world), reserved u8 = 0. All little-endian.
// Lock-step: the host sends the snapshot at each tick's end, then reads the client's up-frames before the next tick: any
// tile requests (each answered at once), then the input frame. The first tick runs without an up-frame, since the client
// has no snapshot yet. The up-frame is read and kept (Last); the sim does not apply it yet (10a.11 wires the channel).
//
// Failure (10a.0 live test): every wait is bounded by TRS_HOST_TIMEOUT_MS (default 10000): the accept, each up-frame read
// and each send. On a timeout or a lost client the host logs one line to stderr and EXITS (Environment.Exit, code 3 for a
// timeout, 4 for a lost client, 5 for a listener error, 6 for a bad up-frame). It never free-runs.
//
// Timing (10a.1): per tick, the sim span (SimHost.BeginTick to EndTick: the tick body, excluding the up-frame wait), the
// dump build (WriteDump start to the send), the send, and the up-frame wait are timed separately, with the GC collection
// counts. The host's cycle is sim (BeginTick wait to EndTick), end (EndTick before the send), build, send, and the gap (the
// host's own work from the send to the next BeginTick). Mean, max and p99 are printed to stderr every 100 ticks and at
// exit. TRS_HOST_TICKLOG=<path> (off by default) also appends one CSV line per tick
// (tick,sim_ms,end_ms,build_ms,send_ms,gap_ms,wait_ms,gc0,gc1,gc2) so the client's per-step times can be read beside the
// host's, tick by tick.
internal static class HostTransport
{
	internal const int UpPayloadBytes = 80;
	internal const int TickHeaderBytes = 8;
	// Plan 72, 10a.6 A1: the snapshot payload's type byte (before the tick header); every down-frame payload starts with its type.
	internal const byte SnapKind = 0x80;
	// Plan 72, 10a.6 A2: the nearby chests block's type byte (layout in sim/nearby.rs).
	internal const byte NearbyKind = 0x84;
	// Plan 72, 10a.4: tile request and response frames (layouts in the header comment).
	internal const int TileRequestBytes = 20;
	internal const byte TileRequestKind = 1;
	// Plan 72, 10a.11: the aim frame (client to host), a typed up-frame of the same 20 bytes as a tile request, told apart by its first
	// byte: kind 0x90, three zero bytes, Main.mouseX and mouseY (i32), Main.MouseWorld X and Y (f32). Sent before the input frame; the
	// last one read stays until the next (the client sets it once per frame). Not a snapshot field, no bump, no command kind.
	internal const byte AimKind = 0x90;
	private static bool _hasAim;
	private static int _aimMouseX, _aimMouseY;
	private static float _aimWorldX, _aimWorldY;
	internal static bool HasAim => _hasAim;
	internal static int AimMouseX => _aimMouseX;
	internal static int AimMouseY => _aimMouseY;
	internal static float AimWorldX => _aimWorldX;
	internal static float AimWorldY => _aimWorldY;
	internal const byte TileResponseKind = 0x81;
	// Plan 72, 10a.11 follow-up 7d (no bump, no command kind): the delta tile request (client to host, the same 20 bytes as a tile
	// request, kind 0x91, x and y chunk aligned (multiples of TileChunk), w and h as a request) and its answer (kind 0x91): the host keeps a
	// 64-bit hash of every chunk (TileChunk x TileChunk tiles) as it last sent it to the client and answers only the chunks of the rectangle whose
	// hash changed. Answer: kind u8 0x91, the changed chunk count u24, x, y, w, h (the request), world width and height (i32), then per chunk
	// cx i32, cy i32 and cw*ch records of 16 bytes (cw = min(32, maxX - cx*32), ch likewise), column-major as a tile response.
	internal const byte TileDeltaKind = 0x91;
	internal const int TileChunk = 32;
	private static readonly Dictionary<int, ulong> _chunkHash = new Dictionary<int, ulong>();
	private static long _deltaChunksSent, _deltaChunksSeen;
	internal const int TileResponseHeaderBytes = 28;
	internal const int TileRecordBytes = 16;
	internal const int MaxTileSide = 512;
	internal const int MaxTileRequestTiles = 262144;
	// A tick's up-phase reads at most this many tile requests before the input frame (a protocol error beyond it).
	internal const int MaxRequestsPerTick = 64;
	// Plan 72, 10a.4 side block (layout in the header comment and plan 72 "10a.4 side block layout").
	internal const byte SideKind = 0x82;
	// 180 since 10a.6 follow-up (item 3): the four bank coin totals (i64 each) at offset 148 (SideBankAt), every tick.
	internal const int SideBytes = 180;
	internal const int SideBankAt = 148;
	// Plan 72, 10a.6 side block 2 (user decision 2026-12-18, option C): the banner state, a down-frame before the snapshot,
	// kind 0x83, 1799-byte payload (layout in plan 72 "## 10a.6 side block 2 and kind 25 (status)").
	internal const byte BannerKind = 0x83;
	internal const int BannerTypes = 293;
	internal const int BannerBytes = 1799;
	// Plan 72, 10a.7 item 1 (user decision 1, 2026-12-18, no bump): the UI feed, kind 0x85, variable length: a 20-byte header
	// (kind, flags with bit 0 signBubble, signX and signY i32 at 8 and 12, the line count u16 at 16), then one record per chat
	// line, newest first: timeLeft i32, widthLimitInPixels i32, r g b a, the text length u16 (UTF-16 units) and the units.
	internal const byte UiFeedKind = 0x85;
	internal const int UiFeedHeaderBytes = 20;
	internal const int UiChatMaxLines = 500;
	internal const int UiChatMaxUnits = 2048;
	// Plan 72, 10a.7 item 3 (boss bars, no bump): the boss feed, kind 0x87, every tick before the nearby block. An 8-byte header
	// (kind, a flags byte at 1 (bit 0 Deerclops hostile, bits 1-4 the local player's tower zones), two zero bytes, the NPC slot
	// count u16 at 4, the reference key count u16 at 6), then one 20-byte row per NPC slot
	// (active u8, three zero bytes, netID i32 at 4, scale f32 bits at 8, statsAreScaledForThisManyPlayers i32 at 12, difficulty
	// f32 bits at 16), then one 56-byte key per distinct spawn key of an active NPC: scale f32 bits, players i32, difficulty f32
	// bits, then the reference lifeMax of each BossReferenceTypes entry (i32 x 11): `NPC.SetDefaults(type, spawnParams).lifeMax`.
	internal const byte BossKind = 0x87;
	internal const int BossHeaderBytes = 8;
	internal const int BossSlotBytes = 20;
	internal const int BossKeyBytes = 56;
	internal static readonly int[] BossReferenceTypes = { 267, 14, 245, 246, 398, 396, 397, 395, 394, 393, 492 };
	private static NPC _bossReference;
	private const int CommandCountOffset = 13;
	private const int MaxFrameBytes = 64 << 20;
	private const int DefaultTimeoutMs = 10000;
	private const int ReportEvery = 100;
	internal const int ExitTimeout = 3, ExitLost = 4, ExitListen = 5, ExitProtocol = 6;

	private static bool _init, _hooked, _finalDone;
	// Plan 72, 10a.6 A2: the encoder's buffer, the last nearby frame sent (its payload) and its length, and the count sent.
	private static byte[] _nearbyBuf = new byte[64 << 10];
	private static byte[] _nearbyLast;
	private static int _nearbyLen;
	private static long _nearbySent;
	private const int WorldChests = 8000;

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern unsafe int trs_sim_nearby_encode(int* keys, int nkeys, int openKey, byte* output, int cap);
	private static int _port = -1;
	private static int _timeoutMs = DefaultTimeoutMs;
	private static TcpListener _listener;
	private static TcpClient _client;
	private static NetworkStream _stream;
	private static long _sent, _received, _commands;
	private static readonly byte[] _last = new byte[UpPayloadBytes];
	private static long _buildStart, _simStart, _endStart, _sendEnd;
	private static double _lastEnd, _lastGap, _gapSum, _gapMax;
	private static double _buildSum, _buildMax, _sendSum, _sendMax, _waitSum, _waitMax;
	private static double _lastSim, _lastBuild, _lastSend, _lastWait;
	private static double _simSum, _simMax;
	private static readonly List<double> _simMs = new List<double>();
	private static StreamWriter _tickLog;
	private static bool _tickLogTried;
	// Plan 72, 10a.4: tile requests served, tiles sent, and the service time per request (from the payload read to the flush).
	private static long _tileReqs, _tileTiles, _tileBytes;
	private static double _tileSum, _tileMax;
	private static readonly List<double> _tileMs = new List<double>();

	// Snapshot frames sent, up-frames read, and command records read from them.
	internal static long Sent => _sent;
	internal static long Received => _received;
	internal static long Commands => _commands;
	internal static long TileRequests => _tileReqs;
	// The payload of the last up-frame read (zero before the first one).
	internal static byte[] Last => _last;

	internal static bool Enabled
	{
		get
		{
			if (!_init)
			{
				_init = true;
				string s = Environment.GetEnvironmentVariable("TRS_HOST_PORT");
				if (!string.IsNullOrEmpty(s))
				{
					int p;
					if (int.TryParse(s, out p) && p > 0 && p < 65536) _port = p;
					else Console.WriteLine("[HOST] TRS_HOST_PORT ignored (not a port): " + s);
				}
				string t = Environment.GetEnvironmentVariable("TRS_HOST_TIMEOUT_MS");
				if (!string.IsNullOrEmpty(t))
				{
					int v;
					if (int.TryParse(t, out v) && v > 0) _timeoutMs = v;
					else Console.Error.WriteLine("[HOST] TRS_HOST_TIMEOUT_MS ignored (not a positive number): " + t);
				}
			}
			return _port > 0;
		}
	}

	// Plan 72, 10a.1 pacing follow-up (user decision "Client sets 60 Hz"): with the transport on, DedServ does not sleep
	// for server pacing (the generated Main.DedServ reads this through tools/rewriter --mode dedserv-pace); the tick gate
	// waits for the client's up-frame instead, and the client paces the frame rate. Read once (the Enabled gate caches).
	internal static bool SkipServerPacing => Enabled;

	// Called first thing in the dump build (SimHost.WriteDump): starts the build clock for this tick.
	internal static void BuildBegin()
	{
		if (Enabled) _buildStart = Stopwatch.GetTimestamp();
	}

	// Before a tick's phases (called from SimHost.BeginTick after its On check): the first call opens the listener and
	// waits for the client; later calls read the client's up-frame for the previous tick. The sim span starts after the wait.
	internal static void BeginTick()
	{
		if (!Enabled) return;
		// The gap: the host's own work between the last send and this tick (the rest of Main.DoUpdate, the server loop's pacing).
		if (_sendEnd != 0)
		{
			_lastGap = Ms(_sendEnd);
			_sendEnd = 0;
			_gapSum += _lastGap;
			if (_lastGap > _gapMax) _gapMax = _lastGap;
		}
		if (_stream == null) Accept();
		if (_sent == 0)
		{
			_simStart = Stopwatch.GetTimestamp();
			return;
		}
		long t = Stopwatch.GetTimestamp();
		ReadUpFrames();
		double w = Ms(t);
		_waitSum += w;
		if (w > _waitMax) _waitMax = w;
		_lastWait = w;
		_simStart = Stopwatch.GetTimestamp();
	}

	// At the start of SimHost.EndTick (the tick body is over): the sim span is from BeginTick's wait to here.
	internal static void SimEnd()
	{
		if (!Enabled || _simStart == 0) return;
		double sim = Ms(_simStart);
		_simStart = 0;
		_endStart = Stopwatch.GetTimestamp();
		_lastSim = sim;
		_simSum += sim;
		if (sim > _simMax) _simMax = sim;
		_simMs.Add(sim);
	}

	// After the snapshot is built (from SimHost.WriteDump): one down-frame carrying the sim tick, then the dump bytes.
	// The build time is from BuildBegin to here.
	internal static void SendDump(byte[] bytes, ulong tick)
	{
		if (!Enabled || _stream == null) return;
		double build = Ms(_buildStart);
		_buildSum += build;
		if (build > _buildMax) _buildMax = build;
		_lastBuild = build;

		long t = Stopwatch.GetTimestamp();
		try
		{
			// Plan 72, 10a.4: the side block goes first (kind 0x82, 148 bytes), then the snapshot frame.
			byte[] side = BuildSide();
			_stream.Write(side, 0, side.Length);
			// Plan 72, 10a.6: the banner block (kind 0x83, 1799 bytes), after the side block and before the snapshot.
			byte[] banners = BuildBanners();
			_stream.Write(banners, 0, banners.Length);
			// Plan 72, 10a.7 item 1: the UI feed (sign bubble and chat monitor lines), every tick.
			byte[] feed = BuildUiFeed();
			_stream.Write(feed, 0, feed.Length);
			// Plan 72, 10a.7 item 3: the boss feed (kind 0x87), every tick: the spawn keys of the NPC slots and the reference maxima.
			byte[] boss = BuildBossFeed();
			_stream.Write(boss, 0, boss.Length);
			// Plan 72, 10a.7 item 4 (8e3e): the NPC choices (kind 0x88), every tick: the registry entries of the talked NPC.
			byte[] choices = NpcChoiceFeed.Build();
			_stream.Write(choices, 0, choices.Length);
			// Plan 72, 10a.7 item 2 (popups, no bump): the popup feed (kind 0x86), every tick: the PopupText.NewText calls of the tick.
			byte[] popups = PopupFeed.Build();
			_stream.Write(popups, 0, popups.Length);
			// Plan 72, 10a visual follow-up item 13 (hits, no bump): the hit feed (kind 0x93), every tick: the dust, gore and combat text of the tick.
			byte[] hits = HitFeed.Build();
			_stream.Write(hits, 0, hits.Length);
			// Plan 72, 10a.7 item B (hair window, no bump): the hair feed (kind 0x89), every tick.
			byte[] hair = HairFeed.Build();
			_stream.Write(hair, 0, hair.Length);
			// Plan 72, 10a.7 item C (dresser window, no bump): the dresser feed (kind 0x8A), every tick.
			byte[] dresser = DresserFeed.Build();
			_stream.Write(dresser, 0, dresser.Length);
			// Plan 72, 10a.7 follow-up item 3f (no bump): the visual state (kind 0x8B), every tick: disco, gFade and the master colour.
			byte[] visual = VisualFeed.Build();
			_stream.Write(visual, 0, visual.Length);
			// Plan 72, 10a.9 decision 2 (progress feed, no bump): the emote bubbles, the achievements and the bestiary tracker, every tick.
			byte[] progress = ProgressFeed.Build();
			_stream.Write(progress, 0, progress.Length);
			// Plan 72, 10a.9 part 3 items 1-2 (creative feed, no bump): the Journey power state and the sacrifice research, every tick.
			byte[] creative = CreativeFeed.Build();
			_stream.Write(creative, 0, creative.Length);
			// Plan 72, 10a.10 (scene extras, no bump): the held item, the torch and detector flags and the named chests, every tick.
			byte[] extras = ExtrasFeed.Build();
			_stream.Write(extras, 0, extras.Length);
			// Plan 72, 10a.11 follow-up items 5 and 6 (no bump): the hover facts (kind 0x92), every tick.
			byte[] hoverFacts = HoverFeed.Build();
			_stream.Write(hoverFacts, 0, hoverFacts.Length);
			// Plan 72, 10a visual follow-up round 9 (no bump): the interact feed (kind 0x94), every tick: the cursor item icon and the tile cracks.
			byte[] interact = InteractFeed.Build();
			_stream.Write(interact, 0, interact.Length);
			// Plan 72, 10b-12c and 10b-13 (no bump): the town feed (kind 0x95), every tick: the houses, the rooms and the map signal.
			byte[] town = TownFeed.Build();
			_stream.Write(town, 0, town.Length);
			// Plan 72, 10a.8b/c (menu lists, no bump): the saved characters and worlds, every tick (read once, see MenuListFeed).
			byte[] menuLists = MenuListFeed.Build();
			_stream.Write(menuLists, 0, menuLists.Length);
			// Plan 72, 10a.6 A2: the nearby chests block, when its bytes changed (and on the first tick).
			if (BuildNearby(SimHost.ItemOwnerSlot()))
			{
				uint nl = (uint)_nearbyLen;
				byte[] nhead = { (byte)nl, (byte)(nl >> 8), (byte)(nl >> 16), (byte)(nl >> 24) };
				_stream.Write(nhead, 0, 4);
				_stream.Write(_nearbyLast, 0, _nearbyLen);
				_nearbySent++;
			}
			// Plan 72, 10a.6 A1: the snapshot payload is the type byte SnapKind, the tick (8 bytes), then the dump.
			uint total = (uint)(1 + TickHeaderBytes + bytes.Length);
			byte[] head = new byte[4 + 1 + TickHeaderBytes];
			head[0] = (byte)total; head[1] = (byte)(total >> 8); head[2] = (byte)(total >> 16); head[3] = (byte)(total >> 24);
			head[4] = SnapKind;
			for (int i = 0; i < TickHeaderBytes; i++) head[5 + i] = (byte)(tick >> (8 * i));
			_stream.Write(head, 0, head.Length);
			_stream.Write(bytes, 0, bytes.Length);
			_stream.Flush();
		}
		catch (Exception e)
		{
			Die(IsTimeout(e) ? ExitTimeout : ExitLost, "sending a snapshot to the client failed: " + e.Message);
			return;
		}
		double send = Ms(t);
		_sendSum += send;
		if (send > _sendMax) _sendMax = send;
		_lastSend = send;
		_lastEnd = _endStart != 0 ? Ms(_endStart) : 0;
		_endStart = 0;
		_sendEnd = Stopwatch.GetTimestamp();
		_sent++;
		LogTick(tick);
		if (_sent % ReportEvery == 0) Report("every " + ReportEvery + " ticks");
	}

	// Plan 72, 10a.4: the side block as one length-prefixed frame (4 + SideBytes bytes). Every value is a managed static (the
	// cites are in plan 72 "10a.4 side block layout"); the flags and the setBG styles are read as they stand at the tick.
	private static byte[] BuildSide()
	{
		byte[] b = new byte[4 + SideBytes];
		WriteU32(b, 0, (uint)SideBytes);
		int o = 4;
		b[o] = SideKind;
		WriteI32(b, o + 4, Main.dungeonY);
		int flags = 0;
		if (Main.drunkWorld) flags |= 1;
		if (Main.remixWorld) flags |= 2;
		if (Main.infectedSeed) flags |= 4;
		if (Main.dualDungeonsSeed) flags |= 8;
		if (WorldGen.Skyblock.lowTiles) flags |= 16;
		if (Main.tenthAnniversaryWorld) flags |= 32;
		if (Main.moreLightningSeed) flags |= 64;
		if (Main.noLightningSeed) flags |= 128;
		b[o + 8] = (byte)flags;
		b[o + 9] = 1;
		b[o + 10] = (byte)Main.moonType;
		WriteI32(b, o + 11, Main.worldID);
		for (int i = 0; i < 3; i++) WriteI32(b, o + 15 + 4 * i, Main.treeX[i]);
		for (int i = 0; i < 4; i++) WriteI32(b, o + 27 + 4 * i, Main.treeStyle[i]);
		for (int i = 0; i < 3; i++) WriteI32(b, o + 43 + 4 * i, Main.caveBackX[i]);
		for (int i = 0; i < 4; i++) WriteI32(b, o + 55 + 4 * i, Main.caveBackStyle[i]);
		WriteI32(b, o + 71, Main.iceBackStyle);
		WriteI32(b, o + 75, Main.jungleBackStyle);
		WriteI32(b, o + 79, Main.hellBackStyle);
		int[] bg =
		{
			WorldGen.treeBG1, WorldGen.corruptBG, WorldGen.jungleBG, WorldGen.snowBG, WorldGen.hallowBG, WorldGen.crimsonBG,
			WorldGen.desertBG, WorldGen.oceanBG, WorldGen.mushroomBG, WorldGen.underworldBG, WorldGen.treeBG2, WorldGen.treeBG3,
			WorldGen.treeBG4,
		};
		for (int i = 0; i < bg.Length; i++) b[o + 83 + i] = (byte)bg[i];
		// WorldGen.TreeTops' variations (TreeTopsInfo.GetTreeStyle, 13 areas): randomised at run time, so sent every tick.
		for (int i = 0; i < 13; i++) WriteI32(b, o + 96 + 4 * i, WorldGen.TreeTops.GetTreeStyle(i));
		// The four bank coin totals (item 3): the local player's bank..bank4, Utils.CoinsCount over each bank's items (present rows
		// only, as the native store sums them). Zero with no player.
		Player sp = Main.player != null && Main.myPlayer >= 0 && Main.myPlayer < Main.player.Length ? Main.player[Main.myPlayer] : null;
		Item[][] banks = sp == null ? null : new Item[][] { sp.bank.item, sp.bank2.item, sp.bank3.item, sp.bank4.item };
		for (int i = 0; i < 4; i++)
		{
			long total = banks == null ? 0 : Utils.CoinsCount(out bool overflow, banks[i]);
			WriteI64(b, o + SideBankAt + 8 * i, total);
		}
		return b;
	}

	// Plan 72, 10a.7 item 1 (decision 1): the UI feed as one length-prefixed frame. The chat lines are `Main.chatMonitor`'s
	// RemadeChatMonitor._messages (private: read by reflection, cached), each a ChatMessageContainer (OriginalText, _color,
	// _widthLimitInPixels, _timeLeft). With no RemadeChatMonitor (or a dedicated host that never adds lines) the count is 0.
	// The sign bubble is `Main.signBubble` with `Main.signX` and `Main.signY` (pixels, as vanilla draws layer 19).
	private static readonly System.Reflection.FieldInfo ChatMessagesField = typeof(Terraria.GameContent.UI.Chat.RemadeChatMonitor).GetField("_messages", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
	private static readonly System.Reflection.FieldInfo ChatColorField = typeof(Terraria.UI.Chat.ChatMessageContainer).GetField("_color", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
	private static readonly System.Reflection.FieldInfo ChatWidthField = typeof(Terraria.UI.Chat.ChatMessageContainer).GetField("_widthLimitInPixels", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
	private static readonly System.Reflection.FieldInfo ChatTimeField = typeof(Terraria.UI.Chat.ChatMessageContainer).GetField("_timeLeft", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);

	private static byte[] BuildUiFeed()
	{
		var lines = new List<byte>();
		int count = 0;
		var monitor = Main.chatMonitor as Terraria.GameContent.UI.Chat.RemadeChatMonitor;
		var messages = monitor == null || ChatMessagesField == null ? null : ChatMessagesField.GetValue(monitor) as System.Collections.IList;
		if (messages != null)
		{
			foreach (object o in messages)
			{
				if (count >= UiChatMaxLines) break;
				var m = (Terraria.UI.Chat.ChatMessageContainer)o;
				var c = (Microsoft.Xna.Framework.Color)ChatColorField.GetValue(m);
				int width = (int)ChatWidthField.GetValue(m);
				int time = (int)ChatTimeField.GetValue(m);
				string text = m.OriginalText ?? "";
				int units = Math.Min(text.Length, UiChatMaxUnits);
				AppendI32(lines, time);
				AppendI32(lines, width);
				lines.Add(c.R); lines.Add(c.G); lines.Add(c.B); lines.Add(c.A);
				lines.Add((byte)units); lines.Add((byte)(units >> 8));
				for (int i = 0; i < units; i++) { char ch = text[i]; lines.Add((byte)ch); lines.Add((byte)(ch >> 8)); }
				count++;
			}
		}
		int payload = UiFeedHeaderBytes + lines.Count;
		byte[] b = new byte[4 + payload];
		WriteU32(b, 0, (uint)payload);
		int o2 = 4;
		b[o2] = UiFeedKind;
		b[o2 + 4] = (byte)(Main.signBubble ? 1 : 0);
		WriteI32(b, o2 + 8, Main.signX);
		WriteI32(b, o2 + 12, Main.signY);
		b[o2 + 16] = (byte)count;
		b[o2 + 17] = (byte)(count >> 8);
		lines.CopyTo(0, b, o2 + UiFeedHeaderBytes, lines.Count);
		return b;
	}

	private sealed class BossKeyRow
	{
		public float Scale;
		public int Players;
		public float Difficulty;
		public int[] LifeMax = new int[BossReferenceTypes.Length];
	}

	// Plan 72, 10a.7 item 3: the boss feed as one length-prefixed frame (4 + payload bytes; layout at BossKind). The reference
	// lifeMax values are `NPC.SetDefaults(type, spawnParams)` on one scratch NPC, inside `Main.SwapRandom` so that any draw it
	// makes lands on its own stream and never on the sim's `Main.rand` (the sim order is unchanged). The scratch NPC is not in
	// `Main.npc`; a key is computed once per tick, only for the spawn keys the active NPCs hold.
	private static byte[] BuildBossFeed()
	{
		int slots = Main.maxNPCs;
		var rows = new byte[slots * BossSlotBytes];
		var keys = new List<BossKeyRow>();
		for (int i = 0; i < slots; i++)
		{
			NPC n = Main.npc[i];
			if (!n.active) continue;
			int o = i * BossSlotBytes;
			rows[o] = 1;
			WriteI32(rows, o + 4, n.netID);
			WriteI32(rows, o + 8, BitConverter.SingleToInt32Bits(n.scale));
			WriteI32(rows, o + 12, n.statsAreScaledForThisManyPlayers);
			WriteI32(rows, o + 16, BitConverter.SingleToInt32Bits(n.difficulty));
			BossKeyRow key = null;
			foreach (BossKeyRow k in keys)
			{
				if (k.Scale == n.scale && k.Players == n.statsAreScaledForThisManyPlayers && k.Difficulty == n.difficulty)
				{
					key = k;
					break;
				}
			}
			if (key == null)
			{
				key = new BossKeyRow { Scale = n.scale, Players = n.statsAreScaledForThisManyPlayers, Difficulty = n.difficulty };
				var spawn = new NPCSpawnParams { sizeScaleOverride = n.scale, playerCountForMultiplayerDifficultyOverride = n.statsAreScaledForThisManyPlayers, difficultyOverride = n.difficulty };
				using (Main.SwapRandom("BossBarReference"))
				{
					_bossReference ??= new NPC();
					for (int t = 0; t < BossReferenceTypes.Length; t++)
					{
						_bossReference.SetDefaults(BossReferenceTypes[t], spawn);
						key.LifeMax[t] = _bossReference.lifeMax;
					}
				}
				keys.Add(key);
			}
		}
		int payload = BossHeaderBytes + rows.Length + keys.Count * BossKeyBytes;
		byte[] b = new byte[4 + payload];
		WriteU32(b, 0, (uint)payload);
		b[4] = BossKind;
		WriteU16(b, 8, slots);
		WriteU16(b, 10, keys.Count);
		// Byte 1 (flags): bit 0 `NPC.IsDeerclopsHostile()`; bits 1-4 the local player's `ZoneTowerSolar`, `ZoneTowerVortex`,
		// `ZoneTowerNebula`, `ZoneTowerStardust` (the pillar bars read them from `Main.LocalPlayer`).
		Player lp = Main.myPlayer >= 0 && Main.myPlayer < Main.player.Length ? Main.player[Main.myPlayer] : null;
		int flags = NPC.IsDeerclopsHostile() ? 1 : 0;
		if (lp != null)
		{
			if (lp.ZoneTowerSolar) flags |= 2;
			if (lp.ZoneTowerVortex) flags |= 4;
			if (lp.ZoneTowerNebula) flags |= 8;
			if (lp.ZoneTowerStardust) flags |= 16;
		}
		b[5] = (byte)flags;
		Array.Copy(rows, 0, b, 4 + BossHeaderBytes, rows.Length);
		int ko = 4 + BossHeaderBytes + rows.Length;
		foreach (BossKeyRow k in keys)
		{
			WriteI32(b, ko, BitConverter.SingleToInt32Bits(k.Scale));
			WriteI32(b, ko + 4, k.Players);
			WriteI32(b, ko + 8, BitConverter.SingleToInt32Bits(k.Difficulty));
			for (int t = 0; t < BossReferenceTypes.Length; t++) WriteI32(b, ko + 12 + 4 * t, k.LifeMax[t]);
			ko += BossKeyBytes;
		}
		return b;
	}

	private static void WriteU16(byte[] b, int o, int v) { b[o] = (byte)v; b[o + 1] = (byte)(v >> 8); }

	private static void AppendI32(List<byte> l, int v)
	{
		l.Add((byte)v); l.Add((byte)(v >> 8)); l.Add((byte)(v >> 16)); l.Add((byte)(v >> 24));
	}

	// Plan 72, 10a.6 side block 2: the banner state as one length-prefixed frame (4 + BannerBytes bytes). Reads the public
	// getters of BannerSystem (server/Terraria/GameContent/BannerSystem.cs: GetClaimableBannerCounts, IsNewBanner,
	// GetKillCount). Layout: kind 0x83, 3 zero bytes, claimable u16 x 293 (offset 4), newBanner bits x 293 (offset 590, bit i
	// is byte 590 + i/8, bit i%8; bits 293-295 zero), killCount i32 x 293 (offset 627). Sent every tick (1799 bytes).
	private static byte[] BuildBanners()
	{
		byte[] b = new byte[4 + BannerBytes];
		WriteU32(b, 0, (uint)BannerBytes);
		int o = 4;
		b[o] = BannerKind;
		ushort[] claimable = BannerSystem.GetClaimableBannerCounts();
		for (int i = 0; i < BannerTypes; i++)
		{
			ushort c = claimable[i];
			b[o + 4 + 2 * i] = (byte)c;
			b[o + 4 + 2 * i + 1] = (byte)(c >> 8);
		}
		for (int i = 0; i < BannerTypes; i++)
		{
			if (BannerSystem.IsNewBanner(i)) b[o + 590 + i / 8] |= (byte)(1 << (i % 8));
		}
		for (int i = 0; i < BannerTypes; i++)
		{
			WriteI32(b, o + 627 + 4 * i, BannerSystem.GetKillCount(i));
		}
		return b;
	}
	// Plan 72, 10a.6 A2: the containers vanilla's crafting reads (Recipe.CollectItemsFromChests, Recipe.cs 370-401), in vanilla's
	// order: the open container (Player.chest), the void bag (useVoidBag and chest != -5: bank4), then with
	// Player.Settings.CraftFromNearbyChests the banks in range (NearbyChests.GetBanksInRangeOf) and the world chests in range
	// (GetChestsInRangeOf, 600 px) that are not IsLockedOrInUse. The lists are vanilla's own; each container is named by its
	// store key (a world chest index, or the bank key of the owner's slot: ChestStore bank_key = 8000 + 4 * slot + bank).
	// Returns the keys (no duplicates) and the open container's key (-1 when none).
	private static int[] NearbyKeys(int slot, out int openKey)
	{
		openKey = -1;
		var keys = new List<int>();
		if (slot < 0) return keys.ToArray();
		Player p = Main.player[slot];
		if (p.chest != -1)
		{
			int k = KeyOfChest(p.GetCurrentContainer(), slot);
			openKey = k;
			AddKey(keys, k);
		}
		if (p.useVoidBag() && p.chest != -5) AddKey(keys, KeyOfChest(p.bank4, slot));
		if (Player.Settings.CraftFromNearbyChests)
		{
			// The bank list is copied before the world list is asked for: NearbyChests shares one scratch list.
			foreach (PositionedChest pc in NearbyChests.GetBanksInRangeOf(p)) AddKey(keys, KeyOfChest(pc.chest, slot));
			foreach (PositionedChest pc in NearbyChests.GetChestsInRangeOf(p.position))
			{
				if (!pc.chest.IsLockedOrInUse()) AddKey(keys, KeyOfChest(pc.chest, slot));
			}
		}
		return keys.ToArray();
	}

	// The store key of a managed chest: a world chest is its index (Main.chest[index]); a bank is the bank key of `slot`
	// (Chest.index -2 is bank, -3 bank2, -4 bank3, -5 bank4). -1 for null or any other chest (an out-of-array chest).
	private static int KeyOfChest(Chest c, int slot)
	{
		if (c == null) return -1;
		if (c.bankChest)
		{
			int bank = -2 - c.index;
			return bank < 0 || bank > 3 ? -1 : WorldChests + 4 * slot + bank;
		}
		return c.index >= 0 && c.index < WorldChests && Main.chest[c.index] == c ? c.index : -1;
	}

	private static void AddKey(List<int> keys, int key)
	{
		if (key >= 0 && !keys.Contains(key)) keys.Add(key);
	}

	// Plan 72, 10a.6 A2: the nearby chests frame for this tick (the payload, kind 0x84), encoded by Rust (trs_sim_nearby_encode,
	// sim/nearby.rs). Returns false when the bytes are the same as the last frame sent (then nothing is sent: the client keeps
	// the last block). The comparison is of the whole encoded payload (exact, no hash collision to reason about).
	private static unsafe bool BuildNearby(int slot)
	{
		int openKey;
		int[] keys = NearbyKeys(slot, out openKey);
		int need;
		fixed (int* pk = keys)
		{
			fixed (byte* pb = _nearbyBuf)
			{
				need = trs_sim_nearby_encode(pk, keys.Length, openKey, pb, _nearbyBuf.Length);
			}
			if (need < 0) Die(ExitProtocol, "nearby chests: the encoder refused its arguments (" + need + ")");
			if (need > _nearbyBuf.Length)
			{
				_nearbyBuf = new byte[need];
				fixed (byte* pb = _nearbyBuf) need = trs_sim_nearby_encode(pk, keys.Length, openKey, pb, _nearbyBuf.Length);
				if (need < 0 || need > _nearbyBuf.Length) Die(ExitProtocol, "nearby chests: the encoder changed its size (" + need + ")");
			}
		}
		_nearbyLen = need;
		if (_nearbyLast != null && _nearbyLast.Length == need)
		{
			bool same = true;
			for (int i = 0; i < need && same; i++) same = _nearbyLast[i] == _nearbyBuf[i];
			if (same) return false;
		}
		_nearbyLast = new byte[need];
		Array.Copy(_nearbyBuf, _nearbyLast, need);
		return true;
	}

	private static void LogTick(ulong tick)
	{
		if (!_tickLogTried)
		{
			_tickLogTried = true;
			string path = Environment.GetEnvironmentVariable("TRS_HOST_TICKLOG");
			if (!string.IsNullOrEmpty(path))
			{
				try
				{
					_tickLog = new StreamWriter(path, false) { AutoFlush = true };
					_tickLog.WriteLine("tick,sim_ms,end_ms,build_ms,send_ms,gap_ms,wait_ms,gc0,gc1,gc2");
				}
				catch (Exception e)
				{
					Console.Error.WriteLine("[HOST] TRS_HOST_TICKLOG ignored: " + e.Message);
				}
			}
		}
		if (_tickLog == null) return;
		_tickLog.WriteLine(tick + "," + _lastSim.ToString("F3") + "," + _lastEnd.ToString("F3") + "," + _lastBuild.ToString("F3") + "," + _lastSend.ToString("F3") + ","
			+ _lastGap.ToString("F3") + "," + _lastWait.ToString("F3") + "," + GC.CollectionCount(0) + "," + GC.CollectionCount(1) + "," + GC.CollectionCount(2));
	}

	private static double Ms(long from)
	{
		return (Stopwatch.GetTimestamp() - from) * 1000.0 / Stopwatch.Frequency;
	}

	private static void Accept()
	{
		try
		{
			_listener = new TcpListener(IPAddress.Loopback, _port);
			_listener.Start();
		}
		catch (Exception e)
		{
			Die(ExitListen, "cannot listen on 127.0.0.1:" + _port + ": " + e.Message);
			return;
		}
		Console.WriteLine("[HOST] listening on 127.0.0.1:" + _port + ", waiting for the client (timeout " + _timeoutMs + " ms)");
		long deadline = Stopwatch.GetTimestamp() + Stopwatch.Frequency * _timeoutMs / 1000;
		while (!_listener.Pending())
		{
			if (Stopwatch.GetTimestamp() > deadline)
			{
				Die(ExitTimeout, "no client connected within " + _timeoutMs + " ms");
				return;
			}
			Thread.Sleep(5);
		}
		try
		{
			_client = _listener.AcceptTcpClient();
			_client.NoDelay = true;
			_stream = _client.GetStream();
			_stream.ReadTimeout = _timeoutMs;
			_stream.WriteTimeout = _timeoutMs;
		}
		catch (Exception e)
		{
			Die(ExitLost, "accepting the client failed: " + e.Message);
			return;
		}
		_chunkHash.Clear(); // a new client holds no tiles
		Console.WriteLine("[HOST] client connected");
		if (!_hooked)
		{
			_hooked = true;
			AppDomain.CurrentDomain.ProcessExit += (sender, e) => FinalReport();
		}
	}

	// Reads the client's frames for this tick: tile requests (each answered at once, 10a.4), then the input frame, which ends
	// the phase. Any other length is a protocol error.
	private static void ReadUpFrames()
	{
		for (int k = 0; k <= MaxRequestsPerTick; k++)
		{
			byte[] head = ReadExact(4);
			uint n = (uint)(head[0] | (head[1] << 8) | (head[2] << 16) | (head[3] << 24));
			if (n == TileRequestBytes)
			{
				byte[] req = ReadExact(TileRequestBytes);
				if (req[0] == AimKind)
				{
					_aimMouseX = BitConverter.ToInt32(req, 4); _aimMouseY = BitConverter.ToInt32(req, 8);
					_aimWorldX = BitConverter.ToSingle(req, 12); _aimWorldY = BitConverter.ToSingle(req, 16);
					_hasAim = true;
					continue;
				}
				if (req[0] == TileDeltaKind) { ServeTilesDelta(req); continue; }
				ServeTiles(req);
				continue;
			}
			if (n == ProfileActions.FrameBytes)
			{
				byte[] pf = ReadExact(ProfileActions.FrameBytes);
				if (pf[0] == ProfileActions.Kind) ProfileActions.Enqueue(pf);
				else if (pf[0] == ClientActions.Kind) ClientActions.Enqueue(pf);
				continue;
			}
			if (n != UpPayloadBytes || n > MaxFrameBytes)
			{
				Die(ExitProtocol, "up-frame length " + n + ", want " + UpPayloadBytes + " (input) or " + TileRequestBytes + " (tile request)");
				return;
			}
			byte[] payload = ReadExact(UpPayloadBytes);
			int count = payload[CommandCountOffset];
			if (count > 4)
			{
				Die(ExitProtocol, "up-frame command count " + count + ", the channel holds 4");
				return;
			}
			Buffer.BlockCopy(payload, 0, _last, 0, UpPayloadBytes);
			_received++;
			_commands += count;
			return;
		}
		Die(ExitProtocol, "more than " + MaxRequestsPerTick + " tile requests before the input frame");
	}

	// Plan 72, 10a.4: answers one tile request from the managed Main.tile (the same objects the sim reads). The host is paused
	// between EndTick and the next BeginTick, so the answer is the state of the tick the snapshot came from.
	private static void ServeTiles(byte[] req)
	{
		long t = Stopwatch.GetTimestamp();
		if (req[0] != TileRequestKind)
		{
			Die(ExitProtocol, "tile request kind " + req[0] + ", want " + TileRequestKind);
			return;
		}
		int x = BitConverter.ToInt32(req, 4), y = BitConverter.ToInt32(req, 8), w = BitConverter.ToInt32(req, 12), h = BitConverter.ToInt32(req, 16);
		if (w < 1 || h < 1 || w > MaxTileSide || h > MaxTileSide || (long)w * h > MaxTileRequestTiles)
		{
			Die(ExitProtocol, "tile request " + w + "x" + h + " is outside the limits (" + MaxTileSide + " a side, " + MaxTileRequestTiles + " tiles)");
			return;
		}
		int maxX = Main.maxTilesX, maxY = Main.maxTilesY;
		int tiles = w * h;
		int total = TileResponseHeaderBytes + tiles * TileRecordBytes;
		byte[] frame = new byte[4 + total];
		WriteU32(frame, 0, (uint)total);
		frame[4] = TileResponseKind;
		WriteI32(frame, 8, x); WriteI32(frame, 12, y); WriteI32(frame, 16, w); WriteI32(frame, 20, h);
		WriteI32(frame, 24, maxX); WriteI32(frame, 28, maxY);
		int at = 4 + TileResponseHeaderBytes;
		for (int i = 0; i < w; i++)
		{
			for (int j = 0; j < h; j++, at += TileRecordBytes)
			{
				int tx = x + i, ty = y + j;
				if (tx < 0 || ty < 0 || tx >= maxX || ty >= maxY) continue; // zero record: present 0
				PackTile(frame, at, Main.tile[tx, ty]);
			}
		}
		try
		{
			_stream.Write(frame, 0, frame.Length);
			_stream.Flush();
		}
		catch (Exception e)
		{
			Die(IsTimeout(e) ? ExitTimeout : ExitLost, "sending a tile response failed: " + e.Message);
			return;
		}
		double ms = Ms(t);
		_tileReqs++;
		_tileTiles += tiles;
		_tileBytes += frame.Length;
		_tileSum += ms;
		if (ms > _tileMax) _tileMax = ms;
		_tileMs.Add(ms);
	}

	// One tile record (16 bytes, layout in the header comment); a null slot stays the zero record (present 0).
	private static void PackTile(byte[] frame, int at, Tile tile)
	{
		if (tile == null) return;
		frame[at + 0] = (byte)tile.type; frame[at + 1] = (byte)(tile.type >> 8);
		frame[at + 2] = (byte)tile.wall; frame[at + 3] = (byte)(tile.wall >> 8);
		frame[at + 4] = tile.liquid;
		frame[at + 5] = (byte)tile.sTileHeader; frame[at + 6] = (byte)(tile.sTileHeader >> 8);
		frame[at + 7] = tile.bTileHeader;
		frame[at + 8] = tile.bTileHeader2;
		frame[at + 9] = tile.bTileHeader3;
		frame[at + 10] = (byte)tile.frameX; frame[at + 11] = (byte)(tile.frameX >> 8);
		frame[at + 12] = (byte)tile.frameY; frame[at + 13] = (byte)(tile.frameY >> 8);
		frame[at + 14] = 1;
		frame[at + 15] = 0;
	}

	// The hash of one chunk: FNV-1a over the nine tile fields of every tile, column-major, with a null slot as a marker (the chunk's
	// content, not its position: the dictionary key is the position).
	private static ulong HashChunk(int cx, int cy, int maxX, int maxY)
	{
		const ulong Prime = 1099511628211UL;
		ulong h = 14695981039346656037UL;
		int x0 = cx * TileChunk, y0 = cy * TileChunk;
		int x1 = Math.Min(x0 + TileChunk, maxX), y1 = Math.Min(y0 + TileChunk, maxY);
		if (TileGridBridge.On && TileGridBridge.Live)
		{
			// The native record holds the same nine fields: hash it in place (step 11-0; the hashes are only compared with each other).
			TileGridBridge.EnsureForReader();
			int height = Main.tile.GetLength(1);
			for (int tx = x0; tx < x1; tx++)
			{
				for (int ty = y0; ty < y1; ty++)
				{
					ref NativeTileRecord r = ref TileGridBridge.At(tx * height + ty);
					if (r.Present == 0) { h = (h ^ 0xFFUL) * Prime; continue; }
					ulong a = (ulong)r.Type | ((ulong)r.Wall << 16) | ((ulong)r.Liquid << 32) | ((ulong)r.BHeader << 40) | ((ulong)r.BHeader2 << 48) | ((ulong)r.BHeader3 << 56);
					ulong b = (ulong)r.SHeader | ((ulong)(ushort)r.FrameX << 16) | ((ulong)(ushort)r.FrameY << 32) | (1UL << 48);
					h = (h ^ a) * Prime;
					h = (h ^ b) * Prime;
				}
			}
			return h;
		}
		for (int tx = x0; tx < x1; tx++)
		{
			for (int ty = y0; ty < y1; ty++)
			{
				Tile t = Main.tile[tx, ty];
				if (t == null) { h = (h ^ 0xFFUL) * Prime; continue; }
				ulong a = (ulong)t.type | ((ulong)t.wall << 16) | ((ulong)t.liquid << 32) | ((ulong)t.bTileHeader << 40) | ((ulong)t.bTileHeader2 << 48) | ((ulong)t.bTileHeader3 << 56);
				ulong b = (ulong)t.sTileHeader | ((ulong)(ushort)t.frameX << 16) | ((ulong)(ushort)t.frameY << 32) | (1UL << 48);
				h = (h ^ a) * Prime;
				h = (h ^ b) * Prime;
			}
		}
		return h;
	}

	// Plan 72, 10a.11 follow-up 7d: the delta answer (layout above). The chunk hashes are the host's record of what the client holds.
	private static void ServeTilesDelta(byte[] req)
	{
		long t0 = Stopwatch.GetTimestamp();
		int x = BitConverter.ToInt32(req, 4), y = BitConverter.ToInt32(req, 8), w = BitConverter.ToInt32(req, 12), h = BitConverter.ToInt32(req, 16);
		if (w < 1 || h < 1 || w > MaxTileSide || h > MaxTileSide || (long)w * h > MaxTileRequestTiles || x < 0 || y < 0 || x % TileChunk != 0 || y % TileChunk != 0)
		{
			Die(ExitProtocol, "tile delta request " + x + "," + y + " " + w + "x" + h + " is outside the limits or not chunk aligned");
			return;
		}
		int maxX = Main.maxTilesX, maxY = Main.maxTilesY;
		int chunksY = (maxY + TileChunk - 1) / TileChunk;
		int cx0 = x / TileChunk, cy0 = y / TileChunk;
		int cx1 = Math.Min((x + w + TileChunk - 1) / TileChunk, (maxX + TileChunk - 1) / TileChunk);
		int cy1 = Math.Min((y + h + TileChunk - 1) / TileChunk, chunksY);
		var changed = new List<int[]>();
		var hashes = new List<ulong>();
		for (int cx = cx0; cx < cx1; cx++)
		{
			for (int cy = cy0; cy < cy1; cy++)
			{
				_deltaChunksSeen++;
				ulong hash = HashChunk(cx, cy, maxX, maxY);
				ulong old;
				if (_chunkHash.TryGetValue(cx * chunksY + cy, out old) && old == hash) continue;
				changed.Add(new[] { cx, cy });
				hashes.Add(hash);
			}
		}
		int body = 0;
		foreach (int[] c in changed)
		{
			int cw = Math.Min(TileChunk, maxX - c[0] * TileChunk), ch = Math.Min(TileChunk, maxY - c[1] * TileChunk);
			body += 8 + cw * ch * TileRecordBytes;
		}
		int total = TileResponseHeaderBytes + body;
		byte[] frame = new byte[4 + total];
		WriteU32(frame, 0, (uint)total);
		frame[4] = TileDeltaKind;
		frame[5] = (byte)changed.Count; frame[6] = (byte)(changed.Count >> 8); frame[7] = (byte)(changed.Count >> 16);
		WriteI32(frame, 8, x); WriteI32(frame, 12, y); WriteI32(frame, 16, w); WriteI32(frame, 20, h);
		WriteI32(frame, 24, maxX); WriteI32(frame, 28, maxY);
		int at = 4 + TileResponseHeaderBytes;
		foreach (int[] c in changed)
		{
			int cw = Math.Min(TileChunk, maxX - c[0] * TileChunk), ch = Math.Min(TileChunk, maxY - c[1] * TileChunk);
			WriteI32(frame, at, c[0]); WriteI32(frame, at + 4, c[1]);
			at += 8;
			for (int i = 0; i < cw; i++)
			{
				for (int j = 0; j < ch; j++, at += TileRecordBytes)
				{
					PackTile(frame, at, Main.tile[c[0] * TileChunk + i, c[1] * TileChunk + j]);
				}
			}
		}
		try
		{
			_stream.Write(frame, 0, frame.Length);
			_stream.Flush();
		}
		catch (Exception e)
		{
			Die(IsTimeout(e) ? ExitTimeout : ExitLost, "sending a tile delta failed: " + e.Message);
			return;
		}
		// Remembered only once the answer is out, so a failed send leaves the old hashes (the host exits then anyway).
		for (int k = 0; k < changed.Count; k++) _chunkHash[changed[k][0] * chunksY + changed[k][1]] = hashes[k];
		_deltaChunksSent += changed.Count;
		double ms = Ms(t0);
		_tileReqs++;
		_tileTiles += changed.Count * TileChunk * TileChunk;
		_tileBytes += frame.Length;
		_tileSum += ms;
		if (ms > _tileMax) _tileMax = ms;
		_tileMs.Add(ms);
	}

	private static void WriteU32(byte[] b, int o, uint v) { b[o] = (byte)v; b[o + 1] = (byte)(v >> 8); b[o + 2] = (byte)(v >> 16); b[o + 3] = (byte)(v >> 24); }
	private static void WriteI32(byte[] b, int o, int v) { WriteU32(b, o, (uint)v); }
	private static void WriteI64(byte[] b, int o, long v) { WriteU32(b, o, (uint)v); WriteU32(b, o + 4, (uint)(v >> 32)); }

	// Reads exactly n bytes (partial reads are looped). A timeout or a closed or failed client ends the host.
	private static byte[] ReadExact(int n)
	{
		byte[] buf = new byte[n];
		int at = 0;
		while (at < n)
		{
			int got;
			try
			{
				got = _stream.Read(buf, at, n - at);
			}
			catch (Exception e)
			{
				Die(IsTimeout(e) ? ExitTimeout : ExitLost,
					IsTimeout(e) ? "no up-frame from the client within " + _timeoutMs + " ms (after " + _sent + " snapshots)"
					             : "client connection failed after " + _sent + " snapshots: " + e.Message);
				return buf;
			}
			if (got <= 0)
			{
				Die(ExitLost, "client closed the transport after " + _sent + " snapshots");
				return buf;
			}
			at += got;
		}
		return buf;
	}

	private static bool IsTimeout(Exception e)
	{
		for (Exception x = e; x != null; x = x.InnerException)
		{
			SocketException se = x as SocketException;
			if (se != null && (se.SocketErrorCode == SocketError.TimedOut || se.SocketErrorCode == SocketError.WouldBlock)) return true;
		}
		return e.Message.IndexOf("timed out", StringComparison.OrdinalIgnoreCase) >= 0
			|| e.Message.IndexOf("temporarily unavailable", StringComparison.OrdinalIgnoreCase) >= 0;
	}

	// The p99 of the sim spans so far (nearest rank); 0 with none.
	private static double P99() { return P99Of(_simMs); }

	private static double P99Of(List<double> xs)
	{
		if (xs.Count == 0) return 0;
		double[] a = xs.ToArray();
		Array.Sort(a);
		int k = (int)Math.Ceiling(0.99 * a.Length) - 1;
		return a[Math.Max(0, Math.Min(a.Length - 1, k))];
	}

	// Cumulative timing so far, to stderr.
	private static void Report(string when)
	{
		if (_sent == 0) return;
		if (PlayerTiming.On && when.Length > 0 && _sent % 500 == 0) Console.Error.WriteLine(PlayerTiming.Report(_sent));
		Console.Error.WriteLine("[HOST] timing (" + when + ") ticks " + _sent
			+ ": sim tick mean " + (_simMs.Count > 0 ? _simSum / _simMs.Count : 0).ToString("F3") + " ms max " + _simMax.ToString("F3")
			+ " ms p99 " + P99().ToString("F3") + " ms (" + _simMs.Count + " spans)"
			+ "; dump build mean " + (_buildSum / _sent).ToString("F3") + " ms max " + _buildMax.ToString("F3")
			+ " ms; send mean " + (_sendSum / _sent).ToString("F3") + " ms max " + _sendMax.ToString("F3")
			+ " ms; up-frame wait mean " + (_received > 0 ? _waitSum / _received : 0).ToString("F3")
			+ " ms max " + _waitMax.ToString("F3") + " ms; gap (host, send to next tick) mean " + (_sent > 0 ? _gapSum / _sent : 0).ToString("F3") + " max " + _gapMax.ToString("F3")
			+ " ms; tile requests " + _tileReqs + " (tiles " + _tileTiles + ", bytes " + _tileBytes + ", delta chunks sent " + _deltaChunksSent + " of " + _deltaChunksSeen + ") service mean "
			+ (_tileReqs > 0 ? _tileSum / _tileReqs : 0).ToString("F3") + " ms max " + _tileMax.ToString("F3") + " ms p99 " + P99Of(_tileMs).ToString("F3") + " ms"
			+ "; GC collections gen0 " + GC.CollectionCount(0)
			+ " gen1 " + GC.CollectionCount(1) + " gen2 " + GC.CollectionCount(2));
	}

	private static void FinalReport()
	{
		if (_finalDone) return;
		_finalDone = true;
		Report("final");
		try { _tickLog?.Flush(); } catch (Exception) { }
	}

	// Ends the host: one reason line to stderr, the final timing, the sockets closed, then the process exits.
	private static void Die(int code, string reason)
	{
		Console.Error.WriteLine("[HOST] exiting (code " + code + "): " + reason);
		FinalReport();
		try { _stream?.Dispose(); } catch (Exception) { }
		try { _client?.Close(); } catch (Exception) { }
		try { _listener?.Stop(); } catch (Exception) { }
		_stream = null; _client = null; _listener = null;
		ProfileActions.FinishWorldSave();
		Environment.Exit(code);
	}
}
