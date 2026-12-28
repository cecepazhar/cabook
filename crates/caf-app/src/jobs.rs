//! Work the app does by itself while it runs.

use std::time::Duration;

/// Licence tokens older than a week are checked again. The job itself decides which are due, and
/// a network failure changes nothing, so running it often costs nothing.
pub fn start() {
    tauri::async_runtime::spawn(async {
        // Let the window open first.
        tokio::time::sleep(Duration::from_secs(60)).await;
        loop {
            // Fails while the database is locked; the next round tries again.
            let _ = tauri::async_runtime::spawn_blocking(
                caf_core::cabook::session::license_refresh_job,
            )
            .await;
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}
