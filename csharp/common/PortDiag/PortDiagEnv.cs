using System;
using System.Collections.Generic;

namespace Terraria.PortDiag;

// Environment switches read once. The bridges used to call Environment.GetEnvironmentVariable on every check, and the
// tile getters check TileGridBridge.Live on every tile read, which made live play unplayably slow (a play test measured
// ~100 ms per tick in projectile-live). Nothing sets these variables at runtime, so caching them changes no behaviour.
internal static class PortDiagEnv
{
	internal static readonly bool RustLive=Read("RUST_LIVE")=="1";
	internal static readonly bool ProjectileLive=Read("PROJECTILE_LIVE")=="1";
	internal static readonly bool ProjectileShadow=Read("PROJECTILE_SHADOW")=="1";
	internal static readonly bool TileGridLive=Read("TILE_GRID_LIVE")=="1";
	internal static readonly bool TileGridShadow=Read("TILE_GRID_SHADOW")=="1";
	// NPC module (plans/56): NPC_LIVE=1 routes admitted AI styles to the native pump; RUST_LIVE=1 implies it.
	internal static readonly bool NpcLive=Read("NPC_LIVE")=="1"||RustLive;
	// Player module (plans/58): PLAYER_LIVE=1 routes admitted Player entries to the native pump; RUST_LIVE=1 implies it.
	internal static readonly bool PlayerLive=Read("PLAYER_LIVE")=="1"||RustLive;
	private static readonly Dictionary<string,string> _cache=new Dictionary<string,string>();

	private static string Read(string name)=>Environment.GetEnvironmentVariable(name);

	internal static string Get(string name)
	{
		lock(_cache){if(!_cache.TryGetValue(name,out string value)){value=Read(name);_cache[name]=value;}return value;}
	}
}
