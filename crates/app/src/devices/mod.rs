//! Inventory is explicit. Opening requires a selection or an exact CLI identifier.
mod boot;
mod inventory;
mod privileges;
#[cfg(test)]
mod tests;
mod ui;

use crate::interface::say;
use crate::{App, Tab, interface::tr, job::Job, timeline::TabId};
use hexaforge_core::{Document, Snapshot};
pub(crate) use inventory::Device;
use std::{io, ops::Range, path::PathBuf, time::Duration};

fn resolve(devices: &[Device], name: &str) -> io::Result<Device> {
    let mut matching = devices.iter().filter(|d| {
        if let Some(id) = name.strip_prefix("UUID=") {
            return !id.is_empty() && d.uuid.as_deref() == Some(id);
        }
        if let Some(label) = name.strip_prefix("LABEL=") {
            return !label.is_empty() && d.label.as_deref() == Some(label);
        }
        if name.is_empty() {
            return false;
        }
        if d.name == name || d.path == name && d.offset.is_none() {
            return true;
        }
        if !d.path.starts_with(r"\\.\PhysicalDrive") {
            return false;
        }
        let letter = name.strip_suffix(':').unwrap_or(name);
        if letter.len() == 1 && letter.as_bytes()[0].is_ascii_alphabetic() {
            return d
                .mountpoint
                .as_ref()
                .is_some_and(|p| p.eq_ignore_ascii_case(&format!("{letter}:\\")));
        }
        d.kind == "disk"
            && name
                .parse::<u32>()
                .is_ok_and(|n| d.name == format!("Disk {n}"))
    });
    let item = matching.next().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            say!("Aucun support ne correspond à « {name} »" => "No device matches “{name}”"),
        )
    })?;
    if matching.next().is_some() {
        return Err(io::Error::other(say!(
            "Plusieurs supports correspondent à « {name} » · précisez le nom ou l’identifiant du volume" => "Several devices match “{name}” · specify the volume name or identifier"
        )));
    }
    Ok(item.clone())
}

pub(crate) fn read_named(
    name: &str,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<(Device, Document)> {
    let device = resolve(&inventory::list(progress)?, name)?;
    let doc = device.open(progress)?;
    Ok((device, doc))
}

pub(crate) fn tab_for(mut device: Device, doc: Document) -> Tab {
    device.access = inventory::ReadAccess::Allowed;
    let mut tab = Tab {
        doc,
        alias: device.name.clone(),
        ..Default::default()
    };
    tab.nav.sector_default = device.log_sec;
    tab.device = Some(Box::new(device));
    tab
}

struct Current {
    id: TabId,
    revision: u64,
    source: Snapshot,
    boot: Option<boot::Boot>,
    inspection: Option<Job<Option<boot::Boot>>>,
}
#[derive(Default)]
pub(crate) struct Tool {
    open: bool,
    inventory: bool,
    devices: Vec<Device>,
    selected: usize,
    listed: bool,
    show_permissions: bool,
    opening: Option<usize>,
    current: Option<Current>,
    sectors: bool,
    start: String,
    count: String,
    output: String,
    task: Option<Job<Finished>>,
    writing: bool,
    notice: String,
    error: String,
}

enum Finished {
    Listed(Vec<Device>),
    Opened(Box<(Device, Document)>),
    Written(PathBuf, u64),
}

fn parse_range(start: &str, count: &str, unit: u64, size: u64) -> io::Result<Range<u64>> {
    let invalid = || io::Error::other(tr("Plage d’image vide ou hors du support"));
    let offset = hexaforge_editor::number(start)?
        .checked_mul(unit)
        .ok_or_else(invalid)?;
    let len = hexaforge_editor::number(count)?
        .checked_mul(unit)
        .ok_or_else(invalid)?;
    let end = offset
        .checked_add(len)
        .filter(|&n| n > offset && n <= size)
        .ok_or_else(invalid)?;
    Ok(offset..end)
}

fn sector(tab: &Tab, boot: Option<&boot::Boot>) -> u64 {
    tab.device
        .as_ref()
        .map(|d| d.log_sec)
        .or_else(|| boot.map(|b| b.sector))
        .unwrap_or_else(|| tab.nav.sector_size().unwrap_or(512))
}

impl Tool {
    pub fn toggle(&mut self, tab: &Tab) {
        self.open = !self.open;
        if self.open {
            self.inventory = tab.doc.is_empty();
            self.set_current(tab);
        } else {
            self.release_source();
        }
    }
    fn release_source(&mut self) {
        self.current = None;
        if !self.writing
            && let Some(task) = &self.task
        {
            task.cancel();
        }
    }
    fn set_current(&mut self, tab: &Tab) {
        let source = tab.doc.snapshot().clone();
        let reader = source.clone();
        let inspection = (source.len() >= 512).then(|| Job::spawn(move |_| boot::read(&reader)));
        self.current = Some(Current {
            id: tab.id,
            revision: tab.doc.revision(),
            source,
            inspection,
            boot: None,
        });
        self.sectors = false;
        self.start = "0".into();
        self.count = tab.doc.len().to_string();
        self.output.clear();
        self.notice.clear();
        self.error.clear();
    }
    fn list(&mut self) {
        self.error.clear();
        self.notice.clear();
        self.task = Some(Job::named(tr("Inventaire des disques"), |progress| {
            inventory::list(progress).map(Finished::Listed)
        }));
    }
    fn open_read_only(&mut self, device: Device) {
        self.error.clear();
        self.notice.clear();
        self.opening = Some(self.selected);
        self.task = Some(Job::named(tr("Ouvrir en lecture seule"), move |progress| {
            let doc = device.open(progress)?;
            Ok(Finished::Opened(Box::new((device, doc))))
        }));
    }
    fn write(&mut self, source: Snapshot, range: Range<u64>, path: PathBuf) {
        self.writing = true;
        self.error.clear();
        self.notice.clear();
        self.task = Some(Job::blocking(tr("Créer une image"), move |progress| {
            let len = range.end - range.start;
            source.image(&path, range, progress)?;
            Ok(Finished::Written(path, len))
        }));
    }
    fn finish(&mut self, ctx: &eframe::egui::Context, message: &mut String) -> Option<Tab> {
        let Some(result) = Job::poll(&mut self.task) else {
            if self.task.is_some() {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
            return None;
        };
        self.writing = false;
        let opened = self.opening.take().and_then(|i| self.devices.get_mut(i));
        match result {
            Err(e) => {
                self.error = e.to_string();
                if let Some(device) = opened {
                    use inventory::ReadAccess;
                    match e.kind() {
                        io::ErrorKind::PermissionDenied => {
                            device.access = ReadAccess::Denied;
                            self.show_permissions = true;
                        }
                        io::ErrorKind::NotFound => device.access = ReadAccess::Unavailable,
                        _ => (),
                    }
                }
                message.clone_from(&self.error);
            }
            Ok(Finished::Listed(devices)) => {
                self.listed = true;
                self.selected = 0;
                self.devices = devices;
            }
            Ok(Finished::Opened(pair)) if self.open => {
                let (device, doc) = *pair;
                let tab = tab_for(device, doc);
                self.inventory = false;
                self.set_current(&tab);
                self.notice = tr("Support ouvert en lecture seule").into();
                message.clone_from(&self.notice);
                return Some(tab);
            }
            Ok(Finished::Opened(_)) => {}
            Ok(Finished::Written(path, len)) => {
                self.notice = format!(
                    "{} · {len} {} · {}",
                    tr("Image créée"),
                    tr("octets"),
                    path.display()
                );
                message.clone_from(&self.notice);
            }
        }
        None
    }
}

impl App {
    pub(crate) fn show_devices(&mut self, ctx: &eframe::egui::Context, enabled: bool) {
        if let Some(tab) = self.devices.finish(ctx, &mut self.message) {
            self.comparison.close();
            self.add_tab(tab);
        }
        if self.devices.open {
            self.devices.show(ctx, &self.tabs[self.active], enabled);
        }
    }
}
