using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 8 (the teleporting casters), the host side of rust/crates/terraria_rs/src/npc/ai_008.rs (ids 800..899).
// The bodies are the pristine statements of the `aiStyle == 8` block of NPC.AI() (NPC.cs 20882) for the parts that
// touch dust, light, sound, the world or spawning. Also the small helpers the other styles ported with it share
// (StyleKit*: HitEffect and the context-row refresh).
internal static unsafe partial class NpcBridge
{
	private const int Style8PresentationTeleportFx = 800, Style8PresentationItem8 = 801, Style8PresentationAmbient = 802;
	private const int Style8ServiceTeleportSearch = 800, Style8ServiceSpiritCast = 801, Style8ServiceSkeletonShot = 802, Style8ServiceBookBolt = 803, Style8ServiceRuneBolt = 804;

	private static MethodInfo _style8NearBooks, _style8FindBook;

	/// `HitEffect(c.Ints[1], c.Floats[0])` (the pristine calls use 10.0, 1337.0 and 9999.0, all exact in float).
	private static void StyleKitHitEffect(NPC npc, ref NativeNpcCommand c)
	{
		npc.HitEffect(c.Ints[1], c.Floats[0]);
	}

	/// Repack `Main.npc[i]` for i in c.Ints[from..to] into the context table the pump reads (the row of an NPC that
	/// updated after the table was packed, e.g. a boss part's parent).
	private static void StyleKitRefreshPeers(ref NativeNpcCommand c, int from, int to)
	{
		for (int k = from; k <= to; k++)
		{
			int i = c.Ints[k];
			if (i >= 0 && i < NpcSlots && _peers != null) PackPeer(Main.npc[i], i, ref _peers[i]);
		}
	}

	private static bool Style8TeleportNearBooks(NPC npc, Point target, int range, out Vector2 destination)
	{
		if (_style8NearBooks == null) _style8NearBooks = typeof(NPC).GetMethod("AI_AttemptToFindTeleportSpotNearBooks", BindingFlags.Instance | BindingFlags.NonPublic);
		object[] args = { target, range, null };
		bool found = (bool)_style8NearBooks.Invoke(npc, args);
		destination = (Vector2)args[2];
		return found;
	}

	private static bool Style8FindNearbyBook(Point search, int width, int height, out Point book)
	{
		if (_style8FindBook == null) _style8FindBook = typeof(NPC).GetMethod("AI_FindNearbyBook", BindingFlags.Static | BindingFlags.NonPublic);
		object[] args = { search, width, height, null, false, false };
		bool found = (bool)_style8FindBook.Invoke(null, args);
		book = (Point)args[3];
		return found;
	}

	private static void Style8TeleportDust(NPC npc)
	{
		int type = npc.type;
		for (int num71 = 0; num71 < 50; num71++)
		{
			if (type == 29 || type == 45)
			{
				int num72 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 27, 0f, 0f, 100, default(Color), Main.rand.Next(1, 3));
				Dust dust = Main.dust[num72];
				dust.velocity *= 3f;
				if (Main.dust[num72].scale > 1f) Main.dust[num72].noGravity = true;
			}
			else if (type == 32)
			{
				int num73 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 172, 0f, 0f, 100, default(Color), 1.5f);
				Dust dust = Main.dust[num73];
				dust.velocity *= 3f;
				Main.dust[num73].noGravity = true;
			}
			else if (type == 693)
			{
				Dust dust2 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 269, 0f, 0f, 100, Color.White, 1.5f);
				dust2.noLight = true;
				dust2.noGravity = true;
			}
			else if (type == 283 || type == 284)
			{
				int num74 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 173);
				Dust dust = Main.dust[num74];
				dust.velocity *= 2f;
				Main.dust[num74].scale = 1.4f;
			}
			else if (type == 285 || type == 286)
			{
				int num75 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 174, 0f, 0f, 100, default(Color), 1.5f);
				Dust dust = Main.dust[num75];
				dust.velocity *= 3f;
				Main.dust[num75].noGravity = true;
			}
			else if (type == 281 || type == 282)
			{
				int num76 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 175, 0f, 0f, 100, default(Color), 1.5f);
				Dust dust = Main.dust[num76];
				dust.velocity *= 3f;
				Main.dust[num76].noGravity = true;
			}
			else if (type == 172)
			{
				int num77 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 106, 0f, 0f, 100, default(Color), 2.5f);
				Dust dust = Main.dust[num77];
				dust.velocity *= 3f;
				Main.dust[num77].noGravity = true;
			}
			else if (type == 533)
			{
				int num78 = Dust.NewDust(npc.position, npc.width, npc.height, 27, 0f, 0f, 100, default(Color), 2.5f);
				Dust dust = Main.dust[num78];
				dust.velocity *= 3f;
				Main.dust[num78].noGravity = true;
			}
			else
			{
				int num79 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 6, 0f, 0f, 100, default(Color), 2.5f);
				Dust dust = Main.dust[num79];
				dust.velocity *= 3f;
				Main.dust[num79].noGravity = true;
			}
		}
	}

	private static void Style8Ambient(NPC npc)
	{
		int type = npc.type;
		npc.position += npc.netOffset;
		if (type == 29 || type == 45)
		{
			if (Main.rand.Next(5) == 0)
			{
				int num114 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f), npc.width, npc.height, 27, npc.velocity.X * 0.2f, npc.velocity.Y * 0.2f, 100, default(Color), 1.5f);
				Main.dust[num114].noGravity = true;
				Main.dust[num114].velocity.X *= 0.5f;
				Main.dust[num114].velocity.Y = -2f;
			}
		}
		else if (type == 32)
		{
			if (Main.rand.Next(3) != 0)
			{
				int num115 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f), npc.width, npc.height, 172, npc.velocity.X * 0.2f, npc.velocity.Y * 0.2f, 100, default(Color), 0.9f);
				Main.dust[num115].noGravity = true;
				Main.dust[num115].velocity.X *= 0.3f;
				Main.dust[num115].velocity.Y *= 0.2f;
				Main.dust[num115].velocity.Y--;
			}
		}
		else if (type == 693)
		{
			float num116 = Utils.Remap(npc.ai[0], 0f, 60f, 0f, 1f);
			num116 *= num116;
			if (num116 > 0f) Lighting.AddLight(npc.Top, num116 * 0.91f, num116 * 0.82f, num116 * 0.57f);
		}
		else if (type == 172)
		{
			int num117 = 1;
			if (npc.alpha == 255) num117 = 2;
			for (int num118 = 0; num118 < num117; num118++)
			{
				if (Main.rand.Next(255) > 255 - npc.alpha)
				{
					int num119 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f), npc.width, npc.height, 106, npc.velocity.X * 0.2f, npc.velocity.Y * 0.2f, 100, default(Color), 1.2f);
					Main.dust[num119].noGravity = true;
					Main.dust[num119].velocity.X *= 0.1f + (float)Main.rand.Next(30) * 0.01f;
					Main.dust[num119].velocity.Y *= 0.1f + (float)Main.rand.Next(30) * 0.01f;
					Dust dust = Main.dust[num119];
					dust.scale *= 1f + (float)Main.rand.Next(6) * 0.1f;
				}
			}
		}
		else if (type == 283 || type == 284)
		{
			if (Main.rand.Next(2) == 0)
			{
				int num120 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f), npc.width, npc.height, 173);
				Main.dust[num120].velocity.X *= 0.5f;
				Main.dust[num120].velocity.Y *= 0.5f;
			}
		}
		else if (type == 285 || type == 286)
		{
			if (Main.rand.Next(2) == 0)
			{
				int num121 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f), npc.width, npc.height, 174, npc.velocity.X * 0.2f, npc.velocity.Y * 0.2f, 100);
				Main.dust[num121].noGravity = true;
				Dust dust = Main.dust[num121];
				dust.velocity *= 0.4f;
				Main.dust[num121].velocity.Y -= 0.7f;
			}
		}
		else if (type == 281 || type == 282)
		{
			if (Main.rand.Next(2) == 0)
			{
				int num122 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f), npc.width, npc.height, 175, npc.velocity.X * 0.2f, npc.velocity.Y * 0.2f, 100, default(Color), 0.1f);
				Main.dust[num122].noGravity = true;
				Dust dust = Main.dust[num122];
				dust.velocity *= 0.5f;
				Main.dust[num122].fadeIn = 1.2f;
			}
		}
		else if (type == 533)
		{
			Lighting.AddLight(npc.Top, 0.6f, 0.6f, 0.3f);
		}
		else
		{
			float num123 = 0.6f;
			Lighting.AddLight(npc.Center, num123, num123 * 0.65f, num123 * 0.4f);
			if (Main.rand.Next(6) == 0)
			{
				int num124 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f), npc.width, npc.height, 6, npc.velocity.X * 0.2f, npc.velocity.Y * 0.2f, 100, default(Color), 1.65f);
				Main.dust[num124].noGravity = true;
				Main.dust[num124].velocity.X *= 1f;
				Main.dust[num124].velocity.Y *= 1f;
			}
		}
		npc.position -= npc.netOffset;
	}

	static partial void PresentationStyle8(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style8PresentationTeleportFx:
				SoundEngine.PlaySound(SoundID.Item8, npc.position);
				Style8TeleportDust(npc);
				handled = true;
				return;
			case Style8PresentationItem8:
				SoundEngine.PlaySound(SoundID.Item8, npc.position);
				handled = true;
				return;
			case Style8PresentationAmbient:
				Style8Ambient(npc);
				handled = true;
				return;
		}
	}

	static partial void ServiceStyle8(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style8ServiceTeleportSearch:
			{
				int num89 = (int)Main.player[npc.target].Center.X / 16;
				int num90 = (int)Main.player[npc.target].Center.Y / 16;
				Vector2 destination = Vector2.Zero;
				int num91 = c.Ints[1];
				bool flag6 = npc.type == 693 && Style8TeleportNearBooks(npc, new Point(num89, num90), 30, out destination);
				if (!flag6) flag6 = npc.AI_AttemptToFindTeleportSpot(ref destination, num89, num90);
				if (flag6)
				{
					npc.ai[1] = num91;
					npc.ai[2] = destination.X;
					npc.ai[3] = destination.Y;
				}
				npc.netUpdate = true;
				if (npc.type == 693)
				{
					npc.localAI[0] = 0f;
					npc.localAI[1] = 650f;
					npc.localAI[3] = 0f;
				}
				handled = true;
				return;
			}
			case Style8ServiceSpiritCast:
			{
				SoundEngine.PlaySound(SoundID.Item8, npc.position);
				if (Main.netMode != 1)
				{
					Point point = npc.Center.ToTileCoordinates();
					Point point2 = Main.player[npc.target].Center.ToTileCoordinates();
					Vector2 vector12 = Main.player[npc.target].Center - npc.Center;
					int num93 = 6;
					int num94 = 6;
					int num95 = 0;
					int num96 = 2;
					int num97 = 0;
					bool flag7 = false;
					if (vector12.Length() > 2000f) flag7 = true;
					while (!flag7 && num97 < 50)
					{
						num97++;
						int num98 = Main.rand.Next(point2.X - num93, point2.X + num93 + 1);
						int num99 = Main.rand.Next(point2.Y - num93, point2.Y + num93 + 1);
						if ((num99 < point2.Y - num95 || num99 > point2.Y + num95 || num98 < point2.X - num95 || num98 > point2.X + num95) && (num99 < point.Y - num94 || num99 > point.Y + num94 || num98 < point.X - num94 || num98 > point.X + num94) && !Main.tile[num98, num99].nactive())
						{
							bool flag8 = true;
							if (flag8 && Main.tile[num98, num99].lava()) flag8 = false;
							if (flag8 && Collision.SolidTiles(num98 - num96, num98 + num96, num99 - num96, num99 + num96)) flag8 = false;
							if (flag8)
							{
								Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), num98 * 16 + 8, num99 * 16 + 8, 0f, 0f, 596, 0, 1f, Main.myPlayer, npc.target);
								flag7 = true;
								break;
							}
						}
					}
				}
				handled = true;
				return;
			}
			case Style8ServiceSkeletonShot:
			{
				int type = npc.type;
				float num100 = 6f;
				if (type == 285 || type == 286) num100 = 8f;
				if (type == 281 || type == 282) num100 = 4f;
				Vector2 vector13 = new Vector2(npc.position.X + (float)npc.width * 0.5f, npc.position.Y);
				Player player = Main.player[npc.target];
				float num101 = player.position.X + (float)player.width * 0.5f - vector13.X;
				float num102 = player.position.Y + (float)player.height * 0.5f - vector13.Y;
				if (type == 283 || type == 284)
				{
					num101 += (float)Main.rand.Next(-30, 31);
					num102 += (float)Main.rand.Next(-30, 31);
					num101 -= player.velocity.X * 10f;
					num102 -= player.velocity.Y * 10f;
				}
				float num103 = (float)Math.Sqrt(num101 * num101 + num102 * num102);
				num103 = num100 / num103;
				num101 *= num103;
				num102 *= num103;
				int num104 = 30;
				int num105 = 290;
				if (type == 285 || type == 286)
				{
					num105 = 291;
					num104 = 40;
				}
				if (type == 281 || type == 282)
				{
					num105 = 293;
					num104 = 40;
				}
				num104 = npc.GetAttackDamage_ForProjectiles(num104, (float)num104 * 0.8f);
				if (num105 == 291)
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vector13.X, vector13.Y, num101, num102, num105, num104, 0f, Main.myPlayer, player.Center.X, player.Center.Y, 0f, NewProjectileModifiers.HardmodeDungeonSkeletonShot);
				else
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vector13.X, vector13.Y, num101, num102, num105, num104, 0f, Main.myPlayer, 0f, 0f, 0f, NewProjectileModifiers.HardmodeDungeonSkeletonShot);
				npc.localAI[0] = 0f;
				handled = true;
				return;
			}
			case Style8ServiceBookBolt:
			{
				Vector2 vec = npc.Center;
				Point searchPosition = vec.ToTileCoordinates();
				searchPosition.X -= 10;
				searchPosition.Y -= 20;
				if (Style8FindNearbyBook(searchPosition, 20, 30, out var bookPosition)) vec = bookPosition.ToWorldCoordinates();
				else vec += Main.rand.NextVector2Circular(30f, 15f);
				Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vec.X, vec.Y, 0f, 0f, 1092, 13, 0f, Main.myPlayer, 0f, 45f, npc.target);
				handled = true;
				return;
			}
			case Style8ServiceRuneBolt:
			{
				int num113 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], 129, 40, 0f, Main.myPlayer);
				Main.projectile[num113].timeLeft = 300;
				handled = true;
				return;
			}
		}
	}
}
