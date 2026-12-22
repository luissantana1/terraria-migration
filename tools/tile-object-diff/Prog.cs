
namespace Terraria
{
	public static unsafe class Program
	{
		public static List<string> Events = new List<string>();
		public static void Log(string s) { Events.Add(s); }
		public static void Touch(int x, int y, int salt) { }
		static ulong Hash(ulong a) { a ^= a >> 33; a *= 0xff51afd7ed558ccdUL; a ^= a >> 33; a *= 0xc4ceb9fe1a85ec53UL; a ^= a >> 33; return a; }
		static int[] interesting = { 0, 1, 2, 3, 4, 5, 10, 11, 13, 14, 15, 18, 19, 20, 21, 29, 33, 34, 59, 70, 80, 85, 91, 100, 106, 137, 323, 380, 484, 488, 654, 5, 5, 19, 1, 1, 2, 2, 227 };
		static void BuildMap(int cx, int cy, ulong seed)
		{
			for (int x = cx - 8; x <= cx + 8; x++) for (int y = cy - 9; y <= cy + 9; y++) if (x >= 0 && x < 4300 && y >= 0 && y < 1300) M.tile[x, y] = null;
			for (int x = cx - 7; x <= cx + 7; x++)
				for (int y = cy - 8; y <= cy + 8; y++)
				{
					if (x < 0 || x >= 4300 || y < 0 || y >= 1300) continue;
					ulong h = Hash(seed * 1000003UL + (ulong)(x * 131 + y * 7919 + 17));
					if (h % 23 == 0) continue;
					var t = new Tile();
					t.act = (h >> 8) % 3 == 0;
					t.type = (ushort)((h >> 16) % 4 == 0 ? (int)((h >> 24) % 760) : interesting[(int)((h >> 24) % (ulong)interesting.Length)]);
					if (t.type >= 754) t.type = 3;
					t.wall = (ushort)((h >> 32) % 3 == 0 ? (int)((h >> 36) % 100) : 0);
					t.liquid = (byte)((h >> 44) % 8 == 0 ? 100 : 0);
					t.slp = (byte)((h >> 48) % 6 == 0 ? (int)((h >> 52) % 5) : 0);
					t.half = (h >> 56) % 9 == 0;
					t.frameX = (short)((int)((h >> 20) % 5) * 18 + ((h >> 60) % 2 == 0 ? 66 : 0)); t.frameY = (short)((int)((h >> 22) % 6) * 18);
					M.tile[x, y] = t;
				}
		}
		static string Snap(int cx, int cy)
		{
			var sb = new StringBuilder();
			for (int x = cx - 8; x <= cx + 8; x++) for (int y = cy - 9; y <= cy + 9; y++) { if (x < 0 || x >= 4300 || y < 0 || y >= 1300) continue; var t = M.tile[x, y]; sb.Append(t == null ? "-" : t.Dump()).Append('|'); }
			return sb.ToString();
		}
		static string PV(TileObjectPreviewData p)
		{
			if (p == null) return "null";
			var sb = new StringBuilder();
			sb.Append(p.Active).Append(',').Append(p.Type).Append(',').Append(p.Style).Append(',').Append(p.Alternate).Append(',').Append(p.Random).Append(',').Append(p.Size.X).Append('x').Append(p.Size.Y).Append(',').Append(p.Coordinates.X).Append(':').Append(p.Coordinates.Y).Append(',').Append(p.ObjectStart.X).Append(':').Append(p.ObjectStart.Y).Append('[');
			for (int i = 0; i < p.Size.X; i++) for (int j = 0; j < p.Size.Y; j++) sb.Append(p[i, j]);
			return sb.Append(']').ToString();
		}
		static void ResetPreview()
		{
			TileObjectPreviewData.placementCache = null; TileObjectPreviewData.randomCache = null; TileObject.objectPreview = new TileObjectPreviewData();
		}
		static long cases, bad, threw;
		static void Report(string what, string a, string b)
		{
			bad++;
			if (bad <= 20) Console.WriteLine("MISMATCH " + what + "\n  vanilla: " + (a.Length > 700 ? a.Substring(0, 700) : a) + "\n  native : " + (b.Length > 700 ? b.Substring(0, 700) : b));
		}
		static string RunCan(bool native, int x, int y, int ty, int style, int dir, bool oc, int? forced, int mode, ulong seed, int map, out bool thrown)
		{
			thrown = false;
			BuildMap(x, y, (ulong)map); ResetPreview(); Events.Clear(); M.rand = new UnifiedRandom(mode, seed);
			var sb = new StringBuilder();
			try
			{
				for (int rep = 0; rep < 2; rep++)
				{
					bool r; TileObject od;
					if (native) { if (!Terraria.PortDiag.TileObjectBridge.TryCanPlace(x, y, ty, style, dir, out od, oc && rep == 0 || (oc && rep == 1), forced, out r)) return "FALLBACK"; }
					else r = TileObject.CanPlace(x, y, ty, style, dir, out od, oc, forced);
					sb.Append(r).Append(" obj=").Append(od.xCoord).Append(',').Append(od.yCoord).Append(',').Append(od.type).Append(',').Append(od.style).Append(',').Append(od.alternate).Append(',').Append(od.random);
					sb.Append(" pv=").Append(PV(TileObject.objectPreview)).Append(" pc=").Append(PV(TileObjectPreviewData.placementCache)).Append(" rc=").Append(PV(TileObjectPreviewData.randomCache)).Append(" ; ");
				}
			}
			catch (Exception e) { thrown = true; return "THREW " + e.GetType().Name; }
			return sb + string.Join(";", Events) + " " + Snap(x, y) + " draws=" + string.Join(";", M.rand.Draws);
		}
		static string RunPlace(bool native, TileObject o, int net, int mode, ulong seed, int map, out bool thrown)
		{
			thrown = false;
			BuildMap(o.xCoord, o.yCoord, (ulong)map); Events.Clear(); M.rand = new UnifiedRandom(mode, seed); M.netMode = net;
			bool r;
			try
			{
				if (native) { if (!Terraria.PortDiag.TileObjectBridge.TryPlace(o, out r)) return "FALLBACK"; }
				else r = TileObject.Place(o);
			}
			catch (Exception e) { thrown = true; return "THREW " + e.GetType().Name; }
			return r + " " + string.Join(";", Events) + " " + Snap(o.xCoord, o.yCoord) + " draws=" + string.Join(";", M.rand.Draws);
		}
		static string RunRep(bool native, int x, int y, int map, out bool thrown)
		{
			thrown = false;
			BuildMap(x, Math.Max(y, 2), (ulong)map);
			bool r;
			try
			{
				if (native) { if (!Terraria.PortDiag.TileObjectBridge.TryIsTileReplaceable(x, y, out r)) return "FALLBACK"; }
				else r = WorldGen.IsTileReplaceable(x, y);
			}
			catch (Exception e) { thrown = true; return "THREW " + e.GetType().Name; }
			return r.ToString();
		}
		public static int Main(string[] args)
		{
			if (!Terraria.PortDiag.TileObjectBridge.Live) { Console.WriteLine("bridge not live"); return 2; }
			int[] modes = { 0, 1, 2, 3, 4 };
			// CanPlace
			foreach (int ty in System.Linq.Enumerable.Range(0, 754))
				foreach (int style in new[] { 0, 1, 2, 3 })
					foreach (int dir in new[] { -1, 1 })
						foreach (int map in new[] { 1, 2, 3, 4, 5, 6 })
							foreach (int mode in modes)
							{
								bool oc = (map + mode + style) % 2 == 0;
								int? forced = (map + ty) % 5 == 0 ? (int?)(ty * 3 - 7) : null;
								int px = 500 + (map % 3), py = 600 + (ty % 4);
								cases++;
								string a = RunCan(false, px, py, ty, style, dir, oc, forced, mode, (ulong)(ty * 31 + style + mode), map, out bool vt);
								string b = RunCan(true, px, py, ty, style, dir, oc, forced, mode, (ulong)(ty * 31 + style + mode), map, out bool nt);
								if (vt) { threw++; continue; }
								if (a != b) Report("CanPlace x=" + px + " y=" + py + " ty=" + ty + " style=" + style + " dir=" + dir + " oc=" + oc + " forced=" + forced + " mode=" + mode + " map=" + map, a, b);
							}
			Console.WriteLine("CanPlace done: cases " + cases + " bad " + bad + " vanilla-threw " + threw);
			// CanPlace near the borders and with negative style
			foreach (var pos in new[] { (0, 0), (3, 600), (6, 600), (4194, 600), (4198, 600), (500, 3), (500, 7), (500, 1194), (500, 1198), (-1, 50), (500, -1) })
				foreach (int ty in System.Linq.Enumerable.Range(0, 754))
				{
					cases++;
					string a = RunCan(false, pos.Item1, pos.Item2, ty, 0, 1, false, null, 2, (ulong)ty, 7, out bool vt);
					string b = RunCan(true, pos.Item1, pos.Item2, ty, 0, 1, false, null, 2, (ulong)ty, 7, out bool nt);
					if (vt) { threw++; continue; }
					if (a != b) Report("CanPlace border " + pos + " ty=" + ty, a, b);
				}
			{
				cases++;
				string a = RunCan(false, 500, 600, 1, -1, 1, false, null, 2, 1, 1, out bool vt);
				if (!vt) Console.WriteLine("negative style: vanilla did not throw: " + a);
				string b = RunCan(true, 500, 600, 1, -1, 1, false, null, 2, 1, 1, out bool nt);
				Console.WriteLine("negative style: vanilla " + (vt ? "threw" : "ok") + ", native " + (nt ? "threw" : (b.StartsWith("False") ? "false" : b.Substring(0, Math.Min(30, b.Length)))));
			}
			// Place
			foreach (int ty in System.Linq.Enumerable.Range(0, 754))
				foreach (int style in new[] { 0, 1, 3 })
					foreach (int alt in new[] { 0, 1, 2 })
						foreach (int random in new[] { -1, 0, 2 })
							foreach (int map in new[] { 1, 2, 3 })
							{
								var o = new TileObject { xCoord = 500 + map, yCoord = 600, type = ty, style = style, alternate = alt, random = random };
								int net = (ty + map) % 3; int mode = (ty + style + alt) % 5;
								cases++;
								string a = RunPlace(false, o, net, mode, (ulong)ty, map, out bool vt);
								string b = RunPlace(true, o, net, mode, (ulong)ty, map, out bool nt);
								if (vt) { threw++; continue; }
								if (a != b) Report("Place ty=" + ty + " style=" + style + " alt=" + alt + " random=" + random + " map=" + map + " net=" + net, a, b);
							}
			foreach (var pos in new[] { (0, 0), (1, 1), (4198, 1198), (-2, 5), (500, -3) })
				foreach (int ty in System.Linq.Enumerable.Range(0, 754))
				{
					var o = new TileObject { xCoord = pos.Item1, yCoord = pos.Item2, type = ty, style = 0, alternate = 1, random = 0 };
					cases++;
					string a = RunPlace(false, o, 0, 2, 1, 2, out bool vt);
					string b = RunPlace(true, o, 0, 2, 1, 2, out bool nt);
					if (vt) { threw++; continue; }
					if (a != b) Report("Place border " + pos + " ty=" + ty, a, b);
				}
			Console.WriteLine("Place done: cases " + cases + " bad " + bad + " vanilla-threw " + threw);
			// IsTileReplaceable
			foreach (int map in System.Linq.Enumerable.Range(1, 400))
				foreach (int dy in new[] { 0, 1, 2, -1 })
				{
					int x = 500 + (map % 5), y = 600 + dy;
					cases++;
					string a = RunRep(false, x, y, map, out bool vt);
					string b = RunRep(true, x, y, map, out bool nt);
					if (vt) { threw++; continue; }
					if (a != b) Report("IsTileReplaceable map=" + map + " dy=" + dy, a, b);
				}
			Console.WriteLine("DONE cases " + cases + " mismatches " + bad + " (vanilla threw: " + threw + ")");
			return bad == 0 ? 0 : 1;
		}
	}
}
