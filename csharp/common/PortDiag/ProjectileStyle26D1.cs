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

// Style 26 segment D1: host commands and presentations (ranges in the contract at ai26_advance, projectile.rs).
internal static unsafe partial class ProjectileBridge
{
	private static bool ExecuteStyle26D1Command(Projectile p,ref NativeProjectileKillCommand command,ref NativeProjectileSchedulerHostResult result)
	{
		// 160: Chester_IsAnyPlayerTrackingThisProjectile (private in Projectile, inlined).
		if(command.Kind==160)
		{
			bool tracked=false;for(int i=0;i<255;i++){Player player=Main.player[i];if(player.active&&player.piggyBankProjTracker.IsTracking(p)){tracked=true;break;}}
			result.BoolValue=B(tracked);Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		if(command.Kind!=3)return false;
		switch(command.Ints[0])
		{
		// 956's fire dust while fading in (alpha is lowered in Rust; the dust does not read it).
		case 800:
		{
			int d=Dust.NewDust(p.position,p.width,p.height,6,p.velocity.X,p.velocity.Y,0,default(Color),1.2f);
			Main.dust[d].velocity.X+=Main.rand.NextFloat()-0.5f;Main.dust[d].velocity.Y+=(Main.rand.NextFloat()+0.5f)*-1f;
			if(Main.rand.Next(3)!=0)Main.dust[d].noGravity=true;
			return true;
		}
		// 1027's appear ring.
		case 801:
		{
			int n=25;float start=Main.rand.NextFloat()*(MathF.PI*2f);
			for(int i=0;i<n;i++){bool even=i%2==0;float rot=start+(float)i/(float)n*(MathF.PI*2f);Vector2 v=new Vector2(0f,even?2f:4f).RotatedBy(rot);Dust dust=Dust.NewDustPerfect(p.Center,282,v);dust.scale=even?1.3f:1.2f;dust.noGravity=true;}
			return true;
		}
		// 860's idle gores.
		case 802:
			for(int i=0;i<3+Main.rand.Next(3);i++){int g=Gore.NewGore(new Vector2(p.position.X,p.Center.Y-10f),Vector2.Zero,1218);Main.gore[g].velocity=new Vector2((float)Main.rand.Next(1,10)*0.3f*(float)(-p.spriteDirection),0f-(2f+(float)Main.rand.Next(4)*0.3f));}
			return true;
		}
		return false;
	}
}
