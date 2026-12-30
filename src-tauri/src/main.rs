#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--elevated-op") {
        if let Some(plan_path) = args.get(pos + 1) {
            if let Err(e) =
                dlssg_manager_lib::installer::run_elevated_op_file(std::path::Path::new(plan_path))
            {
                eprintln!("Elevated operation failed: {e}");
                std::process::exit(1);
            }
            return;
        }
    }

    dlssg_manager_lib::run();
}
