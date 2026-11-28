using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

// P27-004/005: reflection and Shimmer in Rust, and the PROJECTILE_MISC_CENSUS arm for P27-004..006.
//  - Reflection (projectile/damage_hit.rs phases 230-233): Rust decides CanBeReflected/CanReflectProjectile and writes the
//    reflected projectile; presentation 1150 is NPC.ReflectProjectile's sound and dusts. Damage host command 240 is retired.
//  - Shimmer (projectile/shimmer.rs): the scheduler's liquid component (domain 2, kind 12) runs the native pump
//    trs_projectile_shimmer_start/resume here instead of the adapter __PortDiagShimmer. Host: 2 Kill, 332 whether the rainbow
//    slime is still locked, 333 its unlock and spawn.
internal static unsafe partial class ProjectileBridge
{
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_shimmer_start(NativeProjectileRecord* record,NativeProjectileAux* aux,NativeProjectileAiContextInput* input,out NativeProjectileAiContextState state,out NativeProjectileKillCommand command);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_shimmer_resume(NativeProjectileAiContextState* state,NativeProjectileSchedulerHostResult* result,out NativeProjectileAiContextState output,out NativeProjectileKillCommand command);

	internal static long _nativeShimmerRuns,_nativeShimmerKills,_nativeShimmerRainbow,_nativeReflections;

	private static void ExecuteShimmer(Projectile projectile)
	{
		NativeProjectileRecord record=default;NativeProjectileAux aux=default;Pack(projectile,ref record,ref aux);int t=projectile.type;
		NativeProjectileAiContextInput input=new NativeProjectileAiContextInput{MyPlayer=Main.myPlayer,NetMode=Main.netMode,MaxTilesX=Main.maxTilesX,MaxTilesY=Main.maxTilesY,SelfPhaseblade=B(t>=0&&t<ProjectileID.Count&&ProjectileID.Sets.IsAPhaseblade[t])};
		int status=trs_projectile_shimmer_start(&record,&aux,&input,out NativeProjectileAiContextState state,out NativeProjectileKillCommand command);int steps=0;
		while(status==0&&command.Kind!=0&&steps++<16)
		{
			NativeProjectileSchedulerHostResult result=default;NativeProjectileRecord staged=state.Record;NativeProjectileAux stagedAux=state.Aux;Apply(projectile,ref staged,ref stagedAux);
			if(command.Kind==2){projectile.Kill();Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;_nativeShimmerKills++;}
			else if(command.Kind==332)result.BoolValue=B(!NPC.unlockedSlimeRainbowSpawn);
			else if(command.Kind==333)
			{
				NPC.unlockedSlimeRainbowSpawn=true;NetMessage.SendData(7);int index=NPC.NewNPC(projectile.GetNPCSource_FromThis(),command.Ints[0],command.Ints[1],681);
				NPC npc=Main.npc[index];npc.velocity=new Vector2(command.Floats[0],command.Floats[1]);npc.netUpdate=true;WorldGen.CheckAchievement_RealEstateAndTownSlimes();_nativeShimmerRainbow++;
			}
			else throw new NotSupportedException("P27 shimmer command "+command.Kind);
			status=trs_projectile_shimmer_resume(&state,&result,out NativeProjectileAiContextState output,out command);state=output;
		}
		if(status!=0||command.Kind!=0)throw new InvalidOperationException("P27 shimmer failed type="+projectile.type+" status="+status+" command="+command.Kind);
		NativeProjectileRecord final=state.Record;NativeProjectileAux finalAux=state.Aux;Apply(projectile,ref final,ref finalAux);_nativeShimmerRuns++;
	}

	// NPC.ReflectProjectile's presentation: Item150 and three dusts (velocity * 0.3).
	private static void ReflectPresentation(Projectile projectile)
	{
		SoundEngine.PlaySound(SoundID.Item150,projectile.position);
		for(int i=0;i<3;i++){int d=Dust.NewDust(projectile.position,projectile.width,projectile.height,31);Main.dust[d].velocity*=0.3f;}
		_nativeReflections++;
	}

	// PROJECTILE_MISC_CENSUS=1 (with PROJECTILE_LIVE=1): a stone floor and a sealed shimmer pool above the spawn, a pinned
	// reflecting slime, and the server's own player 255 (Main.myPlayer, the only owner a dedicated server acts for) holding a
	// golf club next to a cup. Every 20 ticks: a batch of projectiles dropped into the shimmer, friendly arrows at the slime,
	// a golf ball at the player's feet plus a club helper (722, which swings at once: channel is off), a ball rolled toward
	// the cup and one dropped onto it. Player 255 is marked active for the helper (AI_150 kills itself for an inactive owner).
	private static bool _miscReady;private static int _miscX,_miscY,_miscSlime=-1;
	private static readonly List<int> _miscSlots=new List<int>();private static long _miscSpawned;
	private static readonly int[] MiscShimmerTypes={1,14,48,502,469,181,30,15,282,936,13,25,10,41,117};

	private static void MiscSetTile(int x,int y,int type,bool shimmer)
	{
		if(x<1||y<1||x>=Main.maxTilesX-1||y>=Main.maxTilesY-1)return;
		Tile cell=new Tile();if(type>=0){cell.active(true);cell.type=(ushort)type;}else if(shimmer){cell.liquid=255;cell.liquidType(3);}
		TileGridBridge.Assign(Main.tile,x,y,cell);TileGridBridge.Resync(Main.tile,x,y);
	}

	internal static void MiscCensusTick(long tick)
	{
		if(Environment.GetEnvironmentVariable("PROJECTILE_MISC_CENSUS")!="1"||tick<CensusFirstTick)return;
		Player me=Main.player[Main.myPlayer];
		if(!_miscReady)
		{
			_miscReady=true;_miscX=Main.spawnTileX;_miscY=Math.Max(80,Main.spawnTileY-50);
			// Air from y-24 to y, a stone floor below; the pool (x+8..x+24, walls included) holds shimmer from y-5 to y.
			for(int x=_miscX-32;x<=_miscX+28;x++)for(int y=_miscY-24;y<=_miscY+4;y++)
			{
				bool floor=y>_miscY,poolWall=(x==_miscX+8||x==_miscX+24)&&y>=_miscY-6&&y<=_miscY,pool=x>_miscX+8&&x<_miscX+24&&y>=_miscY-5&&y<=_miscY;
				MiscSetTile(x,y,floor||poolWall?1:-1,pool);
			}
			MiscSetTile(_miscX-20,_miscY+1,476,false);
			me.active=true;me.dead=false;me.direction=1;me.gravDir=1f;me.channel=false;me.inventory[me.selectedItem].SetDefaults(4039);
			me.position=new Vector2((_miscX-12)*16f,(_miscY+1)*16f-me.height);me.velocity=Vector2.Zero;
			int s=NPC.NewNPC(NPC.GetSpawnSourceForNaturalSpawn(),_miscX*16,(_miscY-14)*16,1);if(s>=0&&s<Main.maxNPCs)_miscSlime=s;
		}
		if(_miscSlime>=0){NPC slime=Main.npc[_miscSlime];if(slime.active){slime.position=new Vector2(_miscX*16f,(_miscY-16)*16f);slime.velocity=Vector2.Zero;slime.reflectsProjectiles=true;slime.lifeMax=100000;slime.life=100000;}}
		me.active=true;me.position=new Vector2((_miscX-12)*16f,(_miscY+1)*16f-me.height);me.velocity=Vector2.Zero;me.channel=false;
		if((tick-CensusFirstTick)%20!=0)return;
		foreach(int slot in _miscSlots){Projectile p=Main.projectile[slot];if(p.active&&p.owner==Main.myPlayer)p.active=false;}
		_miscSlots.Clear();
		for(int k=0;k<MiscShimmerTypes.Length;k++)MiscSpawn((_miscX+10+k%13)*16f+4f,(_miscY-3)*16f,0f,2f,MiscShimmerTypes[k],10);
		if(_miscSlime>=0&&Main.npc[_miscSlime].active){Vector2 c=Main.npc[_miscSlime].Center;for(int k=0;k<3;k++)MiscSpawn(c.X-90f,c.Y-6f+k*6f,8f,0f,1,20);}
		Vector2 bottom=me.Bottom;int ball=MiscSpawn(bottom.X+10f,bottom.Y-4f,0f,0f,721,0);if(ball>=0)Main.projectile[ball].Center=new Vector2(bottom.X+10f,bottom.Y-4f);
		MiscSpawn(me.Center.X,me.Center.Y,0f,0f,722,0);
		MiscSpawn((_miscX-28)*16f,_miscY*16f,5f,-1f,721,0);
		MiscSpawn((_miscX-20)*16f+8f,_miscY*16f+4f,0f,0f,721,0);
	}

	private static int MiscSpawn(float x,float y,float vx,float vy,int type,int damage)
	{
		try
		{
			int slot=Projectile.NewProjectile((IEntitySource)null,x,y,vx,vy,type,damage,1f,Main.myPlayer);
			if(slot>=0&&slot<Main.maxProjectiles&&Main.projectile[slot].active){_miscSlots.Add(slot);_miscSpawned++;return slot;}
		}
		catch(Exception exception){Console.Error.WriteLine("[PROJECTILE-MISC-CENSUS] spawn type="+type+" threw "+exception.GetType().Name+": "+exception.Message);}
		return -1;
	}

	internal static void ReportMiscCensus()
	{
		if(Environment.GetEnvironmentVariable("PROJECTILE_MISC_CENSUS")!="1")return;
		Console.WriteLine("[PROJECTILE-MISC-CENSUS] shimmerRuns="+_nativeShimmerRuns+" shimmerKills="+_nativeShimmerKills+" rainbowSlimes="+_nativeShimmerRainbow+" reflections="+_nativeReflections+" golfSteps="+_nativeGolfSteps+" golfDust="+_nativeGolfDust+" golfCups="+_nativeGolfCups+" golfSwings="+_nativeGolfSwings+" golfShots="+_nativeGolfShots+" spawned="+_miscSpawned+" owner="+Main.myPlayer+" netMode="+Main.netMode+" area="+_miscX+","+_miscY);
	}
}
