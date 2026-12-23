using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Platform step 1d (plans/63): the deferred effects of the NPC and player pumps, played after the tick by SimEffects
// through the handlers that answered the same commands before (Execute's Presentation and Sound cases).
internal static unsafe partial class NpcBridge
{
	internal static bool PlayEffect(int entity, ref SimHost.NativeEffect e)
	{
		NPC npc = entity >= 0 && entity < Main.maxNPCs ? Main.npc[entity] : null;
		var c = ToCommand(ref e);
		var result = default(NativeNpcHostResult);
		// The effect carries position and ai[0..3] of the moment vanilla ran the presentation (floats 8-13, 14 = present): the lights
		// of an NPC's AI read them (plan 69, 7g6), and the NPC has moved on by the time the effects play.
		if (npc != null && e.Floats[14] == 1f)
		{
			Vector2 savedPosition = npc.position; float a0 = npc.ai[0], a1 = npc.ai[1], a2 = npc.ai[2], a3 = npc.ai[3];
			npc.position = new Vector2(e.Floats[8], e.Floats[9]);
			npc.ai[0] = e.Floats[10]; npc.ai[1] = e.Floats[11]; npc.ai[2] = e.Floats[12]; npc.ai[3] = e.Floats[13];
			try { return Execute(npc, ref c, ref result); }
			finally { npc.position = savedPosition; npc.ai[0] = a0; npc.ai[1] = a1; npc.ai[2] = a2; npc.ai[3] = a3; }
		}
		return Execute(npc, ref c, ref result);
	}

	internal static NativeNpcCommand ToCommand(ref SimHost.NativeEffect e)
	{
		var c = new NativeNpcCommand { Kind = e.Kind };
		for (int k = 0; k < 8; k++) { c.Ints[k] = e.Ints[k]; c.Floats[k] = e.Floats[k]; }
		return c;
	}
}

internal static unsafe partial class PlayerBridge
{
	/// NPC_CMD_CALL (npc.rs): the kind of a player CALL on the wire.
	private const ushort PlayerEffectCallKind = 20;
	/// Platform step 8d3d (decision 54): `PLAYER_FX_COIN_STATE` (player.rs), the coin-state reset queued for the client beside
	/// CALL 866 op 1. The host's CALL already ran the reset, so the effect plays as nothing here (not applied twice).
	private const ushort PlayerEffectCoinStateKind = 24;
	/// Plan 70 8d5e (decision 69): `PLAYER_FX_SET_GLOW` (player.rs), the glow queued for the client beside CALL 866 op 10. The host's
	/// CALL already ran `SetGlow`, so the effect plays as nothing here (not applied twice).
	private const ushort PlayerEffectSetGlowKind = 25;

	internal static bool PlayEffect(int entity, ref SimHost.NativeEffect e)
	{
		if (entity < 0 || entity >= 255) return false;
		if (e.Kind == PlayerEffectCoinStateKind || e.Kind == PlayerEffectSetGlowKind) return true;
		// Platform step 1d part 6: the item-row visuals (CALLs 512..516) play on a stand-in item built from the fields the
		// Rust side copied into the effect at defer time (player.rs item_presentation_payload), never the live inventory.
		if (e.Kind == PlayerEffectCallKind && e.Ints[0] >= 512 && e.Ints[0] <= 516) return PlayItemVisual(Main.player[entity], ref e);
		var c = NpcBridge.ToCommand(ref e);
		var result = default(NativePlayerHostResult);
		return Execute(Main.player[entity], ref c, &result);
	}

	/// The item payload: ints[2..5] the rectangle (515, 516), ints[6] type, ints[7] shoot; floats[0] scale, [1] melee,
	/// [2] noMelee, [3] noUseGraphic, [4] useStyle. The stand-in is SetDefaults(type) with those fields written over it
	/// (the handlers read only these fields, pristine Player.cs).
	private static bool PlayItemVisual(Player p, ref SimHost.NativeEffect e)
	{
		System.Reflection.MethodInfo m = ReflectedMethod(e.Ints[0]);
		if (m == null) return false;
		var item = new Item();
		item.SetDefaults(e.Ints[6]);
		item.shoot = e.Ints[7];
		item.scale = e.Floats[0];
		item.melee = e.Floats[1] != 0f;
		item.noMelee = e.Floats[2] != 0f;
		item.noUseGraphic = e.Floats[3] != 0f;
		item.useStyle = (int)e.Floats[4];
		object[] args = m.GetParameters().Length == 2
			? new object[] { item, new Microsoft.Xna.Framework.Rectangle(e.Ints[2], e.Ints[3], e.Ints[4], e.Ints[5]) }
			: new object[] { item };
		m.Invoke(p, args);
		return true;
	}
}

internal static unsafe partial class ProjectileBridge
{
	// A deferred AI presentation (tools/gen-projectile-effects.py): the effect back as the pump's command, on the
	// projectile in its slot.
	internal static bool PlayEffect(int entity, ref SimHost.NativeEffect e)
	{
		if (entity < 0 || entity >= Main.maxProjectiles) return false;
		var c = new NativeProjectileKillCommand { Kind = e.Kind };
		for (int k = 0; k < 8; k++) c.Ints[k] = e.Ints[k];
		for (int k = 0; k < 16; k++) c.Floats[k] = e.Floats[k];
		return PlayEffect(Main.projectile[entity], c);
	}

	// A deferred scheduler command (projectile.rs scheduler_presentation_only), by the scheduler's own handlers.
	internal static bool PlaySchedulerEffect(int entity, ref SimHost.NativeEffect e)
	{
		if (entity < 0 || entity >= Main.maxProjectiles) return false;
		Projectile projectile = Main.projectile[entity];
		var c = new NativeProjectileKillCommand { Kind = e.Kind };
		for (int k = 0; k < 8; k++) c.Ints[k] = e.Ints[k];
		for (int k = 0; k < 16; k++) c.Floats[k] = e.Floats[k];
		switch (c.Kind)
		{
			case 102: ExecuteSchedulerSound(ref c); return true;
			case 107: if (!projectile.__PortDiagD3Presentation(c.Ints[0])) ExecutePhasebladePresentation(projectile); return true;
			case 115: ExecuteCollisionPresentation(projectile); return true;
			case 208: projectile.__PortDiagPostMovementPresentation(); return true;
			default: return false;
		}
	}

	// A deferred kill command (tools/gen-projectile-effects.py: kill kinds and kind 3's visual recipes), played by the kill
	// pump's own handler on the projectile in its slot.
	internal static bool PlayKillEffect(int entity, ref SimHost.NativeEffect e)
	{
		if (entity < 0 || entity >= Main.maxProjectiles) return false;
		var c = new NativeProjectileKillCommand { Kind = e.Kind };
		for (int k = 0; k < 8; k++) c.Ints[k] = e.Ints[k];
		for (int k = 0; k < 16; k++) c.Floats[k] = e.Floats[k];
		Projectile p = Main.projectile[entity];
		if (c.Floats[15] != 1f) return ExecuteKillCommand(p, ref c).Status == 0;
		// The box of the moment vanilla ran the effect (projectile.rs with_kill_box): Kill has resized the projectile for its blast since.
		Vector2 position = p.position; int width = p.width, height = p.height;
		p.position = new Vector2(c.Floats[11], c.Floats[12]); p.width = (int)c.Floats[13]; p.height = (int)c.Floats[14];
		for (int k = 11; k < 16; k++) c.Floats[k] = 0f;
		try { return ExecuteKillCommand(p, ref c).Status == 0; }
		finally { p.position = position; p.width = width; p.height = height; }
	}
}
