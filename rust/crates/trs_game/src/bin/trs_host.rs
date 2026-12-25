//! The host of the native client (trs_game/src/host.rs): `trs_host -world FILE -savedirectory FOLDER`, with the port in `TRS_HOST_PORT`.

fn main() {
    // Vanilla's exceptions are panics here, and most of them are caught where vanilla catches them.
    let shown = std::panic::take_hook();
    let trace = std::env::var_os("TRS_HOST_TRACE").is_some();
    std::panic::set_hook(Box::new(move |p| {
        if trace {
            let all = std::backtrace::Backtrace::force_capture().to_string();
            eprintln!("thrown at\n{}", all.lines().filter(|l| l.contains("trs_")).skip(4).take(14).collect::<Vec<_>>().join("\n"));
        }
        if !p.payload().is::<trs_worldgen::rt::Exception>() && !p.payload().is::<trs_worldgen::rt::NotPorted>() {
            shown(p);
        }
    }));
    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(trs_game::host::main).unwrap().join().unwrap_or(101);
    std::process::exit(code);
}
