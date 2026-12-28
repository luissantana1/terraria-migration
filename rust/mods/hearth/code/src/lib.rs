//! The Hearth Mod: what a mod can do with the whole game (plan 82, 14d to 14f). Everything that is drawn, heard and hidden is said anew each tick, in
//! `player_draw` of the one who plays here.

use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use trs_mod::{
    add_light, announce, color_sky, heard, heard_text, hide, is_in_biome, key_pressed, make_dust, marked, names, npc, npcs_of, of_world, panel, picture, place, play_music, player, put_tile, random_below, remove_tile,
    run_shader, send_to, set_marked, set_to, talks, text, tile_at, world, Npc, Number, Player,
};

static BRICK: Number = Number::new(names::TILE, "brick");
static WISP: Number = Number::new(names::NPC, "wisp");
static EMBERS: Number = Number::new(names::MUSIC, "embers");

const LAND: &str = "hearthlands";
/// The numbers of what can be clicked in the window.
const HIDE_LIFE: i32 = 1;
const MUSIC: i32 = 2;

/// Of the window, at this computer only.
static LIFE_HIDDEN: AtomicI32 = AtomicI32::new(0);
static MUSIC_ON: AtomicI32 = AtomicI32::new(0);
/// The flares of all players that this computer has heard of.
static FLARES: AtomicI32 = AtomicI32::new(0);

/// A new world: some small hearths under the ground, in the place of vanilla's pots.
#[no_mangle]
pub extern "C" fn world_generate() {
    let (w, h, rock) = (of_world(world::WIDTH) as i32, of_world(world::HEIGHT) as i32, of_world(world::ROCK) as i32);
    let mut made = 0;
    for _ in 0..w * 20 {
        if made >= w / 200 {
            break;
        }
        let (x, y) = (100 + random_below(w - 200), rock + random_below(h - 300 - rock));
        // Seven bricks on a floor, with air above.
        if (x..x + 7).all(|i| tile_at(i, y) >= 0 && tile_at(i, y - 1) < 0) {
            for i in x..x + 7 {
                remove_tile(i, y, false);
                put_tile(i, y, BRICK.get());
            }
            made += 1;
        }
    }
    set_marked("hearths", made);
}

/// In the Hearthlands what appears is up to the player's settings, and wisps come by themselves.
#[no_mangle]
pub extern "C" fn player_spawn_rate(p: i32) -> f32 {
    if is_in_biome(Player(p), LAND) { set_to("crowd") } else { 1.0 }
}
#[no_mangle]
pub extern "C" fn player_tick(p: i32) {
    let p = Player(p);
    if key_pressed(p, "flare") {
        flare(p.0);
        send_to(-1, b"flare");
    }
}
#[no_mangle]
pub extern "C" fn world_tick() {
    let p = Player(random_below(8));
    if random_below(120) == 0 && p.active() && is_in_biome(p, LAND) && npcs_of(WISP.get()) < 5 && set_to("crowd") > 0.0 {
        let (x, y) = p.centre();
        Npc::new((x + (random_below(800) - 400) as f32, y - 300.0), WISP.get(), [0.0; 4]);
    }
}
#[no_mangle]
pub extern "C" fn npc_wisp_post_ai(n: i32) {
    add_light(Npc(n).centre(), [0.8, 0.5, 0.2]);
}

fn flare(of: i32) {
    FLARES.fetch_add(1, Relaxed);
    let p = Player(of);
    let (x, y) = (p.get(player::X), p.get(player::Y));
    for _ in 0..30 {
        make_dust((x, y), (20, 42), 6, ((random_below(81) - 40) as f32 / 10.0, -random_below(90) as f32 / 10.0), 1.8, true);
    }
}
/// The mod at another computer says that somebody has lit one: the server says it on to all.
#[no_mangle]
pub extern "C" fn player_message(from: i32, _length: i32) {
    let what = heard();
    match (from, what.as_slice()) {
        (0.., b"flare") => send_to(-1, &[b'f', from as u8]),
        (-1, [b'f', of]) if *of as f32 != of_world(world::ME) => flare(*of as i32),
        _ => {}
    }
}

#[no_mangle]
pub extern "C" fn player_draw(p: i32) {
    let p = Player(p);
    let here = is_in_biome(p, LAND);
    if here {
        let ember = set_to("sky") as i32;
        if ember > 0 {
            color_sky(if ember == 1 { [0.55, 0.2, 0.08] } else { [0.2, 0.1, 0.4] }, 0.7);
            run_shader("aurora", 1.0, if ember == 1 { [1.0, 0.5, 0.15] } else { [0.6, 0.3, 1.0] });
        }
        run_shader("heat", 0.6, [3.0, 0.0, 0.0]);
    }
    if LIFE_HIDDEN.load(Relaxed) != 0 {
        // Its own bar in the place of vanilla's hearts and stars.
        hide("Resource Bars");
        let part = p.get(player::LIFE) / p.get(player::LIFE_MAX).max(1.0);
        panel((place::TOP_RIGHT, -330.0, 20.0), 0, (300.0, 34.0), 0x2a1410ff);
        panel((place::TOP_RIGHT, -326.0, 24.0), 0, (292.0 * part, 26.0), 0xd2501eff);
        text((place::TOP_RIGHT, -210.0, 26.0), 0, 0.9, 0xffffffff, &format!("{} / {}", p.whole(player::LIFE), p.whole(player::LIFE_MAX)));
    }
    if MUSIC_ON.load(Relaxed) != 0 {
        play_music(EMBERS.get());
    }
    if set_to("window") != 0.0 {
        let at = |x: f32, y: f32| (place::BOTTOM_LEFT, 20.0 + x, -150.0 + y);
        panel(at(0.0, 0.0), 0, (250.0, 130.0), 0x3f2a24e0);
        picture(at(12.0, 10.0), 0, 1.0, 0xffffffff, "hearth");
        text(at(44.0, 12.0), 0, 0.9, 0xffd28cff, if here { "In the Hearthlands" } else { "Hearth" });
        text(at(12.0, 42.0), 0, 0.75, 0xffffffff, &format!("Flares: {}   Hearths: {}", FLARES.load(Relaxed), marked("hearths")));
        let on = |v: &AtomicI32| if v.load(Relaxed) != 0 { 0xffe600ff } else { 0xc8c8c8ff };
        text(at(12.0, 70.0), HIDE_LIFE, 0.8, on(&LIFE_HIDDEN), "Own life bar");
        text(at(12.0, 96.0), MUSIC, 0.8, on(&MUSIC_ON), "Hearth music");
    }
    // A name in the world, over the head of each wisp.
    for n in (0..Npc::SLOTS).map(Npc).filter(|n| n.active() && n.kind() == WISP.get()) {
        text((place::WORLD, n.get(npc::X) - 6.0, n.get(npc::Y) - 26.0), 0, 0.7, 0xffb45aff, "Wisp");
    }
}
#[no_mangle]
pub extern "C" fn player_click(_: i32, id: i32, button: i32) {
    if button == 0 {
        let of = if id == HIDE_LIFE { &LIFE_HIDDEN } else { &MUSIC_ON };
        of.fetch_xor(1, Relaxed);
    }
}

/// `/hearth 12`: a floor of twelve hearth bricks under the feet.
#[no_mangle]
pub extern "C" fn command_hearth(p: i32) {
    let Ok(long) = heard_text().trim().parse::<i32>() else {
        return announce("Usage: /hearth LENGTH", [255, 240, 20]);
    };
    let p = Player(p);
    let (x, y) = (p.centre().0 as i32 / 16, ((p.get(player::Y) + p.get(player::HEIGHT)) / 16.0) as i32);
    for i in x - long.clamp(1, 200) / 2..x + (long.clamp(1, 200) + 1) / 2 {
        remove_tile(i, y, false);
        put_tile(i, y, BRICK.get());
    }
    announce("The floor is warm.", [255, 180, 90]);
}

#[no_mangle]
pub extern "C" fn talk_hearthlands(_: i32, _: i32) {
    talks("Lay forty hearth bricks and the land around them turns warm. The sky there is worth a look.");
}
