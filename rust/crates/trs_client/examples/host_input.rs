//! Plan 72, 10a.11 (b): the scripted input check of the linked host. A scripted client sends controls, the pointer and command
//! records, and the example checks what the host did with them from the snapshots: the walk (the player's x), the jump (y), the
//! inventory key (`Main.playerInventory` from the dresser block), the hotbar select (kind 24: `selected_item`), and the use of the
//! pointer (the host echoes it through `LINKED_APPLY_LOG=1` on its stdout).
//! `TRS_HOST_CMD="<host command on a scratch copy>" cargo run --release -p trs_client --example host_input -- [port]`
//! Exit 0 when every check held; 1 on a failed check or a transport error; 2 when the host did not start.

use terraria_rs::player::{PlayerLocalCommand, PlayerLocalInput, PLAYER_LOCAL_CMD_SLOT_LEFT};
use terraria_rs::sim::input::{IN_INV, IN_JUMP, IN_RIGHT};
use trs_client::hud_inputs::local_player;
use trs_client::host_link::{Aim, HostLink, ENV_HOST_PORT};
use trs_client::senders::hotbar_select_record;

struct Seen {
    x: f32,
    y: f32,
    selected: i32,
    inventory: bool,
}

fn run(port: u16) -> Result<(), String> {
    let mut link = HostLink::spawn(port)?;
    let mut seen: Vec<Seen> = Vec::new();
    let total = 200u32;
    for k in 0..total {
        let mut input = PlayerLocalInput::default();
        // 20..70: walk right; 80..100: jump held; 110: the inventory key for one tick; 120: hotbar slot 3; 140: slot 6.
        if (20..70).contains(&k) {
            input.controls |= IN_RIGHT;
        }
        if (80..100).contains(&k) {
            input.controls |= IN_JUMP;
        }
        if k == 110 {
            input.controls |= IN_INV;
        }
        // 160: a left click (press and release) on inventory slot 1; 170: the same slot again (puts the carried item back).
        if k == 160 || k == 170 {
            input.commands[1] = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SLOT_LEFT, reserved: 0, ints: [0, 1, 3] };
            input.command_count = 2;
        }
        let slot = match k {
            120 => Some(3),
            140 => Some(6),
            _ => None,
        };
        if let Some(s) = slot {
            input.commands[0] = hotbar_select_record(s, false);
            input.command_count = 1;
        }
        if k == 160 || k == 170 {
            input.commands[0] = PlayerLocalCommand::default();
        }
        link.set_aim(Aim { mouse: [400, 300], world: [1000.0 + k as f32, 2000.0] });
        let frame = link.step(&input)?;
        let snap = &frame.snapshot;
        if let Some((p, row)) = local_player(&snap.players, &snap.entities) {
            let (x, y) = (row.x, row.y);
            seen.push(Seen { x, y, selected: p.selected_item, inventory: frame.dresser.as_ref().is_some_and(|d| d.player_inventory) });
        } else {
            return Err(format!("tick {k}: no local player row"));
        }
    }
    let x0 = seen[19].x;
    let x1 = seen[75].x;
    println!("walk: x {x0} -> {x1}");
    let mut failures = Vec::new();
    if !(x1 > x0 + 8.0) {
        failures.push(format!("the player did not walk right (x {x0} -> {x1})"));
    }
    let ground = seen[79].y;
    let top = seen[80..110].iter().map(|s| s.y).fold(f32::MAX, f32::min);
    println!("jump: y {ground} -> min {top}");
    if !(top < ground - 8.0) {
        failures.push(format!("the player did not jump (y {ground}, min {top})"));
    }
    let inv_before = seen[109].inventory;
    let inv_after = seen[115].inventory;
    println!("inventory: {inv_before} -> {inv_after}");
    if inv_before == inv_after {
        failures.push("the inventory key did not toggle Main.playerInventory".into());
    }
    println!("hotbar: {} -> {} -> {}", seen[119].selected, seen[130].selected, seen[150].selected);
    if seen[130].selected != 3 || seen[150].selected != 6 {
        failures.push(format!("hotbar select: {} and {}, want 3 and 6", seen[130].selected, seen[150].selected));
    }
    let _ = link.shutdown();
    if failures.is_empty() {
        println!("host_input: all checks held");
        Ok(())
    } else {
        for f in &failures {
            eprintln!("host_input: FAILED: {f}");
        }
        Err("a check failed".into())
    }
}

fn main() {
    let port: u16 = std::env::args().nth(1).and_then(|s| s.parse().ok()).or_else(|| std::env::var(ENV_HOST_PORT).ok().and_then(|s| s.parse().ok())).unwrap_or(27015);
    if let Err(e) = run(port) {
        eprintln!("host_input: {e}");
        std::process::exit(if e.starts_with("starting") || e.starts_with("the host exited") || e.contains("TRS_HOST_CMD") { 2 } else { 1 });
    }
}
