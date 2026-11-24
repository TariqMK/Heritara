// Starts Heritara. On Windows release builds, hides the extra console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    heritara_lib::run()
}
