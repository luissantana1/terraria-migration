using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent.Achievements;
using Terraria.GameInput;
using Terraria.Graphics.Capture;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 33 unit 13 `use` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u13_use.rs. Presentation and service ids 213000..=213999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
//   213000 presentation  ShieldRaise: the ten parry-ready dusts (pristine 32025)
//   213001 presentation  Magic Mirror dust: i1 = 0 sparkle, 1 the 70 before the recall, 2 the 70 after it
//   213002 presentation  conch dust at Bottom + vector: i1 = 0 Magic Conch (water dust), 1 Demon Conch (35)
//   213003 presentation  Shellphone sparkle (draws Next(4), NextVector2FromRectangle, NextFloat)
//   213004 presentation  Recall / Return potion: i1 = 0 Item3 sound + 10 dusts, 1 HeldItem.UseSound + 70, 2 the 70 after
//   213005 presentation  Genderchange potion dust pair: f0 = progress
//   213006 presentation  PlaySound(item(i1).UseSound, Center, item.useSoundPitch)
//   213100 service       input / UI facts: i1 = mask of bits to evaluate; IntValue = the true ones (bits in u13_use.rs Q_*)
//   213101 service       PlayerInput.TryEndingFastUse()
//   213102 service       ProjectileID.Sets of type i1: IntValue bits 1 IsAWhip, 2 MinionTargetingFeature, 4 LightPet,
//                        8 Main.projPet, 16 TurretFeature; 32 alone when i1 is outside [0, ProjectileID.Count)
//   213103 service       item(i1).TryGetPrefixStatMultipliersForItem(item.prefix, .., out crt, ..): IntValue = crt
//   213104 service       LockOnHelper.SetUP() (i1 = 0) / SetDOWN() (i1 = 1)
//   213105 service       Spawn(PlayerSpawnContext.RecallFromItem)
//   213106 service       Male = !Male
//   213107 service       AchievementsHelper.HandleSpecialEvent(p, i1)
//   213108 service       BoolValue = item(i1).UseSound != null
//   213109 service       Item.GetDrawHitbox(item.type, p) of item(i1) (i1 = -1: lastVisualizedSelectedItem) in Ints[0..4];
//                        then compositeFrontArm.enabled = compositeBackArm.enabled = false
//   213110 service       ItemCheck_ApplyUseStyle (i1 = 1) / ItemCheck_ApplyHoldStyle (i1 = 0) (f0, lastVisualizedSelectedItem,
//                        Rectangle(i2, i3, i4, i5)) through the hooked method
//   213111 service       BoolValue = an active projectile of p is a bobber
//   213112 service       Foxsparks: Main.projectile[i1] ai/localAI reset, netUpdate, sound when soundDelay <= -320
//   213113 service       _channelShotCache: Ints[0] type, Ints[1] index; i1 >= 0: Main.projectile[i1] Ints[2] type,
//                        Ints[3] aiStyle, Ints[4] whoAmI, Floats[0] ai[0]
//   213114 service       _channelShotCache = { ProjectileTypeExpected = i1, ProjectileIndexExpected = i2 }
//   213115 service       item(i1).ChangeItemType(i2)
//   213116 service       Main.mouseRightRelease = false
//   213117 service       Main.cameraX = Main.cameraX + f0 - (float)i1
//   213118 service       compositeBackArm.rotation *= -1f; compositeFrontArm.rotation *= -1f
//   213119 service       mount.UseAbility(p, Vector2.Zero, toggleOn: true)
internal static unsafe partial class PlayerBridge
{
	private const int U13ShieldDust = 213000, U13MirrorDust = 213001, U13ConchDust = 213002, U13ShellphoneDust = 213003, U13RecallFx = 213004,
		U13GenderDust = 213005, U13UseSound = 213006;
	private const int U13Query = 213100, U13FastUseEnd = 213101, U13ProjSets = 213102, U13PrefixCrit = 213103, U13LockOn = 213104,
		U13SpawnRecall = 213105, U13MaleToggle = 213106, U13Achievement = 213107, U13HasUseSound = 213108, U13DrawHitbox = 213109,
		U13StyleLastVisualized = 213110, U13AnyBobber = 213111, U13Foxsparks = 213112, U13ChannelRead = 213113, U13ChannelWrite = 213114,
		U13ChangeItemType = 213115, U13MouseRightReleaseOff = 213116, U13CameraX = 213117, U13FlipArms = 213118, U13MountUseAbility = 213119;
	private static FieldInfo _u13ChannelCache, _u13ChannelType, _u13ChannelIndex;
	private static MethodInfo _u13UseStyle, _u13HoldStyle;

	static partial void PresentationUnit13(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U13ShieldDust:
				for (int i = 0; i < 10; i++)
				{
					int num = Dust.NewDust(p.Center + new Vector2(p.direction * 6 + ((p.direction == -1) ? (-10) : 0), -14f), 10, 16, 45, 0f, 0f, 255, new Color(255, 100, 0, 127), (float)Main.rand.Next(10, 16) * 0.1f);
					Main.dust[num].noLight = true;
					Main.dust[num].noGravity = true;
					Main.dust[num].velocity *= 0.5f;
				}
				handled = true;
				return;
			case U13MirrorDust:
				switch (c.Ints[1])
				{
					case 0:
						Dust.NewDust(p.position, p.width, p.height, 15, 0f, 0f, 150, default, 1.1f);
						break;
					case 1:
						for (int m = 0; m < 70; m++) Dust.NewDust(p.position, p.width, p.height, 15, p.velocity.X * 0.5f, p.velocity.Y * 0.5f, 150, default, 1.5f);
						break;
					case 2:
						for (int n = 0; n < 70; n++) Dust.NewDust(p.position, p.width, p.height, 15, 0f, 0f, 150, default, 1.5f);
						break;
					default:
						return;
				}
				handled = true;
				return;
			case U13ConchDust:
			{
				Vector2 vector = Vector2.UnitY.RotatedBy((float)p.itemAnimation * (MathF.PI * 2f) / 30f) * new Vector2(15f, 0f);
				Dust dust = Dust.NewDustPerfect(p.Bottom + vector, c.Ints[1] == 0 ? Dust.dustWater() : 35);
				dust.velocity.Y *= 0f;
				dust.velocity.Y -= 4.5f;
				dust.velocity.X *= 1.5f;
				dust.scale = 0.8f;
				dust.alpha = 130;
				dust.noGravity = true;
				dust.fadeIn = 1.1f;
				handled = true;
				return;
			}
			case U13ShellphoneDust:
			{
				int num5 = Main.rand.Next(4);
				Color color = Color.Green;
				switch (num5)
				{
					case 0:
					case 1:
						color = new Color(100, 255, 100);
						break;
					case 2:
						color = Color.Yellow;
						break;
					case 3:
						color = Color.White;
						break;
				}
				Dust dust3 = Dust.NewDustPerfect(Main.rand.NextVector2FromRectangle(p.Hitbox), 267);
				dust3.noGravity = true;
				dust3.color = color;
				dust3.velocity *= 2f;
				dust3.scale = 0.8f + Main.rand.NextFloat() * 0.6f;
				handled = true;
				return;
			}
			case U13RecallFx:
				switch (c.Ints[1])
				{
					case 0:
						SoundEngine.PlaySound(SoundID.Item3, p.position);
						for (int k = 0; k < 10; k++) Main.dust[Dust.NewDust(p.position, p.width, p.height, 15, p.velocity.X * 0.2f, p.velocity.Y * 0.2f, 150, Color.Cyan, 1.2f)].velocity *= 0.5f;
						break;
					case 1:
						SoundEngine.PlaySound(p.HeldItem.UseSound, p.position);
						for (int k = 0; k < 70; k++) Main.dust[Dust.NewDust(p.position, p.width, p.height, 15, p.velocity.X * 0.2f, p.velocity.Y * 0.2f, 150, Color.Cyan, 1.2f)].velocity *= 0.5f;
						break;
					case 2:
						for (int k = 0; k < 70; k++) Main.dust[Dust.NewDust(p.position, p.width, p.height, 15, 0f, 0f, 150, Color.Cyan, 1.2f)].velocity *= 0.5f;
						break;
					default:
						return;
				}
				handled = true;
				return;
			case U13GenderDust:
			{
				float num13 = c.Floats[0];
				float num14 = 44f;
				float num15 = MathF.PI * 3f;
				Vector2 vector3 = new Vector2(15f, 0f).RotatedBy(num15 * num13);
				vector3.X *= p.direction;
				for (int num16 = 0; num16 < 2; num16++)
				{
					int type4 = 221;
					if (num16 == 1)
					{
						vector3.X *= -1f;
						type4 = 219;
					}
					Vector2 vector4 = new Vector2(vector3.X, num14 * (1f - num13) - num14 + (float)(p.height / 2));
					vector4 += p.Center;
					int num17 = Dust.NewDust(vector4, 0, 0, type4, 0f, 0f, 100);
					Main.dust[num17].position = vector4;
					Main.dust[num17].noGravity = true;
					Main.dust[num17].velocity = Vector2.Zero;
					Main.dust[num17].scale = 1.3f;
					Main.dust[num17].customData = p;
				}
				handled = true;
				return;
			}
			case U13UseSound:
			{
				Item item = ItemAtRow(p, c.Ints[1], _depth - 1);
				if (item == null) return;
				SoundEngine.PlaySound(item.UseSound, p.Center, item.useSoundPitch);
				handled = true;
				return;
			}
		}
	}

	static partial void ServiceUnit13(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		int depth = _depth - 1;
		switch (c.Ints[0])
		{
			case U13Query:
			{
				int mask = c.Ints[1], bits = 0;
				bool Want(int b) => (mask & b) != 0;
				if (Want(1 << 0) && PlayerInput.ShouldFastUseItem) bits |= 1 << 0;
				if (Want(1 << 1) && p.selectedItemState.HasBufferedChange) bits |= 1 << 1;
				if (Want(1 << 2) && Main.LocalPlayerHasPendingInventoryActions()) bits |= 1 << 2;
				if (Want(1 << 3) && CaptureManager.Instance != null && CaptureManager.Instance.Active) bits |= 1 << 3;
				if (Want(1 << 4) && Main.mouseRightRelease) bits |= 1 << 4;
				if (Want(1 << 5) && Main.HoveringAnInteractable) bits |= 1 << 5;
				if (Want(1 << 6) && PlayerInput.Triggers.JustPressed.MouseRight) bits |= 1 << 6;
				if (Want(1 << 7) && PlayerInput.UsingGamepad) bits |= 1 << 7;
				if (Want(1 << 8) && Main.SmartCursorIsUsed) bits |= 1 << 8;
				if (Want(1 << 9) && PlayerInput.GamepadThumbstickRight.Length() < 0.05f) bits |= 1 << 9;
				if (Want(1 << 10) && PlayerInput.smartSelectPointer.ShouldBeUsed()) bits |= 1 << 10;
				if (Want(1 << 11) && p.mount.Active && Mount.DismountsOnItemUse(p.mount.Type)) bits |= 1 << 11;
				if (Want(1 << 12) && p.mount.DismountOnItemUse) bits |= 1 << 12;
				result->IntValue = bits;
				handled = true;
				return;
			}
			case U13FastUseEnd:
				PlayerInput.TryEndingFastUse();
				handled = true;
				return;
			case U13ProjSets:
			{
				int t = c.Ints[1];
				int bits = 0;
				if (t < 0 || t >= ProjectileID.Count) bits = 32;
				else
				{
					if (ProjectileID.Sets.IsAWhip[t]) bits |= 1;
					if (ProjectileID.Sets.MinionTargetingFeature[t]) bits |= 2;
					if (ProjectileID.Sets.LightPet[t]) bits |= 4;
					if (Main.projPet[t]) bits |= 8;
					if (ProjectileID.Sets.TurretFeature[t]) bits |= 16;
				}
				result->IntValue = bits;
				handled = true;
				return;
			}
			case U13PrefixCrit:
			{
				Item item = ItemAtRow(p, c.Ints[1], depth);
				if (item == null) return;
				item.TryGetPrefixStatMultipliersForItem(item.prefix, out _, out _, out _, out _, out _, out _, out int crt, out _, out _, out _);
				result->IntValue = crt;
				handled = true;
				return;
			}
			case U13LockOn:
				if (c.Ints[1] == 0) LockOnHelper.SetUP();
				else LockOnHelper.SetDOWN();
				handled = true;
				return;
			case U13SpawnRecall:
				p.Spawn(PlayerSpawnContext.RecallFromItem);
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			case U13MaleToggle:
				p.Male = !p.Male;
				handled = true;
				return;
			case U13Achievement:
				AchievementsHelper.HandleSpecialEvent(p, c.Ints[1]);
				handled = true;
				return;
			case U13HasUseSound:
			{
				Item item = ItemAtRow(p, c.Ints[1], depth);
				if (item == null) return;
				SetBool(result, item.UseSound != null);
				handled = true;
				return;
			}
			case U13DrawHitbox:
			{
				Item item = c.Ints[1] < 0 ? p.lastVisualizedSelectedItem : ItemAtRow(p, c.Ints[1], depth);
				if (item == null) return;
				Rectangle r = Item.GetDrawHitbox(item.type, p);
				p.compositeFrontArm.enabled = false;
				p.compositeBackArm.enabled = false;
				result->Ints[0] = r.X; result->Ints[1] = r.Y; result->Ints[2] = r.Width; result->Ints[3] = r.Height;
				handled = true;
				return;
			}
			case U13StyleLastVisualized:
			{
				Type[] sig = { typeof(float), typeof(Item), typeof(Rectangle) };
				const BindingFlags flags = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
				_u13UseStyle ??= typeof(Player).GetMethod("ItemCheck_ApplyUseStyle", flags, null, sig, null);
				_u13HoldStyle ??= typeof(Player).GetMethod("ItemCheck_ApplyHoldStyle", flags, null, sig, null);
				MethodInfo m = c.Ints[1] != 0 ? _u13UseStyle : _u13HoldStyle;
				if (m == null) return;
				m.Invoke(p, new object[] { c.Floats[0], p.lastVisualizedSelectedItem, new Rectangle(c.Ints[2], c.Ints[3], c.Ints[4], c.Ints[5]) });
				InvalidateContext();
				handled = true;
				return;
			}
			case U13AnyBobber:
			{
				bool any = false;
				for (int i = 0; i < 1000; i++)
				{
					if (Main.projectile[i].active && Main.projectile[i].owner == p.whoAmI && Main.projectile[i].bobber) any = true;
				}
				SetBool(result, any);
				handled = true;
				return;
			}
			case U13Foxsparks:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.maxProjectiles || Main.projectile[i] == null) return;
				Projectile projectile = Main.projectile[i];
				projectile.ai[0] = 1000f;
				projectile.ai[1] = 0f;
				projectile.localAI[0] = 0f;
				projectile.localAI[1] = 0f;
				projectile.netUpdate = true;
				if (projectile.soundDelay <= -320)
				{
					projectile.soundDelay = -21;
					SoundEngine.PlaySound(SoundID.PalFoxparksAttack, p.Center);
				}
				InvalidateContext();
				handled = true;
				return;
			}
			case U13ChannelRead:
			{
				if (!U13ChannelFields()) return;
				object box = _u13ChannelCache.GetValue(p);
				result->Ints[0] = (int)_u13ChannelType.GetValue(box);
				result->Ints[1] = (int)_u13ChannelIndex.GetValue(box);
				int i = c.Ints[1];
				if (i >= 0)
				{
					if (i >= Main.maxProjectiles || Main.projectile[i] == null) return;
					Projectile j = Main.projectile[i];
					result->Ints[2] = j.type; result->Ints[3] = j.aiStyle; result->Ints[4] = j.whoAmI; result->Floats[0] = j.ai[0];
				}
				handled = true;
				return;
			}
			case U13ChannelWrite:
			{
				if (!U13ChannelFields()) return;
				object box = Activator.CreateInstance(_u13ChannelCache.FieldType);
				_u13ChannelType.SetValue(box, c.Ints[1]);
				_u13ChannelIndex.SetValue(box, c.Ints[2]);
				_u13ChannelCache.SetValue(p, box);
				handled = true;
				return;
			}
			case U13ChangeItemType:
			{
				Item item = ItemAtRow(p, c.Ints[1], depth);
				if (item == null) return;
				item.ChangeItemType(c.Ints[2]);
				handled = true;
				return;
			}
			case U13MouseRightReleaseOff:
				Main.mouseRightRelease = false;
				handled = true;
				return;
			case U13CameraX:
				Main.cameraX = Main.cameraX + c.Floats[0] - (float)c.Ints[1];
				handled = true;
				return;
			case U13FlipArms:
				p.compositeBackArm.rotation *= -1f;
				p.compositeFrontArm.rotation *= -1f;
				handled = true;
				return;
			case U13MountUseAbility:
				p.mount.UseAbility(p, Vector2.Zero, toggleOn: true);
				InvalidateContext();
				handled = true;
				return;
		}
	}

	/// The private `_channelShotCache` (a private nested struct, outside the record) and its two fields.
	private static bool U13ChannelFields()
	{
		if (_u13ChannelCache == null)
		{
			_u13ChannelCache = typeof(Player).GetField("_channelShotCache", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
			if (_u13ChannelCache == null) return false;
			_u13ChannelType = _u13ChannelCache.FieldType.GetField("ProjectileTypeExpected");
			_u13ChannelIndex = _u13ChannelCache.FieldType.GetField("ProjectileIndexExpected");
		}
		return _u13ChannelType != null && _u13ChannelIndex != null;
	}
}
