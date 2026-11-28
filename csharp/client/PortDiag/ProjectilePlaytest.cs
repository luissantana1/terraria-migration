using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Terraria.DataStructures;
using Terraria.GameInput;
using Terraria.ID;

namespace Terraria.PortDiag;

/// Scripted client play test of the projectile port (plans/55, "Automated play test"). PROJECTILE_PLAYTEST=1 with
/// PROJECTILE_PLAYTEST_OUT=<dir> (and ORACLE_HASH/ORACLE_WORLD/ORACLE_NOPAUSE, PROJECTILE_LIVE=1). It builds an arena above
/// the spawn of a DISPOSABLE world copy and drives the LOCAL player (Main.myPlayer) through seven scenarios: enemy
/// projectiles hitting the player, player weapons hitting pinned slimes, fishing in water/lava/honey, golf, kite release
/// (item switch and the Interrupt path), shimmer/reflection/tile cutting/powders, and several pets and minions at once.
/// Item use goes through the real input path: Input() (called from Oracle.Input, right after PlayerInput.UpdateInput)
/// presses the left mouse button and points the mouse at a world position. Each phase records the native-path counter
/// deltas (ProjectilePlaytestProbe.cs) and a screenshot; demo-result.txt holds PASS/FAIL per scenario. Smoke level only:
/// the native paths run, nothing throws, the numbers are sensible. PvP needs two clients and is out of scope.
public static class ProjectilePlaytest
{
	private sealed class Phase{public string Name;public int Ticks;public Action Enter;public Action<int> Step;public Action Leave;}
	private sealed class Scenario{public string Id,Title,Condition;public bool Pass;public List<string> Notes=new List<string>();}

	private static int _enabled=-1,_index,_t,_ax,_fy,_pveSlime0;
	private static bool _ready,_done,_capture,_mouseLeft,_hotbar2,_interruptNow;private static Vector2? _aim;
	private static string _out,_shot;private static StreamWriter _trace,_result;
	private static readonly List<Phase> _phases=new List<Phase>();
	private static readonly SortedDictionary<string,Scenario> _scenarios=new SortedDictionary<string,Scenario>();
	private static readonly List<(int npc,Vector2 pin,bool reflect)> _pins=new List<(int,Vector2,bool)>();
	private static readonly HashSet<int> _ourNpcs=new HashSet<int>();
	private static long[] _phaseStart,_runStart;private static readonly List<string> _shots=new List<string>();
	private static FieldInfo _fMouseX,_fMouseY,_fLastX,_fLastY,_fScreenW,_fScreenH;

	private static long _unfocusedTicks,_phaseUnfocused;private static readonly bool _honorFocus=PortDiagEnv.Get("PROJECTILE_PLAYTEST_HONOR_FOCUS")=="1";
	private static Player Me=>Main.LocalPlayer;
	private static long[] C()=>ProjectileBridge.PlaytestCounters();
	private static int Idx(string name)=>Array.IndexOf(ProjectileBridge.PlaytestCounterNames,name);
	private static long D(string name)=>C()[Idx(name)]-_phaseStart[Idx(name)];
	private static long DSince(long[] from,string name)=>C()[Idx(name)]-from[Idx(name)];
	private static Scenario S(string id,string title,string condition){if(!_scenarios.TryGetValue(id,out Scenario s)){s=new Scenario{Id=id,Title=title,Condition=condition};_scenarios[id]=s;}return s;}

	public static void Tick()
	{
		if(_enabled==0)return;if(_enabled<0){_enabled=PortDiagEnv.Get("PROJECTILE_PLAYTEST")=="1"?1:0;if(_enabled==0)return;}
		if(_done||Main.gameMenu||Me==null||!Me.active)return;
		try
		{
			if(!_ready){Init();return;}
			Housekeeping();
			if(_index>=_phases.Count){Finish();return;}
			Phase p=_phases[_index];
			if(_t==0){_phaseStart=C();_mouseLeft=false;_aim=null;Announce(p.Name);p.Enter?.Invoke();Console.WriteLine("[PLAYTEST] env graveyard="+Me.ZoneGraveyard+" raining="+Main.raining+" shimmering="+Me.shimmering+" pos="+Me.position);}
			p.Step?.Invoke(_t);
			if(++_t>=p.Ticks){_mouseLeft=false;p.Leave?.Invoke();Trace(p.Name);_index++;_t=0;}
		}
		catch(Exception e){Console.WriteLine("[PLAYTEST] phase "+(_index<_phases.Count?_phases[_index].Name:"end")+" threw "+e);Note("error","phase "+(_index<_phases.Count?_phases[_index].Name:"end")+": "+e.GetType().Name+": "+e.Message);_mouseLeft=false;_index++;_t=0;}
	}

	/// After PlayerInput.UpdateInput and before the local player reads the triggers: the scripted mouse and hotbar.
	public static void Input()
	{
		if(_enabled!=1||!_ready||_done||Main.gameMenu)return;
		TriggersSet c=PlayerInput.Triggers.Current;
		// An unfocused window (the play test runs in the background) makes FocusHelper.UpdateFocus set
		// LocalPlayer.delayUseItem every frame, and TriggersSet.CopyInto then clears controlUseItem: the scripted clicks
		// never use an item. The script owns the input, so it undoes that (PROJECTILE_PLAYTEST_HONOR_FOCUS=1 keeps it).
		if(!FocusHelper.AllowInputProcessing){_unfocusedTicks++;_phaseUnfocused++;if(!_honorFocus)Me.delayUseItem=false;}
		c.MouseLeft=_mouseLeft;c.MouseRight=false;Main.blockMouse=false;Main.playerInventory=false;
		if(_aim.HasValue)SetMouse(_aim.Value);
		if(_hotbar2){c.Hotbar2=true;_hotbar2=false;}
		if(_interruptNow)
		{
			_interruptNow=false;c.Hotbar2=true;int held=Me.heldProj;Me.TryInterruptingItemUsage();c.Hotbar2=false;
			bool released=held>=0&&held<1000&&!Main.projectile[held].active&&Me.heldProj==-1;_kiteInterruptReleased=released;
			Console.WriteLine("[PLAYTEST] TryInterruptingItemUsage heldProj="+held+" released="+released);
		}
	}

	// --- setup ---------------------------------------------------------------------------------------------------------

	private static void Init()
	{
		_out=PortDiagEnv.Get("PROJECTILE_PLAYTEST_OUT");if(string.IsNullOrEmpty(_out))throw new InvalidOperationException("PROJECTILE_PLAYTEST_OUT is required");
		Directory.CreateDirectory(_out);_trace=new StreamWriter(Path.Combine(_out,"phases.txt"),false){AutoFlush=true};
		Type pi=typeof(PlayerInput);BindingFlags f=BindingFlags.NonPublic|BindingFlags.Static;
		_fMouseX=pi.GetField("_originalMouseX",f);_fMouseY=pi.GetField("_originalMouseY",f);_fLastX=pi.GetField("_originalLastMouseX",f);_fLastY=pi.GetField("_originalLastMouseY",f);_fScreenW=pi.GetField("_originalScreenWidth",f);_fScreenH=pi.GetField("_originalScreenHeight",f);
		Main.autoSave=false;Main.dayTime=true;Main.time=27000.0;Main.StopRain(instant:true);Main.cloudAlpha=0f;
		_ax=Math.Max(120,Math.Min(Main.spawnTileX,Main.maxTilesX-120));_fy=Math.Max(80,Main.spawnTileY-45);
		BuildArena();OutfitPlayer();
		Main.OnPostDraw+=Draw;
		_runStart=C();
		DefinePhases();
		string only=PortDiagEnv.Get("PROJECTILE_PLAYTEST_ONLY");
		if(!string.IsNullOrEmpty(only)){string[] keep=only.Split(',');_phases.RemoveAll(ph=>ph.Name!="00-arena"&&Array.FindIndex(keep,k=>ph.Name.StartsWith(k))<0);}
		_ready=true;
		Console.WriteLine("[PLAYTEST] start live="+(PortDiagEnv.ProjectileLive||PortDiagEnv.RustLive)+" myPlayer="+Main.myPlayer+" netMode="+Main.netMode+" arena="+_ax+","+_fy+" phases="+_phases.Count);
	}

	private static void Cell(int x,int y,int type,int liquid)
	{
		x+=_ax;y+=_fy;if(x<1||y<1||x>=Main.maxTilesX-1||y>=Main.maxTilesY-1)return;
		Tile cell=new Tile();if(type>=0){cell.active(true);cell.type=(ushort)type;}else if(liquid>=0){cell.liquid=255;cell.liquidType(liquid);}
		TileGridBridge.Assign(Main.tile,x,y,cell);TileGridBridge.Resync(Main.tile,x,y);
	}
	private static void Frame(int x0,int x1,int y0,int y1){for(int x=x0;x<=x1;x++)for(int y=y0;y<=y1;y++)WorldGen.SquareTileFrame(_ax+x,_fy+y,resetFrame:true);Main.instance.ClearCachedTileDraws();}

	// Arena (offsets from _ax, rows from _fy; row 0 is the air row the player stands in, row 1 the floor's top):
	//  -89..-77 shimmer pool | -61 stone pillar, -58 EvP stand, archers -44/-40 | -30 PvE stand, slimes -25,-21,-16,-11, plants -29..-27,
	//  corrupt grass -36..-33 | +4 fishing stand, pond +6..+35 | +45 golf stand, cup +58 | +75 kite stand (an 8-tile pillar during 05-kite).
	private static void BuildArena()
	{
		for(int x=-92;x<=92;x++)for(int y=-32;y<=16;y++)Cell(x,y,y>=1?TileID.Stone:-1,-1);
		for(int x=6;x<=35;x++)for(int y=1;y<=12;y++)Cell(x,y,-1,0);
		for(int x=-89;x<=-77;x++)for(int y=1;y<=6;y++)Cell(x,y,-1,3);
		for(int y=-3;y<=0;y++)Cell(-61,y,TileID.Stone,-1);
		Cell(58,1,TileID.GolfHole,-1);
		PlantGrass();
		for(int x=-36;x<=-33;x++)Cell(x,1,TileID.CorruptGrass,-1);
		Frame(-92,92,-32,16);
	}
	private static void PlantGrass(){for(int x=-29;x<=-27;x++){Cell(x,1,TileID.Grass,-1);Cell(x,0,TileID.Plants,-1);}Frame(-30,-26,-1,2);}

	private static void OutfitPlayer()
	{
		Player me=Me;
		for(int i=0;i<me.inventory.Length;i++)me.inventory[i]=new Item();
		for(int i=0;i<me.armor.Length;i++)me.armor[i]=new Item();
		for(int i=0;i<me.miscEquips.Length;i++)me.miscEquips[i]=new Item();
		for(int i=0;i<me.buffType.Length;i++){me.buffType[i]=0;me.buffTime[i]=0;}
		// Summoner armor and accessories: 1 + 3 + 3 minion slots (+2 from the buffs below) for scenario 7.
		SetItem(me.armor,0,ItemID.SpiderMask);SetItem(me.armor,1,ItemID.SpiderBreastplate);SetItem(me.armor,2,ItemID.SpiderGreaves);
		SetItem(me.armor,3,ItemID.PygmyNecklace);SetItem(me.armor,4,ItemID.PapyrusScarab);SetItem(me.armor,5,ItemID.NecromanticScroll);
		me.statLifeMax=400;me.statLife=400;me.statManaMax=200;me.statMana=200;me.dead=false;
		Give(54,ItemID.FlamingArrow,999);Give(55,ItemID.MusketBall,999);Give(56,ItemID.MasterBait,999);
		me.selectedItemState.Select(0);
	}
	private static void SetItem(Item[] items,int slot,int type){items[slot]=new Item();items[slot].SetDefaults(type);}
	private static void Give(int slot,int type,int stack=1){Me.inventory[slot]=new Item();Me.inventory[slot].SetDefaults(type);if(stack>1)Me.inventory[slot].stack=Math.Min(stack,Math.Max(1,Me.inventory[slot].maxStack));}
	private static void Hold(int type,int stack=1){Me.itemAnimation=0;Me.itemTime=0;Me.channel=false;Give(0,type,stack);Me.selectedItemState.Select(0);}

	private const int KitePillar=8;
	private static void Stand(int xOff,int raised=0)
	{
		Player me=Me;me.position=new Vector2((_ax+xOff)*16f+8f-me.width/2f,(_fy+1-raised)*16f-me.height);me.velocity=Vector2.Zero;me.fallStart=(int)(me.position.Y/16f);me.gravDir=1f;
	}
	private static Vector2 W(float xOff,float yOff)=>new Vector2((_ax+xOff)*16f+8f,(_fy+yOff)*16f+8f);

	private static int Slime(int xOff,bool reflect=false)
	{
		Vector2 at=W(xOff,0);int index=NPC.NewNPC(new EntitySource_DebugCommand(),(int)at.X,(int)at.Y+8,NPCID.BlueSlime);
		if(index<0||index>=Main.maxNPCs)return -1;NPC npc=Main.npc[index];npc.lifeMax=100000;npc.life=100000;npc.reflectsProjectiles=reflect;
		Vector2 pin=new Vector2(at.X-npc.width/2f,(_fy+1)*16f-npc.height);_pins.Add((index,pin,reflect));_ourNpcs.Add(index);return index;
	}
	private static void ClearNpcs(){foreach(int n in _ourNpcs)if(Main.npc[n].active)Main.npc[n].active=false;_ourNpcs.Clear();_pins.Clear();}
	private static void ClearProjectiles(bool all)
	{
		for(int i=0;i<1000;i++){Projectile p=Main.projectile[i];if(!p.active)continue;if(all||p.owner==Main.myPlayer)p.active=false;}
		for(int b=0;b<Me.buffType.Length;b++){int t=Me.buffType[b];if(t>0&&(Main.vanityPet[t]||Main.lightPet[t]||BuffIsMinion(t))){Me.DelBuff(b);b--;}}
	}
	private static bool BuffIsMinion(int buff){foreach(int item in MinionItems){Item it=new Item();it.SetDefaults(item);if(it.buffType==buff)return true;}return false;}

	private static void Housekeeping()
	{
		Player me=Me;Main.dayTime=true;Main.time=27000.0;Main.autoSave=false;me.statMana=me.statManaMax2;me.AddBuff(BuffID.Summoning,600);me.AddBuff(BuffID.Bewitched,600);me.AddBuff(BuffID.ObsidianSkin,600);
		if(!_noHeal&&me.statLife<me.statLifeMax2)me.statLife=me.statLifeMax2;
		if(me.dead&&!_expectDeath){Note("error","the local player died in phase "+(_index<_phases.Count?_phases[_index].Name:"end"));me.dead=false;me.statLife=me.statLifeMax2;me.Spawn(PlayerSpawnContext.ReviveFromDeath);}
		foreach(var (npc,pin,reflect) in _pins){NPC n=Main.npc[npc];if(!n.active)continue;n.position=pin;n.velocity=Vector2.Zero;n.reflectsProjectiles=reflect;}
		// No natural spawns in the arena: remove hostile NPCs the script did not place.
		for(int i=0;i<Main.maxNPCs;i++){NPC n=Main.npc[i];if(n.active&&!n.townNPC&&!n.friendly&&!_ourNpcs.Contains(i)&&n.type!=NPCID.TargetDummy){n.active=false;}}
	}
	private static bool _noHeal,_expectDeath,_respawnInfo,_respawned,_diedSeen;

	// --- mouse ---------------------------------------------------------------------------------------------------------

	/// Points the mouse at a world position. Oracle.Input runs before SetZoom_Unscaled/SetZoom_MouseInWorld, which rebuild
	/// Main.mouseX from PlayerInput's cached "original" values, so those are written (inverting the zoom transform).
	private static void SetMouse(Vector2 world)
	{
		float zoom=Main.GameViewMatrix.RenderZoom.X;if(zoom<=0f)zoom=1f;
		int sw=_fScreenW!=null?(int)_fScreenW.GetValue(null):Main.screenWidth,sh=_fScreenH!=null?(int)_fScreenH.GetValue(null):Main.screenHeight;
		Vector2 center=new Vector2(sw,sh)/2f;Vector2 screen=center+(world-Main.screenPosition-center)*zoom;
		int mx=(int)screen.X,my=(int)screen.Y;Main.mouseX=mx;Main.mouseY=my;Main.lastMouseX=mx;Main.lastMouseY=my;
		_fMouseX?.SetValue(null,mx);_fMouseY?.SetValue(null,my);_fLastX?.SetValue(null,mx);_fLastY?.SetValue(null,my);
	}
	private static void Tap(int t,int period=16){_mouseLeft=t%period<period/2;}

	// --- phases --------------------------------------------------------------------------------------------------------

	private static readonly int[] MinionItems={ItemID.SlimeStaff,ItemID.ImpStaff,ItemID.HornetStaff,ItemID.BabyBirdStaff,ItemID.VampireFrogStaff,ItemID.HoundiusShootius,ItemID.QueenSpiderStaff};
	private static readonly int[] HostileTypes={ProjectileID.WoodenArrowHostile,ProjectileID.EyeLaser,ProjectileID.HarpyFeather,ProjectileID.Stinger,ProjectileID.JavelinHostile,ProjectileID.SnowBallHostile,ProjectileID.DeathLaser};
	private static int _lifeLost,_lifePrev,_maxImmune,_hostileSpawned;private static bool _immuneSeen;

	private static void DefinePhases()
	{
		Add("00-arena",60,()=>{Stand(0);},t=>{if(t==40)Shot("00-arena");},null);

		// 1. Enemy projectiles hit the local player (EvP).
		Add("01-evp",540,()=>{_noHeal=true;Stand(-58);Hold(ItemID.Wood);Me.statLife=Me.statLifeMax2;_lifePrev=Me.statLife;_lifeLost=0;_maxImmune=0;_immuneSeen=false;_hostileSpawned=0;
				foreach(var (x,type) in new[]{(-44,(int)NPCID.GoblinArcher),(-40,(int)NPCID.SkeletonArcher)}){Vector2 at=W(x,0);int n=NPC.NewNPC(new EntitySource_DebugCommand(),(int)at.X,(int)at.Y+8,type);if(n>=0&&n<Main.maxNPCs){_ourNpcs.Add(n);NPC npc=Main.npc[n];_pins.Add((n,new Vector2(at.X-npc.width/2f,(_fy+1)*16f-npc.height),false));}}},
			t=>{
				Player me=Me;if(me.statLife<_lifePrev)_lifeLost+=_lifePrev-me.statLife;_lifePrev=me.statLife;if(me.immune&&me.immuneTime>0){_immuneSeen=true;_maxImmune=Math.Max(_maxImmune,me.immuneTime);}
				if(me.statLife<me.statLifeMax2/3){me.statLife=me.statLifeMax2;_lifePrev=me.statLife;}
				if(Math.Abs(me.Center.X-W(-58,0).X)>40f)Stand(-58);
				if(t>=20&&t%30==0){int type=HostileTypes[(t/30)%HostileTypes.Length];Vector2 from=W(-50,-1);Vector2 v=me.Center-from;v.Normalize();v*=7f;
					int s=Projectile.NewProjectile(new EntitySource_DebugCommand(),from.X,from.Y,v.X,v.Y,type,20,1f,Main.myPlayer);if(s>=0&&s<1000){Main.projectile[s].hostile=true;Main.projectile[s].friendly=false;_hostileSpawned++;}}
				if(t==200)Shot("01-evp");},
			()=>{_noHeal=false;long hits=D("nativeEvpHits");Scenario s=S("1","Enemy projectiles hit the player (EvP)","nativeEvpHits>0 && life lost>0 && immunity seen");
				s.Pass=hits>0&&_lifeLost>0&&_immuneSeen;s.Notes.Add("nativeEvpHits="+hits+" hostileSpawned="+_hostileSpawned+" lifeLost="+_lifeLost+" immuneSeen="+_immuneSeen+" maxImmuneTime="+_maxImmune+" playerAlive="+!Me.dead);ClearNpcs();ClearProjectiles(true);});

		// 2. Player weapons hit pinned slimes (PvE): one sub-phase per weapon, then a minion and a sentry.
		Add("02-pve-setup",30,()=>{Stand(-30);ClearNpcs();_pveSlime0=Slime(-25);Slime(-21);Slime(-16);Slime(-11);PlantGrass();_pveStart=C();_pveResults.Clear();},null,null);
		Weapon("bow",ItemID.WoodenBow,1,W(-16,-0.5f),180,false,"02a-pve-bow");
		Weapon("gun",ItemID.FlintlockPistol,1,W(-16,-0.5f),150,false,null);
		Weapon("magic",ItemID.WaterBolt,1,W(-16,-0.5f),150,false,null);
		Weapon("thrown",ItemID.ThrowingKnife,999,W(-16,-1.5f),150,false,null);
		Weapon("yoyo",ItemID.WoodYoyo,1,W(-24.5f,-0.5f),180,true,"02b-pve-yoyo");
		Weapon("flail",ItemID.BallOHurt,1,W(-24.5f,-0.5f),180,true,null);
		Weapon("spear",ItemID.Spear,1,W(-24.5f,-0.5f),150,false,null);
		Weapon("whip",ItemID.BlandWhip,1,W(-24.5f,-0.5f),150,false,"02c-pve-whip");
		Weapon("drill",ItemID.CobaltDrill,1,W(-24.5f,-0.5f),180,true,null,stand:-28);
		Weapon("minion",ItemID.SlimeStaff,1,W(-24,-3),300,false,null,once:true);
		Weapon("sentry",ItemID.HoundiusShootius,1,W(-23,-0.5f),300,false,"02d-pve-minion-sentry",once:true);
		Add("02-pve-report",10,null,null,()=>{
			Scenario s=S("2","Player weapons hit enemies (PvE)","every weapon/minion/sentry nativePveHits>0");
			bool all=true;foreach(var r in _pveResults){all&=r.hits>0;s.Notes.Add(r.name+": nativePveHits="+r.hits+" damage="+r.damage+(r.extra.Length>0?" "+r.extra:""));}
			long total=DSince(_pveStart,"nativePveHits");s.Pass=all&&total>0;s.Notes.Insert(0,"total nativePveHits="+total+" tilesCut="+DSince(_pveStart,"tilesCut"));
			ClearProjectiles(false);});

		// 3. Fishing as the local player: water, lava (Hotline Fishing Hook) and honey, with bait and the three fishing buffs.
		Fish("water",0,ItemID.GoldenFishingRod,1200,"03a-fish-water");
		Fish("lava",1,ItemID.HotlineFishingHook,900,"03b-fish-lava");
		Fish("honey",2,ItemID.GoldenFishingRod,900,"03c-fish-honey");
		Add("03-fish-report",10,null,null,()=>{
			Scenario s=S("3","Fishing as the local player","nativeChecks>0 in water, lava and honey && bites>0 in water");bool pass=true;
			foreach(var r in _fishResults){s.Notes.Add(r.liquid+": nativeChecks="+r.checks+" bites="+r.bites+" reels="+r.reels+" delivered="+r.delivered+" itemCatches="+r.catches+" casts="+r.casts);pass&=r.checks>0;if(r.liquid=="water")pass&=r.bites>0;}
			s.Notes.Add("caught (item ids, sonar/catch roll)="+ProjectileBridge.PlaytestFishCaught());s.Pass=pass;ClearProjectiles(false);
			for(int x=6;x<=35;x++)for(int y=1;y<=12;y++)Cell(x,y,-1,0);});

		// 4. Golf: club swings at a ball at the player's feet, toward the cup; a ball dropped onto the cup.
		Add("04-golf",600,()=>{Stand(45);Hold(ItemID.GolfClubIron);_golfBalls=0;},
			t=>{
				Player me=Me;if(t==10||t==200){Vector2 b=me.Bottom+new Vector2(14f,-6f);int s=Projectile.NewProjectile(new EntitySource_DebugCommand(),b.X,b.Y,0f,0f,ProjectileID.DirtGolfBall,0,0f,Main.myPlayer);if(s>=0&&s<1000){Main.projectile[s].Center=b;_golfBalls++;}}
				_aim=W(52,-3);_mouseLeft=(t>=30&&t<75)||(t>=220&&t<260);
				if(t==400){Vector2 c=W(58,-1);int s=Projectile.NewProjectile(new EntitySource_DebugCommand(),c.X,c.Y,0f,0f,ProjectileID.DirtGolfBall,0,0f,Main.myPlayer);if(s>=0)_golfBalls++;}
				if(t==90)Shot("04-golf");},
			()=>{Scenario s=S("4","Golf","golfShots>0 && golfCups>0");long shots=D("golfShots"),cups=D("golfCups"),swings=D("golfSwings"),steps=D("golfSteps");
				s.Pass=shots>0&&cups>0;s.Notes.Add("golfSwings="+swings+" golfShots="+shots+" golfCups="+cups+" golfSteps="+steps+" balls="+_golfBalls+" score="+Me.golferScoreAccumulated);ClearProjectiles(false);});

		// 5. Kite: fly, release by switching hotbar slot (the AI's held-item check), fly again, release through
		// Player.TryInterruptingItemUsage (the native IsInterruptible/Interrupt; vanilla never calls it, so the script does).
		// The kite stand is a stone pillar (KitePillar rows above the floor): with the string at full length and the wind
		// across, the kite sinks to about the anchor's height, and on the bare floor it then touches a tile and dies
		// (depends on the GlobalTime bob phase, so it failed now and then on either world).
		Add("05-kite",420,()=>{for(int x=74;x<=76;x++)for(int y=1-KitePillar;y<=0;y++)Cell(x,y,TileID.Stone,-1);Frame(73,77,-KitePillar,1);Stand(75,KitePillar);Hold(ItemID.KiteBlue);Give(1,ItemID.Wood,1);_kiteFlewA=_kiteFlewB=_kiteSwitchReleased=_kiteInterruptReleased=false;},
			t=>{
				Main.windSpeedCurrent=Main.windSpeedTarget=0.6f;_aim=W(85,-12-KitePillar);
				_mouseLeft=(t>=10&&t<130&&Kite()<0&&t%16<8)||(t>=200&&t<320&&Kite()<0&&t%16<8);
				if(t==150||t==340){int k=Kite();Console.WriteLine("[PLAYTEST] kite t="+t+" kite="+k+(k>=0?" distance="+Vector2.Distance(Main.projectile[k].Center,Me.Center)+" type="+Main.projectile[k].type:"")+" heldProj="+Me.heldProj+" held="+Me.HeldItem.type+" wind="+Main.windSpeedCurrent);}
				if(t==150){_kiteFlewA=KiteFlying();Shot("05a-kite-flying");}
				if(t==160)_hotbar2=true;
				if(t==175){_kiteSwitchReleased=Kite()<0;Shot("05b-kite-switched");}
				if(t==185){Me.selectedItemState.Select(0);Console.WriteLine("[PLAYTEST] kite reselect selected="+Me.selectedItem+" held="+Me.HeldItem.type+" itemAnimation="+Me.itemAnimation+" itemTime="+Me.itemTime);}
				if(t==330)Console.WriteLine("[PLAYTEST] kite B kite="+Kite()+" heldProj="+Me.heldProj+" selected="+Me.selectedItem+" held="+Me.HeldItem.type);
				if(t==340){_kiteFlewB=KiteFlying();_kiteInterruptChecks0=C()[Idx("interruptChecks")];_kiteInterrupts0=C()[Idx("interrupts")];_interruptNow=true;}
				if(t==345)Shot("05c-kite-interrupted");},
			()=>{Scenario s=S("5","Kite and interruption","kite flew, released on item switch, flew again, released by Interrupt (native checks/interrupts>0)");
				long checks=C()[Idx("interruptChecks")]-_kiteInterruptChecks0,inter=C()[Idx("interrupts")]-_kiteInterrupts0;
				s.Pass=_kiteFlewA&&_kiteSwitchReleased&&_kiteFlewB&&_kiteInterruptReleased&&checks>0&&inter>0;
				for(int x=74;x<=76;x++)for(int y=1-KitePillar;y<=0;y++)Cell(x,y,-1,-1);Frame(73,77,-KitePillar,1);
				s.Notes.Add("flewA="+_kiteFlewA+" releasedOnSwitch="+_kiteSwitchReleased+" flewB="+_kiteFlewB+" releasedByInterrupt="+_kiteInterruptReleased+" nativeIsInterruptible="+checks+" nativeInterrupt="+inter+" (vanilla 1.4.4 never calls TryInterruptingItemUsage; the script calls it with a hotbar key down)");ClearProjectiles(false);});

		// 6. Shimmer, reflection, tile cutting and powders.
		Add("06a-shimmer",300,()=>{Stand(-72);Hold(ItemID.Wood);_shimmerSpawned=0;},
			t=>{if(t%40==5){int k=0;foreach(int type in ShimmerTypes){Vector2 at=W(-88+(k++%11),-3);if(Projectile.NewProjectile(new EntitySource_DebugCommand(),at.X,at.Y,0f,2f,type,10,1f,Main.myPlayer)>=0)_shimmerSpawned++;}}if(t==60)Shot("06a-shimmer");},
			()=>{_shimmerRuns=D("shimmerRuns");_shimmerKills=D("shimmerKills");ClearProjectiles(false);});
		Add("06b-reflection",300,()=>{Stand(-30);Hold(ItemID.Wood);ClearNpcs();_reflectSlime=Slime(-18,reflect:true);_reflectArrows=0;_noHeal=false;_reflectEvp0=C()[Idx("nativeEvpHits")];},
			t=>{if(t%30==10){Vector2 from=W(-27,-0.6f);if(Projectile.NewProjectile(new EntitySource_DebugCommand(),from.X,from.Y,9f,0f,ProjectileID.WoodenArrowFriendly,20,1f,Main.myPlayer)>=0)_reflectArrows++;}if(t==48)Shot("06b-reflection");},
			()=>{_reflections=D("reflections");_reflectEvp=C()[Idx("nativeEvpHits")]-_reflectEvp0;ClearNpcs();ClearProjectiles(false);});
		Add("06c-cut-powder",420,()=>{Stand(-30);PlantGrass();for(int x=-36;x<=-33;x++)Cell(x,1,TileID.CorruptGrass,-1);Frame(-37,-32,0,2);Hold(ItemID.WoodenBoomerang);_cut0=C()[Idx("tilesCut")];},
			t=>{
				if(t<140){_aim=W(-24,-0.3f);Tap(t,30);}
				else if(t==140){Hold(ItemID.PurificationPowder,99);}
				else if(t<260){_aim=W(-35,0);Tap(t,20);}
				else if(t==260){Hold(ItemID.VilePowder,99);}
				else{_aim=W(-27,0);Tap(t,20);}
				if(t==60)Shot("06c-cut-powder");if(t==410)Shot("06d-powder-result");},
			()=>{
				long cut=C()[Idx("tilesCut")]-_cut0;int purified=0,corrupted=0;for(int x=-36;x<=-33;x++){ushort type=Main.tile[_ax+x,_fy+1].type;if(Main.tile[_ax+x,_fy+1].active()&&type==TileID.Grass)purified++;}
				for(int x=-29;x<=-27;x++){ushort type=Main.tile[_ax+x,_fy+1].type;if(Main.tile[_ax+x,_fy+1].active()&&type==TileID.CorruptGrass)corrupted++;}
				Scenario s=S("6","Shimmer, reflection, tile cutting and powders","shimmerRuns>0 && reflections>0 && tilesCut>0 && purified>0 && corrupted>0");
				s.Pass=_shimmerRuns>0&&_reflections>0&&cut>0&&purified>0&&corrupted>0;
				s.Notes.Add("shimmer: shimmerRuns="+_shimmerRuns+" shimmerKills="+_shimmerKills+" dropped="+_shimmerSpawned);
				s.Notes.Add("reflection: reflections="+_reflections+" arrows="+_reflectArrows+" reflectedArrowsHitPlayer(nativeEvpHits)="+_reflectEvp);
				s.Notes.Add("cutting/powders: tilesCut="+cut+" corruptGrassPurified="+purified+"/4 grassCorrupted="+corrupted+"/3");
				ClearProjectiles(false);});

		// 7. Several pets, light pets, minions and sentries at once, next to pinned slimes; the pets rotate every 180 ticks.
		Add("07-pets",900,()=>{Stand(-30);Hold(ItemID.Wood);ClearNpcs();Slime(-20);Slime(-14);_petsOk=0;_petRotations=0;_petChecks=0;_minionsLost=0;SummonAll();},
			t=>{
				if(t%180==0){int r=t/180;Me.miscEquips[0]=new Item();Me.miscEquips[0].SetDefaults(Pets[r%Pets.Length]);Me.miscEquips[1]=new Item();Me.miscEquips[1].SetDefaults(LightPets[r%LightPets.Length]);_petRotations++;}
				if(t%180==170){_petChecks++;int pets=OwnedPets(out string types);int lt=Me.miscEquips[1].shoot;bool vanity=Owned(Me.miscEquips[0].shoot)>0,light=Owned(lt)>0||(Me.miscEquips[1].type==ItemID.FairyBell&&Owned(72)+Owned(86)+Owned(87)>0);if(vanity&&light)_petsOk++;Console.WriteLine("[PLAYTEST] pets rotation="+(t/180)+" petItems="+Me.miscEquips[0].type+","+Me.miscEquips[1].type+" vanityPet="+vanity+" lightPet="+light+" petProjectiles="+types+" minions="+OwnedMinions()+" sentries="+OwnedSentries());}
				if(t%120==60)TraceSentries("07-pets",t);
				if(t==400)Shot("07-pets");},
			()=>{int minions=OwnedMinions(),sentries=OwnedSentries();long hits=D("nativePveHits");Scenario s=S("7","Pets, light pets, minions and sentries together","pets present at every rotation && all minions alive && sentries alive up to maxTurrets && nativePveHits>0");
				s.Pass=_petChecks>0&&_petsOk==_petChecks&&minions>=_minionsSummoned&&sentries>=Math.Min(_sentriesSummoned,Me.maxTurrets)&&hits>0;
				s.Notes.Add("petRotations="+_petRotations+" checks="+_petChecks+" checksWithPetAndLightPet="+_petsOk+" minions="+minions+"/"+_minionsSummoned+" sentries="+sentries+"/"+_sentriesSummoned+" (maxTurrets="+Me.maxTurrets+"; the oldest is replaced)"+" nativePveHits="+hits+" maxMinions="+Me.maxMinions);
				ClearNpcs();ClearProjectiles(false);});
		// 7b. The local player's item-summoned minion keeps its MinionSpawnInfo and is restored after death (Player.KillMe collects,
		// Spawn restores).
		Add("07b-minion-respawn",420,()=>{Stand(-30);ClearProjectiles(false);Hold(ItemID.SlimeStaff);_noHeal=true;_expectDeath=true;_respawnInfo=false;_respawned=false;_diedSeen=false;},
			t=>{
				Player me=Me;_aim=W(-27,-2);_mouseLeft=t>=10&&t<14;
				if(t==60){for(int i=0;i<1000;i++){Projectile p=Main.projectile[i];if(p.active&&p.owner==Main.myPlayer&&p.minion&&p.MinionSpawnInfo!=null)_respawnInfo=true;}Console.WriteLine("[PLAYTEST] minion spawn info present="+_respawnInfo+" minions="+OwnedMinions());}
				if(t==70){me.KillMe(PlayerDeathReason.ByCustomReason("play test"),9999.0,0);me.respawnTimer=60;}
				if(me.dead)_diedSeen=true;
				if(t==300)Shot("07b-minion-respawn");
				if(t==410){_respawned=_diedSeen&&!me.dead&&OwnedMinions()>0;Console.WriteLine("[PLAYTEST] after respawn dead="+me.dead+" minions="+OwnedMinions());}},
			()=>{_noHeal=false;_expectDeath=false;Me.statLife=Me.statLifeMax2;Scenario s=S("7","Pets, light pets, minions and sentries together","");
				s.Notes.Add("minion respawn after death: spawnInfoPresent="+_respawnInfo+" died="+_diedSeen+" restored="+_respawned);s.Pass&=_respawnInfo&&_respawned;
				s.Condition+=" && the item-summoned minion keeps its spawn info and is restored after the player dies";ClearProjectiles(false);});
		Add("08-end",30,()=>{Stand(0);Hold(ItemID.Wood);},t=>{if(t==20)Shot("08-end");},null);
	}
	private static void Add(string name,int ticks,Action enter,Action<int> step,Action leave)=>_phases.Add(new Phase{Name=name,Ticks=ticks,Enter=enter,Step=step,Leave=leave});

	private static long[] _pveStart;private static readonly List<(string name,long hits,long damage,string extra)> _pveResults=new List<(string,long,long,string)>();
	private static void Weapon(string name,int item,int stack,Vector2 aim,int ticks,bool channel,string shot,bool once=false,int stand=-30)
	{
		long[] start=null;int life0=0;
		Add("02-pve-"+name,ticks,()=>{Stand(stand);Hold(item,stack);start=C();life0=PveLife();},
			t=>{
				_aim=aim;
				if(once)_mouseLeft=t>=10&&t<14;
				else if(channel)_mouseLeft=t%90<60;
				else Tap(t,name=="whip"||name=="spear"?40:16);
				if(shot!=null&&t==(once?ticks-60:60))Shot(shot);
				if(name=="sentry"&&t%60==30)TraceSentries("02-pve-sentry",t);},
			()=>{
				long hits=DSince(start,"nativePveHits");long dmg=life0-PveLife();string extra="";
				if(name=="bow"){int burning=0;foreach(var p in _pins)if(Array.IndexOf(Main.npc[p.npc].buffType,(int)BuffID.OnFire)>=0)burning++;extra="onFireTargets="+burning;}
				if(name=="minion")extra="minions="+OwnedMinions();if(name=="sentry")extra="sentries="+OwnedSentries();
				if(name=="whip"||name=="spear"||name=="flail"||name=="yoyo"||name=="drill")extra+=" tilesCut="+DSince(start,"tilesCut");
				_pveResults.Add((name,hits,dmg,extra.Trim()));
				foreach(var p in _pins){NPC n=Main.npc[p.npc];if(n.active){n.life=n.lifeMax;}}
				if(name=="whip"||name=="spear"||name=="flail")PlantGrass();});
	}
	private static int PveLife(){int sum=0;foreach(var p in _pins){NPC n=Main.npc[p.npc];if(n.active)sum+=n.life;}return sum;}

	private static readonly List<(string liquid,long checks,int bites,int reels,int delivered,long catches,int casts)> _fishResults=new List<(string,long,int,int,int,long,int)>();
	private static int _bites,_reels,_casts,_lastBobber,_reelWait;private static bool _bitSeen;
	private static void Fish(string liquid,int liquidType,int rod,int ticks,string shot)
	{
		long[] start=null;int items0=0;
		Add("03-fish-"+liquid,ticks,()=>{
				ClearProjectiles(false);for(int x=6;x<=35;x++)for(int y=1;y<=12;y++)Cell(x,y,-1,liquidType);Frame(5,36,0,13);
				Stand(4);Hold(rod);Me.AddBuff(BuffID.Fishing,36000);Me.AddBuff(BuffID.Sonar,36000);Me.AddBuff(BuffID.Crate,36000);
				start=C();items0=CatchCount();_bites=_reels=_casts=0;_lastBobber=-1;_reelWait=0;_bitSeen=false;},
			t=>{
				Me.AddBuff(BuffID.Fishing,600);Me.AddBuff(BuffID.Sonar,600);Me.AddBuff(BuffID.Crate,600);
				_aim=W(18,0);_mouseLeft=false;int bobber=Bobber();
				if(bobber<0){if(_reelWait>0)_reelWait--;else if(t>=10&&t%20==0){_mouseLeft=true;_casts++;_bitSeen=false;}}
				else
				{
					Projectile b=Main.projectile[bobber];
					if(b.ai[1]<0f&&b.localAI[1]!=0f&&b.ai[0]==0f){if(!_bitSeen){_bites++;_bitSeen=true;}if(t%4==0){_mouseLeft=true;_reels++;_reelWait=30;}}
				}
				if(t==ticks/2)Shot(shot);},
			()=>{_fishResults.Add((liquid,DSince(start,"fishChecks"),_bites,_reels,CatchCount()-items0,DSince(start,"fishItemCatches"),_casts));});
	}
	private static int Bobber(){for(int i=0;i<1000;i++){Projectile p=Main.projectile[i];if(p.active&&p.bobber&&p.owner==Main.myPlayer)return i;}return -1;}
	private static int CatchCount(){int n=0;for(int i=0;i<50;i++){Item it=Me.inventory[i];if(i==0||it==null||it.type==0)continue;n+=it.stack;}return n;}

	private static int _petChecks,_golfBalls,_shimmerSpawned,_reflectSlime,_reflectArrows,_petsOk,_petRotations,_minionsLost,_minionsSummoned,_sentriesSummoned;
	private static long _shimmerRuns,_shimmerKills,_reflections,_reflectEvp,_reflectEvp0,_cut0,_kiteInterruptChecks0,_kiteInterrupts0;
	private static bool _kiteFlewA,_kiteFlewB,_kiteSwitchReleased,_kiteInterruptReleased;
	private static readonly int[] ShimmerTypes={1,14,48,502,469,181,30,15,282,936,13,25,10,41,117};
	private static readonly int[] Pets={ItemID.DogWhistle,ItemID.ZephyrFish,ItemID.EyeSpring,ItemID.SpiderEgg,ItemID.Fish};
	private static readonly int[] LightPets={ItemID.ShadowOrb,ItemID.MagicLantern,ItemID.FairyBell,ItemID.ShadowOrb,ItemID.MagicLantern};

	private static int Kite(){for(int i=0;i<1000;i++){Projectile p=Main.projectile[i];if(p.active&&p.aiStyle==160&&p.owner==Main.myPlayer)return i;}return -1;}
	private static bool KiteFlying(){int k=Kite();return k>=0&&Vector2.Distance(Main.projectile[k].Center,Me.Center)>48f&&Me.heldProj==k;}
	private static int Owned(int type){int n=0;for(int i=0;i<1000;i++){Projectile p=Main.projectile[i];if(p.active&&p.owner==Main.myPlayer&&p.type==type)n++;}return n;}
	private static int OwnedMinions(){int n=0;for(int i=0;i<1000;i++){Projectile p=Main.projectile[i];if(p.active&&p.owner==Main.myPlayer&&p.minion)n++;}return n;}
	private static int OwnedPets(out string types){int n=0;var list=new List<string>();for(int i=0;i<1000;i++){Projectile p=Main.projectile[i];if(p.active&&p.owner==Main.myPlayer&&Main.projPet[p.type]&&!p.minion&&!p.sentry){n++;list.Add(p.type.ToString());}}types=string.Join("/",list);return n;}
	private static void TraceSentries(string phase,int t){for(int i=0;i<1000;i++){Projectile p=Main.projectile[i];if(p.active&&p.owner==Main.myPlayer&&p.sentry)Console.WriteLine("[PLAYTEST] sentry "+phase+" t="+t+" slot="+i+" type="+p.type+" active="+p.active+" timeLeft="+p.timeLeft+" pos="+p.position+" vel="+p.velocity+" ai="+p.ai[0]+","+p.ai[1]+","+p.ai[2]+" localAI="+p.localAI[0]+","+p.localAI[1]+" sentryFlag="+p.sentry+" maxTurrets="+Me.maxTurrets);}}
	private static int OwnedSentries(){int n=0;for(int i=0;i<1000;i++){Projectile p=Main.projectile[i];if(p.active&&p.owner==Main.myPlayer&&p.sentry)n++;}return n;}

	// Minions and sentries as their items would summon them (buff, originalDamage), spread around the player.
	private static void SummonAll()
	{
		_minionsSummoned=0;_sentriesSummoned=0;int k=0;
		foreach(int item in new[]{ItemID.SlimeStaff,ItemID.SlimeStaff,ItemID.ImpStaff,ItemID.HornetStaff,ItemID.BabyBirdStaff,ItemID.VampireFrogStaff,ItemID.HoundiusShootius,ItemID.QueenSpiderStaff})
		{
			Item it=new Item();it.SetDefaults(item);if(it.buffType>0)Me.AddBuff(it.buffType,18000);
			Vector2 at=it.sentry?W(-26+3*(k%3),-1):Me.Center+new Vector2(-30f+12f*k,-24f);
			int s=Projectile.NewProjectile(new EntitySource_DebugCommand(),at.X,at.Y,0f,0f,it.shoot,it.damage,it.knockBack,Main.myPlayer);
			if(s>=0&&s<1000){Projectile p=Main.projectile[s];p.originalDamage=it.damage;if(p.minion)_minionsSummoned++;if(p.sentry){_sentriesSummoned++;Me.UpdateMaxTurrets();}}
			k++;
		}
		Console.WriteLine("[PLAYTEST] summoned minions="+_minionsSummoned+" sentries="+_sentriesSummoned+" maxMinions="+Me.maxMinions);
	}

	// --- reporting -----------------------------------------------------------------------------------------------------

	private static void Announce(string text){Main.NewText("Projectile play test: "+text,Color.Yellow);Console.WriteLine("[PLAYTEST] phase "+text+" tick="+Main.GameUpdateCount);}
	private static void Note(string id,string text){Scenario s=S(id=="error"?"9":id,id=="error"?"Errors raised by the script":"",id=="error"?"none":"");s.Notes.Add(text);}
	private static void Trace(string name)
	{
		long[] now=C();var parts=new List<string>();for(int i=0;i<now.Length;i++){long d=now[i]-_phaseStart[i];if(d!=0)parts.Add(ProjectileBridge.PlaytestCounterNames[i]+"="+d);}
		if(_phaseUnfocused>0)parts.Add("unfocusedTicks="+_phaseUnfocused);_phaseUnfocused=0;
		string line="PHASE "+name+" "+string.Join(" ",parts);_trace.WriteLine(line);Console.WriteLine("[PLAYTEST] "+line);
	}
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
		catch(Exception e){Note("error","capture "+_shot+": "+e.Message);}
		_capture=false;
	}

	private static void Finish()
	{
		if(_capture)return;_done=true;_mouseLeft=false;
		S("8","PvP (player vs player)","out of scope").Notes.Add("needs two clients on a server (both hostile); not covered by this single-player run");
		long[] now=C();bool all=true;
		_result=new StreamWriter(Path.Combine(_out,"demo-result.txt"),false);
		foreach(Scenario s in _scenarios.Values)
		{
			string status=s.Id=="8"?"SKIP":s.Id=="9"?(s.Notes.Count==0?"PASS":"FAIL"):s.Pass?"PASS":"FAIL";if(status=="FAIL")all=false;
			_result.WriteLine("scenario."+s.Id+"="+status+" | "+s.Title+" | pass if: "+s.Condition);
			foreach(string n in s.Notes)_result.WriteLine("  "+n);
			Console.WriteLine("[PLAYTEST] scenario "+s.Id+" "+status+" "+s.Title+" :: "+string.Join(" ; ",s.Notes));
		}
		var totals=new List<string>();for(int i=0;i<now.Length;i++)totals.Add(ProjectileBridge.PlaytestCounterNames[i]+"="+(now[i]-_runStart[i]));
		string counters="[PROJECTILE-PLAYTEST-COUNTERS] "+string.Join(" ",totals);string census="[PROJECTILE-CENSUS] client "+ProjectileBridge.PlaytestAiCensusLine();
		_result.WriteLine("counters="+string.Join(" ",totals));_result.WriteLine("ai_census="+ProjectileBridge.PlaytestAiCensusLine());_result.WriteLine("kill_unsupported_types="+ProjectileBridge.PlaytestUnsupportedKillTypes());_result.WriteLine("screenshots="+string.Join(",",_shots));
		_result.WriteLine("window_focus=unfocusedTicks="+_unfocusedTicks+(_honorFocus?" (PROJECTILE_PLAYTEST_HONOR_FOCUS=1: item use blocked while unfocused)":" (delayUseItem from the focus check undone)"));
		_result.WriteLine("status="+(all?"PASS":"FAIL"));_result.Flush();_result.Close();
		Console.WriteLine(counters);Console.WriteLine(census);Console.WriteLine("[PLAYTEST] killUnsupportedTypes="+ProjectileBridge.PlaytestUnsupportedKillTypes());Console.WriteLine("[PLAYTEST] status="+(all?"PASS":"FAIL"));
		Oracle.FinishForDemo();Environment.Exit(all?0:5);
	}
}
