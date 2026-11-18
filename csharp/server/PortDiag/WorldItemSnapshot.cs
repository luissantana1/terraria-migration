using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag
{
	// plans/14 batch 1: a per-tick READ-ONLY snapshot of every WorldItem slot in native memory, and a full-field comparison
	// of the native copy against the live C# values on the same tick.
	//
	// What this proves: the layout is right (both sides agree, WorldItemLayout.Assert), and the state is representable
	// in the native record (the round trip through the native store reproduces every mirrored field on every tick).
	// What it does NOT prove: that every write to these fields can be intercepted. That is deferred until ownership moves.
	//
	// Off unless ORACLE_WISNAP=1. Each tick's values are read through the existing properties; nothing is converted.
	public static class WorldItemSnapshot
	{
		private enum K { I32, F32, U8 }

		private sealed class F
		{
			public string Name;
			public int Off;
			public K Kind;
			public Func<WorldItem, long> Get;
			public F(string name, K kind, Func<WorldItem, long> get) { Name = name; Kind = kind; Get = get; }
		}

		private const int Slots = 401;
		private const int WiSize = 97;
		private const int ProjSize = 27;

		private static int _on = -1;
		private static bool _ready;
		private static F[] _wi;
		private static F[] _proj;
		private static readonly byte[] WiBuf = new byte[WiSize];
		private static readonly byte[] ProjBuf = new byte[ProjSize];
		private static readonly byte[] ZeroWi = new byte[WiSize];
		private static readonly byte[] ZeroProj = new byte[ProjSize];

		private static long _ticks;
		private static long _fieldsCompared;
		private static long _presenceCompared;
		private static long _mismatches;
		private static int _presentPeak;
		private static readonly Dictionary<string, long> _perField = new Dictionary<string, long>();
		private static readonly List<string> _firstMismatches = new List<string>();

		[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
		private static extern int trs_worlditem_layout(int[] offsets, int cap);

		[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
		private static extern int trs_itemproj_layout(int[] offsets, int cap);

		[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
		private static extern int trs_snapshot_slots();

		[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
		private static extern int trs_snapshot_put(int index, int present, byte[] wi, byte[] proj);

		[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
		private static extern int trs_snapshot_get(int index, byte[] wi, byte[] proj);

		public static bool On
		{
			get
			{
				if (_on == -1)
				{
					_on = Environment.GetEnvironmentVariable("ORACLE_WISNAP") == "1" ? 1 : 0;
				}
				return _on == 1;
			}
		}

		private static long B(bool v) { return v ? 1L : 0L; }
		private static long Bits(float v) { return BitConverter.SingleToInt32Bits(v); }

		// Field order and kinds follow layout.rs FIELDS (WorldItem storage) and snapshot.rs PROJ_FIELDS.
		private static F[] WorldItemFields()
		{
			return new F[]
			{
				new F("whoAmI", K.I32, w => w.whoAmI),
				new F("position_x", K.F32, w => Bits(w.position.X)),
				new F("position_y", K.F32, w => Bits(w.position.Y)),
				new F("velocity_x", K.F32, w => Bits(w.velocity.X)),
				new F("velocity_y", K.F32, w => Bits(w.velocity.Y)),
				new F("oldPosition_x", K.F32, w => Bits(w.oldPosition.X)),
				new F("oldPosition_y", K.F32, w => Bits(w.oldPosition.Y)),
				new F("oldVelocity_x", K.F32, w => Bits(w.oldVelocity.X)),
				new F("oldVelocity_y", K.F32, w => Bits(w.oldVelocity.Y)),
				new F("oldDirection", K.I32, w => w.oldDirection),
				new F("direction", K.I32, w => w.direction),
				new F("width", K.I32, w => w.width),
				new F("height", K.I32, w => w.height),
				new F("wet", K.U8, w => B(w.wet)),
				new F("shimmerWet", K.U8, w => B(w.shimmerWet)),
				new F("honeyWet", K.U8, w => B(w.honeyWet)),
				new F("wetCount", K.U8, w => w.wetCount),
				new F("lavaWet", K.U8, w => B(w.lavaWet)),
				new F("playerIndexTheItemIsReservedFor", K.I32, w => w.playerIndexTheItemIsReservedFor),
				new F("timeSinceTheItemHasBeenReservedForSomeone", K.I32, w => w.timeSinceTheItemHasBeenReservedForSomeone),
				new F("timeToKeepReservation", K.I32, w => w.timeToKeepReservation),
				new F("grabDelayPlayer", K.I32, w => w.grabDelayPlayer),
				new F("grabDelayTime", K.I32, w => w.grabDelayTime),
				new F("enemyGrabDelayTime", K.I32, w => w.enemyGrabDelayTime),
				new F("shimmered", K.U8, w => B(w.shimmered)),
				new F("shimmerTime", K.F32, w => Bits(w.shimmerTime)),
				new F("instanced", K.U8, w => B(w.instanced)),
				new F("timeSinceItemSpawned", K.I32, w => w.timeSinceItemSpawned),
				new F("beingGrabbed", K.U8, w => B(w.beingGrabbed)),
				new F("onConveyor", K.U8, w => B(w.onConveyor)),
				// inner is a handle in the native layout. Here it is only presence: the Item object is not stored yet.
				new F("inner", K.I32, w => w.inner != null ? 1L : 0L),
			};
		}

		// The Item-side values, read through WorldItem's properties (WorldItem.cs:46 to 106).
		private static F[] ProjectionFields()
		{
			return new F[]
			{
				new F("type", K.I32, w => w.type),
				new F("stack", K.I32, w => w.stack),
				new F("prefix", K.U8, w => w.prefix),
				new F("value", K.I32, w => w.value),
				new F("maxStack", K.I32, w => w.maxStack),
				new F("scale", K.F32, w => Bits(w.scale)),
				new F("IsACoin", K.U8, w => B(w.IsACoin)),
				new F("IsAir", K.U8, w => B(w.IsAir)),
				new F("color_R", K.U8, w => w.color.R),
				new F("color_G", K.U8, w => w.color.G),
				new F("color_B", K.U8, w => w.color.B),
				new F("color_A", K.U8, w => w.color.A),
			};
		}

		private static void Init()
		{
			var wiOff = new int[31];
			int wiSize = trs_worlditem_layout(wiOff, 31);
			var pOff = new int[12];
			int pSize = trs_itemproj_layout(pOff, 12);
			if (wiSize != WiSize || pSize != ProjSize || trs_snapshot_slots() != Slots)
			{
				throw new InvalidOperationException("WorldItem snapshot: native sizes or slot count disagree with the C# constants (wi " + wiSize + ", proj " + pSize + ", slots " + trs_snapshot_slots() + ")");
			}
			_wi = WorldItemFields();
			_proj = ProjectionFields();
			if (_wi.Length != wiOff.Length || _proj.Length != pOff.Length)
			{
				throw new InvalidOperationException("WorldItem snapshot: field count disagrees with the native table");
			}
			for (int i = 0; i < _wi.Length; i++) { _wi[i].Off = wiOff[i]; }
			for (int i = 0; i < _proj.Length; i++) { _proj[i].Off = pOff[i]; }
			_ready = true;
		}

		private static void Encode(F[] fields, byte[] buf, WorldItem w)
		{
			for (int i = 0; i < fields.Length; i++)
			{
				var f = fields[i];
				long v = f.Get(w);
				switch (f.Kind)
				{
					case K.U8: buf[f.Off] = (byte)v; break;
					default: BitConverter.GetBytes((int)v).CopyTo(buf, f.Off); break;
				}
			}
		}

		private static long Decode(F f, byte[] buf)
		{
			switch (f.Kind)
			{
				case K.U8: return buf[f.Off];
				default: return BitConverter.ToInt32(buf, f.Off);
			}
		}

		private static void Mismatch(string text)
		{
			_mismatches++;
			if (_firstMismatches.Count < 10)
			{
				_firstMismatches.Add(text);
			}
		}

		/// Called once per oracle tick, at the end of the tick. Packs every slot, reads it back, and compares.
		public static void Tick(long tick)
		{
			if (!_ready)
			{
				Init();
			}
			_ticks++;
			int present = 0;
			for (int i = 0; i < Slots; i++)
			{
				WorldItem w = Main.item[i];
				if (w != null)
				{
					present++;
					Encode(_wi, WiBuf, w);
					Encode(_proj, ProjBuf, w);
					trs_snapshot_put(i, 1, WiBuf, ProjBuf);
				}
				else
				{
					trs_snapshot_put(i, 0, ZeroWi, ZeroProj);
				}
			}
			if (present > _presentPeak)
			{
				_presentPeak = present;
			}
			for (int i = 0; i < Slots; i++)
			{
				WorldItem w = Main.item[i];
				int nativePresent = trs_snapshot_get(i, WiBuf, ProjBuf);
				_presenceCompared++;
				int livePresent = w != null ? 1 : 0;
				if (nativePresent != livePresent)
				{
					Mismatch("tick " + tick + " slot " + i + " presence native " + nativePresent + " live " + livePresent);
					continue;
				}
				if (w == null)
				{
					continue;
				}
				CompareAll(_wi, WiBuf, w, tick, i);
				CompareAll(_proj, ProjBuf, w, tick, i);
			}
		}

		private static void CompareAll(F[] fields, byte[] buf, WorldItem w, long tick, int slot)
		{
			for (int i = 0; i < fields.Length; i++)
			{
				var f = fields[i];
				long live = f.Get(w);
				long native = Decode(f, buf);
				_fieldsCompared++;
				// Compare as the stored width: a float is compared by bit pattern, an int by value.
				long liveStored = f.Kind == K.U8 ? (byte)live : (f.Kind == K.F32 ? (int)live : (int)live);
				if (native != liveStored)
				{
					long n;
					_perField.TryGetValue(f.Name, out n);
					_perField[f.Name] = n + 1;
					Mismatch("tick " + tick + " slot " + slot + " " + f.Name + " native " + native + " live " + liveStored);
				}
			}
		}

		/// plans/14 known-value test. A detached WorldItem (not in Main.item) gets distinct values in every mirrored field;
		/// the packer writes its bytes; then each field is read at a hand-computed offset and compared with the value set.
		/// The offsets below are written out by hand from the field sizes (Entity 57 B, WorldItem 36 B, inner 4 B; projection
		/// 27 B), NOT taken from the descriptor table or from Rust. A packer bug shared with the descriptor table fails here.
		public static void KnownValueTest()
		{
			if (!_ready)
			{
				Init();
			}
			var w = new WorldItem();
			w.whoAmI = 1001;
			w.position = new Microsoft.Xna.Framework.Vector2(1.5f, -2.25f);
			w.velocity = new Microsoft.Xna.Framework.Vector2(3.125f, -4.0f);
			w.oldPosition = new Microsoft.Xna.Framework.Vector2(5.5f, 6.5f);
			w.oldVelocity = new Microsoft.Xna.Framework.Vector2(-7.0f, 8.75f);
			w.oldDirection = -1;
			w.direction = 2;
			w.width = 16;
			w.height = 18;
			w.wet = true;
			w.shimmerWet = false;
			w.honeyWet = true;
			w.wetCount = 9;
			w.lavaWet = false;
			w.playerIndexTheItemIsReservedFor = 3;
			w.timeSinceTheItemHasBeenReservedForSomeone = 111;
			w.timeToKeepReservation = 222;
			w.grabDelayPlayer = 333;
			w.grabDelayTime = 444;
			w.enemyGrabDelayTime = 555;
			w.shimmered = true;
			w.shimmerTime = 0.5f;
			w.instanced = false;
			w.timeSinceItemSpawned = 666;
			w.beingGrabbed = true;
			w.onConveyor = true;
			w.inner.type = 72;
			w.inner.stack = 5;
			w.inner.prefix = 7;
			w.inner.value = 1234;
			w.inner.maxStack = 99;
			w.inner.scale = 0.75f;
			w.inner.color = new Microsoft.Xna.Framework.Color(10, 20, 30, 40);
			Encode(_wi, WiBuf, w);
			Encode(_proj, ProjBuf, w);

			// Hand-computed offsets: (name, offset, kind, expected value as stored).
			var expect = new (string, int, K, long)[]
			{
				("whoAmI", 0, K.I32, 1001),
				("position_x", 4, K.F32, Bits(1.5f)),
				("position_y", 8, K.F32, Bits(-2.25f)),
				("velocity_x", 12, K.F32, Bits(3.125f)),
				("velocity_y", 16, K.F32, Bits(-4.0f)),
				("oldPosition_x", 20, K.F32, Bits(5.5f)),
				("oldPosition_y", 24, K.F32, Bits(6.5f)),
				("oldVelocity_x", 28, K.F32, Bits(-7.0f)),
				("oldVelocity_y", 32, K.F32, Bits(8.75f)),
				("oldDirection", 36, K.I32, -1),
				("direction", 40, K.I32, 2),
				("width", 44, K.I32, 16),
				("height", 48, K.I32, 18),
				("wet", 52, K.U8, 1),
				("shimmerWet", 53, K.U8, 0),
				("honeyWet", 54, K.U8, 1),
				("wetCount", 55, K.U8, 9),
				("lavaWet", 56, K.U8, 0),
				("playerIndexTheItemIsReservedFor", 57, K.I32, 3),
				("timeSinceTheItemHasBeenReservedForSomeone", 61, K.I32, 111),
				("timeToKeepReservation", 65, K.I32, 222),
				("grabDelayPlayer", 69, K.I32, 333),
				("grabDelayTime", 73, K.I32, 444),
				("enemyGrabDelayTime", 77, K.I32, 555),
				("shimmered", 81, K.U8, 1),
				("shimmerTime", 82, K.F32, Bits(0.5f)),
				("instanced", 86, K.U8, 0),
				("timeSinceItemSpawned", 87, K.I32, 666),
				("beingGrabbed", 91, K.U8, 1),
				("onConveyor", 92, K.U8, 1),
				("inner", 93, K.I32, 1),
			};
			var projExpect = new (string, int, K, long)[]
			{
				("type", 0, K.I32, 72),
				("stack", 4, K.I32, 5),
				("prefix", 8, K.U8, 7),
				("value", 9, K.I32, 1234),
				("maxStack", 13, K.I32, 99),
				("scale", 17, K.F32, Bits(0.75f)),
				("IsACoin", 21, K.U8, 1),
				("IsAir", 22, K.U8, 0),
				("color_R", 23, K.U8, 10),
				("color_G", 24, K.U8, 20),
				("color_B", 25, K.U8, 30),
				("color_A", 26, K.U8, 40),
			};
			int checks = 0;
			int failures = 0;
			foreach (var e in expect)
			{
				checks++;
				long got = e.Item3 == K.U8 ? WiBuf[e.Item2] : (e.Item3 == K.F32 ? BitConverter.ToInt32(WiBuf, e.Item2) : BitConverter.ToInt32(WiBuf, e.Item2));
				if (got != e.Item4) { failures++; Console.WriteLine("[WISNAP] known-value FAIL " + e.Item1 + " at " + e.Item2 + ": got " + got + " want " + e.Item4); }
			}
			foreach (var e in projExpect)
			{
				checks++;
				long got = e.Item3 == K.U8 ? ProjBuf[e.Item2] : BitConverter.ToInt32(ProjBuf, e.Item2);
				if (got != e.Item4) { failures++; Console.WriteLine("[WISNAP] known-value FAIL " + e.Item1 + " at " + e.Item2 + ": got " + got + " want " + e.Item4); }
			}
			Console.WriteLine("[WISNAP] known-value test: " + checks + " fields read at hand-computed offsets, " + failures + " failures");
		}

		/// Called at process exit, after the oracle's other reports.
		public static void Report()
		{
			if (!On || !_ready)
			{
				return;
			}
			Console.WriteLine("[WISNAP] ticks=" + _ticks + " slots per tick=" + Slots + " presence checks=" + _presenceCompared + " fields compared=" + _fieldsCompared + " peak present=" + _presentPeak + " mismatches=" + _mismatches);
			foreach (var kv in _perField)
			{
				Console.WriteLine("[WISNAP] field " + kv.Key + " mismatches=" + kv.Value);
			}
			foreach (var m in _firstMismatches)
			{
				Console.WriteLine("[WISNAP] first: " + m);
			}
		}
	}
}
