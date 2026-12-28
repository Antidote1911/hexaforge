//! Small ABI for the backends not exposed by capstone-rs 0.14.
use hexaforge_core::language::tr;
use std::{
    ffi::{CStr, c_void},
    io,
    ptr::NonNull,
};

unsafe extern "C" {
    fn hf_arch_open(family: u32, variant: u32, big: i32) -> *mut c_void;
    fn hf_arch_next(
        decoder: *mut c_void,
        src: *const u8,
        len: usize,
        address: u64,
        text: *mut u8,
        capacity: usize,
    ) -> usize;
    fn hf_arch_close(decoder: *mut c_void);
}

pub(super) struct Decoder(NonNull<c_void>);
impl Decoder {
    pub fn new(family: u32, variant: usize, big: bool) -> io::Result<Self> {
        // SAFETY: the C constructor validates the family and returns a freshly
        // allocated decoder or null. Drop is the sole owner of its lifetime.
        NonNull::new(unsafe { hf_arch_open(family, variant as u32, big.into()) })
            .map(Self)
            .ok_or_else(|| io::Error::other(tr("Mode indisponible dans Capstone 6")))
    }
    pub fn next(&mut self, data: &[u8], address: u64) -> Option<(usize, String)> {
        let mut text = [0; 512];
        // SAFETY: the handle is unique and live. Both slices remain valid for
        // this call, and no pointer into either slice is retained by the shim.
        let width = unsafe {
            hf_arch_next(
                self.0.as_ptr(),
                data.as_ptr(),
                data.len(),
                address,
                text.as_mut_ptr(),
                text.len(),
            )
        };
        if width == 0 || width > data.len() {
            return None;
        }
        Some((
            width,
            CStr::from_bytes_until_nul(&text)
                .ok()?
                .to_string_lossy()
                .into_owned(),
        ))
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: this is the unique owner of a successful hf_arch_open.
        unsafe { hf_arch_close(self.0.as_ptr()) }
    }
}
