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

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_npc_knockback(float velX, float velY, float knockback, float resist, int crit, int damage, int lifeMax, int expert, int noGravity, int onFire2, int hitDirection, int npcType, out float outX, out float outY);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern float trs_damage_var_scale(float dmg, int k);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_damage_var_round(float num);

	private static StreamWriter _shadow;

	/// Set by the first ReportShadow call, so the process-exit hook cannot print the summary twice.
	/// `Environment.Exit` runs ProcessExit handlers, so the oracle's own clean exit path -- which
	/// calls ReportShadow explicitly and then exits -- would otherwise report again on the way out.
	private static bool _reported;

	private static bool _exitHooked;

	private static long _calls;

	private static long _mismatches;

	private static long _callsNpcTake;

	private static long _callsPlayersTake;

	private static long _callsKnockback;

	private static long _callsDamageVarScale;

	private static long _callsDamageVarRound;

	private static long _gateChecks;

	private static long _gateMismatches;

	public static long GateChecks => _gateChecks;

	public static long GateMismatches => _gateMismatches;

	/// Shadow counters, exposed so the Oracle sweep can report its own share of them.
	public static long Calls => _calls;

	public static long Mismatches => _mismatches;

	public static long DamageVarScaleCalls => _callsDamageVarScale;

	public static long DamageVarRoundCalls => _callsDamageVarRound;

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
		_callsNpcTake++;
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
		_callsPlayersTake++;
		double rust = trs_calc_damage_players_take(damage, defense, difficulty);
		if (!rust.Equals(csharp))
		{
			_mismatches++;
			Shadow("MISMATCH CalculateDamagePlayersTake damage=" + damage + " defense=" + defense + " difficulty=" + difficulty + " csharp=" + csharp.ToString("R", CultureInfo.InvariantCulture) + " rust=" + rust.ToString("R", CultureInfo.InvariantCulture));
		}
		return (Environment.GetEnvironmentVariable("RUST_LIVE") == "1") ? rust : csharp;
	}

	/// Shadow mode for the knockback block in `NPC.StrikeNPC_Inner` (NPC.cs, the block that begins
	/// `if (knockBack > 0f && knockBackResist > 0f)`, method at NPC.cs:82228).
	///
	/// The block stays in C# and writes `velocity` as before. The Rust port takes the velocity as it
	/// was before the block, plus every input the block reads, and its result is compared to the
	/// C# result **exactly** on both components. A status other than 1 is a mismatch too, because
	/// the call only happens inside the block's gate, so Rust must agree the gate is open.
	///
	/// `velX`/`velY` arrive holding the C# result and leave holding whichever the game uses.
	///
	///   SHADOW_TRACE=1      log every call's inputs and both results, not just mismatches. Used to
	///                       measure which branches the activity schedule actually reaches.
	public static void NpcKnockback(float velX0, float velY0, float knockback, float resist, bool crit, int damage, int lifeMax, bool expert, bool noGravity, bool onFire2, int hitDirection, int npcType, ref float velX, ref float velY)
	{
		if (!Available())
		{
			return;
		}
		_calls++;
		_callsKnockback++;
		int status = trs_npc_knockback(velX0, velY0, knockback, resist, crit ? 1 : 0, damage, lifeMax, expert ? 1 : 0, noGravity ? 1 : 0, onFire2 ? 1 : 0, hitDirection, npcType, out float rustX, out float rustY);
		string inputs = " vel0=(" + F(velX0) + "," + F(velY0) + ") knockback=" + F(knockback) + " resist=" + F(resist) + " crit=" + crit + " damage=" + damage + " lifeMax=" + lifeMax + " expert=" + expert + " noGravity=" + noGravity + " onFire2=" + onFire2 + " hitDirection=" + hitDirection + " type=" + npcType;
		bool mismatch = status != 1 || !rustX.Equals(velX) || !rustY.Equals(velY);
		if (mismatch)
		{
			_mismatches++;
			Shadow("MISMATCH NpcKnockback" + inputs + " csharp=(" + F(velX) + "," + F(velY) + ") rust=(" + F(rustX) + "," + F(rustY) + ") status=" + status);
		}
		if (Environment.GetEnvironmentVariable("SHADOW_TRACE") == "1")
		{
			Shadow("CALL NpcKnockback" + inputs + " csharp=(" + F(velX) + "," + F(velY) + ") rust=(" + F(rustX) + "," + F(rustY) + ") status=" + status, always: true);
		}
		if (status == 1 && Environment.GetEnvironmentVariable("RUST_LIVE") == "1")
		{
			velX = rustX;
			velY = rustY;
		}
	}

	/// The gate in front of the knockback block, asked on its own (plans/03). `NpcKnockback` is only
	/// called from inside the gate, so a wrong gate in the Rust port would otherwise go unseen: the
	/// sweep would never send it a closed gate. This asks for the status alone, with fixed dummy
	/// arguments, and compares it with the C# gate's answer.
	public static void KnockbackGate(float knockback, float resist, bool gateOpen)
	{
		if (!Available())
		{
			return;
		}
		_gateChecks++;
		int status = trs_npc_knockback(0f, 0f, knockback, resist, 0, 12, 60, 0, 0, 0, 1, 1, out float unusedX, out float unusedY);
		if (status != (gateOpen ? 1 : 0))
		{
			_gateMismatches++;
			Shadow("MISMATCH KnockbackGate knockback=" + F(knockback) + " resist=" + F(resist) + " gateOpen=" + gateOpen + " status=" + status);
		}
	}

	/// Shadow mode for the scaling step of `Main.DamageVar` (Main.cs:67617). `csharp` is
	/// `Main.DamageVarScaleCSharp(dmg, k)`, computed by the caller. The roll `k` was drawn in C#, and
	/// nothing here draws. Comparison is exact.
	public static float DamageVarScale(float dmg, int k, float csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		_callsDamageVarScale++;
		float rust = trs_damage_var_scale(dmg, k);
		if (!rust.Equals(csharp))
		{
			_mismatches++;
			Shadow("MISMATCH DamageVarScale dmg=" + F(dmg) + " k=" + k + " csharp=" + F(csharp) + " rust=" + F(rust));
		}
		return (Environment.GetEnvironmentVariable("RUST_LIVE") == "1") ? rust : csharp;
	}

	/// Shadow mode for the final rounding of `Main.DamageVar`. `csharp` is `Main.DamageVarRoundCSharp(num)`.
	/// Exact comparison of the int results. Ties are where the two rounding functions differ, so a
	/// sweep over ties is what exercises this.
	public static int DamageVarRound(float num, int csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		_callsDamageVarRound++;
		int rust = trs_damage_var_round(num);
		if (rust != csharp)
		{
			_mismatches++;
			Shadow("MISMATCH DamageVarRound num=" + F(num) + " csharp=" + csharp + " rust=" + rust);
		}
		return (Environment.GetEnvironmentVariable("RUST_LIVE") == "1") ? rust : csharp;
	}

	private static string F(float v)
	{
		return v.ToString("R", CultureInfo.InvariantCulture);
	}

	private static void Shadow(string line, bool always = false)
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
		if (always || _mismatches <= 20L)
		{
			_shadow.WriteLine(line);
		}
	}

	/// Called at the end of a recorded run. A shadow pass with zero calls proves nothing, so the
	/// call count is reported as prominently as the mismatch count.
	public static void ReportShadow()
	{
		if (_reported)
		{
			return;
		}
		_reported = true;
		string summary = "[RUST] shadow: " + _calls + " calls, " + _mismatches + " mismatches" + ((Environment.GetEnvironmentVariable("RUST_LIVE") == "1") ? " (RUST LIVE)" : " (C# live)");
		Console.WriteLine(summary);
		// Per function, so each replacement's in-situ count is visible on its own. A shadow total cannot
		// show which function a change in the count came from.
		string perFunction = "[RUST] per function: npc_damage=" + _callsNpcTake + " players_damage=" + _callsPlayersTake + " knockback=" + _callsKnockback + " damage_var_scale=" + _callsDamageVarScale + " damage_var_round=" + _callsDamageVarRound;
		Console.WriteLine(perFunction);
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

	/// Register `ReportShadow` on `AppDomain.CurrentDomain.ProcessExit`, once.
	///
	/// ProcessExit runs on a normal return from Main and on `Environment.Exit`, which covers both
	/// the oracle's scripted exit and a window closed by hand. It does not run on a SIGKILL or an
	/// abort, so a run stopped with `kill -9` still reports nothing -- that is the documented limit.
	/// Anything thrown in here is swallowed: a diagnostic must never be able to change how the
	/// process exits.
	private static void HookProcessExit()
	{
		if (_exitHooked)
		{
			return;
		}
		_exitHooked = true;
		try
		{
			AppDomain.CurrentDomain.ProcessExit += delegate
			{
				try
				{
					ReportShadow();
				}
				catch (Exception)
				{
				}
			};
		}
		catch (Exception e)
		{
			Console.WriteLine("[RUST] could not hook ProcessExit, a window-closed session will not report its counts: " + e.GetType().Name);
		}
	}

	/// True once the library has loaded and its ABI has been checked. Safe to call every tick.
	///
	/// Deliberately lazy and failure-tolerant: if the library is missing the host keeps running on
	/// its C# path, because a migration host that will not boot without Rust cannot be used to
	/// compare against C#.
	///
	/// The first call also hooks `ReportShadow` to process exit. `Oracle.Tick` calls it on the
	/// recorded run's clean exit, when `ORACLE_TICKS` is satisfied -- but a person closing the
	/// window never reaches that path, so a human-played session printed no call counts at all and
	/// its totals had to be inferred from an empty shadow file (LOG.md, "Validated by playing it").
	/// The hook is registered here rather than in either Oracle, because this is the one file both
	/// arms share, and it is registered whether or not the bridge came up: "bridge down, 0 calls"
	/// is a report worth having, and silence reads the same as a clean run.
	public static bool Available()
	{
		if (_state != -1)
		{
			return _state == 1;
		}
		HookProcessExit();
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
