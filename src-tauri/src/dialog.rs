//! Native file dialogs for the desktop shell.
//!
//! The window is undecorated, but a save dialog must still be the real
//! Windows dialog. `windows-sys` is already part of the desktop dependency
//! graph, so this uses the common dialog API directly instead of adding a
//! plugin package that cannot be fetched offline.

use crate::CommandResult;

/// Opens the native save dialog. Returns the chosen path, or `None` on cancel.
#[cfg(windows)]
pub(crate) fn choose_save_path(suggested_name: &str) -> CommandResult<Option<String>> {
    use std::ptr;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetSaveFileNameW, OFN_EXPLORER, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
        OPENFILENAMEW,
    };

    let mut file_buffer = vec![0u16; 32 * 1024];
    for (slot, code) in suggested_name
        .encode_utf16()
        .take(file_buffer.len() - 1)
        .enumerate()
    {
        file_buffer[slot] = code;
    }
    // Double-NUL terminated: label\0pattern\0label\0pattern\0\0
    let filter: Vec<u16> = "Report (*.json)\0*.json\0All files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "Save report"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = ptr::null_mut();
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrFile = file_buffer.as_mut_ptr();
    dialog.nMaxFile = file_buffer.len() as u32;
    dialog.lpstrTitle = title.as_ptr();
    dialog.Flags = OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let accepted = unsafe { GetSaveFileNameW(&mut dialog) };
    if accepted == 0 {
        // The API returns 0 for cancel and for errors alike; both mean that
        // nothing was written, and the caller stays unchanged.
        return Ok(None);
    }
    let length = file_buffer
        .iter()
        .position(|code| *code == 0)
        .unwrap_or_default();
    Ok(Some(String::from_utf16_lossy(&file_buffer[..length])))
}

#[cfg(not(windows))]
pub(crate) fn choose_save_path(_suggested_name: &str) -> CommandResult<Option<String>> {
    Ok(None)
}
