using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using ReLogic.Utilities;
using Terraria.Audio;
using Terraria.Graphics.Shaders;
using Terraria.Chat;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.UI;
using Terraria.GameInput;
using Terraria.ID;
using Terraria.Net;

namespace Terraria.PortDiag;

// ABI 35 unit 38 (dodge_dead_ghost) CALLs 769..783 (plans/58, plans/player-abi35-brief.md). The native bodies are in
// rust/crates/terraria_rs/src/player/u38_dodge_dead_ghost.rs. Each CALL runs one managed statement or statement group of the
// pristine method on the real Player, in pristine order; the owner gates are checked again here. Reflection reaches the private
// members of Player (the statics of PlayerInput and the NetMessage calls are public).
internal static class DodgeCall
{
	internal const int DodgeNetSend = 769;
	internal const int DodgeNinjaEffects = 770;
	internal const int DeadClear = 771;
	internal const int DeadOwnerChat = 772;
	internal const int DeadSetTalkNpc = 773;
	internal const int DeadMouseInventory = 774;
	internal const int DeadInput = 775;
	internal const int DeadSunScorchSound = 776;
	internal const int GhostInput = 777;
	internal const int SurviveHardcore = 778;
	internal const int SpectateCan = 779;
	internal const int SpectateNext = 780;
	internal const int SpectateCheckSection = 781;
	internal const int SpectateNet = 782;
	internal const int DeadTileAnchorClear = 783;
}

internal static unsafe partial class PlayerBridge
{
	internal const int DodgeCallFirst = 769, DodgeCallLast = 783;

	private static readonly MethodInfo _tryOpeningOptions = typeof(Player).GetMethod("TryOpeningInGameOptionsBasedOnInput", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _handleSpectating = typeof(Player).GetMethod("HandleSpectatingControls", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _trySyncingInput = typeof(Player).GetMethod("TrySyncingInput", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _spectateNext = typeof(Player).GetMethod("SpectateNextClosestPlayer", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);

	private static bool ExecuteDodgeCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1];
		switch (id)
		{
			case DodgeCall.DodgeNetSend:
				// NetMessage.SendData(62, -1, -1, null, whoAmI, value) (ShadowDodge, BrainOfConfusionDodge, NinjaDodge).
				NetMessage.SendData(62, -1, -1, null, p.whoAmI, c.Floats[0]);
				return true;
			case DodgeCall.DodgeNinjaEffects:
				NinjaEffects(p);
				InvalidateContext();
				return true;
			case DodgeCall.DeadClear:
				p.shimmerUnstuckHelper.Clear();
				p.ownedLargeGems = (byte)0;
				InvalidateContext();
				return true;
			case DodgeCall.DeadOwnerChat:
				if (Main.myPlayer == p.whoAmI)
				{
					Main.npcChatText = "";
					Main.editSign = false;
					Main.npcChatCornerItem = 0;
				}
				return true;
			case DodgeCall.DeadSetTalkNpc:
				p.SetTalkNPC(-1);
				InvalidateContext();
				return true;
			case DodgeCall.DeadMouseInventory:
				if (Main.mouseItem.type > 0)
				{
					Main.playerInventory = true;
				}
				return true;
			case DodgeCall.DeadInput:
			{
				// if (!Main.drawingPlayerChat && !Main.editSign && !Main.editChest && !Main.blockInput) { copy triggers; options;
				// if (Main.netMode == 1 && CanDeathSpectate) HandleSpectatingControls(); } (the owner gate is native).
				bool ran = p.whoAmI == Main.myPlayer && !Main.drawingPlayerChat && !Main.editSign && !Main.editChest && !Main.blockInput;
				if (ran)
				{
					PlayerInput.Triggers.Current.CopyInto(p);
					_tryOpeningOptions.Invoke(p, null);
					if (Main.netMode == 1 && p.CanDeathSpectate)
					{
						_handleSpectating.Invoke(p, null);
					}
					InvalidateContext();
				}
				SetBool(result, ran);
				return true;
			}
			case DodgeCall.DeadSunScorchSound:
				SunScorchSound(p, c.Floats[0]);
				InvalidateContext();
				return true;
			case DodgeCall.GhostInput:
				if (!Main.drawingPlayerChat && !Main.editSign && !Main.editChest && !Main.blockInput)
				{
					PlayerInput.Triggers.Current.CopyInto(p);
					_trySyncingInput.Invoke(p, null);
					_tryOpeningOptions.Invoke(p, null);
					InvalidateContext();
				}
				return true;
			case DodgeCall.SurviveHardcore:
				SetBool(result, Main.surviveHardcoreDeath);
				return true;
			case DodgeCall.SpectateCan:
				SetBool(result, p.CanSpectate(a1));
				return true;
			case DodgeCall.SpectateNext:
				_spectateNext.Invoke(p, null);
				InvalidateContext();
				return true;
			case DodgeCall.SpectateCheckSection:
				RemoteClient.CheckSection(p.whoAmI, Main.player[a1].position);
				return true;
			case DodgeCall.SpectateNet:
				NetMessage.SendData(150, -1, -1, null, p.whoAmI, a1);
				return true;
			case DodgeCall.DeadTileAnchorClear:
				p.tileEntityAnchor.Clear();
				InvalidateContext();
				return true;
			default:
				return false;
		}
	}

	/// NinjaDodge's dust and gore (pristine 38486-38520): the draws are in pristine order.
	private static void NinjaEffects(Player p)
	{
		for (int i = 0; i < 100; i++)
		{
			int num = Dust.NewDust(new Vector2(p.position.X, p.position.Y), p.width, p.height, 31, 0f, 0f, 100, default, 2f);
			Main.dust[num].position.X += Main.rand.Next(-20, 21);
			Main.dust[num].position.Y += Main.rand.Next(-20, 21);
			Main.dust[num].velocity *= 0.4f;
			Main.dust[num].scale *= 1f + (float)Main.rand.Next(40) * 0.01f;
			Main.dust[num].shader = GameShaders.Armor.GetSecondaryShader(p.cWaist, p);
			if (Main.rand.Next(2) == 0)
			{
				Main.dust[num].scale *= 1f + (float)Main.rand.Next(40) * 0.01f;
				Main.dust[num].noGravity = true;
			}
		}
		int num2 = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 24f), default, Main.rand.Next(61, 64));
		Main.gore[num2].scale = 1.5f;
		Main.gore[num2].velocity.X = (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num2].velocity.Y = (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num2].velocity *= 0.4f;
		num2 = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 24f), default, Main.rand.Next(61, 64));
		Main.gore[num2].scale = 1.5f;
		Main.gore[num2].velocity.X = 1.5f + (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num2].velocity.Y = 1.5f + (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num2].velocity *= 0.4f;
		num2 = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 24f), default, Main.rand.Next(61, 64));
		Main.gore[num2].scale = 1.5f;
		Main.gore[num2].velocity.X = -1.5f - (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num2].velocity.Y = 1.5f + (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num2].velocity *= 0.4f;
		num2 = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 24f), default, Main.rand.Next(61, 64));
		Main.gore[num2].scale = 1.5f;
		Main.gore[num2].velocity.X = 1.5f + (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num2].velocity.Y = -1.5f - (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num2].velocity *= 0.4f;
		num2 = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 24f), default, Main.rand.Next(61, 64));
		Main.gore[num2].scale = 1.5f;
		Main.gore[num2].velocity.X = -1.5f - (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num2].velocity.Y = -1.5f - (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num2].velocity *= 0.4f;
	}

	/// The sizzle sound of UpdateSunScorchValues (pristine 28838-28866): the tracked looped sound on the managed object.
	private static void SunScorchSound(Player p, float lerpValue)
	{
		ActiveSound activeSound = SoundEngine.GetActiveSound((SlotId)_sizzleHandle.GetValue(p));
		if (activeSound == null && lerpValue != 0f)
		{
			_sizzleHandle.SetValue(p, SoundEngine.PlayTrackedLoopedSound(overrides: new SoundPlayOverrides
			{
				Volume = lerpValue
			}, style: SoundID.VampireSizzle, position: p.Center, loopingCondition: new VampireSizzleTracker(p.whoAmI).IsActiveAndInGame));
			activeSound = SoundEngine.GetActiveSound((SlotId)_sizzleHandle.GetValue(p));
		}
		if (activeSound != null)
		{
			activeSound.Volume = lerpValue;
			activeSound.Position = p.Center;
		}
	}
}
