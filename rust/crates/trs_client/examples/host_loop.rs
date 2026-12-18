//! Plan 72, 10a.0: the scripted tick loop over the host link. Starts the managed host (`TRS_HOST_CMD`, a scratch copy),
//! reads N snapshots and answers each with a no-op input (zeros, no command records), then stops the host by its PID.
//! `TRS_HOST_CMD="<host command on a scratch copy>" cargo run --release -p trs_client --example host_loop -- [ticks] [port]`
//! Exit 0 when every tick arrived; 1 on a transport or decode error; 2 when the host did not start.

use std::time::Instant;

use terraria_rs::player::PlayerLocalInput;
use trs_client::host_link::{HostLink, ENV_HOST_PORT};

fn run(ticks: u32, port: u16) -> Result<(), String> {
    let mut link = HostLink::spawn(port)?;
    let input = PlayerLocalInput::default();
    let t0 = Instant::now();
    let mut prev: Option<u32> = None;
    let mut exact = 0u32;
    let mut steps = 0u32;
    for k in 0..ticks {
        let t = Instant::now();
        let frame = link.step(&input)?;
        // The host's own tick counter (WorldSnap.tick), read from each snapshot: lock-step means +1 per step.
        let tick = frame.snapshot.world.tick;
        if let Some(p) = prev {
            steps += 1;
            if tick == p.wrapping_add(1) {
                exact += 1;
            }
        }
        prev = Some(tick);
        println!(
            "tick {k:>5}  host tick {tick:>6}  snapshot v{}  rows {:>5}  {:>8.3} ms",
            frame.version,
            frame.rows,
            t.elapsed().as_secs_f64() * 1000.0
        );
    }
    let total = t0.elapsed().as_secs_f64();
    println!("ticks {ticks}  frames {}  total {:.3} s  {:.3} ms/tick", link.frames(), total, total * 1000.0 / ticks.max(1) as f64);
    println!("lock-step: host tick advanced by exactly 1 in {exact} of {steps} steps");
    let status = link.shutdown()?;
    println!("host stopped: {status}");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ticks: u32 = args.first().map(|s| s.parse().expect("ticks must be a number")).unwrap_or(30);
    let port: u16 = args
        .get(1)
        .map(|s| s.parse().expect("port must be a number"))
        .or_else(|| std::env::var(ENV_HOST_PORT).ok().and_then(|s| s.parse().ok()))
        .unwrap_or(27015);
    if let Err(e) = run(ticks, port) {
        eprintln!("host_loop: {e}");
        std::process::exit(if e.starts_with("starting") || e.starts_with("the host exited") || e.contains("TRS_HOST_CMD") { 2 } else { 1 });
    }
}
