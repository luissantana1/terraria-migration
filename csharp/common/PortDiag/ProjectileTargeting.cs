using System;
using System.Runtime.InteropServices;
using Terraria.ID;

namespace Terraria.PortDiag;

// P27-007..009 (rust/crates/terraria_rs/src/projectile/targeting.rs): targeting utilities and small gameplay helpers that
// ran here now decide in Rust. What stays here:
//  - IsInterruptible / Interrupt: the rewritten Projectile.IsInterruptible(Player) / Interrupt(Player) (tools/rewriter,
//    mode projectile-update) call these; Rust decides (trs_projectile_is_interruptible / trs_projectile_interrupt) and this
//    performs the Kill and the owner's heldProj/itemAnimation/itemTime writes in pristine order.
//  - TargetingInput: the style 99 lifetime facts (ProjectileID.Sets.YoyosLifeTimeMultiplier[type] and the local player's
//    yoyoString).
//  - Host command 380 (ExecuteStyle7Command): another yoyo's recall write. Player.ghost is packed with the AI players
//    (style 16's proximity test) and CanBeChasedBy with the damage pump's NPCs (FindTargetWithLineOfSight).
internal static unsafe partial class ProjectileBridge
{
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_is_interruptible(int aiStyle);
	[DllImport("terraria_rs",CallingConvention=CallingConvention.Cdecl)] private static extern int trs_projectile_interrupt(int aiStyle);

	internal static long _nativeInterruptChecks,_nativeInterrupts;
	internal static bool IsInterruptible(Projectile projectile,Player player){_nativeInterruptChecks++;return trs_projectile_is_interruptible(projectile.aiStyle)!=0;}

	internal static void Interrupt(Projectile projectile,Player player)
	{
		_nativeInterrupts++;int bits=trs_projectile_interrupt(projectile.aiStyle);
		if((bits&1)!=0)projectile.Kill();
		if((bits&2)!=0){player.heldProj=-1;player.itemAnimation=0;player.itemTime=0;}
	}

	private static NativeProjectileAiContextInput TargetingInput(Projectile projectile,NativeProjectileAiContextInput input)
	{
		if(projectile.aiStyle!=99)return input;
		int t=projectile.type;input.YoyoLifetime=t>=0&&t<ProjectileID.Count?ProjectileID.Sets.YoyosLifeTimeMultiplier[t]:0f;
		Player local=Main.myPlayer>=0&&Main.myPlayer<Main.player.Length?Main.player[Main.myPlayer]:null;input.MyPlayerYoyoString=B(local!=null&&local.yoyoString);
		return input;
	}
}
