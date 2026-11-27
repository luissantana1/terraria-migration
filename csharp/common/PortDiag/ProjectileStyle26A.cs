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
		// 133: the Pal's 1106 shot (the rest of the held block is in Rust), with its idStaticNPCHitCooldown.
		if(command.Kind==133){int n=Projectile.NewProjectile(p.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2]);Main.projectile[n].idStaticNPCHitCooldown=10;Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;}
		if(command.Kind==131){result.IntValue=Main.player[p.owner].miscCounter;Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;}
		if(command.Kind==132)
		{
			Player o=Main.player[p.owner];int bits=0;
			if(o.controlLeft)bits|=1;if(o.controlRight)bits|=2;if(o.controlDown)bits|=4;if(o.controlUp)bits|=8;if(o.mount.Active&&o.mount.CanFly(o))bits|=16;
			result.IntValue=bits;Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		return false;
	}

}
