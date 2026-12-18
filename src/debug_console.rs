//! Allocates a console window for windowed runs so log output becomes visible
//! when the app is started with `--debug`. Without the flag the app runs as a
//! plain windowed program and no terminal is shown.

use std::ffi::c_void;

const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
const STD_ERROR_HANDLE: u32 = (-12i32) as u32;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ_WRITE: u32 = 0x0000_0001 | 0x0000_0002;
const OPEN_EXISTING: u32 = 3;
const INVALID_HANDLE_VALUE: isize = -1;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn AllocConsole() -> i32;
    fn CreateFileW(
        file_name: *const u16,
        desired_access: u32,
        share_mode: u32,
        security_attributes: *mut c_void,
        creation_disposition: u32,
        flags_and_attributes: u32,
        template_file: *mut c_void,
    ) -> *mut c_void;
    fn SetStdHandle(handle_id: u32, handle: *mut c_void) -> i32;
}

/// Points stdout and stderr at a console window, allocating one when the
/// process does not already own a console (the normal case for a windowed
/// launch). Must be called before any output is written so that the Rust
/// standard library picks up the new handles.
pub fn attach() {
    unsafe {
        // Fails when the process already has a console attached (e.g. the app
        // was started from a terminal); that console already receives output.
        AllocConsole();

        let mut name: Vec<u16> = "CONOUT$".encode_utf16().collect();
        name.push(0);
        let handle = CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ_WRITE,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        if handle.is_null() || handle as isize == INVALID_HANDLE_VALUE {
            return;
        }
        SetStdHandle(STD_OUTPUT_HANDLE, handle);
        SetStdHandle(STD_ERROR_HANDLE, handle);
    }
}