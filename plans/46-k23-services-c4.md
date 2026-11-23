# Plan: P23-FINAL-C4 — replace opaque K23 services 1, 6, 7 and 11

> `plans/41-projectile-sliced-roadmap.md` row **P23-FINAL-C4**. One row, then stop.
> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## What is left in the opaque set

`ReferenceK23Service` (`csharp/common/PortDiag/ProjectileBridge.cs:822`) handles services 2, 3, 4, 5
and 10 natively; everything else falls through to `projectile.KillK23Service(service,argument)`, where
C# still makes gameplay decisions. C4 takes four of the remaining six. C5 takes 8 and 9, then
`P23-FINAL-C` closes ABI 23.

The four are lopsided — two are one-liners, two are real:

| Service | Size | Content |
|---|---|---|
| 6 | 106 ch | `Main.player[owner].mount.UseAbility(player, position, toggleOn:false)` |
| 7 | 68 ch | `Main.player[owner].mount.StopAbilityCharge()` |
| 1 | 1,117 ch | Lunar pillar shield decrement |
| 11 | ~700 ch | area buff to the local player and town NPCs |

## Service 1 — cross-entity global state

A nested switch on `Main.npc[(int)ai[0]].type` over the four pillar NPCs (**517, 422, 507, 493**).
For each: if the matching `NPC.ShieldStrengthTower*` static is non-zero, set that NPC's `ai[3] = 1f`;
then decrement the static through `MathHelper.Clamp(value - 1, 0f, NPC.ShieldStrengthTowerMax)`.

**Rust should own:** the NPC-type selection, the non-zero test, the `ai[3]` decision, and the clamp
arithmetic. The packed input is the NPC's type and index (from `ai[0]`) plus the four shield statics
and the max. The managed side applies the resulting values.

Note the ordering: the `ai[3]` write is gated on the **pre-decrement** value. Preserve that.

## Service 11 — area buff

Two independent effects, in order:

1. If `Main.player[Main.myPlayer]` is `active && !dead` and its rect intersects the projectile's
   rect → buff 25 for 3659 ticks. Note this already routes through
   `ProjectileBridge.ReferencePlayerBuff`, so the tape exists.
2. If `Main.netMode != 1`, scan all NPC slots: `active && townNPC && rect intersects` →
   `AddBuff(25, 3659)`.

**Rust should own:** both intersection tests, the `netMode` gate, the town-NPC filter, the iteration
order, and the buff identity and duration. The packed input is the projectile rect plus the local
player's state and rect, and the NPC slots' active/townNPC/rect. The managed side applies the buffs.

The player half can reuse the existing buff tape; the town-NPC half needs an ordered command, since
the order of `AddBuff` calls across slots is observable.

## Services 6 and 7 — host effects with no decision

One call each on the owner's mount. **Rust decides whether and with what arguments; the call stays
managed behind a tape.** Nearly free, and they should not be inflated into anything larger.

## Acceptance

The standing bar, plus the two lessons from the LAB rows:

1. Focused guarded pair (`PROJECTILE_LAB_GUARD=1`) byte-identical between shadow and `RUST_LIVE=1`,
   matching baseline tick 0, **zero unsupported paths, zero mismatches, zero leaks**.
2. **Nonzero targeted coverage per service** — state the call count for each of 1, 6, 7 and 11
   separately. A zero-call path is not acceptance, and four services sharing one number hides three
   of them.
3. A focused Rust test per service.
4. Full Rust suite; Rust, server and host builds at zero errors; `projectile-lifecycle` a zero-edit
   fixed point in both private trees.
5. Save pre-set captured **before** the row; post-set compared against it.
6. **If a reintroduced defect produces no guard report, that is a finding, not a pass** — establish
   whether the guard does not cover the path or the defect is not reachable there, and say which.
7. **Check the conditions, not just the call site.** Twice now a construct has looked live and been
   inert because of a flag or a null set elsewhere (`Main.NoPooling`, `Main.Achievements`). Before
   claiming a service's state is reachable in the server build, probe it.

## Do not

- Begin C5 or `P23-FINAL-C`.
- Inflate services 6 and 7 beyond a decision plus a taped call.
- Weaken `KillCommonSweep`, the LAB-001 guard, or the LAB-002 repair.
- Commit, unless the operator asks.

## Report back

Per service: what Rust now owns, the packed input, the call count in the focused pair, and the test.
Plus builds, fixed points, guard result, baseline identity and the before/after save hashes. Name
anything you could not reach and why.
