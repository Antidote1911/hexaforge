use super::*;
use std::os::windows::{
    fs::{MetadataExt, OpenOptionsExt},
    io::AsRawHandle,
};
use windows_sys::Win32::{
    Foundation::{GENERIC_READ, GENERIC_WRITE},
    Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO,
        FILE_FLAG_OPEN_REPARSE_POINT, FileDispositionInfo, GetFileInformationByHandle,
        SetFileInformationByHandle,
    },
};

pub(super) fn open(path: &Path) -> io::Result<File> {
    use std::path::{Component, Prefix};
    if !matches!(path.components().next(), Some(Component::Prefix(prefix))
        if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
    {
        return Err(invalid());
    }
    if path.symlink_metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid());
    }
    fs::OpenOptions::new()
        .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

#[derive(PartialEq, Eq)]
pub(super) struct Identity(u32, u32, u32);
impl Identity {
    pub(super) fn capture(file: &File, _path: &Path) -> io::Result<Self> {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the live file owns the handle and the output has the documented layout.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if info.nNumberOfLinks != 1 || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(invalid());
        }
        Ok(Self(
            info.dwVolumeSerialNumber,
            info.nFileIndexHigh,
            info.nFileIndexLow,
        ))
    }
    pub(super) fn check(&self, file: &File, path: &Path, _before: bool) -> io::Result<()> {
        if *self != Self::capture(file, path)? {
            return Err(changed());
        }
        Ok(())
    }
    pub(super) fn remove(&self, file: &File, _path: &Path) -> io::Result<()> {
        // Delete through the exclusively held handle. Never reopen by name.
        let info = FILE_DISPOSITION_INFO { DeleteFile: true };
        // SAFETY: the handle is held with DELETE access, and info is valid for this call.
        if unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileDispositionInfo,
                (&raw const info).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}
