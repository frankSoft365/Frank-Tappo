// WebView2 renders out of process without the host's elevated token, so an
// <input type="file"> click cannot open a picker while the pet runs elevated.
// The picker has to be shown by the elevated process itself.
#[cfg(target_os = "windows")]
pub fn pick_zip(owner: isize, title: &str) -> Result<Option<String>, String> {
    use std::mem::{size_of, zeroed};

    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
        OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let filter: Vec<u16> = "ZIP (*.zip)\0*.zip\0\0".encode_utf16().collect();
    let title = wide(title);
    let mut file = vec![0u16; 32768];
    // SAFETY: OPENFILENAMEW is a plain C struct; zero is its documented empty state.
    let mut ofn: OPENFILENAMEW = unsafe { zeroed() };
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner as HWND;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = file.as_mut_ptr();
    ofn.nMaxFile = file.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_EXPLORER
        | OFN_FILEMUSTEXIST
        | OFN_PATHMUSTEXIST
        | OFN_HIDEREADONLY
        | OFN_NOCHANGEDIR;
    let picked = unsafe { GetOpenFileNameW(&mut ofn) };
    if picked == 0 {
        let error = unsafe { CommDlgExtendedError() };
        if error == 0 {
            return Ok(None);
        }
        return Err(format!("dialog_failed:{error:08x}"));
    }
    let len = file
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(file.len());
    Ok(Some(String::from_utf16_lossy(&file[..len])))
}
