using System;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.Graphics.Shaders;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 42 unit 55 (mount; plans/61 unit 44c): the native bodies of Mount.Dismount, SetMount, TryDismount, CheckMountBuff and
// TryEarlyDismount are in rust/crates/terraria_rs/src/player/u55_mount.rs. The rewriter mode `mount-unit-boundaries` wraps
// the managed methods to the RunMount* hooks below, which run the native entry when the mount is the player's own
// (`mountedPlayer.mount == this`), and CALL 861 runs the host's part of those bodies (one op per call, in pristine order).
internal static class MountCall
{
	internal const int Fx = 861;
	internal const int FxStopPetting = 0, FxSpawnDust = 1, FxShadows = 2, FxPalChilletSound = 3, FxAchievement = 4;
	// Unit 45 (UpdateFrame / UpdateEffects): one pristine presentation block each (player.rs MOUNT_FX_*).
	internal const int FrameLight = 5, FrameFairyLight = 6, FrameGoat = 7, FrameBlaze = 8, FrameFlame = 9, FrameBasilisk = 10, FrameGolf = 11,
		EffectWitchBroom = 13, EffectGemMinecart = 14, EffectUnicornAchievement = 16, EffectWind = 17,
		EffectFishronLight = 18, EffectSparkleTrail = 19, EffectLavaTrail = 20, EffectLightLine = 21, EffectSteam = 22, EffectExhaust = 23,
		EffectConfetti = 24, EffectFairy = 25, EffectRollerSkates = 26;
	// Unit 46 (ops 12 and 15 retired: the super cart laser and the Scutlix targeting are native).
	internal const int ChaseMask = 27, CallAim = 28, CallUse = 29, LaserMask = 30, LaserHit = 31, LightTile = 32, DrillTargetBlocks = 33,
		DrillTargetWalls = 34, DrillAltar = 35, DrillDust = 36, DrillSmoothSlope = 37;
	// Unit 47 (the minecart track): the mount delegates of the track block, and FrameTrack's world writes.
	internal const int TrackLanding = 38, TrackJumpSound = 39, TrackBumperSound = 40, FrameTrackApply = 41;
	// Unit 48: Hurt's dismount check reads the reason's source projectile (the rest is native).
	internal const int ReasonSourceProjectile = 42, HookCartType = 43, HookSparks = 44;
}

internal static unsafe partial class PlayerBridge
{
	internal const int MountCallFirst = 861, MountCallLast = 861;

	private static Action<Mount, Player, bool> _mountDoSpawnDust;

	private static bool ExecuteMountCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		if (id != MountCall.Fx) return false;
		switch (c.Ints[1])
		{
			case MountCall.FxStopPetting:
				if (p.petting.isPetting && p.petting.mount) p.StopPettingAnimal();
				return true;
			case MountCall.FxSpawnDust:
				if (_mountDoSpawnDust == null)
				{
					MethodInfo m = typeof(Mount).GetMethod("DoSpawnDust", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
					_mountDoSpawnDust = (Action<Mount, Player, bool>)Delegate.CreateDelegate(typeof(Action<Mount, Player, bool>), m);
				}
				_mountDoSpawnDust(p.mount, p, c.Ints[2] != 0);
				return true;
			case MountCall.FxShadows:
				for (int i = 0; i < p.shadowPos.Length; i++)
				{
					p.shadowPos[i].X += c.Floats[0];
					p.shadowPos[i].Y += c.Floats[1];
					p.shadowPos[i].X -= c.Floats[2];
					p.shadowPos[i].Y -= c.Floats[3];
				}
				return true;
			case MountCall.FxPalChilletSound:
				SoundEngine.PlaySound(SoundID.PalChillet, p.Center);
				return true;
			case MountCall.FxAchievement:
				AchievementsHelper.NotifyProgressionEvent(c.Ints[2]);
				return true;
			case MountCall.TrackLanding:
			{
				// Inside TrackCollision (pristine Minecart.cs 840-845): the cart's caller had scaled the velocity.
				Vector2 keep = p.velocity, position = new Vector2(c.Floats[0], c.Floats[1]);
				p.velocity = new Vector2(c.Floats[2], c.Floats[3]);
				DelegateMethods.Minecart.rotation = c.Floats[4];
				DelegateMethods.Minecart.rotationOrigin = new Vector2(c.Floats[5], c.Floats[6]);
				for (int k = 0; k < c.Ints[2]; k++)
				{
					p.mount.Delegations.MinecartLandingSound(p, position, p.width, p.height);
					Minecart.WheelSparks(p.mount.Delegations.MinecartDust, position, p.width, p.height, 10, p.MinecartSettings);
				}
				p.velocity = keep;
				return true;
			}
			case MountCall.TrackJumpSound:
				p.mount.Delegations.MinecartJumpingSound(p, p.position, p.width, p.height);
				return true;
			case MountCall.TrackBumperSound:
				p.mount.Delegations.MinecartBumperSound(p, p.position, p.width, p.height);
				return true;
			case MountCall.ReasonSourceProjectile:
			{
				int? t = HurtReason(c.Ints[2])?.SourceProjectileType;
				result->IntValue = t ?? -1;
				return true;
			}
			case MountCall.HookCartType:
			{
				// GrappleMovement (pristine 22866-22870): the cart the hook mounts.
				int num4 = 13;
				Item it = p.miscEquips[2];
				if (it.stack > 0 && it.mountType >= 0 && MountID.Sets.Cart[it.mountType] && (!it.expertOnly || Main.expertMode)) num4 = it.mountType;
				result->IntValue = num4;
				return true;
			}
			case MountCall.HookSparks:
				DelegateMethods.Minecart.rotation = c.Floats[0];
				DelegateMethods.Minecart.rotationOrigin = new Vector2(c.Floats[1], c.Floats[2]);
				Minecart.WheelSparks(p.mount.Delegations.MinecartDust, p.position, p.width, p.height, c.Ints[2], p.MinecartSettings);
				return true;
			case MountCall.FrameTrackApply:
			{
				int i = c.Ints[2], j = c.Ints[3], bits = c.Ints[6];
				if ((bits & 1) != 0)
				{
					Tile t = Main.tile[i, j];
					if (t == null) { t = new Tile(); Main.tile[i, j] = t; }
					t.frameX = (short)c.Ints[4];
					t.frameY = (short)c.Ints[5];
				}
				if ((bits & 2) != 0) WorldGen.KillTile(i, j, fail: true);
				SetBool(result, c.Ints[7] != 0);
				InvalidateContext();
				return true;
			}
			default:
				return MountEffect(p, p.mount, c.Ints[1], c.Ints[2], c.Ints[3], new Vector2(c.Floats[0], c.Floats[1]), c.Floats[2], c.Floats[3], result);
		}
	}

	private static readonly Dictionary<string, Delegate> _mountMethods = new Dictionary<string, Delegate>();

	/// A Mount method by name (private ones included), as a delegate of type T (open instance or static).
	private static T MountMethod<T>(string name) where T : Delegate
	{
		if (_mountMethods.TryGetValue(name, out Delegate d)) return (T)d;
		MethodInfo m = typeof(Mount).GetMethod(name, BindingFlags.Instance | BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
		d = Delegate.CreateDelegate(typeof(T), m);
		_mountMethods[name] = d;
		return (T)d;
	}

	/// Unit 45: the pristine dust / light / particle blocks of UpdateFrame and UpdateEffects (Mount.cs), at the place the
	/// native body yields them; `mountedPlayer` is p, `velocity` UpdateFrame's argument.
	private static bool MountEffect(Player mountedPlayer, Mount m, int op, int a, int b, Vector2 velocity, float f2, float f3, NativePlayerHostResult* result)
	{
		switch (op)
		{
			case MountCall.FrameLight:
			{
				Point point = mountedPlayer.Center.ToTileCoordinates();
				Lighting.AddLight(point.X, point.Y, m._data.lightColor.X, m._data.lightColor.Y, m._data.lightColor.Z);
				return true;
			}
			case MountCall.FrameFairyLight:
			{
				Point point2 = mountedPlayer.Center.ToTileCoordinates();
				Vector3 vector8 = Projectile.GetFairyQueenWeaponsColorFull(mountedPlayer.whoAmI, mountedPlayer.Center, 0.41f, 1f, 0.1f).ToVector3() * 0.55f;
				Lighting.AddLight(point2.X, point2.Y, vector8.X, vector8.Y, vector8.Z);
				return true;
			}
			case MountCall.FrameGoat:
			{
				if ((a & 1) != 0)
				{
					int type = 6;
					if (m._type == 10)
					{
						type = Utils.SelectRandom<int>(Main.rand, 176, 177, 179);
					}
					Vector2 vector9 = mountedPlayer.Center + new Vector2(mountedPlayer.width * mountedPlayer.direction, 0f);
					Vector2 vector10 = new Vector2(40f, 30f);
					float num21 = MathF.PI * 2f * Main.rand.NextFloat();
					for (float num22 = 0f; num22 < 14f; num22++)
					{
						Dust dust5 = Main.dust[Dust.NewDust(vector9, 0, 0, type)];
						Vector2 vector11 = Vector2.UnitY.RotatedBy(num22 * (MathF.PI * 2f) / 14f + num21);
						vector11 *= 0.2f * (float)m._frameExtra;
						dust5.position = vector9 + vector11 * vector10;
						dust5.velocity = vector11 + new Vector2(m.RunSpeed - (float)(Math.Sign(velocity.X) * m._frameExtra * 2), 0f);
						dust5.noGravity = true;
						if (m._type == 47)
						{
							dust5.noLightEmittance = true;
						}
						dust5.scale = 1f + Main.rand.NextFloat() * 0.8f;
						dust5.fadeIn = Main.rand.NextFloat() * 2f;
						dust5.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMount, mountedPlayer);
					}
				}
				if ((a & 2) != 0)
				{
					Dust obj3 = Main.dust[Dust.NewDust(mountedPlayer.position, mountedPlayer.width, mountedPlayer.height, Utils.SelectRandom<int>(Main.rand, 176, 177, 179))];
					obj3.velocity = Vector2.Zero;
					obj3.noGravity = true;
					obj3.scale = 0.5f + Main.rand.NextFloat() * 0.8f;
					obj3.fadeIn = 1f + Main.rand.NextFloat() * 2f;
					obj3.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMount, mountedPlayer);
				}
				if ((a & 4) != 0)
				{
					int num23 = (int)mountedPlayer.Center.X / 16;
					int num24 = (int)(mountedPlayer.position.Y + (float)mountedPlayer.height - 1f) / 16;
					Tile tile = Main.tile[num23, num24 + 1];
					if (tile != null && tile.active() && tile.liquid == 0 && WorldGen.SolidTileAllowBottomSlope(num23, num24 + 1))
					{
						ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, ParticleOrchestraType.WallOfFleshGoatMountFlames, new ParticleOrchestraSettings
						{
							PositionInWorld = new Vector2(num23 * 16 + 8, num24 * 16 + 16)
						}, mountedPlayer.whoAmI);
					}
				}
				return true;
			}
			case MountCall.FrameBlaze:
			{
				if (a != 0)
				{
					Vector2 vector2 = mountedPlayer.Center + new Vector2(mountedPlayer.width * mountedPlayer.direction, 0f);
					Vector2 vector3 = new Vector2(40f, 30f);
					float num5 = MathF.PI * 2f * Main.rand.NextFloat();
					for (float num6 = 0f; num6 < 20f; num6++)
					{
						Dust dust2 = Main.dust[Dust.NewDust(vector2, 0, 0, 228)];
						Vector2 vector4 = Vector2.UnitY.RotatedBy(num6 * (MathF.PI * 2f) / 20f + num5);
						vector4 *= 0.8f;
						dust2.position = vector2 + vector4 * vector3;
						dust2.velocity = vector4 + new Vector2(m.RunSpeed - (float)Math.Sign(velocity.Length()), 0f);
						if (velocity.X > 0f)
						{
							dust2.velocity.X *= -1f;
						}
						if (Main.rand.Next(2) == 0)
						{
							dust2.velocity *= 0.5f;
						}
						dust2.noGravity = true;
						dust2.scale = 1.5f + Main.rand.NextFloat() * 0.8f;
						dust2.fadeIn = 0f;
						dust2.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMount, mountedPlayer);
					}
				}
				if (Main.rand.Next(b) == 0)
				{
					int num8 = 22;
					int num9 = mountedPlayer.width / 2 + 10;
					Vector2 bottom = mountedPlayer.Bottom;
					bottom.X -= num9;
					bottom.Y -= num8 - 6;
					Dust obj2 = Main.dust[Dust.NewDust(bottom, num9 * 2, num8, 228)];
					obj2.velocity = Vector2.Zero;
					obj2.noGravity = true;
					obj2.noLight = true;
					obj2.scale = 0.25f + Main.rand.NextFloat() * 0.8f;
					obj2.fadeIn = 0.5f + Main.rand.NextFloat() * 2f;
					obj2.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMount, mountedPlayer);
				}
				return true;
			}
			case MountCall.FrameFlame:
			{
				if (a != 0)
				{
					Vector2 vector5 = mountedPlayer.Center + new Vector2(mountedPlayer.width * mountedPlayer.direction, 0f);
					Vector2 vector6 = new Vector2(40f, 30f);
					float num17 = MathF.PI * 2f * Main.rand.NextFloat();
					for (float num18 = 0f; num18 < 20f; num18++)
					{
						Dust dust3 = Main.dust[Dust.NewDust(vector5, 0, 0, 6)];
						Vector2 vector7 = Vector2.UnitY.RotatedBy(num18 * (MathF.PI * 2f) / 20f + num17);
						vector7 *= 0.8f;
						dust3.position = vector5 + vector7 * vector6;
						dust3.velocity = vector7 + new Vector2(m.RunSpeed - (float)Math.Sign(velocity.Length()), 0f);
						if (velocity.X > 0f)
						{
							dust3.velocity.X *= -1f;
						}
						if (Main.rand.Next(2) == 0)
						{
							dust3.velocity *= 0.5f;
						}
						dust3.noGravity = true;
						dust3.scale = 1.5f + Main.rand.NextFloat() * 0.8f;
						dust3.fadeIn = 0f;
						dust3.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMount, mountedPlayer);
					}
				}
				if (b != 0)
				{
					int num19 = Utils.SelectRandom(Main.rand, new short[3] { 6, 6, 31 });
					int num20 = 6;
					Dust dust4 = Main.dust[Dust.NewDust(mountedPlayer.Center - new Vector2(num20, num20 - 12), num20 * 2, num20 * 2, num19)];
					dust4.velocity = mountedPlayer.velocity * 0.1f;
					if (Main.rand.Next(2) == 0)
					{
						dust4.noGravity = true;
					}
					dust4.scale = 0.7f + Main.rand.NextFloat() * 0.8f;
					if (Main.rand.Next(3) == 0)
					{
						dust4.fadeIn = 0.1f;
					}
					if (num19 == 31)
					{
						dust4.noGravity = true;
						dust4.scale *= 1.5f;
						dust4.fadeIn = 0.2f;
					}
					dust4.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMount, mountedPlayer);
				}
				return true;
			}
			case MountCall.FrameBasilisk:
			{
				float num = Math.Sign(mountedPlayer.velocity.X);
				float num2 = 12f;
				float num3 = 40f;
				if ((double)mountedPlayer.position.Y > Main.worldSurface * 16.0 + 160.0)
				{
					Lighting.AddLight(mountedPlayer.Center, 0.5f, 0.1f, 0.1f);
				}
				if ((a & 1) != 0)
				{
					for (int i = 0; i < 2; i++)
					{
						Dust obj = Main.dust[Dust.NewDust(mountedPlayer.BottomLeft, mountedPlayer.width, 6, 31)];
						obj.velocity = new Vector2(velocity.X * 0.15f, Main.rand.NextFloat() * -2f);
						obj.noLight = true;
						obj.scale = 0.5f + Main.rand.NextFloat() * 0.8f;
						obj.fadeIn = 0.5f + Main.rand.NextFloat() * 1f;
						obj.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMount, mountedPlayer);
					}
					if (mountedPlayer.cMount == 0)
					{
						mountedPlayer.position += new Vector2(num * 24f, 0f);
						mountedPlayer.FloorVisuals(Falling: true);
						mountedPlayer.position -= new Vector2(num * 24f, 0f);
					}
				}
				if ((a & 2) == 0) return true;
				for (int j = 0; j < (int)(3f * mountedPlayer.basiliskCharge); j++)
				{
					Dust dust = Main.dust[Dust.NewDust(mountedPlayer.BottomLeft, mountedPlayer.width, 6, 6)];
					Vector2 vector = mountedPlayer.Center + new Vector2(num * num3, num2);
					dust.position = mountedPlayer.Center + new Vector2(num * (num3 - 2f), num2 - 6f + Main.rand.NextFloat() * 12f);
					dust.velocity = (dust.position - vector).SafeNormalize(Vector2.Zero) * (3.5f + Main.rand.NextFloat() * 0.5f);
					if (dust.velocity.Y < 0f)
					{
						dust.velocity.Y *= 1f + 2f * Main.rand.NextFloat();
					}
					dust.velocity += mountedPlayer.velocity * 0.55f;
					dust.velocity *= mountedPlayer.velocity.Length() / m.RunSpeed;
					dust.velocity *= mountedPlayer.basiliskCharge;
					dust.noGravity = true;
					dust.noLight = true;
					dust.scale = 0.5f + Main.rand.NextFloat() * 0.8f;
					dust.fadeIn = 0.5f + Main.rand.NextFloat() * 1f;
					dust.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMount, mountedPlayer);
				}
				return true;
			}
			case MountCall.FrameGolf:
			{
				int state = a;
				var wheel = MountMethod<Action<Player, Vector2>>("EmitGolfCartWheelDust");
				if (state != 2 && state != 0 && state != 3 && state != 4)
				{
					wheel(mountedPlayer, mountedPlayer.Bottom + new Vector2(mountedPlayer.direction * -20, 0f));
					wheel(mountedPlayer, mountedPlayer.Bottom + new Vector2(mountedPlayer.direction * 20, 0f));
				}
				MountMethod<Action<Vector2, int>>("EmitGolfCartlight")(mountedPlayer.Bottom + new Vector2(mountedPlayer.direction * 40, -20f), mountedPlayer.direction);
				return true;
			}
			case MountCall.EffectWitchBroom:
			{
				var origin = MountMethod<Func<Mount, Player, Vector2>>("GetWitchBroomTrinketOriginOffset");
				var rotation = MountMethod<Func<Mount, Player, float>>("GetWitchBroomTrinketRotation");
				Vector2 pos3 = mountedPlayer.Center + origin(m, mountedPlayer) + (rotation(m, mountedPlayer) + MathF.PI / 2f).ToRotationVector2() * 11f;
				Vector3 rgb = new Vector3(1f, 0.75f, 0.5f) * 0.85f;
				Vector2 vector11 = mountedPlayer.RotatedRelativePoint(pos3);
				Lighting.AddLight(vector11, rgb);
				if (Main.rand.Next(45) == 0)
				{
					Vector2 vector12 = Main.rand.NextVector2Circular(4f, 4f);
					Dust dust3 = Dust.NewDustPerfect(vector11 + vector12, 43, Vector2.Zero, 254, new Color(255, 255, 0, 255), 0.3f);
					if (vector12 != Vector2.Zero)
					{
						dust3.velocity = vector11.DirectionTo(dust3.position) * 0.2f;
					}
					dust3.fadeIn = 0.3f;
					dust3.noLightEmittance = true;
					dust3.customData = mountedPlayer;
					dust3.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMount, mountedPlayer);
				}
				float num13 = 0.1f;
				num13 += mountedPlayer.velocity.Length() / 30f;
				Vector2 pos4 = mountedPlayer.Center + new Vector2(18f - 20f * Main.rand.NextFloat() * (float)mountedPlayer.direction, 12f);
				Vector2 pos5 = mountedPlayer.Center + new Vector2(52 * mountedPlayer.direction, -6f);
				pos4 = mountedPlayer.RotatedRelativePoint(pos4);
				pos5 = mountedPlayer.RotatedRelativePoint(pos5);
				if (!(Main.rand.NextFloat() <= num13))
				{
					return true;
				}
				float num14 = Main.rand.NextFloat();
				for (float num15 = 0f; num15 < 1f; num15 += 0.125f)
				{
					if (Main.rand.Next(15) == 0)
					{
						Vector2 spinningpoint = (MathF.PI * 2f * num15 + num14).ToRotationVector2() * new Vector2(0.5f, 1f) * 4f;
						spinningpoint = spinningpoint.RotatedBy(mountedPlayer.fullRotation);
						Dust dust4 = Dust.NewDustPerfect(pos4 + spinningpoint, 43, Vector2.Zero, 254, new Color(255, 255, 0, 255), 0.3f);
						dust4.velocity = spinningpoint * 0.025f + pos5.DirectionTo(dust4.position) * 0.5f;
						dust4.fadeIn = 0.3f;
						dust4.noLightEmittance = true;
						dust4.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMount, mountedPlayer);
					}
				}
				return true;
			}
			case MountCall.EffectGemMinecart:
				MountMethod<Action<Mount, Player, int>>("DoGemMinecartEffect")(m, mountedPlayer, a);
				return true;
			case MountCall.EffectUnicornAchievement:
				AchievementsHelper.HandleSpecialEvent(mountedPlayer, 5);
				return true;
			case MountCall.EffectWind:
				result->IntValue = WorldGen.InAPlaceWithWind(mountedPlayer.position, mountedPlayer.width, mountedPlayer.height) ? 1 : 0;
				return true;
			case MountCall.EffectFishronLight:
			{
				Vector3 vector10 = Colors.CurrentLiquidColor.ToVector3();
				vector10 *= 0.4f;
				Point point = (mountedPlayer.Center + Vector2.UnitX * mountedPlayer.direction * 20f + mountedPlayer.velocity * 10f).ToTileCoordinates();
				if (!WorldGen.SolidTile(point.X, point.Y))
				{
					Lighting.AddLight(point.X, point.Y, vector10.X, vector10.Y, vector10.Z);
				}
				else
				{
					Lighting.AddLight(mountedPlayer.Center + Vector2.UnitX * mountedPlayer.direction * 20f, vector10.X, vector10.Y, vector10.Z);
				}
				return true;
			}
			case MountCall.EffectSparkleTrail:
			{
				Vector3 vector5 = new Vector3(0.4f, 0.12f, 0.15f);
				float num8 = 1f + Math.Abs(mountedPlayer.velocity.X) / m.RunSpeed * 2.5f;
				int num9 = Math.Sign(mountedPlayer.velocity.X);
				if (num9 == 0)
				{
					num9 = mountedPlayer.direction;
				}
				vector5 *= num8;
				Lighting.AddLight(mountedPlayer.Center, vector5.X, vector5.Y, vector5.Z);
				Lighting.AddLight(mountedPlayer.Top, vector5.X, vector5.Y, vector5.Z);
				Lighting.AddLight(mountedPlayer.Bottom, vector5.X, vector5.Y, vector5.Z);
				Lighting.AddLight(mountedPlayer.Left, vector5.X, vector5.Y, vector5.Z);
				Lighting.AddLight(mountedPlayer.Right, vector5.X, vector5.Y, vector5.Z);
				float num10 = -24f;
				if (mountedPlayer.direction != num9)
				{
					num10 = -22f;
				}
				if (num9 == -1)
				{
					num10++;
				}
				Vector2 vector6 = new Vector2(num10 * (float)num9, -19f).RotatedBy(mountedPlayer.fullRotation);
				Vector2 vector7 = new Vector2(MathHelper.Lerp(0f, -8f, mountedPlayer.fullRotation / (MathF.PI / 4f)), MathHelper.Lerp(0f, 2f, Math.Abs(mountedPlayer.fullRotation / (MathF.PI / 4f)))).RotatedBy(mountedPlayer.fullRotation);
				if (num9 == Math.Sign(mountedPlayer.fullRotation))
				{
					vector7 *= MathHelper.Lerp(1f, 0.6f, Math.Abs(mountedPlayer.fullRotation / (MathF.PI / 4f)));
				}
				Vector2 vector8 = mountedPlayer.Bottom + vector6 + vector7;
				Vector2 vector9 = mountedPlayer.oldPosition + mountedPlayer.Size * new Vector2(0.5f, 1f) + vector6 + vector7;
				if (Vector2.Distance(vector8, vector9) > 3f)
				{
					int num11 = (int)Vector2.Distance(vector8, vector9) / 3;
					if (Vector2.Distance(vector8, vector9) % 3f != 0f)
					{
						num11++;
					}
					for (float num12 = 1f; num12 <= (float)num11; num12++)
					{
						Dust obj = Main.dust[Dust.NewDust(mountedPlayer.Center, 0, 0, 182)];
						obj.position = Vector2.Lerp(vector9, vector8, num12 / (float)num11);
						obj.noGravity = true;
						obj.velocity = Vector2.Zero;
						obj.customData = mountedPlayer;
						obj.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMinecart, mountedPlayer);
					}
				}
				else
				{
					Dust obj2 = Main.dust[Dust.NewDust(mountedPlayer.Center, 0, 0, 182)];
					obj2.position = vector8;
					obj2.noGravity = true;
					obj2.velocity = Vector2.Zero;
					obj2.customData = mountedPlayer;
					obj2.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMinecart, mountedPlayer);
				}
				return true;
			}
			case MountCall.EffectLavaTrail:
			{
				Vector2 vector2 = mountedPlayer.Center + new Vector2(20f, 10f) * mountedPlayer.Directions;
				Vector2 pos = vector2 + mountedPlayer.velocity;
				Vector2 pos2 = vector2 + new Vector2(-1f, -0.5f) * mountedPlayer.Directions;
				vector2 = mountedPlayer.RotatedRelativePoint(vector2);
				pos = mountedPlayer.RotatedRelativePoint(pos);
				pos2 = mountedPlayer.RotatedRelativePoint(pos2);
				Vector2 value = mountedPlayer.shadowPos[2] - mountedPlayer.position + vector2;
				Vector2 vector3 = pos - vector2;
				vector2 += vector3;
				value += vector3;
				Vector2 vector4 = pos - pos2;
				float num6 = MathHelper.Clamp(mountedPlayer.velocity.Length() / 5f, 0f, 1f);
				for (float num7 = 0f; num7 <= 1f; num7 += 0.1f)
				{
					if (!(Main.rand.NextFloat() < num6))
					{
						Dust dust2 = Dust.NewDustPerfect(Vector2.Lerp(value, vector2, num7), 65, Main.rand.NextVector2Circular(0.5f, 0.5f) * num6);
						dust2.scale = 0.6f;
						dust2.fadeIn = 0f;
						dust2.customData = mountedPlayer;
						dust2.velocity *= -1f;
						dust2.noGravity = true;
						dust2.velocity -= vector4;
						dust2.shader = GameShaders.Armor.GetSecondaryShader(mountedPlayer.cMinecart, mountedPlayer);
						if (Main.rand.Next(10) == 0)
						{
							dust2.fadeIn = 1.3f;
							dust2.velocity = Main.rand.NextVector2Circular(3f, 3f) * num6;
						}
					}
				}
				return true;
			}
			case MountCall.EffectLightLine:
				DelegateMethods.v3_1 = new Vector3(0.1f, 0.3f, 1f) * 0.4f;
				Utils.PlotTileLine(mountedPlayer.MountedCenter, mountedPlayer.MountedCenter + mountedPlayer.velocity * 6f, 40f, DelegateMethods.CastLightOpen);
				Utils.PlotTileLine(mountedPlayer.Left, mountedPlayer.Right, 40f, DelegateMethods.CastLightOpen);
				return true;
			case MountCall.EffectSteam:
				MountMethod<Action<Mount, Player, int>>("DoSteamMinecartEffect")(m, mountedPlayer, a);
				return true;
			case MountCall.EffectExhaust:
				MountMethod<Action<Mount, Player, int>>("DoExhaustMinecartEffect")(m, mountedPlayer, a);
				return true;
			case MountCall.EffectConfetti:
				MountMethod<Action<Mount, Player>>("DoConfettiMinecartEffect")(m, mountedPlayer);
				return true;
			case MountCall.EffectFairy:
			{
				bool flag = Main.rand.Next(15) == 0;
				if ((int)Main.timeForVisualEffects % 2 == 0 && (flag || (float)(Main.rand.Next(6) + 1) < mountedPlayer.velocity.Length()))
				{
					Color fairyQueenWeaponsColorFull = Projectile.GetFairyQueenWeaponsColorFull(mountedPlayer.whoAmI, mountedPlayer.Center, 0.41f, 1f, 0.45f, 1f, 0.7f);
					Color fairyQueenWeaponsColorFull2 = Projectile.GetFairyQueenWeaponsColorFull(mountedPlayer.whoAmI, mountedPlayer.Center, 0.41f, 1f, 0f, 1f, 0.7f);
					Dust dust = Dust.NewDustDirect(mountedPlayer.Center, 0, 0, 278, 0f, 0f, 200, Color.Lerp(fairyQueenWeaponsColorFull, fairyQueenWeaponsColorFull2, Main.rand.NextFloat()), 0.65f);
					dust.position = mountedPlayer.Center + new Vector2(0f, -2f);
					if (flag)
					{
						dust.velocity *= 0.4f;
					}
					else
					{
						dust.velocity *= 0.04f * mountedPlayer.velocity.Length();
					}
					dust.velocity += mountedPlayer.velocity * 0.3f;
					dust.position += mountedPlayer.velocity * 0.7f;
					dust.position += (Main.rand.NextFloat() * (MathF.PI * 2f)).ToRotationVector2() * Main.rand.NextFloat() * 2f;
					dust.noGravity = true;
					dust.noLight = true;
				}
				return true;
			}
			case MountCall.ChaseMask:
			case MountCall.LaserMask:
			{
				// A bit set over Main.npc: CanBeChasedBy (the Scutlix), or the laser's pre-filter (CastSuperCartLaser 5281).
				for (int k = 0; k < 8; k++) result->Ints[k] = 0;
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					NPC n = Main.npc[i];
					bool on = op == MountCall.ChaseMask ? n.CanBeChasedBy(m) : n.active && n.immune[mountedPlayer.whoAmI] <= 0 && !n.dontTakeDamage && n.CanBeChasedBy(mountedPlayer);
					if (on) result->Ints[i / 32] |= 1 << (i % 32);
				}
				return true;
			}
			case MountCall.CallAim:
				m.AimAbility(mountedPlayer, velocity);
				return true;
			case MountCall.CallUse:
				m.UseAbility(mountedPlayer, velocity, a != 0);
				InvalidateContext();
				return true;
			case MountCall.LaserHit:
			{
				// CastSuperCartLaser's hit (pristine 5291-5297): the projectile strikes NPC a from the mech point.
				NPC nPC = Main.npc[a];
				Vector2 point = velocity;
				Vector2 v = new Vector2(f2, f3);
				int num4 = Projectile.NewProjectile(m.GetProjectileSpawnSource(mountedPlayer), point.X, point.Y, v.X, v.Y, 591, 0, 0f, mountedPlayer.whoAmI, mountedPlayer.whoAmI);
				Main.projectile[num4].Center = nPC.Center;
				Main.projectile[num4].damage = 60;
				Main.projectile[num4].Damage();
				Main.projectile[num4].damage = 0;
				Main.projectile[num4].Center = point;
				InvalidateContext(); NpcBridge.InvalidateContext();
				return true;
			}
			case MountCall.LightTile:
				Lighting.AddLight(a, b, velocity.X, velocity.Y, f2);
				return true;
			case MountCall.DrillTargetBlocks:
			case MountCall.DrillTargetWalls:
			{
				var cursor = MountMethod<Func<Mount, Player, Mount.DrillMountData, Point16>>(op == MountCall.DrillTargetBlocks ? "DrillSmartCursor_Blocks" : "DrillSmartCursor_Walls");
				Point16 point = cursor(m, mountedPlayer, (Mount.DrillMountData)m._mountSpecificData);
				result->Ints[0] = point.X; result->Ints[1] = point.Y;
				return true;
			}
			case MountCall.DrillAltar:
				result->IntValue = WorldGen.InWorld(a, b) && Main.tile[a, b] != null && Main.tile[a, b].type == 26 && !Main.hardMode ? 1 : 0;
				return true;
			case MountCall.DrillDust:
			{
				// UseDrill 3121-3130 / 3176-3185: two dust from the target tile's centre (Main.rand draws).
				Vector2 vector = new Vector2((float)(a << 4) + 8f, (float)(b << 4) + 8f);
				float num = (vector - mountedPlayer.Center).ToRotation();
				for (int k = 0; k < 2; k++)
				{
					float num2 = num + ((Main.rand.Next(2) == 1) ? (-1f) : 1f) * (MathF.PI / 2f);
					float num3 = (float)Main.rand.NextDouble() * 2f + 2f;
					Vector2 vector2 = new Vector2((float)Math.Cos(num2) * num3, (float)Math.Sin(num2) * num3);
					int num4 = Dust.NewDust(vector, 0, 0, 230, vector2.X, vector2.Y);
					Main.dust[num4].noGravity = true;
					Main.dust[num4].customData = mountedPlayer;
				}
				return true;
			}
			case MountCall.DrillSmoothSlope:
				Tile.SmoothSlope(a, b, applyToNeighbors: true, sync: true);
				return true;
			case MountCall.EffectRollerSkates:
				mountedPlayer.MinecartSettings.MagnetOffset.Y -= 5f;
				mountedPlayer.MinecartSettings.MinecartTextureWidth = 4f;
				mountedPlayer.MinecartSettings.MagnetOffset.X = 2f;
				mountedPlayer.MinecartSettings.WheelOffset.X = 4f;
				mountedPlayer.doorHelper.AllowOpeningDoorsByVelocityAloneForATime(60);
				return true;
			default:
				return false;
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// The hooks of the Mount wrappers. Native only for the player's own mount; any other (a Mount object not on that
	// player) runs managed and counts as managed.

	private static bool OwnMount(Mount mount, Player p) => p != null && p.mount == mount;

	internal static void RunMountVoid(Mount mount, Player p, int entry, Action<Player> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(p); return; }
		NativeNpcCommand args = default;
		if (!OwnMount(mount, p)) { _managed[entry]++; managed(p); return; }
		if (!TryEntry(p, entry, ref args, out _)) managed(p);
	}

	internal static void RunMountVoidBool(Mount mount, Player p, int entry, bool a, Action<Player, bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(p, a); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a ? 1 : 0;
		if (!OwnMount(mount, p)) { _managed[entry]++; managed(p, a); return; }
		if (!TryEntry(p, entry, ref args, out _)) managed(p, a);
	}

	internal static void RunMountVoidIntPlayer(Mount mount, int a, Player p, int entry, Action<int, Player> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(a, p); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a;
		if (!OwnMount(mount, p)) { _managed[entry]++; managed(a, p); return; }
		if (!TryEntry(p, entry, ref args, out _)) managed(a, p);
	}

	internal static void RunMountFrame(Mount mount, Player p, int state, Vector2 velocity, int entry, Action<Player, int, Vector2> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(p, state, velocity); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = state; args.Floats[0] = velocity.X; args.Floats[1] = velocity.Y;
		if (!OwnMount(mount, p)) { _managed[entry]++; managed(p, state, velocity); return; }
		if (!TryEntry(p, entry, ref args, out _)) managed(p, state, velocity);
	}

	internal static void RunMountVoidBool2(Mount mount, Player p, bool a, bool b, int entry, Action<Player, bool, bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(p, a, b); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a ? 1 : 0; args.Ints[1] = b ? 1 : 0;
		if (!OwnMount(mount, p)) { _managed[entry]++; managed(p, a, b); return; }
		if (!TryEntry(p, entry, ref args, out _)) managed(p, a, b);
	}

	internal static void RunMountUseAbility(Mount mount, Player p, Vector2 mouse, bool toggleOn, int entry, Action<Player, Vector2, bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(p, mouse, toggleOn); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = toggleOn ? 1 : 0; args.Floats[0] = mouse.X; args.Floats[1] = mouse.Y;
		if (!OwnMount(mount, p)) { _managed[entry]++; managed(p, mouse, toggleOn); return; }
		if (!TryEntry(p, entry, ref args, out _)) managed(p, mouse, toggleOn);
	}

	internal static bool RunMountAimAbility(Mount mount, Player p, Vector2 mouse, int entry, Func<Player, Vector2, bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); return managed(p, mouse); }
		NativeNpcCommand args = default;
		args.Floats[0] = mouse.X; args.Floats[1] = mouse.Y;
		if (!OwnMount(mount, p)) { _managed[entry]++; return managed(p, mouse); }
		if (!TryEntry(p, entry, ref args, out NativeNpcCommand done)) return managed(p, mouse);
		return done.Ints[0] != 0;
	}

	internal static bool RunMountRetBool(Mount mount, Player p, int entry, Func<Player, bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); return managed(p); }
		NativeNpcCommand args = default;
		if (!OwnMount(mount, p)) { _managed[entry]++; return managed(p); }
		if (!TryEntry(p, entry, ref args, out NativeNpcCommand done)) return managed(p);
		return done.Ints[0] != 0;
	}
}
