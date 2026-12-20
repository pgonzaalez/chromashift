#![recursion_limit = "512"]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

fn main() {
    chromashift::crashlog::install_panic_hook();
    chromashift::crashlog::log_startup("main entered");
    ui::run();
}
