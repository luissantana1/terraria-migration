using System;
using System.Globalization;
using System.IO;
using Microsoft.Xna.Framework;
using Terraria.Audio;

namespace Terraria.PortDiag;

/// Plan 70 (8a, question ii): the audio decision trace. `tools/rewriter --mode audio-trace` puts one call at the top of each
/// SoundEngine play overload (PlaySound x4, PlayTrackedSound x2, PlayTrackedLoopedSound) and one call before
/// `audioSystem.UpdateAudioEngine()` in Main.UpdateAudio. With AUDIO_TRACE unset every method here returns at once, so the
/// game plays the same. With AUDIO_TRACE=<path> each call appends one JSON line to <path>.
///
/// Rules: the recorder only reads what it is given. It never reads LegacySoundStyle.Style or GetRandomPitch(): both draw from
/// the game's random stream, so reading them would change the game. For a LegacySoundStyle the style and the random pitch are
/// therefore null in the record (vanilla resolves them inside the call); the pitch offset and the volume scale are logged.
///
/// Line format (one per call, in call order):
///   {"seq":n,"tick":t,"ev":"sound","ov":"<overload>","id":"<sound id or asset>","style":s|null,"x":..,"y":..,"vol":..,"pitch":..,
///    "ovvol":..|null,"ovpitch":..|null,"loop":bool}
///   {"seq":n,"tick":t,"ev":"music","cur":c,"new":n,"fade_cur":f,"fade_new":f,"allow":bool,"ambient_on":k}
/// Floats are written with the "R" format. `tick` counts the UpdateAudio calls (one per frame), `seq` the lines.
public static class AudioRecorder
{
	private static readonly string Path = Environment.GetEnvironmentVariable("AUDIO_TRACE");
	private static readonly bool On = !string.IsNullOrEmpty(Path);
	private static StreamWriter _writer;
	private static long _seq;
	private static long _tick;

	/// The tick of the UpdateAudio call now running (set by `Music`, which the rewriter calls once per UpdateAudio).
	public static long Tick => _tick;

	private static string F(float? f) => f.HasValue ? f.Value.ToString("R", CultureInfo.InvariantCulture) : "null";
	private static string I(int? i) => i.HasValue ? i.Value.ToString(CultureInfo.InvariantCulture) : "null";
	private static string Q(string s) => s == null ? "null" : "\"" + s.Replace("\\", "\\\\").Replace("\"", "\\\"") + "\"";

	private static void Write(string json)
	{
		try
		{
			if (_writer == null) _writer = new StreamWriter(Path, false) { AutoFlush = true };
			_writer.WriteLine(json);
		}
		catch (Exception e)
		{
			Console.Error.WriteLine("[AUDIO_TRACE] write failed: " + e.Message);
		}
	}

	private static void Sound(string overload, string id, int? style, float? x, float? y, float? volume, float? pitch,
		float? ovVolume, float? ovPitch, bool loop)
	{
		if (!On) return;
		Write("{\"seq\":" + (++_seq) + ",\"tick\":" + _tick + ",\"ev\":\"sound\",\"ov\":" + Q(overload) + ",\"id\":" + Q(id)
			+ ",\"style\":" + I(style) + ",\"x\":" + F(x) + ",\"y\":" + F(y) + ",\"vol\":" + F(volume) + ",\"pitch\":" + F(pitch)
			+ ",\"ovvol\":" + F(ovVolume) + ",\"ovpitch\":" + F(ovPitch) + ",\"loop\":" + (loop ? "true" : "false") + "}");
	}

	// The id of a style: a LegacySoundStyle's sound id (its readonly field, no random draw), else the style's class name.
	private static string StyleId(SoundStyle style)
	{
		if (style == null) return null;
		return style is LegacySoundStyle legacy ? "legacy:" + legacy.SoundId.ToString(CultureInfo.InvariantCulture) : style.GetType().Name;
	}

	// PlaySound(int type, Vector2 position, int style = 1, float pitchOffset = 0f)
	public static void IntVec(string overload, int type, Vector2 position, int style, float pitchOffset)
	{
		if (!On) return;
		Sound(overload, type.ToString(CultureInfo.InvariantCulture), style, position.X, position.Y, 1f, pitchOffset, null, null, false);
	}

	// PlaySound(int type, int x = -1, int y = -1, int Style = 1, float volumeScale = 1f, float pitchOffset = 0f)
	public static void Int(string overload, int type, int x, int y, int style, float volumeScale, float pitchOffset)
	{
		if (!On) return;
		Sound(overload, type.ToString(CultureInfo.InvariantCulture), style, x, y, volumeScale, pitchOffset, null, null, false);
	}

	// PlaySound(LegacySoundStyle type, Vector2 position, float pitchOffset = 0f, float volumeScale = 1f)
	public static void LegacyVec(string overload, LegacySoundStyle type, Vector2 position, float pitchOffset, float volumeScale)
	{
		if (!On) return;
		Sound(overload, type == null ? null : type.SoundId.ToString(CultureInfo.InvariantCulture), null, position.X, position.Y,
			type == null ? (float?)null : type.Volume, pitchOffset, volumeScale, pitchOffset, false);
	}

	// PlaySound(LegacySoundStyle type, int x = -1, int y = -1, float pitchOffset = 0f, float volumeScale = 1f)
	public static void Legacy(string overload, LegacySoundStyle type, int x, int y, float pitchOffset, float volumeScale)
	{
		if (!On) return;
		Sound(overload, type == null ? null : type.SoundId.ToString(CultureInfo.InvariantCulture), null, x, y,
			type == null ? (float?)null : type.Volume, pitchOffset, volumeScale, pitchOffset, false);
	}

	// PlayTrackedSound(SoundStyle style, Vector2 position, SoundPlayOverrides overrides)
	public static void TrackedVec(string overload, SoundStyle style, Vector2 position, SoundPlayOverrides overrides)
	{
		if (!On) return;
		Sound(overload, StyleId(style), null, position.X, position.Y,
			style == null ? (float?)null : style.Volume, style == null ? (float?)null : style.PitchVariance, overrides.Volume, null, false);
	}

	// PlayTrackedSound(SoundStyle style)
	public static void Tracked(string overload, SoundStyle style)
	{
		if (!On) return;
		Sound(overload, StyleId(style), null, null, null,
			style == null ? (float?)null : style.Volume, style == null ? (float?)null : style.PitchVariance, null, null, false);
	}

	// PlayTrackedLoopedSound(SoundStyle style, Vector2 position, LoopedPlayCondition loopingCondition, SoundPlayOverrides overrides)
	public static void TrackedLooped(string overload, SoundStyle style, Vector2 position, ActiveSound.LoopedPlayCondition loopingCondition, SoundPlayOverrides overrides)
	{
		if (!On) return;
		Sound(overload, StyleId(style), null, position.X, position.Y,
			style == null ? (float?)null : style.Volume, style == null ? (float?)null : style.PitchVariance, overrides.Volume, null, loopingCondition != null);
	}

	/// The music decision of one UpdateAudio call, before the audio engine update. `fade` is Main.musicFade (read only).
	public static void Music(int cur, int next, float[] fade, bool allow)
	{
		if (!On) return;
		_tick++;
		float? fc = fade != null && cur >= 0 && cur < fade.Length ? fade[cur] : (float?)null;
		float? fn = fade != null && next >= 0 && next < fade.Length ? fade[next] : (float?)null;
		int ambientOn = 0;
		if (fade != null) for (int i = 0; i < fade.Length; i++) if (fade[i] > 0f) ambientOn++;
		Write("{\"seq\":" + (++_seq) + ",\"tick\":" + _tick + ",\"ev\":\"music\",\"cur\":" + cur + ",\"new\":" + next
			+ ",\"fade_cur\":" + F(fc) + ",\"fade_new\":" + F(fn) + ",\"allow\":" + (allow ? "true" : "false")
			+ ",\"ambient_on\":" + ambientOn + "}");
	}
}
