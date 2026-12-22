#!/usr/bin/env python3
"""Plan 72, 10b-9h2d: generate the field accessors of the native player visuals.

One table lists every Player / item / content-set field the native `player_visuals` module reads or writes (`UpdateVisibleAccessories`,
`UpdateVisibleAccessory`, `ItemIsVisuallyIncompatible`, `SetArmorEffectVisuals`, `ApplyArmorSoundAndDustChanges`, `ShouldDrawFootball`, the
PlayerFrame mount block and the hermes and football glue of unit 58). From it this script writes

  rust/crates/terraria_rs/src/player_visuals/fields.rs        the field ids (`pub const NAME: i32`) with the C# expression they stand for
  csharp/common/PortDiag/PlayerVisualFields.g.cs              `PlayerVisualFields.Get(p, d, f, a)` and `Set(p, f, a, v)`

so the two sides cannot drift. `p` is the player the method runs on, `d` the draw player (`SetArmorEffectVisuals(drawPlayer)`), `a` the
index argument of indexed fields. Getters return the value as an int (bool 0/1, float as its bits); setters cast to the field's declared type,
which the script reads from pristine Player.cs and checks.

usage: tools/gen-player-visuals.py [--check]
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RS = ROOT / 'rust/crates/terraria_rs/src/player_visuals/fields.rs'
CS = ROOT / 'csharp/common/PortDiag/PlayerVisualFields.g.cs'

# (name, kind i/b/f, C# getter expression, settable player field or None)
FIELDS = [
    # this player
    ('SHIELD', 'i', 'p.shield', 'shield'),
    ('C_SHIELD', 'i', 'p.cShield', 'cShield'),
    ('C_SHIELD_FALLBACK', 'i', 'p.cShieldFallback', None),
    ('EOC_DASH', 'i', 'p.eocDash', None),
    ('SHIELD_RAISED', 'b', 'p.shieldRaised', None),
    ('WINGS', 'i', 'p.wings', 'wings'),
    ('SHOE', 'i', 'p.shoe', 'shoe'),
    ('C_SHOE', 'i', 'p.cShoe', 'cShoe'),
    ('C_MOUNT', 'i', 'p.cMount', None),
    ('STRING_COLOR', 'i', 'p.stringColor', 'stringColor'),
    ('HANDON', 'i', 'p.handon', 'handon'),
    ('HANDOFF', 'i', 'p.handoff', 'handoff'),
    ('BACKPACK', 'i', 'p.backpack', 'backpack'),
    ('TAIL', 'i', 'p.tail', 'tail'),
    ('BACK', 'i', 'p.back', 'back'),
    ('FRONT', 'i', 'p.front', 'front'),
    ('WAIST', 'i', 'p.waist', 'waist'),
    ('NECK', 'i', 'p.neck', 'neck'),
    ('FACE_HEAD', 'i', 'p.faceHead', 'faceHead'),
    ('FACE_MASK', 'i', 'p.faceMask', 'faceMask'),
    ('FACE_FLOWER', 'i', 'p.faceFlower', 'faceFlower'),
    ('FACE', 'i', 'p.face', 'face'),
    ('BALLOON_FRONT', 'i', 'p.balloonFront', 'balloonFront'),
    ('BALLOON', 'i', 'p.balloon', 'balloon'),
    ('BEARD', 'i', 'p.beard', 'beard'),
    ('YORAIZ0R_EYE', 'i', 'p.yoraiz0rEye', 'yoraiz0rEye'),
    ('COAT', 'i', 'p.coat', 'coat'),
    ('YORAIZ0R_DARKNESS', 'b', 'p.yoraiz0rDarkness', 'yoraiz0rDarkness'),
    ('LEINFORS_HAIR', 'b', 'p.leinforsHair', 'leinforsHair'),
    ('HAS_FLOATING_TUBE', 'b', 'p.hasFloatingTube', 'hasFloatingTube'),
    ('HAS_UNICORN_HORN', 'b', 'p.hasUnicornHorn', 'hasUnicornHorn'),
    ('HAS_ANGEL_HALO', 'b', 'p.hasAngelHalo', 'hasAngelHalo'),
    ('HAS_RAINBOW_CURSOR', 'b', 'p.hasRainbowCursor', 'hasRainbowCursor'),
    ('MALE', 'b', 'p.Male', None),
    ('SITTING', 'b', 'p.sitting.isSitting', None),
    ('MOUNT_ACTIVE', 'b', 'p.mount.Active', None),
    ('MOUNT_TYPE', 'i', 'p.mount.Type', None),
    ('VEL_X', 'f', 'p.velocity.X', None),
    ('VEL_Y', 'f', 'p.velocity.Y', None),
    ('CENTER_X', 'f', 'p.Center.X', None),
    ('POS_Y', 'f', 'p.position.Y', None),
    ('HEIGHT', 'i', 'p.height', None),
    ('DIRECTION', 'i', 'p.direction', 'direction'),
    ('HIDE_VISIBLE', 'b', 'p.hideVisibleAccessory[a]', None),
    ('SLOT_USABLE', 'b', 'p.IsItemSlotUnlockedAndUsable(a)', None),
    ('OWNED_PROJ', 'i', 'p.ownedProjectileCounts[a]', None),
    ('HELD_TYPE', 'i', 'p.HeldItem.type', None),
    ('HELD_IS_FOOD', 'b', 'ItemID.Sets.IsFood[p.HeldItem.type]', None),
    ('COMPOSITE_BACK_ARM', 'b', 'p.compositeBackArm.enabled', None),
    ('HEAD', 'i', 'p.head', None),
    ('BODY', 'i', 'p.body', None),
    ('LEGS', 'i', 'p.legs', None),
    ('WEREWOLF', 'b', 'p.wereWolf', None),
    ('FORCE_WEREWOLF', 'b', 'p.forceWerewolf', None),
    ('HIDE_WOLF', 'b', 'p.hideWolf', None),
    ('BONE_ARMOR', 'b', 'p.boneArmor', 'boneArmor'),
    ('FROST_ARMOR', 'b', 'p.frostArmor', 'frostArmor'),
    ('HAS_FOOTBALL', 'b', 'p.hasFootball', None),
    ('PULLEY', 'b', 'p.pulley', None),
    ('ITEM_ANIMATION', 'i', 'p.itemAnimation', None),
    ('DRAWING_FOOTBALL', 'b', 'p.drawingFootball', 'drawingFootball'),
    ('FX_SHADOW', 'b', 'p.armorEffectDrawShadow', 'armorEffectDrawShadow'),
    ('FX_SHADOW_SUBTLE', 'b', 'p.armorEffectDrawShadowSubtle', 'armorEffectDrawShadowSubtle'),
    ('FX_SHADOW_LOKIS', 'b', 'p.armorEffectDrawShadowLokis', 'armorEffectDrawShadowLokis'),
    ('FX_OUTLINES', 'b', 'p.armorEffectDrawOutlines', 'armorEffectDrawOutlines'),
    ('FX_OUTLINES_FORBIDDEN', 'b', 'p.armorEffectDrawOutlinesForbidden', 'armorEffectDrawOutlinesForbidden'),
    ('FX_SHADOW_BASILISK', 'b', 'p.armorEffectDrawShadowBasilisk', 'armorEffectDrawShadowBasilisk'),
    ('FX_SHADOW_EOC_SHIELD', 'b', 'p.armorEffectDrawShadowEOCShield', 'armorEffectDrawShadowEOCShield'),
    ('SOCIAL_GHOST', 'b', 'p.socialGhost', 'socialGhost'),
    ('JUMP', 'i', 'p.jump', None),
    ('CONTROL_JUMP', 'b', 'p.controlJump', None),
    ('WET', 'b', 'p.wet', None),
    ('MOUNT_RUNNING_GRACE', 'i', 'p.mount.RunningGraceTime', None),
    ('MOUNT_FLY_TIME', 'i', 'p.mount.FlyTime', None),
    # 10b-9h2e (player_misc): ChangeDir, RemoveAllGrapplingHooks, QuickMinecart, CanMount, the chest events
    ('PULLEY_DIR', 'i', 'p.pulleyDir', 'pulleyDir'),
    ('POS_X', 'f', 'p.position.X', None),
    ('WIDTH', 'i', 'p.width', None),
    ('WHO_AM_I', 'i', 'p.whoAmI', None),
    ('MY_PLAYER', 'i', 'Main.myPlayer', None),
    ('NET_MODE', 'i', 'Main.netMode', None),
    ('CAMERA_X', 'f', 'Main.cameraX', None),
    ('BACK_ARM_ROT', 'f', 'p.compositeBackArm.rotation', None),
    ('FRONT_ARM_ROT', 'f', 'p.compositeFrontArm.rotation', None),
    ('ITEM_ROTATION', 'f', 'p.itemRotation', 'itemRotation'),
    ('ITEM_LOCATION_X', 'f', 'p.itemLocation.X', None),
    ('MOUNTED_CENTER_X', 'f', 'p.MountedCenter.X', None),
    ('CENTER_Y', 'f', 'p.Center.Y', None),
    ('GRAPPLING', 'i', 'p.grappling[a]', None),
    ('GRAP_COUNT', 'i', 'p.grapCount', 'grapCount'),
    ('OLD_STYLE_PARKOUR', 'b', 'p.oldStyleParkour', None),
    ('DRIPPING', 'b', 'p.dripping', None),
    ('HARD_MODE', 'b', 'Main.hardMode', None),
    ('CRIMSON', 'b', 'WorldGen.crimson', None),
    ('MAX_TILES_X', 'i', 'Main.maxTilesX', None),
    ('MAX_TILES_Y', 'i', 'Main.maxTilesY', None),
    ('SET_MOUNT_CART', 'b', 'MountID.Sets.Cart[a]', None),
    ('SET_MOUNT_HOOKS', 'b', 'MountID.Sets.CanUseHooks[a]', None),
    ('SET_TILE_ROPE', 'b', 'Main.tileRope[a]', None),
    ('SET_PLATFORMS', 'b', 'TileID.Sets.Platforms[a]', None),
    ('SET_BASIC_CHEST', 'b', 'TileID.Sets.BasicChest[a]', None),
    # the armour slot's item (GetEffectiveArmor(a))
    ('ITEM_TYPE', 'i', 'p.GetEffectiveArmor(a).type', None),
    ('ITEM_SHIELD_SLOT', 'i', 'p.GetEffectiveArmor(a).shieldSlot', None),
    ('ITEM_WING_SLOT', 'i', 'p.GetEffectiveArmor(a).wingSlot', None),
    ('ITEM_STRING_COLOR', 'i', 'p.GetEffectiveArmor(a).stringColor', None),
    ('ITEM_HAND_ON', 'i', 'p.GetEffectiveArmor(a).handOnSlot', None),
    ('ITEM_HAND_OFF', 'i', 'p.GetEffectiveArmor(a).handOffSlot', None),
    ('ITEM_BACK', 'i', 'p.GetEffectiveArmor(a).backSlot', None),
    ('ITEM_FRONT', 'i', 'p.GetEffectiveArmor(a).frontSlot', None),
    ('ITEM_SHOE', 'i', 'p.GetEffectiveArmor(a).shoeSlot', None),
    ('ITEM_WAIST', 'i', 'p.GetEffectiveArmor(a).waistSlot', None),
    ('ITEM_NECK', 'i', 'p.GetEffectiveArmor(a).neckSlot', None),
    ('ITEM_FACE', 'i', 'p.GetEffectiveArmor(a).faceSlot', None),
    ('ITEM_BALLOON', 'i', 'p.GetEffectiveArmor(a).balloonSlot', None),
    ('ITEM_BEARD', 'i', 'p.GetEffectiveArmor(a).beardSlot', None),
    ('ITEM_HEAD_SLOT', 'i', 'p.GetEffectiveArmor(a).headSlot', None),
    ('ITEM_BODY_SLOT', 'i', 'p.GetEffectiveArmor(a).bodySlot', None),
    ('ITEM_LEG_SLOT', 'i', 'p.GetEffectiveArmor(a).legSlot', None),
    # the draw player
    ('D_HEAD', 'i', 'd.head', None),
    ('D_BODY', 'i', 'd.body', None),
    ('D_LEGS', 'i', 'd.legs', None),
    ('D_MOUNT_ACTIVE', 'b', 'd.mount.Active', None),
    ('D_MOUNT_TYPE', 'i', 'd.mount.Type', None),
    ('D_VEL_X', 'f', 'd.velocity.X', None),
    ('D_VEL_Y', 'f', 'd.velocity.Y', None),
    ('D_SLIME_DONT_HYPER_JUMP', 'b', 'd.SlimeDontHyperJump', None),
    ('D_MOUNT_DASH_SPEED', 'f', 'd.mount.DashSpeed', None),
    ('D_MOUNT_RUN_SPEED', 'f', 'd.mount.RunSpeed', None),
    ('D_DOWN_DASH', 'b', 'd.isPerformingJump_DownDash', None),
    ('D_EOC_DASH', 'i', 'd.eocDash', None),
    ('D_DASH_DELAY', 'i', 'd.dashDelay', None),
    ('D_DYE', 'i', 'd.GetEffectiveDye(a).dye', None),
    ('D_STONED', 'b', 'd.stoned', None),
    ('D_STEALTH', 'f', 'd.stealth', None),
    # content sets
    ('SET_BACK_TAIL', 'b', 'ArmorIDs.Back.Sets.DrawInTailLayer[a]', None),
    ('SET_BACK_BACKPACK', 'b', 'ArmorIDs.Back.Sets.DrawInBackpackLayer[a]', None),
    ('BACK_COUNT', 'i', 'ArmorIDs.Back.Count', None),
    ('SET_LEGS_FROG', 'b', 'ArmorIDs.Legs.Sets.IncompatibleWithFrogLeg[a]', None),
    ('SET_SHOE_M2F', 'i', 'ArmorIDs.Shoe.Sets.MaleToFemaleID[a]', None),
    ('SET_FACE_HEAD', 'b', 'ArmorIDs.Face.Sets.DrawInFaceHeadLayer[a]', None),
    ('SET_FACE_MASK', 'b', 'ArmorIDs.Face.Sets.DrawInFaceMaskLayer[a]', None),
    ('SET_FACE_FLOWER', 'b', 'ArmorIDs.Face.Sets.DrawInFaceFlowerLayer[a]', None),
    ('SET_BALLOON_FRONT', 'b', 'ArmorIDs.Balloon.Sets.DrawInFrontOfBackArmLayer[a]', None),
]

# Settable fields outside Player (the hermes step sound of unit 58's glue), with their C# assignment.
EXTRA_SET = [
    ('HERMES_SOUND_TYPE', 'p.hermesStepSound.SoundType = v'),
    ('HERMES_SOUND_STYLE', 'p.hermesStepSound.SoundStyle = v'),
    ('HERMES_COOLDOWN', 'p.hermesStepSound.IntendedCooldown = v'),
    ('SET_POS_X', 'p.position = new Microsoft.Xna.Framework.Vector2(F(v), p.position.Y)'),
    ('SET_CAMERA_X', 'Main.cameraX = F(v)'),
    ('SET_BACK_ARM_ROT', 'p.compositeBackArm.rotation = F(v)'),
    ('SET_FRONT_ARM_ROT', 'p.compositeFrontArm.rotation = F(v)'),
    ('SET_ITEM_LOCATION_X', 'p.itemLocation.X = F(v)'),
    ('SET_GRAPPLING', 'p.grappling[a] = v'),
]


def declared_types():
    src = (ROOT / 'pristine/Terraria/Player.cs').read_text(encoding='utf-8-sig') + (ROOT / 'pristine/Terraria/Entity.cs').read_text(encoding='utf-8-sig')
    out = {}
    for _, _, _, field in FIELDS:
        if field is None:
            continue
        m = re.search(r'\n\tpublic (\w+) ' + re.escape(field) + r'( =|;)', src)
        if not m:
            raise SystemExit('gen-player-visuals: no declaration of Player.' + field + ' (Player.cs, Entity.cs)')
        out[field] = m.group(1)
    return out


def generate():
    types = declared_types()
    rs = ['//! Generated by tools/gen-player-visuals.py: the field ids of the native player visuals (plan 72 10b-9h2d). Do not edit; regenerate.',
          '#![allow(dead_code)]', '']
    get = []
    set_ = []
    n = 0
    for name, kind, expr, field in FIELDS:
        n += 1
        rs.append('/// `%s` (%s%s).' % (expr, {'i': 'int', 'b': 'bool', 'f': 'float bits'}[kind], ', settable' if field else ''))
        rs.append('pub const %s: i32 = %d;' % (name, n))
        if kind == 'b':
            g = '(%s) ? 1 : 0' % expr
        elif kind == 'f':
            g = 'Bits(%s)' % expr
        else:
            g = '(int)(%s)' % expr
        get.append('\t\tcase %d: return %s; // %s' % (n, g, name))
        if field:
            t = types[field]
            if t == 'bool':
                set_.append('\t\tcase %d: p.%s = v != 0; return; // %s' % (n, field, name))
            elif t in ('int',):
                set_.append('\t\tcase %d: p.%s = v; return; // %s' % (n, field, name))
            elif t == 'float':
                set_.append('\t\tcase %d: p.%s = F(v); return; // %s' % (n, field, name))
            else:
                set_.append('\t\tcase %d: p.%s = (%s)v; return; // %s' % (n, field, t, name))
    for name, assign in EXTRA_SET:
        n += 1
        rs.append('/// `%s` (settable).' % assign)
        rs.append('pub const %s: i32 = %d;' % (name, n))
        set_.append('\t\tcase %d: %s; return; // %s' % (n, assign, name))
    cs = ['// Generated by tools/gen-player-visuals.py: the field accessors of the native player visuals (plan 72 10b-9h2d). Do not edit; regenerate.',
          'using System;', 'using Terraria.ID;', '', 'namespace Terraria.PortDiag;', '',
          'internal static unsafe class PlayerVisualFields', '{',
          '\tprivate static int Bits(float f) => *(int*)&f;', '\tprivate static float F(int v) => *(float*)&v;', '',
          '\t/// Field `f` (index `a`) of player `p` / draw player `d`, as an int (bool 0/1, float as its bits).',
          '\tinternal static int Get(Player p, Player d, int f, int a)', '\t{', '\t\tswitch (f)', '\t\t{'] + get + [
          '\t\tdefault: throw new InvalidOperationException("unknown player visual field " + f);', '\t\t}', '\t}', '',
          '\t/// Sets field `f` of player `p` to `v` (cast to the field\'s declared type).',
          '\tinternal static void Set(Player p, int f, int a, int v)', '\t{', '\t\tswitch (f)', '\t\t{'] + set_ + [
          '\t\tdefault: throw new InvalidOperationException("player visual field " + f + " is not settable");', '\t\t}', '\t}', '}', '']
    return '\n'.join(rs) + '\n', '\n'.join(cs)


def main():
    rs, cs = generate()
    if '--check' in sys.argv:
        ok = RS.exists() and RS.read_text() == rs and CS.exists() and CS.read_text() == cs
        print('gen-player-visuals: ' + ('up to date' if ok else 'out of date (run tools/gen-player-visuals.py)'))
        return 0 if ok else 1
    RS.parent.mkdir(parents=True, exist_ok=True)
    RS.write_text(rs)
    CS.write_text(cs)
    print('gen-player-visuals: wrote %s and %s (%d fields)' % (RS, CS, len(FIELDS) + len(EXTRA_SET)))
    return 0


if __name__ == '__main__':
    sys.exit(main())
