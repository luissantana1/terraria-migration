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

// Style 26 segment C: host commands and presentations (ranges in the contract at ai26_advance, projectile.rs).
internal static unsafe partial class ProjectileBridge
{
	private static bool ExecuteStyle26CCommand(Projectile p,ref NativeProjectileKillCommand command,ref NativeProjectileSchedulerHostResult result)
	{
		if(command.Kind==150)
		{
			// The flag10 shot: NewProjectile(..., Main.myPlayer, 0f, num153), then its timeLeft.
			int index=Projectile.NewProjectile(p.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],Main.myPlayer,0f,command.Ints[2]);
			Main.projectile[index].timeLeft=300;
			Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		if(command.Kind==151)
		{
			// flag7's contact push against the owner's other 390-392 (pristine's last branch pushes the peer's Y, kept).
			for(int i=0;i<1000;i++)
			{
				Projectile other=Main.projectile[i];
				if(p.whoAmI!=i&&p.owner==other.owner&&other.type>=390&&other.type<=392&&(other.Center-p.Center).Length()<15f)
				{
					float push=0.5f;Vector2 pv=p.velocity,ov=other.velocity;
					if(p.Center.Y>other.Center.Y){ov.Y-=push;pv.Y+=push;}
					else{ov.Y+=push;pv.Y-=push;}
					if(p.Center.X>other.Center.X){pv.X+=push;ov.X-=push;}
					else{pv.X-=push;ov.Y+=push;}
					p.velocity=pv;other.velocity=ov;
				}
			}
			Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		}
		return false;
	}
}
