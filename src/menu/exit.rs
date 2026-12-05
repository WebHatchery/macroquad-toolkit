//! Leaving the game: close the window natively, leave the page on the web.

#[cfg(target_arch = "wasm32")]
extern "C" {
    /// Provided by the shared web bridge (`rust_management/web/storage.js`):
    /// leaves play mode and returns to the games list.
    fn page_exit_extern();
}

/// Exit the game. Native builds request a window close (so a game that called
/// `prevent_quit` still gets its final save); browser builds return to the
/// WebHatchery games list (or just leave fullscreen inside an embed).
pub fn quit_game() {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        page_exit_extern();
    }
    #[cfg(not(target_arch = "wasm32"))]
    macroquad::miniquad::window::request_quit();
}
