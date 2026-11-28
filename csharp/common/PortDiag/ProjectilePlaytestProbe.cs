using System.Collections.Generic;
using System.Text;

namespace Terraria.PortDiag;

// Read-only access for the client's scripted play test (csharp/client/PortDiag/ProjectilePlaytest.cs): the native-path
// counters the server censuses print, gathered in one place. Nothing here changes gameplay.
internal static unsafe partial class ProjectileBridge
{
	internal static long[] PlaytestCounters()=>new long[]{_nativePveHits,_nativeEvpHits,_nativePvpHits,_nativeTilesCut,_fishChecks,_fishItemCatches,_fishEnemyCatches,_fishShortWater,
		_nativeGolfSteps,_nativeGolfSwings,_nativeGolfShots,_nativeGolfCups,_nativeShimmerRuns,_nativeShimmerKills,_nativeReflections,_nativeInterruptChecks,_nativeInterrupts,
		AiNativeTotal(),AiManagedTotal(),_killCalls,_spawnCalls,_mismatches,_killUnsupported,_fishSparkles+_fishFakeFish};
	internal static readonly string[] PlaytestCounterNames={"nativePveHits","nativeEvpHits","nativePvpHits","tilesCut","fishChecks","fishItemCatches","fishEnemyCatches","fishNotEnoughWater",
		"golfSteps","golfSwings","golfShots","golfCups","shimmerRuns","shimmerKills","reflections","interruptChecks","interrupts",
		"aiNativeCalls","aiManagedCalls","killCalls","spawnCalls","mismatches","killUnsupported","fishParticles"};
	private static long AiNativeTotal(){long n=0;for(int s=1;s<_liveAiNative.Length;s++)n+=_liveAiNative[s];return n;}
	private static long AiManagedTotal(){long n=0;for(int s=1;s<_liveAiManaged.Length;s++)n+=_liveAiManaged[s];return n;}
	// The AI census line for the styles that actually ran in this client session.
	internal static string PlaytestAiCensusLine()
	{
		var styles=new List<string>();var managed=new List<string>();
		for(int s=1;s<_liveAiNative.Length;s++){if(_liveAiNative[s]>0||_liveAiManaged[s]>0)styles.Add(s.ToString());if(_liveAiManaged[s]>0)managed.Add(s+"x"+_liveAiManaged[s]);}
		return "styles="+styles.Count+" nativeCalls="+AiNativeTotal()+" managedCalls="+AiManagedTotal()+" managedStyles="+(managed.Count==0?"none":string.Join(",",managed))+" ran="+string.Join(",",styles);
	}
	// Kill types whose native Kill answered "unsupported" (-10) and ran the managed Kill instead (the killUnsupported counter).
	internal static readonly SortedSet<int> _killUnsupportedTypes=new SortedSet<int>();
	internal static string PlaytestUnsupportedKillTypes()=>_killUnsupportedTypes.Count==0?"none":string.Join(",",_killUnsupportedTypes);
	internal static string PlaytestFishCaught(){var sb=new StringBuilder();foreach(KeyValuePair<int,int> e in _fishCaught){if(sb.Length>0)sb.Append(',');sb.Append(e.Key).Append('x').Append(e.Value);}return sb.Length==0?"none":sb.ToString();}
}
