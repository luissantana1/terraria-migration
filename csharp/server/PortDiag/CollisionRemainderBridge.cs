using System;
using System.Collections.Generic;
using System.Globalization;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static unsafe class CollisionRemainderBridge
{
	[StructLayout(LayoutKind.Sequential)] private struct NativeVec2 { public float X,Y; public NativeVec2(Vector2 v){X=v.X;Y=v.Y;} public Vector2 Value=>new Vector2(X,Y); }
	[StructLayout(LayoutKind.Sequential)] private struct NativePoint { public int X,Y; public Point Value=>new Point(X,Y); }
	[StructLayout(LayoutKind.Sequential)] private struct NativeHurt { public int Type,X,Y; }
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_check_line_v_line(NativeVec2 a1,NativeVec2 a2,NativeVec2 b1,NativeVec2 b2,float epsilon,NativeVec2* output,int capacity,out int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_check_aabb_line(NativeVec2 p,NativeVec2 d,NativeVec2 a,NativeVec2 b,out int result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_in_tile_bounds(int x,int y,int lx,int ly,int hx,int hy,out int result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_get_tile_rotation(float x,float y,int maxY,out float result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_get_entity_edge_tiles(float x,float y,int width,int height,int left,int right,int up,int down,NativePoint* output,int capacity,out int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_get_tiles_in(float ax,float ay,float bx,float by,int maxX,int maxY,NativePoint* output,int capacity,out int count);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_expand_vertically(int x,int y,int maxUp,int maxDown,int maxX,int maxY,out int top,out int bottom);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_can_tile_hurt(int type,int good,int starve,int hasPlayer,int fireWalk,out int result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_hurt_tiles(float x,float y,int width,int height,int good,int starve,int hasPlayer,int fireWalk,int maxX,int maxY,out NativeHurt result);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_laser_scan(float x,float y,float dx,float dy,float width,float distance,float* output,int count,int maxX,int maxY);

	private static long _calls,_mismatches; private static string _first;
	public static long Calls=>_calls; public static long Mismatches=>_mismatches;
	private static bool On=>TileGridBridge.On; private static bool Live=>Environment.GetEnvironmentVariable("RUST_LIVE")=="1";
	private static string F(float v)=>v.ToString("R",CultureInfo.InvariantCulture);
	private static void Miss(string method,string detail){_mismatches++;if(_first==null){_first=method+" "+detail;Console.Error.WriteLine("[COLLISION-REMAINDER] MISMATCH "+_first);}}
	private static void Ready(){SolidCollisionBridge.EnsureRules();}

	public static Vector2[] CompareLine(Vector2 a1,Vector2 a2,Vector2 b1,Vector2 b2,Vector2[] csharp)
	{
		if(!On)return csharp;NativeVec2* output=stackalloc NativeVec2[2];int status=trs_check_line_v_line(new NativeVec2(a1),new NativeVec2(a2),new NativeVec2(b1),new NativeVec2(b2),Collision.Epsilon,output,2,out int count);_calls++;
		Vector2[] rust=new Vector2[Math.Max(0,Math.Min(count,2))];for(int i=0;i<rust.Length;i++)rust[i]=output[i].Value;
		if(status!=0||count!=csharp.Length){Miss("CheckLinevLine","status="+status+" count="+csharp.Length+"/"+count);}else for(int i=0;i<count;i++)if(rust[i]!=csharp[i]){Miss("CheckLinevLine","index="+i+" csharp="+csharp[i]+" rust="+rust[i]);break;}
		return Live&&status==0?rust:csharp;
	}
	public static bool CompareAabbLine(Vector2 p,Vector2 d,Vector2 a,Vector2 b,bool csharp,string method){if(!On)return csharp;int status=trs_check_aabb_line(new NativeVec2(p),new NativeVec2(d),new NativeVec2(a),new NativeVec2(b),out int raw);_calls++;bool rust=raw!=0;if(status!=0||rust!=csharp)Miss(method,"status="+status+" csharp="+csharp+" rust="+rust);return Live&&status==0?rust:csharp;}
	public static bool CompareBounds(int x,int y,int lx,int ly,int hx,int hy,bool csharp){if(!On)return csharp;int status=trs_in_tile_bounds(x,y,lx,ly,hx,hy,out int raw);_calls++;bool rust=raw!=0;if(status!=0||rust!=csharp)Miss("InTileBounds","status="+status);return Live&&status==0?rust:csharp;}
	public static float CompareRotation(Vector2 position,float csharp){if(!On)return csharp;Ready();int status=trs_get_tile_rotation(position.X,position.Y,Main.maxTilesY,out float rust);_calls++;if(status!=0||rust!=csharp)Miss("GetTileRotation","status="+status+" position="+position+" csharp="+F(csharp)+" rust="+F(rust));return Live&&status==0?rust:csharp;}
	public static void CompareEdges(List<Point> target,int initialCount,Vector2 position,int width,int height,bool left,bool right,bool up,bool down)
	{
		if(!On)return;int expected=target.Count-initialCount;int cap=Math.Max(expected,1);NativePoint[] buffer=new NativePoint[cap];int status,count;fixed(NativePoint* p=buffer)status=trs_get_entity_edge_tiles(position.X,position.Y,width,height,left?1:0,right?1:0,up?1:0,down?1:0,p,cap,out count);_calls++;
		bool same=status==0&&count==expected;for(int i=0;same&&i<count;i++)same=buffer[i].Value==target[initialCount+i];if(!same)Miss("GetEntityEdgeTiles","status="+status+" count="+expected+"/"+count);
		if(Live&&status==0){target.RemoveRange(initialCount,target.Count-initialCount);for(int i=0;i<count;i++)target.Add(buffer[i].Value);}
	}
	public static List<Point> CompareTilesIn(Vector2 a,Vector2 b,List<Point> csharp)
	{
		if(!On)return csharp;Ready();int cap=Math.Max(csharp.Count,1);NativePoint[] buffer=new NativePoint[cap];int status,count;fixed(NativePoint* p=buffer)status=trs_get_tiles_in(a.X,a.Y,b.X,b.Y,Main.maxTilesX,Main.maxTilesY,p,cap,out count);_calls++;bool same=status==0&&count==csharp.Count;for(int i=0;same&&i<count;i++)same=buffer[i].Value==csharp[i];if(!same)Miss("GetTilesIn","status="+status+" count="+csharp.Count+"/"+count);if(Live&&status==0){var result=new List<Point>(count);for(int i=0;i<count;i++)result.Add(buffer[i].Value);return result;}return csharp;
	}
	public static void CompareExpand(int x,int y,int maxUp,int maxDown,int cTop,int cBottom,out int top,out int bottom){top=cTop;bottom=cBottom;if(!On)return;Ready();int status=trs_expand_vertically(x,y,maxUp,maxDown,Main.maxTilesX,Main.maxTilesY,out int rt,out int rb);_calls++;if(status!=0||rt!=cTop||rb!=cBottom)Miss("ExpandVertically","status="+status+" csharp="+cTop+","+cBottom+" rust="+rt+","+rb);if(Live&&status==0){top=rt;bottom=rb;}}
	public static bool CompareCanHurt(ushort type,int i,int j,Player player,bool csharp){if(!On)return csharp;Ready();int status=trs_can_tile_hurt(type,Main.getGoodWorld?1:0,Main.dontStarveWorld?1:0,player==null?0:1,player!=null&&player.fireWalk?1:0,out int raw);_calls++;bool rust=raw!=0;if(status!=0||rust!=csharp)Miss("CanTileHurt","status="+status+" type="+type+" csharp="+csharp+" rust="+rust);return Live&&status==0?rust:csharp;}
	public static Collision.HurtTile CompareHurt(Vector2 position,int width,int height,Player player,Collision.HurtTile csharp){if(!On)return csharp;Ready();int status=trs_hurt_tiles(position.X,position.Y,width,height,Main.getGoodWorld?1:0,Main.dontStarveWorld?1:0,player==null?0:1,player!=null&&player.fireWalk?1:0,Main.maxTilesX,Main.maxTilesY,out NativeHurt n);_calls++;var rust=new Collision.HurtTile{type=n.Type,x=n.X,y=n.Y};if(status!=0||rust.type!=csharp.type||rust.x!=csharp.x||rust.y!=csharp.y)Miss("HurtTiles","status="+status+" csharp="+csharp.type+","+csharp.x+","+csharp.y+" rust="+rust.type+","+rust.x+","+rust.y);return Live&&status==0?rust:csharp;}
	public static void CompareLaser(Vector2 point,Vector2 direction,float width,float distance,float[] samples,float[] csharp){if(!On){Array.Copy(csharp,samples,csharp.Length);return;}Ready();float[] rust=new float[samples.Length];int status;fixed(float* p=rust)status=trs_laser_scan(point.X,point.Y,direction.X,direction.Y,width,distance,p,rust.Length,Main.maxTilesX,Main.maxTilesY);_calls++;bool same=status==0&&rust.Length==csharp.Length;for(int i=0;same&&i<rust.Length;i++)same=rust[i]==csharp[i];if(!same)Miss("LaserScan","status="+status+" samples="+samples.Length);Array.Copy(Live&&status==0?rust:csharp,samples,samples.Length);}
	public static void Report(){if(On)Console.WriteLine("[COLLISION-REMAINDER] calls="+_calls+" mismatches="+_mismatches+(_first==null?"":" first=\""+_first+"\""));}
}
