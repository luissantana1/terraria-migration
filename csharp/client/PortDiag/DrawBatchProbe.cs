// Plan 70, 8b2 slice 1 (moved here in 8c1 part 8). The rewriter's draw-record mode puts DrawBatchProbe.Begin/End calls into
// the host tree (host/Terraria/...), so the plain host build (tools/build-host.sh) compiles this class as well. Without the
// DRAW_RECORD environment variable it writes nothing; the calls only record the blend and the matrix in memory, as before.
// The class was in csharp/spike/headless/DrawRecordProbe.cs, which only tools/build-draw-probe.sh compiled.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;

namespace Terraria.PortDiag;

// plan 70, 8b2 slice 1: the batch probe. The rewriter (`--mode draw-record`) puts DrawBatchProbe.Begin(sampler, rasterizer,
// transform) after each SpriteBatch.Begin's blend hook, and DrawBatchProbe.End() before each End. Each Begin writes one row to
// <DRAW_RECORD>.batch: the batch id, the recorder's sequence number at the Begin (`after_seq`, read from DrawRecorder's private
// `_seq` by reflection, so DrawRecorder.cs is not edited), the blend (DrawRecorder.CurrentBlend), the sampler as Filter/AddressU
// (null is XNA's LinearClamp), whether the rasterizer tests the scissor, the device scissor at the Begin, and the 16 matrix values
// (row-major). Each End writes {"batch_end", "after_seq", "scissor_end"}: a Deferred batch is drawn at its End, so the device
// scissor at the End is the one the batch's rows are drawn with. A row of the main record (DRAW_RECORD) belongs to the batch whose
// Begin `after_seq` is the largest one below the row's seq.
public static class DrawBatchProbe
{
	private static readonly string BatchPath = Environment.GetEnvironmentVariable("DRAW_RECORD") is string p && p.Length > 0 ? p + ".batch" : null;
	private static readonly FieldInfo SeqField = typeof(DrawRecorder).GetField("_seq", BindingFlags.NonPublic | BindingFlags.Static);
	private static StreamWriter _writer;
	private static int _nextId;
	private static readonly Stack<int> Open = new Stack<int>();

	private static long Seq() => SeqField == null ? -1 : (long)SeqField.GetValue(null);

	private static string Rect(Microsoft.Xna.Framework.Rectangle? r) => r == null ? "null" : "[" + r.Value.X + "," + r.Value.Y + "," + r.Value.Width + "," + r.Value.Height + "]";

	private static Microsoft.Xna.Framework.Rectangle? DeviceScissor()
	{
		try { return Main.instance?.GraphicsDevice?.ScissorRectangle; }
		catch (Exception) { return null; }
	}

	private static string SamplerName(SamplerState s) => s == null ? "null" : s.Filter + "/" + s.AddressU;

	private static void Write(string line)
	{
		if (BatchPath == null) return;
		try
		{
			if (_writer == null) _writer = new StreamWriter(BatchPath, false) { AutoFlush = true };
			_writer.WriteLine(line);
		}
		catch (Exception e) { Console.Error.WriteLine("[DRAW_BATCH] write failed: " + e.Message); }
	}

	public static void Begin(BlendState blend, SamplerState sampler, RasterizerState rasterizer, Matrix transform)
	{
		// XNA: a null blend is AlphaBlend (SpriteBatch.Begin defaults). The recorder row then says alpha, not the End hook's none.
		DrawRecorder.SetBlend(blend ?? BlendState.AlphaBlend);
		int id = ++_nextId;
		Open.Push(id);
		bool test = rasterizer != null && rasterizer.ScissorTestEnable;
		var m = new StringBuilder("[");
		float[] v = { transform.M11, transform.M12, transform.M13, transform.M14, transform.M21, transform.M22, transform.M23, transform.M24,
			transform.M31, transform.M32, transform.M33, transform.M34, transform.M41, transform.M42, transform.M43, transform.M44 };
		for (int i = 0; i < v.Length; i++) { if (i > 0) m.Append(','); m.Append(v[i].ToString("R", CultureInfo.InvariantCulture)); }
		m.Append(']');
		Write("{\"batch\":" + id + ",\"after_seq\":" + Seq() + ",\"blend\":\"" + DrawRecorder.CurrentBlend + "\",\"sampler\":\"" + SamplerName(sampler)
			+ "\",\"scissor_test\":" + (test ? "true" : "false") + ",\"scissor_begin\":" + Rect(DeviceScissor()) + ",\"matrix\":" + m + "}");
	}

	/// Plan 70, 8b3a: a frame mark in the sidecar too (`{"mark":label,"after_seq":n}`), so the checker pairs each frame's batches with
	/// its draws exactly (the record's own marks are not in the sidecar).
	public static void Mark(string label)
	{
		Write("{\"mark\":\"" + label + "\",\"after_seq\":" + Seq() + "}");
	}

	public static void End()
	{
		int id = Open.Count > 0 ? Open.Pop() : 0;
		Write("{\"batch_end\":" + id + ",\"after_seq\":" + Seq() + ",\"scissor_end\":" + Rect(DeviceScissor()) + "}");
	}
}
