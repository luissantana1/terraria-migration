using System;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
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
		// One mapping pass per kind of `_mountSpecificData` (the record carries only the fields of its kind).
		string firstMap = null;
		for (int kind = 0; kind <= SpecSelectiveFlying && firstMap == null; kind++)
		{
			NativeMountRecord noisy = default, back = default;
			FillDistinct(&noisy);
			noisy.spec_kind = kind;
			noisy.data_type = kind * 7 % MountID.Count; // a valid row (the fill value is not a type)
			MaskSpecific(ref noisy);
			Mount target = new Mount();
			Apply(target, ref noisy);
			Pack(target, ref back);
			firstMap = FirstDifference(&noisy, &back);
			if (firstMap != null) firstMap = "kind " + kind + ": " + firstMap;
		}
		bool ok = roundTrip == "same" && firstMap == null;
		Console.WriteLine("[MOUNT] record self-check: " + RecordFieldCount + " fields, " + size + " bytes, round trip " + roundTrip
			+ ", per-field mapping " + (firstMap == null ? "same" : "differs at " + firstMap));
		_checked = ok ? 1 : 0;
		if (ok && !_swept && Environment.GetEnvironmentVariable("MOUNT_DATA_SWEEP") == "1") { _swept = true; SweepData(); }
		if (ok && !_minecartSwept && Environment.GetEnvironmentVariable("MINECART_SWEEP") == "1") { _minecartSwept = true; MinecartSweep.Pending = true; }
		if (ok && !_contentSetsSwept && Environment.GetEnvironmentVariable("CONTENT_SETS_SWEEP") == "1") { _contentSetsSwept = true; ContentSetsSweep.Run(); }
		if (ok) SmartCursorBattery.RunIfRequested(); // plan 70 8c1 part 7: SMART_CURSOR_BATTERY=<fixture>, exits when done
		return ok;
	}

	/// Managed Mount.mounts against the generated table, field by field. Prints `[MOUNT] data sweep: ...`.
	private static bool _minecartSwept, _contentSetsSwept;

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

	// `spec_kind` values (tools/gen-mount-record.py SPEC_FIELDS).
	private const int SpecNone = 0, SpecBool = 1, SpecDrill = 2, SpecExtraFrame = 3, SpecSelectiveFlying = 4;

	/// `_mountSpecificData` into the flattened fields; the fields of the other kinds are zero.
	private static void PackSpecific(Mount mount, ref NativeMountRecord r)
	{
		r.data_type = DataType(mount._data);
		object o = mount._mountSpecificData;
		r.spec_kind = o switch
		{
			null => SpecNone,
			bool => SpecBool,
			Mount.DrillMountData => SpecDrill,
			Mount.ExtraFrameMountData => SpecExtraFrame,
			Mount.SelectiveFlyingMountData => SpecSelectiveFlying,
			_ => throw new InvalidOperationException("mount-specific data of type " + o.GetType().Name + " has no record kind"),
		};
		if (o is bool b) r.spec_bool = b ? (byte)1 : (byte)0;
		if (o is Mount.DrillMountData d)
		{
			r.drill_diodeRotationTarget = d.diodeRotationTarget; r.drill_diodeRotation = d.diodeRotation; r.drill_outerRingRotation = d.outerRingRotation;
			r.drill_beamCooldown = d.beamCooldown; r.drill_crosshairPositionX = d.crosshairPosition.X; r.drill_crosshairPositionY = d.crosshairPosition.Y;
			fixed (NativeMountRecord* p = &r)
				for (int k = 0; k < 8; k++)
				{
					int* beam = Beam(p, k);
					beam[0] = d.beams[k].curTileTarget.X; beam[1] = d.beams[k].curTileTarget.Y; beam[2] = d.beams[k].cooldown; beam[3] = d.beams[k].lastPurpose;
				}
		}
		if (o is Mount.ExtraFrameMountData e) { r.extra_frame = e.frame; r.extra_frameCounter = e.frameCounter; }
		if (o is Mount.SelectiveFlyingMountData f) { r.fly_showFlyingFrames = f.showFlyingFrames ? (byte)1 : (byte)0; r.fly_allowedToFly = f.allowedToFly ? (byte)1 : (byte)0; }
		MaskSpecific(ref r);
	}

	/// The flattened fields back into `_mountSpecificData`: the object of the record's kind, reused when it is already
	/// that kind (Mount.Draw holds no reference, but keeping the object keeps identity as pristine's in-place writes do).
	private static void ApplySpecific(Mount mount, ref NativeMountRecord r)
	{
		if (r.data_type != DataType(mount._data)) mount._data = r.data_type < 0 ? null : (Mount.MountData)Mounts().GetValue(r.data_type);
		switch (r.spec_kind)
		{
			case SpecNone: mount._mountSpecificData = null; break;
			case SpecBool: mount._mountSpecificData = r.spec_bool != 0; break;
			case SpecDrill:
			{
				var d = mount._mountSpecificData as Mount.DrillMountData ?? new Mount.DrillMountData();
				d.diodeRotationTarget = r.drill_diodeRotationTarget; d.diodeRotation = r.drill_diodeRotation; d.outerRingRotation = r.drill_outerRingRotation;
				d.beamCooldown = r.drill_beamCooldown; d.crosshairPosition = new Vector2(r.drill_crosshairPositionX, r.drill_crosshairPositionY);
				fixed (NativeMountRecord* p = &r)
					for (int k = 0; k < 8; k++)
					{
						int* beam = Beam(p, k);
						d.beams[k].curTileTarget = new Point16(beam[0], beam[1]); d.beams[k].cooldown = beam[2]; d.beams[k].lastPurpose = beam[3];
					}
				mount._mountSpecificData = d;
				break;
			}
			case SpecExtraFrame:
			{
				var e = mount._mountSpecificData as Mount.ExtraFrameMountData ?? new Mount.ExtraFrameMountData();
				e.frame = r.extra_frame; e.frameCounter = r.extra_frameCounter;
				mount._mountSpecificData = e;
				break;
			}
			case SpecSelectiveFlying:
			{
				var f = mount._mountSpecificData as Mount.SelectiveFlyingMountData ?? new Mount.SelectiveFlyingMountData();
				f.showFlyingFrames = r.fly_showFlyingFrames != 0; f.allowedToFly = r.fly_allowedToFly != 0;
				mount._mountSpecificData = f;
				break;
			}
			default: throw new InvalidOperationException("mount record spec_kind " + r.spec_kind);
		}
	}

	/// Zeroes the flattened fields that do not belong to `r.spec_kind` (so Pack is canonical and the mapping check fair).
	private static void MaskSpecific(ref NativeMountRecord r)
	{
		int kind = r.spec_kind;
		if (kind != SpecBool) r.spec_bool = 0;
		if (kind != SpecDrill)
		{
			r.drill_diodeRotationTarget = 0f; r.drill_diodeRotation = 0f; r.drill_outerRingRotation = 0f; r.drill_beamCooldown = 0;
			r.drill_crosshairPositionX = 0f; r.drill_crosshairPositionY = 0f;
			fixed (NativeMountRecord* p = &r) for (int k = 0; k < 8; k++) { int* beam = Beam(p, k); beam[0] = beam[1] = beam[2] = beam[3] = 0; }
		}
		if (kind != SpecExtraFrame) { r.extra_frame = 0; r.extra_frameCounter = 0f; }
		if (kind != SpecSelectiveFlying) { r.fly_showFlyingFrames = 0; r.fly_allowedToFly = 0; }
	}

	/// Beam k's four ints (curTileTarget.X, .Y, cooldown, lastPurpose), consecutive in the record from drill_beam0.
	private static int* Beam(NativeMountRecord* p, int k) => &p->drill_beam0_curTileTargetX + 4 * k;

	private static readonly FieldInfo MountsField = typeof(Mount).GetField("mounts", BindingFlags.NonPublic | BindingFlags.Static);
	private static Array _mounts;
	private static Array Mounts() => _mounts ??= (Array)MountsField.GetValue(null);
	/// False until vanilla's Mount.Initialize has filled Mount.mounts (on the client the player bridge can start before it).
	internal static bool MountsLoaded => MountsField.GetValue(null) != null;

	/// The type whose row `data` is (`Mount.mounts[t]`, by reference), -1 for null.
	private static int DataType(Mount.MountData data)
	{
		if (data == null) return -1;
		Array rows = Mounts();
		for (int t = 0; t < rows.Length; t++) if (ReferenceEquals(rows.GetValue(t), data)) return t;
		throw new InvalidOperationException("mount data row not in Mount.mounts");
	}

	/// The player pump's write-back (ABI 42: the mount rides in the statics).
	internal static void ApplyToPlayer(Player p, ref NativeMountRecord r) => Apply(p.mount, ref r);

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
