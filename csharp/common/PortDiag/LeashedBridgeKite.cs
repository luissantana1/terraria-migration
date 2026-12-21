using System;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10b-6 part 3: the kite's host operations. The native kite (`sim/leashed_kite.rs`) owns the entity, the wind and the
// trail; the flight is the managed dummy projectile's (`KiteLogic`, `HandleMovement`, `GetCollisionParams`), run here in the
// order of `LeashedKite.MoveKite` / `Spawn`. The record slots are listed in `leashed_kite.rs`. The dummy is one shared object, as
// `LeashedKite._dummy` is, so the state a `CopyToDummy` does not set carries over from one kite to the next exactly as in vanilla.
internal static unsafe class LeashedBridgeKite
{
	private static Projectile _dummy;
	private static Vector2[] _oldPos;
	private static float[] _oldRot;
	private static int[] _oldSpriteDirection;

	private static Projectile Dummy => _dummy ?? (_dummy = new Projectile());

	public static int Op(int op, int a, int b, LeashedRecord* r)
	{
		switch (op)
		{
		case 13: // the item's `shoot`
			r->I[0] = ContentSamples.ItemsByType[a].shoot;
			return 0;
		case 14: // `_dummy.SetDefaults(projType); Size = _dummy.Size;` and the trail length
			Dummy.SetDefaults(a);
			r->I[0] = Dummy.width; r->I[1] = Dummy.height; r->I[2] = ProjectileID.Sets.TrailCacheLength[a];
			return 0;
		case 32: // `CopyToDummy(); _dummy.GetCollisionParams(...)`
		{
			CopyToDummy(r);
			Dummy.GetCollisionParams(out Vector2 resizeAnchor, out int colWidth, out int colHeight);
			r->I[0] = colWidth; r->I[1] = colHeight; r->F[0] = resizeAnchor.X; r->F[1] = resizeAnchor.Y;
			return 0;
		}
		case 30: Step(r); return 0;
		case 31: FastForward(r); return 0;
		default: throw new InvalidOperationException("leashed host operation " + op + " is not implemented");
		}
	}

	/// `LeashedKite.CopyToDummy`.
	private static void CopyToDummy(LeashedRecord* r)
	{
		Projectile d = Dummy;
		int trail = r->I[7];
		if (trail < 0) { d.oldPos = null; d.oldRot = null; d.oldSpriteDirection = null; }
		else
		{
			if (_oldPos == null || _oldPos.Length != trail) { _oldPos = new Vector2[trail]; _oldRot = new float[trail]; _oldSpriteDirection = new int[trail]; }
			d.oldPos = _oldPos; d.oldRot = _oldRot; d.oldSpriteDirection = _oldSpriteDirection;
		}
		d.type = r->I[0];
		d.width = r->I[1]; d.height = r->I[2];
		d.frame = r->I[3];
		d.frameCounter = r->I[4];
		d.position = new Vector2(r->F[0], r->F[1]);
		d.velocity = new Vector2(r->F[2], r->F[3]);
		d.rotation = r->F[4];
		d.spriteDirection = r->I[5];
		d.scale = 1f;
		d.ai[0] = r->F[5];
		d.localAI[0] = r->F[6];
		d.localAI[1] = r->F[7];
		d.extraUpdates = 0;
		d.correctSlopeCollision = true;
	}

	/// `LeashedKite.CopyFromDummy`.
	private static void CopyFromDummy(LeashedRecord* r)
	{
		Projectile d = Dummy;
		r->I[3] = d.frame;
		r->I[4] = d.frameCounter;
		r->F[0] = d.position.X; r->F[1] = d.position.Y;
		r->F[2] = d.velocity.X; r->F[3] = d.velocity.Y;
		r->F[4] = d.rotation;
		r->I[5] = d.spriteDirection;
		r->F[6] = d.localAI[0];
		r->F[7] = d.localAI[1];
	}

	/// The non-fast-forward branch of `MoveKite`.
	private static void Step(LeashedRecord* r)
	{
		CopyToDummy(r);
		Projectile d = Dummy;
		d.owner = 255;
		Player player = Main.player[255];
		Vector2 vector = player.Center = new Vector2(r->F[8], r->F[9]);
		if (r->I[6] != 0)
		{
			int num = ((!(d.Center.X - vector.X < 0f)) ? 1 : (-1));
			d.spriteDirection = num;
			player.direction = num;
		}
		KiteFlyingInfo info = new KiteFlyingInfo
		{
			BobOffset = r->F[13],
			WindInWorld = r->F[10],
			CloudAlpha = r->F[11],
			GlobalTime = r->F[12],
			CanReelThroughBlocks = false
		};
		d.KiteLogic(vector, info);
		d.HandleMovement(d.velocity);
		d.GetCollisionParams(out var resizeAnchor, out var colWidth, out var colHeight);
		if (Collision.SolidFullTiles(d.Center - new Vector2(colWidth, colHeight) * resizeAnchor, new Vector2(colWidth, colHeight)))
		{
			d.Bottom = d.Bottom.MoveTowards(vector, 2f);
		}
		CopyFromDummy(r);
	}

	/// The `fastForward` branch of `MoveKite`, up to the trail fill (which the native side does from the result).
	private static void FastForward(LeashedRecord* r)
	{
		CopyToDummy(r);
		Projectile d = Dummy;
		float kiteDistance = r->F[5];
		d.owner = 255;
		Player player = Main.player[255];
		Vector2 vector = player.Center = new Vector2(r->F[8], r->F[9]);
		if (r->I[6] != 0)
		{
			int num = ((!(d.Center.X - vector.X < 0f)) ? 1 : (-1));
			d.spriteDirection = num;
			player.direction = num;
		}
		KiteFlyingInfo info = new KiteFlyingInfo
		{
			BobOffset = r->F[13],
			WindInWorld = r->F[10],
			CloudAlpha = r->F[11],
			GlobalTime = r->F[12],
			CanReelThroughBlocks = false
		};
		info.GlobalTime = 0f;
		info.BobOffset = 0f;
		d.localAI[0] = 0f;
		d.localAI[1] = 0f;
		Vector2 vector2 = d.position;
		d.position = vector + new Vector2(Math.Sign(info.WindInWorld), -3f + 2f * info.CloudAlpha).SafeNormalize(Vector2.Zero) * (kiteDistance + 2f);
		d.velocity = Vector2.Zero;
		info.CanReelThroughBlocks = true;
		for (int num2 = 10; num2 > 0; num2--)
		{
			d.KiteLogic(vector, info);
			d.position += d.velocity * num2;
		}
		info.CanReelThroughBlocks = false;
		Vector2 vector3 = d.velocity;
		Vector2 vector4 = d.position - vector;
		d.position = vector2;
		if (vector3.Y < 0f)
		{
			int num3 = (int)Math.Ceiling(kiteDistance / 16f);
			Vector2 vector5 = vector4 / num3;
			for (int i = 0; i < num3; i++)
			{
				d.HandleMovement(d.velocity = vector5);
			}
			d.velocity = vector3;
		}
		else
		{
			d.localAI[0] = 300f;
			d.localAI[1] = 1f;
			d.HandleMovement(d.velocity = new Vector2(((info.WindInWorld >= 0f) ? 1 : (-1)) * 16, 8f));
			d.velocity = Vector2.Zero;
		}
		CopyFromDummy(r);
	}
}
