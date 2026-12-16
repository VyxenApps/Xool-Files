use std::{ffi::{CStr, c_void}, io::{self, Read}, os::windows::ffi::OsStrExt, path::Path, sync::OnceLock};
use windows::{
    Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    core::{PCSTR, w},
};

type Archive = *mut c_void;
type Entry = *mut c_void;
type Status = unsafe extern "C" fn(Archive) -> i32;

struct Api {
    new: unsafe extern "C" fn() -> Archive,
    free: Status,
    zip: Status,
    rar: Status,
    rar5: Status,
    open: unsafe extern "C" fn(Archive, *const u16, usize) -> i32,
    next: unsafe extern "C" fn(Archive, *mut Entry) -> i32,
    data: unsafe extern "C" fn(Archive, *mut u8, usize) -> isize,
    name: unsafe extern "C" fn(Entry) -> *const std::ffi::c_char,
    hardlink: unsafe extern "C" fn(Entry) -> *const std::ffi::c_char,
    mode: unsafe extern "C" fn(Entry) -> *const std::ffi::c_char,
    size: unsafe extern "C" fn(Entry) -> i64,
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| {
        // Load only the system library. Keep it loaded for the process lifetime.
        let module = unsafe { LoadLibraryExW(w!("archiveint.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
        macro_rules! symbol {
            ($name:literal, $ty:ty) => {{
                let address = unsafe { GetProcAddress(module, PCSTR(concat!($name, "\0").as_ptr())) }?;
                // Exports use the signatures in libarchive's public C headers.
                unsafe { std::mem::transmute::<_, $ty>(address) }
            }};
        }
        Some(Api {
            new: symbol!("archive_read_new", unsafe extern "C" fn() -> Archive),
            free: symbol!("archive_read_free", Status),
            zip: symbol!("archive_read_support_format_zip", Status),
            rar: symbol!("archive_read_support_format_rar", Status),
            rar5: symbol!("archive_read_support_format_rar5", Status),
            open: symbol!("archive_read_open_filename_w", unsafe extern "C" fn(Archive, *const u16, usize) -> i32),
            next: symbol!("archive_read_next_header", unsafe extern "C" fn(Archive, *mut Entry) -> i32),
            data: symbol!("archive_read_data", unsafe extern "C" fn(Archive, *mut u8, usize) -> isize),
            name: symbol!("archive_entry_pathname_utf8", unsafe extern "C" fn(Entry) -> *const std::ffi::c_char),
            hardlink: symbol!("archive_entry_hardlink", unsafe extern "C" fn(Entry) -> *const std::ffi::c_char),
            mode: symbol!("archive_entry_strmode", unsafe extern "C" fn(Entry) -> *const std::ffi::c_char),
            size: symbol!("archive_entry_size", unsafe extern "C" fn(Entry) -> i64),
        })
    }).as_ref()
}

pub(super) struct Reader {
    api: &'static Api,
    handle: Archive,
}

impl Reader {
    pub fn open(path: &Path) -> Option<io::Result<Self>> {
        let api = api()?;
        let handle = unsafe { (api.new)() };
        if handle.is_null() { return Some(Err(io::Error::other("could not allocate archive reader"))); }
        let reader = Self { api, handle };
        let wide: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let opened = unsafe {
            (api.zip)(handle);
            (api.rar)(handle);
            (api.rar5)(handle);
            (api.open)(handle, wide.as_ptr(), 64 * 1024)
        };
        Some(if opened == 0 { Ok(reader) } else { Err(io::Error::other("could not open archive")) })
    }

    pub fn next(&mut self) -> io::Result<Option<(String, u8, u64)>> {
        loop {
            let mut entry = std::ptr::null_mut();
            let status = unsafe { (self.api.next)(self.handle, &mut entry) };
            if status == 1 { return Ok(None); }
            if !matches!(status, 0 | -20) || entry.is_null() {
                return Err(io::Error::other("could not read archive entry"));
            }
            unsafe {
                let name = (self.api.name)(entry);
                let mode = (self.api.mode)(entry);
                if name.is_null() || mode.is_null() || !(self.api.hardlink)(entry).is_null() { continue; }
                let kind = *mode as u8;
                if !matches!(kind, b'-' | b'd') { continue; }
                let Ok(name) = CStr::from_ptr(name).to_str() else { continue };
                let Ok(size) = u64::try_from((self.api.size)(entry)) else { continue };
                return Ok(Some((name.replace('\\', "/"), kind, size)));
            }
        }
    }
}

impl Read for Reader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = unsafe { (self.api.data)(self.handle, buffer.as_mut_ptr(), buffer.len()) };
        usize::try_from(count).map_err(|_| io::Error::other("could not decompress archive entry"))
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        unsafe { (self.api.free)(self.handle); }
    }
}

