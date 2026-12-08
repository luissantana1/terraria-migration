//! Plan 69, 7c part 3 (step 3, branch 11): the port's `npc_frame::advance_fx` for the town block's `ai[0] == 11` (the emote,
//! the dust and the gore of NPC.cs 69815-69856) against vanilla's `FindFrame`, on the probe's `[town11]` lines
//! (`csharp/spike/headless/DrawRecordProbe.cs`, the default probe mode; types 17, 18, 22, 38, 107, 120 ticks each).
//!
//! Each line gives the state before the call (`pre=index,counter`), after it (`post=`) and what the call spawned (`dust`,
//! `gore`, `emote`). Each tick is checked from vanilla's own pre-state, so a difference never carries into the next tick.
//! Exact: the frame count per type, the index and counter after the call (outside the random reset), the emote (present or
//! not), the dust (present or not; its count is 3 to 6 in both), and the gore's type range. The reset at counter >= 100
//! (1 in 20, `Main.rand`) and the gore (1 in 30) are random: a tick in the reset zone may differ in the reset alone, and the
//! gore is counted over all ticks, not compared tick by tick.
//!
//! Usage: `cargo run -p trs_present --example town11_check -- <run.out>`
//! `TOWN11_CONTROL=1` plants a fault (the port is given the counter one higher): the run must report mismatches.

use trs_present::npc_frame::{advance_fx, FrameEffects, FrameInput, FrameState};
use trs_present::npc_frame_count::frame_count;
use trs_present::npc_town_sets::town_row;
use trs_world::rng::UnifiedRandom;

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!(" {key}=");
    let at = line.find(&pat).unwrap_or_else(|| panic!("no {key} in {line}")) + pat.len();
    let rest = &line[at..];
    rest.split(' ').next().unwrap()
}

fn pair(v: &str) -> (i32, f64) {
    let (a, b) = v.split_once(',').expect("index,counter");
    (a.parse().expect("index"), b.parse().expect("counter"))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&args[1]).expect("probe output");
    let control = std::env::var("TOWN11_CONTROL").is_ok();
    let mut rng = UnifiedRandom::new(20261207);

    let (mut lines, mut frame_count_mismatch, mut state_mismatch, mut emote_mismatch, mut dust_mismatch) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut reset_zone, mut reset_both, mut reset_vanilla_only, mut reset_port_only) = (0usize, 0usize, 0usize, 0usize);
    let (mut gore_vanilla, mut gore_port, mut dust_events, mut emote_events) = (0usize, 0usize, 0usize, 0usize);
    let mut types = std::collections::BTreeSet::new();

    for line in text.lines().filter(|l| l.starts_with("[town11] ")) {
        lines += 1;
        // "[town11] npc <type> t=<tick> ...": the type is the third token.
        let t: i32 = line.split_whitespace().nth(2).and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("npc in {line}"));
        let frames: i32 = field(line, "frames").parse().expect("frames");
        types.insert(t);
        let row = town_row(t).expect("a town-block type");
        if frame_count(t) != frames {
            frame_count_mismatch += 1;
        }
        let num60 = frames - row.attack_frame_count;
        let (pre_i, pre_c) = pair(field(line, "pre"));
        let (post_i, post_c) = pair(field(line, "post"));
        let dust_v: u32 = field(line, "dust").parse().expect("dust");
        let gore_v: u32 = field(line, "gore").parse().expect("gore");
        let emote_v: u32 = field(line, "emote").parse().expect("emote");
        if emote_v == 1 {
            emote_events += 1;
        }
        if dust_v > 0 {
            dust_events += 1;
        }
        gore_vanilla += gore_v as usize;

        let input = FrameInput { npc_type: t, ai_action: 0, velocity: [0.0, 0.0], direction: 1, ai2: 0.0, ai0: 11.0, ai1: 0.0, texture_loaded: true, talk: Default::default(), host: None, ai3: 0.0, local_ai0: 0.0, local_ai2: 0.0, local_ai3: 0.0, wet: false, extra: Default::default() };
        let mut st = FrameState { frame: pre_i, frame_counter: pre_c, sprite_direction: 1, rotation: 0.0 };
        if control {
            st.frame_counter += 1.0;
        }
        let mut fx = FrameEffects::default();
        let handled = advance_fx(&input, &mut st, &mut rng, &mut fx);
        if !handled {
            state_mismatch += 1;
            continue;
        }
        if fx.emote.is_some() != (emote_v == 1) {
            emote_mismatch += 1;
        }
        if (fx.dust > 0) != (dust_v > 0) {
            dust_mismatch += 1;
        }
        if fx.dust > 0 && !(3..=6).contains(&fx.dust) {
            dust_mismatch += 1;
        }
        if let Some(g) = fx.gore_type {
            gore_port += 1;
            if !(580..583).contains(&g) {
                dust_mismatch += 1;
            }
        }
        // The reset zone: the frame is the last one and the counter reaches 100 on this tick.
        let zone = pre_i == num60 - 1 && pre_c + 1.0 >= 100.0;
        let vanilla_reset = post_i == 0 && post_c == 0.0 && zone;
        let port_reset = st.frame == 0 && st.frame_counter == 0.0 && zone;
        if zone {
            reset_zone += 1;
            match (vanilla_reset, port_reset) {
                (true, true) => reset_both += 1,
                (true, false) => reset_vanilla_only += 1,
                (false, true) => reset_port_only += 1,
                (false, false) => {}
            }
            let counter_ok = st.frame_counter == 0.0 || st.frame_counter == pre_c + 1.0;
            if !counter_ok {
                state_mismatch += 1;
            }
        } else if st.frame != post_i || st.frame_counter != post_c {
            state_mismatch += 1;
            if state_mismatch <= 5 {
                eprintln!("state: {line} -> port {:?}", st);
            }
        }
    }

    // Gore: the port draws its gore on the same ticks at the same rate (1 in 30 of the dust calls). The count of gores over
    // all ticks is compared with the vanilla count only as a rate, not tick by tick.
    println!(
        "[town11-check] lines {lines} types {} | frame counts {} mismatches | state {} mismatches ({} reset-zone ticks: both reset {}, vanilla only {}, port only {}) | emote events {} mismatches {} | dust events {} mismatches {} | gore: vanilla {} port {} (rate only){}",
        types.len(),
        frame_count_mismatch,
        state_mismatch,
        reset_zone,
        reset_both,
        reset_vanilla_only,
        reset_port_only,
        emote_events,
        emote_mismatch,
        dust_events,
        dust_mismatch,
        gore_vanilla,
        gore_port,
        if control { " (control: counter planted +1)" } else { "" }
    );
    if frame_count_mismatch + state_mismatch + emote_mismatch + dust_mismatch > 0 {
        std::process::exit(1);
    }
}
