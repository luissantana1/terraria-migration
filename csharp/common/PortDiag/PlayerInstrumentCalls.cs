using System;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.GameContent.Achievements;
using Terraria.ID;

namespace Terraria.PortDiag;

// Step 1d part 8 (plans/63): ItemCheck_PlayInstruments (pristine Player.cs 46982) with its sounds deferred. CALL 517 runs
// the pristine body in order: the mouse and camera reads, musicDist, ApplyItemTime, Main.musicPitch, NetMessage 58 and
// the achievements stay synchronous. Each PlaySound (Item26, Item35, Item47, the guitar and drum helpers) is queued as an
// effect, CALL 865, with its sound, style, volume, pitch (drawn here, in pristine order) and position. The effect plays
// after the tick, as the other presentation effects (SimEffects.cs). The bodies of PlayGuitarChord and PlayDrums are
// the pristine ones with the PlaySound calls replaced.
internal static class InstrumentCall
{
	internal const int PlayInstruments = 517, InstrumentSound = 865;
}

internal static unsafe partial class PlayerBridge
{
	/// The sound of one instrument: a deferred effect while the simulation defers presentation, else played at once (the
	/// same SoundEngine call as pristine). Ints: 1 sound, 2 style, 3 x, 4 y; Floats: 0 volume, 1 pitch.
	private static void InstrumentSound(Player p, int soundId, int x, int y, int style, float volume, float pitch)
	{
		if (!SimHost.EffectsDeferred)
		{
			SoundEngine.PlaySound(soundId, x, y, style, volume, pitch);
			return;
		}
		SimHost.NativeEffect e = default;
		e.Source = SimEffects.FxPlayer;
		e.Entity = p.whoAmI;
		e.Kind = PlayerEffectCallKind;
		e.Ints[0] = InstrumentCall.InstrumentSound;
		e.Ints[1] = soundId;
		e.Ints[2] = style;
		e.Ints[3] = x;
		e.Ints[4] = y;
		e.Floats[0] = volume;
		e.Floats[1] = pitch;
		SimHost.PushEffect(&e);
	}

	/// The effect's playback: SoundEngine.PlaySound with the payload of InstrumentSound.
	private static void ExecuteInstrumentSound(ref NativeNpcCommand c)
	{
		SoundEngine.PlaySound(c.Ints[1], c.Ints[3], c.Ints[4], c.Ints[2], c.Floats[0], c.Floats[1]);
	}

	/// pristine SoundEngine.PlaySound(LegacySoundStyle, Vector2): the random pitch draw is made here, where pristine made it.
	private static void InstrumentLegacySound(Player p, LegacySoundStyle type, Vector2 position)
	{
		InstrumentSound(p, type.SoundId, (int)position.X, (int)position.Y, type.Style, type.Volume * 1f, 0f + type.GetRandomPitch());
	}

	/// pristine PlayGuitarChord(range), its sounds deferred.
	private static void InstrumentGuitarChord(Player p, float range)
	{
		int num = 6;
		float num2 = 1f / (float)num;
		float pitchOffset = 0f;
		if (p.RollOnlyBadLuckExtreme(10) == 0)
		{
			pitchOffset = (float)Main.rand.Next(-50, 51) * 0.01f;
		}
		int sound;
		if (range > num2 * 5f) sound = 49;
		else if (range > num2 * 4f) sound = 48;
		else if (range > num2 * 3f) sound = 47;
		else if (range > num2 * 2f) sound = 51;
		else if (range > num2 * 1f) sound = 52;
		else sound = 50;
		InstrumentSound(p, sound, (int)p.Center.X, (int)p.Center.Y, 1, 1f, pitchOffset);
	}

	/// pristine PlayDrums(range), its sounds deferred.
	private static void InstrumentDrums(Player p, float range)
	{
		int num = 10;
		float num2 = 1f / (float)num;
		int sound;
		if (range > num2 * 9f) sound = 59;
		else if (range > num2 * 8f) sound = 58;
		else if (range > num2 * 7f) sound = 53;
		else if (range > num2 * 6f) sound = 57;
		else if (range > num2 * 5f) sound = 62;
		else if (range > num2 * 4f) sound = 61;
		else if (range > num2 * 3f) sound = 54;
		else if (range > num2 * 2f) sound = 56;
		else if (range > num2 * 1f) sound = 55;
		else sound = 60;
		InstrumentSound(p, sound, (int)p.Center.X, (int)p.Center.Y, 1, 1f, 0f);
	}

	/// CALL 517: pristine ItemCheck_PlayInstruments(Item) with its PlaySound calls deferred (see the file's header).
	private static void PlayInstrumentsSplit(Player p, Item sItem)
	{
		Vector2 vector = new Vector2(p.position.X + (float)p.width * 0.5f, p.position.Y + (float)p.height * 0.5f);
		float num = (float)Main.mouseX + Main.screenPosition.X - vector.X;
		float num2 = (float)Main.mouseY + Main.screenPosition.Y - vector.Y;
		float num3 = (float)Math.Sqrt(num * num + num2 * num2);
		float smallerScaledAxis = Main.Camera.SmallerScaledAxis;
		num3 /= smallerScaledAxis / 2f;
		if (num3 > 1f)
		{
			num3 = 1f;
		}
		p.musicDist = num3;
		if (p.itemAnimation > 0 && p.ItemTimeIsZero && (sItem.type == 508 || sItem.type == 507))
		{
			p.ApplyItemTime(sItem);
			Vector2 vector2 = new Vector2(p.position.X + (float)p.width * 0.5f, p.position.Y + (float)p.height * 0.5f);
			float num4 = (float)Main.mouseX + Main.screenPosition.X - vector2.X;
			float num5 = (float)Main.mouseY + Main.screenPosition.Y - vector2.Y;
			float num6 = (float)Math.Sqrt(num4 * num4 + num5 * num5);
			float smallerScaledAxis2 = Main.Camera.SmallerScaledAxis;
			num6 /= smallerScaledAxis2 / 2f;
			if (num6 > 1f)
			{
				num6 = 1f;
			}
			num6 = num6 * 2f - 1f;
			if (num6 < -1f)
			{
				num6 = -1f;
			}
			if (num6 > 1f)
			{
				num6 = 1f;
			}
			num6 = (float)Math.Round(num6 * (float)Player.musicNotes);
			num6 = (Main.musicPitch = num6 / (float)Player.musicNotes);
			LegacySoundStyle type = SoundID.Item26;
			if (sItem.type == 507)
			{
				type = SoundID.Item35;
			}
			InstrumentLegacySound(p, type, p.position);
			NetMessage.SendData(58, -1, -1, null, p.whoAmI, num6);
		}
		if (p.itemAnimation <= 0 || p.mouseInterface)
		{
			return;
		}
		if (Main.mouseLeft && Main.mouseLeftRelease)
		{
			if (sItem.type == 1305)
			{
				Vector2 vector3 = new Vector2(p.position.X + (float)p.width * 0.5f, p.position.Y + (float)p.height * 0.5f);
				float num7 = (float)Main.mouseX + Main.screenPosition.X - vector3.X;
				float num8 = (float)Main.mouseY + Main.screenPosition.Y - vector3.Y;
				float num9 = (float)Math.Sqrt(num7 * num7 + num8 * num8);
				float smallerScaledAxis3 = Main.Camera.SmallerScaledAxis;
				num9 /= smallerScaledAxis3 / 2f;
				if (num9 > 1f)
				{
					num9 = 1f;
				}
				num9 = num9 * 2f - 1f;
				if (num9 < -1f)
				{
					num9 = -1f;
				}
				if (num9 > 1f)
				{
					num9 = 1f;
				}
				num9 = (float)Math.Round(num9 * (float)Player.musicNotes);
				num9 = (Main.musicPitch = num9 / (float)Player.musicNotes);
				InstrumentLegacySound(p, SoundID.Item47, p.position);
				NetMessage.SendData(58, -1, -1, null, p.whoAmI, num9);
				AchievementsHelper.NotifyProgressionEvent(37);
			}
			else if (sItem.type == 4057 || sItem.type == 4372)
			{
				Vector2 vector4 = new Vector2(p.position.X + (float)p.width * 0.5f, p.position.Y + (float)p.height * 0.5f);
				float num10 = (float)Main.mouseX + Main.screenPosition.X - vector4.X;
				float num11 = (float)Main.mouseY + Main.screenPosition.Y - vector4.Y;
				float num12 = (float)Math.Sqrt(num10 * num10 + num11 * num11);
				float smallerScaledAxis4 = Main.Camera.SmallerScaledAxis;
				num12 /= smallerScaledAxis4 / 2f;
				if (num12 > 1f)
				{
					num12 = 1f;
				}
				InstrumentGuitarChord(p, num12);
				NetMessage.SendData(58, -1, -1, null, p.whoAmI, num12);
				AchievementsHelper.NotifyProgressionEvent(37);
			}
		}
		if (sItem.type == 4715 && ((Main.mouseLeft && Main.mouseLeftRelease) | p.ItemAnimationJustStarted))
		{
			Vector2 vector5 = new Vector2(p.position.X + (float)p.width * 0.5f, p.position.Y + (float)p.height * 0.5f);
			float num13 = (float)Main.mouseX + Main.screenPosition.X - vector5.X;
			float num14 = (float)Main.mouseY + Main.screenPosition.Y - vector5.Y;
			float num15 = (float)Math.Sqrt(num13 * num13 + num14 * num14);
			float smallerScaledAxis5 = Main.Camera.SmallerScaledAxis;
			num15 /= smallerScaledAxis5 / 2f;
			if (num15 > 1f)
			{
				num15 = 1f;
			}
			InstrumentGuitarChord(p, num15);
			NetMessage.SendData(58, -1, -1, null, p.whoAmI, num15);
			AchievementsHelper.NotifyProgressionEvent(37);
		}
		if (sItem.type != 4673)
		{
			return;
		}
		int num16 = (int)p.Center.X / 16;
		int num17 = (int)p.Center.Y / 16;
		if (WorldGen.InWorld(num16, num17) && Main.tile[num16, num17] != null && Main.tile[num16, num17].type == 486 && ((Main.mouseLeft && Main.mouseLeftRelease) || (Main.mouseRight && Main.mouseRightRelease)))
		{
			Vector2 vector6 = new Vector2(p.position.X + (float)p.width * 0.5f, p.position.Y + (float)p.height * 0.5f);
			float num18 = (float)Main.mouseX + Main.screenPosition.X - vector6.X;
			float num19 = (float)Main.mouseY + Main.screenPosition.Y - vector6.Y;
			float num20 = (float)Math.Sqrt(num18 * num18 + num19 * num19);
			float smallerScaledAxis6 = Main.Camera.SmallerScaledAxis;
			num20 /= smallerScaledAxis6 / 2f;
			if (num20 > 1f)
			{
				num20 = 1f;
			}
			InstrumentDrums(p, num20);
			NetMessage.SendData(58, -1, -1, null, p.whoAmI, num20);
		}
	}
}
