//! Plan 72, 10a.12: reads two `.plr` files natively and prints the fields that differ (`plr_compare <a> <b>`); exit 1 when any differ
//! other than the play time, the revision and the favourite bit when `--ignore-meta` is given. Read only.
use trs_world::plr::load_plr;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ignore_meta = args.iter().any(|a| a == "--ignore-meta");
    let paths: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let (a, b) = match (paths.first(), paths.get(1)) {
        (Some(a), Some(b)) => (load_plr(std::path::Path::new(a)), load_plr(std::path::Path::new(b))),
        _ => {
            eprintln!("usage: plr_compare <a.plr> <b.plr> [--ignore-meta] [--entering-world]");
            std::process::exit(2);
        }
    };
    let (mut a, mut b) = match (a, b) {
        (Ok(a), Ok(b)) => (a, b),
        (a, b) => {
            eprintln!("read: {:?} / {:?}", a.err(), b.err());
            std::process::exit(2);
        }
    };
    if ignore_meta {
        for p in [&mut a, &mut b] {
            p.play_time_ticks = 0;
            p.revision = 0;
            p.favorite = false;
        }
    }
    // `--entering-world`: `a` is the original, `b` the file saved after the character entered a world: vanilla's spawn rule is applied to `a`.
    if args.iter().any(|a| a == "--entering-world") {
        a = a.after_entering_world();
    }
    let (sa, sb) = (format!("{a:#?}"), format!("{b:#?}"));
    let mut diffs = 0;
    for (i, (la, lb)) in sa.lines().zip(sb.lines()).enumerate() {
        if la != lb {
            diffs += 1;
            println!("line {i}: {la}  |  {lb}");
        }
    }
    println!("{} ({} lines compared, name {:?} / {:?})", if diffs == 0 { "EQUAL" } else { "DIFFERENT" }, sa.lines().count(), a.name, b.name);
    std::process::exit(if diffs == 0 { 0 } else { 1 });
}
