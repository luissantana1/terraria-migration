using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Plan 69, 7c part 1: a per-tick record of the frame-related fields of selected NPC types, written just before and just
// after FindFrame. NPC_FRAME_DUMP=<path> turns it on; NPC_FRAME_DUMP_TYPES=a,b,... picks the types (default: the 7c
// audit's B1-B6 types). Harness only: it writes nothing into the game state.
internal static unsafe partial class NpcBridge
{
	private static HashSet<int> _frameDumpTypes;

	private static HashSet<int> FrameDumpTypes()
	{
		if (_frameDumpTypes != null) return _frameDumpTypes;
		_frameDumpTypes = new HashSet<int>();
		string list = PortDiagEnv.Get("NPC_FRAME_DUMP_TYPES");
		if (string.IsNullOrEmpty(list)) list = "620,461,586,469,472,521,430,431,432,433,434,435,436,591,576,577,668,390,488,221,144,374,357,448,484,606,485,486,487,516,121,660,153,154";
		foreach (string part in list.Split(',')) if (int.TryParse(part.Trim(), out int t)) _frameDumpTypes.Add(t);
		return _frameDumpTypes;
	}

	// Runs the FindFrame call, dumping the fields before and after it for the selected types when NPC_FRAME_DUMP is set.
	internal static void RunFindFrameDumped(NPC npc, Action findFrame)
	{
		string path = PortDiagEnv.Get("NPC_FRAME_DUMP");
		if (string.IsNullOrEmpty(path) || !FrameDumpTypes().Contains(npc.type)) { findFrame(); return; }
		AppendFrameDump(path, "before", npc);
		findFrame();
		AppendFrameDump(path, "after", npc);
	}

	private static void AppendFrameDump(string path, string phase, NPC n)
	{
		var sb = new StringBuilder();
		sb.Append("{\"tick\":").Append(Main.GameUpdateCount)
		  .Append(",\"phase\":\"").Append(phase).Append('"')
		  .Append(",\"who\":").Append(n.whoAmI).Append(",\"type\":").Append(n.type)
		  .Append(",\"dir\":").Append(n.direction).Append(",\"sdir\":").Append(n.spriteDirection)
		  .Append(",\"rot\":").Append(n.rotation.ToString("R"))
		  .Append(",\"fx\":").Append(n.frame.X).Append(",\"fy\":").Append(n.frame.Y)
		  .Append(",\"fw\":").Append(n.frame.Width).Append(",\"fh\":").Append(n.frame.Height)
		  .Append(",\"fc\":").Append(n.frameCounter.ToString("R"))
		  .Append(",\"la\":[").Append(n.localAI[0].ToString("R")).Append(',').Append(n.localAI[1].ToString("R")).Append(',')
		  .Append(n.localAI[2].ToString("R")).Append(',').Append(n.localAI[3].ToString("R")).Append(']')
		  .Append(",\"ai\":[").Append(n.ai[0].ToString("R")).Append(',').Append(n.ai[1].ToString("R")).Append(',')
		  .Append(n.ai[2].ToString("R")).Append(',').Append(n.ai[3].ToString("R")).Append(']')
		  .Append(",\"px\":").Append(n.position.X.ToString("R")).Append(",\"py\":").Append(n.position.Y.ToString("R"))
		  .Append(",\"vx\":").Append(n.velocity.X.ToString("R")).Append(",\"vy\":").Append(n.velocity.Y.ToString("R"))
		  .Append("}\n");
		File.AppendAllText(path, sb.ToString());
	}
}
