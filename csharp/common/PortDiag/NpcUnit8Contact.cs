using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 30 update unit 8 `contact` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u8_contact.rs. Ids 158000..=158999 (npc_unit_id(8, n)) only. The contact entry 128 has no NPC: npc is null there.
internal static unsafe partial class NpcBridge
{
	private const int Unit8Refresh = 158000, Unit8Restore = 158001, Unit8FrameY = 158002, Unit8Gate = 158003, Unit8Thorns = 158004, Unit8HitEnd = 158005, Unit8StrikeOther = 158006;

	// The peer rows (and one player row) as they were before Unit8Refresh repacked them in place; Unit8Restore puts them
	// back so the units after this one see the table they would have seen. A service that changed NPCs or players
	// also invalidates the context, so the next native call repacks everything anyway.
	private static NativeNpcPeer[] _unit8PeerBackup;
	private static NativeNpcPlayer _unit8PlayerBackup;
	private static int _unit8PlayerIndex = -1;
	private static bool _unit8BackupActive;

	static partial void PresentationUnit8(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		// Unit 8 has no presentation ids.
	}

	private static void Unit8RepackPeers()
	{
		for (int i = 0; i < NpcSlots; i++) PackPeer(Main.npc[i], i, ref _peers[i]);
	}

	private static bool Unit8Player(int index, out Player player)
	{
		player = index >= 0 && index < PlayerSlots ? Main.player[index] : null;
		return player != null;
	}

	private static bool Unit8Npc(int index, out NPC target)
	{
		target = index >= 0 && index < Main.maxNPCs ? Main.npc[index] : null;
		return target != null;
	}

	static partial void ServiceUnit8(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit8Refresh:
			{
				if (_peers == null || _players == null) return;
				if (_unit8PeerBackup == null) _unit8PeerBackup = new NativeNpcPeer[NpcSlots];
				System.Array.Copy(_peers, _unit8PeerBackup, NpcSlots);
				int p = c.Ints[1];
				_unit8PlayerIndex = p >= 0 && p < PlayerSlots ? p : -1;
				if (_unit8PlayerIndex >= 0)
				{
					_unit8PlayerBackup = _players[_unit8PlayerIndex];
					PackPlayer(_unit8PlayerIndex, ref _players[_unit8PlayerIndex]);
				}
				_unit8BackupActive = true;
				Unit8RepackPeers();
				handled = true;
				break;
			}
			case Unit8Restore:
			{
				if (_unit8BackupActive)
				{
					System.Array.Copy(_unit8PeerBackup, _peers, NpcSlots);
					if (_unit8PlayerIndex >= 0) _players[_unit8PlayerIndex] = _unit8PlayerBackup;
					_unit8BackupActive = false;
				}
				handled = true;
				break;
			}
			case Unit8FrameY:
			{
				if (!Unit8Npc(c.Ints[1], out NPC target)) return;
				result.IntValue = target.frame.Y;
				handled = true;
				break;
			}
			case Unit8Gate:
			{
				// Player.Update_NPCCollision (pristine Player.cs 31656): `npcTypeNoAggro[type]` skips the NPC before
				// `position += netOffset`.
				if (!Unit8Player(c.Ints[1], out Player player) || !Unit8Npc(c.Ints[2], out NPC target)) return;
				int mode = c.Ints[3];
				if (mode < 0 || mode > 2) return;
				handled = true;
				if (player.npcTypeNoAggro[target.type]) { result.IntValue = 1; break; }
				target.position += target.netOffset;
				if (mode == 0) { target.position -= target.netOffset; result.IntValue = 1; break; }
				if (mode == 2)
				{
					player.AddBuff(48, 1800);
					target.position -= target.netOffset;
					result.IntValue = 1;
					break;
				}
				// mode 1: the hit. The offset stays until Unit8HitEnd; the banner multiplier is pure (a difficulty curve).
				if (player.GetBannerBuffEffect(target, out ItemID.BannerEffect effect))
				{
					result.BoolValue = 1;
					result.FloatValue = effect.DamageReceived.Sample(Main.Difficulty);
				}
				result.IntValue = 0;
				break;
			}
			case Unit8Thorns:
			{
				if (!Unit8Player(c.Ints[1], out Player player) || !Unit8Npc(c.Ints[2], out NPC target)) return;
				if (!target.dontTakeDamage)
					player.ApplyDamageToNPC(target, c.Ints[3], c.Floats[0], c.Ints[4], crit: false, c.Ints[5] != 0 ? PlayerNPCHitSources.CactusThorns : PlayerNPCHitSources.PlayerThorns);
				InvalidateContext();
				Unit8RepackPeers();
				handled = true;
				break;
			}
			case Unit8HitEnd:
			{
				if (!Unit8Player(c.Ints[1], out Player player) || !Unit8Npc(c.Ints[2], out NPC target)) return;
				int i = c.Ints[2], flags = c.Ints[6];
				if ((flags & 1) != 0 && player.Hurt(dodgeable: target.IsDamageDodgeable(), damageSource: PlayerDeathReason.ByNPC(i), Damage: c.Ints[3], hitDirection: c.Ints[4], pvp: false, quiet: false, Crit: false, cooldownCounter: c.Ints[5]) > 0.0 && !player.dead && (flags & 2) == 0)
				{
					player.StatusFromNPC(target);
				}
				if ((flags & 4) != 0)
				{
					player.GiveImmuneTimeForCollisionAttack(player.longInvince ? 60 : 30);
					player.AddBuff(198, 300);
				}
				target.position -= target.netOffset;
				int cooldowns = 0;
				for (int k = 0; k < player.hurtCooldowns.Length && k < 32; k++) if (player.hurtCooldowns[k] == 0) cooldowns |= 1 << k;
				result.IntValue = cooldowns;
				result.BoolValue = B(player.immune);
				InvalidateContext();
				Unit8RepackPeers();
				handled = true;
				break;
			}
			case Unit8StrikeOther:
			{
				// BeHurtByOtherNPC (pristine NPC.cs 93782): thatNPC.StrikeNPCNoInteraction(num2, num3, num4); thatNPC.immune[255] = num.
				if (!Unit8Npc(c.Ints[1], out NPC target)) return;
				target.StrikeNPCNoInteraction(c.Ints[2], c.Floats[0], c.Ints[3]);
				target.immune[255] = c.Ints[4];
				InvalidateContext();
				handled = true;
				break;
			}
		}
	}
}
