//! Shows a PDF handed over by another program: `caf-app --view-pdf <absolute path>`.
//!
//! The file is only read. It is not copied into the reader library, nothing is stored about it in
//! the vault, and the window has no capability, so the page in it cannot call any command.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const FLAG: &str = "--view-pdf";

/// The browser arguments of the other windows. WebView2 refuses a window that differs.
pub struct BrowserArgs(pub Option<String>);

/// The file asked for on a command line, if it names an absolute, existing `.pdf`.
pub fn requested(args: &[String]) -> Option<PathBuf> {
    let at = args.iter().position(|a| a == FLAG)?;
    let path = PathBuf::from(args.get(at + 1)?);
    let pdf = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    (pdf && path.is_absolute() && path.is_file()).then_some(path)
}

/// Opens the viewer. It works from its own thread, because creating a window inside an event
/// callback deadlocks WebView2, and because at a cold start the main window shows up later.
pub fn open(app: &AppHandle, path: PathBuf) {
    let app = app.clone();
    std::thread::spawn(move || {
        // Wait for the splash to give way, so the main window does not cover the file.
        for _ in 0..100 {
            let shown = app
                .get_webview_window("main")
                .is_some_and(|w| w.is_visible().unwrap_or(false));
            if shown {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if let Err(e) = build(&app, &path) {
            eprintln!("CABook could not show the PDF: {e}");
        }
    });
}

fn build(app: &AppHandle, path: &std::path::Path) -> tauri::Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    let Ok(url) = tauri::Url::from_file_path(path) else {
        return Ok(());
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let label = format!("pdf-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let mut window = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title(format!("CABook - {name}"))
        .inner_size(1000.0, 800.0)
        .center()
        .focused(true);
    if let Some(args) = app
        .try_state::<BrowserArgs>()
        .and_then(|state| state.0.clone())
    {
        window = window.additional_browser_args(&args);
    }
    window.build()?.set_focus()
}

#[cfg(test)]
mod tests {
    use super::requested;

    fn line(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_owned()).collect()
    }

    #[test]
    fn only_an_absolute_existing_pdf_after_the_flag_is_taken() {
        let dir = std::env::temp_dir();
        let pdf = dir.join(format!("cabook-view-{}.pdf", std::process::id()));
        let exe = pdf.with_extension("exe");
        std::fs::write(&pdf, b"%PDF-1.4").expect("write");
        std::fs::write(&exe, b"MZ").expect("write");
        let path = pdf.to_str().expect("path");

        assert_eq!(
            requested(&line(&["app", "--view-pdf", path])),
            Some(pdf.clone())
        );
        assert_eq!(requested(&line(&["app", path])), None);
        assert_eq!(requested(&line(&["app", "--view-pdf"])), None);
        assert_eq!(requested(&line(&["app", "--view-pdf", "a.pdf"])), None);
        let other = exe.to_str().expect("path");
        assert_eq!(requested(&line(&["app", "--view-pdf", other])), None);
        std::fs::remove_file(&pdf).expect("remove");
        assert_eq!(requested(&line(&["app", "--view-pdf", path])), None);
        std::fs::remove_file(&exe).expect("remove");
    }
}
