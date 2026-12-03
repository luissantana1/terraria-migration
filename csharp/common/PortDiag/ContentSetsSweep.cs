using System;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

// Platform step 0b (plans/62, §10 rule 1): CONTENT_SETS_SWEEP=1 compares every set of the generated
// rust/crates/terraria_rs/src/content_sets.rs (tools/gen-content-sets.py) with the managed array of the same name
// (`NPCID.Sets.CountsAsCritter`, `ArmorIDs.Wing.Sets.AlwaysAnimated`, `Main.tileRope`, ...), id by id over the managed
// array's length. Read-only; prints `[CONTENT-SETS] sweep: ...`.
internal static unsafe class ContentSetsSweep
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_content_set_count();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_content_set_name(int k, out IntPtr ptr, out int len);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_content_set_value(int k, int id, out int value);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_content_launcher_projectile(int launcher, int ammo);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_content_launcher_counts(int* counts);

	internal static void Run()
	{
		int sets = 0, values = 0, mismatches = 0;
		var first = new List<string>();
		var bySet = new SortedDictionary<string, int>();
		int count = trs_content_set_count();
		for (int k = 0; k < count; k++)
		{
			if (trs_content_set_name(k, out IntPtr ptr, out int len) != 0) { mismatches++; continue; }
			string name = Marshal.PtrToStringUTF8(ptr, len);
			Array array = Managed(name);
			sets++;
			if (array == null) { mismatches++; if (first.Count < 8) first.Add(name + ": no managed array"); continue; }
			for (int id = 0; id < array.Length; id++)
			{
				object v = array.GetValue(id);
				int managed = v is bool b ? (b ? 1 : 0) : Convert.ToInt32(v);
				values++;
				if (trs_content_set_value(k, id, out int native) != 0 || native != managed)
				{
					mismatches++;
					bySet[name] = bySet.TryGetValue(name, out int n) ? n + 1 : 1;
					if (first.Count < 8) first.Add(name + "[" + id + "] managed " + managed + " native " + native);
				}
			}
		}
		// AmmoID.Sets.SpecificLauncherAmmoProjectileMatches: every managed (launcher, ammo) pair, and the sizes.
		int pairs = 0;
		foreach (var launcher in Terraria.ID.AmmoID.Sets.SpecificLauncherAmmoProjectileMatches)
			foreach (var kv in launcher.Value)
			{
				pairs++;
				values++;
				int native = trs_content_launcher_projectile(launcher.Key, kv.Key);
				if (native != kv.Value) { mismatches++; if (first.Count < 8) first.Add("launcher " + launcher.Key + " ammo " + kv.Key + " managed " + kv.Value + " native " + native); }
			}
		int* counts = stackalloc int[2];
		trs_content_launcher_counts(counts);
		if (counts[0] != Terraria.ID.AmmoID.Sets.SpecificLauncherAmmoProjectileMatches.Count || counts[1] != pairs) { mismatches++; first.Add("launcher table size native " + counts[0] + "/" + counts[1]); }
		Console.WriteLine("[CONTENT-SETS] sweep: sets " + sets + ", values " + values + ", mismatches " + mismatches + (first.Count == 0 ? "" : "; first: " + string.Join(" | ", first)));
		if (bySet.Count > 0)
		{
			var per = new List<string>();
			foreach (var kv in bySet) per.Add(kv.Key + ":" + kv.Value);
			Console.WriteLine("[CONTENT-SETS] sets that differ: " + string.Join(", ", per));
		}
	}

	/// The managed array a generated name stands for: `A.B.Sets.Name` is field Name of nested type Terraria.ID.A+B+Sets;
	/// `Main.x` is the static field of Main.
	private static Array Managed(string name)
	{
		string[] parts = name.Split('.');
		string field = parts[parts.Length - 1];
		Type type = parts[0] == "Main" ? typeof(Main) : typeof(Main).Assembly.GetType("Terraria.ID." + string.Join("+", parts, 0, parts.Length - 1));
		FieldInfo f = type?.GetField(field, BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic);
		return f?.GetValue(null) as Array;
	}
}
