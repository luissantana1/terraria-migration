using System;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

// Step 5 write-through shadow. C# Tile objects remain authoritative; Rust owns a stable packed
// mirror. Nothing reads this buffer for gameplay until the per-tick equality gate is clean.
public static unsafe class TileGridBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_layout(int* offsets, int cap);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_allocate(int width, int height, int recordSize, out IntPtr records);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_hash_region(int x, int y, int width, int height, out ulong hash);

	private static int _on = -1;
	private static NativeTileRecord* _records;
	private static int _width;
	private static int _height;
	private static long _comparisons;
	private static long _mismatches;
	private static string _firstMismatch;

	public static bool On
	{
		get
		{
			if (_on == -1)
			{
				_on = PortDiagEnv.TileGridShadow || PortDiagEnv.TileGridLive || PortDiagEnv.Get("SOLID_COLLISION_SHADOW") == "1" || PortDiagEnv.Get("EMPTY_TILE_SHADOW") == "1" || PortDiagEnv.Get("WORLD_POINT_SOLID_SHADOW") == "1" || PortDiagEnv.Get("WORLDGEN_SOLID_TILE_SHADOW") == "1" || PortDiagEnv.Get("CAN_HIT_SHADOW") == "1" || PortDiagEnv.Get("LINE_SIGHT_SHADOW") == "1" || PortDiagEnv.Get("LIQUID_CONTACT_SHADOW") == "1" || PortDiagEnv.Get("WATER_COLLISION_SHADOW") == "1" || PortDiagEnv.Get("MOVEMENT_COLLISION_SHADOW") == "1" || PortDiagEnv.Get("COLLISION_SEARCH_SHADOW") == "1" || PortDiagEnv.Get("ANY_ADVANCED_COLLISION_SHADOW") == "1" || PortDiagEnv.Get("COLLISION_COMPLETE_SHADOW") == "1" || PortDiagEnv.ProjectileShadow || PortDiagEnv.ProjectileLive || PortDiagEnv.NpcLive || PortDiagEnv.PlayerLive || PortDiagEnv.RustLive ? 1 : 0;
			}
			return _on == 1;
		}
	}
	internal static bool Live => PortDiagEnv.TileGridLive || PortDiagEnv.RustLive;

	// Used by the mechanical rewrite for every assignment into any Tile[,]. Only Main.tile is
	// bound; temporary/snapshot arrays retain ordinary array semantics.
	public static Tile Assign(Tile[,] array, int x, int y, Tile value)
	{
		Tile old = array[x, y];
		if (!On || !object.ReferenceEquals(array, Main.tile))
		{
			array[x, y] = value;
			return value;
		}
		Ensure();
		int index = checked(x * _height + y);
		if (!object.ReferenceEquals(old, value))
		{
			if (old != null)
			{
				old.__TileGridUnbind(index);
			}
			array[x, y] = value;
			if (value != null)
			{
				value.__TileGridBind(index);
			}
			else
			{
				_records[index] = default;
			}
		}
		else if (value != null && !Live)
		{
			// Re-assigning the same handle to its slot. With the live grid the native record is already current (bound setters write
			// it, 10b-3a) and the managed backing is not kept, so copying the backing would undo the latest writes.
			WriteAt(value, index);
		}
		return value;
	}

	/// The live record of a bound tile, in place (no copy: a tile property reads one field of it).
	internal static ref NativeTileRecord At(int index)
	{
		if (_records == null) Ensure();
		return ref _records[index];
	}

	internal static NativeTileRecord ReadRecord(int index, bool count = true)
	{
		Ensure();
		return _records[index];
	}

	internal static void WriteAt(Tile tile, int index)
	{
		if (!On || _records == null)
		{
			return;
		}
		_records[index] = tile.__TileGridExportBacking();
	}

	// Plan 72, 10b-3a (rewriter mode tile-grid-native-write): a bound Tile's setter writes only its own field into the native record
	// (field order as tile-grid-owner: type, wall, liquid, sTileHeader, bTileHeader, bTileHeader2, bTileHeader3, frameX, frameY).
	internal static void SetField(int index, int field, int value)
	{
		Ensure();
		NativeTileRecord* r = _records + index;
		switch (field)
		{
			case 0: r->Type = (ushort)value; break;
			case 1: r->Wall = (ushort)value; break;
			case 2: r->Liquid = (byte)value; break;
			case 3: r->SHeader = (ushort)value; break;
			case 4: r->BHeader = (byte)value; break;
			case 5: r->BHeader2 = (byte)value; break;
			case 6: r->BHeader3 = (byte)value; break;
			case 7: r->FrameX = (short)value; break;
			case 8: r->FrameY = (short)value; break;
		}
	}

	// P23-LAB-004: a guard restore writes a Tile's managed fields by reflection, which skips the setters that publish to the
	// native record. This republishes the restored backing values through the same export a game write uses.
	internal static void Resync(Tile[,] array, int x, int y)
	{
		Tile tile = array[x, y];
		if (!On || tile == null || !object.ReferenceEquals(array, Main.tile))
		{
			return;
		}
		Ensure();
		WriteAt(tile, checked(x * _height + y));
	}

	internal static void BindAlias(int index, int canonical)
	{
		if (On) TileGridOwnershipBridge.BindAlias(index, canonical);
	}

	internal static void UnbindAlias(int index)
	{
		if (On) TileGridOwnershipBridge.UnbindAlias(index);
	}

	internal static void ImportNativeChange(NativeTileChange change)
	{
		int x = change.Index / _height, y = change.Index % _height;
		Tile current = Main.tile[x, y];
		if (change.Record.Present == 0)
		{
			if (current != null)
			{
				current.__TileGridDetachFromNative(change.Index);
				Main.tile[x, y] = null;
			}
			return;
		}
		if (current == null)
		{
			current = new Tile();
			Main.tile[x, y] = current;
			current.__TileGridBindFromNative(change.Index, change.Record);
		}
		else current.__TileGridImport(change.Record);
	}

	internal static void NativeWriteForTest(int index, NativeTileRecord record)
	{
		Ensure();
		TileGridOwnershipBridge.NativeWrite(index, record);
	}

	internal static void DrainNativeChanges() => TileGridOwnershipBridge.Drain();

	internal static NativeTileRecord RecordFromTile(Tile tile)
	{
		return new NativeTileRecord
		{
			Type = tile.type,
			Wall = tile.wall,
			Liquid = tile.liquid,
			SHeader = tile.sTileHeader,
			BHeader = tile.bTileHeader,
			BHeader2 = tile.bTileHeader2,
			BHeader3 = tile.bTileHeader3,
			FrameX = tile.frameX,
			FrameY = tile.frameY,
			Present = 1,
			Reserved = 0
		};
	}

	internal static void ClearAt(int index)
	{
		if (On && _records != null)
		{
			_records[index] = default;
		}
	}

	private static void Ensure()
	{
		if (_records != null)
		{
			return;
		}
		ValidateLayout();
		_width = Main.tile.GetLength(0);
		_height = Main.tile.GetLength(1);
		int status = trs_tile_grid_allocate(_width, _height, sizeof(NativeTileRecord), out IntPtr records);
		if (status != 0 || records == IntPtr.Zero)
		{
			throw new InvalidOperationException("Rust tile-grid allocation failed: status=" + status + " dimensions=" + _width + "x" + _height);
		}
		_records = (NativeTileRecord*)records;
		for (int x = 0; x < _width; x++) for (int y = 0; y < _height; y++)
		{
			Tile tile = Main.tile[x, y];
			if (tile != null) tile.__TileGridBind(x * _height + y);
		}
		Console.WriteLine("[TILE-GRID] native tile store allocated " + _width + "x" + _height + " records (" + ((long)_width * _height * sizeof(NativeTileRecord)) + " bytes), live=" + Live);
	}

	internal static void EnsureForReader()
	{
		if (On) Ensure();
	}

	private static void ValidateLayout()
	{
		int* offsets = stackalloc int[9];
		int size = trs_tile_layout(offsets, 9);
		int[] expected = { 0, 2, 4, 5, 7, 8, 9, 10, 12 };
		if (size != 14 || sizeof(NativeTileRecord) != 16)
		{
			throw new InvalidOperationException("Tile layout size mismatch: Rust data=" + size + " C# record=" + sizeof(NativeTileRecord));
		}
		for (int i = 0; i < expected.Length; i++)
		{
			if (offsets[i] != expected[i])
			{
				throw new InvalidOperationException("Tile layout offset mismatch at field " + i + ": Rust=" + offsets[i] + " expected=" + expected[i]);
			}
		}
		string[] fields = { "_type", "_wall", "_liquid", "_sTileHeader", "_bTileHeader", "_bTileHeader2", "_bTileHeader3", "_frameX", "_frameY" };
		for (int i = 0; i < fields.Length; i++)
		{
			int actual = Marshal.OffsetOf(typeof(Tile), fields[i]).ToInt32();
			if (actual != expected[i])
			{
				throw new InvalidOperationException("C# Tile backing-field offset mismatch for " + fields[i] + ": " + actual + " expected=" + expected[i]);
			}
		}
	}

	public static void CompareRegion(int x, int y, int width, int height, long tick)
	{
		if (!On)
		{
			return;
		}
		Ensure();
		DrainNativeChanges();
		if (x < 0 || y < 0 || width < 0 || height < 0 || x + width > Main.maxTilesX || y + height > Main.maxTilesY)
		{
			throw new ArgumentOutOfRangeException("tile-grid oracle region");
		}
		ulong csharp = HashCSharp(x, y, width, height);
		int status = trs_tile_grid_hash_region(x, y, width, height, out ulong rust);
		_comparisons++;
		if (status != 0 || csharp != rust)
		{
			_mismatches++;
			if (_firstMismatch == null)
			{
				_firstMismatch = DescribeFirstDifference(x, y, width, height, tick, status, csharp, rust);
				Console.Error.WriteLine("[TILE-GRID] " + _firstMismatch);
			}
		}
	}

	private static ulong HashCSharp(int x, int y, int width, int height)
	{
		ulong hash = 14695981039346656037UL;
		for (int xx = x; xx < x + width; xx++)
		{
			for (int yy = y; yy < y + height; yy++)
			{
				Tile tile = Main.tile[xx, yy];
				if (tile == null)
				{
					for (int i = 0; i < 16; i++) HashByte(ref hash, 0);
					continue;
				}
				NativeTileRecord backing = Live ? RecordFromTile(tile) : tile.__TileGridExportBacking(); // the managed view: the properties when live (10b-3a: the backing is not kept), else the backing
				HashU16(ref hash, backing.Type);
				HashU16(ref hash, backing.Wall);
				HashByte(ref hash, backing.Liquid);
				HashU16(ref hash, backing.SHeader);
				HashByte(ref hash, backing.BHeader);
				HashByte(ref hash, backing.BHeader2);
				HashByte(ref hash, backing.BHeader3);
				HashU16(ref hash, unchecked((ushort)backing.FrameX));
				HashU16(ref hash, unchecked((ushort)backing.FrameY));
				HashByte(ref hash, 1);
				HashByte(ref hash, 0);
			}
		}
		return hash;
	}

	public static void SelfTest(int x, int y)
	{
		if (!On)
		{
			return;
		}
		Ensure();
		Tile original = Main.tile[x, y];
		long before = _mismatches;
		try
		{
			Tile probe = new Tile();
			Assign(Main.tile, x, y, probe);
			probe.type = 543;
			probe.wall = 321;
			probe.liquid = 234;
			probe.sTileHeader = 0xA55A;
			probe.bTileHeader = 0x96;
			probe.bTileHeader2 = 0x69;
			probe.bTileHeader3 = 0x3C;
			probe.frameX = -1234;
			probe.frameY = 2345;
			CompareRegion(x, y, 1, 1, -1);
			if (_mismatches != before)
			{
				throw new InvalidOperationException("tile-grid known-value write-through self-test failed");
			}
		}
		finally
		{
			Assign(Main.tile, x, y, original);
		}
		CompareRegion(x, y, 1, 1, -2);
		if (_mismatches != before)
		{
			throw new InvalidOperationException("tile-grid restoration self-test failed");
		}
		Console.WriteLine("[TILE-GRID] known-value setter and restoration self-test passed");
	}


	private static void HashU16(ref ulong hash, ushort value)
	{
		HashByte(ref hash, (byte)value);
		HashByte(ref hash, (byte)(value >> 8));
	}

	private static void HashByte(ref ulong hash, byte value)
	{
		hash ^= value;
		hash *= 1099511628211UL;
	}

	private static string DescribeFirstDifference(int x, int y, int width, int height, long tick, int status, ulong csharp, ulong rust)
	{
		for (int xx = x; xx < x + width; xx++)
		{
			for (int yy = y; yy < y + height; yy++)
			{
				int index = xx * _height + yy;
		NativeTileRecord native = _records[index];
				Tile tile = Main.tile[xx, yy];
				NativeTileRecord backing = tile == null ? default : Live ? RecordFromTile(tile) : tile.__TileGridExportBacking();
				bool same = tile == null
					? native.Present == 0 && native.Type == 0 && native.Wall == 0 && native.Liquid == 0 && native.SHeader == 0 && native.BHeader == 0 && native.BHeader2 == 0 && native.BHeader3 == 0 && native.FrameX == 0 && native.FrameY == 0
					: native.Present == 1 && native.Type == backing.Type && native.Wall == backing.Wall && native.Liquid == backing.Liquid && native.SHeader == backing.SHeader && native.BHeader == backing.BHeader && native.BHeader2 == backing.BHeader2 && native.BHeader3 == backing.BHeader3 && native.FrameX == backing.FrameX && native.FrameY == backing.FrameY;
				if (!same)
				{
					string cs = tile == null ? "null" : backing.Type + "," + backing.Wall + "," + backing.Liquid + "," + backing.SHeader + "," + backing.BHeader + "," + backing.BHeader2 + "," + backing.BHeader3 + "," + backing.FrameX + "," + backing.FrameY;
					string rs = native.Present + ":" + native.Type + "," + native.Wall + "," + native.Liquid + "," + native.SHeader + "," + native.BHeader + "," + native.BHeader2 + "," + native.BHeader3 + "," + native.FrameX + "," + native.FrameY;
					return "MISMATCH tick=" + tick + " tile=(" + xx + "," + yy + ") csharp=" + cs + " rust=" + rs + " csharp_hash=0x" + csharp.ToString("x16") + " rust_hash=0x" + rust.ToString("x16") + " status=" + status;
				}
			}
		}
		return "MISMATCH tick=" + tick + " hashes differ without a decoded record difference csharp_hash=0x" + csharp.ToString("x16") + " rust_hash=0x" + rust.ToString("x16") + " status=" + status;
	}

	public static void Report()
	{
		if (On)
		{
			Console.WriteLine("[TILE-GRID] summary comparisons=" + _comparisons + " mismatches=" + _mismatches + (_firstMismatch == null ? "" : " first=\"" + _firstMismatch + "\""));
			SolidCollisionBridge.Report();
			SolidTilesBridge.Report();
			EmptyTileBridge.Report();
			WorldPointSolidBridge.Report();
			WorldGenSolidTileBridge.Report();
			CanHitBridge.Report();
			LineSightBridge.Report();
			LiquidContactBridge.Report();
			WaterCollisionBridge.Report();
			MovementCollisionBridge.Report();
			CollisionSearchBridge.Report();
			AnyAdvancedCollisionBridge.Report();
			CollisionRemainderBridge.Report();
			CollisionEntityBridge.Report();
			CollisionEffectsBridge.Report();
			TileGridOwnershipBridge.Report();
		}
	}

	public static long Comparisons => _comparisons;
	public static long Mismatches => _mismatches;
}
