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
	internal static bool PlayEffect(int entity, ref SimHost.NativeEffect e)
	{
		if (entity < 0 || entity >= 255) return false;
		var c = NpcBridge.ToCommand(ref e);
		var result = default(NativePlayerHostResult);
		return Execute(Main.player[entity], ref c, &result);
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
		return ExecuteKillCommand(Main.projectile[entity], ref c).Status == 0;
	}
}
