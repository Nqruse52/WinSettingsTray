#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod icon;
mod launcher;
mod startup;
mod tray;
mod util;

fn main() {
    tray::run_app();
}
