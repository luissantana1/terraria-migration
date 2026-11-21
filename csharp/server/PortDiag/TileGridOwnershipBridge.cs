using System;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

[StructLayout(LayoutKind.Sequential, Pack = 1)]
internal struct NativeTileRecord
{
	public ushort Type;
	public ushort Wall;
	public byte Liquid;
	public ushort SHeader;
	public byte BHeader;
	public byte BHeader2;
	public byte BHeader3;
	public short FrameX;
	public short FrameY;
	public byte Present;
	public byte Reserved;
}

[StructLayout(LayoutKind.Sequential, Pack = 1)]
internal struct NativeTileChange
{
	public int Index;
	public NativeTileRecord Record;
}

internal static unsafe class TileGridOwnershipBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_bind_alias(int index, int canonical);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_unbind_alias(int index);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_native_write(int index, ref NativeTileRecord record);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_drain_changes(NativeTileChange* output, int capacity, out int count);

	private const int OutputFull = 2;
	private static long _reads, _hostWrites, _rustWrites, _aliasBinds, _aliasUnbinds, _drains, _mismatches;
	private static string _first;

	internal static void RecordCoverage(long reads, long hostWrites) { _reads += reads; _hostWrites += hostWrites; }
	private static void Fail(string detail)
	{
		_mismatches++;
		if (_first == null)
		{
			_first = detail;
			Console.Error.WriteLine("[TILE-GRID-OWNER] MISMATCH " + detail);
		}
	}
	internal static void BindAlias(int index, int canonical)
	{
		int status = trs_tile_grid_bind_alias(index, canonical);
		_aliasBinds++;
		if (status != 0) throw new InvalidOperationException("native tile alias bind failed: status=" + status + " index=" + index + " canonical=" + canonical);
	}
	internal static void UnbindAlias(int index)
	{
		int status = trs_tile_grid_unbind_alias(index);
		_aliasUnbinds++;
		if (status != 0) throw new InvalidOperationException("native tile alias unbind failed: status=" + status + " index=" + index);
	}
	internal static void NativeWrite(int index, NativeTileRecord record)
	{
		int status = trs_tile_grid_native_write(index, ref record);
		_rustWrites++;
		if (status != 0) throw new InvalidOperationException("native tile write failed: status=" + status + " index=" + index);
	}
	internal static void Drain()
	{
		if (!TileGridBridge.On) return;
		NativeTileChange* small = stackalloc NativeTileChange[64];
		int status = trs_tile_grid_drain_changes(small, 64, out int count);
		NativeTileChange[] large = null;
		if (status == OutputFull)
		{
			large = new NativeTileChange[count];
			fixed (NativeTileChange* output = large)
				status = trs_tile_grid_drain_changes(output, count, out count);
		}
		if (status != 0)
		{
			Fail("drain status=" + status + " required=" + count);
			return;
		}
		_drains++;
		for (int i = 0; i < count; i++)
			TileGridBridge.ImportNativeChange(large == null ? small[i] : large[i]);
	}
	internal static void VerifyRecord(int index, NativeTileRecord expected)
	{
		NativeTileRecord actual = TileGridBridge.ReadRecord(index, false);
		if (!actual.Equals(expected)) Fail("record index=" + index);
	}
	internal static void Report()
	{
		if (TileGridBridge.On)
			Console.WriteLine("[TILE-GRID-OWNER] reads=" + _reads + " hostWrites=" + _hostWrites + " rustWrites=" + _rustWrites + " aliasBind=" + _aliasBinds + " aliasUnbind=" + _aliasUnbinds + " drains=" + _drains + " mismatches=" + _mismatches + (_first == null ? "" : " first=\"" + _first + "\""));
	}
	internal static long Reads => _reads;
	internal static long HostWrites => _hostWrites;
	internal static long RustWrites => _rustWrites;
	internal static long AliasBinds => _aliasBinds;
	internal static long AliasUnbinds => _aliasUnbinds;
	internal static long Drains => _drains;
	internal static long Mismatches => _mismatches;
}
