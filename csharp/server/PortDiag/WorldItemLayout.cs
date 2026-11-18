using System;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag
{
	// plans/14 Step 5: the C# side of the WorldItem record layout. The byte layout is defined once in
	// rust/crates/terraria_rs/src/layout.rs; this file mirrors the same field order with Pack = 1 and
	// asserts, at startup, that the two sides agree. A mismatch throws before any tick runs.
	//
	// `bool` is written as `byte`: a C# bool marshals as four bytes unless told otherwise, and the native
	// record uses one. The mirror struct is for layout only in this batch; no game state is written to it.
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	public struct WorldItemRecord
	{
		// Entity
		public int whoAmI;
		public float position_x;
		public float position_y;
		public float velocity_x;
		public float velocity_y;
		public float oldPosition_x;
		public float oldPosition_y;
		public float oldVelocity_x;
		public float oldVelocity_y;
		public int oldDirection;
		public int direction;
		public int width;
		public int height;
		public byte wet;
		public byte shimmerWet;
		public byte honeyWet;
		public byte wetCount;
		public byte lavaWet;
		// WorldItem
		public int playerIndexTheItemIsReservedFor;
		public int timeSinceTheItemHasBeenReservedForSomeone;
		public int timeToKeepReservation;
		public int grabDelayPlayer;
		public int grabDelayTime;
		public int enemyGrabDelayTime;
		public byte shimmered;
		public float shimmerTime;
		public byte instanced;
		public int timeSinceItemSpawned;
		public byte beingGrabbed;
		public byte onConveyor;
		// inner: index into the Item store
		public int inner;
	}

	public static class WorldItemLayout
	{
		private const int FieldCount = 31;

		// Field names in the order of layout.rs FIELDS. The order is checked against the native table too.
		private static readonly string[] Names =
		{
			"whoAmI", "position_x", "position_y", "velocity_x", "velocity_y", "oldPosition_x", "oldPosition_y",
			"oldVelocity_x", "oldVelocity_y", "oldDirection", "direction", "width", "height",
			"wet", "shimmerWet", "honeyWet", "wetCount", "lavaWet",
			"playerIndexTheItemIsReservedFor", "timeSinceTheItemHasBeenReservedForSomeone", "timeToKeepReservation",
			"grabDelayPlayer", "grabDelayTime", "enemyGrabDelayTime", "shimmered", "shimmerTime", "instanced",
			"timeSinceItemSpawned", "beingGrabbed", "onConveyor", "inner",
		};

		[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
		private static extern int trs_worlditem_layout(int[] offsets, int cap);

		/// Throws InvalidOperationException naming the first disagreement. Returns normally when the two sides agree.
		public static void Assert()
		{
			var native = new int[FieldCount];
			int nativeSize = trs_worlditem_layout(native, FieldCount);
			if (nativeSize < 0)
			{
				throw new InvalidOperationException("WorldItem layout: the native layout query failed (cap too small or null)");
			}
			int csSize = Marshal.SizeOf(typeof(WorldItemRecord));
			if (csSize != nativeSize)
			{
				throw new InvalidOperationException("WorldItem layout: size C# " + csSize + " != native " + nativeSize);
			}
			for (int i = 0; i < FieldCount; i++)
			{
				int cs = Marshal.OffsetOf(typeof(WorldItemRecord), Names[i]).ToInt32();
				if (cs != native[i])
				{
					throw new InvalidOperationException("WorldItem layout: field " + Names[i] + " at offset C# " + cs + " != native " + native[i]);
				}
			}
		}
	}
}
