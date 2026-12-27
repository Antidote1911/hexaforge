//! A process-level indication, separate from the actual check on a device.
//! Only our own effective identity is queried. No account or group enumeration.
#[cfg(target_os = "linux")]
pub(super) const REQUIRED: &str = "Sous Linux, la lecture du périphérique doit être autorisée pour la session. Le propriétaire, les groupes et les ACL peuvent l’autoriser sans droits root.";
#[cfg(windows)]
pub(super) const REQUIRED: &str = "Sous Windows, la lecture directe d’un disque physique exige les droits administrateur. Les partitions sont lues via ce même disque.";
#[cfg(not(any(windows, target_os = "linux")))]
pub(super) const REQUIRED: &str =
    "L’ouverture directe des disques n’est pas disponible sur ce système.";

pub(super) const REFERENCE: &str = "Dans 010 Editor, l’option File → Special → Restart as Administrator permet de demander un redémarrage avec privilèges lorsqu’elle est disponible.";

#[cfg(target_os = "linux")]
pub(super) fn session() -> &'static str {
    if rustix::process::geteuid().is_root() {
        "Session · root"
    } else {
        "Session · utilisateur"
    }
}

#[cfg(windows)]
pub(super) fn session() -> &'static str {
    static LEVEL: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    match LEVEL.get_or_init(elevated) {
        Some(true) => "Session · droits élevés",
        Some(false) => "Session · utilisateur",
        None => "Session · droits inconnus",
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(super) fn session() -> &'static str {
    "Session · droits inconnus"
}

#[cfg(windows)]
fn elevated() -> Option<bool> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::{
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    let mut handle = std::ptr::null_mut();
    let mut elevation = TOKEN_ELEVATION::default();
    let size = size_of::<TOKEN_ELEVATION>() as u32;
    let mut written = 0;
    // SAFETY: query only our process. OpenProcessToken initializes a new
    // owned handle on success. The output buffer and length match the class.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) == 0 {
            return None;
        }
        let token = OwnedHandle::from_raw_handle(handle);
        let ok = GetTokenInformation(
            token.as_raw_handle(),
            TokenElevation,
            (&raw mut elevation).cast(),
            size,
            &mut written,
        );
        (ok != 0 && written == size).then_some(elevation.TokenIsElevated != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn level_describes_the_current_process_only() {
        #[cfg(windows)]
        assert!(elevated().is_some());
        #[cfg(target_os = "linux")]
        assert_eq!(
            session() == "Session · root",
            rustix::process::geteuid().as_raw() == 0
        );
        assert!(session().starts_with("Session"));
    }
}
