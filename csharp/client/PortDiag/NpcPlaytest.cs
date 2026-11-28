using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

/// Scripted client play test of the NPC AI port (plans/57). NPC_PLAYTEST=1 with NPC_PLAYTEST_OUT=<dir> (and
/// ORACLE_HASH/ORACLE_WORLD/ORACLE_NOPAUSE, NPC_LIVE=1); NPC_PLAYTEST_ONLY=01,05 keeps a subset of the scenarios. It builds
/// an arena high above the spawn of a DISPOSABLE world copy and puts the LOCAL player (Main.myPlayer) in front of
/// surface mobs, ranged/underground mobs, town NPCs (at the real spawn, near the houses), critters, every boss (pushed
/// through its phases by setting its life to fractions), event enemies and lunar pillars, then lets the player die and
/// respawn among hostiles. The player is healed every tick (not god mode, so hits land and are counted). Natural spawns
/// are suppressed (NPC.noSpawnCycle) so only scripted NPCs run. Each phase records the per-AI-style native/managed/failed
/// call deltas (NpcPlaytestProbe.cs) and a screenshot; demo-result.txt holds PASS/FAIL per scenario. Smoke level only.
/// Scenario 10 (ABI 31) switches natural spawning back on (raised rates, battle buff) and holds the player in each biome
/// of the world (found by a tile scan), an event and a boss summon, so the native spawn units (entries 144-176) and the
/// one-call update run with a real player; it records the per-entry counters and the naturally spawned types.
public static class NpcPlaytest
{
	private sealed class Phase{public string Name,Sid;public int Ticks;public Action Enter;public Action<int> Step;public Action Leave;}
	private sealed class Scenario
	{
		public string Id,Title,Condition;public readonly List<string> Notes=new List<string>();public readonly List<(string name,bool ok)> Checks=new List<(string,bool)>();
		public readonly SortedSet<int> Expected=new SortedSet<int>();public readonly long[] Native=new long[256],Managed=new long[256],Fail=new long[256];public bool Ran;
		public long EntryFail;public readonly SortedSet<int> FailedEntries=new SortedSet<int>();
	}
	private sealed class Track
	{
		public int Slot,Type,Style,GoneAt=-1,Teleports;public string Label;public Vector2 Start,Last;public float StartDist,MinDist=float.MaxValue,MaxMove;public bool Targeted,Gone;public int LifeStart;
		public readonly SortedSet<int> States=new SortedSet<int>(),States1=new SortedSet<int>(),States2=new SortedSet<int>();public bool CloseDoorSeen,AttackSeen;
	}

	private static int _enabled=-1,_index,_t,_ax,_fy,_ux,_uy,_cy,_moon;
	private static bool _ready,_done,_capture,_night,_noHeal,_expectDeath;
	private static string _out,_shot;private static StreamWriter _trace;
	private static readonly List<Phase> _phases=new List<Phase>();
	private static readonly SortedDictionary<string,Scenario> _scenarios=new SortedDictionary<string,Scenario>(Comparer<string>.Create((a,b)=>{bool na=int.TryParse(a,out int ia),nb=int.TryParse(b,out int ib);if(na&&nb)return ia.CompareTo(ib);if(na!=nb)return na?-1:1;return string.CompareOrdinal(a,b);}));
	private static readonly List<Track> _tracks=new List<Track>();
	private static readonly List<string> _shots=new List<string>();
	private static long[] _n0,_m0,_f0,_runN,_runM,_runF,_e0n,_e0m,_e0f,_runEN,_runEM,_runEF;
	private static Vector2 _anchor;private static bool _anchored;
	private static FieldInfo _fNoSpawn;
	// Per-phase observations.
	private static int _hits,_damage,_hostileNew,_townProjNew,_lifeRef,_unexpectedDeaths;
	private static readonly SortedSet<int> _children=new SortedSet<int>();
	private static readonly bool[] _pWas=new bool[1000];private static readonly int[] _pLeft=new int[1000],_pType=new int[1000];

	private static Player Me=>Main.LocalPlayer;
	private static Scenario Cur=>_index<_phases.Count?S(_phases[_index].Sid):null;
	private static Scenario S(string id){if(!_scenarios.TryGetValue(id,out Scenario s)){s=new Scenario{Id=id};_scenarios[id]=s;}return s;}
	private static void Define(string id,string title,string condition){Scenario s=S(id);s.Title=title;s.Condition=condition;}

	public static void Tick()
	{
		if(_enabled==0)return;if(_enabled<0){_enabled=PortDiagEnv.Get("NPC_PLAYTEST")=="1"?1:0;if(_enabled==0)return;}
		if(_done||Main.gameMenu||Me==null||!Me.active)return;
		try
		{
			if(!_ready){Init();return;}
			Observe();
			Housekeeping();
			if(_index>=_phases.Count){Finish();return;}
			Phase p=_phases[_index];
			if(_t==0){StartPhase(p);}
			p.Step?.Invoke(_t);
			UpdateTracks();
			if(++_t>=p.Ticks){EndPhase(p);_index++;_t=0;}
		}
		catch(Exception e)
		{
			string name=_index<_phases.Count?_phases[_index].Name:"end";
			Console.WriteLine("[NPC-PLAYTEST] phase "+name+" threw "+e);Note("9","phase "+name+": "+e.GetType().Name+": "+e.Message);
			if(_index<_phases.Count){try{EndPhase(_phases[_index]);}catch{}}_index++;_t=0;
		}
	}

	// --- setup ---------------------------------------------------------------------------------------------------------

	private static void Init()
	{
		_out=PortDiagEnv.Get("NPC_PLAYTEST_OUT");if(string.IsNullOrEmpty(_out))throw new InvalidOperationException("NPC_PLAYTEST_OUT is required");
		Directory.CreateDirectory(_out);_trace=new StreamWriter(Path.Combine(_out,"phases.txt"),false){AutoFlush=true};
		_fNoSpawn=typeof(NPC).GetField("noSpawnCycle",BindingFlags.NonPublic|BindingFlags.Static);
		Main.autoSave=false;Main.dayTime=true;Main.time=27000.0;Main.StopRain(instant:true);Main.cloudAlpha=0f;
		_ax=Math.Max(130,Math.Min(Main.spawnTileX,Main.maxTilesX-130));_fy=Math.Max(60,Main.spawnTileY-70);
		_ux=_ax;_uy=Main.maxTilesY-100;_cy=Math.Min((int)Main.worldSurface+60,Main.maxTilesY-260);
		var town=new List<string>();for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&n.townNPC)town.Add(n.type+"@"+(int)(n.Center.X/16)+","+(int)(n.Center.Y/16)+(n.homeless?"":" home "+n.homeTileX+","+n.homeTileY));}
		Console.WriteLine("[NPC-PLAYTEST] world "+Main.worldName+" size="+Main.maxTilesX+"x"+Main.maxTilesY+" spawn="+Main.spawnTileX+","+Main.spawnTileY+" hardMode="+Main.hardMode+" expert="+Main.expertMode+" townNPCs="+town.Count+" ["+string.Join("; ",town)+"]");
		ClearAll();BuildArena();OutfitPlayer();
		Main.OnPostDraw+=Draw;
		_runN=NpcBridge.PlaytestNative();_runM=NpcBridge.PlaytestManaged();_runF=NpcBridge.PlaytestFailures();
		_runEN=NpcBridge.PlaytestEntryNative();_runEM=NpcBridge.PlaytestEntryManaged();_runEF=NpcBridge.PlaytestEntryFailures();
		_fRate=typeof(NPC).GetField("defaultSpawnRate",BindingFlags.Public|BindingFlags.NonPublic|BindingFlags.Static);_fMax=typeof(NPC).GetField("defaultMaxSpawns",BindingFlags.Public|BindingFlags.NonPublic|BindingFlags.Static);
		_hardMode0=Main.hardMode;_downedBoss3_0=NPC.downedBoss3;
		DefinePhases();
		string only=PortDiagEnv.Get("NPC_PLAYTEST_ONLY");
		if(!string.IsNullOrEmpty(only)){string[] keep=only.Split(',');_phases.RemoveAll(ph=>ph.Name!="00-arena"&&Array.FindIndex(keep,k=>ph.Name.StartsWith(k.Trim()))<0);}
		_ready=true;
		Console.WriteLine("[NPC-PLAYTEST] start live="+PortDiagEnv.NpcLive+" myPlayer="+Main.myPlayer+" netMode="+Main.netMode+" arena="+_ax+","+_fy+" cave="+_ax+","+_cy+" underworld="+_ux+","+_uy+" phases="+_phases.Count);
	}

	private static void Cell(int x,int y,int type,int liquid)
	{
		if(x<1||y<1||x>=Main.maxTilesX-1||y>=Main.maxTilesY-1)return;
		Tile cell=new Tile();if(type>=0){cell.active(true);cell.type=(ushort)type;}else if(liquid>=0){cell.liquid=255;cell.liquidType(liquid);}
		TileGridBridge.Assign(Main.tile,x,y,cell);TileGridBridge.Resync(Main.tile,x,y);
	}
	private static void Frame(int x0,int x1,int y0,int y1){for(int x=x0;x<=x1;x++)for(int y=y0;y<=y1;y++)if(x>0&&y>0&&x<Main.maxTilesX-1&&y<Main.maxTilesY-1)WorldGen.SquareTileFrame(x,y,resetFrame:true);Main.instance.ClearCachedTileDraws();}

	// Sky arena (offsets from _ax, rows from _fy; row 0 is the air row the player stands in, rows 1..16 a stone floor
	// worms can burrow through), 40 rows of air above it. The underworld box for the Wall of Flesh is built when needed.
	private static void BuildArena()
	{
		for(int x=-100;x<=100;x++)for(int y=-40;y<=16;y++)Cell(_ax+x,_fy+y,y>=1?TileID.Stone:-1,-1);
		Frame(_ax-100,_ax+100,_fy-40,_fy+16);
	}
	// Cave pocket below the surface (worms despawn and dive while their target is above Main.worldSurface): stone
	// floor rows 1..8 and ceiling rows -24..-17, air between; the rest of the rock stays natural.
	private static void BuildCave()
	{
		for(int x=-50;x<=50;x++)for(int y=-24;y<=8;y++)Cell(_ax+x,_cy+y,y>=1||y<=-17?TileID.Stone:-1,-1);
		Frame(_ax-51,_ax+51,_cy-25,_cy+9);
	}
	private static Vector2 CFloor(float xOff)=>new Vector2((_ax+xOff)*16f+8f,(_cy+1)*16f);
	private static Vector2 CAir(float xOff,float yOff)=>new Vector2((_ax+xOff)*16f+8f,(_cy+yOff)*16f+8f);
	// A one-room wooden house on a flat wooden floor at the spawn, a closed door in each side wall (x = -HouseHalf and +HouseHalf), so
	// town NPCs walking in and out have doors to open (the world has no house near its spawn). Narrow (walls at +-6) so
	// wandering NPCs reach a door often.
	private const int HouseHalf=6;
	private static void BuildHouse()
	{
		int sx=Main.spawnTileX,sy=Main.spawnTileY;
		for(int x=-34;x<=34;x++){for(int y=-14;y<=-1;y++)Cell(sx+x,sy+y,-1,-1);for(int y=0;y<=2;y++)Cell(sx+x,sy+y,TileID.WoodBlock,-1);}
		for(int x=-HouseHalf;x<=HouseHalf;x++)Cell(sx+x,sy-7,TileID.WoodBlock,-1);
		foreach(int x in new[]{-HouseHalf,HouseHalf})for(int y=-7;y<=-4;y++)Cell(sx+x,sy+y,TileID.WoodBlock,-1);
		Frame(sx-35,sx+35,sy-15,sy+3);
		foreach(int x in new[]{-HouseHalf,HouseHalf}){bool placed=WorldGen.PlaceDoor(sx+x,sy-2,TileID.ClosedDoor);for(int y=-3;y<=-1;y++)TileGridBridge.Resync(Main.tile,sx+x,sy+y);if(!placed)Note("3","door at x"+(x<0?"":"+")+x+" not placed");}
		Frame(sx-HouseHalf-2,sx+HouseHalf+2,sy-8,sy+1);
		// NPCs already standing where the floor was laid (the Guide lives next to the spawn) are lifted onto it, or they
		// would stay embedded in the new floor (first house run: the Guide moved 13 px in a minute).
		for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(!n.active)continue;int tx=(int)(n.Center.X/16f);if(tx<sx-34||tx>sx+34||n.position.Y+n.height<(sy-14)*16f||n.position.Y>(sy+3)*16f)continue;n.position.Y=sy*16f-n.height;n.velocity=Vector2.Zero;}
	}
	private static void BuildUnderworld()
	{
		for(int x=-60;x<=60;x++)for(int y=-30;y<=5;y++)Cell(_ux+x,_uy+y,y>=1?TileID.Ash:-1,-1);
		Frame(_ux-60,_ux+60,_uy-30,_uy+5);
	}

	private static void OutfitPlayer()
	{
		Player me=Me;
		for(int i=0;i<me.inventory.Length;i++)me.inventory[i]=new Item();
		for(int i=0;i<me.armor.Length;i++)me.armor[i]=new Item();
		for(int i=0;i<me.miscEquips.Length;i++)me.miscEquips[i]=new Item();
		for(int i=0;i<me.buffType.Length;i++){me.buffType[i]=0;me.buffTime[i]=0;}
		me.statLifeMax=500;me.statLife=500;me.dead=false;
		me.inventory[0]=new Item();me.inventory[0].SetDefaults(ItemID.Wood);me.selectedItemState.Select(0);
	}

	private static void StandAt(Vector2 feet)
	{
		Player me=Me;me.position=new Vector2(feet.X-me.width/2f,feet.Y-me.height);me.velocity=Vector2.Zero;me.fallStart=(int)(me.position.Y/16f);me.gravDir=1f;
		_anchor=feet;_anchored=true;
	}
	private static Vector2 Floor(float xOff)=>new Vector2((_ax+xOff)*16f+8f,(_fy+1)*16f);
	private static Vector2 Air(float xOff,float yOff)=>new Vector2((_ax+xOff)*16f+8f,(_fy+yOff)*16f+8f);
	private static void Stand(float xOff=0){StandAt(Floor(xOff));}
	private static Vector2 SpawnFeet()=>new Vector2(Main.spawnTileX*16f+8f,Main.spawnTileY*16f);

	// --- per tick ------------------------------------------------------------------------------------------------------

	private static void Observe()
	{
		Player me=Me;
		if(!me.dead&&me.statLife<_lifeRef){_hits++;_damage+=_lifeRef-me.statLife;}
		for(int i=0;i<Main.maxNPCs;i++)
		{
			NPC n=Main.npc[i];bool isNew=n.active&&(!_npcWas[i]||n.type!=_npcWasType[i]);
			if(isNew&&_spawnOn&&!n.townNPC&&!_scripted.Contains(i)&&!BossParts.Contains(n.type)){_natural.TryGetValue(n.type,out int c);_natural[n.type]=c+1;}
			_npcWas[i]=n.active;_npcWasType[i]=n.type;
		}
		for(int i=0;i<1000;i++)
		{
			Projectile p=Main.projectile[i];bool isNew=p.active&&(!_pWas[i]||p.type!=_pType[i]||p.timeLeft>_pLeft[i]);
			if(isNew){if(p.hostile)_hostileNew++;if(p.npcProj)_townProjNew++;}
			_pWas[i]=p.active;_pLeft[i]=p.timeLeft;_pType[i]=p.type;
		}
	}

	private static void Housekeeping()
	{
		Player me=Me;
		if(!_spawnOn)_fNoSpawn?.SetValue(null,true);
		Main.dayTime=!_night;Main.time=_night?16200.0:27000.0;Main.autoSave=false;if(Main.raining)Main.StopRain(instant:true);Main.slimeRain=false;
		Main.invasionType=0;Main.bloodMoon=_bloodMoon;Main.eclipse=false;Main.pumpkinMoon=_moon==1;Main.snowMoon=_moon==2;
		if(!me.dead){me.AddBuff(BuffID.ObsidianSkin,600);me.AddBuff(BuffID.Ironskin,600);me.AddBuff(BuffID.Endurance,600);me.AddBuff(BuffID.Gills,600);if(_spawnOn)me.AddBuff(BuffID.Battle,600);}
		if(me.dead&&!_expectDeath)
		{
			_unexpectedDeaths++;Note("9w","the local player died unexpectedly in phase "+(_index<_phases.Count?_phases[_index].Name:"end")+" (revived in place)");
			me.Spawn(PlayerSpawnContext.ReviveFromDeath);me.dead=false;me.statLife=me.statLifeMax2;if(_anchored)StandAt(_anchor);
		}
		if(!me.dead&&!_noHeal&&me.statLife<me.statLifeMax2)me.statLife=me.statLifeMax2;
		if(!me.dead&&_anchored&&Vector2.Distance(me.Bottom,_anchor)>16f*14f)StandAt(_anchor);
		_lifeRef=me.statLife;
	}

	private static void UpdateTracks()
	{
		foreach(Track tr in _tracks)
		{
			if(tr.Gone)continue;NPC n=Main.npc[tr.Slot];
			if(!n.active||n.type!=tr.Type){tr.Gone=true;tr.GoneAt=_t;continue;}
			float d=Vector2.Distance(n.Center,Me.Center);if(d<tr.MinDist)tr.MinDist=d;
			float mv=Vector2.Distance(n.Center,tr.Start);if(mv>tr.MaxMove)tr.MaxMove=mv;
			if(Vector2.Distance(n.Center,tr.Last)>80f&&n.velocity.Length()<40f)tr.Teleports++;
			tr.Last=n.Center;if(n.target==Main.myPlayer)tr.Targeted=true;tr.States.Add((int)n.ai[0]);if(tr.States1.Count<64)tr.States1.Add((int)n.ai[1]);if(tr.States2.Count<64)tr.States2.Add((int)n.ai[2]);
			if(n.townNPC){if(n.closeDoor)tr.CloseDoorSeen=true;int a=(int)n.ai[0];if(a==10||a==12||a==13||a==14||a==15)tr.AttackSeen=true;}
		}
		if(_t%30==0){var tracked=new HashSet<int>(_tracks.Where(x=>!x.Gone).Select(x=>x.Slot));for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&!tracked.Contains(i)&&!n.townNPC)_children.Add(n.type);}}
	}

	private static void StartPhase(Phase p)
	{
		_n0=NpcBridge.PlaytestNative();_m0=NpcBridge.PlaytestManaged();_f0=NpcBridge.PlaytestFailures();
		_e0n=NpcBridge.PlaytestEntryNative();_e0m=NpcBridge.PlaytestEntryManaged();_e0f=NpcBridge.PlaytestEntryFailures();
		_natural.Clear();_scripted.Clear();for(int i=0;i<Main.maxNPCs;i++){_npcWas[i]=Main.npc[i].active;_npcWasType[i]=Main.npc[i].type;}
		_hits=0;_damage=0;_hostileNew=0;_townProjNew=0;_children.Clear();_tracks.Clear();_unexpectedDeaths=0;
		S(p.Sid).Ran=true;
		Main.NewText("NPC play test: "+p.Name,Color.Yellow);Console.WriteLine("[NPC-PLAYTEST] phase "+p.Name+" tick="+Main.GameUpdateCount);
		p.Enter?.Invoke();
	}
	private static void EndPhase(Phase p)
	{
		p.Leave?.Invoke();
		long[] n=NpcBridge.PlaytestNative(),m=NpcBridge.PlaytestManaged(),f=NpcBridge.PlaytestFailures();Scenario s=S(p.Sid);
		var parts=new List<string>();long fails=0;
		for(int i=0;i<256;i++){long dn=n[i]-_n0[i],dm=m[i]-_m0[i],df=f[i]-_f0[i];s.Native[i]+=dn;s.Managed[i]+=dm;s.Fail[i]+=df;fails+=df;if(dn!=0||dm!=0||df!=0)parts.Add(i+":"+dn+(dm!=0?"/m"+dm:"")+(df!=0?"/F"+df:""));}
		long[] en=NpcBridge.PlaytestEntryNative(),em=NpcBridge.PlaytestEntryManaged(),ef=NpcBridge.PlaytestEntryFailures();long entryFails=0;var spawnParts=new List<string>();
		for(int e=0;e<NpcBridge.PlaytestEntries;e++){long d=ef[e]-_e0f[e];entryFails+=d;s.EntryFail+=d;if(d>0)s.FailedEntries.Add(e);}
		foreach(int e in SpawnEntries){long dn=en[e]-_e0n[e],dm=em[e]-_e0m[e],df=ef[e]-_e0f[e];if(dn+dm+df>0)spawnParts.Add(e+":"+dn+(dm!=0?"/m"+dm:"")+(df!=0?"/F"+df:""));}
		string line="PHASE "+p.Name+" hits="+_hits+" damage="+_damage+" hostileProjectiles="+_hostileNew+" townProjectiles="+_townProjNew+" failures="+fails+" entryFailures="+entryFails+(_unexpectedDeaths>0?" unexpectedDeaths="+_unexpectedDeaths:"")+" spawnEntries="+(spawnParts.Count==0?"none":string.Join(",",spawnParts))+(_natural.Count>0?" natural="+string.Join(",",_natural.Select(kv=>kv.Key+"x"+kv.Value)):"")+" styles="+string.Join(",",parts)+(_children.Count>0?" otherTypes="+string.Join(",",_children):"");
		_trace.WriteLine(line);Console.WriteLine("[NPC-PLAYTEST] "+line);
		ClearAll();_tracks.Clear();_noHeal=false;_expectDeath=false;
	}

	// --- NPC helpers ---------------------------------------------------------------------------------------------------

	private static Track Spawn(int type,Vector2 bottom,string label=null,bool expect=true,int life=0)
	{
		int slot=NPC.NewNPC(new EntitySource_DebugCommand(),(int)bottom.X,(int)bottom.Y,type);
		if(slot<0||slot>=Main.maxNPCs||!Main.npc[slot].active||Main.npc[slot].type!=type){Note(_phases[_index].Sid,"spawn of type "+type+" failed (slot "+slot+")");return null;}
		_scripted.Add(slot);
		NPC n=Main.npc[slot];if(life>0){n.lifeMax=life;n.life=life;}
		if(expect)Cur.Expected.Add(n.aiStyle);
		Track tr=new Track{Slot=slot,Type=type,Style=n.aiStyle,Label=label??("type"+type),Start=n.Center,Last=n.Center,StartDist=Vector2.Distance(n.Center,Me.Center),LifeStart=n.life};
		_tracks.Add(tr);NpcBridge.InvalidateContext();return tr;
	}
	private static Track Adopt(int slot,string label)
	{
		NPC n=Main.npc[slot];Track tr=new Track{Slot=slot,Type=n.type,Style=n.aiStyle,Label=label,Start=n.Center,Last=n.Center,StartDist=Vector2.Distance(n.Center,Me.Center),LifeStart=n.life};
		_tracks.Add(tr);Cur.Expected.Add(n.aiStyle);return tr;
	}

	/// Removes every non-town NPC (and any boss parts and minions) and every hostile or town-NPC projectile.
	private static void ClearAll()
	{
		for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&!n.townNPC){n.active=false;n.life=0;}}
		for(int i=0;i<1000;i++){Projectile p=Main.projectile[i];if(p.active&&(p.hostile||p.npcProj||p.owner==255))p.active=false;}
		Main.wofNPCIndex=-1;NpcBridge.InvalidateContext();
	}

	// Follows a worm's chain from the head (ai[0] = next segment, the next one's ai[1] = this one).
	private static (int segs,int broken) WormChain(int head)
	{
		int segs=1,broken=0,cur=head;var seen=new HashSet<int>{head};
		for(int step=0;step<300;step++)
		{
			NPC c=Main.npc[cur];int next=(int)c.ai[0];if(next<=0||next>=Main.maxNPCs||seen.Contains(next))break;
			NPC nx=Main.npc[next];if(!nx.active){broken++;break;}
			if((int)nx.ai[1]!=cur||Vector2.Distance(nx.Center,c.Center)>4f*Math.Max(Math.Max(c.width,c.height),Math.Max(nx.width,nx.height)))broken++;
			seen.Add(next);segs++;cur=next;
		}
		return (segs,broken);
	}

	private static string Brief(Track tr)=>tr.Label+"(style "+tr.Style+") targeted="+tr.Targeted+" approach="+(int)(tr.StartDist-(tr.MinDist==float.MaxValue?tr.StartDist:tr.MinDist))+"px moved="+(int)tr.MaxMove+"px"+(tr.Teleports>0?" teleports="+tr.Teleports:"")+(tr.Gone?" goneAt="+tr.GoneAt:"");

	// --- phases --------------------------------------------------------------------------------------------------------

	private static void Add(string sid,string name,int ticks,Action enter,Action<int> step,Action leave)=>_phases.Add(new Phase{Sid=sid,Name=name,Ticks=ticks,Enter=enter,Step=step,Leave=leave});
	private static void Check(string sid,string name,bool ok)=>S(sid).Checks.Add((name,ok));

	private static void DefinePhases()
	{
		Define("1","Surface night mobs target, approach and hit the player","slimes/zombies/demon eyes: native calls>0, 0 failures, all target the player, most approach, player damage taken>0");
		Define("2","Underground/ranged mobs (cave pocket below the surface): shooters, casters, bats, worms","native calls>0 per style, 0 failures, NPC projectiles>0, a caster teleported, bats moved, worm chains linked");
		Define("3","Town NPCs near the houses","style 7 native>0, 0 failures, they walk, none vanish, a town NPC attacks a nearby hostile (door use reported)");
		Define("4","Critters and ambient","native>0 per style, 0 failures, most move, none crash");
		Define("5","Pre-hardmode bosses through their phases","per boss: native>0, 0 failures, targets the player, >=2 distinct values in ai[0..2] (worms: chain linked)");
		Define("6","Hardmode bosses through their phases","per boss: native>0, 0 failures, targets the player, >=2 distinct values in ai[0..2] (worms: chain linked)");
		Define("7","Event enemies and lunar pillars","native>0 per style, 0 failures, they target the player, NPC projectiles>0, player hit");
		Define("8","Death and respawn among hostiles","the player dies, respawns, hostiles keep running natively, 0 failures");

		Add("0","00-arena",60,()=>{_night=false;Stand(0);},t=>{if(t==40)Shot("00-arena");},null);

		// 1. Surface night mobs.
		Add("1","01-surface-night",900,()=>{
				_night=true;Stand(0);
				Spawn(NPCID.BlueSlime,Floor(18),"blue slime");Spawn(NPCID.BlueSlime,Floor(-16),"blue slime");
				Spawn(NPCID.Zombie,Floor(-24),"zombie");Spawn(NPCID.Zombie,Floor(-30),"zombie");Spawn(NPCID.Zombie,Floor(26),"zombie");
				Spawn(NPCID.DemonEye,Air(-22,-12),"demon eye");Spawn(NPCID.DemonEye,Air(24,-14),"demon eye");},
			t=>{if(t==360)Shot("01-surface-night");},
			()=>{
				int targeted=_tracks.Count(x=>x.Targeted),approached=_tracks.Count(x=>x.StartDist-x.MinDist>64f);
				Check("1","all target the player",targeted==_tracks.Count&&_tracks.Count>0);Check("1","most approach (>=2/3)",approached*3>=_tracks.Count*2);Check("1","player hit",_hits>0);
				S("1").Notes.Add("hits="+_hits+" damage="+_damage+" targeted="+targeted+"/"+_tracks.Count+" approached="+approached);
				foreach(Track tr in _tracks)S("1").Notes.Add("  "+Brief(tr));});

		// 2. Underground/ranged.
		Add("2","02-ranged-underground",1200,()=>{
				_night=true;BuildCave();StandAt(CFloor(0));
				Spawn(NPCID.SkeletonArcher,CFloor(22),"skeleton archer",life:2000);Spawn(NPCID.GoblinArcher,CFloor(-26),"goblin archer",life:2000);
				Spawn(NPCID.DarkCaster,CFloor(-18),"dark caster",life:2000);Spawn(NPCID.GoblinSorcerer,CFloor(28),"goblin sorcerer",life:2000);
				Spawn(NPCID.CaveBat,CAir(-10,-10),"cave bat",life:2000);Spawn(NPCID.GiantBat,CAir(12,-10),"giant bat",life:2000);
				Spawn(NPCID.GiantWormHead,CFloor(10)+new Vector2(0,16f*5),"giant worm");Spawn(NPCID.DiggerHead,CFloor(-8)+new Vector2(0,16f*6),"digger");},
			t=>{if(t==420)Shot("02a-ranged");if(t==900)Shot("02b-worms");
				if(t==1100){foreach(Track tr in _tracks.Where(x=>x.Style==6&&!x.Gone)){var (segs,broken)=WormChain(tr.Slot);S("2").Notes.Add("  "+tr.Label+" chain at t=1100: segments="+segs+" broken="+broken);tr.States.Add(10000+segs*10+Math.Min(broken,9));}}},
			()=>{
				Scenario s=S("2");
				bool caster=_tracks.Any(x=>x.Style==8&&x.Teleports>0);bool bats=_tracks.Where(x=>x.Style==14).All(x=>x.MaxMove>48f);
				var worms=_tracks.Where(x=>x.Style==6).ToList();bool wormsOk=worms.Count>0&&worms.All(x=>x.States.Any(v=>v>=10000&&(v-10000)/10>=3&&(v%10)==0));
				Check("2","NPC projectiles spawned",_hostileNew>0);Check("2","a caster teleported",caster);Check("2","bats moved",bats);Check("2","worm chains linked (>=3 segments, 0 broken)",wormsOk);
				s.Notes.Add("hits="+_hits+" damage="+_damage+" hostileProjectiles="+_hostileNew+" otherTypes="+string.Join(",",_children));
				foreach(Track tr in _tracks)s.Notes.Add("  "+Brief(tr));});

		// 3. Town NPCs at the real spawn (houses), for a minute of game time; at t=1500 two tough zombies walk in.
		Add("3","03-town",3600,()=>{
				_night=false;BuildHouse();StandAt(SpawnFeet());
				var present=new HashSet<int>();for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&n.townNPC){present.Add(n.type);}}
				int k=0;foreach(int type in new[]{(int)NPCID.Guide,NPCID.Merchant,NPCID.Nurse,NPCID.ArmsDealer,NPCID.Demolitionist})
				{if(!present.Contains(type)){Vector2 at=SpawnFeet()+new Vector2(new[]{-3,3,-15,16,-24}[k]*16f,-32f);Spawn(type,at,"spawned town "+type);}k++;}
				for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&n.townNPC&&!_tracks.Any(x=>x.Slot==i))Adopt(i,"town "+n.type+(n.homeless?" homeless":" home "+n.homeTileX+","+n.homeTileY));}
				_doorsAtStart=CountDoors(out _openAtStart);
				S("3").Notes.Add("town NPCs="+_tracks.Count+" doors (house built at the spawn) within 80x40 tiles of spawn: closed="+_doorsAtStart+" open="+_openAtStart);},
			t=>{
				foreach(Track tr in _tracks){NPC n=Main.npc[tr.Slot];if(n.active&&n.townNPC)n.life=n.lifeMax;}
				if(t==1500){Vector2 f=SpawnFeet();_zombieA=Spawn(NPCID.Zombie,f+new Vector2(-6*16f,-48f),"zombie (intruder, inside)",life:3000);_zombieB=Spawn(NPCID.Zombie,f+new Vector2(22*16f,-48f),"zombie (intruder, outside)",life:3000);}
				if(t%300==0){CountDoors(out int open);_maxOpen=Math.Max(_maxOpen,open);}
				if(t==900)Shot("03a-town");if(t==2000)Shot("03b-town-defence");if(t==3300)Shot("03c-town-late");},
			()=>{
				Scenario s=S("3");var town=_tracks.Where(x=>x.Type!=NPCID.Zombie).ToList();
				int walked=town.Count(x=>x.MaxMove>32f||x.States.Contains(1)),vanished=town.Count(x=>x.Gone),doors=town.Count(x=>x.CloseDoorSeen),attackers=town.Count(x=>x.AttackSeen);
				int zombieLoss=0;foreach(Track z in new[]{_zombieA,_zombieB})if(z!=null){NPC n=Main.npc[z.Slot];zombieLoss+=z.Gone?z.LifeStart:Math.Max(0,z.LifeStart-n.life);}
				Check("3","most walk (>=1/2)",walked*2>=town.Count&&town.Count>0);Check("3","none vanish",vanished==0);Check("3","a town NPC attacks a hostile (attack state, town projectile or zombie damage)",attackers>0||_townProjNew>0||zombieLoss>0);
				s.Notes.Add("town="+town.Count+" walked="+walked+" vanished="+vanished+" usedDoors(closeDoor seen)="+doors+" openDoorsMax="+_maxOpen+" attackers="+attackers+" townProjectiles="+_townProjNew+" zombieDamageTaken="+zombieLoss+" playerHits="+_hits);
				if(_doorsAtStart+_openAtStart==0)s.Notes.Add("no doors near the spawn: door use not checkable here");else Check("3","doors used (closeDoor seen or a door opened)",doors>0||_maxOpen>_openAtStart);
				foreach(Track tr in _tracks)s.Notes.Add("  "+Brief(tr)+(tr.CloseDoorSeen?" door":"")+(tr.AttackSeen?" attack":"")+" states="+string.Join("/",tr.States.Take(12)));
				_maxOpen=0;});

		// 4. Critters (day).
		Add("4","04-critters",900,()=>{
				_night=false;Stand(0);int k=0;
				foreach(int type in new[]{(int)NPCID.Bunny,NPCID.Squirrel,NPCID.Snail,NPCID.Duck,NPCID.Frog,NPCID.Mouse,NPCID.Grasshopper,NPCID.Worm,NPCID.GoldfishWalker})
				{Spawn(type,Floor((k%2==0?-1:1)*(6+4*(k/2))),null);k++;}
				Spawn(NPCID.Bird,Air(-12,-8),"bird");Spawn(NPCID.Butterfly,Air(8,-6),"butterfly");Spawn(NPCID.Firefly,Air(-4,-7),"firefly");Spawn(NPCID.Firefly,Air(16,-9),"firefly");},
			t=>{if(t==300)Shot("04-critters");},
			()=>{
				Scenario s=S("4");int moved=_tracks.Count(x=>x.MaxMove>8f),alive=_tracks.Count(x=>!x.Gone);
				Check("4","most move (>=2/3)",moved*3>=_tracks.Count*2);Check("4","most stay (>=2/3 active)",alive*3>=_tracks.Count*2);
				s.Notes.Add("critters="+_tracks.Count+" moved="+moved+" stillActive="+alive);foreach(Track tr in _tracks)s.Notes.Add("  "+Brief(tr));});

		// 5. Pre-hardmode bosses.
		Boss("5","05a-king-slime",new[]{(int)NPCID.KingSlime},new[]{Floor(20)},0.6f,0.3f,null);
		Boss("5","05b-eye-of-cthulhu",new[]{(int)NPCID.EyeofCthulhu},new[]{Air(26,-14)},0.6f,0.3f,null);
		Boss("5","05c-eater-of-worlds",new[]{(int)NPCID.EaterofWorldsHead},new[]{Floor(20)+new Vector2(0,16f*8)},0.6f,0.3f,null,worm:true);
		Boss("5","05d-brain-of-cthulhu",new[]{(int)NPCID.BrainofCthulhu},new[]{Air(22,-10)},0.6f,0.3f,t=>{if(t==300){int c=0;for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&n.type==NPCID.Creeper){n.active=false;c++;}}S("5").Notes.Add("  brain of cthulhu: removed "+c+" creepers at t=300 (phase 2)");NpcBridge.InvalidateContext();}});
		Boss("5","05e-skeletron",new[]{(int)NPCID.SkeletronHead},new[]{Air(22,-14)},0.6f,0.3f,null);
		Boss("5","05f-queen-bee",new[]{(int)NPCID.QueenBee},new[]{Air(22,-12)},0.6f,0.3f,null);
		Boss("5","05g-deerclops",new[]{(int)NPCID.Deerclops},new[]{Floor(20)},0.6f,0.3f,null);

		// 6. Hardmode bosses.
		Boss("6","06a-wall-of-flesh",new int[0],new Vector2[0],0.6f,0.3f,null,underworld:true);
		Boss("6","06b-the-twins",new[]{(int)NPCID.Retinazer,NPCID.Spazmatism},new[]{Air(24,-14),Air(-24,-14)},0.6f,0.3f,null);
		Boss("6","06c-the-destroyer",new[]{(int)NPCID.TheDestroyer},new[]{Floor(22)+new Vector2(0,16f*8)},0.6f,0.3f,null,worm:true);
		Boss("6","06d-skeletron-prime",new[]{(int)NPCID.SkeletronPrime},new[]{Air(22,-14)},0.6f,0.3f,null);
		Boss("6","06e-plantera",new[]{(int)NPCID.Plantera},new[]{Air(20,-8)},0.6f,0.3f,null,marker:()=>_children.Contains(NPCID.PlanterasTentacle));
		Boss("6","06f-golem",new[]{(int)NPCID.Golem},new[]{Floor(18)},0.6f,0.3f,null);
		Boss("6","06g-queen-slime",new[]{(int)NPCID.QueenSlimeBoss},new[]{Floor(20)},0.6f,0.3f,null);
		Boss("6","06h-duke-fishron",new[]{(int)NPCID.DukeFishron},new[]{Air(24,-10)},0.4f,0.1f,null);
		Boss("6","06i-empress-of-light",new[]{(int)NPCID.HallowBoss},new[]{Air(0,-14)},0.6f,0.3f,null);
		Boss("6","06j-lunatic-cultist",new[]{(int)NPCID.CultistBoss},new[]{Floor(14)},0.6f,0.3f,null);
		Boss("6","06k-moon-lord",new[]{(int)NPCID.MoonLordCore},new[]{Air(0,-12)},0.6f,0.3f,t=>{if(t==620){int c=0;for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&(n.type==NPCID.MoonLordHand||n.type==NPCID.MoonLordHead)){n.life=0;n.checkDead();c++;}}S("6").Notes.Add("  moon lord: killed "+c+" hands/head at t=620 (true eyes, exposed core)");}},ticks:1500);
		Boss("6","06l-betsy",new[]{(int)NPCID.DD2Betsy},new[]{Air(24,-12)},0.6f,0.3f,null);

		// 7. Event enemies (spawned directly, no invasion) and lunar pillars.
		Event("07a-goblin-army",new[]{(int)NPCID.GoblinPeon,NPCID.GoblinThief,NPCID.GoblinWarrior,NPCID.GoblinSorcerer,NPCID.GoblinArcher});
		Event("07b-pirates",new[]{(int)NPCID.PirateDeckhand,NPCID.PirateCorsair,NPCID.PirateDeadeye,NPCID.PirateCrossbower,NPCID.PirateCaptain,NPCID.Parrot});
		Event("07c-martians",new[]{(int)NPCID.GrayGrunt,NPCID.RayGunner,NPCID.MartianOfficer,NPCID.BrainScrambler,NPCID.GigaZapper,NPCID.MartianEngineer,NPCID.MartianDrone,NPCID.Scutlix,NPCID.MartianSaucerCore});
		Event("07d-pumpkin-moon",moon:1,types:new[]{(int)NPCID.Scarecrow1,NPCID.Splinterling,NPCID.Hellhound,NPCID.Poltergeist,NPCID.HeadlessHorseman,NPCID.MourningWood,NPCID.Pumpking});
		Event("07e-frost-moon",moon:2,types:new[]{(int)NPCID.ZombieElf,NPCID.GingerbreadMan,NPCID.ElfArcher,NPCID.Nutcracker,NPCID.Yeti,NPCID.ElfCopter,NPCID.Krampus,NPCID.Flocko,NPCID.Everscream,NPCID.SantaNK1,NPCID.IceQueen});
		Event("07f-lunar-pillars",new[]{(int)NPCID.LunarTowerSolar,NPCID.LunarTowerVortex,NPCID.LunarTowerNebula,NPCID.LunarTowerStardust},pillars:true);
		Add("7","07-report",5,null,null,()=>{
			Scenario s=S("7");Check("7","NPC projectiles spawned (all event groups)",_eventProjectiles>0);Check("7","player hit (all event groups)",_eventHits>0);
			s.Notes.Insert(0,"total hostileProjectiles="+_eventProjectiles+" playerHits="+_eventHits);});

		// 8. Death and respawn among hostiles.
		Add("8","08-death-respawn",1200,()=>{
				_night=true;Stand(0);_noHeal=true;_expectDeath=true;_died=false;_respawned=false;_diedAt=-1;_respawnAt=-1;_nativeAfterRespawn0=-1;
				foreach(int x in new[]{-5,-3,3,5})Spawn(NPCID.Zombie,Floor(x),"zombie",life:2000);Spawn(NPCID.DemonEye,Air(-10,-8),"demon eye",life:2000);Spawn(NPCID.SkeletonArcher,Floor(16),"skeleton archer",life:2000);
				Me.statLife=40;},
			t=>{
				Player me=Me;
				if(me.dead&&!_died){_died=true;_diedAt=t;me.respawnTimer=Math.Min(me.respawnTimer,120);Shot("08a-dead");}
				if(!_died&&t==420){me.KillMe(PlayerDeathReason.ByCustomReason("NPC play test"),9999.0,0);S("8").Notes.Add("the hostiles had not killed the player by t=420; KillMe forced");}
				if(_died&&!_respawned&&!me.dead){_respawned=true;_respawnAt=t;_noHeal=false;_expectDeath=false;Stand(0);_nativeAfterRespawn0=Sum(NpcBridge.PlaytestNative());}
				if(_respawned&&t==_respawnAt+120)Shot("08b-respawned");},
			()=>{
				Scenario s=S("8");long after=_nativeAfterRespawn0<0?0:Sum(NpcBridge.PlaytestNative())-_nativeAfterRespawn0;int alive=_tracks.Count(x=>!x.Gone);
				Check("8","player died",_died);Check("8","player respawned",_respawned);Check("8","NPC AI ran natively after the respawn",after>0);
				s.Notes.Add("diedAt="+_diedAt+" respawnAt="+_respawnAt+" nativeCallsAfterRespawn="+after+" hostilesStillActive="+alive+"/"+_tracks.Count+" hitsTaken="+_hits+" damage="+_damage);
				foreach(Track tr in _tracks)s.Notes.Add("  "+Brief(tr));});
		// 10. Natural spawning (ABI 31) in each biome, an event and a boss summon.
		NaturalSpawnPhases();
		Add("0","09-end",30,()=>{_night=false;_spawnOn=false;Stand(0);},t=>{if(t==20)Shot("09-end");},null);
	}

	private static Track _zombieA,_zombieB;private static int _doorsAtStart,_openAtStart,_maxOpen,_diedAt,_respawnAt,_eventProjectiles,_eventHits;private static bool _died,_respawned;private static long _nativeAfterRespawn0;
	private static long Sum(long[] a){long s=0;foreach(long v in a)s+=v;return s;}
	private static int CountDoors(out int open)
	{
		int closed=0;open=0;int cx=Main.spawnTileX,cy=Main.spawnTileY;
		for(int x=cx-80;x<=cx+80;x++)for(int y=cy-40;y<=cy+20;y++){if(x<1||y<1||x>=Main.maxTilesX-1||y>=Main.maxTilesY-1)continue;Tile tile=Main.tile[x,y];if(tile==null||!tile.active())continue;if(tile.type==TileID.ClosedDoor&&tile.frameY%54==0)closed++;else if(tile.type==TileID.OpenDoor&&tile.frameY%54==0)open++;}
		return closed;
	}

	/// One boss phase: spawn near the player (night), let it run, set its life to f1 at t=300 and f2 at t=600 so later
	/// phases run, then remove it with all its parts. The Wall of Flesh moves the player to a box in the underworld.
	private static void Boss(string sid,string name,int[] types,Vector2[] at,float f1,float f2,Action<int> special,bool worm=false,bool underworld=false,int ticks=1080,Func<bool> marker=null)
	{
		var mains=new List<Track>();
		Add(sid,name,ticks,()=>{
				_night=true;if(sid=="6")Main.hardMode=true;mains.Clear();
				if(underworld)
				{
					BuildUnderworld();StandAt(new Vector2(_ux*16f+8f,(_uy+1)*16f));
					NPC.SpawnWOF(Me.Center);
					for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&n.type==NPCID.WallofFlesh)mains.Add(Adopt(i,"wall of flesh"));}
					if(mains.Count==0)Note(sid,"wall of flesh: NPC.SpawnWOF did not spawn it (player at "+(int)(Me.Center.X/16)+","+(int)(Me.Center.Y/16)+", maxTilesY "+Main.maxTilesY+")");
				}
				else{Stand(0);for(int i=0;i<types.Length;i++){Track tr=Spawn(types[i],at[i],name.Substring(4));if(tr!=null)mains.Add(tr);}}
			},
			t=>{
				if(t==300||t==600)
				{
					float f=t==300?f1:f2;
					foreach(Track tr in mains){NPC n=Main.npc[tr.Slot];if(!n.active||n.type!=tr.Type)continue;int target=n.realLife>=0&&n.realLife!=n.whoAmI?n.realLife:n.whoAmI;NPC r=Main.npc[target];r.life=Math.Max(1,(int)(r.lifeMax*f));}
					if(types.Length>0&&types[0]==NPCID.EaterofWorldsHead)for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&n.type>=13&&n.type<=15)n.life=Math.Max(1,(int)(n.lifeMax*f));}
				}
				special?.Invoke(t);
				if(worm&&(t==500||t==1000)){foreach(Track tr in mains.Where(x=>!x.Gone)){var (segs,broken)=WormChain(tr.Slot);tr.States.Add(10000+Math.Min(segs,999)*10+Math.Min(broken,9));}}
				if(t==240)Shot(name+"-a");if(t==ticks-120)Shot(name+"-b");
			},
			()=>{
				Scenario s=S(sid);string label=name.Substring(4);
				if(mains.Count==0){Check(sid,label+" spawned",false);return;}
				bool targeted=mains.Any(x=>x.Targeted);bool alive=mains.All(x=>!x.Gone||x.GoneAt>=300);
				bool states;string chain="";
				if(worm){var marks=mains.SelectMany(x=>x.States.Where(v=>v>=10000)).ToList();states=marks.Count>0&&marks.All(v=>(v-10000)/10>=3&&v%10==0);chain=" chain="+string.Join("/",marks.Select(v=>((v-10000)/10)+"seg"+(v%10)+"broken"));}
				else states=mains.Any(x=>x.States.Count>=2||x.States1.Count>=2||x.States2.Count>=2)||(marker!=null&&marker());
				Check(sid,label+": targets the player, stays until the phase push, "+(worm?"chain linked":">=2 distinct values in ai[0..2]"+(marker!=null?" or its phase-2 marker":"")),targeted&&alive&&states);
				s.Notes.Add(label+": hits="+_hits+" damage="+_damage+" hostileProjectiles="+_hostileNew+chain+" partsAndSpawns="+string.Join(",",_children));
				foreach(Track tr in mains)s.Notes.Add("  "+Brief(tr)+" ai0States="+string.Join("/",tr.States.Where(v=>v<10000).Take(16))+" ai1Distinct="+tr.States1.Count+" ai2Distinct="+tr.States2.Count+(marker!=null?" phase2Marker="+marker():""));
			});
	}

	// Kamikaze types remove themselves on contact (the Martian Drone explodes; same in the managed baseline).
	private static readonly HashSet<int> Kamikaze=new HashSet<int>{NPCID.MartianDrone};
	private static void Event(string name,int[] types,bool pillars=false,int moon=0)
	{
		Add("7",name,pillars?900:720,()=>{
				_night=true;_moon=moon;Main.hardMode=true;Stand(0);int k=0;
				foreach(int type in types)
				{
					NPC probe=new NPC();probe.SetDefaults(type);bool flyer=probe.noGravity;float x=(k%2==0?-1:1)*(10+5*(k/2));
					Spawn(type,flyer?Air(x,-10):Floor(x),null,life:pillars?0:Math.Max(probe.lifeMax,1500));k++;
				}},
			t=>{
				if(pillars&&t==600){foreach(Track tr in _tracks.Take(1)){NPC n=Main.npc[tr.Slot];if(n.active){n.life=0;n.checkDead();S("7").Notes.Add("  pillar "+n.type+": life 0 at t=600 (death animation ai[2]="+n.ai[2]+")");}}}
				if(t==360)Shot(name);},
			()=>{
				Scenario s=S("7");int targeted=_tracks.Count(x=>x.Targeted);int early=_tracks.Count(x=>x.Gone&&x.GoneAt<240&&!Kamikaze.Contains(x.Type));_moon=0;
				_eventProjectiles+=_hostileNew;_eventHits+=_hits;
				if(!pillars)Check("7",name.Substring(4)+": most target the player (>=2/3)",targeted*3>=_tracks.Count*2);
				Check("7",name.Substring(4)+": none vanish before t=240 (kamikaze drones excepted)",early==0);
				s.Notes.Add(name.Substring(4)+": spawned="+_tracks.Count+" targeted="+targeted+" hits="+_hits+" hostileProjectiles="+_hostileNew+" otherTypes="+string.Join(",",_children));
				foreach(Track tr in _tracks)s.Notes.Add("  "+Brief(tr));});
	}

	// --- 10. natural spawning (ABI 31) -----------------------------------------------------------------------------------

	// Parts and minions of the summoned bosses (not natural spawns).
	private static readonly HashSet<int> BossParts=new HashSet<int>{NPCID.EyeofCthulhu,NPCID.ServantofCthulhu,NPCID.SkeletronHead,NPCID.SkeletronHand};
	private static readonly int[] SpawnEntries={144,160,161,162,163,164,165,166,176};
	private static bool _spawnOn,_bloodMoon,_hardMode0,_downedBoss3_0;private static FieldInfo _fRate,_fMax;
	private static readonly bool[] _npcWas=new bool[200];private static readonly int[] _npcWasType=new int[200];
	private static readonly SortedDictionary<int,int> _natural=new SortedDictionary<int,int>();private static readonly HashSet<int> _scripted=new HashSet<int>();
	private static readonly Dictionary<string,Vector2?> _spots=new Dictionary<string,Vector2?>();
	private static string _zones="";

	private static bool Solid(int x,int y){if(x<1||y<1||x>=Main.maxTilesX-1||y>=Main.maxTilesY-1)return false;Tile t=Main.tile[x,y];return t!=null&&t.active()&&Main.tileSolid[t.type]&&!Main.tileSolidTop[t.type];}
	private static bool Wet(int x,int y){if(x<1||y<1||x>=Main.maxTilesX-1||y>=Main.maxTilesY-1)return true;Tile t=Main.tile[x,y];return t!=null&&t.liquid>0;}
	/// Ground row g at column x where the player can stand: (x,g) and (x+1,g) solid, three dry air rows above x-1..x+1.
	private static bool Standable(int x,int g)
	{
		if(!Solid(x,g)||!Solid(x+1,g))return false;
		for(int dx=-1;dx<=1;dx++)for(int dy=1;dy<=3;dy++){if(Solid(x+dx,g-dy)||Wet(x+dx,g-dy))return false;}
		return true;
	}
	private static readonly HashSet<int> SkyTiles=new HashSet<int>{TileID.Cloud,TileID.RainCloud,TileID.SnowCloud,TileID.Sunplate};
	/// The first ground row of column x below the sky (-1 when the column is under water or has no ground above worldSurface+40).
	private static int SurfaceY(int x)
	{
		int top=Math.Max(10,(int)(Main.worldSurface*0.4)),bottom=Math.Min(Main.maxTilesY-10,(int)Main.worldSurface+40);
		int y=top;while(y>10&&Solid(x,y))y--;
		for(;y<bottom;y++){Tile t=Main.tile[x,y];if(t==null)continue;if(t.liquid>0)return -1;if(Solid(x,y)&&!SkyTiles.Contains(t.type))return y;}
		return -1;
	}
	private static Vector2 Feet(int x,int g)=>new Vector2(x*16f+16f,g*16f);
	/// The surface column whose +-50 column window holds the most tiles of the given types (rows surface-5..surface+45),
	/// away from the spawn town and the dungeon; null when the best window holds fewer than minCount.
	private static Vector2? FindSurface(string key,int[] types,int minCount,int edge=100)
	{
		var set=new HashSet<int>(types);int w=Main.maxTilesX;int[] sy=new int[w];long[] pre=new long[w+1];
		for(int x=0;x<w;x++)
		{
			sy[x]=x<20||x>=w-20?-1:SurfaceY(x);int c=0;
			if(sy[x]>0)for(int y=sy[x]-5;y<=sy[x]+45&&y<Main.maxTilesY-1;y++){Tile t=Main.tile[x,y];if(t!=null&&t.active()&&set.Contains(t.type))c++;}
			pre[x+1]=pre[x]+c;
		}
		int best=-1;long bestSum=-1;
		for(int x=edge;x<w-edge;x++)
		{
			if(sy[x]<=0||Math.Abs(x-Main.spawnTileX)<150||Math.Abs(x-Main.dungeonX)<120||!Standable(x,sy[x]))continue;
			long sum=pre[Math.Min(w,x+51)]-pre[Math.Max(0,x-50)];if(sum>bestSum){bestSum=sum;best=x;}
		}
		string at=best<0?"none":best+","+sy[best]+" (tile "+Main.tile[best,sy[best]].type+")";
		Console.WriteLine("[NPC-PLAYTEST] spot "+key+": "+at+" count="+bestSum+" min="+minCount);
		Note("10","spot "+key+": "+at+" biome tiles in window="+bestSum);
		if(best<0||bestSum<minCount)return null;
		return Feet(best,sy[best]);
	}
	/// The beach: the first dry, standable column from a world edge (x >= 45; the side away from the dungeon first) with
	/// ocean water within 60 columns (rows g-30..g+30).
	private static Vector2? FindBeach()
	{
		bool leftFirst=Math.Abs(Main.dungeonX-60)>Math.Abs(Main.dungeonX-(Main.maxTilesX-60));
		var diag=new List<string>();int firstDryAny=-1;
		foreach(bool left in new[]{leftFirst,!leftFirst})
		{
			int firstDry=-1;
			for(int k=45;k<450;k++)
			{
				int x=left?k:Main.maxTilesX-1-k;int g=SurfaceY(x);if(g<0||!Standable(x,g))continue;
				if(firstDry<0)firstDry=x;
				bool water=false;for(int d=-60;d<60&&!water;d++){if(d==0)continue;int cx=x+d;for(int y=g-30;y<g+30;y++)if(y>0&&y<Main.maxTilesY-1&&cx>0&&cx<Main.maxTilesX-1&&Main.tile[cx,y]!=null&&Main.tile[cx,y].liquid>0){water=true;break;}}
				if(!water)continue;
				int sx=left?x+3:x-3;int sg=SurfaceY(sx);if(sg>0&&Standable(sx,sg)){x=sx;g=sg;}
				string at=x+","+g+" ("+(left?"left":"right")+" beach, tile "+Main.tile[x,g].type+")";
				Console.WriteLine("[NPC-PLAYTEST] spot ocean: "+at);Note("10","spot ocean: "+at);
				return Feet(x,g);
			}
			diag.Add((left?"left":"right")+": first dry standable column "+firstDry+", no water within 60 columns of a dry column");
			if(firstDryAny<0&&firstDry>=0)firstDryAny=firstDry;
		}
		long wet=0,wetEdge=0;for(int x=1;x<Main.maxTilesX-1;x++)for(int y=1;y<(int)Main.worldSurface+60;y++){Tile t=Main.tile[x,y];if(t!=null&&t.liquid>0){wet++;if(x<450||x>Main.maxTilesX-450)wetEdge++;}}
		diag.Add("liquid cells above worldSurface+60: "+wet+" (within 450 of an edge: "+wetEdge+")");
		if(firstDryAny>=0)
		{
			int x=firstDryAny,g=SurfaceY(x);diag.Add("standing on the first dry beach column "+x+","+g+" (tile "+Main.tile[x,g].type+")");
			Console.WriteLine("[NPC-PLAYTEST] spot ocean: "+string.Join("; ",diag));Note("10","spot ocean: "+string.Join("; ",diag));
			return Feet(x,g);
		}
		Console.WriteLine("[NPC-PLAYTEST] spot ocean: none ("+string.Join("; ",diag)+")");Note("10","spot ocean: none ("+string.Join("; ",diag)+")");return null;
	}
	/// A cave floor in the cavern layer with room around it (>= 220 open cells in 31x13), searched outward from the spawn.
	private static Vector2? FindCavern()
	{
		int y0=(int)Main.rockLayer+30,y1=Math.Min((int)Main.rockLayer+260,Main.maxTilesY-260);
		for(int k=0;k<1600;k+=6)foreach(int x in new[]{Main.spawnTileX+k,Main.spawnTileX-k})
		{
			if(x<120||x>Main.maxTilesX-120||Math.Abs(x-Main.dungeonX)<150)continue;
			for(int g=y0;g<y1;g++)
			{
				if(!Standable(x,g))continue;int open=0;
				for(int dx=-15;dx<=15;dx++)for(int dy=1;dy<=13;dy++)if(!Solid(x+dx,g-dy)&&!Wet(x+dx,g-dy))open++;
				if(open<220)continue;
				Console.WriteLine("[NPC-PLAYTEST] spot cavern: "+x+","+g+" open="+open+" rockLayer="+(int)Main.rockLayer);Note("10","spot cavern: "+x+","+g+" open cells="+open+" (rockLayer "+(int)Main.rockLayer+", tile "+Main.tile[x,g].type+")");
				return Feet(x,g);
			}
		}
		Note("10","spot cavern: none");return null;
	}
	/// A dungeon floor below the surface: dungeon brick under the feet, dungeon wall behind the player.
	private static Vector2? FindDungeon()
	{
		int bestX=-1,bestG=-1,bestScore=-1;
		for(int x=Math.Max(60,Main.dungeonX-250);x<Math.Min(Main.maxTilesX-60,Main.dungeonX+250);x+=2)
			for(int g=(int)Main.worldSurface+8;g<Math.Min(Main.maxTilesY-220,Main.dungeonY+320);g++)
			{
				if(!Standable(x,g)||!Main.tileDungeon[Main.tile[x,g].type])continue;
				if(!Main.wallDungeon[Main.tile[x,g-1].wall]||!Main.wallDungeon[Main.tile[x,g-2].wall])continue;
				int score=0;for(int dx=-20;dx<=20;dx+=2)for(int dy=-15;dy<=15;dy+=2){Tile t=Main.tile[x+dx,g+dy];if(t!=null&&(Main.wallDungeon[t.wall]||(t.active()&&Main.tileDungeon[t.type])))score++;}
				if(score>bestScore){bestScore=score;bestX=x;bestG=g;}
			}
		string at=bestX<0?"none":bestX+","+bestG+" score="+bestScore+" (dungeon entrance "+Main.dungeonX+","+Main.dungeonY+")";
		Console.WriteLine("[NPC-PLAYTEST] spot dungeon: "+at);Note("10","spot dungeon: "+at);
		return bestX<0?(Vector2?)null:Feet(bestX,bestG);
	}
	private static string Zones(){Player p=Me;var z=new List<string>();
		if(p.ZoneOverworldHeight)z.Add("overworld");if(p.ZoneDirtLayerHeight)z.Add("dirtLayer");if(p.ZoneRockLayerHeight)z.Add("rockLayer");if(p.ZoneUnderworldHeight)z.Add("underworld");
		if(p.ZoneJungle)z.Add("jungle");if(p.ZoneSnow)z.Add("snow");if(p.ZoneDesert)z.Add("desert");if(p.ZoneUndergroundDesert)z.Add("undergroundDesert");if(p.ZoneBeach)z.Add("beach");
		if(p.ZoneCorrupt)z.Add("corrupt");if(p.ZoneCrimson)z.Add("crimson");if(p.ZoneHallow)z.Add("hallow");if(p.ZoneDungeon)z.Add("dungeon");if(p.ZoneGlowshroom)z.Add("glowshroom");
		return string.Join("+",z)+" townNPCs="+p.townNPCs.ToString("0.#");}
	private static string TypeName(int type){try{return Lang.GetNPCNameValue(type);}catch{return "?";}}

	/// One natural-spawn phase: hold the player at a spot (found once by a tile scan of the disposable world) with natural
	/// spawning on (default spawn rate 600 -> 60, max spawns 5 -> 12, battle buff), then check the spawn entries' native
	/// calls and that something spawned. The spawned NPCs are removed at the end of the phase like every other phase.
	private static void SpawnPhase(string name,string biome,Func<Vector2?> find,bool night,bool optional=false,int ticks=900,Action enter=null,Action<int> step=null,int[] extraEntries=null,bool requireNatural=true)
	{
		bool found=false;
		Add("10",name,ticks,()=>{
				if(!_spots.TryGetValue(biome,out Vector2? at)){at=find();_spots[biome]=at;}
				found=at.HasValue;_zones="";
				if(!found){if(!optional)Note("10",biome+": no spot found");_spawnOn=false;Stand(0);return;}
				_night=night;Main.hardMode=_hardMode0;_spawnOn=true;_fRate?.SetValue(null,60);_fMax?.SetValue(null,12);
				StandAt(at.Value);enter?.Invoke();},
			t=>{if(!found)return;if(t==ticks/2)_zones=Zones();if(t==ticks-150)Shot(name);step?.Invoke(t);},
			()=>{
				Scenario s=S("10");string label=name.Substring(4);
				_spawnOn=false;_bloodMoon=false;_fRate?.SetValue(null,600);_fMax?.SetValue(null,5);NPC.downedBoss3=_downedBoss3_0;
				if(!found){if(optional)s.Notes.Add(label+": skipped (no spot found)");else Check("10",label+": spot found",false);return;}
				long[] en=NpcBridge.PlaytestEntryNative(),ef=NpcBridge.PlaytestEntryFailures();
				var need=new List<int>{144,160,161,162,176};if(extraEntries!=null)need.AddRange(extraEntries);
				var missing=need.Where(e=>en[e]-_e0n[e]<=0).ToList();long fails=SpawnEntries.Sum(e=>ef[e]-_e0f[e]);int natural=_natural.Values.Sum();
				Check("10",label+": native calls>0 for entries "+string.Join(",",need)+(missing.Count>0?" (missing "+string.Join(",",missing)+")":""),missing.Count==0);
				Check("10",label+": 0 spawn entry failures",fails==0);
				if(requireNatural)Check("10",label+": at least one NPC spawned naturally",natural>0);
				s.Notes.Add(label+" ("+(night?"night":"day")+"): zones="+_zones+" natural="+natural+" entries="+string.Join(",",SpawnEntries.Where(e=>en[e]-_e0n[e]>0).Select(e=>e+":"+(en[e]-_e0n[e])))+" hits="+_hits);
				s.Notes.Add("  types: "+(_natural.Count==0?"none":string.Join(", ",_natural.Select(kv=>kv.Key+" "+TypeName(kv.Key)+" x"+kv.Value))));
			});
	}

	private static void NaturalSpawnPhases()
	{
		Define("10","Natural spawning (ABI 31): biomes, an event and a boss summon","per phase: native calls>0 for entries 144,160,161,162,176 (+163,164 for the boss summon), 0 failures, >=1 NPC spawned naturally; the spawned types are listed");
		Func<Vector2?> forest=()=>FindSurface("forest",new[]{(int)TileID.Grass},300);
		SpawnPhase("10a-spawn-surface-day","forest",forest,night:false);
		SpawnPhase("10b-spawn-surface-night","forest",forest,night:true);
		SpawnPhase("10c-spawn-cavern","cavern",FindCavern,night:false);
		SpawnPhase("10d-spawn-jungle","jungle",()=>FindSurface("jungle",new[]{(int)TileID.JungleGrass,TileID.Mud},400),night:false);
		SpawnPhase("10e-spawn-snow","snow",()=>FindSurface("snow",new[]{(int)TileID.SnowBlock,TileID.IceBlock,TileID.CorruptIce,TileID.FleshIce,TileID.HallowedIce},400),night:false);
		SpawnPhase("10f-spawn-desert","desert",()=>FindSurface("desert",new[]{(int)TileID.Sand,TileID.Sandstone,TileID.HardenedSand},400,edge:450),night:false);
		SpawnPhase("10g-spawn-ocean","ocean",FindBeach,night:false);
		SpawnPhase("10h-spawn-evil","evil",()=>FindSurface("evil",new[]{(int)TileID.CorruptGrass,TileID.Ebonstone,TileID.Ebonsand,TileID.CrimsonGrass,TileID.Crimstone,TileID.Crimsand},300),night:true);
		SpawnPhase("10i-spawn-dungeon","dungeon",FindDungeon,night:false,optional:true,enter:()=>{NPC.downedBoss3=true;});
		SpawnPhase("10j-spawn-underworld","underworld",()=>{BuildUnderworld();return new Vector2(_ux*16f+8f,(_uy+1)*16f);},night:false,enter:()=>BuildUnderworld());
		SpawnPhase("10k-spawn-blood-moon","forest",forest,night:true,enter:()=>{_bloodMoon=true;});
		// Boss summon: natural spawns for 450 ticks, then NPC.SpawnOnPlayer (entry 163 -> SpawnBoss 164) for the Eye of
		// Cthulhu and NPC.SpawnSkeletron (166) on the Old Man if he is still there.
		SpawnPhase("10l-spawn-boss-summon","forest",forest,night:true,ticks:1200,extraEntries:new[]{163,164},
			step:t=>{
				if(t==450)
				{
					NPC.SpawnOnPlayer(Main.myPlayer,NPCID.EyeofCthulhu);int eoc=-1;
					for(int i=0;i<Main.maxNPCs;i++)if(Main.npc[i].active&&Main.npc[i].type==NPCID.EyeofCthulhu){eoc=i;_scripted.Add(i);Adopt(i,"eye of cthulhu (SpawnOnPlayer)");break;}
					Note("10","  boss summon: NPC.SpawnOnPlayer(EyeofCthulhu) -> "+(eoc<0?"no eye spawned":"slot "+eoc+" at "+(int)(Main.npc[eoc].Center.X/16)+","+(int)(Main.npc[eoc].Center.Y/16)));
					if(eoc<0)Check("10","boss summon: the Eye of Cthulhu spawned",false);
				}
				if(t==520)
				{
					int old=-1;for(int i=0;i<Main.maxNPCs;i++)if(Main.npc[i].active&&Main.npc[i].type==NPCID.OldMan){old=i;break;}
					NPC.SpawnSkeletron(Main.myPlayer);int head=-1;for(int i=0;i<Main.maxNPCs;i++)if(Main.npc[i].active&&Main.npc[i].type==NPCID.SkeletronHead){head=i;_scripted.Add(i);break;}
					Note("10","  boss summon: NPC.SpawnSkeletron (old man "+(old<0?"absent":"slot "+old)+") -> "+(head<0?"no head":"head slot "+head));
				}
				if(t==700)Shot("10l-boss-summon-a");
			});
	}

	// --- reporting -----------------------------------------------------------------------------------------------------

	private static void Note(string id,string text){Scenario s=S(id);if(id=="9"&&s.Title==null){s.Title="Errors raised by the script";s.Condition="none";}if(id=="9w"&&s.Title==null){s.Title="Warnings (not failures)";s.Condition="informational";}s.Notes.Add(text);}
	private static void Shot(string name){_shot=name;_capture=true;}
	private static void Draw(GameTime time)
	{
		if(!_capture)return;
		try
		{
			GraphicsDevice device=Main.instance.GraphicsDevice;int width=device.PresentationParameters.BackBufferWidth,height=device.PresentationParameters.BackBufferHeight;Color[] pixels=new Color[width*height];device.GetBackBufferData(pixels);
			for(int i=0;i<pixels.Length;i++)pixels[i].A=255;
			using(Texture2D texture=new Texture2D(device,width,height,false,SurfaceFormat.Color))using(FileStream file=File.Create(Path.Combine(_out,_shot+".png"))){texture.SetData(pixels);texture.SaveAsPng(file,width,height);}
			_shots.Add(_shot);
		}
		catch(Exception e){Note("9","capture "+_shot+": "+e.Message);}
		_capture=false;
	}

	private static void Finish()
	{
		if(_capture)return;_done=true;
		long[] n=NpcBridge.PlaytestNative(),m=NpcBridge.PlaytestManaged(),f=NpcBridge.PlaytestFailures();bool all=true;
		var w=new StreamWriter(Path.Combine(_out,"demo-result.txt"),false);
		foreach(Scenario s in _scenarios.Values)
		{
			if(s.Id=="0")continue;
			string status;
			if(s.Id=="9")status=s.Notes.Count==0?"PASS":"FAIL";
			else if(s.Id=="9w")status="INFO";
			else if(!s.Ran)status="NOT-RUN";
			else
			{
				var missing=s.Expected.Where(st=>s.Native[st]==0).ToList();long fails=Sum(s.Fail);
				s.Checks.Insert(0,("native calls>0 for every spawned style ("+string.Join(",",s.Expected)+")"+(missing.Count>0?" missing "+string.Join(",",missing):""),missing.Count==0));
				s.Checks.Insert(1,("0 native failures"+(fails>0?" (failed styles "+string.Join(",",Enumerable.Range(0,256).Where(i=>s.Fail[i]>0).Select(i=>i+"x"+s.Fail[i]))+")":""),fails==0));
				s.Checks.Insert(2,("0 update/spawn entry failures"+(s.EntryFail>0?" (failed entries "+string.Join(",",s.FailedEntries)+")":""),s.EntryFail==0));
				status=s.Checks.All(c=>c.ok)?"PASS":"FAIL";
			}
			if(status=="FAIL")all=false;
			w.WriteLine("scenario."+s.Id+"="+status+" | "+s.Title+" | pass if: "+s.Condition);
			foreach(var c in s.Checks)w.WriteLine("  ["+(c.ok?"ok":"FAIL")+"] "+c.name);
			if(s.Ran&&s.Id!="9"&&s.Id!="9w")w.WriteLine("  styles (native/managed/failed): "+string.Join(" ",Enumerable.Range(0,256).Where(i=>s.Native[i]+s.Managed[i]+s.Fail[i]>0).Select(i=>i+":"+s.Native[i]+(s.Managed[i]>0?"/m"+s.Managed[i]:"")+(s.Fail[i]>0?"/F"+s.Fail[i]:""))));
			foreach(string note in s.Notes)w.WriteLine("  "+note);
			Console.WriteLine("[NPC-PLAYTEST] scenario "+s.Id+" "+status+" "+s.Title);
		}
		var per=new List<string>();var zero=new List<string>();var failed=new List<string>();
		for(int i=0;i<128;i++){long dn=n[i]-_runN[i],dm=m[i]-_runM[i],df=f[i]-_runF[i];if(dn+dm+df>0)per.Add(i+":"+dn+(dm>0?"/m"+dm:"")+(df>0?"/F"+df:""));else zero.Add(i.ToString());if(df>0)failed.Add(i+"x"+df);}
		for(int i=128;i<256;i++){long dn=n[i]-_runN[i];if(dn>0)per.Add(i+":"+dn);}
		w.WriteLine("style_calls="+string.Join(" ",per));
		w.WriteLine("styles_without_calls="+(zero.Count==0?"none":string.Join(",",zero)));
		w.WriteLine("styles_with_failures="+(failed.Count==0?"none":string.Join(",",failed)));
		w.WriteLine("npc_summary="+NpcBridge.Summary());
		{
			long[] en=NpcBridge.PlaytestEntryNative(),em=NpcBridge.PlaytestEntryManaged(),ef=NpcBridge.PlaytestEntryFailures();var ent=new List<string>();var spawnEnt=new List<string>();
			for(int e=0;e<NpcBridge.PlaytestEntries;e++){long dn=en[e]-_runEN[e],dm=em[e]-_runEM[e],df=ef[e]-_runEF[e];if(dn+dm+df>0){string v=e+":"+dn+"/"+dm+"/"+df;ent.Add(v);if(e>=144)spawnEnt.Add(v);}}
			w.WriteLine("entry_calls="+string.Join(" ",ent));
			w.WriteLine("spawn_entry_calls="+(spawnEnt.Count==0?"none":string.Join(" ",spawnEnt)));
			w.WriteLine("walk="+NpcBridge.PlaytestWalk());
			Console.WriteLine("[NPC-PLAYTEST] entry_calls="+string.Join(" ",ent));
		}
		w.WriteLine("screenshots="+string.Join(",",_shots));
		w.WriteLine("status="+(all?"PASS":"FAIL"));w.Flush();w.Close();
		Console.WriteLine("[NPC-PLAYTEST] style_calls="+string.Join(" ",per));Console.WriteLine("[NPC-PLAYTEST] "+NpcBridge.Summary());Console.WriteLine("[NPC-PLAYTEST] status="+(all?"PASS":"FAIL"));
		Oracle.FinishForDemo();Environment.Exit(all?0:5);
	}
}
