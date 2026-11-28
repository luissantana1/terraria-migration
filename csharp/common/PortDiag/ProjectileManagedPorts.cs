using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;
using Terraria.GameContent;
using Terraria.GameContent.Drawing;
using Terraria.DataStructures;

namespace Terraria.PortDiag;

// P27-010 (rust/crates/terraria_rs/src/projectile/managed_ports.rs): the projectile gameplay decisions plan 53 listed as
// still managed now run in the native pumps. What stays here is host work in the order Rust issues it:
//  - 430: a spawn with every NewProjectile argument (Ints type, damage, owner, timeLeft (-1 keeps it), netUpdate; Floats
//    position, velocity, knockback, ai[0], ai[1], ai[2]).
//  - 431: 653's scream cooldown (Projectile._CompanionCubeScreamCooldown is private static state): the per-tick decrement
//    and, when Rust's lava counter is full (Ints[1]), the cooldown reset with the Next(10) scream sound. Rust issues the Kill.
//  - 432 the owner's CheckMana (pay), 433 Medusa's 536 child (a strike with Damage() or a plain spawn), 434 the axe fairy's
//    KillTile_DropItems, 435 the Digtoise's section/loaded check and petting, 436 one Digtoise PickTile cell, 437 (damage
//    pump) the peer table for the flail sibling check, 438 the pirate pals' intention guesser, 439 the carried turret's
//    reposition, 440 the rainbow boulder's smart bounce, 441-443 the spray contact's buffs, light toggles and torch restyle; presentations 1251 the axe fairy's tile shake, 1252 644's blast,
//    1253 the pirate pal's hit particle, 1254 the carried turret's first collision, 1255/1256 the rainbow boulder's light
//    and particle, 1257/1258 the tentacle's search and eye dusts.
//  - Packed for the AI context: NPC.chaseable (RawChaseable) and NPC.immortal; tile flags 16 IsShakeable, 32 tileSpelunker.
//  - ManagedPortsInput: Mp* input fields (style 100's GetSlowMagicScalar, style 67's ownedProjectileCounts[831], style 204's noBuilding, GameUpdateCount % 60 and
//    best pickaxe power).
//  - presentation 1250: style 169's recoil sound and two dusts (Rust draws the circular-edge kick afterwards).
internal static unsafe partial class ProjectileBridge
{
	private static NativeProjectileAiContextPeer[] _damagePeers;

	// The owner facts the ported styles read (appended to the context input).
	private static NativeProjectileAiContextInput ManagedPortsInput(Projectile projectile,NativeProjectileAiContextInput input)
	{
		Player owner=AiOwner(projectile);if(owner==null)return input;
		if(projectile.aiStyle==100)input.MpSlowMagicScalar=owner.GetSlowMagicScalar();
		if(projectile.aiStyle==67)input.MpOwned831=owner.ownedProjectileCounts[831];
		if(projectile.aiStyle==204){input.MpOwnerNoBuilding=B(owner.noBuilding);input.MpUpdateMod60=(int)(Main.GameUpdateCount%60UL);Item pick=owner.GetBestPickaxe();input.MpBestPick=pick==null?0:pick.pick;}
		return input;
	}

	// Host 437 (damage pump): the peer table for the flail sibling check.
	private static void PackDamagePeers()
	{
		if(_damagePeers==null)_damagePeers=new NativeProjectileAiContextPeer[Main.maxProjectiles];
		for(int i=0;i<_damagePeers.Length;i++){Projectile peer=Main.projectile[i];_damagePeers[i]=peer==null?default:new NativeProjectileAiContextPeer{Active=B(peer.active),Index=i,Owner=peer.owner,Type=peer.type,TimeLeft=peer.timeLeft,PositionX=peer.position.X,PositionY=peer.position.Y,VelocityX=peer.velocity.X,VelocityY=peer.velocity.Y,Width=peer.width,Height=peer.height,Direction=peer.direction,AiStyle=peer.aiStyle,Ai0=peer.ai[0],LocalAi0=peer.localAI[0],Ai1=peer.ai[1]};}
		fixed(NativeProjectileAiContextPeer* p=_damagePeers)if(trs_projectile_set_damage_peers(p,_damagePeers.Length)!=0)throw new InvalidOperationException("P27 damage peers rejected");
	}
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_set_damage_peers(NativeProjectileAiContextPeer* peers,int count);

	private static readonly System.Reflection.FieldInfo MiningPointsField=typeof(Projectile).GetField("_miningHelperPointsToSkip",System.Reflection.BindingFlags.NonPublic|System.Reflection.BindingFlags.Static);

	// AI_197_HandleTileCollision without its ai[0]/netUpdate writes (Rust makes them).
	private static void ExecuteTurretCollisionPresentation(Projectile p)
	{
		Collision.HitTiles(p.position,p.velocity+p.velocity.SafeNormalize(Vector2.Zero)*8f,p.width,p.height);SoundEngine.PlaySound(0,(int)p.position.X,(int)p.position.Y);
		if(p.type!=1025)return;
		SoundEngine.PlaySound(SoundID.Item167,p.position);Vector2 at=p.position+new Vector2(0f,-22f);
		for(int i=0;i<30;i++){int n=Dust.NewDust(at,p.width,28,2,p.velocity.X,p.velocity.Y,0,default(Color),1.4f+(float)Main.rand.Next(-20,40)*0.01f);Main.dust[n].alpha=50;Main.dust[n].fadeIn=0.5f;if(i%3!=0)Main.dust[n].noGravity=true;else Main.dust[n].scale*=0.75f;Main.dust[n].velocity=Main.rand.NextVector2Circular(5f,5f)+new Vector2(0f,-2f);}
		int spread=20;Vector2 top=p.Top-Vector2.UnitY*62f;Vector2 left=new Vector2(-spread,6f),right=new Vector2(spread,6f);
		for(int j=0;j<3;j++)
		{
			int kind=1128;Vector2 v=top;switch(j){case 0:kind=1143;v+=left;break;case 1:kind=1137;break;case 2:kind=1128;v+=right;break;}
			Gore g=Gore.NewGorePerfect(v,Main.rand.NextVector2Circular(2f,2f),kind+Main.rand.Next(3));g.velocity.Y-=Main.rand.NextFloat();g.velocity*=2f;
			Gore g2=Gore.NewGorePerfect(v+new Vector2(-4+Main.rand.Next(5),-4+Main.rand.Next(5)),Main.rand.NextVector2Circular(2f,2f),kind+Main.rand.Next(3));g2.velocity.Y-=Main.rand.NextFloat();g2.velocity*=2f;
			Gore g3=Gore.NewGorePerfect(v+new Vector2(-4+Main.rand.Next(5),-4+Main.rand.Next(5)+10),Main.rand.NextVector2Circular(2f,2f),1146);g3.velocity.Y-=Main.rand.NextFloat();g3.velocity*=0.5f;
		}
	}

	private static bool ExecuteManagedPortCommand(Projectile projectile,ref NativeProjectileKillCommand command,ref NativeProjectileSchedulerHostResult result)
	{
		switch(command.Kind)
		{
		case 430:
		{
			int n=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),command.Floats[0],command.Floats[1],command.Floats[2],command.Floats[3],command.Ints[0],command.Ints[1],command.Floats[4],command.Ints[2],command.Floats[5],command.Floats[6],command.Floats[7]);
			if(command.Ints[3]>=0)Main.projectile[n].timeLeft=command.Ints[3];if(command.Ints[4]!=0)Main.projectile[n].netUpdate=true;result.IntValue=n;return true;
		}
		case 431:
		{
			float[] cool=(float[])Ai67CubeCooldownField.GetValue(null);int o=command.Ints[0];
			if(o>=0&&o<255){cool[o]--;if(cool[o]<0f)cool[o]=0f;if(command.Ints[1]!=0&&cool[o]==0f){cool[o]=3600f;SoundEngine.PlaySound((Main.rand.Next(10)==0)?SoundID.NPCDeath61:SoundID.NPCDeath59,projectile.position);}}
			return true;
		}
		case 432: result.BoolValue=B(Main.player[projectile.owner].CheckMana(Main.player[projectile.owner].inventory[Main.player[projectile.owner].selectedItem].mana,pay:true));return true;
		case 433:
		{
			Vector2 position=new Vector2(command.Floats[0],command.Floats[1]);
			int n=Projectile.NewProjectile(projectile.GetProjectileSource_FromThis(),position.X,position.Y,command.Floats[2],command.Floats[3],536,0,0f,projectile.owner,projectile.key);
			if(command.Ints[0]>=0){NPC npc=Main.npc[command.Ints[0]];Projectile child=Main.projectile[n];child.Center=npc.Center;child.damage=command.Ints[1];child.Damage();child.damage=0;child.Center=position;}
			return true;
		}
		case 434: WorldGen.KillTile_DropItems(command.Ints[0],command.Ints[1],Main.tile[command.Ints[0],command.Ints[1]]);return true;
		case 435:
		{
			Player owner=Main.player[projectile.owner];int bits=0;Point at=(projectile.Bottom+new Vector2(0f,-15f)).ToTileCoordinates();
			for(int i=-3;i<=-3;i+=6)for(int j=-2;j<=2;j+=4){if(Main.netMode==2)RemoteClient.CheckSection(projectile.owner,new Point(at.X+i,at.Y+j).ToWorldCoordinates(),0);else if(!WorldGen.IsTileLoaded(at.X+i,at.Y+j)){result.IntValue=2;return true;}}
			if(owner.petting.isPetting&&owner.petting.proj==projectile.whoAmI)bits|=4;
			result.IntValue=bits;return true;
		}
		case 436:
		{
			Player owner=Main.player[projectile.owner];int x=command.Ints[0],y=command.Ints[1];owner.PickTile_DetermineDamage(x,y,command.Ints[2],Main.tile[x,y],respectTransformingTiles:false,out var _,out var dmg);
			if(dmg>0)owner.PickTile(x,y,command.Ints[2],command.Ints[3]);result.BoolValue=B(dmg>0);return true;
		}
		case 438:
		{
			Player owner=Main.player[projectile.owner];PlayerIntentionGuesser guesser=owner.IntentionGuesser;int fx=-1,fy=-1,code;
			switch(guesser.Intention)
			{
			case GuessedPlayerIntention.None: code=0;break;
			case GuessedPlayerIntention.HarvestTrees: code=1;guesser.PrepareUsageProxy(owner,10,15,5);SmartCursorHelper.Step_Axe(guesser.UsageProxy,ref fx,ref fy);break;
			case GuessedPlayerIntention.HarvestTreasure: code=2;guesser.PrepareUsageProxy(owner,1,15,15);SmartCursorHelper.Step_Pickaxe_MineSolids(owner,guesser.LastPosition,guesser.LastCenter,guesser.LastWidth,guesser.LastDirection,guesser.UsageProxy,(System.Collections.Generic.List<Point>)MiningPointsField.GetValue(null),ref fx,ref fy);break;
			default: code=3;break;
			}
			result.FloatValue=code;result.IntValue=(fx==-1||fy==-1)?-1:((fx<<16)|(fy&0xffff));result.BoolValue=B(guesser.PlayerActiveActionTimeLeft>0);return true;
		}
		case 439: SentryRepositionMethod.Invoke(projectile,null);projectile.tileCollide=false;Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		case 440: Ai25BounceMethod.Invoke(projectile,null);Pack(projectile,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;return true;
		case 441: if(command.Ints[0]==0)Main.npc[command.Ints[1]].AddBuff(command.Ints[2],command.Ints[3]);else projectile.ApplyBuffTo(Main.player[command.Ints[1]],command.Ints[2],command.Ints[3]);return true;
		case 442: WorldGen.TryToggleLight(command.Ints[0],command.Ints[1],command.Ints[2]!=0,skipWires:false);return true;
		case 443:
		{
			int x=command.Ints[0],y=command.Ints[1];Tile tile=Main.tile[x,y];
			if(TorchID.Sets.IsABiomeTorch[tile.frameY/22]){int torch=4,style=0;Main.player[projectile.owner].BiomeTorchPlaceStyle(ref torch,ref style,useWithoutTorchGodsFavor:true);if(style!=tile.frameY/22){tile.frameY=(short)(style*22);NetMessage.SendTileSquare(-1,x,y);}}
			return true;
		}
		case 3:
			if(command.Ints[0]==1255)
			{
				Projectile p=projectile;Vector3 glow=Main.hslToRgb(Main.GlobalTimeWrappedHourly*120f%300f/300f,1f,0.6f).ToVector3();Vector3 bright=(DelegateMethods.v3_1=glow*1.4f);
				for(int i=0;i<p.oldPos.Length&&!(p.oldPos[i]==Vector2.Zero);i++){float f=(float)i/(float)p.oldPos.Length;int k=1;float fade=Utils.Remap(f,0f,1f,1f,0f);k*=k;DelegateMethods.v3_1=bright*(fade*(float)k);Point at=(p.oldPos[i]+p.Size/2f).ToTileCoordinates();DelegateMethods.CastLightOpen(at.X,at.Y);}
				return true;
			}
			if(command.Ints[0]==1256){Projectile p=projectile;ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,ParticleOrchestraType.ShimmerBlock,new ParticleOrchestraSettings{PositionInWorld=p.Center+Main.rand.NextVector2CircularEdge(p.width/2,p.height/2),MovementVector=p.velocity*0.05f});return true;}
			if(command.Ints[0]==1257){int k=Dust.NewDust(new Vector2(command.Ints[1]*16,command.Ints[2]*16),16,16,204,0f,0f,150,default(Color),0.3f);Main.dust[k].fadeIn=0.75f;Main.dust[k].velocity*=0.1f;return true;}
			if(command.Ints[0]==1258){int k=Dust.NewDust(new Vector2(command.Floats[0],command.Floats[1]),8,8,204,0f,0f,150,default(Color),0.3f);Main.dust[k].fadeIn=0.75f;Main.dust[k].velocity*=0.1f;return true;}
			if(command.Ints[0]==1252){Ai112BlastMethod.Invoke(projectile,null);return true;}
			if(command.Ints[0]==1253){Vector2 at=new Vector2(command.Floats[0],command.Floats[1]);ParticleOrchestrator.BroadcastOrRequestParticleSpawn(ParticleOrchestraType.CattivaHit,new ParticleOrchestraSettings{PositionInWorld=at+Main.rand.NextVector2Circular(4f,4f),MovementVector=Main.rand.NextVector2CircularEdge(4f,4f)});return true;}
			if(command.Ints[0]==1254){ExecuteTurretCollisionPresentation(projectile);return true;}
			if(command.Ints[0]==1251){int x=command.Ints[1],y=command.Ints[2];Tile cache=Main.tile[x,y];WorldGen.KillTile_MakeTileDust(x,y,cache);WorldGen.KillTile_PlaySounds(x,y,fail:true,cache);return true;}
			if(command.Ints[0]==1250)
			{
				SoundEngine.PlaySound(0,(int)projectile.position.X,(int)projectile.position.Y);
				for(int i=0;i<2;i++){Dust dust=Dust.NewDustDirect(projectile.position,projectile.width,projectile.height,15,projectile.oldVelocity.X*0.2f,projectile.oldVelocity.Y*0.2f,0,default(Color),1.4f);if(Main.rand.Next(3)!=0){dust.scale*=1.3f;dust.velocity*=1.1f;}dust.noGravity=true;dust.fadeIn=0f;}
				return true;
			}
			return false;
		}
		return false;
	}
}
