using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Plan 72, 10b-9a: what `WorldGen.KillTile_MakeTileDust` does after the native choice (`terraria_rs` `tile_dust`). The native side picks the
// variant and the dust type with every `Main.rand` draw in vanilla's order; this method makes the `Dust.NewDust` call and the writes on
// `Main.dust[n]` exactly as the vanilla statements (pristine WorldGen.cs 69828-69940), so the hit-feed windows still harvest real dust.
// The variant numbers are `tile_dust/mod.rs` `SPAWN_*`.
internal static class TileDustSpawn
{
	/// Returns what vanilla returns: the dust index, or 6000 for none.
	public static int Run(int i, int j, int variant, int num, int dx, int dy, int velX, int velY)
	{
		switch (variant)
		{
		case 1:
		{
			int num19 = Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num, 0f, 0f, 0, new Color(Main.DiscoR, Main.DiscoG, Main.DiscoB));
			Main.dust[num19].noGravity = true;
			Main.dust[num19].noLightEmittance = true;
			return num19;
		}
		case 2:
			return Dust.NewDust(new Vector2(i * 16, j * 16 + dy), 16, 16, num);
		case 3:
		{
			int num21 = Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, 5, 0f, 0f, 100);
			Main.dust[num21].scale = 1.5f;
			Main.dust[num21].noGravity = true;
			Main.dust[num21].velocity *= 1.65f;
			Main.dust[num21].fadeIn = 1.6f;
			return num21;
		}
		case 4:
		{
			int num22 = Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, 66, 0f, 0f, 100, new Color(Main.DiscoR, Main.DiscoG, Main.DiscoB), 0.75f);
			Main.dust[num22].noGravity = true;
			return num22;
		}
		case 5:
			return Dust.NewDust(new Vector2(i * 16 + dx, j * 16), 16, 16, num);
		case 6:
		{
			// The two velocity draws were made by the native choice (argument order); the fadeIn draw is made here, after the call.
			int num23 = Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, 213, velX, velY);
			Main.dust[num23].noGravity = true;
			Main.dust[num23].fadeIn = Main.dust[num23].scale + 1f + 0.01f * (float)WorldGen.genRand.Next(0, 51);
			Main.dust[num23].noGravity = true;
			return num23;
		}
		case 7:
		{
			int num24 = Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num, 0f, 0f, 75, default(Color), 0.75f);
			Main.dust[num24].noLight = true;
			return num24;
		}
		case 8:
			return Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num, 0f, 0f, 75, new Color(0, 80, 255, 100), 0.75f);
		case 9:
			return Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num, 0f, 0f, 75, new Color(97, 200, 255, 100), 0.75f);
		case 10:
		{
			int num26 = Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num, 0f, 0f, 0, new Color((float)Main.DiscoR / 255f, (float)Main.DiscoG / 255f, (float)Main.DiscoB / 255f));
			Main.dust[num26].noGravity = true;
			return num26;
		}
		case 11:
			return Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num);
		case 12:
		{
			int num27 = Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num);
			Main.dust[num27].velocity *= 0.4f;
			return num27;
		}
		default:
			return 6000;
		}
	}
}
