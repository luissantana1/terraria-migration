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
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static class Rust
{
	/// The ABI the C# side expects. Must match `trs_abi_version()`. Bump both together whenever an
	/// exported signature changes, so a stale .so beside a fresh host fails loudly instead of
	/// corrupting state quietly.
	private const int ExpectedAbi = 39;

	private static int _state = -1;

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_abi_version();

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_item_registry_set_count(int count);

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
	private static extern int trs_aabb_vs_aabb(float p1x, float p1y, float d1x, float d1y, float p2x, float p2y, float d2x, float d2y);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_line_collision2(int gate, float objPx, float objPy, float objDx, float objDy, float lsX, float lsY, float leX, float leY);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_dist_from_seg(float px, float py, float q0x, float q0y, float q1x, float q1y, float eps, out double outDist);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_point_on_line(float px, float py, float a1x, float a1y, float a2x, float a2y, float eps);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_find_overlap(float rp1, float rp2, out int outCount, out float outA, out float outB);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_line_width_collision(float objPx, float objPy, float objDx, float objDy, float lsX, float lsY, float leX, float leY, float lineWidth, float cpIn, out float outCp);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_damage_var_round(float num);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_pick_chain(int ty, int pp, int gw, int noFail, int dungeon, int cloud, int rope, int infected, int below, int underworld, int outer, int f137Gate, int f137In, int walkZero);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_pick_gate(int num, int canKill, int gw);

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

	private static long _callsAabb;

	private static long _callsLineWidth;

	private static long _callsLineCollision2;

	private static long _callsDfs, _callsPol, _callsFop;

	private static long _callsPickChain, _callsPickGate;

	/// Calls to the swing_damage wrappers: GetPickaxeDamage's chain (Player.cs, PickChain) and the gate (PickGate).
	public static long PickChainCalls => _callsPickChain;
	public static long PickGateCalls => _callsPickGate;

	/// Calls to the unit 6 wrappers: DistFromSeg, PointOnLine and FindOverlapPoints (Collision.cs:122, :136, :169).
	public static long DfsCalls => _callsDfs;
	public static long PolCalls => _callsPol;
	public static long FopCalls => _callsFop;

	/// Calls to the unit 4 wrapper (Collision.CheckAABBvLineCollision2, Collision.cs:265).
	public static long LineCollision2Calls => _callsLineCollision2;

	/// Calls to the line-width collision wrapper (Collision.CheckAABBvLineCollision, Collision.cs:276).
	public static long LineWidthCalls => _callsLineWidth;

	/// Branch hit counters for the C# body of the line-width overload (Collision.cs, unit 5). Index = branch number,
	/// as in LOG.md "Tier 0 integration, unit 5". Counted in memory; read by the sweep.
	private static readonly long[] _hits = new long[90];

	/// Counts one hit of a branch of the C# body. Counting only; it never changes a result.
	public static void Hit(int branch)
	{
		_hits[branch]++;
	}

	/// The number of times branch `branch` has been counted so far.
	public static long HitCount(int branch) => _hits[branch];

	/// Calls to the AABB overlap wrapper (Collision.CheckAABBvAABBCollision, Collision.cs:186).
	public static long AabbCalls => _callsAabb;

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
		return (PortDiagEnv.RustLive) ? rust : csharp;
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
		return (PortDiagEnv.RustLive) ? rust : csharp;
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
		if (PortDiagEnv.Get("SHADOW_TRACE") == "1")
		{
			Shadow("CALL NpcKnockback" + inputs + " csharp=(" + F(velX) + "," + F(velY) + ") rust=(" + F(rustX) + "," + F(rustY) + ") status=" + status, always: true);
		}
		if (status == 1 && PortDiagEnv.RustLive)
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

	/// Shadow mode for `Collision.CheckAABBvAABBCollision` (Collision.cs:186). `csharp` is the C# result, computed by
	/// the caller from the same four strict comparisons. Comparison is exact on the boolean.
	///
	/// **Arithmetic only.** On this oracle the function is reached 0 times in a 600-tick run (LOG.md, plans/07), so a
	/// live run is a wiring regression guard and not evidence for this unit.
	public static bool CheckAABBvAABBCollision(Vector2 position1, Vector2 dimensions1, Vector2 position2, Vector2 dimensions2, bool csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		_callsAabb++;
		bool rust = trs_aabb_vs_aabb(position1.X, position1.Y, dimensions1.X, dimensions1.Y, position2.X, position2.Y, dimensions2.X, dimensions2.Y) != 0;
		if (rust != csharp)
		{
			_mismatches++;
			Shadow("MISMATCH CheckAABBvAABBCollision p1=(" + F(position1.X) + "," + F(position1.Y) + ") d1=(" + F(dimensions1.X) + "," + F(dimensions1.Y) + ") p2=(" + F(position2.X) + "," + F(position2.Y) + ") d2=(" + F(dimensions2.X) + "," + F(dimensions2.Y) + ") csharp=" + csharp + " rust=" + rust);
		}
		return (PortDiagEnv.RustLive) ? rust : csharp;
	}

	/// Shadow mode for `Collision.DistFromSeg` (Collision.cs:122, unit 6). `csharp` is the C# distance for a non-degenerate
	/// segment. Compared by bits. A degenerate segment is handled by DistFromSegDegenerate, since the C# throws there.
	///
	/// **Arithmetic only.** Portal-gun only on this oracle (plans/07, LOG.md).
	public static double DistFromSeg(Vector2 p, Vector2 q0, Vector2 q1, float eps, double csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		_callsDfs++;
		int status = trs_dist_from_seg(p.X, p.Y, q0.X, q0.Y, q1.X, q1.Y, eps, out double rust);
		bool same = status == 1 && BitConverter.DoubleToInt64Bits(rust) == BitConverter.DoubleToInt64Bits(csharp);
		if (!same)
		{
			_mismatches++;
			Shadow("MISMATCH DistFromSeg p=(" + F(p.X) + "," + F(p.Y) + ") q0=(" + F(q0.X) + "," + F(q0.Y) + ") q1=(" + F(q1.X) + "," + F(q1.Y) + ") csharp=" + csharp.ToString("R", CultureInfo.InvariantCulture) + " rust=" + rust.ToString("R", CultureInfo.InvariantCulture) + " status=" + status);
		}
		return (PortDiagEnv.RustLive) ? rust : csharp;
	}

	/// The degenerate case of DistFromSeg: the C# throws, and Rust must report the same status (2).
	public static void DistFromSegDegenerate(Vector2 p, Vector2 q0, Vector2 q1, float eps)
	{
		if (!Available())
		{
			return;
		}
		_calls++;
		_callsDfs++;
		int status = trs_dist_from_seg(p.X, p.Y, q0.X, q0.Y, q1.X, q1.Y, eps, out double _);
		if (status != 2)
		{
			_mismatches++;
			Shadow("MISMATCH DistFromSeg degenerate: C# throws, Rust status " + status);
		}
	}

	/// Shadow mode for `Collision.PointOnLine` (Collision.cs:136). `csharp` is the C# comparison.
	public static bool PointOnLine(Vector2 p, Vector2 a1, Vector2 a2, float eps, bool csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		_callsPol++;
		int status = trs_point_on_line(p.X, p.Y, a1.X, a1.Y, a2.X, a2.Y, eps);
		bool rust = status == 1;
		if (status == 2 || rust != csharp)
		{
			_mismatches++;
			Shadow("MISMATCH PointOnLine p=(" + F(p.X) + "," + F(p.Y) + ") a1=(" + F(a1.X) + "," + F(a1.Y) + ") a2=(" + F(a2.X) + "," + F(a2.Y) + ") csharp=" + csharp + " rust=" + rust + " status=" + status);
		}
		return (PortDiagEnv.RustLive) ? rust : csharp;
	}

	/// Shadow mode for `Collision.FindOverlapPoints` (Collision.cs:169). The array is compared by its count, which is the
	/// semantic result, and then by each value's bits. Returns the live or the C# array.
	public static float[] FindOverlapPoints(float relativePoint1, float relativePoint2, float[] csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		_callsFop++;
		int status = trs_find_overlap(relativePoint1, relativePoint2, out int count, out float a, out float b);
		float[] rust = count == 0 ? new float[0] : (count == 1 ? new float[1] { a } : new float[2] { a, b });
		bool same = status == 0 && count == csharp.Length;
		for (int i = 0; same && i < csharp.Length; i++)
		{
			same = BitConverter.SingleToInt32Bits(rust[i]) == BitConverter.SingleToInt32Bits(csharp[i]);
		}
		if (!same)
		{
			_mismatches++;
			Shadow("MISMATCH FindOverlapPoints rp1=" + F(relativePoint1) + " rp1bits=" + BitConverter.SingleToInt32Bits(relativePoint1).ToString("X8") + " rp2=" + F(relativePoint2) + " rp2bits=" + BitConverter.SingleToInt32Bits(relativePoint2).ToString("X8") + " csharpCount=" + csharp.Length + " rustCount=" + count + " status=" + status + " csharpBits=" + Bits(csharp) + " rustBits=" + Bits(rust));
		}
		return (PortDiagEnv.RustLive) ? rust : csharp;
	}

	/// Shadow mode for `Collision.CheckAABBvLineCollision2` (Collision.cs:265, unit 4). The gate stays in C# and is
	/// passed in; `csharp` is the C# result. The Rust delegation to unit 5 is compared exactly on the boolean.
	///
	/// **Arithmetic only.** Reached only through the same owner-gated paths as unit 5 (plans/07, LOG.md).
	public static bool CheckAABBvLineCollision2(bool gate, Vector2 aabbPosition, Vector2 aabbDimensions, Vector2 lineStart, Vector2 lineEnd, bool csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		_callsLineCollision2++;
		bool rust = trs_line_collision2(gate ? 1 : 0, aabbPosition.X, aabbPosition.Y, aabbDimensions.X, aabbDimensions.Y, lineStart.X, lineStart.Y, lineEnd.X, lineEnd.Y) == 1;
		if (rust != csharp)
		{
			_mismatches++;
			Shadow("MISMATCH CheckAABBvLineCollision2 gate=" + gate + " csharp=" + csharp + " rust=" + rust + " aabb=(" + F(aabbPosition.X) + "," + F(aabbPosition.Y) + ") d=(" + F(aabbDimensions.X) + "," + F(aabbDimensions.Y) + ") ls=(" + F(lineStart.X) + "," + F(lineStart.Y) + ") le=(" + F(lineEnd.X) + "," + F(lineEnd.Y) + ")");
		}
		bool live = PortDiagEnv.RustLive;
		return live ? rust : csharp;
	}

	/// Shadow mode for `Collision.CheckAABBvLineCollision`, lineWidth overload (Collision.cs:276, unit 5). `csharp` and
	/// `csharpCp` are the C# result and final collision point. The Rust result and point are compared exactly, the point by
	/// its bits (so the sign of zero is compared too). The early-return path leaves the point at its input value on both sides.
	///
	/// **Arithmetic only.** Unit 5 is reached only through the `Damage_PVE` path, which is owner-gated and unreachable on
	/// this oracle (plans/07, LOG.md). The live run is a wiring regression guard, not evidence.
	public static bool CheckAABBvLineCollisionWidth(Vector2 objectPosition, Vector2 objectDimensions, Vector2 lineStart, Vector2 lineEnd, float lineWidth, float cpIn, bool csharp, float csharpCp, ref float collisionPoint)
	{
		if (!Available())
		{
			collisionPoint = csharpCp;
			return csharp;
		}
		_calls++;
		_callsLineWidth++;
		int status = trs_line_width_collision(objectPosition.X, objectPosition.Y, objectDimensions.X, objectDimensions.Y, lineStart.X, lineStart.Y, lineEnd.X, lineEnd.Y, lineWidth, cpIn, out float rustCp);
		bool rust = status == 1;
		bool sameCp = BitConverter.SingleToInt32Bits(rustCp) == BitConverter.SingleToInt32Bits(csharpCp);
		if (status < 0 || rust != csharp || !sameCp)
		{
			_mismatches++;
			Shadow("MISMATCH CheckAABBvLineCollisionWidth obj=(" + F(objectPosition.X) + "," + F(objectPosition.Y) + ") objd=(" + F(objectDimensions.X) + "," + F(objectDimensions.Y) + ") ls=(" + F(lineStart.X) + "," + F(lineStart.Y) + ") le=(" + F(lineEnd.X) + "," + F(lineEnd.Y) + ") lw=" + F(lineWidth) + " cpIn=" + F(cpIn) + " csharp=" + csharp + " rust=" + rust + " csharpCp=" + F(csharpCp) + " rustCp=" + F(rustCp) + " status=" + status);
		}
		bool live = PortDiagEnv.RustLive;
		collisionPoint = live ? rustCp : csharpCp;
		return live ? rust : csharp;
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
		return (PortDiagEnv.RustLive) ? rust : csharp;
	}

	/// Shadow mode for the chain of `Player.GetPickaxeDamage` (Player.cs, swing_damage). `csharp` is
	/// `Player.PickChainCSharp(...)` with the same arguments. Exact comparison of the int results.
	public static int PickChain(int ty, int pp, bool gw, bool noFail, bool dungeon, bool cloud, bool rope, bool infected, bool below, bool underworld, bool outer, bool f137Gate, bool f137In, bool walkZero, int csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		_callsPickChain++;
		int rust = trs_pick_chain(ty, pp, gw ? 1 : 0, noFail ? 1 : 0, dungeon ? 1 : 0, cloud ? 1 : 0, rope ? 1 : 0, infected ? 1 : 0, below ? 1 : 0, underworld ? 1 : 0, outer ? 1 : 0, f137Gate ? 1 : 0, f137In ? 1 : 0, walkZero ? 1 : 0);
		if (rust != csharp)
		{
			_mismatches++;
			Shadow("MISMATCH PickChain ty=" + ty + " pp=" + pp + " csharp=" + csharp + " rust=" + rust);
		}
		return (PortDiagEnv.RustLive) ? rust : csharp;
	}

	/// Shadow mode for the gate of `Player.PickTile_DetermineDamage` (CanKillTile, then getGoodWorld doubling). `csharp` is
	/// `Player.PickGateCSharp(num, canKill, gw)`.
	public static int PickGate(int num, bool canKill, bool gw, int csharp)
	{
		if (!Available())
		{
			return csharp;
		}
		_calls++;
		_callsPickGate++;
		int rust = trs_pick_gate(num, canKill ? 1 : 0, gw ? 1 : 0);
		if (rust != csharp)
		{
			_mismatches++;
			Shadow("MISMATCH PickGate num=" + num + " canKill=" + canKill + " gw=" + gw + " csharp=" + csharp + " rust=" + rust);
		}
		return (PortDiagEnv.RustLive) ? rust : csharp;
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
		return (PortDiagEnv.RustLive) ? rust : csharp;
	}

	private static string Bits(float[] v)
	{
		string r = "";
		foreach (float x in v) { r += BitConverter.SingleToInt32Bits(x).ToString("X8") + " "; }
		return r;
	}

	private static string F(float v)
	{
		return v.ToString("R", CultureInfo.InvariantCulture);
	}

	private static void Shadow(string line, bool always = false)
	{
		if (_shadow == null)
		{
			string path = PortDiagEnv.Get("SHADOW_OUT");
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

	internal static void RecordBridgeCall(bool mismatch, string detail)
	{
		_calls++;
		if (mismatch) _mismatches++;
		if (!string.IsNullOrEmpty(detail)) Shadow(detail);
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
		string summary = "[RUST] shadow: " + _calls + " calls, " + _mismatches + " mismatches" + ((PortDiagEnv.RustLive) ? " (RUST LIVE)" : " (C# live)");
		Console.WriteLine(summary);
		// Per function, so each replacement's in-situ count is visible on its own. A shadow total cannot
		// show which function a change in the count came from.
		string perFunction = "[RUST] per function: npc_damage=" + _callsNpcTake + " players_damage=" + _callsPlayersTake + " knockback=" + _callsKnockback + " damage_var_scale=" + _callsDamageVarScale + " damage_var_round=" + _callsDamageVarRound + " aabb=" + _callsAabb + " lineWidth=" + _callsLineWidth + " lineCollision2=" + _callsLineCollision2 + " distFromSeg=" + _callsDfs + " pointOnLine=" + _callsPol + " findOverlap=" + _callsFop + " pickChain=" + _callsPickChain + " pickGate=" + _callsPickGate;
		Console.WriteLine(perFunction);
		Console.WriteLine(UnifiedRandomBridge.Summary());
		Console.WriteLine(LiquidBridge.Summary());
		if (PortDiagEnv.NpcLive) Console.WriteLine(NpcBridge.Summary());
		if (PortDiagEnv.NpcLive) Console.WriteLine(NpcBridge.UpdateSummary());
		if (PortDiagEnv.PlayerLive) Console.WriteLine(PlayerBridge.Summary());
		NpcBridge.ReportAiCensus();
		if (_shadow != null)
		{
			_shadow.WriteLine(summary);
			_shadow.Flush();
		}
		else
		{
			string path = PortDiagEnv.Get("SHADOW_OUT");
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
			// The item registry's count is runtime data (mod-readiness rule 1): set once here, before any reader runs.
			if (trs_item_registry_set_count(Terraria.ID.ItemID.Count) != 0)
			{
				Console.WriteLine("[RUST] item registry count rejected -- staying on the C# path");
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
