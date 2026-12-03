using System;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 61 unit 43: the hand-written half of MountRecordBridge. The generated half (MountRecord.g.cs, from
// tools/gen-mount-record.py) has NativeMountRecord, Pack, Apply and RecordLayout; this file checks them at startup, as
// ItemRecordBridge does for items:
//   1. layout: trs_mount_record_layout reports the same size and field count;
//   2. round trip: Pack -> Apply -> Pack of a fresh mount is byte-identical (no SetMount here: it would draw from
//      Main.rand and spawn dust at start-up);
//   3. mapping: a record filled with a distinct value per field survives Apply -> Pack.
// Under MOUNT_DATA_SWEEP=1 it also compares every mount type's managed MountData (Mount.mounts, after Initialize) with
// the generated table (tools/gen-mount-data.py): each scalar field, playerYOffsets, lightColor, the delegate names, and
// the static vectors. Runs from PlayerBridge.Ready; prints one line per check.
internal static unsafe partial class MountRecordBridge
{
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_mount_record_layout(out int recordSize, out int recordFields);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_mount_data_count();
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_mount_data_scalar(int t, byte* name, int len, out double value);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_mount_data_delegate(int t, byte* slot, int len, out byte* name, out int nameLen);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_mount_data_y_offsets(int t, int* values, int cap, out int count);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_mount_data_light(int t, float* rgb);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_mount_static_vector(byte* name, int len, int k, float* xy);

	private static int _checked = -1;
	private static bool _swept;

	/// True when the native mount record matches this one; prints one `[MOUNT] record self-check` line the first time.
	internal static bool SelfCheck()
	{
		if (_checked >= 0) return _checked == 1;
		_checked = 0;
		if (trs_mount_record_layout(out int size, out int fields) != 0 || size != sizeof(NativeMountRecord) || fields != RecordFieldCount)
		{
			Console.WriteLine("[MOUNT] record layout mismatch: native=" + size + "/" + fields + " managed=" + sizeof(NativeMountRecord) + "/" + RecordFieldCount);
			return false;
		}
		string roundTrip = "same";
		{
			Mount m = new Mount();
			NativeMountRecord a = default, b = default;
			Pack(m, ref a);
			Apply(m, ref a);
			Pack(m, ref b);
			string first = FirstDifference(&a, &b);
			if (first != null) roundTrip = "differs at " + first;
		}
		NativeMountRecord noisy = default, back = default;
		FillDistinct(&noisy);
		Mount target = new Mount();
		Apply(target, ref noisy);
		Pack(target, ref back);
		string firstMap = FirstDifference(&noisy, &back);
		bool ok = roundTrip == "same" && firstMap == null;
		Console.WriteLine("[MOUNT] record self-check: " + RecordFieldCount + " fields, " + size + " bytes, round trip " + roundTrip
			+ ", per-field mapping " + (firstMap == null ? "same" : "differs at " + firstMap));
		_checked = ok ? 1 : 0;
		if (ok && !_swept && Environment.GetEnvironmentVariable("MOUNT_DATA_SWEEP") == "1") { _swept = true; SweepData(); }
		return ok;
	}

	/// Managed Mount.mounts against the generated table, field by field. Prints `[MOUNT] data sweep: ...`.
	internal static void SweepData()
	{
		var mounts = (Array)typeof(Mount).GetField("mounts", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
		int nativeCount = trs_mount_data_count();
		int checkedFields = 0, mismatches = 0;
		string first = null;
		void Bad(string what) { mismatches++; if (first == null) first = what; }
		if (nativeCount != MountID.Count || mounts.Length != MountID.Count) Bad("count native " + nativeCount + " managed " + mounts.Length + " MountID.Count " + MountID.Count);
		FieldInfo[] dataFields = typeof(Mount.MountData).GetFields(BindingFlags.Public | BindingFlags.Instance);
		FieldInfo[] slots = typeof(Mount.MountDelegatesData).GetFields(BindingFlags.Public | BindingFlags.Instance);
		int* offsets = stackalloc int[64];
		float* v3 = stackalloc float[3];
		for (int t = 0; t < Math.Min(nativeCount, mounts.Length); t++)
		{
			object data = mounts.GetValue(t);
			if (data == null) { Bad("type " + t + " managed row null"); continue; }
			foreach (FieldInfo f in dataFields)
			{
				object mv = f.GetValue(data);
				string n = f.Name;
				if (n.EndsWith("Texture") || n.Contains("Texture") || n == "textureWidth" || n == "textureHeight") continue;
				if (f.FieldType == typeof(int) || f.FieldType == typeof(float) || f.FieldType == typeof(bool))
				{
					checkedFields++;
					if (ScalarOf(t, n) is double native)
					{
						bool same = f.FieldType == typeof(float)
							? BitConverter.SingleToInt32Bits((float)native) == BitConverter.SingleToInt32Bits((float)mv)
							: native == (f.FieldType == typeof(bool) ? ((bool)mv ? 1.0 : 0.0) : (int)mv);
						if (!same) Bad("type " + t + " " + n + " managed " + mv + " native " + native);
					}
					else Bad("type " + t + " " + n + " missing from the table");
				}
				else if (n == "playerYOffsets")
				{
					checkedFields++;
					int[] arr = (int[])mv ?? Array.Empty<int>();
					if (trs_mount_data_y_offsets(t, offsets, 64, out int count) != 0 || count != arr.Length) { Bad("type " + t + " playerYOffsets length"); continue; }
					for (int k = 0; k < count; k++) if (offsets[k] != arr[k]) { Bad("type " + t + " playerYOffsets[" + k + "]"); break; }
				}
				else if (n == "lightColor")
				{
					checkedFields++;
					var c = (Vector3)mv;
					if (trs_mount_data_light(t, v3) != 0 || v3[0] != c.X || v3[1] != c.Y || v3[2] != c.Z) Bad("type " + t + " lightColor");
				}
				else if (n == "delegations")
				{
					foreach (FieldInfo s in slots)
					{
						checkedFields++;
						var d = (Delegate)s.GetValue(mv);
						string managed = d == null ? "" : d.Method.Name;
						string native = CallName(s.Name, t);
						string nativeMethod = native.Length == 0 ? "" : native.Substring(native.LastIndexOf('.') + 1);
						if (managed != nativeMethod) Bad("type " + t + " delegations." + s.Name + " managed " + managed + " native " + native);
					}
				}
				else Bad("type " + t + " field " + n + " of type " + f.FieldType.Name + " not compared");
			}
		}
		// The static vectors (scutlixEyePositions after its -= loop, and the three texture sizes).
		var eyes = (Vector2[])typeof(Mount).GetField("scutlixEyePositions", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
		float* xy = stackalloc float[2];
		for (int k = 0; k < eyes.Length; k++)
		{
			checkedFields++;
			if (Static("scutlixEyePositions", k, xy) != 0 || xy[0] != eyes[k].X || xy[1] != eyes[k].Y) Bad("scutlixEyePositions[" + k + "]");
		}
		foreach (string name in new[] { "scutlixTextureSize", "drillTextureSize", "santankTextureSize" })
		{
			checkedFields++;
			var v = (Vector2)typeof(Mount).GetField(name, BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Static).GetValue(null);
			if (Static(name, 0, xy) != 0 || xy[0] != v.X || xy[1] != v.Y) Bad(name);
		}
		Console.WriteLine("[MOUNT] data sweep: types " + Math.Min(nativeCount, mounts.Length) + ", fields " + checkedFields + ", mismatches " + mismatches
			+ (first != null ? ", first " + first : ""));
	}

	private static double? ScalarOf(int t, string name)
	{
		byte[] b = Encoding.UTF8.GetBytes(name);
		fixed (byte* p = b) return trs_mount_data_scalar(t, p, b.Length, out double v) == 0 ? v : null;
	}

	private static string CallName(string slot, int t)
	{
		byte[] b = Encoding.UTF8.GetBytes(slot);
		fixed (byte* p = b)
		{
			if (trs_mount_data_delegate(t, p, b.Length, out byte* name, out int len) != 0) return "?" + slot;
			return len == 0 ? "" : Encoding.UTF8.GetString(name, len);
		}
	}

	private static int Static(string name, int k, float* xy)
	{
		byte[] b = Encoding.UTF8.GetBytes(name);
		fixed (byte* p = b) return trs_mount_static_vector(p, b.Length, k, xy);
	}

	private static readonly FieldInfo MountsField = typeof(Mount).GetField("mounts", BindingFlags.NonPublic | BindingFlags.Static);

	/// The player pump's write-back (ABI 42: the mount rides in the statics). Applies the record to `p.mount` and, when
	/// native code changed the mount type, points `_data` at that type's row as SetMount does (the record leaves it out).
	internal static void ApplyToPlayer(Player p, ref NativeMountRecord r)
	{
		Mount m = p.mount;
		int before = m._type;
		Apply(m, ref r);
		if (m._type != before && m._type >= 0) m._data = (Mount.MountData)((Array)MountsField.GetValue(null)).GetValue(m._type);
	}

	internal static string FirstDifference(NativeMountRecord* a, NativeMountRecord* b)
	{
		byte* x = (byte*)a, y = (byte*)b;
		for (int i = 0; i < sizeof(NativeMountRecord); i++)
		{
			if (x[i] == y[i]) continue;
			foreach (var f in RecordLayout)
			{
				if (i < f.Offset || i >= f.Offset + f.Size) continue;
				if (f.Kind == "native") { i = f.Offset + f.Size - 1; goto next; }
				return f.Name + " (byte " + (i - f.Offset) + ")";
			}
			return "byte " + i;
			next:;
		}
		return null;
	}

	private static void FillDistinct(NativeMountRecord* r)
	{
		byte* bytes = (byte*)r;
		int k = 0;
		foreach (var f in RecordLayout)
		{
			byte* at = bytes + f.Offset;
			k++;
			switch (f.Kind)
			{
				case "bool": *at = (byte)(k % 3 == 0 ? 1 : 0); break;
				case "int4": *(int*)at = k * 7 + 1; break;
				case "f4": *(float*)at = k * 0.5f + 0.25f; break;
			}
		}
	}
}
