// SPDX-License-Identifier: GPL-3.0-or-later
//! Calls the optional hosted trainer after Larp has mapped and bound the title.

use std::ffi::c_void;
use std::path::Path;

#[repr(C)]
struct TitleInfo {
    struct_size: u32,
    version: u32,
    image_base: *mut c_void,
    image_size: u64,
    exe_path: *const u16,
}

pub(super) fn start(image_base: usize, image_size: u64, exe: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LoadLibraryExW,
    };

    let Some(path) = std::env::var_os("LARP_LOAD_DLLS").filter(|p| !p.is_empty()) else { return };
    let path = Path::new(&path);
    if !path.is_absolute() || path.file_name().and_then(|name| name.to_str()) != Some("YaoMenuHost.dll") {
        eprintln!("Yao Menu: expected the absolute path to YaoMenuHost.dll.");
        return;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: wide is terminated, and the Windows loader opens the configured absolute path.
    let module = unsafe {
        LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS)
    };
    if module.is_null() {
        eprintln!("Yao Menu: could not load the hosted trainer: {}.", std::io::Error::last_os_error());
        return;
    }
    // SAFETY: module is live and the export name is a terminated C string.
    let Some(entry) = (unsafe { GetProcAddress(module, c"victory_on_title_mapped".as_ptr().cast()) }) else {
        eprintln!("Yao Menu: hosted startup export is missing.");
        return;
    };
    let exe_path: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
    let info = TitleInfo {
        struct_size: core::mem::size_of::<TitleInfo>() as u32,
        version: 1,
        image_base: image_base as *mut c_void,
        image_size,
        exe_path: exe_path.as_ptr(),
    };
    // SAFETY: the export uses the v1 hosted ABI. The bound image remains mapped for the run.
    // The adapter copies the title filename before returning and retains its own profile path.
    let start: unsafe extern "C" fn(*const TitleInfo) -> i32 = unsafe { core::mem::transmute(entry) };
    let result = unsafe { start(&info) };
    eprintln!("Yao Menu: hosted startup returned {result}.");
}
