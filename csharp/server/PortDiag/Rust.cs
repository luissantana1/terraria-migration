// The C# side of the migration bridge. Every replaced function will be called from here.
//
// Boundary rules, from RUST_MIGRATION_GUIDE.md:
//   - blittable arguments and pointers only; never a managed object. `Tile` is a class, so Rust
//     never receives one -- C# copies the fields it needs into a native buffer first.
//   - batch calls: one per chunk or per frame, never one per tile or per entity.
//   - every exported Rust function wraps its body in catch_unwind; a panic across the C boundary
//     would abort the process.
//   - Rust never calls back into C#.
//
// Mono finds the library through a dllmap in `TerrariaServer.exe.config`, which is the idiomatic
// hook here (`FNA.dll.config` and `monoconfig` are the working examples). It is NOT placed in
// `runtime/lib64`, which is a symlink into the live Steam install and must never be written to.
using System;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

public static class Rust
{
	/// The ABI the C# side expects. Must match `trs_abi_version()`. Bump both together whenever an
	/// exported signature changes, so a stale .so beside a fresh host fails loudly instead of
	/// corrupting state quietly.
	private const int ExpectedAbi = 1;

	private static int _state = -1;

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_abi_version();

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_add(int a, int b);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern double trs_calc_damage_npcs_take(int damage, int defense);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern double trs_calc_damage_players_take(int damage, int defense, int difficulty);

	private static StreamWriter _shadow;

	private static long _calls;

	private static long _mismatches;

	/// Shadow counters, exposed so the Oracle sweep can report its own share of them.
	public static long Calls => _calls;

	public static long Mismatches => _mismatches;

	/// Shadow mode for `Main.CalculateDamageNPCsTake`.
	///
	/// Both versions run on every call and the **C# result is what the game uses**; the Rust result
	/// is only compared. That is the guide's Step 3 discipline, and it means a wrong port cannot
	/// affect the recorded state -- a mismatch is reported, not suffered.
	///
	///   SHADOW_OUT=&lt;path&gt;   log inputs and both outputs for every mismatch, and a summary at exit
	///   RUST_LIVE=1         use the Rust result for gameplay instead (only after a clean shadow run)
	///
	/// Comparison is **exact**. Both sides do the same two operations in the same order on the same
	/// f64 values, so anything other than bit equality is a real difference, not rounding.
	public static double CalculateDamageNPCsTake(int damage, int defense, double csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		double rust = trs_calc_damage_npcs_take(damage, defense);
		if (!rust.Equals(csharp))
		{
			_mismatches++;
			Shadow("MISMATCH CalculateDamageNPCsTake damage=" + damage + " defense=" + defense + " csharp=" + csharp.ToString("R", CultureInfo.InvariantCulture) + " rust=" + rust.ToString("R", CultureInfo.InvariantCulture));
		}
		return (Environment.GetEnvironmentVariable("RUST_LIVE") == "1") ? rust : csharp;
	}

	/// Shadow mode for `Main.CalculateDamagePlayersTake`. Same discipline as the NPC version: the
	/// C# result is what the game uses unless `RUST_LIVE=1`, and comparison is exact.
	///
	/// `difficulty` is 0 classic, 1 expert, 2 master, computed by the caller from `masterMode` and
	/// `expertMode`, so Rust never has to read `Main` state.
	public static double CalculateDamagePlayersTake(int damage, int defense, int difficulty, double csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		double rust = trs_calc_damage_players_take(damage, defense, difficulty);
		if (!rust.Equals(csharp))
		{
			_mismatches++;
			Shadow("MISMATCH CalculateDamagePlayersTake damage=" + damage + " defense=" + defense + " difficulty=" + difficulty + " csharp=" + csharp.ToString("R", CultureInfo.InvariantCulture) + " rust=" + rust.ToString("R", CultureInfo.InvariantCulture));
		}
		return (Environment.GetEnvironmentVariable("RUST_LIVE") == "1") ? rust : csharp;
	}

	private static void Shadow(string line)
	{
		if (_shadow == null)
		{
			string path = Environment.GetEnvironmentVariable("SHADOW_OUT");
			if (string.IsNullOrEmpty(path))
			{
				return;
			}
			try
			{
				_shadow = new StreamWriter(path, append: false) { AutoFlush = true };
			}
			catch (Exception)
			{
				return;
			}
		}
		// Only the first 20 mismatches are logged in full, as the guide's artifact format asks.
		if (_mismatches <= 20L)
		{
			_shadow.WriteLine(line);
		}
	}

	/// Called at the end of a recorded run. A shadow pass with zero calls proves nothing, so the
	/// call count is reported as prominently as the mismatch count.
	public static void ReportShadow()
	{
		string summary = "[RUST] shadow: " + _calls + " calls, " + _mismatches + " mismatches" + ((Environment.GetEnvironmentVariable("RUST_LIVE") == "1") ? " (RUST LIVE)" : " (C# live)");
		Console.WriteLine(summary);
		if (_shadow != null)
		{
			_shadow.WriteLine(summary);
			_shadow.Flush();
		}
		else
		{
			string path = Environment.GetEnvironmentVariable("SHADOW_OUT");
			if (!string.IsNullOrEmpty(path))
			{
				try
				{
					File.WriteAllText(path, summary + "\n");
				}
				catch (Exception)
				{
				}
			}
		}
	}

	/// True once the library has loaded and its ABI has been checked. Safe to call every tick.
	///
	/// Deliberately lazy and failure-tolerant: if the library is missing the host keeps running on
	/// its C# path, because a migration host that will not boot without Rust cannot be used to
	/// compare against C#.
	public static bool Available()
	{
		if (_state != -1)
		{
			return _state == 1;
		}
		_state = 0;
		try
		{
			int abi = trs_abi_version();
			if (abi != ExpectedAbi)
			{
				Console.WriteLine("[RUST] ABI mismatch: library reports " + abi + ", host expects " + ExpectedAbi + " -- staying on the C# path");
				return false;
			}
			// Step 2's smoke test: prove a value survives the round trip under Mono, which a
			// host-side `cargo test` does not show.
			int got = trs_add(2, 3);
			if (got != 5)
			{
				Console.WriteLine("[RUST] smoke test failed: trs_add(2, 3) returned " + got + " -- staying on the C# path");
				return false;
			}
			_state = 1;
			Console.WriteLine("[RUST] bridge up: abi " + abi + ", trs_add(2, 3) = " + got);
			return true;
		}
		catch (Exception e)
		{
			Console.WriteLine("[RUST] unavailable, staying on the C# path: " + e.GetType().Name + ": " + e.Message);
			return false;
		}
	}
}
