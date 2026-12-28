//! Owned handle to the limited HashLibPlus adapter in native/compat.cpp.
use crate::language::tr;
use std::{
    ffi::{CStr, c_char, c_void},
    io,
    ptr::NonNull,
};

unsafe extern "C" {
    fn hf_compat_new(name: *const c_char, seed: u64) -> *mut c_void;
    fn hf_compat_drop(state: *mut c_void);
    fn hf_compat_update(state: *mut c_void, data: *const u8, len: usize) -> bool;
    fn hf_compat_finish(state: *mut c_void, out: *mut u8, capacity: usize) -> usize;
}

pub(super) struct Digest(NonNull<c_void>);

fn failure() -> io::Error {
    io::Error::other(tr("Échec du calcul de compatibilité HashLibPlus"))
}

impl Digest {
    pub fn new(name: &'static CStr, seed: u64) -> io::Result<Self> {
        // SAFETY: name is a static, terminated string. A non-null result has one owner.
        NonNull::new(unsafe { hf_compat_new(name.as_ptr(), seed) })
            .map(Self)
            .ok_or_else(failure)
    }
    pub fn update(&mut self, data: &[u8]) -> io::Result<()> {
        // SAFETY: the live handle is unique and the adapter copies these bytes during the call.
        if unsafe { hf_compat_update(self.0.as_ptr(), data.as_ptr(), data.len()) } {
            Ok(())
        } else {
            Err(failure())
        }
    }
    pub fn finish(self) -> io::Result<Box<[u8]>> {
        let mut bytes = [0u8; 64];
        // SAFETY: the adapter bounds the write by capacity. Drop frees the handle on all paths.
        let len = unsafe { hf_compat_finish(self.0.as_ptr(), bytes.as_mut_ptr(), bytes.len()) };
        bytes
            .get(..len)
            .filter(|v| !v.is_empty())
            .map(Box::from)
            .ok_or_else(failure)
    }
}
impl Drop for Digest {
    fn drop(&mut self) {
        // SAFETY: only new creates this handle and it cannot be cloned.
        unsafe { hf_compat_drop(self.0.as_ptr()) }
    }
}
