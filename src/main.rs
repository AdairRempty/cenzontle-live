//! The program. Everything is in the library, which Android uses too.
// Without this, Windows opens a black console next to the app.
#![windows_subsystem = "windows"]

fn main() -> std::process::ExitCode {
    cenzontle_live::main_app()
}
