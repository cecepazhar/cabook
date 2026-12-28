//! Work the app does by itself while it runs.

use std::time::Duration;

/// Licence tokens older than a week are checked again. The job itself decides which are due, and
/// a network failure changes nothing, so running it often costs nothing.
pub fn start() {
    tauri::async_runtime::spawn(async {
        // Let the window open first.
        tokio::time::sleep(Duration::from_secs(60)).await;
        loop {
            // Both fail while the database is locked; the next round tries again. A failed
            // backup is also recorded and shown in Settings.
            let _ = tauri::async_runtime::spawn_blocking(|| {
                let _ = caf_core::cabook::session::license_refresh_job();
                let _ = caf_core::cabook::session::backup_job();
            })
            .await;
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}
