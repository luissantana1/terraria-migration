using System;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.IO;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Win32.SafeHandles;
using Terraria.Utilities;

namespace Terraria.PortDiag;

/// Keeps an independent native RNG beside every managed UnifiedRandom. The managed stream is
/// authoritative unless RUST_LIVE=1; both streams are advanced on every successful operation.
public static class UnifiedRandomBridge
{
	private sealed class RngHandle : SafeHandleZeroOrMinusOneIsInvalid
	{
		public RngHandle(ulong value) : base(true) => SetHandle(new IntPtr(unchecked((long)value)));
		public ulong Value => unchecked((ulong)handle.ToInt64());
		protected override bool ReleaseHandle() => trs_rng_destroy(Value) == 0;
	}

	private sealed class State
	{
		public readonly RngHandle Handle;
		public State(ulong handle) => Handle = new RngHandle(handle);
	}

	private static readonly ConditionalWeakTable<UnifiedRandom, State> States = new ConditionalWeakTable<UnifiedRandom, State>();
	private static readonly object Gate = new object();
	private static long _calls;
	private static long _mismatches;
	private static bool _firstMismatchReported;
	private static bool _tapeInitialized;
	private static StreamWriter _tapeWriter;
	private static StreamReader _tapeReader;
	[ThreadStatic] private static List<int> _capturedInts;
	[ThreadStatic] private static int _untrackedDepth;
	[ThreadStatic] private static UnifiedRandom _untrackedOwner;
	[ThreadStatic] private static int _suppressedDepth;
	private static readonly FieldInfo InextField = typeof(UnifiedRandom).GetField("inext", BindingFlags.Instance | BindingFlags.NonPublic);
	private static readonly FieldInfo SeedArrayField = typeof(UnifiedRandom).GetField("SeedArray", BindingFlags.Instance | BindingFlags.NonPublic);

	public static long Calls => _calls;
	public static long Mismatches => _mismatches;
	internal static void BeginIntCapture()
	{
		if (_capturedInts != null) throw new InvalidOperationException("nested RNG integer capture");
		_capturedInts = new List<int>();
	}
	internal static int[] EndIntCapture()
	{
		if (_capturedInts == null) throw new InvalidOperationException("RNG integer capture is not active");
		int[] result = _capturedInts.ToArray();
		_capturedInts = null;
		return result;
	}
	internal static void BeginUntracked(UnifiedRandom owner)
	{
		if(owner==null)throw new ArgumentNullException(nameof(owner));
		if(_untrackedDepth!=0&&!ReferenceEquals(_untrackedOwner,owner))throw new InvalidOperationException("nested RNG untracked scopes must use the same owner");
		_untrackedOwner=owner;_untrackedDepth++;
	}
	internal static void EndUntracked() { if (_untrackedDepth <= 0) throw new InvalidOperationException("RNG untracked scope is not active"); if(--_untrackedDepth==0)_untrackedOwner=null; }
	internal static void BeginSuppressed() { _suppressedDepth++; }
	internal static void EndSuppressed() { if(_suppressedDepth<=0)throw new InvalidOperationException("RNG suppressed scope is not active");_suppressedDepth--; }
	private static bool IsUntracked(UnifiedRandom owner) => _suppressedDepth!=0||_untrackedDepth!=0&&ReferenceEquals(_untrackedOwner,owner);
	private static bool Live => Environment.GetEnvironmentVariable("RUST_LIVE") == "1";

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_create(int seed, out ulong handle);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_destroy(ulong handle);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_set_seed(ulong handle, int seed);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_import_state(ulong handle, uint inext, [In] int[] seedArray, int length);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_peek(ulong handle, out int value);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_next(ulong handle, out int value);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_next_max(ulong handle, int max, out int value);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_next_range(ulong handle, int min, int max, out int value);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_next_double(ulong handle, out double value);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_next_bytes(ulong handle, [Out] byte[] bytes, int length);

	public static void Register(UnifiedRandom owner, int seed)
	{
		if (!Rust.Available()) return;
		lock (Gate)
		{
			if (States.TryGetValue(owner, out State old))
			{
				States.Remove(owner);
				old.Handle.Dispose();
			}
			if (trs_rng_create(seed, out ulong handle) == 0) { States.Add(owner, new State(handle)); Tape("create", seed.ToString()); }
			else Mismatch("create", "seed=" + seed, -1);
		}
	}

	public static void SetSeed(UnifiedRandom owner, int seed)
	{
		State state = Get(owner, seed);
		if (state == null) return;
		_calls++;
		int status = trs_rng_set_seed(state.Handle.Value, seed);
		if (status != 0) Mismatch("SetSeed", "seed=" + seed, status);
		Tape("seed", seed.ToString());
	}

	internal static void ResyncFromManaged(UnifiedRandom owner)
	{
		if (owner == null || !Rust.Available() || InextField == null || SeedArrayField == null) return;
		State state = Get(owner, 0);
		if (state == null) return;
		uint inext = Convert.ToUInt32(InextField.GetValue(owner));
		int[] seedArray = (int[])SeedArrayField.GetValue(owner);
		int status = seedArray == null ? -2 : trs_rng_import_state(state.Handle.Value, inext, seedArray, seedArray.Length);
		if (status != 0) Mismatch("ImportState", "inext=" + inext + " length=" + (seedArray == null ? -1 : seedArray.Length), status);
	}

	public static int Peek(UnifiedRandom owner, int csharp) => IntCall(owner, "Peek", "", csharp, (ulong h, out int value) => trs_rng_peek(h, out value));
	public static int Next(UnifiedRandom owner, int csharp) => IntCall(owner, "Next", "", csharp, (ulong h, out int value) => trs_rng_next(h, out value));
	public static int NextMax(UnifiedRandom owner, int max, int csharp) => IntCall(owner, "Next(max)", "max=" + max, csharp, (ulong h, out int value) => trs_rng_next_max(h, max, out value));
	public static int NextRange(UnifiedRandom owner, int min, int max, int csharp) => IntCall(owner, "Next(min,max)", "min=" + min + " max=" + max, csharp, (ulong h, out int value) => trs_rng_next_range(h, min, max, out value));

	public static double NextDouble(UnifiedRandom owner, double csharp)
	{
		if (IsUntracked(owner)) return csharp;
		State state = Get(owner, 0);
		if (state == null) return csharp;
		_calls++;
		int status = trs_rng_next_double(state.Handle.Value, out double rust);
		if (status != 0 || BitConverter.DoubleToInt64Bits(rust) != BitConverter.DoubleToInt64Bits(csharp))
			Mismatch("NextDouble", "csharp=" + csharp.ToString("R") + " rust=" + rust.ToString("R"), status);
		Tape("double", BitConverter.DoubleToInt64Bits(status == 0 && Live ? rust : csharp).ToString("X16"));
		return status == 0 && Live ? rust : csharp;
	}

	public static void NextBytes(UnifiedRandom owner, byte[] csharp)
	{
		if (IsUntracked(owner)) return;
		State state = Get(owner, 0);
		if (state == null) return;
		_calls++;
		byte[] rust = new byte[csharp.Length];
		int status = trs_rng_next_bytes(state.Handle.Value, rust, rust.Length);
		int mismatchAt = status == 0 ? FirstDifference(csharp, rust) : 0;
		if (status != 0 || mismatchAt >= 0) Mismatch("NextBytes", "length=" + csharp.Length + " first=" + mismatchAt, status);
		if (status == 0 && Live) Buffer.BlockCopy(rust, 0, csharp, 0, rust.Length);
		Tape("bytes", Convert.ToBase64String(csharp));
	}

	private delegate int NativeIntCall(ulong handle, out int value);

	private static int IntCall(UnifiedRandom owner, string operation, string inputs, int csharp, NativeIntCall call)
	{
		if (IsUntracked(owner)) return csharp;
		State state = Get(owner, 0);
		if (state == null) return csharp;
		_calls++;
		int status = call(state.Handle.Value, out int rust);
		if (status != 0 || rust != csharp) Mismatch(operation, inputs + " csharp=" + csharp + " rust=" + rust, status);
		int result = status == 0 && Live ? rust : csharp;
		_capturedInts?.Add(result);
		Tape(operation, result.ToString());
		return result;
	}

	private static State Get(UnifiedRandom owner, int seed)
	{
		if (!Rust.Available()) return null;
		if (States.TryGetValue(owner, out State state)) return state;
		Register(owner, seed);
		States.TryGetValue(owner, out state);
		return state;
	}

	private static int FirstDifference(byte[] a, byte[] b)
	{
		for (int i = 0; i < a.Length; i++) if (a[i] != b[i]) return i;
		return -1;
	}

	private static void Mismatch(string operation, string details, int status)
	{
		_mismatches++;
		string line = "MISMATCH UnifiedRandom." + operation + " " + details + " status=" + status;
		Rust.RecordBridgeCall(true, _firstMismatchReported ? null : line);
		_firstMismatchReported = true;
	}

	private static void Tape(string operation, string value)
	{
		lock (Gate)
		{
			if (!_tapeInitialized)
			{
				_tapeInitialized = true;
				string record = Environment.GetEnvironmentVariable("RNG_TAPE_RECORD");
				string replay = Environment.GetEnvironmentVariable("RNG_TAPE_REPLAY");
				if (!string.IsNullOrEmpty(record) && !string.IsNullOrEmpty(replay)) throw new InvalidOperationException("RNG_TAPE_RECORD and RNG_TAPE_REPLAY are mutually exclusive");
				if (!string.IsNullOrEmpty(record)) _tapeWriter = new StreamWriter(record, false) { AutoFlush = true };
				if (!string.IsNullOrEmpty(replay)) _tapeReader = new StreamReader(replay);
			}
			string line = operation + "\t" + value;
			if (_tapeWriter != null) _tapeWriter.WriteLine(line);
			if (_tapeReader != null)
			{
				string expected = _tapeReader.ReadLine();
				if (expected != line) Mismatch("Tape", "expected=" + (expected ?? "<eof>") + " actual=" + line, -3);
			}
		}
	}

	internal static string Summary() => "[RUST] unified_random: " + _calls + " calls, " + _mismatches + " mismatches";
}
