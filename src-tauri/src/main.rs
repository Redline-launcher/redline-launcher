#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Elevated helper mode: `redline.exe --helper --pipe <name> --token <token>`.
    // This branch runs before Tauri starts and never opens a window.
    if args.iter().any(|a| a == "--helper") {
        if let Some((pipe, token)) = redline_lib::helper::parse_helper_args(&args) {
            redline_lib::helper::server::run_helper(&pipe, &token);
        }
        std::process::exit(2);
    }
    redline_lib::run()
}
