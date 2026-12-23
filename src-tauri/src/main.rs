#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    playmark_run()
}
fn playmark_run() {
    app::run()
}
mod app;
mod games;
mod plans;
mod session;
mod version_info;
