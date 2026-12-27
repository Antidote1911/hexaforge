//! Optional CUPS 2 interface on Linux. Only explicit user actions enumerate
//! printers or submit a job. No link-time dependency on a print service.
use super::layout::Paper;
use crate::interface::tr;
use libloading::Library;
use std::{
    ffi::{CStr, CString, c_char, c_int},
    io,
    os::unix::ffi::OsStrExt,
    path::Path,
    ptr,
};

#[repr(C)]
struct OptionPair {
    name: *const c_char,
    value: *const c_char,
}
#[repr(C)]
struct Dest {
    name: *const c_char,
    instance: *const c_char,
    is_default: c_int,
    num_options: c_int,
    options: *mut OptionPair,
}

fn library() -> io::Result<&'static Library> {
    // Keep libcups loaded while its per-thread state may still be alive.
    static LIB: std::sync::OnceLock<Result<Library, String>> = std::sync::OnceLock::new();
    LIB.get_or_init(|| {
        // SAFETY: load the system CUPS library with its versioned Linux soname.
        unsafe { Library::new("libcups.so.2") }.map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|s| io::Error::other(s.clone()))
}

pub(super) fn printers() -> io::Result<Vec<String>> {
    let lib = library()?;
    // SAFETY: cupsGetDests returns a count and a matching array owned by CUPS.
    // Copy names before freeing that array with the same library.
    unsafe {
        let get = lib
            .get::<unsafe extern "C" fn(*mut *mut Dest) -> c_int>(b"cupsGetDests")
            .map_err(io::Error::other)?;
        let free = lib
            .get::<unsafe extern "C" fn(c_int, *mut Dest)>(b"cupsFreeDests")
            .map_err(io::Error::other)?;
        let mut ptr = ptr::null_mut();
        let count = get(&mut ptr);
        let mut names = Vec::new();
        if !ptr.is_null() && count > 0 {
            for dest in std::slice::from_raw_parts(ptr, count as usize) {
                if !dest.name.is_null() && dest.instance.is_null() {
                    let name = CStr::from_ptr(dest.name).to_string_lossy().into_owned();
                    if dest.is_default != 0 {
                        names.insert(0, name);
                    } else {
                        names.push(name);
                    }
                }
            }
        }
        if !ptr.is_null() {
            free(count, ptr);
        }
        if names.is_empty() {
            Err(io::Error::other(tr("Aucune imprimante CUPS disponible.")))
        } else {
            Ok(names)
        }
    }
}

pub(super) fn send(printer: &str, paper: Paper, path: &Path) -> io::Result<i32> {
    let lib = library()?;
    let printer = CString::new(printer)?;
    let path = CString::new(path.as_os_str().as_bytes())?;
    let media = CString::new(paper.label())?;
    let mut options = [
        OptionPair {
            name: c"copies".as_ptr(),
            value: c"1".as_ptr(),
        },
        OptionPair {
            name: c"document-format".as_ptr(),
            value: c"application/pdf".as_ptr(),
        },
        OptionPair {
            name: c"media".as_ptr(),
            value: media.as_ptr(),
        },
    ];
    // SAFETY: CUPS consumes the file and option strings synchronously. All
    // arguments remain alive until the call returns. No document path is sent
    // in the title. Copies and collation are already represented in the PDF.
    unsafe {
        let print = lib
            .get::<unsafe extern "C" fn(
                *const c_char,
                *const c_char,
                *const c_char,
                c_int,
                *mut OptionPair,
            ) -> c_int>(b"cupsPrintFile")
            .map_err(io::Error::other)?;
        let error = lib
            .get::<unsafe extern "C" fn() -> *const c_char>(b"cupsLastErrorString")
            .map_err(io::Error::other)?;
        let id = print(
            printer.as_ptr(),
            path.as_ptr(),
            c"HexaForge".as_ptr(),
            options.len() as c_int,
            options.as_mut_ptr(),
        );
        if id > 0 {
            return Ok(id);
        }
        let msg = error();
        Err(io::Error::other(if msg.is_null() {
            tr("Échec de l’impression.").to_owned()
        } else {
            CStr::from_ptr(msg).to_string_lossy().into_owned()
        }))
    }
}
