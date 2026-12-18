// Oculta la consola en las compilaciones de lanzamiento en Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    flyhub_lib::run()
}
