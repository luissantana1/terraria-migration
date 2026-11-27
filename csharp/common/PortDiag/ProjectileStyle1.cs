using System;
using Microsoft.Xna.Framework;
using ReLogic.Utilities;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Drawing;
using Terraria.Graphics.Shaders;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Style 1's presentations: the visual-only statements of pristine AI_001 for each segment the native state machine
// (rust projectile.rs, ai001_prelude_advance) hands back as a presentation id.
internal static unsafe partial class ProjectileBridge
{
	// Per-slot, per-band memory of the previous presentation: several pristine tests ("first tick", alpha before the
	// decrement) read state the native segment has already advanced, so they are recovered from the last call.
	private struct Style1Mark { internal bool Set;internal int Type,TimeLeft,Alpha; }
	private static readonly Style1Mark[] _style1Marks=new Style1Mark[1001*8];
	private static int _style1Dust634;
	// True on this projectile's first presentation in the band (a new type, or a timeLeft that did not decrease);
	// prevAlpha is the alpha the previous presentation saw (-1 when fresh or untracked).
	private static bool Style1Fresh(Projectile p,int band,out int prevAlpha)
	{
		prevAlpha=-1;if(p.whoAmI<0||p.whoAmI>1000||band<0||band>7)return false;ref Style1Mark m=ref _style1Marks[p.whoAmI*8+band];
		bool fresh=!m.Set||m.Type!=p.type||m.TimeLeft<=p.timeLeft;if(!fresh)prevAlpha=m.Alpha;m.Set=true;m.Type=p.type;m.TimeLeft=p.timeLeft;m.Alpha=p.alpha;return fresh;
	}
	// Alpha before a "alpha-=step, clamp 0" update, from the tracked previous value or estimated from the current one.
	private static int Style1PreAlpha(Projectile p,int prevAlpha,int step)=>prevAlpha>=0?prevAlpha:(p.alpha>0?p.alpha+step:0);

	private static void ExecuteStyle1Presentation(Projectile p,int id,int i1)
	{
		switch(id)
		{
			case 1: {Dust dust=Dust.NewDustPerfect(p.Center,6,Main.rand.NextVector2Circular(3f,3f));dust.noGravity=true;dust.scale=1.3f+Main.rand.NextFloat()*0.4f;dust.velocity+=p.velocity*0.1f;return;} // Phoenix quiver
			case 6010: {Vector3 rgb=PortalHelper.GetPortalColor(p.owner,(int)p.ai[0]).ToVector3();rgb*=0.5f;Lighting.AddLight(p.Center+p.velocity*3f,rgb);return;} // 601 portal light
			case 6011: { // 601 portal opening burst (alpha in (0,15])
				Color color=PortalHelper.GetPortalColor(p.owner,(int)p.ai[0]);color.A=byte.MaxValue;
				for(int i=0;i<4;i++){Dust obj=Main.dust[Dust.NewDust(p.Center,0,0,264)];obj.position=p.Center;obj.velocity=p.velocity*2f+Utils.RandomVector2(Main.rand,-1f,1f);obj.color=color;obj.scale=1.2f;obj.noLight=true;obj.noGravity=true;obj.customData=Main.player[p.owner];}
				if(p.ai[0]!=0f)SoundEngine.PlaySound(SoundID.Item114,p.position);else SoundEngine.PlaySound(SoundID.Item115,p.position);return;}
			case 6012: {Color color2=PortalHelper.GetPortalColor(p.owner,(int)p.ai[0]);color2.A=byte.MaxValue;Dust obj2=Main.dust[Dust.NewDust(p.Center,0,0,263)];obj2.position=p.Center;obj2.velocity=p.velocity/4f;obj2.color=color2;obj2.noGravity=true;obj2.scale=0.6f;return;} // 601 trail
			case 472: { // web trail; i1 = first tick
				int num=Dust.NewDust(p.position,p.width,p.height,30);Main.dust[num].noGravity=true;Main.dust[num].velocity*=0.25f;Main.dust[num].velocity+=p.velocity*0.75f;
				if(i1!=0){SoundEngine.PlaySound(SoundID.Item17,p.position);for(int j=0;j<20;j++){num=Dust.NewDust(p.position,p.width,p.height,30);Main.dust[num].noGravity=true;Main.dust[num].velocity*=0.25f;Main.dust[num].velocity+=p.velocity;Main.dust[num].velocity.X*=1f+(float)Main.rand.Next(-50,51)*0.01f;Main.dust[num].velocity.Y*=1f+(float)Main.rand.Next(-50,51)*0.01f;}}
				return;}
			case 436: if(i1!=0)SoundEngine.PlaySound(SoundID.Item12,p.position);Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.3f,1.1f,0.5f);return; // 436; i1 = sound
			case 4670: SoundEngine.PlaySound(SoundID.Item34,p.position);return; // 467/468 launch sound
			case 467: case 468: Style1HomingBolt(p,id);return; // 467/468 light and fire dusts
			case 6340: { // 634/635 dust type draw (before the localAI[0] draw), launch sound
				_style1Dust634=Utils.SelectRandom<int>(Main.rand,242,73,72,71,255);if(i1==635)_style1Dust634=Utils.SelectRandom<int>(Main.rand,242,59,88);
				if(p.ai[1]==0f)SoundEngine.PlaySound(SoundID.Item34,p.position);return;}
			case 6341: Style1NpcHoming(p,i1);return; // 634/635 light and dusts
		}
		int band=id/10000,t=id%10000;
		if(band<1||band>7||t!=p.type)throw new NotSupportedException("style 1 presentation "+id);
		bool fresh=Style1Fresh(p,band,out int prevAlpha);
		switch(band)
		{
			case 1: Style1Early(p,id,t,fresh,prevAlpha);return;
			case 2: Style1PhaseB(p,id,t,fresh);return;
			case 3: Style1PhaseC(p,id,t,fresh,prevAlpha,i1);return;
			case 4: Style1PhaseD(p,id,t,fresh);return;
			case 5: Style1PhaseE(p,id,t);return;
			case 6: Style1PhaseF(p,id,t);return;
			case 7: if(t==485){int num250=Dust.NewDust(p.position,p.width,p.height,6);Main.dust[num250].noGravity=true;Main.dust[num250].velocity*=0.2f;Main.dust[num250].position=(Main.dust[num250].position+p.Center)/2f;return;}break; // 485 phase G dust
		}
		throw new NotSupportedException("style 1 presentation "+id);
	}

	// 467/468: light, 12-tick ring (native reset localAI[0] to 0), random trail dusts.
	private static void Style1HomingBolt(Projectile p,int type)
	{
		int fire=type==467?6:27;
		if(type==467)Lighting.AddLight(p.Center,1.1f,0.9f,0.4f);else Lighting.AddLight(p.Center,0.2f,0.1f,0.6f);
		if(p.localAI[0]==0f)for(int l=0;l<12;l++)
		{
			Vector2 spinningpoint=Vector2.UnitX*-p.width/2f;spinningpoint+=-Vector2.UnitY.RotatedBy((float)l*MathF.PI/6f)*new Vector2(8f,16f);spinningpoint=spinningpoint.RotatedBy(p.rotation-MathF.PI/2f);
			int num8=Dust.NewDust(p.Center,0,0,fire,0f,0f,160);Main.dust[num8].scale=1.1f;Main.dust[num8].noGravity=true;Main.dust[num8].position=p.Center+spinningpoint;Main.dust[num8].velocity=p.velocity*0.1f;Main.dust[num8].velocity=Vector2.Normalize(p.Center-p.velocity*3f-Main.dust[num8].position)*1.25f;
		}
		if(Main.rand.Next(4)==0){Vector2 vector2=-Vector2.UnitX.RotatedByRandom(0.19634954631328583).RotatedBy(p.velocity.ToRotation());int num9=Dust.NewDust(p.position,p.width,p.height,31,0f,0f,100);Main.dust[num9].velocity*=0.1f;Main.dust[num9].position=p.Center+vector2*p.width/2f;Main.dust[num9].fadeIn=0.9f;}
		if(Main.rand.Next(32)==0){Vector2 vector3=-Vector2.UnitX.RotatedByRandom(0.39269909262657166).RotatedBy(p.velocity.ToRotation());int num10=Dust.NewDust(p.position,p.width,p.height,31,0f,0f,155,default,0.8f);Main.dust[num10].velocity*=0.3f;Main.dust[num10].position=p.Center+vector3*p.width/2f;if(Main.rand.Next(2)==0)Main.dust[num10].fadeIn=1.4f;}
		if(Main.rand.Next(2)==0)for(int n=0;n<2;n++){Vector2 vector4=-Vector2.UnitX.RotatedByRandom(0.7853981852531433).RotatedBy(p.velocity.ToRotation());int num12=Dust.NewDust(p.position,p.width,p.height,fire,0f,0f,0,default,1.2f);Main.dust[num12].velocity*=0.3f;Main.dust[num12].noGravity=true;Main.dust[num12].position=p.Center+vector4*p.width/2f;if(Main.rand.Next(2)==0)Main.dust[num12].fadeIn=1.4f;}
	}

	// 634/635 after the homing state: light, the 48-tick spiral (native reset localAI[0] to 0 on the wrap), trail dusts.
	private static void Style1NpcHoming(Projectile p,int type)
	{
		Vector2 vector9=new Vector2(8f,10f);float num31=1.2f;Vector3 rgb2=new Vector3(0.7f,0.1f,0.5f);int num33=_style1Dust634;int num34=255;
		if(type==635){vector9=new Vector2(10f,20f);num31=1f;num34=88;rgb2=new Vector3(0.4f,0.6f,0.9f);}
		Lighting.AddLight(p.Center,rgb2);
		if(p.localAI[0]!=0f&&p.alpha==0)for(int num41=0;num41<2;num41++)
		{
			Vector2 vector11=-Vector2.UnitY.RotatedBy(p.localAI[0]*(MathF.PI/24f)+(float)num41*MathF.PI)*vector9-p.rotation.ToRotationVector2()*10f;
			int num42=Dust.NewDust(p.Center,0,0,num34,0f,0f,160);Main.dust[num42].scale=num31;Main.dust[num42].noGravity=true;Main.dust[num42].position=p.Center+vector11+p.velocity*2f;Main.dust[num42].velocity=Vector2.Normalize(p.Center+p.velocity*2f*8f-Main.dust[num42].position)*2f+p.velocity*2f;
		}
		if(Main.rand.Next(12)==0){Vector2 vector12=-Vector2.UnitX.RotatedByRandom(0.19634954631328583).RotatedBy(p.velocity.ToRotation());int num44=Dust.NewDust(p.position,p.width,p.height,31,0f,0f,100);Main.dust[num44].velocity*=0.1f;Main.dust[num44].position=p.Center+vector12*p.width/2f+p.velocity*2f;Main.dust[num44].fadeIn=0.9f;}
		if(Main.rand.Next(64)==0){Vector2 vector13=-Vector2.UnitX.RotatedByRandom(0.39269909262657166).RotatedBy(p.velocity.ToRotation());int num46=Dust.NewDust(p.position,p.width,p.height,31,0f,0f,155,default,0.8f);Main.dust[num46].velocity*=0.3f;Main.dust[num46].position=p.Center+vector13*p.width/2f;if(Main.rand.Next(2)==0)Main.dust[num46].fadeIn=1.4f;}
		if(Main.rand.Next(4)==0)for(int num47=0;num47<2;num47++){Vector2 vector14=-Vector2.UnitX.RotatedByRandom(0.7853981852531433).RotatedBy(p.velocity.ToRotation());int num48=Dust.NewDust(p.position,p.width,p.height,num33,0f,0f,0,default,1.2f);Main.dust[num48].velocity*=0.3f;Main.dust[num48].noGravity=true;Main.dust[num48].position=p.Center+vector14*p.width/2f;if(Main.rand.Next(2)==0)Main.dust[num48].fadeIn=1.4f;}
		if(Main.rand.Next(12)==0&&type==634){Vector2 vector15=-Vector2.UnitX.RotatedByRandom(0.19634954631328583).RotatedBy(p.velocity.ToRotation());int num49=Dust.NewDust(p.position,p.width,p.height,num34,0f,0f,100);Main.dust[num49].velocity*=0.3f;Main.dust[num49].position=p.Center+vector15*p.width/2f;Main.dust[num49].fadeIn=0.9f;Main.dust[num49].noGravity=true;}
		if(Main.rand.Next(3)==0&&type==635){Vector2 vector16=-Vector2.UnitX.RotatedByRandom(0.19634954631328583).RotatedBy(p.velocity.ToRotation());int num50=Dust.NewDust(p.position,p.width,p.height,num34,0f,0f,100);Main.dust[num50].velocity*=0.3f;Main.dust[num50].position=p.Center+vector16*p.width/2f;Main.dust[num50].fadeIn=1.2f;Main.dust[num50].scale=1.5f;Main.dust[num50].noGravity=true;}
	}

	// 10000+type: after ai001_early_state (pristine 459..176 block).
	private static void Style1Early(Projectile p,int id,int t,bool fresh,int prevAlpha)
	{
		switch(t)
		{
			case 459: { // scale-dependent sparkle
				Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.4f,0.85f,0.9f);int num51=(double)p.scale<0.85?(Main.rand.Next(3)==0?1:0):1;
				for(int i=0;i<num51;i++){int num53=Dust.NewDust(p.position,p.width,p.height,226,p.velocity.X);Main.dust[num53].position-=Vector2.One*3f;Main.dust[num53].scale=0.5f;Main.dust[num53].noGravity=true;Main.dust[num53].velocity=p.velocity/3f;Main.dust[num53].alpha=255-(int)(255f*p.scale);}
				return;}
			case 709: Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.4f,0.85f,0.9f);if(p.ai[1]==1f)SoundEngine.PlayTrackedSound(SoundID.DD2_SkyDragonsFuryShot,p.Center);return; // ai[1] was 0 before the increment
			case 442: // native wrapped localAI[0] to 0 on the ring tick
				if(p.alpha!=0)return;Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.3f,0.45f,0.8f);
				if(p.localAI[0]==0f)for(int i=0;i<8;i++){Vector2 spinningpoint3=Vector2.UnitX*-8f;spinningpoint3+=-Vector2.UnitY.RotatedBy((float)i*MathF.PI/4f)*new Vector2(2f,4f);spinningpoint3=spinningpoint3.RotatedBy(p.rotation-MathF.PI/2f);int num55=Dust.NewDust(p.Center,0,0,135);Main.dust[num55].scale=1.5f;Main.dust[num55].noGravity=true;Main.dust[num55].position=p.Center+spinningpoint3;Main.dust[num55].velocity=p.velocity*0.66f;}
				return;
			case 440: case 449: case 606:
				if(t==440)Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.25f,0.4f,0.7f);if(t==449)Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.7f,0.65f,0.3f);if(t==606)Lighting.AddLight(p.Center,0.7f,0.3f,0.3f);
				if(t==606&&p.ai[1]==0f&&p.localAI[0]==5f)for(int i=0;i<4;i++){int num59=Dust.NewDust(p.Center-p.velocity/2f,0,0,182,0f,0f,100,default,1.4f);Main.dust[num59].velocity*=0.2f;Main.dust[num59].velocity+=p.velocity/10f;Main.dust[num59].noGravity=true;}
				return;
			case 438: Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.4f,0.1f,0.2f);return;
			case 593:
				Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.4f,0.1f,0.3f);
				if(Main.rand.Next(2)==0){Vector2 vector17=Vector2.UnitY.RotatedByRandom(6.2831854820251465);Dust obj3=Main.dust[Dust.NewDust(p.Center-vector17*8f,0,0,240)];obj3.noGravity=true;obj3.position=p.Center-vector17*8f*p.scale;obj3.velocity=vector17.RotatedBy(-1.5707963705062866)*2f;obj3.velocity=Vector2.Zero;obj3.scale=0.5f+Main.rand.NextFloat();obj3.fadeIn=0.5f;}
				return;
			case 592: Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.15f,0.15f,0.4f);return;
			case 462: {int num60=Dust.NewDust(p.Center,0,0,229,0f,0f,100);Main.dust[num60].noLight=true;Main.dust[num60].noGravity=true;Main.dust[num60].velocity=p.velocity;Main.dust[num60].position-=Vector2.One*4f;Main.dust[num60].scale=0.8f;return;}
			case 437: // first tick: sound (ai[1]==0) and burst (localAI[0]==0)
				if(fresh){SoundEngine.PlaySound(SoundID.Item12,p.position);for(int i=0;i<4;i++){int num62=Dust.NewDust(p.position,p.width,p.height,226,p.velocity.X);Main.dust[num62].position=Vector2.Lerp(Main.dust[num62].position,p.Center,0.25f);Main.dust[num62].scale=0.5f;Main.dust[num62].noGravity=true;Main.dust[num62].velocity/=2f;Main.dust[num62].velocity+=p.velocity*0.66f;}}
				if(p.ai[0]<16f)for(int i=0;i<2;i++){int num64=Dust.NewDust(p.position,p.width,p.height,226,p.velocity.X);Main.dust[num64].position=p.position+new Vector2(((p.direction==1)?1:0)*p.width,2+(p.height-4)*i);Main.dust[num64].scale=0.3f;Main.dust[num64].noGravity=true;Main.dust[num64].velocity=Vector2.Zero;}
				return;
			case 435: if(fresh)SoundEngine.PlaySound(SoundID.Item12,p.position);Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.3f,0.8f,1.1f);return;
			case 682:
				if(fresh){SoundEngine.PlaySound(SoundID.DD2_LightningBugZap,p.position);for(int i=0;i<8;i++){Dust dust2=Dust.NewDustDirect(p.position,p.width,p.height,272);dust2.velocity*=1f;dust2.velocity+=p.velocity*0.65f;dust2.scale=0.6f;dust2.fadeIn=0.8f;dust2.noGravity=true;dust2.noLight=true;dust2.position+=dust2.velocity*3f;}}
				Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.5f,0.2f,1.1f);return;
			case 684: {Vector2 spinningpoint4=Utils.RandomVector2(Main.rand,-0.5f,0.5f)*new Vector2(20f,80f);spinningpoint4=spinningpoint4.RotatedBy(p.velocity.ToRotation());Dust dust3=Dust.NewDustDirect(p.Center,0,0,60);dust3.alpha=127;dust3.fadeIn=1.5f;dust3.scale=1.3f;dust3.velocity*=0.3f;dust3.position=p.Center+spinningpoint4;dust3.noGravity=true;dust3.noLight=true;dust3.color=new Color(255,255,255,0);Lighting.AddLight(p.Center,1.1f,0.3f,0.4f);return;}
			case 408: case 275: case 276: return; // no visuals in this segment
			case 225: if(Main.rand.Next(2)==0){int num68=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,40);Main.dust[num68].noGravity=true;Main.dust[num68].scale=1.3f;Main.dust[num68].velocity*=0.5f;}return;
			case 282: {int num67=Dust.NewDust(p.position,p.width,p.height,171,0f,0f,100);Main.dust[num67].scale=(float)Main.rand.Next(1,10)*0.1f;Main.dust[num67].noGravity=true;Main.dust[num67].fadeIn=1.5f;Main.dust[num67].velocity*=0.25f;Main.dust[num67].velocity+=p.velocity*0.25f;return;}
			case 174:
				if(Style1PreAlpha(p,prevAlpha,50)==0){int num69=Dust.NewDust(p.oldPosition-p.velocity*3f,p.width,p.height,76,0f,0f,50);Main.dust[num69].noGravity=true;Main.dust[num69].noLight=true;Main.dust[num69].velocity*=0.5f;}
				if(fresh)SoundEngine.PlaySound(SoundID.Item17,p.position);return;
			case 605: case 920: case 921: case 926: case 937:
				if(t!=920&&t!=921&&Style1PreAlpha(p,prevAlpha,50)==0&&Main.rand.Next(3)==0)
				{
					int num70=4;Color newColor=new Color(78,136,255,150);float num71=1.2f;bool noGravity=true;int num72=0;
					if(t==921){num70=243;newColor=default;}
					if(t==926){num70=4;newColor=NPC.AI_121_QueenSlime_GetDustColor();newColor.A=150;num71=1.2f;num72=8;noGravity=Main.rand.Next(2)==0;}
					if(t==937){num70=4;newColor=NPC.AI_121_QueenSlime_GetDustColor();newColor.A=150;}
					int num73=Dust.NewDust(p.position-new Vector2(num72,num72)+p.velocity,p.width+num72*2,p.height+num72*2,num70,0f,0f,50,newColor,num71);Main.dust[num73].velocity*=0.3f;Main.dust[num73].velocity+=p.velocity*0.3f;Main.dust[num73].noGravity=noGravity;
				}
				if(t!=937&&fresh){if(t==926)SoundEngine.PlaySound(SoundID.Item155,p.position);else SoundEngine.PlaySound(SoundID.Item154,p.position);}
				return;
			case 176:
				if(Style1PreAlpha(p,prevAlpha,50)==0){int num74=Dust.NewDust(p.oldPosition,p.width,p.height,22,0f,0f,100,default,0.5f);Main.dust[num74].noGravity=true;Main.dust[num74].noLight=true;Main.dust[num74].velocity*=0.15f;Main.dust[num74].fadeIn=0.8f;}
				if(fresh)SoundEngine.PlaySound(SoundID.Item17,p.position);return;
		}
		throw new NotSupportedException("style 1 presentation "+id);
	}

	// 20000+type: after ai001_phase_b_state (the launch-sound chain and the 41..91 trails); 20710 after the native rand(4).
	private static void Style1PhaseB(Projectile p,int id,int t,bool fresh)
	{
		switch(t)
		{
			case 350: case 325: {
				Lighting.AddLight((int)p.Center.X/16,(int)p.Center.Y/16,0.9f,0.6f,0.2f);
				if(p.alpha==0)
				{
					int num75=2;
					if(Main.rand.Next(3)!=0){int num76=Dust.NewDust(new Vector2(p.Center.X-(float)num75,p.Center.Y-(float)num75-2f)-p.velocity*0.5f,num75*2,num75*2,6,0f,0f,100);Main.dust[num76].scale*=(t==350?1.3f:1.2f)+(float)Main.rand.Next(10)*0.05f;Main.dust[num76].velocity*=0.2f;Main.dust[num76].noGravity=true;Main.dust[num76].noLight=true;Main.dust[num76].velocity+=p.velocity*0.25f;}
					if(Main.rand.Next(4)==0)
					{
						int num77=Dust.NewDust(new Vector2(p.Center.X-(float)num75,p.Center.Y-(float)num75-2f)-p.velocity*0.5f,num75*2,num75*2,31,0f,0f,100,default,0.5f);
						if(t==350){Main.dust[num77].fadeIn=0.6f+(float)Main.rand.Next(5)*0.1f;Main.dust[num77].velocity*=0.05f;Main.dust[num77].velocity+=p.velocity*0.25f;}
						else{Main.dust[num77].fadeIn=0.5f+(float)Main.rand.Next(5)*0.05f;Main.dust[num77].velocity*=0.05f;}
					}
				}
				if(fresh)SoundEngine.PlaySound(SoundID.Item42,p.position);return;}
			case 1023: { // muzzle smoke (ai[1] was 0)
				Vector2 vector18=Main.player[p.owner].velocity;float num81=Utils.Remap(vector18.Length(),0f,3f,0f,0.5f);Vector2 vector19=p.Center+p.velocity.SafeNormalize(Vector2.Zero)*54f;vector19+=new Vector2(0f,-4f)*Main.player[p.owner].Directions;
				for(int i=0;i<25;i++){Dust dust4=Dust.NewDustDirect(vector19,16,8,31,p.velocity.X,p.velocity.Y,50,default,1f+Main.rand.NextFloat()*0.3f);dust4.position=vector19;dust4.position+=new Vector2(0f,Main.rand.NextFloatDirection()*10f).RotatedBy(p.velocity.ToRotation());dust4.velocity=(p.velocity*(0.2f+num81)).RotatedByRandom(0.19634954631328583)+vector18*0.25f;dust4.velocity*=3f;dust4.velocity*=Main.rand.NextFloat();dust4.fadeIn=0.1f;dust4.position-=dust4.velocity;dust4.noGravity=true;}
				return;}
			case 83: case 259: case 100: SoundEngine.PlaySound(SoundID.Item33,p.position);return;
			case 408: SoundEngine.PlaySound(4,(int)p.position.X,(int)p.position.Y,19);return;
			case 110: case 302: case 593: case 180: SoundEngine.PlaySound(SoundID.Item11,p.position);return;
			case 438: case 592: case 84: case 389: case 257: case 576: SoundEngine.PlaySound(SoundID.Item12,p.position);return;
			case 98: case 1073: case 184: case 980: case 195: case 275: case 276: case 248: SoundEngine.PlaySound(SoundID.Item17,p.position);return;
			case 81: case 82: SoundEngine.PlaySound(SoundID.Item5,p.position);return;
			case 462: {
				if(Main.rand.Next(2)==0)SoundEngine.PlaySound(SoundID.Item124,p.position);else SoundEngine.PlaySound(SoundID.Item125,p.position);
				Vector2 vector20=Vector2.Normalize(p.velocity);int num83=Main.rand.Next(5,10);
				for(int i=0;i<num83;i++){int num85=Dust.NewDust(p.Center,0,0,229,0f,0f,100);Main.dust[num85].velocity.Y--;Main.dust[num85].velocity+=vector20*2f;Main.dust[num85].position-=Vector2.One*4f;Main.dust[num85].noGravity=true;}
				return;}
			case 577: {
				SoundEngine.PlaySound(SoundID.Item36,p.position);
				for(int i=0;i<5;i++){Vector2 center4=p.Center;int num87=(i!=0)?3:0;float num88=(i==0)?(12f+8f*Main.rand.NextFloat()):(12f*Main.rand.NextFloat());Vector2 vector21=p.velocity.SafeNormalize(Vector2.Zero)*num88+Main.rand.NextVector2Circular(1f,1f)*num87;Dust obj4=Main.dust[Dust.NewDust(center4,8,8,229,0f,0f,100,Color.Transparent,1f+Main.rand.NextFloat()*0.5f)];obj4.noGravity=true;obj4.velocity=vector21;obj4.position=center4;}
				return;}
			case 710: { // 20710: the native drew rand(4)==0 and handled wet
				int num89;if(Main.rand.Next(2)==0){num89=Dust.NewDust(p.position,p.width,p.height,31,0f,0f,100,default,1.6f);Main.dust[num89].noGravity=true;}
				num89=Dust.NewDust(p.position,p.width,p.height,6,0f,0f,100,default,1.2f);Main.dust[num89].noGravity=true;Main.dust[num89].velocity*=2f;Main.dust[num89].velocity+=p.velocity;Main.dust[num89].fadeIn=p.ai[1]==-1f?1.5f:1.22f;
				return;}
			case 640:
				if(p.velocity==Vector2.Zero)
				{
					if(Main.rand.Next(p.extraUpdates)==0&&(p.velocity!=Vector2.Zero||Main.rand.Next((p.localAI[1]==2f)?2:6)==0))
					{
						for(int i=0;i<2;i++){float num92=p.rotation+((Main.rand.Next(2)==1)?(-1f):1f)*(MathF.PI/2f);float num93=(float)Main.rand.NextDouble()*0.8f+1f;Vector2 vector22=new Vector2((float)Math.Cos(num92)*num93,(float)Math.Sin(num92)*num93);int num94=Dust.NewDust(p.Center,0,0,229,vector22.X,vector22.Y);Main.dust[num94].noGravity=true;Main.dust[num94].scale=1.2f;}
						if(Main.rand.Next(10)==0){Vector2 vector23=p.velocity.RotatedBy(1.5707963705062866)*((float)Main.rand.NextDouble()-0.5f)*p.width;int num95=Dust.NewDust(p.Center+vector23-Vector2.One*4f,8,8,31,0f,0f,100,default,1.5f);Main.dust[num95].velocity*=0.5f;Main.dust[num95].velocity.Y=0f-Math.Abs(Main.dust[num95].velocity.Y);}
					}
				}
				else{float num96=p.rotation+MathF.PI/2f+((Main.rand.Next(2)==1)?(-1f):1f)*(MathF.PI/2f);float num97=(float)Main.rand.NextDouble()*0.25f+0.25f;Vector2 vector24=new Vector2((float)Math.Cos(num96)*num97,(float)Math.Sin(num96)*num97);int num98=Dust.NewDust(p.position,0,0,229,vector24.X,vector24.Y);Main.dust[num98].noGravity=true;Main.dust[num98].scale=1.2f;}
				return;
			case 41: {int num99=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,31,0f,0f,100,default,1.6f);Main.dust[num99].noGravity=true;num99=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,6,0f,0f,100,default,2f);Main.dust[num99].noGravity=true;return;}
			case 55: {int num100=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,18,0f,0f,0,default,0.9f);Main.dust[num100].noGravity=true;return;}
			case 719:
				if(Main.rand.Next(2)==0)Dust.NewDustDirect(p.position-p.velocity,p.width,p.height,147,0f,0f,0,default,0.9f).noGravity=true;
				if(fresh){for(int i=0;i<20;i++){Dust dust5=Dust.NewDustDirect(p.position-p.velocity,p.width,p.height,147,0f,0f,0,default,1.3f);dust5.noGravity=true;dust5.velocity+=p.velocity*0.75f;}for(int i=0;i<10;i++){Dust dust6=Dust.NewDustDirect(p.position-p.velocity,p.width,p.height,147,0f,0f,0,default,1.3f);dust6.noGravity=true;dust6.velocity*=2f;}}
				return;
			case 763: for(int i=0;i<5;i++){Dust dust7=Dust.NewDustDirect(p.position-p.velocity,p.width,p.height,40,0f,0f,0,default,1.1f);dust7.noGravity=true;dust7.velocity*=1.5f;}return; // first tick only
			case 772: if(Main.rand.Next(7)==0){Dust dust8=Dust.NewDustDirect(p.position-p.velocity,p.width,p.height,Main.rand.NextFromList<int>(86,87,88,89,90,91,138),0f,0f,0,default,0.7f);dust8.noGravity=true;dust8.velocity=p.velocity*0.6f;dust8.fadeIn=0.8f;}return;
			case 374:
				if(fresh)SoundEngine.PlaySound(SoundID.Item17,p.position);
				if(Main.rand.Next(2)==0){int num105=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,18,0f,0f,0,default,0.9f);Main.dust[num105].noGravity=true;Main.dust[num105].velocity*=0.5f;}
				return;
			case 376: // localAI[0] already incremented
				if(p.localAI[0]==1f)SoundEngine.PlaySound(SoundID.Item20,p.position);
				if(p.localAI[0]>3f){int num106=p.localAI[0]>5f?2:1;for(int i=0;i<num106;i++){int num108=Dust.NewDust(new Vector2(p.position.X,p.position.Y+2f),p.width,p.height,6,p.velocity.X*0.2f,p.velocity.Y*0.2f,100,default,2f);Main.dust[num108].noGravity=true;Main.dust[num108].velocity.X*=0.3f;Main.dust[num108].velocity.Y*=0.3f;Main.dust[num108].noLight=true;}}
				return;
			case 91: if(Main.rand.Next(2)==0){int num109=Dust.NewDust(Type:(Main.rand.Next(2)!=0)?58:15,Position:p.position,Width:p.width,Height:p.height,SpeedX:p.velocity.X*0.25f,SpeedY:p.velocity.Y*0.25f,Alpha:150,newColor:default,Scale:0.9f);Main.dust[num109].velocity*=0.25f;}return;
		}
		throw new NotSupportedException("style 1 presentation "+id);
	}

	// 30000+type: after ai001_phase_c_state, plus 660/712 (light, opening flash) and 706 (i1 = first tick).
	private static void Style1PhaseC(Projectile p,int id,int t,bool fresh,int prevAlpha,int i1)
	{
		switch(t)
		{
			case 484: {int num110=Dust.NewDust(p.position,p.width,p.height,78);Main.dust[num110].noGravity=true;Main.dust[num110].velocity*=0.1f;Main.dust[num110].scale=0.75f;Main.dust[num110].position=(Main.dust[num110].position+p.Center)/2f;Main.dust[num110].position+=p.velocity*Main.rand.Next(0,101)*0.01f;return;}
			case 660: // the flash runs on the first AI call (alpha 255 from SetDefaults); 30660 is emitted with and without it
				DelegateMethods.v3_1=new Vector3(0.6f,1f,1f)*0.2f;Utils.PlotTileLine(p.Center,p.Center+p.velocity*10f,8f,DelegateMethods.CastLightOpen);
				if(fresh){SoundEngine.PlaySound(SoundID.Item9,p.Center);float num112=16f;for(int i=0;(float)i<num112;i++){Vector2 spinningpoint5=Vector2.UnitX*0f;spinningpoint5+=-Vector2.UnitY.RotatedBy((float)i*(MathF.PI*2f/num112))*new Vector2(1f,4f);spinningpoint5=spinningpoint5.RotatedBy(p.velocity.ToRotation());int num114=Dust.NewDust(p.Center,0,0,180);Main.dust[num114].scale=1.5f;Main.dust[num114].noGravity=true;Main.dust[num114].position=p.Center+spinningpoint5;Main.dust[num114].velocity=p.velocity*0f+spinningpoint5.SafeNormalize(Vector2.UnitY)*1f;}}
				return;
			case 712:
				DelegateMethods.v3_1=new Vector3(0.4f,0.4f,0.4f)*0.7f;Utils.PlotTileLine(p.Center,p.Center+p.velocity*10f,8f,DelegateMethods.CastLightOpen);
				if(fresh){float num115=4f;for(int i=0;(float)i<num115;i++){Vector2 spinningpoint6=Vector2.UnitX*0f;spinningpoint6+=-Vector2.UnitY.RotatedBy((float)i*(MathF.PI*2f/num115))*new Vector2(1f,4f);spinningpoint6=spinningpoint6.RotatedBy(p.velocity.ToRotation());int num117=Dust.NewDust(p.Center,0,0,15);Main.dust[num117].scale=1.7f;Main.dust[num117].noGravity=true;Main.dust[num117].position=p.Center+spinningpoint6+p.velocity.SafeNormalize(Vector2.Zero)*50f;Main.dust[num117].velocity=Main.dust[num117].velocity*2f+spinningpoint6.SafeNormalize(Vector2.UnitY)*0.3f+p.velocity.SafeNormalize(Vector2.Zero)*3f;Main.dust[num117].velocity*=0.7f;Main.dust[num117].position+=Main.dust[num117].velocity*5f;}}
				return;
			case 661: { // pre-alpha <= 0: sparkle; pre-alpha reaching 0 this tick: ring
				bool ring=p.alpha==0&&prevAlpha>0;
				if(p.alpha==0&&!ring)for(int i=0;i<3;i++){int num119=Dust.NewDust(p.position,p.width,p.height,240);Main.dust[num119].noGravity=true;Main.dust[num119].velocity*=0.3f;Main.dust[num119].noLight=true;}
				if(ring){float num120=16f;for(int i=0;(float)i<num120;i++){Vector2 spinningpoint7=Vector2.UnitX*0f;spinningpoint7+=-Vector2.UnitY.RotatedBy((float)i*(MathF.PI*2f/num120))*new Vector2(1f,4f);spinningpoint7=spinningpoint7.RotatedBy(p.velocity.ToRotation());int num122=Dust.NewDust(p.Center,0,0,62);Main.dust[num122].scale=1.5f;Main.dust[num122].noLight=true;Main.dust[num122].noGravity=true;Main.dust[num122].position=p.Center+spinningpoint7;Main.dust[num122].velocity=Main.dust[num122].velocity*4f+p.velocity*0.3f;}}
				return;}
			case 706: { // runs before the native frame/alpha update; the tracked sound's slot goes to localAI[0]
				if(i1!=0)
				{
					p.localAI[0]=SoundEngine.PlayTrackedSound(SoundID.DD2_PhantomPhoenixShot,p.Center).ToFloat();
					for(int i=0;i<15;i++)if(Main.rand.Next(4)!=0){Dust dust9=Dust.NewDustDirect(p.Center-p.Size/4f,p.width/2,p.height/2,Utils.SelectRandom<int>(Main.rand,6,31,31));dust9.noGravity=true;dust9.velocity*=2.3f;dust9.fadeIn=1.5f;dust9.noLight=true;}
				}
				ActiveSound activeSound=SoundEngine.GetActiveSound(SlotId.FromFloat(p.localAI[0]));if(activeSound!=null)activeSound.Position=p.Center;else p.localAI[0]=SlotId.Invalid.ToFloat();
				if(p.alpha<=0)
				{
					for(int i=0;i<2;i++)if(Main.rand.Next(4)!=0){Dust dust10=Dust.NewDustDirect(p.Center-p.Size/4f,p.width/2,p.height/2,Utils.SelectRandom<int>(Main.rand,6,31,31));dust10.noGravity=true;dust10.velocity*=2.3f;dust10.fadeIn=1.5f;dust10.noLight=true;}
					Vector2 spinningpoint8=new Vector2(0f,(float)Math.Cos((float)p.frameCounter*(MathF.PI*2f)/40f-MathF.PI/2f))*16f;spinningpoint8=spinningpoint8.RotatedBy(p.rotation);Vector2 vector25=p.velocity.SafeNormalize(Vector2.Zero);
					Dust dust11=Dust.NewDustDirect(p.Center-p.Size/4f,p.width/2,p.height/2,6);dust11.noGravity=true;dust11.position=p.Center+spinningpoint8;dust11.velocity*=0f;dust11.fadeIn=1.4f;dust11.scale=1.15f;dust11.noLight=true;dust11.position+=p.velocity*1.2f;dust11.velocity+=vector25*2f;
					Dust dust12=Dust.NewDustDirect(p.Center-p.Size/4f,p.width/2,p.height/2,6);dust12.noGravity=true;dust12.position=p.Center+spinningpoint8;dust12.velocity*=0f;dust12.fadeIn=1.4f;dust12.scale=1.15f;dust12.noLight=true;dust12.position+=p.velocity*0.5f;dust12.position+=p.velocity*1.2f;dust12.velocity+=vector25*2f;
				}
				if(p.alpha>0&&p.alpha-55<0){float num126=16f;for(int i=0;(float)i<num126;i++){Vector2 spinningpoint9=Vector2.UnitX*0f;spinningpoint9+=-Vector2.UnitY.RotatedBy((float)i*(MathF.PI*2f/num126))*new Vector2(1f,4f);spinningpoint9=spinningpoint9.RotatedBy(p.velocity.ToRotation());int num128=Dust.NewDust(p.Center,0,0,6);Main.dust[num128].scale=1.5f;Main.dust[num128].noLight=true;Main.dust[num128].noGravity=true;Main.dust[num128].position=p.Center+spinningpoint9;Main.dust[num128].velocity=Main.dust[num128].velocity*4f+p.velocity*0.3f;}}
				DelegateMethods.v3_1=new Vector3(1f,0.6f,0.2f);Utils.PlotTileLine(p.Center,p.Center+p.velocity*4f,40f,DelegateMethods.CastLightOpen);
				return;}
			case 638: {
				Rectangle hitbox=p.Hitbox;hitbox.Offset((int)p.velocity.X,(int)p.velocity.Y);bool flag2=false;
				for(int i=0;i<Main.maxNPCs;i++){NPC nPC=Main.npc[i];if(nPC.active&&!nPC.dontTakeDamage&&nPC.immune[p.owner]==0&&p.localNPCImmunity[i]==0&&nPC.Hitbox.Intersects(hitbox)&&!nPC.friendly){flag2=true;break;}}
				if(flag2){int num131=Main.rand.Next(15,31);for(int i=0;i<num131;i++){int num133=Dust.NewDust(p.Center,0,0,229,0f,0f,100,default,0.8f);Main.dust[num133].velocity*=1.6f;Main.dust[num133].velocity.Y--;Main.dust[num133].velocity+=p.velocity;Main.dust[num133].noGravity=true;}}
				return;}
			case 1006:
				if(Main.rand.Next(8)==0)
				{
					Vector2 value=p.velocity*1.25f;if(p.wet)value*=0.5f;
					Dust dust13=Dust.NewDustPerfect(p.Center+Main.rand.NextVector2Circular(4f,4f),306,value,0,Main.hslToRgb(Main.rand.NextFloat(),1f,0.5f),1f+Main.rand.NextFloat()*0.4f);dust13.noGravity=true;dust13.fadeIn=dust13.scale+0.05f;
					Dust dust14=Dust.CloneDust(dust13);dust14.color=Color.White;dust14.scale-=0.3f;
				}
				return;
			case 270: // first tick only
				SoundEngine.PlaySound(SoundID.Item8,p.position);
				for(int i=0;i<10;i++){int num137=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,5,p.velocity.X,p.velocity.Y,0,default,2f);Main.dust[num137].noGravity=true;Main.dust[num137].velocity=p.Center-Main.dust[num137].position;Main.dust[num137].velocity.Normalize();Main.dust[num137].velocity*=-5f;Main.dust[num137].velocity+=p.velocity/2f;}
				return;
			case 585: {
				if(fresh){SoundEngine.PlaySound(SoundID.Item8,p.position);for(int i=0;i<3;i++){int num139=Dust.NewDust(p.position,p.width,p.height,27,p.velocity.X,p.velocity.Y,0,default,2f);Main.dust[num139].noGravity=true;Main.dust[num139].velocity=p.Center-Main.dust[num139].position;Main.dust[num139].velocity.Normalize();Main.dust[num139].velocity*=-5f;Main.dust[num139].velocity+=p.velocity/2f;Main.dust[num139].noLight=true;}}
				Vector3 vector27=NPCID.Sets.MagicAuraColor[54].ToVector3();Lighting.AddLight(p.Center,vector27.X,vector27.Y,vector27.Z);
				if(Main.rand.Next(3)==0){int num140=Dust.NewDust(new Vector2(p.position.X+4f,p.position.Y+4f),p.width-8,p.height-8,27,p.velocity.X*0.2f,p.velocity.Y*0.2f,100,default,2f);Main.dust[num140].position-=p.velocity*2f;Main.dust[num140].noLight=true;Main.dust[num140].noGravity=true;Main.dust[num140].velocity.X*=0.3f;Main.dust[num140].velocity.Y*=0.3f;}
				return;}
			case 594: { // ai[1] already incremented
				float ai1=p.ai[1]-1f;int num141=(int)(43f-ai1)/13;if(num141<1)num141=1;int num142=(ai1<20f)?6:31;
				for(int i=0;i<num141;i++){int num144=Dust.NewDust(new Vector2(p.position.X+4f,p.position.Y+4f),p.width-8,p.height-8,num142,p.velocity.X*0.2f,p.velocity.Y*0.2f,0,default,2f);Main.dust[num144].position-=p.velocity*2f;Main.dust[num144].noLight=true;Main.dust[num144].noGravity=true;Main.dust[num144].velocity.X*=0.3f;Main.dust[num144].velocity.Y*=0.3f;if(num142==6)Main.dust[num144].fadeIn=Main.rand.NextFloat()*2f;}
				return;}
			case 622: if(Main.rand.Next(3)!=0){int num146=Dust.NewDust(new Vector2(p.position.X+4f,p.position.Y+4f),p.width-8,p.height-8,229,p.velocity.X*0.2f,p.velocity.Y*0.2f,0,default,1.2f);Main.dust[num146].position-=p.velocity*2f;Main.dust[num146].noLight=true;Main.dust[num146].noGravity=true;Main.dust[num146].velocity.X*=0.3f;Main.dust[num146].velocity.Y*=0.3f;}return;
			case 587: {
				Color newColor2=Main.hslToRgb(p.ai[1],1f,0.5f);newColor2.A=200;
				if(p.localAI[0]==2f){SoundEngine.PlaySound(SoundID.Item5,p.position);for(int i=0;i<4;i++){int num148=Dust.NewDust(p.position,p.width,p.height,76,p.velocity.X,p.velocity.Y,0,newColor2,1.1f);Main.dust[num148].noGravity=true;Main.dust[num148].velocity=p.Center-Main.dust[num148].position;Main.dust[num148].velocity.Normalize();Main.dust[num148].velocity*=-3f;Main.dust[num148].velocity+=p.velocity/2f;}}
				else{int num150=Dust.NewDust(new Vector2(p.position.X+4f,p.position.Y+4f),p.width-8,p.height-8,76,p.velocity.X*0.2f,p.velocity.Y*0.2f,0,newColor2,0.9f);Main.dust[num150].position=p.Center;Main.dust[num150].noGravity=true;Main.dust[num150].velocity=p.velocity*0.5f;}
				return;}
		}
		throw new NotSupportedException("style 1 presentation "+id);
	}

	// 40000+type: after ai001_phase_d_state (348..711 and 299/270/837).
	private static void Style1PhaseD(Projectile p,int id,int t,bool fresh)
	{
		switch(t)
		{
			case 348: SoundEngine.PlaySound(SoundID.Item8,p.position);return; // first tick only
			case 572:
				if(fresh)SoundEngine.PlaySound(SoundID.Item17,p.position);
				for(int i=0;i<2;i++){int num152=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,40,p.velocity.X,p.velocity.Y,100);Main.dust[num152].velocity*=0.5f;Main.dust[num152].velocity+=p.velocity;Main.dust[num152].velocity*=0.5f;Main.dust[num152].noGravity=true;Main.dust[num152].scale=1.2f;Main.dust[num152].position=(p.Center+p.position)/2f;}
				return;
			case 577: Lighting.AddLight(p.Center,0.1f,0.3f,0.4f);return;
			case 576:
				Lighting.AddLight(p.Center,0.4f,0.2f,0.4f);
				for(int i=0;i<5;i++){Dust obj5=Main.dust[Dust.NewDust(p.position,p.width,p.height,242,p.velocity.X,p.velocity.Y,100)];obj5.velocity=Vector2.Zero;obj5.position-=p.velocity/5f*i;obj5.noGravity=true;obj5.scale=0.8f;obj5.noLight=true;}
				return;
			case 581:
				if(fresh)SoundEngine.PlaySound(SoundID.Item17,p.Center);
				for(int i=0;i<2;i++){int num155=Utils.SelectRandom<int>(Main.rand,229,161,161);Dust obj6=Main.dust[Dust.NewDust(p.position,p.width,p.height,num155,p.velocity.X,p.velocity.Y,100)];obj6.velocity=obj6.velocity/4f+p.velocity/2f;obj6.noGravity=true;obj6.scale=1.2f;obj6.position=p.Center;obj6.noLight=true;}
				return;
			case 671:
				if(fresh)for(int i=0;i<8;i++){int num157=Utils.SelectRandom<int>(Main.rand,27,62);Dust obj7=Main.dust[Dust.NewDust(p.position,p.width,p.height,num157,p.velocity.X,p.velocity.Y,100)];obj7.velocity=(Main.rand.NextFloatDirection()*MathF.PI).ToRotationVector2()*2f+p.velocity.SafeNormalize(Vector2.Zero)*3f;obj7.noGravity=true;obj7.scale=1.5f;obj7.fadeIn=1.2f;obj7.position=p.Center;obj7.noLight=true;}
				for(int i=0;i<2;i++){int num159=Utils.SelectRandom<int>(Main.rand,27,27,62);Dust obj8=Main.dust[Dust.NewDust(p.position,p.width,p.height,num159,p.velocity.X,p.velocity.Y,100)];obj8.velocity=obj8.velocity/4f+p.velocity/2f;obj8.noGravity=true;obj8.scale=1.2f;obj8.position=p.Center;obj8.noLight=true;}
				return;
			case 811:
				if(fresh){SoundEngine.PlaySound(SoundID.Item17,p.Center);for(int i=0;i<8;i++){Dust obj9=Main.dust[Dust.NewDust(p.position,p.width,p.height,5,p.velocity.X,p.velocity.Y,100)];obj9.velocity=(Main.rand.NextFloatDirection()*MathF.PI).ToRotationVector2()*2f+p.velocity.SafeNormalize(Vector2.Zero)*3f;obj9.scale=1.5f;obj9.fadeIn=1.7f;obj9.position=p.Center;}}
				for(int i=0;i<2;i++){Dust obj10=Main.dust[Dust.NewDust(p.position,p.width,p.height,5,p.velocity.X,p.velocity.Y,100)];obj10.velocity=obj10.velocity/4f+p.velocity/2f;obj10.scale=1.2f;obj10.position=p.Center+Main.rand.NextFloat()*p.velocity*2f;}
				return;
			case 819:
				if(fresh)for(int i=0;i<8;i++){Dust obj11=Main.dust[Dust.NewDust(p.position,p.width,p.height,5,p.velocity.X,p.velocity.Y,100)];obj11.velocity=(Main.rand.NextFloatDirection()*MathF.PI).ToRotationVector2()*2f+p.velocity.SafeNormalize(Vector2.Zero)*2f;obj11.scale=0.9f;obj11.fadeIn=1.3f;obj11.position=p.Center;}
				for(int i=1;i<6;i++){Dust obj12=Main.dust[Dust.NewDust(p.position,p.width,p.height,5,0f,0f,100)];obj12.velocity=obj12.velocity*0.5f+p.velocity*0.5f;obj12.velocity*=0.25f;obj12.scale=0.9f;obj12.position=p.Center-p.velocity*i/5f;}
				if(Main.rand.Next(2)==0){Dust dust15=Dust.NewDustPerfect(p.Center-p.velocity*3f,267,p.velocity*0.5f,0,Color.Red*(Main.rand.NextFloat()*0.3f+0.1f));dust15.noGravity=true;dust15.scale=0.7f;}
				Lighting.AddLight(p.Center,0.3f,0.05f,0.05f);return;
			case 814:
				if(fresh){SoundEngine.PlaySound(SoundID.Item171,p.Center);for(int i=0;i<8;i++){Dust obj13=Main.dust[Dust.NewDust(p.position,p.width,p.height,5,p.velocity.X,p.velocity.Y,100)];obj13.velocity=(Main.rand.NextFloatDirection()*MathF.PI).ToRotationVector2()*2f+p.velocity.SafeNormalize(Vector2.Zero)*2f;obj13.scale=0.9f;obj13.fadeIn=1.1f;obj13.position=p.Center;}}
				for(int i=0;i<2;i++){Dust obj14=Main.dust[Dust.NewDust(p.position,p.width,p.height,5,p.velocity.X,p.velocity.Y,100)];obj14.velocity=obj14.velocity/4f+p.velocity/2f;obj14.scale=1.2f;obj14.position=p.Center+Main.rand.NextFloat()*p.velocity*2f;}
				for(int i=1;i<p.oldPos.Length&&!(p.oldPos[i]==Vector2.Zero);i++)if(Main.rand.Next(3)==0){Dust obj15=Main.dust[Dust.NewDust(p.oldPos[i],p.width,p.height,5,p.velocity.X,p.velocity.Y,100)];obj15.velocity=obj15.velocity/4f+p.velocity/2f;obj15.scale=1.2f;obj15.position=p.oldPos[i]+p.Size/2f+Main.rand.NextFloat()*p.velocity*2f;}
				return;
			case 675: if(fresh)SoundEngine.PlayTrackedSound(SoundID.DD2_DarkMageAttack,p.Center);return;
			case 676:
				if(fresh)SoundEngine.PlaySound(SoundID.Item17,p.Center);
				for(int i=0;i<2;i++)if(Main.rand.Next(5)!=0){int num168=Utils.SelectRandom<int>(Main.rand,4,256);Dust dust16=Main.dust[Dust.NewDust(p.position,p.width,p.height,num168,p.velocity.X,p.velocity.Y,100)];dust16.velocity=dust16.velocity/4f+p.velocity/2f;dust16.scale=0.8f+Main.rand.NextFloat()*0.4f;dust16.position=p.Center;dust16.position+=new Vector2(p.width*2,0f).RotatedBy(MathF.PI*2f*Main.rand.NextFloat())*Main.rand.NextFloat();dust16.noLight=true;if(dust16.type==4)dust16.color=new Color(80,170,40,120);}
				return;
			case 686:
				if(fresh)SoundEngine.PlayTrackedSound(SoundID.DD2_BetsyFireballShot,p.Center);
				if(Main.rand.Next(4)==0){Dust dust17=Dust.NewDustDirect(p.position,p.width,p.height,55,0f,0f,200);dust17.scale*=0.7f;dust17.velocity+=p.velocity*1f;}
				if(Main.rand.Next(3)==0&&p.oldPos[9]!=Vector2.Zero){Dust dust18=Dust.NewDustDirect(p.oldPos[9],p.width,p.height,55,0f,0f,50);dust18.scale*=0.85f;dust18.velocity+=p.velocity*0.85f;dust18.color=Color.Purple;}
				return;
			case 1097:
				if(fresh&&p.ai[1]!=2f){SoundEngine.PlaySound(SoundID.Item20,p.position);SoundEngine.PlayTrackedSound(SoundID.DD2_BetsyFireballShot,p.Center);for(int i=0;i<10;i++){Dust dust19=Dust.NewDustDirect(p.position,p.width,p.height,6,0f,0f,200);dust19.scale*=0.7f;dust19.velocity*=0.5f;dust19.velocity+=p.velocity*Main.rand.NextFloat()*0.6f;dust19.noLightEmittance=true;Dust dust20=Dust.NewDustDirect(p.position,p.width,p.height,6,0f,0f,50);dust20.scale*=1.25f;dust20.velocity+=p.velocity*0.45f*Main.rand.NextFloat();dust20.noLightEmittance=true;}}
				if(Main.rand.Next(4)==0){Dust dust21=Dust.NewDustDirect(p.position,p.width,p.height,6,0f,0f,200);dust21.scale*=1.3f;dust21.velocity+=p.velocity*0.4f;dust21.noLightEmittance=true;}
				if(Main.rand.Next(2)==0){Dust dust22=Dust.NewDustDirect(p.position,p.width,p.height,30,0f,0f,100);dust22.scale*=0.7f;dust22.velocity+=p.velocity*1f;}
				if(Main.rand.Next(3)==0&&p.oldPos[9]!=Vector2.Zero){Dust dust23=Dust.NewDustDirect(p.oldPos[9],p.width,p.height,55,0f,0f,50);dust23.scale*=0.85f;dust23.velocity+=p.velocity*0.85f;dust23.color=new Color(255,60,20);}
				return;
			case 711:
				if(fresh)for(int i=0;i<10;i++){Dust dust24=Dust.NewDustDirect(p.position,p.width,p.height,55,0f,0f,200);dust24.scale*=0.65f;dust24.velocity*=1.5f;dust24.velocity+=p.velocity*0.3f;dust24.fadeIn=0.7f;}
				if(Main.rand.Next(4)==0){Dust dust25=Dust.NewDustDirect(p.position,p.width,p.height,55,0f,0f,200);dust25.scale*=0.7f;dust25.velocity+=p.velocity*1f;}
				if(Main.rand.Next(3)==0&&p.oldPos[9]!=Vector2.Zero){Dust dust26=Dust.NewDustDirect(p.oldPos[9],p.width,p.height,55,0f,0f,50);dust26.scale*=0.85f;dust26.velocity+=p.velocity*0.85f;dust26.color=Color.Purple;}
				return;
			case 299: // localAI[0] already incremented
				if(p.localAI[0]-1f==6f){SoundEngine.PlaySound(SoundID.Item8,p.position);for(int i=0;i<40;i++){int num172=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,181,0f,0f,100);Main.dust[num172].velocity*=3f;Main.dust[num172].velocity+=p.velocity*0.75f;Main.dust[num172].scale*=1.2f;Main.dust[num172].noGravity=true;}}
				if(p.localAI[0]>6f)for(int i=0;i<3;i++){int num174=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,181,p.velocity.X*0.2f,p.velocity.Y*0.2f,100);Main.dust[num174].velocity*=0.6f;Main.dust[num174].scale*=1.4f;Main.dust[num174].noGravity=true;}
				return;
			case 270: for(int i=0;i<2;i++){int num176=Dust.NewDust(new Vector2(p.position.X+4f,p.position.Y+4f),p.width-8,p.height-8,5,p.velocity.X*0.2f,p.velocity.Y*0.2f,100,default,1.5f);Main.dust[num176].position-=p.velocity;Main.dust[num176].noGravity=true;Main.dust[num176].velocity.X*=0.3f;Main.dust[num176].velocity.Y*=0.3f;}return;
			case 837: for(int i=0;i<2;i++){int num178=Dust.NewDust(new Vector2(p.position.X+4f,p.position.Y+4f),p.width-8,p.height-8,6,p.velocity.X*0.2f,p.velocity.Y*0.2f,100,default,2f);Main.dust[num178].position-=p.velocity*2f;Main.dust[num178].noGravity=true;Main.dust[num178].velocity.X*=0.3f;Main.dust[num178].velocity.Y*=0.3f;}return;
		}
		throw new NotSupportedException("style 1 presentation "+id);
	}

	// 50000+type: after ai001_phase_e_state (259..312 block).
	private static void Style1PhaseE(Projectile p,int id,int t)
	{
		switch(t)
		{
			case 265: {int num179=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,163,p.velocity.X,p.velocity.Y,100,default,1.2f);Main.dust[num179].noGravity=true;Main.dust[num179].velocity*=0.3f;Main.dust[num179].velocity-=p.velocity*0.4f;return;}
			case 355: {int num180=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,205,p.velocity.X,p.velocity.Y,100,default,1.2f);Main.dust[num180].noGravity=true;Main.dust[num180].velocity*=0.3f;Main.dust[num180].velocity-=p.velocity*0.4f;return;}
			case 981: if(Main.rand.Next(6)==0){int num181=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,279,p.velocity.X,p.velocity.Y,100,default,1.2f);Main.dust[num181].noLightEmittance=true;Main.dust[num181].noGravity=true;Main.dust[num181].velocity*=0.2f;}return;
			case 357: case 207: { // alpha before the -25 (approximated as 0 when it is now 0); 207 is only sent when it was < 170
				int alpha=p.alpha>0?p.alpha+25:0;if(t==357&&alpha>=170)return;
				for(int i=0;i<10;i++){float x=p.position.X-p.velocity.X/10f*(float)i;float y=p.position.Y-p.velocity.Y/10f*(float)i;int num183=Dust.NewDust(new Vector2(x,y),1,1,t==357?206:75);Main.dust[num183].alpha=alpha;Main.dust[num183].position.X=x;Main.dust[num183].position.Y=y;Main.dust[num183].velocity*=0f;Main.dust[num183].noGravity=true;}
				return;}
			case 962: // first tick only
				for(int i=0;i<5;i++){Dust dust27=Dust.NewDustPerfect(p.Center+Main.rand.NextVector2Circular(24f,24f),16,p.velocity*MathHelper.Lerp(0.2f,0.7f,Main.rand.NextFloat()));dust27.velocity+=Main.rand.NextVector2Circular(0.5f,0.5f);dust27.scale=0.8f+Main.rand.NextFloat()*0.5f;}
				for(int i=0;i<5;i++){Dust dust28=Dust.NewDustPerfect(p.Center+Main.rand.NextVector2Circular(24f,24f),16,Main.rand.NextVector2Circular(2f,2f)+p.velocity*MathHelper.Lerp(0.2f,0.5f,Main.rand.NextFloat()));dust28.velocity+=Main.rand.NextVector2Circular(0.5f,0.5f);dust28.scale=0.8f+Main.rand.NextFloat()*0.5f;dust28.fadeIn=1f;}
				return;
			case 337: if(Main.rand.Next(2)==0){int num207=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,197);Main.dust[num207].velocity*=0.5f;Main.dust[num207].noGravity=true;}return;
			case 645: { // position/size here may already be the 140x140 explosion box
				bool flag6=WorldGen.SolidTile(Framing.GetTileSafely((int)p.position.X/16,(int)p.position.Y/16));
				Dust dust29=Main.dust[Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,229)];dust29.position=p.Center;dust29.velocity=Vector2.Zero;dust29.noGravity=true;if(flag6)dust29.noLight=true;
				return;}
			case 424: case 425: case 426: {
				Vector2 vector29=p.Center+Vector2.Normalize(p.velocity)*10f;
				Dust obj16=Main.dust[Dust.NewDust(p.position,p.width,p.height,6)];obj16.position=vector29;obj16.velocity=p.velocity.RotatedBy(1.5707963705062866)*0.33f+p.velocity/4f;obj16.position+=p.velocity.RotatedBy(1.5707963705062866);obj16.fadeIn=0.5f;obj16.noGravity=true;
				Dust obj17=Main.dust[Dust.NewDust(p.position,p.width,p.height,6)];obj17.position=vector29;obj17.velocity=p.velocity.RotatedBy(-1.5707963705062866)*0.33f+p.velocity/4f;obj17.position+=p.velocity.RotatedBy(-1.5707963705062866);obj17.fadeIn=0.5f;obj17.noGravity=true;
				int num213=Dust.NewDust(new Vector2(p.position.X,p.position.Y),p.width,p.height,6);Main.dust[num213].velocity*=0.5f;Main.dust[num213].scale*=1.3f;Main.dust[num213].fadeIn=1f;Main.dust[num213].noGravity=true;
				return;}
			case 345: SoundEngine.PlaySound(SoundID.Item1,p.position);return; // first tick only
			case 312: Lighting.AddLight(p.Center,0.6f,0.4f,0.3f);return;
		}
		throw new NotSupportedException("style 1 presentation "+id);
	}

	// 60000+type: after ai001_phase_f_state (gravity block).
	private static void Style1PhaseF(Projectile p,int id,int t)
	{
		switch(t)
		{
			case 120: {int num221=Dust.NewDust(new Vector2(p.position.X-p.velocity.X,p.position.Y-p.velocity.Y),p.width,p.height,67,p.velocity.X,p.velocity.Y,100,default,1.2f);Main.dust[num221].noGravity=true;Main.dust[num221].velocity*=0.3f;return;}
			case 495: {int num249=Dust.NewDust(new Vector2(p.position.X-p.velocity.X,p.position.Y-p.velocity.Y),p.width,p.height,27,p.velocity.X,p.velocity.Y,100,default,1.2f);Main.dust[num249].noGravity=true;Main.dust[num249].velocity*=0.3f;return;}
			case 498: SoundEngine.PlaySound(SoundID.Item17,p.position);return; // first tick only
			case 616: { // sent when alpha was < 170
				float num228=3f;for(int i=0;(float)i<num228;i++){int num230=Dust.NewDust(p.position,1,1,229);Main.dust[num230].position=p.Center-p.velocity/num228*i;Main.dust[num230].velocity*=0f;Main.dust[num230].noGravity=true;Main.dust[num230].alpha=200;Main.dust[num230].scale=0.5f;}
				return;}
		}
		throw new NotSupportedException("style 1 presentation "+id);
	}
}
