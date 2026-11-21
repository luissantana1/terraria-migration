using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static unsafe class CollisionEffectsBridge
{
	[StructLayout(LayoutKind.Sequential)] private struct NativeVec2{public float X,Y;}
	[StructLayout(LayoutKind.Sequential)] private struct Command{public int Kind,X,Y,A,B;}
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_hit_tiles(float x,float y,float vx,float vy,int width,int height,int circle,int maxX,int maxY,Command* output,int capacity,out int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_sticky_tiles(float x,float y,float vx,float vy,int width,int height,int maxX,int maxY,out NativeVec2 position,out int needsRng);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_switch_tiles(float x,float y,int width,int height,float oldX,float oldY,int objType,int netMode,int myPlayer,int maxX,int maxY,out int result,Command* output,int capacity,out int count);
	[ThreadStatic] private static List<Command> _reference;[ThreadStatic] private static int _randomValue;[ThreadStatic] private static bool _dust;
	private static long _hitCalls,_hitMisses,_stickyCalls,_stickyMisses,_switchCalls,_switchMisses;private static string _first;
	public static long HitCalls=>_hitCalls;public static long HitMismatches=>_hitMisses;public static long StickyCalls=>_stickyCalls;public static long StickyMismatches=>_stickyMisses;
	public static void Begin(){_reference=new List<Command>();_randomValue=-1;_dust=false;}
	public static void ReferenceKillTile(int x,int y,bool fail=false,bool effectOnly=false,bool noItem=false){_reference.Add(new Command{Kind=effectOnly?1:5,X=x,Y=y,A=fail?1:0,B=effectOnly?1:0});}
	public static void ReferenceHitSwitch(int x,int y){_reference.Add(new Command{Kind=2,X=x,Y=y});}
	public static void ReferenceSendData(int msgType,int remoteClient=-1,int ignoreClient=-1,Terraria.Localization.NetworkText text=null,int number=0,float number2=0f,float number3=0f,float number4=0f,int number5=0,int number6=0,int number7=0){if(msgType==59)_reference.Add(new Command{Kind=3,X=number,Y=(int)number2,A=59});else if(msgType==13)_reference.Add(new Command{Kind=4,X=number,A=13});else if(msgType==17)_reference.Add(new Command{Kind=6,X=(int)number2,Y=(int)number3,A=17});}
	public static int ReferenceRandom30(int maximum){_randomValue=Main.rand.Next(maximum);return _randomValue;}
	public static int ReferenceDust(Vector2 p,int w,int h,int type){_dust=true;return 0;}
	private static void Miss(string method,string detail){if(_first==null){_first=method+" "+detail;Console.Error.WriteLine("[COLLISION-EFFECTS] MISMATCH "+_first);}}
	public static void FinishHit(Vector2 position,Vector2 velocity,int width,int height,bool circle){if(!TileGridBridge.On){Execute(_reference);return;}SolidCollisionBridge.EnsureRules();int cap=Math.Max(_reference.Count,1);Command[] rust=new Command[cap];int status,count;fixed(Command* p=rust)status=trs_hit_tiles(position.X,position.Y,velocity.X,velocity.Y,width,height,circle?1:0,Main.maxTilesX,Main.maxTilesY,p,cap,out count);_hitCalls++;bool same=status==0&&count==_reference.Count;for(int i=0;same&&i<count;i++)same=rust[i].Kind==_reference[i].Kind&&rust[i].X==_reference[i].X&&rust[i].Y==_reference[i].Y&&rust[i].A==_reference[i].A&&rust[i].B==_reference[i].B;if(!same){_hitMisses++;Miss(circle?"HitTilesInACircle":"HitTiles","status="+status+" count="+_reference.Count+"/"+count);}if(Environment.GetEnvironmentVariable("RUST_LIVE")=="1"&&status==0)Execute(rust,count);else Execute(_reference);}
	private static void ExecuteOne(Command c){switch(c.Kind){case 1:WorldGen.KillTile(c.X,c.Y,c.A!=0,c.B!=0);break;case 2:Wiring.HitSwitch(c.X,c.Y);break;case 3:NetMessage.SendData(59,-1,-1,null,c.X,c.Y);break;case 4:NetMessage.SendData(13,-1,-1,null,c.X);break;case 5:WorldGen.KillTile(c.X,c.Y);break;case 6:NetMessage.SendData(17,-1,-1,null,0,c.X,c.Y);break;}}
	private static void Execute(List<Command> commands){for(int i=0;i<commands.Count;i++)ExecuteOne(commands[i]);}
	private static void Execute(Command[] commands,int count){for(int i=0;i<count;i++)ExecuteOne(commands[i]);}
	public static Vector2 FinishSticky(Vector2 position,Vector2 velocity,int width,int height,Vector2 csharp){if(!TileGridBridge.On){if(_dust)Terraria.Dust.NewDust(new Vector2((int)csharp.X*16,(int)csharp.Y*16),16,16,30);return csharp;}SolidCollisionBridge.EnsureRules();int status=trs_sticky_tiles(position.X,position.Y,velocity.X,velocity.Y,width,height,Main.maxTilesX,Main.maxTilesY,out NativeVec2 n,out int needs);Vector2 rust=new Vector2(n.X,n.Y);_stickyCalls++;if(status!=0||rust!=csharp||(needs!=0)!=(_randomValue>=0)){_stickyMisses++;Miss("StickyTiles","status="+status+" csharp="+csharp+" rust="+rust+" rng="+_randomValue+"/"+needs);}Vector2 chosen=Environment.GetEnvironmentVariable("RUST_LIVE")=="1"&&status==0?rust:csharp;if(_dust)Terraria.Dust.NewDust(new Vector2((int)chosen.X*16,(int)chosen.Y*16),16,16,30);return chosen;}
	public static bool FinishSwitch(Vector2 position,int width,int height,Vector2 oldPosition,int objType,bool csharp){if(!TileGridBridge.On){Execute(_reference);return csharp;}SolidCollisionBridge.EnsureRules();int cap=Math.Max(_reference.Count,1);Command[] rust=new Command[cap];int status,count,raw;fixed(Command* p=rust)status=trs_switch_tiles(position.X,position.Y,width,height,oldPosition.X,oldPosition.Y,objType,Main.netMode,Main.myPlayer,Main.maxTilesX,Main.maxTilesY,out raw,p,cap,out count);_switchCalls++;bool same=status==0&&(raw!=0)==csharp&&count==_reference.Count;for(int i=0;same&&i<count;i++)same=rust[i].Kind==_reference[i].Kind&&rust[i].X==_reference[i].X&&rust[i].Y==_reference[i].Y;if(!same){_switchMisses++;Miss("SwitchTiles","status="+status+" result="+csharp+"/"+(raw!=0)+" commands="+_reference.Count+"/"+count);}if(Environment.GetEnvironmentVariable("RUST_LIVE")=="1"&&status==0){Execute(rust,count);return raw!=0;}Execute(_reference);return csharp;}
	public static void Report(){if(TileGridBridge.On)Console.WriteLine("[COLLISION-EFFECTS] hit="+_hitCalls+"/"+_hitMisses+" sticky="+_stickyCalls+"/"+_stickyMisses+" switch="+_switchCalls+"/"+_switchMisses+(_first==null?"":" first=\""+_first+"\""));}
}
