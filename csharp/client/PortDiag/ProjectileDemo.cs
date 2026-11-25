using System;
using System.Globalization;
using System.IO;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Terraria.DataStructures;
using Terraria.Utilities;

namespace Terraria.PortDiag;

/// Visible, disposable ABI-23 lifecycle demonstration. Each phase uses the public managed API while
/// ProjectileBridge independently compares or executes the native lifecycle/Kill state machine.
public static class ProjectileDemo
{
	private const int Width=64,Height=28;private static int _enabled=-1,_stage,_ticks,_x,_y,_movingIndex=-1;private static bool _ready,_restored,_capture,_expiry,_child,_explosion,_world,_movement;private static string _out,_shot;private static StreamWriter _trace,_result;private static Tile[,] _tileRefs,_tileValues;private static Projectile[] _projectiles;private static Dust[] _dust;private static Gore[] _gore;private static WorldItem[] _items;private static int[] _generations;private static int[,] _keys;private static Vector2 _playerPos,_playerVel,_movingStart;private static bool _autoSave;private static long _kill0,_unsupported0,_mismatch0,_spawn0,_scheduler0;

	public static void Tick()
	{
		if(_enabled==0)return;if(_enabled<0){_enabled=Environment.GetEnvironmentVariable("PROJECTILE_DEMO")=="1"?1:0;if(_enabled==0)return;}if(Main.gameMenu||Main.LocalPlayer==null||!Main.LocalPlayer.active)return;
		try{if(!_ready){Init();return;}if(_capture)return;if(++_ticks<20)return;_ticks=0;switch(_stage){case 0:ExpiryPhase();break;case 1:ChildPhase();break;case 2:ExplosionPhase();break;case 3:WorldPhase();break;case 4:Restore();Record("05-restored");Capture("05-restored");_stage=5;break;case 5:Finish();break;}}catch(Exception e){Fail(e.GetType().Name+": "+e.Message);}
	}

	private static void Init()
	{
		_out=Environment.GetEnvironmentVariable("PROJECTILE_DEMO_OUT");if(string.IsNullOrEmpty(_out))throw new InvalidOperationException("PROJECTILE_DEMO_OUT is required");Directory.CreateDirectory(_out);_trace=new StreamWriter(Path.Combine(_out,"phases.txt"),false){AutoFlush=true};_result=new StreamWriter(Path.Combine(_out,"demo-result.txt"),false){AutoFlush=true};
		_x=Math.Max(10,Math.Min(Main.spawnTileX-Width/2,Main.maxTilesX-Width-10));_y=Math.Max(20,Math.Min(Main.spawnTileY-18,Main.maxTilesY-Height-20));_tileRefs=new Tile[Width,Height];_tileValues=new Tile[Width,Height];for(int x=0;x<Width;x++)for(int y=0;y<Height;y++){Tile tile=Main.tile[_x+x,_y+y];_tileRefs[x,y]=tile;_tileValues[x,y]=tile==null?null:(Tile)tile.Clone();TileGridBridge.Assign(Main.tile,_x+x,_y+y,new Tile());}
		_playerPos=Main.LocalPlayer.position;_playerVel=Main.LocalPlayer.velocity;_autoSave=Main.autoSave;Main.autoSave=false;_projectiles=Main.projectile;_dust=Main.dust;_gore=Main.gore;_items=Main.item;Main.projectile=new Projectile[_projectiles.Length];for(int i=0;i<Main.projectile.Length;i++){Main.projectile[i]=new Projectile();Main.projectile[i].whoAmI=i;}Main.dust=new Dust[_dust.Length];for(int i=0;i<Main.dust.Length;i++)Main.dust[i]=new Dust();Main.gore=new Gore[_gore.Length];for(int i=0;i<Main.gore.Length;i++)Main.gore[i]=new Gore();Main.item=new WorldItem[_items.Length];for(int i=0;i<Main.item.Length;i++)Main.item[i]=new WorldItem();ProjectileBridge.DemoBeginStorage(out _generations,out _keys);
		Build();_kill0=ProjectileBridge.DemoKillCalls;_unsupported0=ProjectileBridge.DemoUnsupportedKills;_mismatch0=ProjectileBridge.DemoMismatches;_spawn0=ProjectileBridge.DemoSpawnCalls;_scheduler0=ProjectileBridge.DemoSchedulerAuthoritativeCalls;Projectile moving=Spawn(1,Point(6,Height-8));moving.velocity=new Vector2(2f,0f);_movingIndex=moving.whoAmI;_movingStart=moving.position;Main.OnPostDraw+=Draw;AppDomain.CurrentDomain.ProcessExit+=Exit;_ready=true;Record("00-setup");Capture("00-setup");Console.WriteLine("[PROJECTILE-DEMO] "+(Live?"RUST LIVE":"C# SHADOW")+" arena="+_x+","+_y);
	}

	private static void Build(){for(int x=1;x<Width-1;x++)Set(x,Height-3,1);Set(50,Height-4,127);Main.LocalPlayer.position=new Vector2((_x+32)*16,(_y+Height-3)*16-Main.LocalPlayer.height);Main.LocalPlayer.velocity=Vector2.Zero;Main.instance.ClearCachedTileDraws();}
	private static void Set(int x,int y,ushort type){Tile tile=Main.tile[_x+x,_y+y];tile.type=type;tile.active(true);tile.frameX=0;tile.frameY=0;}
	private static Vector2 Point(int x,int y)=>new Vector2((_x+x)*16f,(_y+y)*16f);
	private static Projectile Spawn(int type,Vector2 center){int index=Projectile.NewProjectile(new EntitySource_DebugCommand(),center.X,center.Y,0f,0f,type,40,2f,Main.myPlayer);if(index<0||index>=1000)throw new InvalidOperationException("spawn failed type="+type+" index="+index);return Main.projectile[index];}
	private static void Deterministic(int seed,Action action){UnifiedRandom saved=Main.rand;UnifiedRandom random=new UnifiedRandom(seed);UnifiedRandomBridge.BeginUntracked(random);try{Main.rand=random;action();}finally{Main.rand=saved;UnifiedRandomBridge.EndUntracked();}}
	private static void Announce(string text){Main.NewText("Projectile demo: "+text,Color.Yellow);}

	private static void ExpiryPhase(){Projectile moving=_movingIndex>=0&&_movingIndex<1000?Main.projectile[_movingIndex]:null;_movement=moving!=null&&moving.active&&moving.position!=_movingStart;Announce("ordinary movement and expiry");Deterministic(2301,()=>{Projectile p=Spawn(1,Point(12,Height-8));p.timeLeft=1;p.Kill();_expiry=!p.active;});Record("01-expiry");Capture("01-expiry");_stage++;}
	private static void ChildPhase(){Announce("child projectile spawn");Deterministic(2302,()=>{Projectile p=Spawn(291,Point(24,Height-8));p.Kill();for(int i=0;i<1000;i++)if(Main.projectile[i].active&&Main.projectile[i].type==292){_child=true;break;}});Record("02-child");Capture("02-child");_stage++;}
	private static void ExplosionPhase(){Announce("explosion and damage ordering");Deterministic(2303,()=>{Projectile p=Spawn(249,Point(36,Height-8));p.Kill();_explosion=!p.active;});Record("03-explosion");Capture("03-explosion");_stage++;}
	private static void WorldPhase(){Announce("world tile effect");Deterministic(2304,()=>{Vector2 topLeft=Point(50,Height-4);Projectile p=Spawn(80,topLeft+new Vector2(8f,8f));p.ai[0]=0f;p.Kill();Tile tile=Main.tile[_x+50,_y+Height-4];_world=tile==null||!tile.active();});Main.instance.ClearCachedTileDraws();Record("04-world-effect");Capture("04-world-effect");_stage++;}

	private static void Record(string name)
	{
		ulong hash=14695981039346656037UL;for(int x=0;x<Width;x++)for(int y=0;y<Height;y++){Tile tile=Main.tile[_x+x,_y+y];ushort type=tile==null?(ushort)0:tile.type;ushort header=tile==null?(ushort)0:tile.sTileHeader;hash=(hash^(byte)type)*1099511628211UL;hash=(hash^(byte)(type>>8))*1099511628211UL;hash=(hash^(byte)header)*1099511628211UL;hash=(hash^(byte)(header>>8))*1099511628211UL;}ulong projectileHash=14695981039346656037UL;int active=0,children=0;if(!_restored)for(int i=0;i<1000;i++)if(Main.projectile[i].active){Projectile p=Main.projectile[i];active++;if(p.type==292)children++;unchecked{projectileHash=(projectileHash^(uint)p.type)*1099511628211UL;projectileHash=(projectileHash^(uint)p.position.X.GetHashCode())*1099511628211UL;projectileHash=(projectileHash^(uint)p.position.Y.GetHashCode())*1099511628211UL;projectileHash=(projectileHash^(uint)p.timeLeft)*1099511628211UL;}}_trace.WriteLine(string.Format(CultureInfo.InvariantCulture,"PHASE name={0} tiles=0x{1:x16} projectiles=0x{2:x16} active={3} children={4} movement={5} expiry={6} child={7} explosion={8} world={9} kills={10} unsupported={11} mismatches={12}",name,hash,projectileHash,_restored?-1:active,_restored?-1:children,_movement?1:0,_expiry?1:0,_child?1:0,_explosion?1:0,_world?1:0,ProjectileBridge.DemoKillCalls-_kill0,ProjectileBridge.DemoUnsupportedKills-_unsupported0,ProjectileBridge.DemoMismatches-_mismatch0));
	}
	private static void Capture(string name){_shot=name;_capture=true;}
	private static void Draw(GameTime time){if(!_capture)return;try{GraphicsDevice device=Main.instance.GraphicsDevice;int width=device.PresentationParameters.BackBufferWidth,height=device.PresentationParameters.BackBufferHeight;Color[] pixels=new Color[width*height];device.GetBackBufferData(pixels);using(Texture2D texture=new Texture2D(device,width,height,false,SurfaceFormat.Color))using(FileStream file=File.Create(Path.Combine(_out,_shot+".png"))){texture.SetData(pixels);texture.SaveAsPng(file,width,height);}_capture=false;}catch(Exception e){Fail("capture: "+e.Message);}}

	private static void Restore()
	{
		if(_restored)return;for(int x=0;x<Width;x++)for(int y=0;y<Height;y++){Tile original=_tileRefs[x,y],value=_tileValues[x,y];if(!object.ReferenceEquals(Main.tile[_x+x,_y+y],original))TileGridBridge.Assign(Main.tile,_x+x,_y+y,original);if(original!=null)original.CopyFrom(value);}Main.projectile=_projectiles;Main.dust=_dust;Main.gore=_gore;Main.item=_items;ProjectileBridge.DemoRestoreStorage(_generations,_keys);Main.LocalPlayer.position=_playerPos;Main.LocalPlayer.velocity=_playerVel;Main.autoSave=_autoSave;Main.instance.ClearCachedTileDraws();_restored=true;
	}
	private static void Finish(){long kills=ProjectileBridge.DemoKillCalls-_kill0,unsupported=ProjectileBridge.DemoUnsupportedKills-_unsupported0,mismatches=ProjectileBridge.DemoMismatches-_mismatch0,spawns=ProjectileBridge.DemoSpawnCalls-_spawn0,scheduler=ProjectileBridge.DemoSchedulerAuthoritativeCalls-_scheduler0;bool pass=kills>=4&&spawns>=6&&unsupported==0&&mismatches==0&&_movement&&_expiry&&_child&&_explosion&&_world&&_restored&&(!Live||scheduler>0);_result.WriteLine("status="+(pass?"PASS":"FAIL"));_result.WriteLine("mode="+(Live?"rust-live":"csharp-shadow"));_result.WriteLine("kill_calls="+kills);_result.WriteLine("spawn_calls="+spawns);_result.WriteLine("scheduler_authoritative="+scheduler);_result.WriteLine("unsupported="+unsupported);_result.WriteLine("mismatches="+mismatches);_result.WriteLine("movement="+_movement.ToString().ToLowerInvariant());_result.WriteLine("expiry="+_expiry.ToString().ToLowerInvariant());_result.WriteLine("child="+_child.ToString().ToLowerInvariant());_result.WriteLine("explosion="+_explosion.ToString().ToLowerInvariant());_result.WriteLine("world_effect="+_world.ToString().ToLowerInvariant());_result.WriteLine("restored="+_restored.ToString().ToLowerInvariant());_result.Flush();Oracle.FinishForDemo();Environment.Exit(pass?0:5);}
	private static void Fail(string reason){Console.WriteLine("[PROJECTILE-DEMO] FAIL "+reason);try{Restore();}catch{}if(_result!=null){_result.WriteLine("status=FAIL");_result.WriteLine("reason="+reason);_result.Flush();}Oracle.FinishForDemo();Environment.Exit(5);}
	private static void Exit(object sender,EventArgs args){try{Restore();}catch{}}
	private static bool Live=>Environment.GetEnvironmentVariable("PROJECTILE_LIVE")=="1"||Environment.GetEnvironmentVariable("RUST_LIVE")=="1";
}
