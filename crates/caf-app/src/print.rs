//! Saves the page on screen as a PDF through WebView2.

use caf_core::error::CafError;
use std::path::Path;

/// Paper size in inches, portrait.
fn size(paper: &str) -> Option<(f64, f64)> {
    let (w, h) = match paper {
        "A4" => (210.0, 297.0),
        "A5" => (148.0, 210.0),
        "B5" => (176.0, 250.0),
        _ => return None,
    };
    Some((w / 25.4, h / 25.4))
}

/// Refuses anything that is not an absolute `.pdf` path and a known paper.
pub fn check(path: &str, paper: &str) -> Result<(f64, f64), CafError> {
    let file = Path::new(path);
    let pdf = file
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    if !file.is_absolute() || !pdf {
        return Err(CafError::generic("choose a .pdf file".to_owned()));
    }
    size(paper).ok_or_else(|| CafError::generic("unknown paper size".to_owned()))
}

#[cfg(windows)]
pub fn to_pdf(
    window: &tauri::WebviewWindow,
    path: String,
    (width, height): (f64, f64),
    landscape: bool,
) -> Result<(), CafError> {
    use std::sync::mpsc;
    use std::time::Duration;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE, COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT,
        ICoreWebView2_2, ICoreWebView2_7, ICoreWebView2Environment6,
    };
    use webview2_com::PrintToPdfCompletedHandler;
    use windows_core::{HSTRING, Interface};

    let (done, result) = mpsc::channel::<Result<(), String>>();
    let failed = done.clone();
    window
        .with_webview(move |webview| {
            let start = || -> windows_core::Result<()> {
                // SAFETY: plain COM calls on the live controller Tauri hands us, on the thread
                // Tauri runs `with_webview` closures on (the UI thread, as WebView2 requires).
                unsafe {
                    let core = webview.controller().CoreWebView2()?;
                    let settings = core
                        .cast::<ICoreWebView2_2>()?
                        .Environment()?
                        .cast::<ICoreWebView2Environment6>()?
                        .CreatePrintSettings()?;
                    settings.SetOrientation(if landscape {
                        COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE
                    } else {
                        COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT
                    })?;
                    settings.SetPageWidth(width)?;
                    settings.SetPageHeight(height)?;
                    settings.SetShouldPrintBackgrounds(true)?;
                    settings.SetShouldPrintHeaderAndFooter(false)?;
                    let handler = PrintToPdfCompletedHandler::create(Box::new(
                        move |status: windows_core::Result<()>, saved: bool| {
                            let outcome = match status {
                                Ok(()) if saved => Ok(()),
                                Ok(()) => Err("the PDF was not written".to_owned()),
                                Err(e) => Err(e.message()),
                            };
                            let _ = done.send(outcome);
                            Ok(())
                        },
                    ));
                    core.cast::<ICoreWebView2_7>()?.PrintToPdf(
                        &HSTRING::from(path.as_str()),
                        &settings,
                        &handler,
                    )
                }
            };
            if let Err(e) = start() {
                let _ = failed.send(Err(e.message()));
            }
        })
        .map_err(|e| CafError::generic(e.to_string()))?;
    result
        .recv_timeout(Duration::from_secs(120))
        .map_err(|_| CafError::generic("saving the PDF timed out".to_owned()))?
        .map_err(CafError::generic)
}

#[cfg(not(windows))]
pub fn to_pdf(
    _window: &tauri::WebviewWindow,
    _path: String,
    _size: (f64, f64),
    _landscape: bool,
) -> Result<(), CafError> {
    Err(CafError::generic(
        "saving a PDF needs the system print dialog on this platform".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::check;

    #[test]
    fn only_an_absolute_pdf_path_and_known_paper_pass() {
        let ok = std::env::temp_dir().join("page.pdf");
        let ok = ok.to_str().expect("path");
        assert!(check(ok, "A5").is_ok());
        assert!(check(ok, "A3").is_err());
        assert!(check("page.pdf", "A4").is_err());
        let exe = std::env::temp_dir().join("page.exe");
        assert!(check(exe.to_str().expect("path"), "A4").is_err());
    }
}
