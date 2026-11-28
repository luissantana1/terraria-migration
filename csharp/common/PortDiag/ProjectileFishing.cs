using System;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.ID;
using Terraria.Localization;

namespace Terraria.PortDiag;

// P27-001..003: Projectile.FishingCheck runs in Rust (rust/crates/terraria_rs/src/projectile/fishing.rs). This file holds
// the managed side: the bobber's fishing inputs (FishInput, filled for style 61 only), the host services 300-302 and the
// presentations 1100-1104, and the PROJECTILE_FISHING_CENSUS arm that proves the native path runs on the dedicated server.
internal static unsafe partial class ProjectileBridge
{
	// fish_bits / fish_zones (keep in step with FB_*/FZ_* in fishing.rs).
	private const uint FbPoleLava=1,FbBaitLava=2,FbAccLava=4,FbCratePotion=8,FbSonar=16,FbHasQuestItem=32,FbAngler=64,FbQuestFinished=128,FbDuke=256,FbChums=512,
		FbNotTheBees=1024,FbBloodMoon=2048,FbHardMode=4096,FbRedSlimeUnlocked=8192,FbDownedBoss3=16384,FbCombatBook=32768,FbOwnerWet=65536;
	private static readonly FieldInfo ChumCountsField=typeof(ChumBucketProjectileHelper).GetField("_chumCountsFromLastFrame",BindingFlags.NonPublic|BindingFlags.Instance);

	// A bobber's owner is Main.player[owner] for every slot, 255 included (the server's own player; AiOwner leaves it out).
	private static Player FishOwner(Projectile projectile)=>projectile!=null&&projectile.owner>=0&&projectile.owner<Main.player.Length?Main.player[projectile.owner]:null;

	private static NativeProjectileAiContextInput FishInput(Projectile projectile,NativeProjectileAiContextInput input)
	{
		if(projectile==null||projectile.aiStyle!=61)return input;
		Player owner=FishOwner(projectile);if(owner==null)return input;
		input.FishOwnerX=owner.position.X;input.FishOwnerY=owner.position.Y;input.FishOwnerW=owner.width;input.FishOwnerH=owner.height;
		input.FishOwnerMountedY=owner.RotatedRelativePoint(owner.MountedCenter).Y;
		PlayerFishingConditions conditions=Ai61Fishing(projectile);input.FishPole=conditions.PoleItemType;input.FishLuck=owner.luck;
		uint bits=0;
		if(conditions.PoleItemType>=0&&conditions.PoleItemType<ItemID.Sets.CanFishInLava.Length&&ItemID.Sets.CanFishInLava[conditions.PoleItemType])bits|=FbPoleLava;
		if(conditions.BaitItemType>=0&&conditions.BaitItemType<ItemID.Sets.IsLavaBait.Length&&ItemID.Sets.IsLavaBait[conditions.BaitItemType])bits|=FbBaitLava;
		if(owner.accLavaFishing)bits|=FbAccLava;if(owner.cratePotion)bits|=FbCratePotion;if(owner.sonarPotion)bits|=FbSonar;if(owner.wet)bits|=FbOwnerWet;
		int quest=Main.anglerQuest>=0&&Main.anglerQuest<Main.anglerQuestItemNetIDs.Length?Main.anglerQuestItemNetIDs[Main.anglerQuest]:0;input.FishQuestItem=quest;
		if(owner.HasItem(quest))bits|=FbHasQuestItem;if(NPC.AnyNPCs(369))bits|=FbAngler;if(Main.anglerQuestFinished)bits|=FbQuestFinished;if(NPC.AnyNPCs(370))bits|=FbDuke;
		if(ChumCountsField!=null&&Main.instance!=null&&ChumCountsField.GetValue(Main.instance.ChumBucketProjectileHelper) is Dictionary<Point,int> chums&&chums.Count>0)bits|=FbChums;
		if(Main.notTheBeesWorld)bits|=FbNotTheBees;if(Main.bloodMoon)bits|=FbBloodMoon;if(Main.hardMode)bits|=FbHardMode;if(NPC.unlockedSlimeRedSpawn)bits|=FbRedSlimeUnlocked;
		if(NPC.downedBoss3)bits|=FbDownedBoss3;if(NPC.combatBookWasUsed)bits|=FbCombatBook;
		input.FishBits=bits;
		uint zones=0;if(owner.ZoneCorrupt)zones|=1;if(owner.ZoneCrimson)zones|=2;if(owner.ZoneJungle)zones|=4;if(owner.ZoneSnow)zones|=8;if(owner.ZoneDungeon)zones|=16;
		if(owner.ZoneDesert)zones|=32;if(owner.ZoneBeach)zones|=64;if(owner.ZoneHallow)zones|=128;if(owner.ZoneGlowshroom)zones|=256;
		input.FishZones=zones;input.FishRockLayer=Main.rockLayer;
		return input;
	}

	private static long _fishChecks,_fishShortWater,_fishTruffle,_fishItemCatches,_fishEnemyCatches,_fishSparkles,_fishFakeFish,_fishAchievements;
	private static readonly SortedDictionary<int,int> _fishCaught=new SortedDictionary<int,int>();

	private static bool ExecuteFishingCommand(Projectile projectile,ref NativeProjectileKillCommand command,ref NativeProjectileSchedulerHostResult result)
	{
		switch(command.Kind)
		{
		// 300: GetChumsInLocation summed over one pond column (x, y .. y + depth - 1).
		case 300:
		{
			int sum=0;ChumBucketProjectileHelper helper=Main.instance.ChumBucketProjectileHelper;
			for(int j=0;j<command.Ints[2];j++)sum+=helper.GetChumsInLocation(new Point(command.Ints[0],command.Ints[1]+j));
			result.IntValue=sum;return true;
		}
		// 301: the owner's displayedFishingInfo.
		case 301:
		{
			Player player=Main.player[command.Ints[0]];
			switch(command.Ints[1])
			{
			case 0:player.displayedFishingInfo=Language.GetTextValue("GameUI.NotEnoughWater");_fishChecks++;_fishShortWater++;break;
			case 1:player.displayedFishingInfo=Language.GetTextValue("GameUI.FishingWarning");_fishChecks++;_fishTruffle++;break;
			case 2:player.displayedFishingInfo=Language.GetTextValue("GameUI.FishingPower",command.Ints[2]);_fishChecks++;break;
			case 3:player.displayedFishingInfo=Language.GetTextValue("GameUI.FullFishingPower",command.Ints[2],0.0-Math.Round(command.Floats[0]*100f));break;
			default:throw new InvalidOperationException("fishing info "+command.Ints[1]);
			}
			return true;
		}
		// 302: the lava-fishing achievement.
		case 302:AchievementsHelper.HandleSpecialEvent(Main.player[command.Ints[0]],19);_fishAchievements++;return true;
		}
		if(command.Kind!=3||command.Ints[0]<1100||command.Ints[0]>1149)return false;
		switch(command.Ints[0])
		{
		// 1100: SpawnFakeFishInWater's lake sparkle in column i (its position and movement draws are presentation-only).
		case 1100:
		{
			int i=command.Ints[1],y=command.Ints[2],num7=command.Ints[3],num3=1;
			Vector2 positionInWorld=new Vector2(i*16+Main.rand.Next(4,13),y*16+Main.rand.Next(num3*16+4,num7*16+16-num3*16-4+1));
			float num8=(float)(y*16)-positionInWorld.Y;num8*=Main.rand.NextFloat();
			ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,ParticleOrchestraType.LakeSparkle,new ParticleOrchestraSettings{PositionInWorld=positionInWorld,MovementVector=new Vector2(0f,num8)});
			_fishSparkles++;return true;
		}
		// 1101: a fake fish (Rust drew its position and picked its item type); the jump decision and its draws stay here.
		case 1101:
		{
			int y=command.Ints[2],minX=command.Ints[3],maxX=command.Ints[4],x=command.Ints[5],itemType=command.Ints[6];
			Vector2 positionInWorld2=new Vector2(command.Floats[0],command.Floats[1]);Vector2 vector=new Point(x,y).ToWorldCoordinates();
			bool flag=Main.rand.Next(4)==0;ParticleOrchestraType particleOrchestraType=ParticleOrchestraType.FakeFish;Vector2 movementVector=vector;
			if(flag)
			{
				int num10=Main.rand.Next(minX,maxX+1);int num11=Main.rand.Next(minX,maxX+1);int num12=Math.Min(num10,num11);int num13=Math.Abs(num10-num11);int num14=6;int num15=0;
				Rectangle r=new Rectangle(num12*16+2,y*16-2,num13*16-4,12);int num16=0;
				while(num16<num14&&!Collision.SolidTiles(r.TopLeft(),r.Width,r.Height)){num16++;r.Y-=16;num15++;}
				int num17=3;
				if(num15>=num17)
				{
					particleOrchestraType=ParticleOrchestraType.FakeFishJump;int num18=Main.rand.Next(1,4);int num19=num17+num18;int num20=Main.rand.Next(16*num19,(num18+num15)*16);
					float atGravity=0.2f;float jumpForce=Utils.GetJumpForce(num20,atGravity);float num21=Utils.GetJumpTimeToApex(num20,atGravity)*2f;
					movementVector=new Vector2((float)((num11-num10)*16)/num21,0f-jumpForce);positionInWorld2=new Vector2(num10*16+4+Main.rand.Next(9),(y+num18)*16+4+Main.rand.Next(9));
				}
			}
			ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,particleOrchestraType,new ParticleOrchestraSettings{PositionInWorld=positionInWorld2,UniqueInfoPiece=itemType,MovementVector=movementVector});
			_fishFakeFish++;return true;
		}
		// 1102: FishingCheck_RollItemDrop's particles for the rolled item (sonar: the fake fish, ping and push; always the magnet).
		case 1102:
		{
			int item=command.Ints[1];
			if(command.Ints[2]!=0)
			{
				ParticleOrchestrator.RequestParticleSpawn(clientOnly:true,ParticleOrchestraType.FakeFish,new ParticleOrchestraSettings{PositionInWorld=projectile.Center+new Vector2(0f,24f)+Main.rand.NextVector2Circular(16f,0f),MovementVector=projectile.Center+new Vector2(0f,24f),UniqueInfoPiece=item},projectile.owner);
				ParticleOrchestrator.PingFakeFish(projectile,item);ParticleOrchestrator.PushAwayFakeFish(projectile,item);
			}
			ParticleOrchestrator.MagnetFakeFish(projectile,item);return true;
		}
		// 1103/1104: SetFishingCheckResults' sonar popups (item, enemy).
		case 1103:
		{
			Item item=new Item();item.SetDefaults(command.Ints[1]);PopupText.AssignAsSonarText(PopupText.NewText(PopupTextContext.SonarAlert,item,projectile.Center,1,noStack:true));
			SoundEngine.PlaySound(SoundID.SonarPotion,projectile.position);CountFishCatch(command.Ints[1]);return true;
		}
		case 1104:
			PopupText.AssignAsSonarText(PopupText.NewText(PopupTextContext.SonarAlert,command.Ints[1],projectile.Center,stay5TimesLonger:false));
			SoundEngine.PlaySound(SoundID.SonarPotion,projectile.position);_fishEnemyCatches++;CountFishCatch(-command.Ints[1]);return true;
		}
		throw new NotSupportedException("P27 fishing presentation "+command.Ints[0]);
	}
	private static void CountFishCatch(int id){if(id>0)_fishItemCatches++;_fishCaught.TryGetValue(id,out int n);_fishCaught[id]=n+1;}

	// PROJECTILE_FISHING_CENSUS=1 (with PROJECTILE_LIVE=1). A dedicated server only fishes for its own player (owner ==
	// Main.myPlayer == 255; pristine AI_061 rolls the bite only for the local player), so the census arms player 255 with a
	// Golden Fishing Rod, Master Bait and a Sonar Potion flag, seals a 31x13 water pond (403 tiles) in stone above the spawn,
	// stands the player over it and casts eight bobbers. They run the real update loop (native style 61 and FishingCheck);
	// bobbers that die are recast every 60 ticks. [PROJECTILE-FISHING-CENSUS] reports the native checks and catches.
	private static readonly List<int> _fishCensusSlots=new List<int>();
	private static int _fishCensusCasts,_fishPondX,_fishPondY;private static bool _fishCensusReady;
	internal static void FishingCensusTick(long tick)
	{
		if(Environment.GetEnvironmentVariable("PROJECTILE_FISHING_CENSUS")!="1"||tick<CensusFirstTick)return;
		Player me=Main.player[Main.myPlayer];
		if(!_fishCensusReady)
		{
			_fishCensusReady=true;_fishPondX=Main.spawnTileX;_fishPondY=Math.Max(60,Main.spawnTileY-40);
			for(int x=_fishPondX-16;x<=_fishPondX+16;x++)for(int y=_fishPondY-6;y<=_fishPondY+13;y++)
			{
				if(x<1||y<1||x>=Main.maxTilesX-1||y>=Main.maxTilesY-1)continue;
				Tile cell=new Tile();bool wall=x==_fishPondX-16||x==_fishPondX+16||y==_fishPondY+13;
				if(wall){cell.active(true);cell.type=1;}else if(y>=_fishPondY){cell.liquid=255;cell.liquidType(0);}
				TileGridBridge.Assign(Main.tile,x,y,cell);TileGridBridge.Resync(Main.tile,x,y);
			}
			me.inventory[me.selectedItem].SetDefaults(2294);me.inventory[54].SetDefaults(2676);me.inventory[54].stack=99;me.sonarPotion=true;
			me.position=new Vector2(_fishPondX*16f-me.width/2f,(_fishPondY-4)*16f);
		}
		bool trace=Environment.GetEnvironmentVariable("PROJECTILE_FISHING_CENSUS_TRACE")=="1";
		if(trace&&tick>=60&&tick<75){Projectile b0=Main.projectile[_fishCensusSlots.Count>0?_fishCensusSlots[0]:0];Console.WriteLine("[FISH-TICK] tick="+tick+" posY="+b0.position.Y.ToString("R")+" vy="+b0.velocity.Y.ToString("R")+" oldPosY="+b0.oldPosition.Y.ToString("R")+" localAI1="+b0.localAI[1]);}
		if((tick-CensusFirstTick)%60!=0)return;
		if(trace){PlayerFishingConditions c=me.GetFishingConditions();Console.WriteLine("[FISH-TRACE] tick="+tick+" level="+c.FinalFishingLevel+" pole="+c.PoleItemType+"/"+c.PolePower+" bait="+c.BaitItemType+"/"+c.BaitPower+" held="+me.inventory[me.selectedItem].type+" dead="+me.dead+" cc="+me.CCed);
			foreach(int s in _fishCensusSlots){Projectile b=Main.projectile[s];Console.WriteLine("[FISH-TRACE]  slot="+s+" active="+b.active+" type="+b.type+" style="+b.aiStyle+" pos="+b.position+" wet="+b.wet+" ai="+b.ai[0]+","+b.ai[1]+" localAI="+b.localAI[0]+","+b.localAI[1]+","+b.localAI[2]+" owner="+b.owner+" vel="+b.velocity+" timeLeft="+b.timeLeft+" lava="+b.lavaWet+" honey="+b.honeyWet);}}
		_fishCensusSlots.RemoveAll(slot=>!Main.projectile[slot].active||!Main.projectile[slot].bobber);
		int shoot=me.inventory[me.selectedItem].shoot;
		for(int k=_fishCensusSlots.Count;k<8;k++)
		{
			float x=(_fishPondX-12+k*3)*16f;float y=(_fishPondY-1)*16f;
			int slot=Projectile.NewProjectile((IEntitySource)null,x,y,0f,0f,shoot,0,0f,Main.myPlayer);
			if(slot>=0&&slot<Main.maxProjectiles&&Main.projectile[slot].active){_fishCensusSlots.Add(slot);_fishCensusCasts++;}
		}
	}
	internal static void ReportFishingCensus()
	{
		if(Environment.GetEnvironmentVariable("PROJECTILE_FISHING_CENSUS")!="1")return;
		List<string> caught=new List<string>();foreach(KeyValuePair<int,int> entry in _fishCaught)caught.Add(entry.Key+"x"+entry.Value);
		Console.WriteLine("[PROJECTILE-FISHING-CENSUS] nativeChecks="+_fishChecks+" notEnoughWater="+_fishShortWater+" truffle="+_fishTruffle+" itemCatches="+_fishItemCatches+" enemyCatches="+_fishEnemyCatches+" sparkles="+_fishSparkles+" fakeFish="+_fishFakeFish+" achievements="+_fishAchievements+" casts="+_fishCensusCasts+" owner="+Main.myPlayer+" netMode="+Main.netMode+" pond="+_fishPondX+","+_fishPondY+" caught="+(caught.Count==0?"none":string.Join(",",caught)));
	}
}
