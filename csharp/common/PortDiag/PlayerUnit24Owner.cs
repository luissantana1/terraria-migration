using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.Chat;
using Terraria.DataStructures;
using Terraria.Enums;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.Items;
using Terraria.ID;
using Terraria.Localization;
using Terraria.Testing;
using Terraria.UI;

namespace Terraria.PortDiag;

// ABI 33 unit 24 `owner` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u24_owner.rs. Presentation and service ids 224000..=224999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
//   224000 presentation  SoundEngine.PlaySound(SoundID.Item<i1>) (173, 197, 198); i2 = 1: at (i3, i4)
//   224001 presentation  ParticleOrchestrator.RequestParticleSpawn(false, PlayerVoiceOverrideSound, {(f0, f1), i1}, i2)
//   224100 service       BoolValue = selectedItemState.HasBufferedChange
//   224101 service       StartChanneling()
//   224102 service       IntValue = count of active projectiles owned by p with type i1
//   224103 service       AchievementsHelper.HandleSpecialEvent(p, i1)
//   224104 service       QuickSpawnItem(GetItemSource_OpenItem(i1), i2)
//   224105 service       a new NPC of type i1 registered as a bestiary kill
//   224106 service       BoolValue = world query i1 (1 combatBookWasUsed, 2 combatBookVolumeTwoWasUsed, 3 peddlersSatchelWasUsed,
//                        4 runningCollectorsEdition, 5 downedGolemBoss && hardMode && !AnyDanger() && !AnyoneNearCultists(),
//                        6 CanStartInvasion(i2, ignoreDelay: true))
//   224107 service       the world action of item type i1 (pristine's local branch of the combat books, satchel, event items)
//   224108 service       BoolValue = !petBoughtFlag || NPC.AnyNPCs(npcType) for pet license item i1
//   224109 service       NPC.UnlockOrExchangePet(..) for pet license item i1
//   224110 service       Main.LocalGolfState.ResetGolfBall()
//   224111 service       makeNPC cursor icon for item row i1
//   224112 service       BoolValue = boneGloveItem != null && !boneGloveItem.IsAir
//   224113 service       the bone glove projectile at (f0, f1) with velocity (f2, f3)
//   224114 service       Main.projectile[i1].melee = true
//   224115 (free: the cutExtraTiles cut is item special CALL 147 with i6 = 1)
//   224116 service       IngameUIWindows.CloseAll(); PlaySound(Item197); SpectateNextPlayer(1, false)
//   224117 service       the "no one to spectate" chat message
//   224118 service       IntValue = zone1
//   224119 service       BoolValue = item(i1).Variant == ItemVariants.DisabledBossSummonVariant
//   224120 service       NPC.SpawnOnPlayer(i1, i2)
//   224121 service       BoolValue = NPC.SpawnMechQueen(i1)
//   224122 service       WorldGen.spawnEye = false
//   224130 service       IntValue = first j >= i1 with active && owner == whoAmI (&& minion when i2 = 1), else -1; Ints[0] = type
//   224131 service       Main.projectile[i1].Kill()
//   224132 service       BoolValue = ProjectileID.Sets.MinionSacrificable[i1]
//   224133 service       build the sacrifice list (pristine 52447-52467): IntValue = Count, FloatValue = num
//   224134 service       IntValue = list[i1], Ints[0] = its type, Floats[0] = its minionSlots
//   224135 service       i1 = 0 list.RemoveAt(i2), 2 list.Clear(); IntValue = Count
//   224136 service       BoolValue = Main.projectile[(int)Main.projectile[i1].localAI[1]].type == 628
//   224137 service       list.Add(i1) and the tail's previous link (pristine 52490-52500); IntValue = Count
//   224138 service       the stardust dragon relink of projectile i1 (pristine 52519-52535)
internal static unsafe partial class PlayerBridge
{
	private const int U24ItemSound = 224000, U24VoiceOverride = 224001;
	private const int U24HasBufferedChange = 224100, U24StartChanneling = 224101, U24CountOwnedOfType = 224102, U24Achievement = 224103;
	private const int U24QuickSpawnItem = 224104, U24BestiaryKill = 224105, U24WorldQuery = 224106, U24WorldAction = 224107;
	private const int U24PetQuery = 224108, U24PetUnlock = 224109, U24ResetGolfBall = 224110, U24MakeNpcCursorIcon = 224111;
	private const int U24BoneGloveReady = 224112, U24BoneGloveSpawn = 224113, U24SetProjectileMelee = 224114;
	private const int U24Spectate = 224116, U24SpectateNone = 224117, U24Zone1 = 224118, U24VariantDisabled = 224119;
	private const int U24SpawnOnPlayer = 224120, U24SpawnMechQueen = 224121, U24SpawnEyeOff = 224122;
	private const int U24NextOwned = 224130, U24Kill = 224131, U24Sacrificable = 224132, U24ListBuild = 224133, U24ListGet = 224134;
	private const int U24ListEdit = 224135, U24TailLinked = 224136, U24AddTail = 224137, U24Relink = 224138;

	private static readonly List<int> _u24List = new List<int>();
	private static MethodInfo _u24Spectate;

	private static bool U24Projectile(int i) => i >= 0 && i < Main.projectile.Length && Main.projectile[i] != null;

	static partial void PresentationUnit24(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U24ItemSound:
			{
				LegacySoundStyle style = c.Ints[1] switch { 173 => SoundID.Item173, 197 => SoundID.Item197, 198 => SoundID.Item198, _ => null };
				if (style == null) return;
				if (c.Ints[2] != 0) SoundEngine.PlaySound(style, c.Ints[3], c.Ints[4]);
				else SoundEngine.PlaySound(style);
				handled = true;
				return;
			}
			case U24VoiceOverride:
				ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, ParticleOrchestraType.PlayerVoiceOverrideSound, new ParticleOrchestraSettings
				{
					PositionInWorld = new Vector2(c.Floats[0], c.Floats[1]),
					UniqueInfoPiece = c.Ints[1]
				}, c.Ints[2]);
				handled = true;
				return;
		}
	}

	static partial void ServiceUnit24(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2];
		switch (c.Ints[0])
		{
			case U24HasBufferedChange: SetBool(result, p.selectedItemState.HasBufferedChange); handled = true; return;
			case U24StartChanneling: p.StartChanneling(); handled = true; return;
			case U24CountOwnedOfType:
			{
				int num = 0;
				for (int i = 0; i < 1000; i++)
				{
					if (Main.projectile[i].active && Main.projectile[i].owner == p.whoAmI && Main.projectile[i].type == a1) num++;
				}
				result->IntValue = num;
				handled = true;
				return;
			}
			case U24Achievement: AchievementsHelper.HandleSpecialEvent(p, a1); handled = true; return;
			case U24QuickSpawnItem: p.QuickSpawnItem(p.GetItemSource_OpenItem(a1), a2); InvalidateContext(); handled = true; return;
			case U24BestiaryKill:
			{
				NPC nPC = new NPC();
				nPC.SetDefaults(a1);
				Main.BestiaryTracker.Kills.RegisterKill(nPC);
				handled = true;
				return;
			}
			case U24WorldQuery:
			{
				bool value;
				switch (a1)
				{
					case 1: value = NPC.combatBookWasUsed; break;
					case 2: value = NPC.combatBookVolumeTwoWasUsed; break;
					case 3: value = NPC.peddlersSatchelWasUsed; break;
					case 4: value = Main.runningCollectorsEdition; break;
					case 5: value = NPC.downedGolemBoss && Main.hardMode && !NPC.AnyDanger() && !NPC.AnyoneNearCultists(); break;
					case 6: value = Main.CanStartInvasion(a2, ignoreDelay: true); break;
					default: return;
				}
				SetBool(result, value);
				handled = true;
				return;
			}
			case U24WorldAction:
				if (!U24WorldActionFor(a1)) return;
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			case U24PetQuery:
			case U24PetUnlock:
			{
				int npcType;
				string key;
				int net;
				switch (a1)
				{
					case 4829: npcType = 637; key = "Misc.LicenseCatUsed"; net = -12; break;
					case 4830: npcType = 638; key = "Misc.LicenseDogUsed"; net = -13; break;
					case 4910: npcType = 656; key = "Misc.LicenseBunnyUsed"; net = -14; break;
					default: return;
				}
				if (c.Ints[0] == U24PetQuery)
				{
					bool flag = a1 == 4829 ? NPC.boughtCat : a1 == 4830 ? NPC.boughtDog : NPC.boughtBunny;
					SetBool(result, !flag || NPC.AnyNPCs(npcType));
				}
				else
				{
					if (a1 == 4829) NPC.UnlockOrExchangePet(ref NPC.boughtCat, npcType, key, net);
					else if (a1 == 4830) NPC.UnlockOrExchangePet(ref NPC.boughtDog, npcType, key, net);
					else NPC.UnlockOrExchangePet(ref NPC.boughtBunny, npcType, key, net);
					InvalidateContext(); NpcBridge.InvalidateContext();
				}
				handled = true;
				return;
			}
			case U24ResetGolfBall: Main.LocalGolfState.ResetGolfBall(); InvalidateContext(); handled = true; return;
			case U24MakeNpcCursorIcon:
			{
				Item item = ItemAtRow(p, a1, _depth - 1);
				if (item == null) return;
				if (!Main.GamepadDisableCursorItemIcon && p.IsInTileInteractionRange(Player.tileTargetX, Player.tileTargetY, TileReachCheckSettings.Simple, item.tileBoost))
				{
					p.cursorItemIconEnabled = true;
					Main.ItemIconCacheUpdate(item.type);
				}
				handled = true;
				return;
			}
			case U24BoneGloveReady: SetBool(result, p.boneGloveItem != null && !p.boneGloveItem.IsAir); handled = true; return;
			case U24BoneGloveSpawn:
				if (p.boneGloveItem == null) return;
				result->IntValue = Projectile.NewProjectile(p.GetProjectileSource_Accessory(p.boneGloveItem), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], 532, 25, 5f, p.whoAmI);
				InvalidateContext();
				handled = true;
				return;
			case U24SetProjectileMelee:
				if (!U24Projectile(a1)) return;
				Main.projectile[a1].melee = true;
				handled = true;
				return;
			case U24Spectate:
				IngameUIWindows.CloseAll();
				SoundEngine.PlaySound(SoundID.Item197);
				_u24Spectate ??= typeof(Player).GetMethod("SpectateNextPlayer", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
				_u24Spectate.Invoke(p, new object[] { 1, false });
				handled = true;
				return;
			case U24SpectateNone:
				if (Main.netMode == 0) ChatHelper.DisplayMessage(NetworkText.FromKey("Game.SpectateSinglePlayer"), ChatColors.ServerMessage, byte.MaxValue);
				else ChatHelper.DisplayMessage(NetworkText.FromKey("Game.SpectateNoTargets"), ChatColors.ServerMessage, byte.MaxValue);
				handled = true;
				return;
			case U24Zone1: result->IntValue = (byte)p.zone1; handled = true; return;
			case U24VariantDisabled:
			{
				Item item = ItemAtRow(p, a1, _depth - 1);
				if (item == null) return;
				SetBool(result, item.Variant == ItemVariants.DisabledBossSummonVariant);
				handled = true;
				return;
			}
			case U24SpawnOnPlayer: NPC.SpawnOnPlayer(a1, a2); InvalidateContext(); NpcBridge.InvalidateContext(); handled = true; return;
			case U24SpawnMechQueen: SetBool(result, NPC.SpawnMechQueen(a1)); InvalidateContext(); NpcBridge.InvalidateContext(); handled = true; return;
			case U24SpawnEyeOff: WorldGen.spawnEye = false; handled = true; return;
			case U24NextOwned:
			{
				result->IntValue = -1;
				for (int j = a1 < 0 ? 0 : a1; j < 1000; j++)
				{
					Projectile q = Main.projectile[j];
					if (q.active && q.owner == p.whoAmI && (a2 == 0 || q.minion))
					{
						result->IntValue = j;
						result->Ints[0] = q.type;
						break;
					}
				}
				handled = true;
				return;
			}
			case U24Kill:
				if (!U24Projectile(a1)) return;
				Main.projectile[a1].Kill();
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			case U24Sacrificable:
				if (a1 < 0 || a1 >= ProjectileID.Sets.MinionSacrificable.Length) return;
				SetBool(result, ProjectileID.Sets.MinionSacrificable[a1]);
				handled = true;
				return;
			case U24ListBuild:
			{
				List<int> list = _u24List;
				list.Clear();
				float num = 0f;
				for (int k = 0; k < 1000; k++)
				{
					if (!Main.projectile[k].active || Main.projectile[k].owner != p.whoAmI || !Main.projectile[k].minion)
					{
						continue;
					}
					int l;
					for (l = 0; l < list.Count; l++)
					{
						if (Main.projectile[list[l]].minionSlots > Main.projectile[k].minionSlots)
						{
							list.Insert(l, k);
							break;
						}
					}
					if (l == list.Count)
					{
						list.Add(k);
					}
					num += Main.projectile[k].minionSlots;
				}
				result->IntValue = list.Count;
				result->FloatValue = num;
				handled = true;
				return;
			}
			case U24ListGet:
			{
				if (a1 < 0 || a1 >= _u24List.Count || !U24Projectile(_u24List[a1])) return;
				Projectile q = Main.projectile[_u24List[a1]];
				result->IntValue = _u24List[a1];
				result->Ints[0] = q.type;
				result->Floats[0] = q.minionSlots;
				handled = true;
				return;
			}
			case U24ListEdit:
				if (a1 == 0) { if (a2 < 0 || a2 >= _u24List.Count) return; _u24List.RemoveAt(a2); }
				else if (a1 == 2) _u24List.Clear();
				else return;
				result->IntValue = _u24List.Count;
				handled = true;
				return;
			case U24TailLinked:
				if (!U24Projectile(a1)) return;
				SetBool(result, Main.projectile[(int)Main.projectile[a1].localAI[1]].type == 628);
				handled = true;
				return;
			case U24AddTail:
			{
				if (!U24Projectile(a1)) return;
				_u24List.Add(a1);
				if (((ProjectileKey)Main.projectile[a1].ai[0]).TryGetActive(ProjectileID.Sets.StardustDragon, out var proj))
				{
					_u24List.Add(proj.whoAmI);
				}
				else
				{
					Invariant.Assert(condition: false, "Stardust Dragon Broke. Tail connector previous link not found");
				}
				result->IntValue = _u24List.Count;
				handled = true;
				return;
			}
			case U24Relink:
			{
				if (!U24Projectile(a1)) return;
				Projectile projectile2 = Main.projectile[a1];
				if (((ProjectileKey)projectile2.ai[0]).TryGetActive(ProjectileID.Sets.StardustDragon, out var proj2))
				{
					if (proj2.type != 625)
					{
						proj2.localAI[1] = projectile2.localAI[1];
					}
					Projectile obj = Main.projectile[(int)projectile2.localAI[1]];
					obj.ai[0] = projectile2.ai[0];
					obj.ai[1] = 1f;
					obj.netUpdate = true;
				}
				else
				{
					Invariant.Assert(condition: false, "Stardust Dragon Broke. Previous link not found");
				}
				InvalidateContext();
				handled = true;
				return;
			}
		}
	}

	/// The local (or server) branch of pristine's world-changing item uses, by item type.
	private static bool U24WorldActionFor(int itemType)
	{
		switch (itemType)
		{
			case 4382:
				NPC.combatBookWasUsed = true;
				Main.NewText(Language.GetTextValue("Misc.CombatBookUsed"), ChatColors.World);
				return true;
			case 5336:
				NPC.combatBookVolumeTwoWasUsed = true;
				Main.NewText(Language.GetTextValue("Misc.CombatBookVolumeTwoUsed"), ChatColors.World);
				return true;
			case 5343:
				NPC.peddlersSatchelWasUsed = true;
				Main.NewText(Language.GetTextValue("Misc.PeddlersSatchelUsed"), ChatColors.World);
				return true;
			case 361:
			case 602:
			case 1315:
				if (Main.invasionType == 0)
				{
					Main.invasionDelay = 0;
					Main.StartInvasion(itemType == 361 ? 1 : itemType == 602 ? 2 : 3);
				}
				return true;
			case 1844:
				Main.NewText(Lang.misc[31].Value, ChatColors.World);
				Main.startPumpkinMoon();
				return true;
			case 1958:
				Main.NewText(Lang.misc[34].Value, ChatColors.World);
				Main.startSnowMoon();
				return true;
			case 2767:
				Main.eclipse = true;
				if (Main.remixWorld) Main.NewText(Lang.misc[106].Value, ChatColors.World);
				else Main.NewText(Lang.misc[20].Value, ChatColors.World);
				return true;
			case 4271:
				AchievementsHelper.NotifyProgressionEvent(4);
				Main.bloodMoon = true;
				if (Main.GetMoonPhase() == MoonPhase.Empty) Main.moonPhase = 5;
				Main.NewText(Lang.misc[8].Value, ChatColors.World);
				return true;
			case 3601:
				WorldGen.StartImpendingDoom(720);
				return true;
			default:
				return false;
		}
	}
}
