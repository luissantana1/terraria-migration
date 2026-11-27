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

// Style 26 segment D2: host commands and presentations (ranges in the contract at ai26_advance, projectile.rs).
internal static unsafe partial class ProjectileBridge
{
	private static bool ExecuteStyle26D2Command(Projectile p,ref NativeProjectileKillCommand command,ref NativeProjectileSchedulerHostResult result)
	{
		if(command.Kind!=3)return false;
		switch(command.Ints[0])
		{
		// flag8 (1094/1113) attack: the fire dust at the mouth.
		case 840:
		{
			Dust dust5=Dust.NewDustDirect(p.Bottom+new Vector2(-2-p.spriteDirection*16,-8f),4,4,6,p.spriteDirection*2,-0.25f);
			dust5.noGravity=true;dust5.scale=1.4f;dust5.velocity*=4f;
			return true;
		}
		// 268's hop: four dusts at the feet.
		case 841:
			for(int num216=0;num216<4;num216++)
			{
				int num217=Dust.NewDust(new Vector2(p.position.X,p.position.Y+(float)p.height-2f),p.width,4,5);
				Main.dust[num217].velocity+=p.velocity;Main.dust[num217].velocity*=0.4f;
			}
			return true;
		// 269's walking dust.
		case 842:
		{
			int num218=Dust.NewDust(new Vector2(p.position.X,p.position.Y+(float)p.height-2f),p.width,6,76);
			Main.dust[num218].noGravity=true;Main.dust[num218].velocity*=0.3f;Main.dust[num218].noLight=true;
			return true;
		}
		}
		return false;
	}
}
