//! Whether CACalm is there to answer `cacalm://`. Asked of Windows, so an install from the
//! Store and one from the installer both count. CACalm reports nothing back.

#[cfg(windows)]
pub fn installed() -> bool {
    use windows::Foundation::Uri;
    use windows::System::{LaunchQuerySupportStatus, LaunchQuerySupportType, Launcher};
    let ask = || -> windows::core::Result<bool> {
        let uri = Uri::CreateUri(&windows::core::HSTRING::from("cacalm://open"))?;
        let status = Launcher::QueryUriSupportAsync(&uri, LaunchQuerySupportType::Uri)?.get()?;
        Ok(status == LaunchQuerySupportStatus::Available)
    };
    ask().unwrap_or(false)
}

#[cfg(not(windows))]
pub fn installed() -> bool {
    false
}
