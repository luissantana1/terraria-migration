using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

// Style 75 (held weapons, P25-AI-075): the managed services and presentations for ai75_advance (projectile.rs), which
// owns the decisions, timers, aim, shot arithmetic and random-draw order. Host commands: 184 a raw Main.rand.Next()
// (IntValue; Rust turns it into NextDouble), 185 CheckMana(Ints[0], pay) (BoolValue), 186 PickAmmo (Ints[0] projToShoot,
// Floats[0] speed; IntValue/FloatValue/BoolValue the picked projToShoot, speed and canShoot; keeps the weapon damage,
// knockback and ammo source), 187 that damage (IntValue) and knockback (FloatValue), 188 a NewProjectile from the ammo
// source (spawn layout; Ints[3] 1: noDropItem), 189 a NewProjectile from the projectile answering the new key
// (FloatValue), 190 the owner's phantasmTime, 191 the owner's phantomPhoneixCounter (Ints[0]). Presentations: 901 the
// sounds (Ints[1]: 0 Item91, 1 Item132, 2 Item15, 3 Item1 at Center, 4 Item116 at Center, 5 Item36, 6 Item156, 7 Item5),
// 902 439's muzzle dusts, 903 445's beam light, 904 460's charge dusts (Ints[1] num20), 905 460's charged dusts, 906 the
// 595/735 tip light (Floats 0-1), 907 their tip dust (Ints[1] type, Floats 0-1), 908 927's light line, 909 714's
// rainbow dusts (Floats 0-1 the old center, 2-3 the old velocity). None returns the projectile.
internal static unsafe partial class ProjectileBridge
{
	[ThreadStatic] private static IEntitySource _ai75AmmoSource;
	[ThreadStatic] private static int _ai75AmmoDamage;
	[ThreadStatic] private static float _ai75AmmoKnockBack;
	private static bool ExecuteStyle75Command(Projectile p,ref NativeProjectileKillCommand command,ref NativeProjectileSchedulerHostResult result)
	{
		Player player=Main.player[p.owner];
		if(command.Kind==3)
		{
			int id=command.Ints[0];if(id<901||id>909)return false;
			ExecuteStyle75Presentation(p,player,id,ref command);return true;
		}
		switch(command.Kind)
		{
		case 184: result.IntValue=Main.rand.Next();return true;
		case 185: result.BoolValue=B(player.CheckMana(command.Ints[0],pay:true));return true;
		case 186:
		{
			Item item=player.inventory[player.selectedItem];int projToShoot=command.Ints[0];float speed=command.Floats[0];bool canShoot=true;int damage=player.GetWeaponDamage(item);float knockBack=item.knockBack;
			player.PickAmmo(item,ref projToShoot,ref speed,ref canShoot,ref damage,ref knockBack,out int usedAmmoItemId);
			_ai75AmmoSource=player.GetProjectileSource_Item_WithPotentialAmmo(player.HeldItem,usedAmmoItemId);_ai75AmmoKnockBack=player.GetWeaponKnockback(item,knockBack);_ai75AmmoDamage=damage;
			result.IntValue=projToShoot;result.FloatValue=speed;result.BoolValue=B(canShoot);return true;
		}
		case 187: result.IntValue=_ai75AmmoDamage;result.FloatValue=_ai75AmmoKnockBack;return true;
		case 188:
		{
			int n=Projectile.NewProjectile(_ai75AmmoSource??p.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2],command.Floats[5],command.Floats[6]);
			if(command.Ints[3]!=0)Main.projectile[n].noDropItem=true;return true;
		}
		case 189:
		{
			int n=Projectile.NewProjectile(p.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2],command.Floats[5],command.Floats[6]);
			result.FloatValue=Main.projectile[n].key;return true;
		}
		case 190: player.phantasmTime=2;return true;
		case 191: player.phantomPhoneixCounter=command.Ints[0];return true;
		}
		return false;
	}
	private static void ExecuteStyle75Presentation(Projectile p,Player player,int id,ref NativeProjectileKillCommand command)
	{
		Vector2 vector=player.RotatedRelativePoint(player.MountedCenter);
		switch(id)
		{
		case 901:
			switch(command.Ints[1])
			{
			case 0: SoundEngine.PlaySound(SoundID.Item91,p.position);break;
			case 1: SoundEngine.PlaySound(SoundID.Item132,p.position);break;
			case 2: SoundEngine.PlaySound(SoundID.Item15,p.position);break;
			case 3: SoundEngine.PlaySound(SoundID.Item1,p.Center);break;
			case 4: SoundEngine.PlaySound(SoundID.Item116,p.Center);break;
			case 5: SoundEngine.PlaySound(SoundID.Item36,p.position);break;
			case 6: SoundEngine.PlaySound(SoundID.Item156,p.position);break;
			case 7: SoundEngine.PlaySound(SoundID.Item5,p.position);break;
			}
			return;
		case 902:
		{
			Vector2 at=p.Center+(Vector2.UnitX*24f).RotatedBy(p.rotation-MathF.PI/2f);
			for(int i=0;i<2;i++){int d=Dust.NewDust(at-Vector2.One*8f,16,16,135,p.velocity.X/2f,p.velocity.Y/2f,100);Main.dust[d].velocity*=0.66f;Main.dust[d].noGravity=true;Main.dust[d].scale=1.4f;}
			return;
		}
		case 903:
		{
			if(Vector2.Distance(vector,p.Center)<5f)return;
			float num12=p.localAI[0]/60f;if(num12>0.5f)num12=1f-num12;
			Vector3 light=Vector3.Lerp(new Vector3(0f,1f,0.7f),new Vector3(0f,0.7f,1f),1f-num12*2f)*0.5f;
			if(Vector2.Distance(vector,p.Center)>=30f){Vector2 back=p.Center-vector;back.Normalize();back*=Vector2.Distance(vector,p.Center)-30f;DelegateMethods.v3_1=light*0.8f;Utils.PlotTileLine(p.Center-back,p.Center,8f,DelegateMethods.CastLightOpen);}
			Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,light.X,light.Y,light.Z);
			return;
		}
		case 904:
		{
			int num20=command.Ints[1];Vector2 at=p.Center+(Vector2.UnitX*18f).RotatedBy(p.rotation-MathF.PI/2f);
			for(int k=0;k<num20+1;k++)
			{
				float scale=k%2==1?0.65f:0.4f;Vector2 from=at+((float)Main.rand.NextDouble()*(MathF.PI*2f)).ToRotationVector2()*(12f-(float)(num20*2));
				int d=Dust.NewDust(from-Vector2.One*8f,16,16,226,p.velocity.X/2f,p.velocity.Y/2f);Main.dust[d].velocity=Vector2.Normalize(at-from)*1.5f*(10f-(float)num20*2f)/10f;Main.dust[d].noGravity=true;Main.dust[d].scale=scale;Main.dust[d].customData=player;
			}
			return;
		}
		case 905:
		{
			Vector2 at=p.Center+(Vector2.UnitX*14f).RotatedBy(p.rotation-MathF.PI/2f);
			for(int l=0;l<2;l++)
			{
				float scale=l%2==1?0.45f:0.35f;float dir=Main.rand.NextFloatDirection();Vector2 from=at+(p.rotation+dir*(MathF.PI/4f)*0.8f-MathF.PI/2f).ToRotationVector2()*6f;int size=24;
				int d=Dust.NewDust(from-Vector2.One*(size/2),size,size,226,p.velocity.X/2f,p.velocity.Y/2f);Main.dust[d].velocity=(from-at).SafeNormalize(Vector2.Zero)*MathHelper.Lerp(1.5f,9f,Utils.GetLerpValue(1f,0f,Math.Abs(dir),clamped:true));
				Main.dust[d].noGravity=true;Main.dust[d].scale=scale;Main.dust[d].customData=player;Main.dust[d].fadeIn=0.5f;
			}
			return;
		}
		case 906: Lighting.AddLight(new Vector2(command.Floats[0],command.Floats[1]),0.8f,0.8f,0.8f);return;
		case 907:
		{
			int d=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1])-p.Size/2f,p.width,p.height,command.Ints[1],p.velocity.X,p.velocity.Y,100,default(Color),2f);Main.dust[d].noGravity=true;Main.dust[d].position-=p.velocity;
			return;
		}
		case 908: DelegateMethods.v3_1=new Vector3(0.5f,0.5f,0.5f);Utils.PlotTileLine(p.Center-p.velocity,p.Center+p.velocity.SafeNormalize(Vector2.Zero)*80f,16f,DelegateMethods.CastLightOpen);return;
		case 909:
		{
			Vector2 center3=new Vector2(command.Floats[0],command.Floats[1]),v=new Vector2(command.Floats[2],command.Floats[3]);
			Vector2 tip=p.Center+p.velocity.ToRotation().ToRotationVector2()*40f,oldTip=center3+v.ToRotation().ToRotationVector2()*40f;
			Color color=Main.hslToRgb(p.ai[0]/90f%1f,1f,0.5f);color.A=120;int type=267;
			Dust dust=Dust.NewDustPerfect(tip,type,Vector2.Zero);dust.color=color;dust.scale=0.6f;dust.fadeIn=0.9f;dust.noGravity=true;
			Dust dust2=Dust.NewDustPerfect(tip,type,Vector2.Zero);dust2.color=color;dust2.scale=0.6f;dust2.fadeIn=0.7f;dust2.noGravity=true;dust2.velocity=-p.velocity.RotatedBy(2.094395160675049)/10f;
			Dust dust3=Dust.NewDustPerfect(tip,type,Vector2.Zero);dust3.color=color;dust3.scale=0.6f;dust3.fadeIn=0.7f;dust3.noGravity=true;dust3.velocity=-p.velocity.RotatedBy(-2.094395160675049)/10f;
			if(tip!=oldTip)
			{
				foreach(float amount in new[]{0.8f,0.5f,0.2f})
				{
					Dust trail=Dust.NewDustPerfect(Vector2.Lerp(tip,oldTip,amount),type,Vector2.Zero);trail.velocity=(tip-oldTip).SafeNormalize(Vector2.Zero)*2f;trail.color=color;trail.scale=0.6f;trail.fadeIn=0.9f;trail.velocity*=-1f;trail.noGravity=true;
				}
			}
			return;
		}
		}
	}
	// The style 75 context inputs (left zero for other styles): GetSlowMagicScalar, 611's DontHoldItems mount, 445's tile
	// target and range, 633's item damage and magicDamage, the selected item's HasAmmo, 705's counter and Main.mouseY.
	private static NativeProjectileAiContextInput Ai75Input(Projectile projectile,NativeProjectileAiContextInput input)
	{
		if(projectile==null||projectile.aiStyle!=75)return input;
		Player owner=AiOwner(projectile);input.Ai75TileTargetX=Player.tileTargetX;input.Ai75TileTargetY=Player.tileTargetY;input.Ai75TileRangeX=Player.tileRangeX;input.Ai75TileRangeY=Player.tileRangeY;input.Ai75MouseY=Main.mouseY;
		int tx=Player.tileTargetX,ty=Player.tileTargetY;Tile tile=tx>=0&&ty>=0&&tx<Main.tile.GetLength(0)&&ty<Main.tile.GetLength(1)?Main.tile[tx,ty]:null;input.Ai75TileTargetActive=B(tile!=null&&tile.active());
		if(owner==null)return input;
		Item item=owner.inventory[owner.selectedItem];
		input.Ai75SlowMagicScalar=owner.GetSlowMagicScalar();input.Ai75MountBlocks=B(owner.mount.Active&&owner.mount.Type>=0&&MountID.Sets.DontHoldItems[owner.mount.Type]);
		input.Ai75TileBoost=item.tileBoost;input.Ai75ItemDamage=item.damage;input.Ai75MagicDamage=owner.magicDamage;input.Ai75HasAmmo=B(owner.HasAmmo(item,true));input.Ai75PhoenixCounter=owner.phantomPhoneixCounter;
		return input;
	}
}
