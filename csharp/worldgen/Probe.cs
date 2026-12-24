// Plan 74, 15-2: calls single methods of the original game with made-up arguments, for the check of translated methods that no native pass uses yet.
// One extra pass "probe NAME.." per line of calls.txt (written by the translator); it runs after the world is finished, with the flags of generation
// still on. Every call leaves one line in trace_NNN.txt. The native side is rust/crates/trs_worldgen/src/probe.rs: the same rules, line by line.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.Utilities;
using Terraria.WorldBuilding;

namespace Terraria.PortDiag
{
	sealed class Probe : GenPass
	{
		readonly int _index;
		readonly string _method;
		readonly string[] _names, _types;
		readonly MethodInfo _call;
		readonly string _file;

		public static List<Probe> All(string list, string dir)
		{
			return File.ReadAllLines(list).Where(l => l != "").Select((l, i) => new Probe(i, l.Split('\t'), dir)).ToList();
		}

		Probe(int index, string[] line, string dir) : base("probe " + index + " " + line[0], 1.0)
		{
			_index = index;
			_method = line[0];
			_names = line.Skip(1).Select(p => p.Split(':')[0]).ToArray();
			_types = line.Skip(1).Select(p => p.Split(':')[1]).ToArray();
			_file = Path.Combine(dir, "trace_" + (index + 1).ToString("000") + ".txt");
			_call = typeof(WorldGen).GetMethods(BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic).Single(m => m.Name == _method && m.GetParameters().Select(p => p.ParameterType.Name).SequenceEqual(_types));
		}

		static bool Solid(Tile t) { return t.active() && Terraria.Main.tileSolid[t.type]; }

		protected override void ApplyPass(GenerationProgress progress, Terraria.IO.GameConfiguration configuration)
		{
			var r = new UnifiedRandom(_index + 1);
			int width = Terraria.Main.maxTilesX, height = Terraria.Main.maxTilesY;
			bool place = _method.StartsWith("Place");
			int calls = _method == "TileFrame" || _method == "SquareTileFrame" || _method == "KillTile" || _method == "PlaceTile" || _method == "PlaceObject" ? 3000 : 200;
			var trace = new StringBuilder();
			for (int n = 0; n < calls; n++)
			{
				int x = r.Next(60, width - 60), y = r.Next(60, height - 60), mode = r.Next(4);
				if (!place && r.Next(2) == 0) mode = 3;
				if (mode == 1) while (y < height - 60 && !Solid(Terraria.Main.tile[x, y + 1])) y++;
				if (mode == 2) while (y > 60 && !Solid(Terraria.Main.tile[x, y - 1])) y--;
				if (mode == 3)
					for (int k = 0; k < 3000 && !(Terraria.Main.tile[x, y].active() && Terraria.Main.tileFrameImportant[Terraria.Main.tile[x, y].type]); k++)
						if (++y >= height - 60) { y = 60; x = x + 1 < width - 60 ? x + 1 : 60; }
				if (r.Next(2) == 0)
				{
					int dx = r.Next(-2, 3), dy = r.Next(-2, 3);
					Terraria.Main.tile[x + dx, y + dy].active(false);
				}
				Tile at = Terraria.Main.tile[x, y];
				// A tile set over a part of a larger object keeps that part's frame, and some checks then call each other without end.
				if (place && Terraria.Main.tileFrameImportant[at.type]) { at.active(false); at.frameX = 0; at.frameY = 0; }
				var ints = new int[_types.Length];
				for (int k = 0; k < ints.Length; k++) ints[k] = Argument(r, _names[k], _types[k], place, x, y, at.type);
				var args = _types.Select((t, k) => Convert(t, ints[k], at, x, y)).ToArray();
				string result;
				try
				{
					object v = _call.Invoke(null, args);
					result = Number(v).ToString();
					for (int k = 0; k < args.Length; k++) if (_types[k].EndsWith("&")) result += " " + Number(args[k]);
				}
				catch (TargetInvocationException) { result = "exception"; }
				trace.Append(n).Append(' ').Append(x).Append(',').Append(y).Append(" (").Append(string.Join(",", ints)).Append(") = ").Append(result)
					.Append(" rand ").Append(WorldGen.genRand.Next()).Append(" area ").Append(Area(x, y, width, height).ToString("X8")).Append('\n');
			}
			File.WriteAllText(_file, trace.ToString());
		}

		static int Argument(UnifiedRandom r, string name, string type, bool place, int x, int y, int tile)
		{
			if (type.EndsWith("&") || type == "Tile" || type == "Point" || type == "TileColorCache") return 0;
			if (type == "Boolean") return r.Next(2);
			switch (name)
			{
				case "i": case "x": case "X": case "X2": case "sx": case "startX": case "spawnX": return x;
				case "j": case "y": case "Y": case "Y2": case "sy": case "superY": case "startY": case "spawnY": return y;
				case "endX": return x + r.Next(6);
				case "endY": return y + r.Next(6);
				case "type": case "Type": case "targetType": return place || name == "targetType" ? r.Next(Terraria.Main.tileFrameImportant.Length) : tile;
				case "wallType": return r.Next(Terraria.Main.wallDungeon.Length);
				case "direction": return r.Next(-1, 2);
				case "slope": case "w": case "h": return r.Next(5);
				case "plr": case "random": case "ignoreType": return -1;
				case "alternate": return r.Next(3);
				case "mode": return r.Next(6);
				case "anchor": return r.Next(256);
				case "context": return r.Next(4);
				case "grass": return 2;
				case "dirt": return 0;
				case "frameXinc": case "frameYinc": return 18;
				case "pileStyle": return r.Next(60);
				case "pileSize": return r.Next(2);
				case "rangeToCheck": return 5;
			}
			return r.Next(12);
		}

		static object Convert(string type, int v, Tile at, int x, int y)
		{
			switch (type)
			{
				case "Boolean": return v != 0;
				case "Byte": return unchecked((byte)v);
				case "Int16": return unchecked((short)v);
				case "UInt16": return unchecked((ushort)v);
				case "Int32": return v;
				case "Tile": return at;
				case "Point": return new Point(x, y);
				case "TileColorCache": return default(TileColorCache);
				case "AnchorType": return (Terraria.Enums.AnchorType)v;
				case "SpecialKillTileContext": return (WorldGen.SpecialKillTileContext)v;
				case "Boolean&": return false;
				case "Int32&": return 0;
			}
			throw new Exception("an argument of type " + type);
		}

		static int Number(object v)
		{
			if (v == null) return 0;
			if (v is bool) return (bool)v ? 1 : 0;
			if (v is Point) return unchecked(((Point)v).X * 31 + ((Point)v).Y);
			return System.Convert.ToInt32(v);
		}

		// FNV over the 31 x 31 tiles around the place.
		static uint Area(int x, int y, int width, int height)
		{
			uint h = 2166136261;
			unchecked
			{
				for (int i = Math.Max(0, x - 15); i <= Math.Min(width - 1, x + 15); i++)
					for (int j = Math.Max(0, y - 15); j <= Math.Min(height - 1, y + 15); j++)
					{
						Tile t = Terraria.Main.tile[i, j];
						foreach (int v in new int[] { t.type, t.wall, t.sTileHeader, t.frameX, t.frameY, t.liquid, t.bTileHeader, t.bTileHeader2, t.bTileHeader3 }) h = (h ^ (uint)v) * 16777619;
					}
			}
			return h;
		}
	}
}
