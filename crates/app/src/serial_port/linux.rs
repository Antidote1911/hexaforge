use super::*;
use rustix::{
    fs::{Mode, OFlags},
    termios::{self, ControlModes as C, OptionalActions, Termios},
};
use std::{fs, os::unix::fs::FileTypeExt};

pub(super) type Saved = Termios;

fn serial_name(name: &str) -> bool {
    [
        "ttyS", "ttyUSB", "ttyACM", "ttyAMA", "ttyTHS", "ttyXRUSB", "ttyAP",
    ]
    .iter()
    .any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    })
}

pub(super) fn ports() -> io::Result<Vec<String>> {
    let mut list = Vec::new();
    for entry in fs::read_dir("/dev")? {
        let entry = entry?;
        if entry.file_name().to_str().is_some_and(serial_name)
            && entry.file_type()?.is_char_device()
        {
            list.push(entry.path().display().to_string());
        }
    }
    list.sort();
    Ok(list)
}

pub(super) fn open(config: &Config) -> io::Result<Device> {
    if !config.port.strip_prefix("/dev/").is_some_and(serial_name) {
        return Err(io::Error::other(tr(
            "Choisissez un port série local dans /dev.",
        )));
    }
    let file = File::from(rustix::fs::open(
        config.port.as_str(),
        OFlags::RDWR | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NOFOLLOW,
        Mode::empty(),
    )?);
    if !file.metadata()?.file_type().is_char_device() {
        return Err(io::Error::other(tr("Périphérique série attendu")));
    }
    configure(file, config)
}

pub(super) fn configure(file: File, config: &Config) -> io::Result<Device> {
    let saved = termios::tcgetattr(&file)?;
    let mut raw = saved.clone();
    raw.make_raw();
    raw.set_speed(config.rate)?;
    let check = C::CSIZE | C::CSTOPB | C::PARENB | C::PARODD | C::CMSPAR | C::CRTSCTS;
    let flags = &mut raw.control_modes;
    flags.remove(check);
    flags.insert(
        C::CLOCAL
            | C::CREAD
            | match config.bits {
                5 => C::CS5,
                6 => C::CS6,
                7 => C::CS7,
                _ => C::CS8,
            },
    );
    flags.set(C::CSTOPB, config.stop != Stop::One);
    flags.set(C::CRTSCTS, config.cts);
    flags.set(C::PARENB, config.parity != Parity::None);
    flags.set(
        C::PARODD,
        matches!(config.parity, Parity::Odd | Parity::Mark),
    );
    flags.set(
        C::CMSPAR,
        matches!(config.parity, Parity::Mark | Parity::Space),
    );
    raw.input_modes.remove(
        termios::InputModes::IXON | termios::InputModes::IXOFF | termios::InputModes::IXANY,
    );
    let device = Device { file, saved };
    termios::tcsetattr(&device.file, OptionalActions::Now, &raw)?;
    let actual = termios::tcgetattr(&device.file)?;
    if actual.output_speed() != config.rate
        || (actual.control_modes & check) != (raw.control_modes & check)
    {
        return Err(io::Error::other(tr(
            "Le pilote a refusé les paramètres série",
        )));
    }
    Ok(device)
}

pub(super) fn restore(file: &File, saved: &Saved) {
    let _ = termios::tcsetattr(file, OptionalActions::Now, saved);
}

#[cfg(test)]
#[test]
fn accepts_only_named_serial_devices() {
    for name in ["ttyUSB3", "ttyACM12", "ttyS0", "ttyAMA1"] {
        assert!(serial_name(name));
    }
    for name in [
        "tty0",
        "tty",
        "ttyUSB",
        "ttyS-1",
        "ttyS0/../null",
        "pts/0",
        "/dev/ttyUSB0",
    ] {
        assert!(!serial_name(name));
    }
}
