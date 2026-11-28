using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent.Golf;
using Terraria.GameContent.Metadata;
using Terraria.ID;

namespace Terraria.PortDiag;

// P27-006: golf in Rust (rust/crates/terraria_rs/src/projectile/golf.rs). GolfHelper.StepGolfBall (BallCollision.Step and
// GolfHelper's ContactListener) runs natively for style 149 in place of command 26, and style 150's swing does its ball
// search, ValidateShot, CalculateShotStrength and HitGolfBall's arithmetic natively in place of command 46. The managed side:
//  - GolfInput: Main.player[255] for a style 150 helper owned by the server's own player (absent from the context's player
//    table) and the one-time import of TileMaterials' golf numbers (trs_projectile_golf_materials).
//  - 330: PutBallInCup's scoring part (owner == myPlayer and LocalGolfState.ShouldScoreHole: the golf state, the score, the
//    chat text and explosion, Wiring.HitSwitch, SendData 59/128); Rust issues the Kill after it.
//  - 331: HitGolfBall's writes on ball Ints[0] (velocity Floats 0-1, timeLeft 18000, ai[1] Floats[2], localAI[1] 1),
//    LocalGolfState.RecordSwing and SendData(27).
//  - presentations 1151 (a collision dust with its NextVector2CircularEdge draw; Floats 0-1 the normal), 1152 (the swing
//    sound at Floats 0-1), 1153 (one ball's dust ring with its NextFloatDirection draw and Item126; Floats 0-1 its Center).
internal static unsafe partial class ProjectileBridge
{
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_golf_materials(float* values,int count);

	private static bool _golfMaterialsReady;
	internal static long _nativeGolfSteps,_nativeGolfDust,_nativeGolfCups,_nativeGolfSwings,_nativeGolfShots;

	private static void EnsureGolfMaterials()
	{
		if(_golfMaterialsReady)return;
		float[] values=new float[TileID.Count*5];
		for(int i=0;i<TileID.Count;i++){TileGolfPhysics g=TileMaterials.GetByTileId((ushort)i).GolfPhysics;values[i*5]=g.DirectImpactDampening;values[i*5+1]=g.SideImpactDampening;values[i*5+2]=g.ClubImpactDampening;values[i*5+3]=g.PassThroughDampening;values[i*5+4]=g.ImpactDampeningResistanceEfficiency;}
		fixed(float* p=values){int status=trs_projectile_golf_materials(p,TileID.Count);if(status!=0)throw new InvalidOperationException("golf materials import failed status="+status);}
		_golfMaterialsReady=true;
	}

	private static NativeProjectileAiContextInput GolfInput(Projectile projectile,NativeProjectileAiContextInput input)
	{
		if(projectile==null||(projectile.aiStyle!=149&&projectile.aiStyle!=150))return input;
		EnsureGolfMaterials();
		if(projectile.aiStyle==149&&projectile.ai[1]!=-1f)_nativeGolfSteps++;
		if(projectile.aiStyle==150&&projectile.owner==255&&Main.player.Length>255&&Main.player[255]!=null)
		{
			Player p=Main.player[255];Item held=p.HeldItem;Vector2 mounted=p.MountedCenter;
			input.GolfOwner=new NativeProjectileAiPlayer{Active=B(p.active),Dead=B(p.dead),Channel=B(p.channel),HeldItemPresent=B(held!=null),CenterX=p.Center.X,CenterY=p.Center.Y,PositionX=p.position.X,PositionY=p.position.Y,OldPositionX=p.oldPosition.X,OldPositionY=p.oldPosition.Y,
				GravDir=p.gravDir,MountedCenterX=mounted.X,MountedCenterY=mounted.Y,VelocityX=p.velocity.X,VelocityY=p.velocity.Y,Width=p.width,Height=p.height,Index=255,Team=p.team,Direction=p.direction,HeldItemType=held==null?0:held.type,HeldItemShoot=held==null?0:held.shoot,HeldItemUseAnimation=held==null?0:held.useAnimation};
		}
		return input;
	}

	private static bool ExecuteGolfCommand(Projectile projectile,ref NativeProjectileKillCommand command,ref NativeProjectileSchedulerHostResult result)
	{
		if(command.Kind==330)
		{
			Vector2 impact=new Vector2(command.Floats[0],command.Floats[1]),normal=new Vector2(command.Floats[2],command.Floats[3]);
			if(projectile.owner==Main.myPlayer&&Main.LocalGolfState.ShouldScoreHole)
			{
				Point hit=(impact-normal*0.5f).ToTileCoordinates();int owner=projectile.owner;int hits=(int)projectile.ai[1];int type=projectile.type;
				if(hits>1)Main.LocalGolfState.SetScoreTime();
				Main.LocalGolfState.RecordBallInfo(projectile);Main.LocalGolfState.LandBall(projectile);int score=Main.LocalGolfState.GetGolfBallScore(projectile);
				if(hits>0)Main.player[owner].AccumulateGolfingScore(score);
				GolfHelper.ContactListener.PutBallInCup_TextAndEffects(hit,owner,hits,type);Main.LocalGolfState.ResetScoreTime();Wiring.HitSwitch(hit.X,hit.Y);
				NetMessage.SendData(59,-1,-1,null,hit.X,hit.Y);if(Main.netMode==1)NetMessage.SendData(128,-1,-1,null,owner,hits,type,0f,hit.X,hit.Y);
			}
			_nativeGolfCups++;return true;
		}
		if(command.Kind==331)
		{
			int j=command.Ints[0];if(j<0||j>=Main.maxProjectiles)throw new InvalidOperationException("golf hit ball "+j);
			Projectile ball=Main.projectile[j];ball.velocity=new Vector2(command.Floats[0],command.Floats[1]);ball.timeLeft=18000;ball.ai[1]=command.Floats[2];ball.localAI[1]=1f;
			Main.LocalGolfState.RecordSwing(ball);NetMessage.SendData(27,-1,-1,null,j);
			if(j<_aiContextPeers.Length){NativeProjectileAiContextPeer peer=_aiContextPeers[j];peer.VelocityX=ball.velocity.X;peer.VelocityY=ball.velocity.Y;peer.TimeLeft=ball.timeLeft;peer.Ai1=ball.ai[1];_aiContextPeers[j]=peer;}
			_nativeGolfShots++;return true;
		}
		if(command.Kind!=3)return false;
		switch(command.Ints[0])
		{
		case 1151:{Dust dust=Dust.NewDustPerfect(projectile.Center,31,new Vector2(command.Floats[0],command.Floats[1]),127);dust.scale=0.7f;dust.fadeIn=1f;dust.velocity=dust.velocity*0.5f+Main.rand.NextVector2CircularEdge(0.5f,0.4f);_nativeGolfDust++;return true;}
		case 1152:SoundEngine.PlaySound(SoundID.Item1,new Vector2(command.Floats[0],command.Floats[1]));_nativeGolfSwings++;return true;
		case 1153:
		{
			Vector2 center=new Vector2(command.Floats[0],command.Floats[1]);float spin=Main.rand.NextFloatDirection();
			for(float k=0f;k<1f;k+=0.1f){Dust dust=Dust.NewDustPerfect(center,31,((float)Math.PI*2f*k+spin).ToRotationVector2()*0.8f,127);dust.fadeIn=0f;if(k%0.2f==0f)dust.velocity*=0.4f;}
			SoundEngine.PlaySound(SoundID.Item126,center);return true;
		}
		}
		return false;
	}

	private static void RepackAiPeers()
	{
		for(int i=0;i<_aiContextPeers.Length;i++){Projectile peer=Main.projectile[i];_aiContextPeers[i]=peer==null?default:new NativeProjectileAiContextPeer{Active=B(peer.active),Index=i,Owner=peer.owner,Type=peer.type,TimeLeft=peer.timeLeft,PositionX=peer.position.X,PositionY=peer.position.Y,VelocityX=peer.velocity.X,VelocityY=peer.velocity.Y,Width=peer.width,Height=peer.height,Direction=peer.direction,AiStyle=peer.aiStyle,Ai0=peer.ai[0],LocalAi0=peer.localAI[0],Ai1=peer.ai[1]};}
	}
}
