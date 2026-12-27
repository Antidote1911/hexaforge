use super::*;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use windows_sys::Win32::Devices::Communication::*;
use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE, types::FromRegValue};

pub(super) struct Saved {
    state: DCB,
    timeout: COMMTIMEOUTS,
}

fn number(name: &str) -> Option<u16> {
    let name = name.strip_prefix("COM")?;
    if name.starts_with('0') || !name.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    name.parse().ok()
}

pub(super) fn ports() -> io::Result<Vec<String>> {
    let key = match RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"HARDWARE\DEVICEMAP\SERIALCOMM")
    {
        Ok(key) => key,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let mut list = Vec::new();
    for entry in key.enum_values() {
        let (_, value) = entry?;
        if let Ok(port) = String::from_reg_value(&value) {
            let port = port.to_ascii_uppercase();
            if number(&port).is_some() {
                list.push(port);
            }
        }
    }
    list.sort_by_key(|s| number(s));
    list.dedup();
    Ok(list)
}

const BINARY: u32 = 1;
const PARITY_CHECK: u32 = 1 << 1;
const CTS_FLOW: u32 = 1 << 2;
const DTR_MASK: u32 = 3 << 4;
const RTS_MASK: u32 = 3 << 12;
const RTS_HANDSHAKE: u32 = 2 << 12;

fn configure(mut dcb: DCB, config: &Config) -> DCB {
    dcb.BaudRate = config.rate;
    dcb.ByteSize = config.bits;
    dcb.Parity = match config.parity {
        Parity::None => NOPARITY,
        Parity::Odd => ODDPARITY,
        Parity::Even => EVENPARITY,
        Parity::Mark => MARKPARITY,
        Parity::Space => SPACEPARITY,
    };
    dcb.StopBits = match config.stop {
        Stop::One => ONESTOPBIT,
        Stop::OneHalf => ONE5STOPBITS,
        Stop::Two => TWOSTOPBITS,
    };
    // DCB bit fields are a single u32 in windows-sys. Request byte-transparent
    // transfers, including NUL and XON/XOFF. Keep manual modem line settings.
    let manual_rts = dcb._bitfield & RTS_MASK == 1 << 12;
    dcb._bitfield = (dcb._bitfield & DTR_MASK) | BINARY;
    if config.parity != Parity::None {
        dcb._bitfield |= PARITY_CHECK;
    }
    if config.cts {
        dcb._bitfield |= CTS_FLOW | RTS_HANDSHAKE;
    } else if manual_rts {
        dcb._bitfield |= 1 << 12;
    }
    dcb
}

pub(super) fn open(config: &Config) -> io::Result<Device> {
    let port = number(&config.port.to_ascii_uppercase())
        .ok_or_else(|| io::Error::other(tr("Nom de port COM attendu")))?;
    let file = File::options()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(format!(r"\\.\COM{port}"))?;
    let handle = file.as_raw_handle();
    let mut state = DCB {
        DCBlength: size_of::<DCB>() as u32,
        ..Default::default()
    };
    let mut timeout = COMMTIMEOUTS::default();
    // The File owns the live handle and both output buffers have the declared ABI.
    if unsafe {
        GetCommState(handle, &mut state) == 0 || GetCommTimeouts(handle, &mut timeout) == 0
    } {
        return Err(io::Error::last_os_error());
    }
    let next = configure(state, config);
    let device = Device {
        file,
        saved: Saved { state, timeout },
    };
    let limits = COMMTIMEOUTS {
        ReadIntervalTimeout: u32::MAX,
        WriteTotalTimeoutConstant: 120,
        ..Default::default()
    };
    // The handle remains owned by device. On either failure Drop restores both settings.
    if unsafe { SetCommState(handle, &next) == 0 || SetCommTimeouts(handle, &limits) == 0 } {
        return Err(io::Error::last_os_error());
    }
    Ok(device)
}

pub(super) fn restore(file: &File, saved: &Saved) {
    // Drop calls this before closing the port. The device may have been unplugged.
    unsafe {
        let _ = SetCommTimeouts(file.as_raw_handle(), &saved.timeout);
        let _ = SetCommState(file.as_raw_handle(), &saved.state);
    }
}

#[cfg(test)]
#[test]
fn windows_port_names_and_flags_are_explicit() {
    assert_eq!(number("COM116"), Some(116));
    for n in [
        "COM",
        "COM0",
        "COM03",
        "COM-1",
        "COM1:",
        "COM3\\notes",
        "LPT1",
    ] {
        assert_eq!(number(n), None);
    }
    let config = Config {
        bits: 5,
        stop: Stop::OneHalf,
        parity: Parity::Mark,
        cts: true,
        ..Default::default()
    };
    let state = configure(DCB::default(), &config);
    assert_eq!(
        (state.BaudRate, state.ByteSize, state.StopBits, state.Parity),
        (115200, 5, ONE5STOPBITS, MARKPARITY)
    );
    assert_eq!(
        state._bitfield,
        BINARY | PARITY_CHECK | CTS_FLOW | RTS_HANDSHAKE
    );
    assert_eq!(configure(state, &Config::default())._bitfield, BINARY);
}
