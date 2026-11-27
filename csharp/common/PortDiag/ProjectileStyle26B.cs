using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Drawing;
using Terraria.Graphics.Shaders;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Style 26 segment B: host commands and presentations (ranges in the contract at ai26_advance, projectile.rs).
// No host commands (140-149 unused). Presentations 740-753 (pristine 61364-62582): 740 1027's appear ring, 741 956's fire
// dust, 742 881/934's gore (Ints[1] gore type), 743 854's gore, 744 959/1095/1096's dust, 745 324's light and dust, and the
// fly-back trail 746 899, 747 897, 748 875, 749 860, 750 858, 751 112, 752 854, 753 the generic dust 16.
internal static unsafe partial class ProjectileBridge
{
	private static bool ExecuteStyle26BCommand(Projectile p,ref NativeProjectileKillCommand command,ref NativeProjectileSchedulerHostResult result)
	{
		if(command.Kind!=3)return false;
		int id=command.Ints[0];if(id<740||id>769)return false;
		switch(id)
		{
		case 740:
		{
			int num90=25;float num91=Main.rand.NextFloat()*(MathF.PI*2f);
			for(int i=0;i<num90;i++){bool flag25=i%2==0;float num93=num91+(float)i/(float)num90*(MathF.PI*2f);Vector2 value2=new Vector2(0f,flag25?2f:4f).RotatedBy(num93);Dust dust=Dust.NewDustPerfect(p.Center,282,value2);dust.scale=(flag25?1.3f:1.2f);dust.noGravity=true;}
			break;
		}
		case 741:
		{
			int n=Dust.NewDust(p.position,p.width,p.height,6,p.velocity.X,p.velocity.Y,0,default(Color),1.2f);Main.dust[n].velocity.X+=Main.rand.NextFloat()-0.5f;Main.dust[n].velocity.Y+=(Main.rand.NextFloat()+0.5f)*-1f;if(Main.rand.Next(3)!=0)Main.dust[n].noGravity=true;
			break;
		}
		case 742: Gore.NewGore(new Vector2(p.Center.X,p.position.Y),p.velocity*0.5f,command.Ints[1]);break;
		case 743: Gore.NewGore(new Vector2(p.Center.X,p.position.Y),p.velocity*0.5f,1269);break;
		case 744:
		{
			float num109=Vector2.Dot(p.velocity.SafeNormalize(Vector2.UnitX),new Vector2(0f,-1f));
			if(num109>0f&&Main.rand.NextFloat()<0.3f+num109*0.3f)
			{
				Dust dust2=Dust.NewDustDirect(p.position,p.width,p.height,16,p.velocity.X*0.7f,p.velocity.Y*1.2f,150,default(Color),0.6f);dust2.noGravity=true;dust2.fadeIn=1f;dust2.velocity.X=p.velocity.X*0.3f;
				dust2.position=p.Top+new Vector2(0f,-10f)+new Vector2(Main.rand.NextFloatDirection()*30f,Main.rand.NextFloatDirection()*10f);dust2.velocity*=0.7f;dust2.position+=dust2.velocity*2f;
			}
			break;
		}
		case 745:
		{
			Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.9f,0.6f,0.2f);
			for(int num113=0;num113<2;num113++)
			{
				int num114=4;
				int num115=Dust.NewDust(new Vector2(p.Center.X-(float)num114,p.Center.Y-(float)num114)-p.velocity*0f,num114*2,num114*2,6,0f,0f,100);
				Main.dust[num115].scale*=1.8f+(float)Main.rand.Next(10)*0.1f;Main.dust[num115].velocity*=0.2f;if(num113==1)Main.dust[num115].position-=p.velocity*0.5f;Main.dust[num115].noGravity=true;
				num115=Dust.NewDust(new Vector2(p.Center.X-(float)num114,p.Center.Y-(float)num114)-p.velocity*0f,num114*2,num114*2,31,0f,0f,100,default(Color),0.5f);
				Main.dust[num115].fadeIn=1f+(float)Main.rand.Next(5)*0.1f;Main.dust[num115].velocity*=0.05f;if(num113==1)Main.dust[num115].position-=p.velocity*0.5f;
			}
			break;
		}
		case 746:
		{
			int type=6;if(Main.rand.Next(4)==0)type=31;
			int n=Dust.NewDust(p.Center+new Vector2(-8f,0f)-p.velocity*0.25f,15,15,type,(0f-p.velocity.X)*0.5f,p.velocity.Y*0.5f,0,default(Color),1.3f);
			Main.dust[n].velocity.X=Main.dust[n].velocity.X*0.2f;Main.dust[n].velocity.Y=Main.dust[n].velocity.Y*0.2f-0.2f;Main.dust[n].noGravity=true;
			break;
		}
		case 747:
		{
			int type=6;if(Main.rand.Next(4)==0)type=31;
			int n=Dust.NewDust(p.Center+new Vector2(-8f,-8f)-p.velocity*0.25f,15,15,type,(0f-p.velocity.X)*0.5f,p.velocity.Y*0.5f,0,default(Color),1.3f);
			Main.dust[n].velocity.X=Main.dust[n].velocity.X*0.2f;Main.dust[n].velocity.Y=Main.dust[n].velocity.Y*0.2f-0.2f;Main.dust[n].noGravity=true;
			break;
		}
		case 748:
			if(Main.rand.Next(3)==0)
			{
				Gore.NewGorePerfect(p.Center+new Vector2(-10f+(float)Main.rand.Next(-20,20)*0.5f,-10f+(float)Main.rand.Next(-20,20)*0.5f),p.velocity*0.1f,1225,0.5f+Main.rand.NextFloat()*1f);
				Vector2 vector12=Main.rand.NextVector2CircularEdge(2f,2f)+p.velocity*-0.5f;vector12*=0.5f;
				int n=Dust.NewDust(p.Center-p.velocity*1.5f-new Vector2(7f,7f),15,15,226,vector12.X,vector12.Y,0,default(Color),0.65f);Main.dust[n].noGravity=true;
			}
			break;
		case 749:
		{
			int n=Dust.NewDust(new Vector2(p.position.X+(float)(p.width/2)-4f,p.position.Y+(float)(p.height/2)-4f)+p.velocity,8,8,27,(0f-p.velocity.X)*0.5f,p.velocity.Y*0.5f);
			Main.dust[n].velocity.X=Main.dust[n].velocity.X*0.2f;Main.dust[n].velocity.Y=Main.dust[n].velocity.Y*0.2f-0.2f;
			Main.dust[n].velocity+=new Vector2((float)Main.rand.Next(-10,10)*0.4f,(float)Main.rand.Next(-10,10)*0.4f)*0.5f;Main.dust[n].noGravity=true;
			break;
		}
		case 750:
		{
			int type=6;if(Main.rand.Next(4)==0)type=31;
			int n=Dust.NewDust(new Vector2(p.position.X+(float)(p.width/2)-4f,p.position.Y+(float)(p.height/2)-4f)-p.velocity,10,10,type,(0f-p.velocity.X)*0.5f,p.velocity.Y*0.5f,0,default(Color),1.3f);
			Main.dust[n].velocity.X=Main.dust[n].velocity.X*0.2f;Main.dust[n].velocity.Y=Main.dust[n].velocity.Y*0.2f-0.2f;Main.dust[n].noGravity=true;
			break;
		}
		case 751:
		{
			int type=6;if(Main.rand.Next(4)==0)type=31;
			int n=Dust.NewDust(p.Center+new Vector2(12*p.spriteDirection,4f).RotatedBy(p.rotation)+new Vector2(-5f,-5f),10,10,type,(0f-p.velocity.X)*0.5f,p.velocity.Y*0.5f,0,default(Color),1.3f);
			Main.dust[n].velocity.X=Main.dust[n].velocity.X*0.2f;Main.dust[n].velocity.Y=Main.dust[n].velocity.Y*0.2f-0.2f;Main.dust[n].noGravity=true;
			break;
		}
		case 752:
			if(Main.rand.Next(6)==0)
			{
				Vector2 vector13=p.Center/16f;int i2=(int)vector13.X;int num126=(int)vector13.Y;Tile tileSafely=Framing.GetTileSafely(i2,num126+1);
				if(!WorldGen.SolidTile(tileSafely)&&tileSafely.liquid==0)
				{
					Gore gore=Gore.NewGorePerfect(p.Center+new Vector2((float)Main.rand.Next(-30,30)*0.5f,(float)Main.rand.Next(-30,30)*0.5f),p.velocity*-0.2f,910);gore.Frame.CurrentColumn=0;gore.timeLeft=1;
				}
			}
			break;
		case 753:
		{
			int n=Dust.NewDust(new Vector2(p.position.X+(float)(p.width/2)-4f,p.position.Y+(float)(p.height/2)-4f)-p.velocity,8,8,16,(0f-p.velocity.X)*0.5f,p.velocity.Y*0.5f,50,default(Color),1.7f);
			Main.dust[n].velocity.X=Main.dust[n].velocity.X*0.2f;Main.dust[n].velocity.Y=Main.dust[n].velocity.Y*0.2f;Main.dust[n].noGravity=true;
			break;
		}
		}
		return true;
	}
}
