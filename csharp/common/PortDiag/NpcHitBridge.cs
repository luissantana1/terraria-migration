using System;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Plan 72, 10b-10a: `NPC.HitEffect` runs natively (`terraria_rs` `npc_hit`) for the NPC types whose branches are all ported (the coverage table
// of `tools/gen-npc-hit.py`; every type since a8). The decisions, the vector and color math and every `Main.rand` draw are native;
// `Dust.NewDust` / `NewDustDirect` / `NewDustPerfect` / `CloneDust`, `Gore.NewGore` / `NewGorePerfect`, the field reads and writes on
// `Main.dust[i]`, `Main.gore[i]` and `Main.npc[j]`, `AddBuff` and the rare calls (`Transform`, `UsesPartyHat`, `GetPartyHatColor`,
// `NetMessage.SendData`, `DD2Event.CheckProgress`, the sound stops) are managed calls made in place through the host callback (`Op`). The
// rewriter mode `npc-hit-native` puts the call after `HitEffect`'s hit-feed wrapper and its `active` test, so the linked client still gets the
// dust and gore. With RUST_LIVE off, when the library or the layout check fails, or for a type not yet covered, the managed body runs unchanged.
// A managed exception inside an op stops the native body (the host answers THREW) and is rethrown here.
[StructLayout(LayoutKind.Sequential)]
internal struct NpcHitCtx
{
	public int Who, Type, Life, LifeMax;
	public float PosX, PosY, VelX, VelY;
	public int Width, Height;
	public float Rotation, Scale;
	public int SpriteDirection, Direction, Alpha, Flags;
	public float Ai0, Ai1, Ai2, Ai3, LocalAi0, LocalAi1, LocalAi2, LocalAi3;
	public int NetMode;
	public uint Color;
	public int Target, OldPosLen, MyPlayer, AltTexture;
}

internal static unsafe class NpcHitBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	internal delegate int HostOp(int op, int a, int b, int* args);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_npc_hit_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_npc_hit_effect(NpcHitCtx* ctx, int hitDirection, double dmg, int flags, IntPtr host);

	private const int THREW = int.MinValue;
	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	internal static NPC _npc;
	internal static Exception _pending;
	/// Native bodies run, and calls left to the managed body (type not covered).
	internal static long Calls, Declined;

	/// True when `HitEffect` may run natively: RUST_LIVE=1, the library loads and the layout agrees.
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_npc_hit_layout();
				if (size != Marshal.SizeOf<NpcHitCtx>()) { Console.WriteLine("[NPC-HIT] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<NpcHitCtx>() + "); HitEffect stays managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[NPC-HIT] NPC.HitEffect runs natively for the covered NPC types");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[NPC-HIT] native HitEffect unavailable, stays managed: " + e.Message);
				return false;
			}
		}
	}

	private static float F(int bits) => *(float*)&bits;
	private static int B(float f) => *(int*)&f;
	private static Color C(int packed) => new Color { PackedValue = (uint)packed };

	internal static void Pack(NPC n, NpcHitCtx* c)
	{
		c->Who = n.whoAmI; c->Type = n.type; c->Life = n.life; c->LifeMax = n.lifeMax;
		c->PosX = n.position.X; c->PosY = n.position.Y; c->VelX = n.velocity.X; c->VelY = n.velocity.Y;
		c->Width = n.width; c->Height = n.height; c->Rotation = n.rotation; c->Scale = n.scale;
		c->SpriteDirection = n.spriteDirection; c->Direction = n.direction; c->Alpha = n.alpha;
		c->Flags = (n.active ? 1 : 0) | (n.townNPC ? 2 : 0) | (n.IsShimmerVariant ? 4 : 0) | (n.daybreak ? 8 : 0)
			| (n.wet ? 16 : 0) | (Main.expertMode ? 32 : 0) | (Main.remixWorld ? 64 : 0) | (Main.getGoodWorld ? 128 : 0) | (WorldGen.Skyblock.lowTiles ? 256 : 0);
		c->Ai0 = n.ai[0]; c->Ai1 = n.ai[1]; c->Ai2 = n.ai[2]; c->Ai3 = n.ai[3];
		c->LocalAi0 = n.localAI[0]; c->LocalAi1 = n.localAI[1]; c->LocalAi2 = n.localAI[2]; c->LocalAi3 = n.localAI[3];
		c->NetMode = Main.netMode;
		c->Color = n.color.PackedValue; c->Target = n.target; c->OldPosLen = n.oldPos.Length; c->MyPlayer = Main.myPlayer;
		c->AltTexture = n.altTexture;
	}

	private static int GetDust(Dust d, int f)
	{
		switch (f)
		{
		case 0: return B(d.velocity.X);
		case 1: return B(d.velocity.Y);
		case 2: return B(d.scale);
		case 3: return B(d.fadeIn);
		case 4: return B(d.position.X);
		case 5: return B(d.position.Y);
		case 6: return B(d.rotation);
		case 10: return d.alpha;
		case 11: return d.noGravity ? 1 : 0;
		case 12: return (int)d.color.PackedValue;
		case 13: return d.noLight ? 1 : 0;
		case 14: return d.type;
		default: throw new InvalidOperationException("npc hit: unknown dust field " + f);
		}
	}

	private static void SetDust(Dust d, int f, int v)
	{
		switch (f)
		{
		case 0: d.velocity.X = F(v); break;
		case 1: d.velocity.Y = F(v); break;
		case 2: d.scale = F(v); break;
		case 3: d.fadeIn = F(v); break;
		case 4: d.position.X = F(v); break;
		case 5: d.position.Y = F(v); break;
		case 6: d.rotation = F(v); break;
		case 10: d.alpha = v; break;
		case 11: d.noGravity = v != 0; break;
		case 12: d.color = C(v); break;
		case 13: d.noLight = v != 0; break;
		case 14: d.type = v; break;
		default: throw new InvalidOperationException("npc hit: unknown dust field " + f);
		}
	}

	private static int GetGore(Gore g, int f)
	{
		switch (f)
		{
		case 0: return B(g.velocity.X);
		case 1: return B(g.velocity.Y);
		case 2: return B(g.scale);
		case 4: return B(g.position.X);
		case 5: return B(g.position.Y);
		case 6: return B(g.rotation);
		case 10: return g.alpha;
		case 11: return g.timeLeft;
		default: throw new InvalidOperationException("npc hit: unknown gore field " + f);
		}
	}

	private static void SetGore(Gore g, int f, int v)
	{
		switch (f)
		{
		case 0: g.velocity.X = F(v); break;
		case 1: g.velocity.Y = F(v); break;
		case 2: g.scale = F(v); break;
		case 4: g.position.X = F(v); break;
		case 5: g.position.Y = F(v); break;
		case 6: g.rotation = F(v); break;
		case 10: g.alpha = v; break;
		case 11: g.timeLeft = v; break;
		default: throw new InvalidOperationException("npc hit: unknown gore field " + f);
		}
	}

	private static int GetNpc(NPC n, int f, int k)
	{
		switch (f)
		{
		case 0: return n.active ? 1 : 0;
		case 1: return n.type;
		case 2: return n.life;
		case 3: return n.lifeMax;
		case 4: return B(n.position.X);
		case 5: return B(n.position.Y);
		case 6: return B(n.velocity.X);
		case 7: return B(n.velocity.Y);
		case 8: return n.width;
		case 9: return n.height;
		case 10: return B(n.ai[k]);
		case 11: return n.netUpdate ? 1 : 0;
		case 12: return n.dontTakeDamage ? 1 : 0;
		case 13: return n.friendly ? 1 : 0;
		case 14: return n.townNPC ? 1 : 0;
		case 15: return n.buffImmune[k] ? 1 : 0;
		case 16: return B(n.localAI[k]);
		case 19: return B(n.oldPos[k].X);
		case 20: return B(n.oldPos[k].Y);
		default: throw new InvalidOperationException("npc hit: unknown npc field " + f);
		}
	}

	private static void SetNpc(NPC n, int f, int k, int v, int v2)
	{
		switch (f)
		{
		case 10: n.ai[k] = F(v); break;
		case 11: n.netUpdate = v != 0; break;
		case 16: n.localAI[k] = F(v); break;
		case 17: n.position = new Vector2(F(v), F(v2)); break;
		case 18: n.velocity = new Vector2(F(v), F(v2)); break;
		default: throw new InvalidOperationException("npc hit: npc field " + f + " is not written");
		}
	}

	private static int Call(int code, int a)
	{
		NPC n = _npc;
		switch (code)
		{
		case 1: return n.UsesPartyHat() ? 1 : 0;
		case 2: return (int)n.GetPartyHatColor();
		case 3: n.Transform(a); return 0;
		case 4: return NPC.unlockedSlimePurpleSpawn ? 1 : 0;
		case 5: NPC.unlockedSlimePurpleSpawn = a != 0; return 0;
		case 6: NetMessage.SendData(a); return 0;
		case 7: Terraria.GameContent.Events.DD2Event.CheckProgress(a); return 0;
		case 8: Terraria.Audio.SoundEngine.GetActiveSound(ReLogic.Utilities.SlotId.FromFloat(F(a)))?.Stop(); return 0;
		case 9: NetMessage.SendData(23, -1, -1, null, a); return 0;
		case 20: return NPC.IsMechQueenUp ? 1 : 0;
		case 21: return Main.maxTilesY;
		case 22: return Main.screenWidth;
		case 23: return B(Main.screenPosition.Y);
		case 24: return B(Main.player[Main.myPlayer].position.Y);
		case 25: Terraria.Audio.SoundEngine.PlaySound(Terraria.ID.SoundID.Item10, n.position); return 0;
		case 26:
			Terraria.GameContent.Drawing.ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, Terraria.GameContent.Drawing.ParticleOrchestraType.ShimmerArrow, new Terraria.GameContent.Drawing.ParticleOrchestraSettings
			{
				PositionInWorld = n.Center,
				MovementVector = n.velocity
			});
			return 0;
		default: throw new InvalidOperationException("npc hit: unknown call " + code);
		}
	}

	private static int CallWith(int code, int* x)
	{
		NPC n = _npc;
		switch (code)
		{
		case 10: Terraria.GameContent.Events.MoonlordDeathDrama.ThrowPieces(new Vector2(F(x[0]), F(x[1])), x[2]); return 0;
		case 11: return NPC.CountNPCS(x[0]);
		case 12: return NPC.NewNPC(n.GetSpawnSource_NPCHurt(), x[0], x[1], x[2], x[3]);
		case 13: { Vector2 c = Main.player[x[0]].Center; x[0] = B(c.X); x[1] = B(c.Y); return 0; }
		case 14: { Tile t = Main.tile[x[0], x[1]]; return (t.nactive() ? 1 : 0) | (t.lava() ? 2 : 0); }
		case 15: return Collision.SolidTiles(x[0], x[1], x[2], x[3]) ? 1 : 0;
		case 16: return Collision.CanHitLine(new Vector2(F(x[0]), F(x[1])), x[2], x[3], new Vector2(F(x[4]), F(x[5])), x[6], x[7]) ? 1 : 0;
		case 17: return Projectile.NewProjectile(n.GetSpawnSource_ForProjectile(), F(x[0]), F(x[1]), F(x[2]), F(x[3]), x[4], x[5], F(x[6]), x[7]);
		case 30: Main.npc[x[0]].SetDefaults(x[1]); return 0;
		case 31: Terraria.Audio.SoundEngine.PlaySound(x[0], x[1], x[2], x[3]); return 0;
		// Inside vanilla's try blocks (a throw here is answered THREW and dropped by the native side).
		case 40: return WorldGen.SolidTile(x[0], x[1]) ? 1 : 0;
		case 41: return Main.tile[x[0], x[1]].liquid;
		case 42: Main.tile[x[0], x[1]].liquid = (byte)x[2]; return 0;
		case 43: Main.tile[x[0], x[1]].lava(lava: x[2] != 0); return 0;
		case 44: Main.tile[x[0], x[1]].honey(honey: x[2] != 0); return 0;
		case 45: WorldGen.SquareTileFrame(x[0], x[1]); return 0;
		default: throw new InvalidOperationException("npc hit: unknown call " + code);
		}
	}

	// Every op answers 0 with its value in args[14], or THREW when a managed call threw (a value can have any bits: -0f is int.MinValue).
	private static int Op(int op, int a, int b, int* args)
	{
		try
		{
			int v = Op2(op, a, b, args);
			if (op != 30) args[14] = v;
			return 0;
		}
		catch (Exception e)
		{
			_pending = e;
			return THREW;
		}
	}

	internal static int Op2(int op, int a, int b, int* args)
	{
		{
			switch (op)
			{
			case 1: return Main.rand.Next(a);
			case 2: return Main.rand.Next(a, b);
			case 3: { long bits = BitConverter.DoubleToInt64Bits(Main.rand.NextDouble()); args[0] = (int)bits; args[1] = (int)(bits >> 32); return 0; }
			case 10:
			{
				Vector2 p = new Vector2(F(args[0]), F(args[1]));
				if (a != 0) return Dust.NewDustDirect(p, args[2], args[3], args[4], F(args[5]), F(args[6]), args[7], C(args[8]), F(args[9])).dustIndex;
				return Dust.NewDust(p, args[2], args[3], args[4], F(args[5]), F(args[6]), args[7], C(args[8]), F(args[9]));
			}
			case 12:
			{
				Vector2? v = args[3] != 0 ? new Vector2(F(args[4]), F(args[5])) : (Vector2?)null;
				return Dust.NewDustPerfect(new Vector2(F(args[0]), F(args[1])), args[2], v, args[6], C(args[7]), F(args[8])).dustIndex;
			}
			case 13: return Dust.CloneDust(a).dustIndex;
			case 14: return GetDust(Main.dust[a], b);
			case 15: SetDust(Main.dust[a], b, args[0]); return 0;
			case 20:
			{
				Vector2 p = new Vector2(F(args[0]), F(args[1])), v = new Vector2(F(args[2]), F(args[3]));
				int i = Gore.NewGore(p, v, args[4], F(args[5]));
				if (a != 0)
				{
					// Gore.NewGorePerfect's body (pristine Gore.cs 1347-1353), keeping the index.
					Gore g = Main.gore[i];
					g.position = p;
					g.velocity = v;
				}
				return i;
			}
			case 22: return GetGore(Main.gore[a], b);
			case 23: SetGore(Main.gore[a], b, args[0]); return 0;
			case 30: Pack(_npc, (NpcHitCtx*)args); return 0;
			case 31: return GetNpc(Main.npc[a], b, args[0]);
			case 32: SetNpc(Main.npc[a], b, args[0], args[1], args[2]); return 0;
			case 33: Main.npc[a].AddBuff(b, args[0]); return 0;
			case 40: return Call(a, b);
			case 41: return CallWith(a, args);
			default: throw new InvalidOperationException("npc hit: unknown op " + op);
			}
		}
	}

	private static bool Run(NPC n, int hitDirection, double dmg, int flags)
	{
		NpcHitCtx c;
		Pack(n, &c);
		NPC sn = _npc; Exception se = _pending;
		_npc = n; _pending = null;
		int status;
		Exception e;
		try
		{
			status = trs_npc_hit_effect(&c, hitDirection, dmg, flags, _opPtr);
			e = _pending;
		}
		finally
		{
			_npc = sn; _pending = se;
		}
		if (status == 4) { Declined++; return false; }
		Calls++;
		if (status == 2 && e != null) ExceptionDispatchInfo.Capture(e).Throw();
		if (status == 1) { Console.WriteLine("[NPC-HIT] native call refused; managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[NPC-HIT] native call failed (status " + status + "); stays managed from now on"); _ready = 0; return false; }
		return true;
	}

	/// `NPC.HitEffect(hitDirection, dmg)`: true when the native body ran (the type is covered).
	public static bool HitEffect(NPC n, int hitDirection, double dmg) => Run(n, hitDirection, dmg, 0);

	/// The ported parts whatever the type: for the differential harness only (`tools/npc-hit-diff.sh`).
	internal static bool HitEffectUpTo(NPC n, int hitDirection, double dmg) => Run(n, hitDirection, dmg, 1);
}
