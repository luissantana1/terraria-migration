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

// Style 26 segment A: host commands and presentations (ranges in the contract at ai26_advance, projectile.rs).
// Host commands: 130 the Pal held block (1094/1113 with ai[0] >= 1000, pristine 60032-60119), 131 the owner's miscCounter
// (IntValue), 132 the owner's control bits (IntValue: 1 left, 2 right, 4 down, 8 up, 16 mount.Active && CanFly).
// Presentations: 710 the flying pets' 12-dust teleport burst (Ints[1] dust type), 711 type 211's two shader dusts.
internal static unsafe partial class ProjectileBridge
{
	private static bool ExecuteStyle26ACommand(Projectile p,ref NativeProjectileKillCommand command,ref NativeProjectileSchedulerHostResult result)
	{
		if(command.Kind==3)
		{
			int id=command.Ints[0];
			if(id==710)
			{
				int dustType=command.Ints[1];
				for(int j=0;j<12;j++){float speedX=1f-Main.rand.NextFloat()*2f;float speedY=1f-Main.rand.NextFloat()*2f;int d=Dust.NewDust(p.position,p.width,p.height,dustType,speedX,speedY);Main.dust[d].noLightEmittance=true;Main.dust[d].noGravity=true;}
				return true;
			}
			if(id==711)
			{
				for(int m=0;m<2;m++){int d=Dust.NewDust(new Vector2(p.position.X+3f,p.position.Y+4f),14,14,156);Main.dust[d].velocity*=0.2f;Main.dust[d].noGravity=true;Main.dust[d].scale=1.25f;Main.dust[d].shader=GameShaders.Armor.GetSecondaryShader(Main.player[p.owner].cLight,Main.player[p.owner]);}
				return true;
			}
			return false;
		}
		if(command.Kind==130){Style26APalHeld(p);Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;}
		if(command.Kind==131){result.IntValue=Main.player[p.owner].miscCounter;Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;}
		if(command.Kind==132)
		{
			Player o=Main.player[p.owner];int bits=0;
			if(o.controlLeft)bits|=1;if(o.controlRight)bits|=2;if(o.controlDown)bits|=4;if(o.controlUp)bits|=8;if(o.mount.Active&&o.mount.CanFly(o))bits|=16;
			result.IntValue=bits;Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		return false;
	}

	// Pristine 60032-60119 verbatim (the caller already checked flag8 and ai[0] >= 1000; the tick ends after it).
	private static void Style26APalHeld(Projectile p)
	{
		Player player2=Main.player[p.owner];
		p.localAI[0]=0f;
		float num10=0f;
		if(p.spriteDirection==-1)num10=MathF.PI;
		int num11=4;
		if(p.ai[0]==1000f&&Main.myPlayer==p.owner&&player2.channel&&!player2.noItems&&!player2.CCed)
		{
			float num12=player2.inventory[player2.selectedItem].shootSpeed*p.scale;
			Vector2 vector=player2.RotatedRelativePoint(player2.MountedCenter);
			Vector2 value=Main.screenPosition+new Vector2(Main.mouseX,Main.mouseY)-vector;
			if(player2.gravDir==-1f)value.Y=(float)(Main.screenHeight-Main.mouseY)+Main.screenPosition.Y-vector.Y;
			Vector2 vector2=Vector2.Normalize(value);
			if(float.IsNaN(vector2.X)||float.IsNaN(vector2.Y))vector2=-Vector2.UnitY;
			vector2*=num12;
			if(vector2.X!=p.velocity.X||vector2.Y!=p.velocity.Y)p.netUpdate=true;
			p.velocity=vector2;
		}
		p.direction=(p.spriteDirection=((p.velocity.X>0f)?1:(-1)));
		if(p.velocity.X==0f)p.direction=(p.spriteDirection=player2.direction);
		player2.heldProj=p.type;
		p.drawLayer=7;
		p.position=player2.RotatedRelativePoint(player2.MountedCenter)-p.Size/2f;
		p.rotation=p.velocity.ToRotation()+num10+MathF.PI;
		p.spriteDirection=-p.direction;
		p.timeLeft=2;
		float num13=0f;
		player2.ChangeDir(p.direction);
		player2.heldProj=p.whoAmI;
		if(player2.channel)player2.SetDummyItemTime(2);
		player2.itemRotation=MathHelper.WrapAngle((float)Math.Atan2(p.velocity.Y*(float)p.direction,p.velocity.X*(float)p.direction)+num13);
		if(p.ai[0]==1000f&&Main.myPlayer==p.owner&&player2.channel&&!player2.noItems&&!player2.CCed)
		{
			int num14=1106;int num15=p.damage;float num16=5f;float num17=0f;int num18=1;
			if(p.type==1113){num16=10.5f;num18=1;num17=-2f;num15=p.damage;}
			for(int i=0;i<num18;i++)
			{
				Vector2 center=p.Center;
				Vector2 vector3=Vector2.Normalize(p.velocity)*(num16+(float)i*num17);
				if(float.IsNaN(vector3.X)||float.IsNaN(vector3.Y))vector3=-Vector2.UnitY;
				int num19=Projectile.NewProjectile(p.GetProjectileSource_FromThis(),center.X,center.Y,vector3.X,vector3.Y,num14,num15,p.knockBack,p.owner);
				Main.projectile[num19].idStaticNPCHitCooldown=10;
			}
		}
		if(++p.ai[0]>=(float)(1000+num11))
		{
			bool flag14=(((player2.HeldItem.type==5664&&p.type==1094)||(player2.HeldItem.type==6149&&p.type==1113))&&player2.channel)||Main.myPlayer!=p.owner;
			p.ai[0]=(flag14?1000:0);
			p.localAI[0]=30f;
			if(p.ai[0]==0f)p.drawLayer=0;
			p.netUpdate=true;
		}
	}
}
