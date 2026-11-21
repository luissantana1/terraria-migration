using System;
using System.Globalization;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static unsafe class AnyAdvancedCollisionBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_any_collision(float px,float py,float vx,float vy,int width,int height,int evenActuated,int maxX,int maxY,out float rx,out float ry);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_any_collision_specific(float px,float py,float vx,float vy,int width,int height,byte* types,int typeCount,int evenActuated,int maxX,int maxY,out float rx,out float ry);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_advanced_tile_collision(byte* ignored,int ignoredCount,float px,float py,float vx,float vy,int width,int height,int fallThrough,int fall2,int gravDir,int maxX,int maxY,out float rx,out float ry,out int up,out int down);

	public struct AdvancedProbe
	{
		internal bool Enabled;
		internal int Status;
		internal Vector2 Result;
		internal bool Up;
		internal bool Down;
	}

	private static long _anyCalls,_anyMismatches,_specificCalls,_specificMismatches,_advancedCalls,_advancedMismatches;
	private static string _firstMismatch;
	public static long AnyCalls=>_anyCalls;
	public static long AnyMismatches=>_anyMismatches;
	public static long SpecificCalls=>_specificCalls;
	public static long SpecificMismatches=>_specificMismatches;
	public static long AdvancedCalls=>_advancedCalls;
	public static long AdvancedMismatches=>_advancedMismatches;
	private static string F(float value)=>value.ToString("R",CultureInfo.InvariantCulture);
	private static bool Live=>Environment.GetEnvironmentVariable("RUST_LIVE")=="1";

	private static byte[] Pack(bool[] rules)
	{
		int length=rules==null?0:rules.Length;
		byte[] packed=new byte[length];
		for(int i=0;i<length;i++)packed[i]=rules[i]?(byte)1:(byte)0;
		return packed;
	}

	private static void Record(string method,int status,Vector2 position,Vector2 velocity,int width,int height,Vector2 csharp,Vector2 rust,string detail)
	{
		if(_firstMismatch!=null)return;
		_firstMismatch="MISMATCH "+method+" status="+status+" position=("+F(position.X)+","+F(position.Y)+") velocity=("+F(velocity.X)+","+F(velocity.Y)+") size="+width+"x"+height+" csharp=("+F(csharp.X)+","+F(csharp.Y)+") rust=("+F(rust.X)+","+F(rust.Y)+") "+detail;
		Console.Error.WriteLine("[ANY-ADVANCED-COLLISION] "+_firstMismatch);
	}

	public static Vector2 CompareAny(Vector2 position,Vector2 velocity,int width,int height,bool evenActuated,Vector2 csharp)
	{
		if(!TileGridBridge.On)return csharp;
		SolidCollisionBridge.EnsureRules();
		int status=trs_any_collision(position.X,position.Y,velocity.X,velocity.Y,width,height,evenActuated?1:0,Main.maxTilesX,Main.maxTilesY,out float x,out float y);
		Vector2 rust=new Vector2(x,y);_anyCalls++;
		if(status!=0||rust!=csharp){_anyMismatches++;Record("AnyCollision",status,position,velocity,width,height,csharp,rust,"evenActuated="+evenActuated);}
		return Live&&status==0?rust:csharp;
	}

	public static Vector2 CompareSpecific(Vector2 position,Vector2 velocity,int width,int height,bool[] rules,bool evenActuated,Vector2 csharp)
	{
		if(!TileGridBridge.On)return csharp;
		SolidCollisionBridge.EnsureRules();
		byte[] packed=Pack(rules);int status;float x,y;
		fixed(byte* pointer=packed)status=trs_any_collision_specific(position.X,position.Y,velocity.X,velocity.Y,width,height,pointer,packed.Length,evenActuated?1:0,Main.maxTilesX,Main.maxTilesY,out x,out y);
		Vector2 rust=new Vector2(x,y);_specificCalls++;
		if(status!=0||rust!=csharp){_specificMismatches++;Record("AnyCollisionWithSpecificTiles",status,position,velocity,width,height,csharp,rust,"evenActuated="+evenActuated+" rules="+packed.Length);}
		return Live&&status==0?rust:csharp;
	}

	public static AdvancedProbe ProbeAdvanced(bool[] ignored,Vector2 position,Vector2 velocity,int width,int height,bool fallThrough,bool fall2,int gravDir)
	{
		if(!TileGridBridge.On)return default;
		SolidCollisionBridge.EnsureRules();
		byte[] packed=Pack(ignored);int status;float x,y;int up,down;
		fixed(byte* pointer=packed)status=trs_advanced_tile_collision(pointer,packed.Length,position.X,position.Y,velocity.X,velocity.Y,width,height,fallThrough?1:0,fall2?1:0,gravDir,Main.maxTilesX,Main.maxTilesY,out x,out y,out up,out down);
		return new AdvancedProbe{Enabled=true,Status=status,Result=new Vector2(x,y),Up=up!=0,Down=down!=0};
	}

	public static Vector2 FinishAdvanced(AdvancedProbe probe,Vector2 position,Vector2 velocity,int width,int height,bool fallThrough,bool fall2,int gravDir,Vector2 csharp,bool csharpUp,bool csharpDown)
	{
		if(!probe.Enabled)return csharp;
		_advancedCalls++;
		if(probe.Status!=0||probe.Result!=csharp||probe.Up!=csharpUp||probe.Down!=csharpDown)
		{
			_advancedMismatches++;
			Record("AdvancedTileCollision",probe.Status,position,velocity,width,height,csharp,probe.Result,"flags="+csharpUp+","+csharpDown+"/"+probe.Up+","+probe.Down+" fall="+fallThrough+","+fall2+" grav="+gravDir);
		}
		if(Live&&probe.Status==0){Collision.up=probe.Up;Collision.down=probe.Down;return probe.Result;}
		return csharp;
	}

	public static void Report()
	{
		if(TileGridBridge.On)Console.WriteLine("[ANY-ADVANCED-COLLISION] any="+_anyCalls+"/"+_anyMismatches+" specific="+_specificCalls+"/"+_specificMismatches+" advanced="+_advancedCalls+"/"+_advancedMismatches+(_firstMismatch==null?"":" first=\""+_firstMismatch+"\""));
	}
}
