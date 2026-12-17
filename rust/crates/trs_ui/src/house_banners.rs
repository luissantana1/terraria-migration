//! `Main.DrawInterface_7_TownNPCHouseBanners` and `Main.DrawNPCHousesInWorld` (Main.cs 41592-41715, layer "Vanilla: Town NPC House
//! Banners"), as draw records plus out events (plan 70, `## 8i follow-up status`).
//!
//! Caller inputs ([`BannerInput`]): the NPC rows (active, town NPC, homeless, home tile, type, `housingCategory`, head index and
//! size), the `TownManager` occupant lookup (`AddOccupantsToList`), the tile probe, `Lighting.GetColor`, the equipment page and
//! the gamepad icon flags, the camera, the mouse and the housing cursor. Client-kept state: none. Out events ([`BannerEvent`]):
//! the hover text request (`MouseText(Lang.GetNPCHouseBannerText)`), the right-click kick out (`WorldGen.kickOut`, sound 12) and
//! the `mouseRightRelease` write. The gamepad link points are not ported (decision 127): the housing cursor is an input.
//! `List<int>.Sort(NPCBannerSorter)` is `.NET`'s introsort (unstable above 16 entries): [`dotnet_sort`] reproduces it.

use crate::layer_draws::{LayerDraw, FX_FLIP_VERTICALLY, FX_NONE};

/// One NPC row (`Main.npc[index]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BannerNpc {
    pub active: bool,
    pub town_npc: bool,
    pub homeless: bool,
    pub home_tile_x: i32,
    pub home_tile_y: i32,
    pub npc_type: i32,
    /// `NPC.housingCategory`.
    pub housing_category: i32,
    /// `TownNPCProfiles.GetHeadIndexSafe(npc)` and the size of `TextureAssets.NpcHead[index]`.
    pub head_index: i32,
    pub head_size: [i32; 2],
}

/// What the banner scan reads of `Main.tile[x, y]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileProbe {
    /// The tile is not null.
    pub exists: bool,
    /// `active() && Main.tileSolid[type]`.
    pub solid: bool,
    /// `type == 19` (a platform; the C# does not test `active`).
    pub is_platform: bool,
}

pub struct BannerInput<'a> {
    /// `Main.EquipPage`, `UILinkPointNavigator.Shortcuts.NPCS_IconsDisplay`, `PlayerInput.UsingGamepad`.
    pub equip_page: i32,
    pub npcs_icons_display: bool,
    pub using_gamepad: bool,
    /// `Main.screenPosition`, `Main.screenHeight`, `player.gravDir`.
    pub screen_position: [f32; 2],
    pub screen_height: i32,
    pub grav_dir: f32,
    /// `Main.mouseX`, `Main.mouseY`, `mouseRight`, `mouseRightRelease`.
    pub mouse: [i32; 2],
    pub mouse_right: bool,
    pub mouse_right_release: bool,
    /// `PlayerInput.ControllerHousingCursorActive` with `HousingWorldPosition`.
    pub housing_cursor: Option<[f32; 2]>,
    /// The size of `TextureAssets.HouseBanner`.
    pub banner_size: [i32; 2],
    pub npcs: &'a [BannerNpc],
    /// `WorldGen.TownManager.AddOccupantsToList(x, y, list)`: the NPC types housed at the tile.
    pub occupants: &'a dyn Fn(i32, i32) -> Vec<i32>,
    pub tile: &'a dyn Fn(i32, i32) -> TileProbe,
    /// `Lighting.GetColor(x, y)`.
    pub light: &'a dyn Fn(i32, i32) -> [u8; 4],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BannerEvent {
    /// `MouseText(Lang.GetNPCHouseBannerText(npc, bannerStyle), 0, 0)`; `reserved` is `bannerStyle == 1` ("Game.ReservedForNPC").
    MouseText { npc_index: usize, npc_type: i32, reserved: bool },
    /// `WorldGen.kickOut(npcIndex)`.
    KickOut { npc_index: usize },
    /// `SoundEngine.PlaySound(id)`.
    PlaySound(i32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BannerOut {
    pub draws: Vec<LayerDraw>,
    /// `NPCS_HoveredBanner` (-2 when reset, then the hovered NPC index); `None` when the layer did not run.
    pub hovered_banner: Option<i32>,
    pub events: Vec<BannerEvent>,
    /// `Main.mouseRightRelease` after the layer.
    pub mouse_right_release: bool,
}

/// `System.Collections.Generic.ArraySortHelper<T>.IntroSort` (the sort `List<T>.Sort(Comparison)` runs).
pub fn dotnet_sort<T: Clone>(keys: &mut [T], cmp: &dyn Fn(&T, &T) -> i32) {
    let n = keys.len();
    if n < 2 {
        return;
    }
    let depth = 2 * (usize::BITS - 1 - n.leading_zeros()) as i32;
    intro_sort(keys, 0, n as isize - 1, depth, cmp);
}

fn swap_if_greater<T: Clone>(k: &mut [T], i: isize, j: isize, cmp: &dyn Fn(&T, &T) -> i32) {
    if i != j && cmp(&k[i as usize], &k[j as usize]) > 0 {
        k.swap(i as usize, j as usize);
    }
}

fn intro_sort<T: Clone>(k: &mut [T], lo: isize, mut hi: isize, mut depth: i32, cmp: &dyn Fn(&T, &T) -> i32) {
    while hi > lo {
        let size = hi - lo + 1;
        if size <= 16 {
            if size == 2 {
                swap_if_greater(k, lo, hi, cmp);
                return;
            }
            if size == 3 {
                swap_if_greater(k, lo, hi - 1, cmp);
                swap_if_greater(k, lo, hi, cmp);
                swap_if_greater(k, hi - 1, hi, cmp);
                return;
            }
            insertion_sort(k, lo, hi, cmp);
            return;
        }
        if depth == 0 {
            heap_sort(k, lo, hi, cmp);
            return;
        }
        depth -= 1;
        let p = pick_pivot_and_partition(k, lo, hi, cmp);
        intro_sort(k, p + 1, hi, depth, cmp);
        hi = p - 1;
    }
}

fn pick_pivot_and_partition<T: Clone>(k: &mut [T], lo: isize, hi: isize, cmp: &dyn Fn(&T, &T) -> i32) -> isize {
    let middle = lo + ((hi - lo) >> 1);
    swap_if_greater(k, lo, middle, cmp);
    swap_if_greater(k, lo, hi, cmp);
    swap_if_greater(k, middle, hi, cmp);
    let pivot = k[middle as usize].clone();
    k.swap(middle as usize, (hi - 1) as usize);
    let (mut left, mut right) = (lo, hi - 1);
    while left < right {
        loop {
            left += 1;
            if !(cmp(&k[left as usize], &pivot) < 0) {
                break;
            }
        }
        loop {
            right -= 1;
            if !(cmp(&pivot, &k[right as usize]) < 0) {
                break;
            }
        }
        if left >= right {
            break;
        }
        k.swap(left as usize, right as usize);
    }
    if left != hi - 1 {
        k.swap(left as usize, (hi - 1) as usize);
    }
    left
}

fn insertion_sort<T: Clone>(k: &mut [T], lo: isize, hi: isize, cmp: &dyn Fn(&T, &T) -> i32) {
    for i in lo..hi {
        let t = k[(i + 1) as usize].clone();
        let mut j = i;
        while j >= lo && cmp(&t, &k[j as usize]) < 0 {
            k[(j + 1) as usize] = k[j as usize].clone();
            j -= 1;
        }
        k[(j + 1) as usize] = t;
    }
}

fn heap_sort<T: Clone>(k: &mut [T], lo: isize, hi: isize, cmp: &dyn Fn(&T, &T) -> i32) {
    let n = hi - lo + 1;
    let mut i = n / 2;
    while i >= 1 {
        down_heap(k, i, n, lo, cmp);
        i -= 1;
    }
    let mut i = n;
    while i > 1 {
        k.swap(lo as usize, (lo + i - 1) as usize);
        down_heap(k, 1, i - 1, lo, cmp);
        i -= 1;
    }
}

fn down_heap<T: Clone>(k: &mut [T], mut i: isize, n: isize, lo: isize, cmp: &dyn Fn(&T, &T) -> i32) {
    let d = k[(lo + i - 1) as usize].clone();
    while i <= n / 2 {
        let mut child = 2 * i;
        if child < n && cmp(&k[(lo + child - 1) as usize], &k[(lo + child) as usize]) < 0 {
            child += 1;
        }
        if !(cmp(&d, &k[(lo + child - 1) as usize]) < 0) {
            break;
        }
        k[(lo + i - 1) as usize] = k[(lo + child - 1) as usize].clone();
        i = child;
    }
    k[(lo + i - 1) as usize] = d;
}

/// `NPCBannerSorter`: `-npc[a].housingCategory.CompareTo(npc[b].housingCategory)`.
fn banner_sorter(npcs: &[BannerNpc], a: usize, b: usize) -> i32 {
    let (x, y) = (npcs[a].housing_category, npcs[b].housing_category);
    -(if x < y { -1 } else if x > y { 1 } else { 0 })
}

/// `DrawInterface_7_TownNPCHouseBanners` (the gate) and `DrawNPCHousesInWorld`.
pub fn house_banners(i: &BannerInput) -> BannerOut {
    let mut out = BannerOut { mouse_right_release: i.mouse_right_release, ..Default::default() };
    if i.equip_page != 1 && (!i.npcs_icons_display || !i.using_gamepad) {
        return out;
    }
    let listed = |n: &BannerNpc| n.active && n.town_npc && !n.homeless && n.home_tile_x > 0 && n.home_tile_y > 0 && n.npc_type != 37;
    let mut list: Vec<usize> = (0..i.npcs.len()).filter(|&k| listed(&i.npcs[k])).collect();
    dotnet_sort(&mut list, &|a, b| banner_sorter(i.npcs, *a, *b));
    out.hovered_banner = Some(-2);
    let (sx, sy) = (i.screen_position[0] as i32, i.screen_position[1] as i32);
    for j in 0..list.len() {
        let idx = list[j];
        let n = i.npcs[idx];
        if !listed(&n) {
            continue;
        }
        let mut num2 = 0;
        let category = n.housing_category;
        let home_x = n.home_tile_x;
        let mut num3 = n.home_tile_y - 1;
        if (i.occupants)(home_x, num3 + 1).contains(&n.npc_type) {
            num2 = 1;
        }
        let mut num4 = 0;
        let mut k = list.len() as isize - 1;
        while k > j as isize {
            let o = &i.npcs[list[k as usize]];
            if o.home_tile_x == home_x && o.home_tile_y == num3 + 1 {
                num4 += 1;
            }
            k -= 1;
        }
        let num7 = num4 * 26;
        if !(i.tile)(home_x, num3).exists {
            continue;
        }
        let mut flag = false;
        while !(i.tile)(home_x, num3).solid {
            num3 -= 1;
            if num3 < 10 {
                break;
            }
            if !(i.tile)(home_x, num3).exists {
                flag = true;
                break;
            }
        }
        if flag {
            continue;
        }
        let num8 = 8;
        let mut num9 = 18;
        if (i.tile)(home_x, num3).is_platform {
            num9 -= 8;
        }
        num3 += 1;
        let mut num10 = 0;
        let mut num11 = (num3 * 16) as f32;
        num11 += num7 as f32;
        let mut effects = FX_NONE;
        let (fw, fh) = (i.banner_size[0] / 2, i.banner_size[1] / 2);
        let mut frame = [0, 0, fw, fh];
        if num2 > 0 {
            frame[0] += fw * num2;
        }
        if category > 0 {
            frame[1] += fh * category;
        }
        if i.grav_dir == -1.0 {
            num11 -= i.screen_position[1];
            num11 = i.screen_position[1] + i.screen_height as f32 - num11;
            num11 -= fh as f32;
            effects = FX_FLIP_VERTICALLY;
            num10 = 4;
        }
        let light = (i.light)(home_x, num3);
        out.draws.push(LayerDraw::Sprite {
            tex: "Images/UI/House_Banner".to_string(),
            src: Some(frame),
            pos: [(home_x * 16 - sx + num8) as f32, num11 - sy as f32 + num9 as f32 + num10 as f32],
            color: light,
            rotation: 0.0,
            origin: [(fw / 2) as f32, (fh / 2) as f32],
            scale: [1.0, 1.0],
            effects,
        });
        let (hw, hh) = (n.head_size[0], n.head_size[1]);
        let mut scale = 1.0f32;
        let big = if hw <= hh { hh as f32 } else { hw as f32 };
        if big > 24.0 {
            scale = 24.0 / big;
        }
        out.draws.push(LayerDraw::Sprite {
            tex: format!("Images/NPC_Head_{}", n.head_index),
            src: Some([0, 0, hw, hh]),
            pos: [(home_x * 16 - sx + num8) as f32, num11 - sy as f32 + num9 as f32 + 2.0],
            color: light,
            rotation: 0.0,
            origin: [(hw / 2) as f32, (hh / 2) as f32],
            scale: [scale, scale],
            effects,
        });
        let hx = home_x * 16 - sx + num8 - fw / 2;
        let hy = num11 as i32 - sy + 4;
        let num13 = -8;
        if let Some(c) = i.housing_cursor {
            let v = [c[0] - i.screen_position[0], c[1] - i.screen_position[1]];
            if v[0] >= hx as f32 && v[0] <= (hx + fw) as f32 && v[1] >= hy as f32 && v[1] <= (hy + fh + num13) as f32 {
                out.hovered_banner = Some(idx as i32);
            }
        } else if i.mouse[0] >= hx && i.mouse[0] <= hx + fw && i.mouse[1] >= hy && i.mouse[1] <= hy + fh + num13 {
            out.events.push(BannerEvent::MouseText { npc_index: idx, npc_type: n.npc_type, reserved: num2 == 1 });
            if out.mouse_right_release && i.mouse_right {
                out.mouse_right_release = false;
                out.events.push(BannerEvent::KickOut { npc_index: idx });
                out.events.push(BannerEvent::PlaySound(12));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npc(t: i32, hx: i32, hy: i32, cat: i32) -> BannerNpc {
        BannerNpc { active: true, town_npc: true, homeless: false, home_tile_x: hx, home_tile_y: hy, npc_type: t, housing_category: cat, head_index: t, head_size: [24, 28] }
    }

    fn ground(_: i32, y: i32) -> TileProbe {
        TileProbe { exists: true, solid: y >= 100, is_platform: false }
    }

    fn run<'a>(npcs: &'a [BannerNpc], mouse: [i32; 2], occ: &'a dyn Fn(i32, i32) -> Vec<i32>) -> BannerOut {
        house_banners(&BannerInput {
            equip_page: 1,
            npcs_icons_display: false,
            using_gamepad: false,
            screen_position: [1000.0, 1500.0],
            screen_height: 1080,
            grav_dir: 1.0,
            mouse,
            mouse_right: true,
            mouse_right_release: true,
            housing_cursor: None,
            banner_size: [60, 80],
            npcs,
            occupants: occ,
            tile: &ground,
            light: &|_, _| [200, 200, 200, 255],
        })
    }

    #[test]
    fn the_gate_needs_the_housing_page_or_the_gamepad_icons() {
        let npcs = [npc(17, 100, 101, 0)];
        let o = house_banners(&BannerInput { equip_page: 0, ..base(&npcs) });
        assert!(o.draws.is_empty() && o.hovered_banner.is_none());
    }

    fn base<'a>(npcs: &'a [BannerNpc]) -> BannerInput<'a> {
        BannerInput {
            equip_page: 1,
            npcs_icons_display: false,
            using_gamepad: false,
            screen_position: [1000.0, 1500.0],
            screen_height: 1080,
            grav_dir: 1.0,
            mouse: [-1, -1],
            mouse_right: false,
            mouse_right_release: true,
            housing_cursor: None,
            banner_size: [60, 80],
            npcs,
            occupants: &|_, _| vec![],
            tile: &ground,
            light: &|_, _| [1, 2, 3, 255],
        }
    }

    #[test]
    fn one_npc_draws_the_banner_and_its_head_over_the_ground_tile() {
        let npcs = [npc(17, 100, 101, 0)];
        let o = run(&npcs, [-1, -1], &|_, _| vec![]);
        assert_eq!(o.draws.len(), 2);
        assert_eq!(o.hovered_banner, Some(-2));
        // The scan walks up from tile y 100 (solid) so the banner sits at tile 101: num11 = 101 * 16 = 1616.
        if let LayerDraw::Sprite { pos, src, origin, .. } = &o.draws[0] {
            assert_eq!(*src, Some([0, 0, 30, 40]));
            assert_eq!(*origin, [15.0, 20.0]);
            assert_eq!(*pos, [(1600 - 1000 + 8) as f32, 1616.0 - 1500.0 + 18.0]);
        } else {
            panic!()
        }
        // The head is 24 x 28: scaled by 24 / 28.
        if let LayerDraw::Sprite { scale, tex, .. } = &o.draws[1] {
            assert_eq!(tex, "Images/NPC_Head_17");
            assert_eq!(scale[0], 24.0 / 28.0);
        } else {
            panic!()
        }
    }

    #[test]
    fn an_occupant_selects_the_second_banner_column_and_a_category_the_second_row() {
        let npcs = [npc(22, 100, 101, 1)];
        let o = run(&npcs, [-1, -1], &|x, y| if (x, y) == (100, 101) { vec![22] } else { vec![] });
        if let LayerDraw::Sprite { src, .. } = &o.draws[0] {
            assert_eq!(*src, Some([30, 40, 30, 40]));
        } else {
            panic!()
        }
    }

    #[test]
    fn two_npcs_at_one_home_stack_by_26_pixels() {
        let npcs = [npc(17, 100, 101, 0), npc(18, 100, 101, 0)];
        let o = run(&npcs, [-1, -1], &|_, _| vec![]);
        assert_eq!(o.draws.len(), 4);
        let y = |d: &LayerDraw| if let LayerDraw::Sprite { pos, .. } = d { pos[1] } else { 0.0 };
        // Equal categories keep list order (insertion sort); the first banner has one NPC after it and is raised by 26 px lower.
        assert_eq!(y(&o.draws[0]) - y(&o.draws[2]), 26.0);
    }

    #[test]
    fn reversed_gravity_flips_vertically_and_moves_down_by_four() {
        let npcs = [npc(17, 100, 101, 0)];
        let o = house_banners(&BannerInput { grav_dir: -1.0, ..base(&npcs) });
        if let LayerDraw::Sprite { effects, pos, .. } = &o.draws[0] {
            assert_eq!(*effects, FX_FLIP_VERTICALLY);
            // num11 = 1500 + 1080 - (1616 - 1500) - 40 = 2424; y = 2424 - 1500 + 18 + 4.
            assert_eq!(pos[1], 2424.0 - 1500.0 + 18.0 + 4.0);
        } else {
            panic!()
        }
    }

    #[test]
    fn hovering_asks_for_the_name_and_a_right_click_kicks_out() {
        let npcs = [npc(17, 100, 101, 0)];
        // The hit box: x 1600 - 1000 + 8 - 15 = 593 .. 623, y 1616 - 1500 + 4 = 120 .. 120 + 40 - 8.
        let o = run(&npcs, [600, 130], &|_, _| vec![]);
        assert_eq!(o.events, vec![BannerEvent::MouseText { npc_index: 0, npc_type: 17, reserved: false }, BannerEvent::KickOut { npc_index: 0 }, BannerEvent::PlaySound(12)]);
        assert!(!o.mouse_right_release);
        let miss = run(&npcs, [600, 200], &|_, _| vec![]);
        assert!(miss.events.is_empty() && miss.mouse_right_release);
    }

    #[test]
    fn the_housing_cursor_sets_the_hovered_banner_instead_of_the_mouse() {
        let npcs = [npc(17, 100, 101, 0)];
        let o = house_banners(&BannerInput { housing_cursor: Some([1000.0 + 600.0, 1500.0 + 130.0]), mouse: [600, 130], ..base(&npcs) });
        assert_eq!(o.hovered_banner, Some(0));
        assert!(o.events.is_empty());
    }

    #[test]
    fn filtered_npcs_are_skipped() {
        let mut a = npc(37, 100, 101, 0);
        let mut b = npc(17, 100, 101, 0);
        b.homeless = true;
        a.town_npc = true;
        let npcs = [a, b];
        assert!(run(&npcs, [-1, -1], &|_, _| vec![]).draws.is_empty());
    }

    #[test]
    fn the_sort_is_descending_by_category_and_stable_for_small_lists() {
        let npcs: Vec<BannerNpc> = [0, 1, 0, 2, 1].iter().enumerate().map(|(k, c)| npc(k as i32 + 1, 10 + k as i32, 101, *c)).collect();
        let mut l: Vec<usize> = (0..5).collect();
        dotnet_sort(&mut l, &|a, b| banner_sorter(&npcs, *a, *b));
        assert_eq!(l, vec![3, 1, 4, 0, 2]);
    }

    #[test]
    fn the_introsort_sorts_a_long_list_correctly() {
        let mut v: Vec<i32> = (0..200).map(|k| (k * 37 + 11) % 23).collect();
        dotnet_sort(&mut v, &|a, b| a.cmp(b) as i32);
        assert!(v.windows(2).all(|w| w[0] <= w[1]));
        // The heap sort fallback path.
        let mut v: Vec<i32> = (0..40).map(|k| (k * 7) % 13).collect();
        let n = v.len() as isize;
        heap_sort(&mut v, 0, n - 1, &|a, b| a.cmp(b) as i32);
        assert!(v.windows(2).all(|w| w[0] <= w[1]));
    }
}
