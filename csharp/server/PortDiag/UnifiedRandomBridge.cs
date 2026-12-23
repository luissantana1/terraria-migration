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
public static unsafe class UnifiedRandomBridge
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
	/// The generator looked up last (nearly always Main.rand), in front of the weak table. One object, so another thread sees a whole pair.
	private sealed class Last { public UnifiedRandom Owner; public State State; }
	private static volatile Last _last;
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

	// Step 11-0: the two private fields through compiled accessors. FieldInfo.GetValue / SetValue box and check on every call, and the state is read and
	// written around every native call.
	private static readonly Func<UnifiedRandom, uint> Inext = InextField == null ? null : (Func<UnifiedRandom, uint>)Accessor(InextField, false, typeof(Func<UnifiedRandom, uint>));
	private static readonly Action<UnifiedRandom, uint> SetInext = InextField == null ? null : (Action<UnifiedRandom, uint>)Accessor(InextField, true, typeof(Action<UnifiedRandom, uint>));
	private static readonly Func<UnifiedRandom, int[]> SeedArrayOf = SeedArrayField == null ? null : (Func<UnifiedRandom, int[]>)Accessor(SeedArrayField, false, typeof(Func<UnifiedRandom, int[]>));

	/// A compiled read (or write) of one private field. (Mono's DynamicMethod has no by-reference return.)
	private static Delegate Accessor(FieldInfo field, bool write, Type type)
	{
		var m = new System.Reflection.Emit.DynamicMethod(field.Name + (write ? "_set" : "_get"), write ? typeof(void) : field.FieldType, write ? new[] { typeof(UnifiedRandom), field.FieldType } : new[] { typeof(UnifiedRandom) }, typeof(UnifiedRandom), true);
		var il = m.GetILGenerator();
		il.Emit(System.Reflection.Emit.OpCodes.Ldarg_0);
		if (write) il.Emit(System.Reflection.Emit.OpCodes.Ldarg_1);
		il.Emit(write ? System.Reflection.Emit.OpCodes.Stfld : System.Reflection.Emit.OpCodes.Ldfld, field);
		il.Emit(System.Reflection.Emit.OpCodes.Ret);
		return m.CreateDelegate(type);
	}

	/// The same around one native call, straight to and from a native copy of the 56 seeds.
	internal static bool ReadManagedState(UnifiedRandom owner, out uint inext, int* seeds)
	{
		inext = 0;
		if (owner == null || Inext == null || SeedArrayOf == null) return false;
		int[] source = SeedArrayOf(owner);
		if (source == null || source.Length != 56) return false;
		inext = Inext(owner);
		fixed (int* s = source) for (int i = 0; i < 28; i++) ((long*)seeds)[i] = ((long*)s)[i];
		return true;
	}
	internal static bool WriteManagedState(UnifiedRandom owner, uint inext, int* seeds)
	{
		if (owner == null || Inext == null || SeedArrayOf == null || inext > 55) return false;
		int[] target = SeedArrayOf(owner);
		if (target == null || target.Length != 56) return false;
		fixed (int* t = target) for (int i = 0; i < 28; i++) ((long*)t)[i] = ((long*)seeds)[i];
		SetInext(owner, inext);
		ResyncFromManaged(owner);
		return true;
	}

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
	private static bool Live => PortDiagEnv.RustLive;

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_create(int seed, out ulong handle);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_destroy(ulong handle);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_set_seed(ulong handle, int seed);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_import_state(ulong handle, uint inext, [In] int[] seedArray, int length);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_rng_export_state(ulong handle, out uint inext, [Out] int[] seedArray, int length);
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
				States.Remove(owner); _last = null;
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
		uint inext = Inext(owner);
		int[] seedArray = SeedArrayOf(owner);
		int status = seedArray == null ? -2 : trs_rng_import_state(state.Handle.Value, inext, seedArray, seedArray.Length);
		if (status != 0) Mismatch("ImportState", "inext=" + inext + " length=" + (seedArray == null ? -1 : seedArray.Length), status);
	}

	// NPC module (plans/56, N28-002): the native NPC pump draws from its own copy of Main.rand's state. These read and
	// write the managed state (inext, SeedArray) around a native call; a write re-imports the state into the shadow
	// handle too, so the shadow comparison stays in step. ExportShadowToManaged is the reverse direction of
	// ResyncFromManaged (trs_rng_export_state).
	internal static bool ReadManagedState(UnifiedRandom owner, out uint inext, int[] seedArray)
	{
		inext = 0;
		if (owner == null || InextField == null || SeedArrayField == null || seedArray == null || seedArray.Length != 56) return false;
		int[] source = SeedArrayOf(owner);
		if (source == null || source.Length != 56) return false;
		inext = Inext(owner);
		Array.Copy(source, seedArray, 56);
		return true;
	}
	internal static bool WriteManagedState(UnifiedRandom owner, uint inext, int[] seedArray)
	{
		if (owner == null || InextField == null || SeedArrayField == null || seedArray == null || seedArray.Length != 56 || inext > 55) return false;
		int[] target = SeedArrayOf(owner);
		if (target == null || target.Length != 56) return false;
		Array.Copy(seedArray, target, 56);
		SetInext(owner, inext);
		ResyncFromManaged(owner);
		return true;
	}
	internal static bool ExportShadowToManaged(UnifiedRandom owner)
	{
		if (owner == null || !Rust.Available() || InextField == null || SeedArrayField == null) return false;
		State state = Get(owner, 0);
		if (state == null) return false;
		int[] seedArray = new int[56];
		if (trs_rng_export_state(state.Handle.Value, out uint inext, seedArray, seedArray.Length) != 0) return false;
		int[] target = SeedArrayOf(owner);
		if (target == null || target.Length != 56) return false;
		Array.Copy(seedArray, target, 56);
		SetInext(owner, inext);
		return true;
	}

	public static int Peek(UnifiedRandom owner, int csharp) => IntCall(owner, 0, 0, 0, csharp);
	public static int Next(UnifiedRandom owner, int csharp) => IntCall(owner, 1, 0, 0, csharp);
	public static int NextMax(UnifiedRandom owner, int max, int csharp) => IntCall(owner, 2, max, 0, csharp);
	public static int NextRange(UnifiedRandom owner, int min, int max, int csharp) => IntCall(owner, 3, min, max, csharp);

	public static double NextDouble(UnifiedRandom owner, double csharp)
	{
		if (IsUntracked(owner)) return csharp;
		State state = Get(owner, 0);
		if (state == null) return csharp;
		_calls++;
		int status = trs_rng_next_double(state.Handle.Value, out double rust);
		if (status != 0 || BitConverter.DoubleToInt64Bits(rust) != BitConverter.DoubleToInt64Bits(csharp))
			Mismatch("NextDouble", "csharp=" + csharp.ToString("R") + " rust=" + rust.ToString("R"), status);
		if (Taping) Tape("double", BitConverter.DoubleToInt64Bits(status == 0 && Live ? rust : csharp).ToString("X16"));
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
		if (Taping) Tape("bytes", Convert.ToBase64String(csharp));
	}

	private static readonly string[] IntOps = { "Peek", "Next", "Next(max)", "Next(min,max)" };

	private static int IntCall(UnifiedRandom owner, int op, int a, int b, int csharp)
	{
		if (IsUntracked(owner)) return csharp;
		State state = Get(owner, 0);
		if (state == null) return csharp;
		_calls++;
		ulong h = state.Handle.Value;
		int rust;
		int status = op == 0 ? trs_rng_peek(h, out rust) : op == 1 ? trs_rng_next(h, out rust) : op == 2 ? trs_rng_next_max(h, a, out rust) : trs_rng_next_range(h, a, b, out rust);
		if (status != 0 || rust != csharp) Mismatch(IntOps[op], (op == 2 ? "max=" + a : op == 3 ? "min=" + a + " max=" + b : "") + " csharp=" + csharp + " rust=" + rust, status);
		int result = status == 0 && Live ? rust : csharp;
		_capturedInts?.Add(result);
		if (Taping) Tape(IntOps[op], result.ToString());
		return result;
	}

	private static State Get(UnifiedRandom owner, int seed)
	{
		if (!Rust.Available()) return null;
		Last last = _last;
		if (last != null && ReferenceEquals(last.Owner, owner)) return last.State;
		if (States.TryGetValue(owner, out State state)) { _last = new Last { Owner = owner, State = state }; return state; }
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

	/// Whether a tape is written or replayed: the draws build their tape line only then.
	private static readonly bool Taping = !string.IsNullOrEmpty(PortDiagEnv.Get("RNG_TAPE_RECORD")) || !string.IsNullOrEmpty(PortDiagEnv.Get("RNG_TAPE_REPLAY"));

	private static void Tape(string operation, string value)
	{
		lock (Gate)
		{
			if (!_tapeInitialized)
			{
				_tapeInitialized = true;
				string record = PortDiagEnv.Get("RNG_TAPE_RECORD");
				string replay = PortDiagEnv.Get("RNG_TAPE_REPLAY");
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
