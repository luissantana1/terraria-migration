using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using Terraria.ID;

namespace Terraria.PortDiag;

// P25-FINAL's live dispatch census. The checkpoint arms carry a projectile in only a few dozen of their 600 ticks, so they
// cannot show that a style's native route runs in production. With PROJECTILE_AI_CENSUS=1 (in a live arm) this spawns one
// projectile of every type, 50 types per 20-tick batch, through the real update loop, and reports per AI style how many AI
// calls went to a native route and how many fell back to managed AI. Census projectiles are removed between batches.
internal static unsafe partial class ProjectileBridge
{
	private static readonly long[] _liveAiNative=new long[256],_liveAiManaged=new long[256];
	private static readonly List<int> _censusSlots=new List<int>(),_censusNpcSlots=new List<int>();
	private static int _censusNpcSpawned;
	private static int _censusNextType=1,_censusSpawned,_censusSpawnFailed,_censusSkipped;
	private static readonly SortedSet<int> _censusStyles=new SortedSet<int>();
	private const int CensusFirstTick=5,CensusBatch=50,CensusBatchTicks=20;

	internal static void CountLiveAi(int style,int route)
	{
		if(style<0||style>=_liveAiNative.Length)return;
		if(route==0)_liveAiManaged[style]++;else _liveAiNative[style]++;
	}

	internal static void AiCensusTick(long tick)
	{
		FishingCensusTick(tick);MiscCensusTick(tick);
		if(Environment.GetEnvironmentVariable("PROJECTILE_AI_CENSUS")!="1"||tick<CensusFirstTick||(tick-CensusFirstTick)%CensusBatchTicks!=0)return;
		foreach(int slot in _censusSlots)if(Main.projectile[slot].active)Main.projectile[slot].active=false;
		_censusSlots.Clear();
		foreach(int slot in _censusNpcSlots)if(Main.npc[slot].active)Main.npc[slot].active=false;
		_censusNpcSlots.Clear();
		bool damageCensus=Environment.GetEnvironmentVariable("PROJECTILE_DAMAGE_CENSUS")=="1";
		// The owner (Main.player[myPlayer], never updated on a server) never resets its minion slots, so after the first minion
		// every later one would be killed before its AI runs; reset them per batch.
		if(Environment.GetEnvironmentVariable("PROJECTILE_AI_CENSUS_STYLES")!=null){Player census=Main.player[Main.myPlayer];census.slotsMinions=0f;census.numMinions=0;}
		Vector2 at=new Vector2(Main.spawnTileX*16f,(Main.spawnTileY-12)*16f);
		for(int n=0;n<CensusBatch&&_censusNextType<ProjectileID.Count;n++,_censusNextType++)
		{
			int type=_censusNextType;
			// Types that only exist with spawner arguments: pristine itself throws when they are spawned bare (456 indexes Main.npc[-1]).
			if(type==456){_censusSkipped++;continue;}
			// PROJECTILE_AI_CENSUS_STYLES: only those styles, one projectile per batch (minions over the owner's slot limit are killed
			// before their AI runs, so a crowded batch can hide a minion style).
			string only=Environment.GetEnvironmentVariable("PROJECTILE_AI_CENSUS_STYLES");
			if(only!=null){Projectile probe=new Projectile();probe.SetDefaults(type);if(Array.IndexOf(only.Split(','),probe.aiStyle.ToString())<0)continue;if(n>0)break;}
			try
			{
				int slot=Projectile.NewProjectile((Terraria.DataStructures.IEntitySource)null,at.X+(n%10)*48f,at.Y-(n/10)*48f,3f,-1f,type,10,1f,Main.myPlayer);
				if(slot>=0&&slot<Main.maxProjectiles&&Main.projectile[slot].active){_censusSlots.Add(slot);_censusSpawned++;_censusStyles.Add(Main.projectile[slot].aiStyle);if(damageCensus){CensusSpawnTarget(Main.projectile[slot],n);CensusPlantTiles(Main.projectile[slot]);}}
				else _censusSpawnFailed++;
			}
			catch(Exception exception){_censusSpawnFailed++;Console.Error.WriteLine("[PROJECTILE-CENSUS] spawn type="+type+" threw "+exception.GetType().Name+": "+exception.Message);}
		}
	}

	// PROJECTILE_DAMAGE_CENSUS=1 (with the AI census): a hittable NPC on every census projectile, so friendly projectiles hit
	// something; every fifth is a plain blue slime (it can die), the rest blue slimes with a large life pool.
	private static void CensusSpawnTarget(Projectile projectile,int n)
	{
		Vector2 c=projectile.Center;int index=NPC.NewNPC(NPC.GetSpawnSourceForNaturalSpawn(),(int)c.X,(int)c.Y+12,1);
		if(index<0||index>=Main.maxNPCs||!Main.npc[index].active)return;
		NPC npc=Main.npc[index];if(n%5!=0){npc.lifeMax=100000;npc.life=100000;}_censusNpcSlots.Add(index);_censusNpcSpawned++;
	}

	// P26-005: cuttable grass plants (tile 3) in the empty cells around every census projectile, so CutTiles' native walk has
	// something to cut (tilesCut). Only empty cells are used; the plants stay cut.
	private static int _censusPlants;
	private static void CensusPlantTiles(Projectile projectile)
	{
		Point c=projectile.Center.ToTileCoordinates();
		for(int x=c.X-1;x<=c.X+1;x++)for(int y=c.Y-1;y<=c.Y+1;y++)
		{
			if(x<1||y<1||x>=Main.maxTilesX-1||y>=Main.maxTilesY-1)continue;Tile old=Main.tile[x,y];if(old!=null&&old.active())continue;
			Tile plant=new Tile();if(old!=null)plant.CopyFrom(old);plant.active(true);plant.type=3;plant.frameX=0;plant.frameY=0;TileGridBridge.Assign(Main.tile,x,y,plant);TileGridBridge.Resync(Main.tile,x,y);_censusPlants++;
		}
	}

	internal static void ReportAiCensus()
	{
		ReportFishingCensus();ReportMiscCensus();
		if(Environment.GetEnvironmentVariable("PROJECTILE_AI_CENSUS")!="1")return;
		Console.WriteLine("[PROJECTILE-DAMAGE-CENSUS] nativePveHits="+_nativePveHits+" nativePvpHits="+_nativePvpHits+" nativeEvpHits="+_nativeEvpHits+" tilesCut="+_nativeTilesCut+" plantsPlaced="+_censusPlants+" netMode="+Main.netMode+" targetsSpawned="+_censusNpcSpawned+" damageCensus="+(Environment.GetEnvironmentVariable("PROJECTILE_DAMAGE_CENSUS")=="1"?"on":"off"));
		List<int> missing=new List<int>(),managed=new List<int>();
		foreach(int style in _censusStyles){if(style!=0&&_liveAiNative[style]==0)missing.Add(style);if(_liveAiManaged[style]>0&&style!=0)managed.Add(style);}
		long native=0,fallback=0;for(int s=1;s<_liveAiNative.Length;s++){native+=_liveAiNative[s];fallback+=_liveAiManaged[s];}
		Console.WriteLine("[PROJECTILE-CENSUS] types="+(_censusNextType-1)+" spawned="+_censusSpawned+" spawnFailed="+_censusSpawnFailed+" skipped="+_censusSkipped+" styles="+_censusStyles.Count+" nativeCalls="+native+" managedCalls="+fallback+" missing="+(missing.Count==0?"none":string.Join(",",missing))+" managedStyles="+(managed.Count==0?"none":string.Join(",",managed)));
	}
}
