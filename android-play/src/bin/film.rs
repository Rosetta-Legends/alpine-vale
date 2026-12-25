//! AlpineFilm.exe: the advert camera for the real Alpine Vale phone game.
//! Built only with `--features film`; the Android APK never contains it.
#![windows_subsystem = "windows"]
fn main() {
    alpine_play::film_main();
}
