//! Minimal read-only SQLite access through Windows' bundled `winsqlite3.dll`.
//!
//! Modrinth App and its forks (AstralRinth) keep profile metadata in `app.db`
//! instead of JSON files. Reading a few rows lets the installer import those
//! profiles without pulling a full SQLite crate into the build.

use std::collections::HashMap;
use std::path::Path;

pub type Row = HashMap<String, String>;

#[cfg(windows)]
pub fn query_rows(path: &Path, sql: &str) -> Option<Vec<Row>> {
    // SAFETY: every pointer is checked before use and all SQLite handles are
    // closed before returning. `winsqlite3.dll` is loaded from the system
    // directory and freed at the end of the call.
    unsafe { query_rows_inner(path, sql) }
}

#[cfg(not(windows))]
pub fn query_rows(_path: &Path, _sql: &str) -> Option<Vec<Row>> {
    None
}

#[cfg(windows)]
mod win {
    use super::Row;
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    use std::path::Path;
    use std::ptr;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
        fn FreeLibrary(module: *mut c_void) -> i32;
    }

    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

    type OpenV2 =
        unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
    type Close = unsafe extern "system" fn(*mut c_void) -> c_int;
    type Prepare = unsafe extern "system" fn(
        *mut c_void,
        *const c_char,
        c_int,
        *mut *mut c_void,
        *mut *const c_char,
    ) -> c_int;
    type Step = unsafe extern "system" fn(*mut c_void) -> c_int;
    type Finalize = unsafe extern "system" fn(*mut c_void) -> c_int;
    type ColumnCount = unsafe extern "system" fn(*mut c_void) -> c_int;
    type ColumnName = unsafe extern "system" fn(*mut c_void, c_int) -> *const c_char;
    type ColumnText = unsafe extern "system" fn(*mut c_void, c_int) -> *const u8;
    type ColumnInt64 = unsafe extern "system" fn(*mut c_void, c_int) -> i64;
    type ColumnDouble = unsafe extern "system" fn(*mut c_void, c_int) -> f64;
    type ColumnType = unsafe extern "system" fn(*mut c_void, c_int) -> c_int;

    struct Api {
        open_v2: OpenV2,
        close: Close,
        prepare: Prepare,
        step: Step,
        finalize: Finalize,
        column_count: ColumnCount,
        column_name: ColumnName,
        column_text: ColumnText,
        column_int64: ColumnInt64,
        column_double: ColumnDouble,
        column_type: ColumnType,
    }

    impl Api {
        unsafe fn load(module: *mut c_void) -> Option<Self> {
            Some(Self {
                open_v2: symbol(module, "sqlite3_open_v2")?,
                close: symbol(module, "sqlite3_close")?,
                prepare: symbol(module, "sqlite3_prepare_v2")?,
                step: symbol(module, "sqlite3_step")?,
                finalize: symbol(module, "sqlite3_finalize")?,
                column_count: symbol(module, "sqlite3_column_count")?,
                column_name: symbol(module, "sqlite3_column_name")?,
                column_text: symbol(module, "sqlite3_column_text")?,
                column_int64: symbol(module, "sqlite3_column_int64")?,
                column_double: symbol(module, "sqlite3_column_double")?,
                column_type: symbol(module, "sqlite3_column_type")?,
            })
        }
    }

    unsafe fn symbol<T: Copy>(module: *mut c_void, name: &str) -> Option<T> {
        let name = CString::new(name).ok()?;
        let pointer = GetProcAddress(module, name.as_ptr() as *const u8);
        if pointer.is_null() {
            None
        } else {
            Some(std::mem::transmute_copy(&pointer))
        }
    }

    pub(super) unsafe fn query_rows_inner(path: &Path, sql: &str) -> Option<Vec<Row>> {
        let module_name: Vec<u16> = "winsqlite3.dll\0".encode_utf16().collect();
        let module = LoadLibraryExW(
            module_name.as_ptr(),
            ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if module.is_null() {
            return None;
        }
        let api = match Api::load(module) {
            Some(api) => api,
            None => {
                FreeLibrary(module);
                return None;
            }
        };

        let path = CString::new(path.to_string_lossy().as_bytes()).ok();
        let Some(path) = path else {
            FreeLibrary(module);
            return None;
        };
        let mut database: *mut c_void = ptr::null_mut();
        // SQLITE_OPEN_READONLY
        let result = (api.open_v2)(path.as_ptr(), &mut database, 1, ptr::null());
        if result != 0 || database.is_null() {
            if !database.is_null() {
                (api.close)(database);
            }
            FreeLibrary(module);
            return None;
        }

        let rows = read_rows(database, &api, sql);
        (api.close)(database);
        FreeLibrary(module);
        rows
    }

    unsafe fn read_rows(database: *mut c_void, api: &Api, sql: &str) -> Option<Vec<Row>> {
        let sql = CString::new(sql).ok()?;
        let mut statement: *mut c_void = ptr::null_mut();
        let result = (api.prepare)(database, sql.as_ptr(), -1, &mut statement, ptr::null_mut());
        if result != 0 || statement.is_null() {
            return None;
        }

        let count = (api.column_count)(statement);
        let mut names = Vec::with_capacity(count.max(0) as usize);
        for index in 0..count {
            let pointer = (api.column_name)(statement, index);
            names.push(if pointer.is_null() {
                String::new()
            } else {
                CStr::from_ptr(pointer)
                    .to_string_lossy()
                    .to_ascii_lowercase()
            });
        }

        let mut rows = Vec::new();
        loop {
            match (api.step)(statement) {
                100 => {
                    let mut row = Row::new();
                    for index in 0..count {
                        let name = &names[index as usize];
                        if name.is_empty() {
                            continue;
                        }
                        let value = match (api.column_type)(statement, index) {
                            1 => (api.column_int64)(statement, index).to_string(),
                            2 => (api.column_double)(statement, index).to_string(),
                            3 => {
                                let pointer = (api.column_text)(statement, index);
                                if pointer.is_null() {
                                    String::new()
                                } else {
                                    CStr::from_ptr(pointer as *const c_char)
                                        .to_string_lossy()
                                        .to_string()
                                }
                            }
                            _ => continue,
                        };
                        row.insert(name.clone(), value);
                    }
                    rows.push(row);
                }
                101 => break,
                _ => {
                    (api.finalize)(statement);
                    return None;
                }
            }
        }
        (api.finalize)(statement);
        Some(rows)
    }
}

#[cfg(windows)]
use win::query_rows_inner;
