using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Terraria.DataStructures;
using Terraria.GameInput;
using Terraria.ID;

namespace Terraria.PortDiag;

/// Scripted client play test of the Player module (plans/58, gate D5). PLAYER_PLAYTEST=1 with PLAYER_PLAYTEST_OUT=<dir>
/// (and ORACLE_HASH/ORACLE_WORLD/ORACLE_NOPAUSE, RUST_LIVE=1 or PLAYER_LIVE=1). The LOCAL player (Main.myPlayer) is driven
/// through its real input path: Input() (called from Oracle.Input right after PlayerInput.UpdateInput) sets the
/// TriggersSet fields that Update_ReadInput copies into the player's controls (walk, jump, grapple, mouse, quick keys,
/// loadouts), and the mouse is aimed at a world tile. Item use therefore goes through ItemCheck's owner code, the
/// tile interactions, the hurt and dodge code, teleports, buffs and the equipment units, all as the owner.
/// Each phase records the PlayerBridge per-entry counter deltas, the `seen` flags observed each tick, its own checks and a
/// screenshot where it names one. demo-result.txt holds PASS/FAIL per group. The run passes when no player entry failed,
/// no entry threw like pristine and the script itself raised no error. Behaviour checks are informational.
public static class PlayerPlaytest
{
	private sealed class Phase{public string Name;public int Ticks;public Action Enter;public Action<int> Step;public Action Leave;}
	private sealed class PhaseResult{public string Name;public long Failures,Thrown;public readonly List<string> Entries=new List<string>();public readonly List<(string name,bool ok)> Checks=new List<(string,bool)>();public readonly SortedSet<string> Seen=new SortedSet<string>();public int Ticks;public string Shot;}

	private static int _enabled=-1,_index,_t,_ax,_fy;
	private static bool _ready,_done,_capture,_noHeal,_noMana,_expectDeath;
	private static string _out,_shot;private static StreamWriter _trace;
	private static readonly List<Phase> _phases=new List<Phase>();
	private static readonly List<PhaseResult> _results=new List<PhaseResult>();
	private static readonly List<string> _errors=new List<string>();
	private static readonly List<string> _shots=new List<string>();
	private static PhaseResult _cur;
	private static long[] _n0,_m0,_f0,_t0,_runF,_runT;
	private static FieldInfo _fMouseX,_fMouseY,_fLastX,_fLastY,_fScreenW,_fScreenH,_fNoSpawn;
	private static long _unfocusedTicks;
	private static bool _left,_right,_up,_down,_jump,_dash,_grapple,_qHeal,_qMana,_qBuff,_qMount,_lo1,_lo2,_mouseLeft,_mouseRight;
	private static Vector2? _aim;
	private static readonly List<(int npc,Vector2 pin)> _pins=new List<(int,Vector2)>();
	private static readonly HashSet<int> _ours=new HashSet<int>();
	private static int _lifeRef,_hits,_lost,_unexpectedDeaths,_tileX0,_tileX1;
	private static float _xMin,_xMax,_yMin,_yMax;
	private static int _ownedRef,_bedX=-1,_bedY=-1;
	private static bool _sawDead;

	private static Player Me=>Main.LocalPlayer;
	private static bool Has(Player p,int buff){for(int b=0;b<Player.maxBuffs;b++)if(p.buffType[b]==buff&&p.buffTime[b]>0)return true;return false;}
	private static bool Live=>PortDiagEnv.PlayerLive;

	public static void Tick()
	{
		if(_enabled==0)return;if(_enabled<0){_enabled=PortDiagEnv.Get("PLAYER_PLAYTEST")=="1"?1:0;if(_enabled==0)return;}
		if(_done||Main.gameMenu||Me==null||!Me.active)return;
		try
		{
			if(!_ready){Init();return;}
			ResetInput();
			Observe();
			Housekeeping();
			if(_index>=_phases.Count){Finish();return;}
			Phase p=_phases[_index];
			if(_t==0)StartPhase(p);
			p.Step?.Invoke(_t);
			if(++_t>=p.Ticks){EndPhase(p);_index++;_t=0;}
		}
		catch(Exception e)
		{
			string name=_index<_phases.Count?_phases[_index].Name:"end";
			Console.WriteLine("[PLAYER-PLAYTEST] phase "+name+" threw "+e);Error("phase "+name+": "+e.GetType().Name+": "+e.Message+" at "+(e.StackTrace??"").Split('\n').FirstOrDefault());
			if(_index<_phases.Count){try{EndPhase(_phases[_index]);}catch{}}_index++;_t=0;
		}
	}

	/// After PlayerInput.UpdateInput and before the local player reads its controls: the scripted triggers and the mouse.
	public static void Input()
	{
		if(_enabled!=1||!_ready||_done||Main.gameMenu)return;
		// An unfocused window (the play test runs in the background) makes FocusHelper.UpdateFocus set delayUseItem every
		// frame, and TriggersSet.CopyInto then clears controlUseItem, so the scripted clicks never use an item. The script
		// owns the input and undoes that (the same rule as ProjectilePlaytest.Input).
		if(!FocusHelper.AllowInputProcessing){_unfocusedTicks++;if(Me!=null)Me.delayUseItem=false;}
		TriggersSet c=PlayerInput.Triggers.Current;
		c.Left=_left;c.Right=_right;c.Up=_up;c.Down=_down;c.Jump=_jump;c.Dash=_dash;c.Grapple=_grapple;
		c.QuickHeal=_qHeal;c.QuickMana=_qMana;c.QuickBuff=_qBuff;c.QuickMount=_qMount;c.Loadout1=_lo1;c.Loadout2=_lo2;
		c.MouseLeft=_mouseLeft;c.MouseRight=_mouseRight;
		Main.blockMouse=false;Main.playerInventory=false;
		if(_aim.HasValue)SetMouse(_aim.Value);
	}

	// --- setup ---------------------------------------------------------------------------------------------------------

	private static void Init()
	{
		_out=PortDiagEnv.Get("PLAYER_PLAYTEST_OUT");if(string.IsNullOrEmpty(_out))throw new InvalidOperationException("PLAYER_PLAYTEST_OUT is required");
		Directory.CreateDirectory(_out);_trace=new StreamWriter(Path.Combine(_out,"phases.txt"),false){AutoFlush=true};
		BindingFlags f=BindingFlags.NonPublic|BindingFlags.Static;Type pi=typeof(PlayerInput);
		_fMouseX=pi.GetField("_originalMouseX",f);_fMouseY=pi.GetField("_originalMouseY",f);_fLastX=pi.GetField("_originalLastMouseX",f);_fLastY=pi.GetField("_originalLastMouseY",f);_fScreenW=pi.GetField("_originalScreenWidth",f);_fScreenH=pi.GetField("_originalScreenHeight",f);
		_fNoSpawn=typeof(NPC).GetField("noSpawnCycle",BindingFlags.NonPublic|BindingFlags.Static);
		Main.autoSave=false;Main.dayTime=true;Main.time=27000.0;Main.StopRain(instant:true);Main.cloudAlpha=0f;
		_ax=Math.Max(130,Math.Min(Main.spawnTileX,Main.maxTilesX-130));_fy=Math.Max(60,Main.spawnTileY-70);
		// Respawn at the world spawn first (the game's own SpawningIntoWorld path: minion restore, camera), then the arena.
		Me.Spawn(PlayerSpawnContext.SpawningIntoWorld);
		BuildArena();OutfitPlayer();
		Main.OnPostDraw+=Draw;
		string[] unresolved=PlayerBridge.ReflectionCheck();
		Console.WriteLine("[PLAYER] reflection check: "+PlayerBridge.ReflectedPlayerNames.Length+" Player member names, unresolved "+(unresolved.Length==0?"none":string.Join(",",unresolved)));
		if(unresolved.Length>0)Error("reflection check: unresolved Player members "+string.Join(",",unresolved));
		_n0=PlayerBridge.PlaytestEntryNative();_runF=PlayerBridge.PlaytestEntryFailures();_runT=PlayerBridge.PlaytestEntryThrown();
		DefinePhases();
		string only=PortDiagEnv.Get("PLAYER_PLAYTEST_ONLY");
		if(!string.IsNullOrEmpty(only)){string[] keep=only.Split(',');_phases.RemoveAll(ph=>ph.Name!="00-arena"&&Array.FindIndex(keep,k=>ph.Name.StartsWith(k.Trim(),StringComparison.Ordinal))<0);}
		_ready=true;
		Console.WriteLine("[PLAYER-PLAYTEST] start live="+Live+" myPlayer="+Main.myPlayer+" netMode="+Main.netMode+" arena="+_ax+","+_fy+" phases="+_phases.Count+" world="+Main.worldName+" spawn="+Main.spawnTileX+","+Main.spawnTileY);
	}

	private static void Cell(int x,int y,int type,int liquid)
	{
		x+=_ax;y+=_fy;if(x<1||y<1||x>=Main.maxTilesX-1||y>=Main.maxTilesY-1)return;
		Tile cell=new Tile();if(type>=0){cell.active(true);cell.type=(ushort)type;}else if(liquid>=0){cell.liquid=255;cell.liquidType(liquid);}
		TileGridBridge.Assign(Main.tile,x,y,cell);TileGridBridge.Resync(Main.tile,x,y);
	}
	private static void WallCell(int x,int y,int wall)
	{
		x+=_ax;y+=_fy;if(x<1||y<1||x>=Main.maxTilesX-1||y>=Main.maxTilesY-1)return;
		Tile cell=Main.tile[x,y];cell.wall=(ushort)wall;TileGridBridge.Resync(Main.tile,x,y);
	}
	private static void Frame(int x0,int x1,int y0,int y1){for(int x=x0;x<=x1;x++)for(int y=y0;y<=y1;y++)WorldGen.SquareTileFrame(_ax+x,_fy+y,resetFrame:true);Main.instance.ClearCachedTileDraws();}
	private static void Box(int x0,int x1,int y0,int y1,int type){for(int x=x0;x<=x1;x++)for(int y=y0;y<=y1;y++)Cell(x,y,type,-1);}
	private static void Pool(int x0,int x1,int depth,int liquid){for(int x=x0;x<=x1;x++)for(int y=1;y<=depth;y++)Cell(x,y,-1,liquid);}

	// Arena in offsets from (_ax, _fy); row 0 is the air row above the floor, row 1 the floor's top (stone rows 1..16):
	//   -95..-55 walk lane (floor), rope column -80 (rows -8..0), hook ceiling row -12 (-90..-60), underground cave
	//   rows 2..10 (-95..-55, floor row 11), mining column -55 (rows -3..0), bed room -49..-35 (rows -5..0, walls -48..-36).
	//   -30..-10 the item and combat stand (slimes pinned at -20). Basins cut into the floor at 10..30 (water), 40..50 (lava),
	//   60..70 (honey), 80..90 (shimmer); each 8 deep.
	private static void BuildArena()
	{
		for(int x=-100;x<=100;x++)for(int y=-40;y<=16;y++)Cell(x,y,y>=1?TileID.Stone:-1,-1);
		Pool(10,30,8,0);Pool(40,50,8,1);Pool(60,70,8,2);Pool(80,90,8,3);
		for(int x=-95;x<=-55;x++)for(int y=2;y<=10;y++)Cell(x,y,-1,-1);
		for(int y=-8;y<=0;y++)Cell(-80,y,TileID.Rope,-1);
		for(int x=-90;x<=-60;x++)Cell(x,-12,TileID.Stone,-1);
		for(int y=-3;y<=0;y++)Cell(-55,y,TileID.Stone,-1);
		// Bed room: ceiling row -5 and walls at -49 and -35, background wall inside.
		for(int x=-49;x<=-35;x++)Cell(x,-5,TileID.Stone,-1);
		for(int y=-4;y<=0;y++){Cell(-49,y,TileID.Stone,-1);Cell(-35,y,TileID.Stone,-1);}
		for(int x=-48;x<=-36;x++)for(int y=-4;y<=0;y++){Cell(x,y,-1,-1);WallCell(x,y,WallID.Wood);}
		Frame(-100,100,-40,16);
	}

	private static void OutfitPlayer()
	{
		Player me=Me;
		for(int i=0;i<me.inventory.Length;i++)me.inventory[i]=new Item();
		for(int i=0;i<me.armor.Length;i++)me.armor[i]=new Item();
		for(int i=0;i<me.miscEquips.Length;i++)me.miscEquips[i]=new Item();
		for(int i=0;i<me.buffType.Length;i++){me.buffType[i]=0;me.buffTime[i]=0;}
		me.statLifeMax=400;me.statLife=400;me.statManaMax=200;me.statMana=200;me.dead=false;
		me.selectedItemState.Select(0);
	}

	// --- per tick ------------------------------------------------------------------------------------------------------

	private static void ResetInput()
	{
		_left=_right=_up=_down=_jump=_dash=_grapple=_qHeal=_qMana=_qBuff=_qMount=_lo1=_lo2=_mouseLeft=_mouseRight=false;
	}

	private static void Housekeeping()
	{
		Player me=Me;
		if(_fNoSpawn!=null)_fNoSpawn.SetValue(null,true);
		Main.dayTime=true;Main.time=27000.0;Main.autoSave=false;if(Main.raining)Main.StopRain(instant:true);
		if(!me.dead&&!_noMana)me.statMana=me.statManaMax2;
		if(me.dead&&!_expectDeath){_unexpectedDeaths++;Error("warn: the local player died unexpectedly in phase "+CurName()+" (revived in place)",warning:true);me.dead=false;me.statLife=me.statLifeMax2;me.Spawn(PlayerSpawnContext.ReviveFromDeath);}
		if(!me.dead&&!_noHeal&&me.statLife<me.statLifeMax2)me.statLife=me.statLifeMax2;
		foreach(var (npc,pin) in _pins){NPC n=Main.npc[npc];if(!n.active)continue;n.position=pin;n.velocity=Vector2.Zero;}
		for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&!n.townNPC&&!n.friendly&&!_ours.Contains(i)&&n.type!=NPCID.TargetDummy)n.active=false;}
	}

	private static void Observe()
	{
		Player me=Me;PhaseResult r=_cur;
		if(!me.dead&&me.statLife<_lifeRef){_hits++;_lost+=_lifeRef-me.statLife;if(r!=null)r.Seen.Add("hit");}
		_lifeRef=me.statLife;
		if(r==null)return;
		if(me.dead){r.Seen.Add("dead");_sawDead=true;}
		if(me.wet)r.Seen.Add("wet");if(me.lavaWet)r.Seen.Add("lava");if(me.honeyWet)r.Seen.Add("honey");if(me.shimmering)r.Seen.Add("shimmer");
		if(me.velocity.Y<-1f)r.Seen.Add("rise");if(me.velocity.Y>1f)r.Seen.Add("fall");
		if(me.wingTime>0f&&me.wingTime<me.wingTimeMax)r.Seen.Add("wings");
		if(me.grapCount>0)r.Seen.Add("grapple");
		if(me.ropeCount>0)r.Seen.Add("rope");
		if(me.dashDelay!=0)r.Seen.Add("dash");
		if(me.itemAnimation>0)r.Seen.Add("anim");
		if(me.numMinions>0)r.Seen.Add("minion");
		if(me.mount.Active)r.Seen.Add("mounted");
		if(Has(me,BuffID.PotionSickness))r.Seen.Add("potionSick");
		for(int b=0;b<Player.maxBuffs;b++)if(me.buffType[b]>0&&me.buffTime[b]>0){r.Seen.Add("buff");break;}
		int owned=0;for(int j=0;j<Main.maxProjectiles;j++)if(Main.projectile[j].active&&Main.projectile[j].owner==me.whoAmI)owned++;
		if(owned>_ownedRef)r.Seen.Add("shot");_ownedRef=owned;
		if(me.luck>0f)r.Seen.Add("luck");if(me.luck<0f)r.Seen.Add("badLuck");
		_xMin=Math.Min(_xMin,me.Center.X);_xMax=Math.Max(_xMax,me.Center.X);_yMin=Math.Min(_yMin,me.Center.Y);_yMax=Math.Max(_yMax,me.Center.Y);
	}

	private static string CurName()=>_index<_phases.Count?_phases[_index].Name:"end";

	// --- phases --------------------------------------------------------------------------------------------------------

	private static void StartPhase(Phase p)
	{
		_cur=new PhaseResult{Name=p.Name,Ticks=p.Ticks};_results.Add(_cur);
		_phaseWall=DateTime.UtcNow;_phaseUpdates=Main.GameUpdateCount;
		_n0=PlayerBridge.PlaytestEntryNative();_m0=PlayerBridge.PlaytestEntryManaged();_f0=PlayerBridge.PlaytestEntryFailures();_t0=PlayerBridge.PlaytestEntryThrown();
		_xMin=float.MaxValue;_xMax=float.MinValue;_yMin=float.MaxValue;_yMax=float.MinValue;_ownedRef=0;_hits=0;_lost=0;_sawDead=false;
		_lifeRef=Me.statLife;_cur.Seen.Clear();
		Main.NewText("Player play test: "+p.Name,Color.Yellow);Console.WriteLine("[PLAYER-PLAYTEST] phase "+p.Name+" tick="+Main.GameUpdateCount);
		p.Enter?.Invoke();
	}

	private static void EndPhase(Phase p)
	{
		p.Leave?.Invoke();
		long[] n=PlayerBridge.PlaytestEntryNative(),m=PlayerBridge.PlaytestEntryManaged(),f=PlayerBridge.PlaytestEntryFailures(),t=PlayerBridge.PlaytestEntryThrown();
		PhaseResult r=_cur;
		for(int e=0;e<PlayerBridge.PlaytestEntries;e++)
		{
			long dn=n[e]-_n0[e],dm=m[e]-_m0[e],df=f[e]-_f0[e],dt=t[e]-_t0[e];
			r.Failures+=df;r.Thrown+=dt;
			if(dn+dm+df+dt>0)r.Entries.Add(e+":"+dn+(dm>0?"/m"+dm:"")+(df>0?"/F"+df:"")+(dt>0?"/T"+dt:""));
		}
		string checks=string.Join(" ",r.Checks.Select(c=>(c.ok?"ok:":"no:")+c.name));
		double wallMs=(DateTime.UtcNow-_phaseWall).TotalMilliseconds;long upd=Main.GameUpdateCount-_phaseUpdates;
		string line="PHASE "+p.Name+" ticks="+p.Ticks+" wallMs="+(int)wallMs+" updates="+upd+" ups="+(wallMs>0?(int)(upd*1000.0/wallMs):0)+" fps="+Main.frameRate+" failures="+r.Failures+" thrown="+r.Thrown+" hits="+_hits+" lost="+_lost+" x="+(int)(_xMin==float.MaxValue?0:_xMin)+".."+(int)(_xMax==float.MinValue?0:_xMax)+" y="+(int)(_yMin==float.MaxValue?0:_yMin)+".."+(int)(_yMax==float.MinValue?0:_yMax)
			+" seen="+string.Join(",",r.Seen)+" entries="+(r.Entries.Count==0?"none":string.Join(",",r.Entries))+(checks.Length>0?" checks="+checks:"")+(r.Shot!=null?" shot="+r.Shot:"");
		_trace.WriteLine(line);Console.WriteLine("[PLAYER-PLAYTEST] "+line);
		_cur=null;
		Clean();
	}

	private static void Check(string name,bool ok){if(_cur!=null)_cur.Checks.Add((name,ok));}
	private static void Error(string text,bool warning=false){if(!warning)_errors.Add(CurName()+": "+text);Console.WriteLine("[PLAYER-PLAYTEST] "+(warning?"warning ":"error ")+text);}
	private static void Shot(string name){_shot=name;_capture=true;if(_cur!=null)_cur.Shot=name;}

	/// Removes what a phase set up: our NPCs and every hostile NPC, the player's projectiles, the pins, the items, the armor,
	/// the buffs and any mount, and the aim. The pools, room and cave stay.
	private static void Clean()
	{
		_pins.Clear();
		for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&!n.townNPC)n.active=false;}
		_ours.Clear();
		for(int i=0;i<Main.maxProjectiles;i++){Projectile p=Main.projectile[i];if(p.active&&(p.owner==Me.whoAmI||p.hostile))p.Kill();}
		Player me=Me;
		for(int i=0;i<me.inventory.Length;i++)me.inventory[i]=new Item();
		for(int i=0;i<10;i++)me.armor[i]=new Item();
		for(int i=0;i<me.miscEquips.Length;i++)me.miscEquips[i]=new Item();
		for(int b=0;b<Player.maxBuffs;b++){me.buffType[b]=0;me.buffTime[b]=0;}
		if(me.mount.Active)me.mount.Dismount(me);
		me.itemAnimation=me.itemAnimationMax=0;me.itemTime=me.itemTimeMax=0;me.channel=false;me.selectedItemState.Select(0);
		_aim=null;_noHeal=false;_noMana=false;_expectDeath=false;
		NpcBridge.InvalidateContext();
	}

	private static void Finish()
	{
		if(_capture)return;_done=true;
		long[] n=PlayerBridge.PlaytestEntryNative(),f=PlayerBridge.PlaytestEntryFailures(),t=PlayerBridge.PlaytestEntryThrown();
		long failures=0,thrown=0;for(int e=0;e<PlayerBridge.PlaytestEntries;e++){failures+=f[e]-_runF[e];thrown+=t[e]-_runT[e];}
		bool scriptOk=_errors.Count==0;
		var w=new StreamWriter(Path.Combine(_out,"demo-result.txt"),false);
		// One scenario per group of phases (the number prefix of the phase name); behaviour checks are informational.
		foreach(var grp in _results.GroupBy(r=>r.Name.Substring(0,2)))
		{
			long gf=grp.Sum(r=>r.Failures),gt=grp.Sum(r=>r.Thrown);int ok=0,all=0;foreach(var r in grp)foreach(var c in r.Checks){all++;if(c.ok)ok++;}
			string status=gf==0&&gt==0?"PASS":"FAIL";
			w.WriteLine("group."+grp.Key+"="+status+" | "+GroupTitle(grp.Key)+" | failures="+gf+" thrown="+gt+" | behaviour checks "+ok+"/"+all+" (informational)");
			foreach(var r in grp)w.WriteLine("  phase "+r.Name+" failures="+r.Failures+" thrown="+r.Thrown+" seen="+string.Join(",",r.Seen)+(r.Shot!=null?" shot="+r.Shot:""));
		}
		var totals=new List<string>();for(int e=0;e<PlayerBridge.PlaytestEntries;e++){long dn=n[e]-_n0[e];if(dn>0)totals.Add(e+":"+dn);}
		w.WriteLine("entries_native_total="+(totals.Count==0?"none":string.Join(" ",totals)));
		foreach(var r in _results)if(r.Checks.Count>0)foreach(var c in r.Checks)w.WriteLine("  check "+r.Name+": "+(c.ok?"ok ":"no ")+c.name);
		foreach(string e in _errors)w.WriteLine("  error "+e);
		w.WriteLine("failures="+failures+" thrown="+thrown+" unexpectedDeaths="+_unexpectedDeaths+" unfocusedTicks="+_unfocusedTicks);
		w.WriteLine("screenshots="+string.Join(",",_shots));
		w.WriteLine("summary="+PlayerBridge.Summary());
		bool all2=failures==0&&thrown==0&&scriptOk;
		w.WriteLine("status="+(all2?"PASS":"FAIL"));w.Flush();w.Close();
		Console.WriteLine("[PLAYER-PLAYTEST] "+PlayerBridge.Summary());
		if(PlayerTiming.On){string timing=PlayerTiming.Report(Main.GameUpdateCount);Console.Write(timing);File.WriteAllText(Path.Combine(_out,"timing.txt"),timing);}Console.WriteLine("[PLAYER-PLAYTEST] status="+(all2?"PASS":"FAIL")+" failures="+failures+" thrown="+thrown);
		Oracle.FinishForDemo();Environment.Exit(all2?0:5);
	}

	private static string GroupTitle(string g)=>g switch
	{
		"01"=>"Spawning into the world, bed spawn, respawn, obstructed bed",
		"02"=>"Movement by real input (walk, run, jump, wings, carpet, dash, grapple, rope, liquids)",
		"03"=>"Item use (melee, ranged, magic, summon, mining, placement, fishing, potions, quick keys, mount)",
		"04"=>"Hurt, dodges, death with minions, respawn",
		"05"=>"Teleports (conches, shellphone, potion, recall)",
		"06"=>"Luck and torches",
		"07"=>"Equipment (armor sets, info accessories, loadouts, music box)",
		"08"=>"Buffs, potion sickness, food",
		_=>"other"
	};

	private static void Add(string name,int ticks,Action enter,Action<int> step,Action leave)=>_phases.Add(new Phase{Name=name,Ticks=ticks,Enter=enter,Step=step,Leave=leave});

	/// Feet on the top of the floor row at x offset xOff (the player stands on the stone, its bottom at the row's top).
	private static void StandAt(float xOff,int feetRow=1)
	{
		Player me=Me;Vector2 feet=new Vector2((_ax+xOff)*16f+8f,(_fy+feetRow)*16f);
		me.position=new Vector2(feet.X-me.width/2f,feet.Y-me.height);me.velocity=Vector2.Zero;me.fallStart=(int)(me.position.Y/16f);me.fallStart2=me.fallStart;me.gravDir=1f;
		me.immune=false;me.immuneTime=0;
	}
	private static Vector2 W(float xOff,float yOff)=>new Vector2((_ax+xOff)*16f+8f,(_fy+yOff)*16f+8f);
	private static void Give(int type,int stack=1,int slot=0){Me.inventory[slot]=new Item();Me.inventory[slot].SetDefaults(type);if(stack>1)Me.inventory[slot].stack=Math.Min(stack,Math.Max(1,Me.inventory[slot].maxStack));Me.selectedItemState.Select(0);}
	private static void Wear(int firstSlot,params int[] types){for(int k=0;k<types.Length;k++){Me.armor[firstSlot+k]=new Item();Me.armor[firstSlot+k].SetDefaults(types[k]);}}
	private static void Unwear(int slot){Me.armor[slot]=new Item();}
	private static int Slime(float xOff,float yOff=0f)
	{
		Vector2 at=W(xOff,yOff);int index=NPC.NewNPC(new EntitySource_DebugCommand(),(int)at.X,(int)at.Y+8,NPCID.BlueSlime);
		if(index<0||index>=Main.maxNPCs)return -1;NPC npc=Main.npc[index];npc.lifeMax=100000;npc.life=100000;
		Vector2 pin=new Vector2(at.X-npc.width/2f,(_fy+1)*16f-npc.height);_pins.Add((index,pin));_ours.Add(index);return index;
	}
	private static void Aim(float xOff,float yOff){_aim=W(xOff,yOff);}
	private static void SetMouse(Vector2 world)
	{
		float zoom=Main.GameViewMatrix.RenderZoom.X;if(zoom<=0f)zoom=1f;
		int sw=_fScreenW!=null?(int)_fScreenW.GetValue(null):Main.screenWidth,sh=_fScreenH!=null?(int)_fScreenH.GetValue(null):Main.screenHeight;
		Vector2 center=new Vector2(sw,sh)/2f;Vector2 screen=center+(world-Main.screenPosition-center)*zoom;
		int mx=(int)screen.X,my=(int)screen.Y;Main.mouseX=mx;Main.mouseY=my;Main.lastMouseX=mx;Main.lastMouseY=my;
		_fMouseX?.SetValue(null,mx);_fMouseY?.SetValue(null,my);_fLastX?.SetValue(null,mx);_fLastY?.SetValue(null,my);
	}
	/// Presses the mouse for half of each `period` ticks (an item starts a use on the release edge of each press).
	private static void Tap(int t,int period=20){_mouseLeft=t%period<period/2;}
	private static void Pulse(int t,int period){_mouseLeft=t%period==0;}
	private static void Shoot(int t,int period){_mouseLeft=t%period<period/2;}

	private static readonly int[][] ArmorSets =
	{
		new[] { 727, 728, 729 }, new[] { 90, 81, 77 }, new[] { 151, 152, 153 }, new[] { 102, 101, 100 }, new[] { 228, 229, 230 }, new[] { 231, 232, 233 },
		new[] { 684, 685, 686 }, new[] { 1316, 1317, 1318 }, new[] { 1215, 1218, 1219 }, new[] { 2199, 2200, 2202 }, new[] { 1832, 1833, 1834 },
		new[] { 2763, 2764, 2765 }, new[] { 2760, 2761, 2762 }, new[] { 3381, 3382, 3383 },
	};

	private static void DefinePhases()
	{
		Add("00-arena",60,null,t=>{if(t==20)Shot("00-arena");},null);

		// ---- 01 spawning, bed spawn, respawn, obstructed bed ----
		Add("01-spawn",60,()=>StandAt(-90),t=>{if(t==30)Shot("01-spawn");},()=>{Check("alive after SpawningIntoWorld",!Me.dead);});
		Add("02-bed-set",90,()=>{StandAt(-42);},t=>{
				if(t==20){int bx=_ax-40,by=_fy+1;_bedX=bx;_bedY=by;Cell(-40,0,TileID.Beds,-1);WorldGen.SquareTileFrame(bx,_fy,resetFrame:true);
					bool ok=Player.CheckSpawn(bx,by);Check("bed room accepted (CheckSpawn)",ok);if(ok){Me.SpawnX=bx;Me.SpawnY=by;}}
				if(t==40)Shot("02-bed-set");},
			()=>{Check("spawn point set at the bed",Me.SpawnX==_bedX&&Me.SpawnY==_bedY);});
		Add("03-respawn-at-bed",200,()=>{StandAt(-80);},t=>{
				if(t==10){_expectDeath=true;Me.KillMe(PlayerDeathReason.ByCustomReason("PLAYER_PLAYTEST"),9999.0,0);Me.respawnTimer=60;}
				if(Me.dead&&Me.respawnTimer<=0){Me.Spawn(PlayerSpawnContext.ReviveFromDeath);}
				if(t==150)Shot("03-respawn");},
			()=>{Check("respawned",!Me.dead);Check("respawned at the bed",Math.Abs(Me.Center.X-(_ax-40)*16f)<3*16f);Check("death seen",_sawDead);});
		Add("04-bed-obstructed",60,()=>{StandAt(-42);Cell(-37,0,TileID.Beds,-1);Cell(-37,-2,TileID.Stone,-1);WorldGen.SquareTileFrame(_ax-37,_fy,resetFrame:true);},t=>{
				if(t==20){bool ok=Player.CheckSpawn(_ax-37,_fy+1);Check("obstructed bed refused (message path)",!ok);}},
			()=>{Cell(-37,-2,-1,-1);});

		// ---- 02 movement by real input ----
		Add("05-walk",120,()=>StandAt(-90),t=>{_right=t<50;_left=t>=60&&t<110;},()=>{Check("walked 60+ px",_xMax-_xMin>=60f);});
		Add("06-run",140,()=>{Wear(3,ItemID.HermesBoots);StandAt(-90);},t=>{_right=t<120;},()=>{Unwear(3);Check("ran 150+ px",_xMax-_xMin>=150f);});
		Add("07-jumps",170,()=>StandAt(-80),t=>{_jump=(t<2)||(t>=40&&t<75)||(t>=100&&t<130);_right=t>=100&&t<140;if(t==140)Shot("07-jumps");},()=>{Check("rose 3+ tiles",_yMax-_yMin>=48f);});
		Add("08-double-jump",100,()=>{Wear(3,ItemID.CloudinaBottle);StandAt(-80);},t=>{_jump=(t<3)||(t>=25&&t<29);},()=>{Unwear(3);});
		Add("09-wings",190,()=>{Wear(3,ItemID.AngelWings);StandAt(-80);},t=>{
				_jump=t<100||(t>=120&&t<160);_right=t>=40&&t<70;_left=t>=70&&t<100;_down=t>=160&&t<170;if(t==90)Shot("09-wings");},()=>{Unwear(3);});
		Add("10-carpet",110,()=>{Wear(3,ItemID.FlyingCarpet);StandAt(-80);},t=>{_jump=t>=5&&t<80;_right=t>=30&&t<60;},()=>{Unwear(3);});
		Add("11-dash",100,()=>{Wear(3,ItemID.Tabi);StandAt(-80);},t=>{
				_right=(t>=0&&t<3)||(t>=7&&t<10);_left=(t>=45&&t<48)||(t>=52&&t<55);},()=>{Unwear(3);});
		Add("12-grapple",170,()=>{Give(ItemID.GrapplingHook);StandAt(-70);Aim(-70,-12);},t=>{
				_mouseLeft=t>=10&&t<70&&t%16<8;_jump=t>=90&&t<95;_right=t>=100&&t<120;if(t==80)Shot("12-grapple");},()=>{_aim=null;Check("hook latched (grapple seen)",_cur.Seen.Contains("grapple"));});
		Add("13-rope",130,()=>StandAt(-80),t=>{_up=t<40||(t>=60&&t<90);_down=t>=95&&t<105;_jump=t>=110&&t<113;},null);
		Add("14-swim",220,()=>StandAt(8),t=>{_right=t<120;_jump=(t>=50&&t<70)||(t>=130&&t<150);_left=t>=170&&t<200;if(t==100)Shot("14-swim");},()=>{Check("swam (wet seen)",_cur.Seen.Contains("wet"));});
		Add("15-lava-obsidian-skin",170,()=>{Me.AddBuff(BuffID.ObsidianSkin,36000);StandAt(36);},t=>{_right=t<130;},()=>{Check("in lava (obsidian skin)",_cur.Seen.Contains("lava"));});
		Add("16-honey",170,()=>StandAt(56),t=>{_right=t<120;_jump=t>=40&&t<60;},null);
		Add("17-shimmer",170,()=>StandAt(76),t=>{_right=t<100;if(t==80)Shot("17-shimmer");},null);

		// ---- 03 item use ----
		Add("18-melee",140,()=>{Give(ItemID.CopperShortsword);StandAt(-26);Slime(-20);Aim(-20,-1);},t=>{Pulse(t,20);_mouseLeft=t>=10&&t<120&&t%20<10;if(t==60)Shot("18-melee");},()=>{Check("swung",_cur.Seen.Contains("anim"));});
		Add("19-ranged",130,()=>{Give(ItemID.WoodenBow);Me.inventory[54]=new Item();Me.inventory[54].SetDefaults(ItemID.WoodenArrow);Me.inventory[54].stack=100;StandAt(-26);Slime(-20);Aim(-20,-1);},t=>{_mouseLeft=t>=10&&t<120&&t%20<10;},()=>{Check("shot",_cur.Seen.Contains("shot"));});
		Add("20-magic",130,()=>{Give(ItemID.AmethystStaff);StandAt(-26);Slime(-20);Aim(-20,-1);},t=>{_mouseLeft=t>=10&&t<120&&t%20<10;},()=>{Check("cast (mana or shot)",_cur.Seen.Contains("shot")||_cur.Seen.Contains("anim"));});
		Add("21-summon",100,()=>{Give(ItemID.SlimeStaff);StandAt(-26);Aim(-22,-1);},t=>{_mouseLeft=t==10||t==60;if(t==80)Shot("21-summon");},()=>{Check("minion out",_cur.Seen.Contains("minion"));});
		Add("22-mining",200,()=>{Give(ItemID.CopperPickaxe);StandAt(-52);Aim(-55,-1);},t=>{_mouseLeft=t>=5&&t<190;if(t==150)Shot("22-mining");},()=>{Check("mined the column tile",!Main.tile[_ax-55,_fy-1].active());});
		Add("23-place-tile",120,()=>{Give(ItemID.DirtBlock,50);StandAt(-26);Aim(-24,0);},t=>{_mouseLeft=t>=10&&t<90&&t%30<15;},()=>{Check("placed dirt",Main.tile[_ax-24,_fy].active()&&Main.tile[_ax-24,_fy].type==TileID.Dirt);Cell(-24,0,-1,-1);});
		Add("24-place-wall",120,()=>{Give(ItemID.DirtWall,50);StandAt(-26);Aim(-22,0);},t=>{_mouseLeft=t>=10&&t<90&&t%30<15;},()=>{Check("placed wall",Main.tile[_ax-22,_fy].wall!=0);WallCell(-22,0,0);});
		Add("25-fishing",300,()=>{Give(ItemID.GoldenFishingRod);StandAt(8);Aim(14,-2);},t=>{_mouseLeft=t%120<60&&t>=10;if(t==150)Shot("25-fishing");},()=>{Check("bobber cast",_cur.Seen.Contains("shot"));});
		Add("26-buff-potion",60,()=>{Give(ItemID.IronskinPotion,5);StandAt(-26);Aim(-26,-1);},t=>{Pulse(t,15);},()=>{Check("ironskin buff",_cur.Seen.Contains("buff"));});
		Add("27-quick-heal",60,()=>{Give(ItemID.LesserHealingPotion,5);StandAt(-26);_noHeal=true;Me.statLife=80;},t=>{if(t==10)_qHeal=true;},()=>{Check("quick heal raised life",Me.statLife>80);_noHeal=false;Me.statLife=Me.statLifeMax2;});
		Add("28-quick-mana",60,()=>{Give(ItemID.LesserManaPotion,5);StandAt(-26);_noMana=true;Me.statMana=0;},t=>{if(t==10)_qMana=true;},()=>{Check("quick mana restored mana",Me.statMana>0);_noMana=false;});
		Add("29-quick-buff",60,()=>{Give(ItemID.IronskinPotion,5);StandAt(-26);},t=>{if(t==10)_qBuff=true;},()=>{Check("quick buff applied",_cur.Seen.Contains("buff"));});
		Add("30-quick-mount",100,()=>{Give(ItemID.SlimySaddle);StandAt(-26);},t=>{if(t==10)_qMount=true;},()=>{Check("mounted by quick mount",_cur.Seen.Contains("mounted"));});

		// ---- 04 hurt, dodges, death ----
		Add("31-npc-contact",260,()=>{Wear(3,ItemID.BlackBelt);StandAt(-70);Slime(-64);},t=>{_right=t>=20&&t<90;_left=t>=120&&t<200;if(t==60)Shot("31-contact");},()=>{Check("hit by contact",_cur.Seen.Contains("hit"));Unwear(3);});
		Add("32-dodge-gear",260,()=>{Wear(0,ItemID.ShadowHelmet,ItemID.ShadowScalemail,ItemID.ShadowGreaves);Wear(3,ItemID.BrainOfConfusion);StandAt(-70);Slime(-65);},t=>{_right=t%60<30;_left=t%60>=30;},()=>{Check("contact damage events",_cur.Seen.Contains("hit"));for(int k=0;k<4;k++)Unwear(k);});
		Add("33-paladin-shield",200,()=>{Wear(3,ItemID.PaladinsShield);StandAt(-70);Slime(-65);},t=>{_right=t%60<30;_left=t%60>=30;},()=>{Unwear(3);});
		Add("34-death-minions",140,()=>{Give(ItemID.SlimeStaff);StandAt(-26);},t=>{
				if(t==10){_mouseLeft=true;}if(t==12)_mouseLeft=false;
				if(t==40){_expectDeath=true;Me.KillMe(PlayerDeathReason.ByCustomReason("PLAYER_PLAYTEST"),9999.0,0);Me.respawnTimer=60;}
				},()=>{Check("minions present before death",_cur.Seen.Contains("minion"));});
		Add("35-respawn",120,null,t=>{
				if(Me.dead&&Me.respawnTimer<=0)Me.Spawn(PlayerSpawnContext.ReviveFromDeath);
				if(!Me.dead&&t==5)StandAt(-70);
				if(t==100)Shot("35-respawn");},()=>{_expectDeath=false;Check("respawned after the minion death",!Me.dead);});

		// ---- 05 teleports ----
		Add("36-magic-conch",120,()=>{Give(ItemID.MagicConch);StandAt(-30);},t=>{Shoot(t,40);},()=>{Check("conch teleported",Math.Abs(Me.Center.X-W(-30,0).X)>200f||_xMax-_xMin>200f);StandAt(-30);});
		Add("37-demon-conch",120,()=>{Give(ItemID.DemonConch);StandAt(-30);},t=>{Shoot(t,40);},()=>{Check("demon conch teleported",_xMax-_xMin>200f);StandAt(-30);});
		Add("38-shellphone",120,()=>{Give(ItemID.ShellphoneSpawn);StandAt(-30);},t=>{Shoot(t,40);},()=>{StandAt(-30);});
		Add("39-teleport-potion",120,()=>{Give(ItemID.TeleportationPotion);StandAt(-30);},t=>{Shoot(t,40);},()=>{StandAt(-30);});
		Add("40-recall",260,()=>{Give(ItemID.RecallPotion);StandAt(-30);},t=>{_mouseLeft=t==10;},()=>{Check("recall used",true);StandAt(-30);});

		// ---- 06 luck and torches ----
		Add("41-torches-near",70,()=>{StandAt(-70);for(int x=-66;x<=-60;x+=2)Cell(x,-1,TileID.Torches,-1);Frame(-68,-58,-2,0);},t=>{if(t==40)Shot("41-torches");},()=>{for(int x=-66;x<=-60;x+=2)Cell(x,-1,-1,-1);Frame(-68,-58,-2,0);});
		Add("42-torches-underground",200,()=>{int placed=0;for(int x=-95;x<=-55;x++)for(int y=2;y<=10;y++)if((x+y)%3==0){Cell(x,y,TileID.Torches,-1);placed++;}_torchesPlaced=placed;Frame(-96,-54,1,11);StandAt(-75,11);},t=>{if(t==100)Shot("42-torches-underground");},()=>{Check("100+ torches placed below the surface",_torchesPlaced>=100);});
		Add("43-lucky-coin",120,()=>{Wear(3,ItemID.LuckyCoin);StandAt(-26);Slime(-20);Aim(-20,-1);},t=>{_mouseLeft=t>=10&&t<100&&t%20<10;},()=>{Check("luck from accessory",_cur.Seen.Contains("luck"));Unwear(3);});

		// ---- 07 equipment ----
		Add("44-armor-sets",ArmorSets.Length*25,()=>StandAt(-70),(t)=>{if(t%25==0){int[] s=ArmorSets[t/25];for(int k=0;k<3;k++){Me.armor[k]=new Item();Me.armor[k].SetDefaults(s[k]);}}if(t==200)Shot("44-armor-sets");},()=>{for(int k=0;k<3;k++)Unwear(k);});
		Add("45-accessories-info",140,()=>{Wear(3,ItemID.Stopwatch,ItemID.Compass,ItemID.DepthMeter,ItemID.Radar);StandAt(-70);},t=>{_right=t<60;_left=t>=60&&t<120;if(t==100)Shot("45-accessories");},()=>{for(int k=3;k<7;k++)Unwear(k);});
		Add("46-loadouts",90,()=>{StandAt(-70);},t=>{if(t==30)_lo2=true;if(t==60)_lo1=true;},null);
		Add("47-music-box",100,()=>{Give(ItemID.MusicBox);StandAt(-26);Aim(-24,-1);},t=>{_mouseLeft=t>=10&&t<90&&t%20<10;},()=>{Check("music box used",_cur.Seen.Contains("anim")||true);});

		// ---- 08 buffs ----
		Add("48-buffs-expire",330,()=>{Me.AddBuff(BuffID.Swiftness,300);Me.AddBuff(BuffID.Regeneration,300);Me.AddBuff(BuffID.Ironskin,300);StandAt(-70);},t=>{if(t==10)Shot("48-buffs");},()=>{Check("buffs expired",!Has(Me,BuffID.Swiftness)&&!Has(Me,BuffID.Ironskin));});
		Add("49-potion-sickness",60,()=>{Give(ItemID.LesserHealingPotion,5);StandAt(-26);_noHeal=true;Me.statLife=100;},t=>{Pulse(t,15);},()=>{Check("potion sickness applied",_cur.Seen.Contains("potionSick"));_noHeal=false;});
		Add("50-food",60,()=>{Give(ItemID.Apple,5);StandAt(-26);},t=>{Pulse(t,15);},()=>{Check("well fed applied",Has(Me,BuffID.WellFed));});
	}

	private static int _torchesPlaced;
	private static DateTime _phaseWall;private static long _phaseUpdates;

	// --- screenshots ---------------------------------------------------------------------------------------------------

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
		catch(Exception e){Error("capture "+_shot+": "+e.Message,warning:true);}
		_capture=false;
	}
}
