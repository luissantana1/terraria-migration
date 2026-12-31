//! Plan 84, stage 1: what the mod translator makes of its own `test/LandTest` does what the C# says. `TRS_LAND` is the folder with the translated mod (`mod-translator/work/test/Mods`); without it there is nothing to test.
#![cfg(feature = "wasm")]

use trs_game::game::Game;
use trs_game::mods;
use trs_game::mods::load::What;
use trs_game::state::{chest, item, mount, npc, player, projectile};
use trs_worldgen::rt::{Rand, Ref};
use trs_worldgen::vals::Vector2;

fn land(name: &str, f: impl FnOnce(&Game) + Send + 'static) {
    let Some(from) = std::env::var_os("TRS_LAND") else { return println!("TRS_LAND is not set") };
    let d = std::env::temp_dir().join(format!("trs-land-{name}-{}", std::process::id()));
    std::fs::create_dir_all(d.join("Mods")).unwrap();
    std::os::unix::fs::symlink(std::path::Path::new(&from).join("land_test").canonicalize().unwrap(), d.join("Mods/land_test")).unwrap();
    let run = move || {
        let mut g = Game::start(d.join("Modded").to_str().unwrap());
        g.initialize(Rand::new(1));
        println!("{}", g.mods.loaded.report.join("\n"));
        assert_eq!(g.mods.loaded.mods.len(), 1);
        g.main.my_player.set(0);
        g.grid = trs_worldgen::tile::Grid::new(g.main.max_tiles_x.get(), g.main.max_tiles_y.get());
        let p = g.main.player.get().at(0).get();
        p.active.set(true);
        p.position.set(Vector2::new_f32_f32(8000.0, 8000.0));
        f(&g);
        std::fs::remove_dir_all(d).unwrap();
    };
    std::thread::Builder::new().stack_size(1 << 28).spawn(run).unwrap().join().unwrap();
}
fn me(g: &Game) -> Ref<player::Object> {
    g.main.player.get().at(0).get()
}
fn text(s: trs_worldgen::rt::Str) -> String {
    s.0.as_deref().unwrap_or_default().to_string()
}
fn beast(g: &Game, i: usize, kind: i32) -> Ref<npc::Object> {
    let n = g.main.npc.get().at(i).get();
    npc::set_defaults(g, &n, kind, Default::default());
    n.who_am_i.set(i as i32);
    n.active.set(true);
    n
}
/// `many` tiles of a kind near the player.
fn ground(g: &Game, kind: u16, many: i32) {
    for i in 0..400 {
        let t = g.grid.make(480 + i % 40, 495 + i / 40);
        t.type_.set(kind);
        t.s_tile_header.set(if i < many { 32 } else { 0 });
    }
}
fn number(g: &Game, what: What, name: &str) -> i32 {
    g.mods.loaded.number(what, &format!("land_test:{name}")).unwrap()
}

#[test]
fn biomes_are_as_their_code_says() {
    land("biomes", |g| {
        let p = me(g);
        let is = || {
            mods::tick(g);
            (mods::biomes::in_biome(g, &p, "land_test:glade_biome"), mods::biomes::in_biome(g, &p, "land_test:night_glade_biome"))
        };
        g.main.day_time.set(true);
        ground(g, 6, 199);
        assert_eq!(is(), (false, false));
        ground(g, 6, 200);
        assert_eq!(is(), (true, false));
        player::reset_effects(g, &p);
        let bare = p.stat_defense.get();
        mods::player_tick(g, p.clone());
        assert_eq!(p.stat_defense.get() - bare, 7);
        g.main.day_time.set(false);
        assert_eq!(is(), (false, true), "the second is asked after the first");
        // Stone is not counted, grass is.
        ground(g, 1, 400);
        assert_eq!(is(), (false, false));
        ground(g, 2, 400);
        assert_eq!(is(), (false, true));
    });
}

#[test]
fn the_mount_has_its_values_and_code() {
    land("mount", |g| {
        let (p, m, own) = (me(g), me(g).mount.get(), number(g, What::Mount, "hover_disc"));
        let whistle = item::new(g);
        trs_game::given::item_set_defaults(g, &whistle, g.mods.loaded.id("land_test:disc_whistle").unwrap(), Default::default());
        assert_eq!(whistle.mount_type.get(), own);
        mount::set_mount(g, &m, own, p.clone());
        let d = m.data.get();
        assert_eq!((d.run_speed.get(), d.dash_speed.get(), d.acceleration.get(), d.jump_height.get(), d.jump_speed.get(), d.flight_time_max.get()), (9.0, 9.0, 0.25, 12, 6.0, 300));
        assert_eq!((d.uses_hover.get(), d.ability_cooldown.get(), d.total_frames.get(), d.height_boost.get(), d.player_head_offset.get(), d.body_frame.get(), d.y_offset.get()), (true, 40, 4, 14, 14, 3, 4));
        assert_eq!(d.player_y_offsets.get().to_list().to_vec(), [12, 13, 12, 15]);
        assert_eq!((d.flying_frame_start.get(), d.flying_frame_count.get(), d.flying_frame_delay.get(), d.running_frame_count.get(), d.in_air_frame_delay.get()), (2, 2, 4, 4, 12));
        assert!(m.active.get() && p.buff_type.get().to_list().to_vec().contains(&number(g, What::Buff, "hover_disc_buff")));
        let bare = p.stat_defense.get();
        mount::update_effects(g, &m, p.clone());
        assert_eq!((p.stat_defense.get() - bare, m.ability_cooldown.get()), (3, 40));
        // Faster than 20 its code holds the fourth picture; else vanilla's order of pictures goes on.
        mount::update_frame(g, &m, p.clone(), 1, Vector2::new_f32_f32(21.0, 0.0));
        assert_eq!(m.frame.get(), 3);
        mount::update_frame(g, &m, p.clone(), 0, Vector2::new_f32_f32(0.0, 0.0));
        assert!(m.frame.get() < 2);
        mount::dismount(g, &m, p.clone(), false);
        assert!(!m.active.get());
    });
}

#[test]
fn words_come_on_what_they_are_for() {
    land("words", |g| {
        let rolled = |kind: i32, word: i32| {
            (0..600)
                .filter(|_| {
                    let i = item::new(g);
                    trs_game::given::item_set_defaults(g, &i, kind, Default::default());
                    trs_game::given::item_prefix_i32(g, &i, -1);
                    i.prefix.get() as i32 == word
                })
                .count()
        };
        let (knife, eerie, brisk, gifted) = (g.mods.loaded.id("land_test:hollow_knife").unwrap(), number(g, What::Prefix, "eerie"), number(g, What::Prefix, "brisk"), number(g, What::Prefix, "gifted"));
        // An Aglet, a copper broadsword.
        assert!(rolled(knife, eerie) > 0 && rolled(3507, eerie) == 0 && rolled(285, brisk) > 0 && rolled(knife, brisk) == 0 && rolled(285, gifted) == 0);
        let i = item::new(g);
        trs_game::given::item_set_defaults(g, &i, knife, Default::default());
        let (damage, crit) = (i.damage.get(), i.crit.get());
        trs_game::given::item_prefix_i32(g, &i, eerie);
        assert_eq!((damage, i.damage.get(), i.crit.get() - crit), (12, 13, 4), "12 * 1.12, rounded");
        let (p, worn) = (me(g), me(g).armor.get().at(3).get());
        trs_game::given::item_set_defaults(g, &worn, 285, Default::default());
        for (word, more) in [(0, 0), (brisk, 20)] {
            trs_game::given::item_prefix_i32(g, &worn, word);
            player::reset_effects(g, &p);
            player::update_equips(g, &p, 0);
            assert_eq!(p.stat_life_max2.get() - p.stat_life_max.get(), more);
        }
    });
}

#[test]
fn the_townsperson_talks_sells_and_fights() {
    land("person", |g| {
        let (kind, id) = (number(g, What::Npc, "peddler"), |n: &str| g.mods.loaded.id(&format!("land_test:{n}")).unwrap());
        let (disc, knife) = (id("disc_whistle"), id("hollow_knife"));
        // It comes when somebody else lives there.
        assert_ne!(mods::arrivals(g, 0), kind);
        let guide = beast(g, 3, 22);
        trs_game::given::town_npc_data(g, 22, 3);
        assert_eq!(mods::arrivals(g, 0), kind);
        let n = beast(g, 6, kind);
        trs_game::given::town_npc_data(g, kind, 6);
        let name = text(npc::get_given_name2(g, &n));
        assert!(["Orla", "Tamsin", "Quill"].contains(&name.as_str()), "{name}");
        // Its words, by day and by night.
        let said = |g: &Game| (0..200).map(|_| text(npc::get_chat(g, &n))).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        let of_guide = format!("{} never buys a thing.", text(npc::get_given_name2(g, &guide)));
        let sorted = |mut v: Vec<String>| { v.sort(); v };
        g.main.day_time.set(true);
        assert_eq!(said(g), sorted(vec!["Wares, wares.".into(), of_guide.clone()]));
        g.main.day_time.set(false);
        assert_eq!(said(g), sorted(vec!["Wares, wares.".into(), "Dark out.".into(), of_guide]));
        // Its shop and what the merchant sells besides.
        let sold = |shop: i32| {
            let c = chest::create_shop(g);
            chest::setup_shop(g, &c, shop);
            c.item.get().to_list().to_vec().iter().map(|i| i.type_.get()).filter(|t| *t > 0).collect::<Vec<_>>()
        };
        assert_eq!((mods::shops(g), mods::shop_owner(g, 0)), (1, kind));
        assert_eq!(sold(26), [disc, 8], "by night a torch");
        g.main.day_time.set(true);
        g.main.hard_mode.set(true);
        ground(g, 6, 300);
        mods::tick(g);
        assert_eq!(sold(26), [disc, knife, 29]);
        assert_eq!(said(g), ["Mind the iron.", "What a glade."]);
        guide.active.set(false);
        assert_eq!(sold(26), [disc, knife], "no guide, no crystal");
        for (moon, blood, there) in [(0, false, true), (3, false, false), (3, true, true)] {
            g.main.moon_phase.set(moon);
            g.main.blood_moon.set(blood);
            let all = sold(1);
            assert!(all.contains(&disc) == there && all.contains(&965), "{moon} {blood}");
        }
        // How it fights: vanilla's numbers for what is thrown, replaced by its own.
        let s = &g.npcid_sets;
        let at = |l: trs_worldgen::rt::Arr<i32>| l.at(kind as usize).get();
        assert_eq!((at(s.attack_type.get()), at(s.attack_time.get()), at(s.attack_average_chance.get()), at(s.danger_detect_range.get())), (0, 60, 20, 600));
        assert_eq!([0, 1, 2, 3, 4].map(|w| mods::town_whole(g, n.clone(), w, -7)).iter().filter(|v| **v == -7).count(), 0);
        assert_eq!([0, 1, 2, 3].map(|w| mods::town_part(g, n.clone(), w, -7.0))[..3], [5.0, 11.0, 2.0]);
    });
}

/// Plan 88: a line of sight that the translator asks for last gives the same target, and nobody aims at what cannot be hurt.
#[test]
fn targets_are_the_same_whatever_is_asked_first() {
    land("targets", |g| {
        let p = g.main.projectile.get().at(0).get();
        projectile::set_defaults(g, &p, number(g, What::Projectile, "seeker"));
        p.active.set(true);
        p.position.set(Vector2::new_f32_f32(8000.0, 8000.0));
        let mut seed = 7u32;
        let mut any = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) % n
        };
        let (mut found, mut others) = (0, 0);
        for round in 0..300 {
            for i in 0..1600 {
                let t = g.grid.make(480 + i % 40, 480 + i / 40);
                t.type_.set(1);
                t.s_tile_header.set(if any(30) == 0 { 32 } else { 0 });
            }
            for i in 0..12 {
                let n = beast(g, i, 3);
                n.position.set(Vector2::new_f32_f32(7700.0 + any(600) as f32, 7700.0 + any(600) as f32));
                match any(6) {
                    0 => n.dont_take_damage.set(true),
                    1 => n.immortal.set(true),
                    2 => n.chaseable.set(false),
                    3 => n.friendly.set(true),
                    _ => {}
                }
            }
            mods::pre_projectile_ai(g, p.clone());
            let (first, last) = (p.ai.get(), p.local_ai.get());
            for w in 0..3 {
                let at = first.at(w).get();
                assert_eq!(at, last.at(w).get(), "round {round}, way {w}");
                if at >= 0.0 {
                    let n = g.main.npc.get().at(at as usize).get();
                    assert!(!n.dont_take_damage.get() && !n.immortal.get() && n.chaseable.get() && !n.friendly.get());
                }
            }
            found += (first.at(0).get() >= 0.0) as i32;
            others += (p.rotation.get() != first.at(0).get()) as i32;
        }
        assert!(found > 50 && others > 5, "{found} {others}: some are found, and one more often where it may be unhurt");
    });
}

/// What is made has its first values when its maker writes into it: they do not go again at its first tick.
#[test]
fn what_the_maker_writes_stays() {
    land("maker", |g| {
        let shot = |i: i32| g.main.projectile.get().at(i as usize).get();
        let (opener, rift) = (number(g, What::Projectile, "opener"), number(g, What::Projectile, "rift"));
        // Twice, so that the second four come where the first were.
        for round in 0..2 {
            for i in 0..1000 {
                shot(i).active.set(false);
            }
            (0..2).for_each(|_| mods::tick(g));
            let p = shot(900);
            projectile::set_defaults(g, &p, opener);
            p.active.set(true);
            mods::tick(g);
            mods::pre_projectile_ai(g, p.clone());
            let all: Vec<_> = (0..1000).filter(|&i| shot(i).active.get() && shot(i).type_.get() == rift).collect();
            assert_eq!(all.len(), 4, "round {round}");
            assert_eq!(shot(all[0]).scale.get(), 2.0);
            for _ in 0..3 {
                mods::tick(g);
                all.iter().for_each(|&i| drop(mods::pre_projectile_ai(g, shot(i))));
            }
            let says = |i: i32| [shot(i).ai.get().at(0).get(), shot(i).ai.get().at(1).get(), shot(i).local_ai.get().at(0).get(), shot(i).local_ai.get().at(1).get()];
            assert_eq!([says(all[0]), says(all[1]), says(all[2]), says(all[3])], [[180.0, 3.0, 1.0, 1.0], [90.0, 3.0, 1.0, 1.0], [0.0, 3.0, 0.0, 1.0], [0.0, 3.0, 0.0, 1.0]], "round {round}");
        }
    });
}
