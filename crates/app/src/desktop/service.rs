use super::{Entry, Message};
use crate::interface::tr;
use eframe::egui::Context;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, SyncSender},
    },
    time::Duration,
};
use zbus::{
    blocking::connection::Builder,
    fdo,
    zvariant::{ObjectPath, OwnedValue, Value},
};

const PATH: &str = "/MenuBar";
const INTERFACE: &str = "com.canonical.dbusmenu";
const REGISTRAR: &str = "com.canonical.AppMenu.Registrar";
const REGISTRY: &str = "/com/canonical/AppMenu/Registrar";
type Attrs = HashMap<String, Value<'static>>;
type Node = (i32, Attrs, Vec<Value<'static>>);
type Event = (i32, String, OwnedValue, u32);

struct State {
    list: Vec<Entry>,
    enabled: Vec<bool>,
    revision: u32,
}
impl State {
    fn properties(&self, id: i32, names: &[String]) -> Option<Attrs> {
        let row = self.list.get(id as usize)?;
        let mut p = Attrs::new();
        if id != 0 {
            p.insert("label".into(), row.label.into());
        }
        if row.command.is_none() {
            p.insert("children-display".into(), "submenu".into());
        }
        p.insert("enabled".into(), self.enabled[id as usize].into());
        p.insert("visible".into(), true.into());
        if !names.is_empty() {
            p.retain(|name, _| names.contains(name));
        }
        Some(p)
    }
    fn subtree(&self, id: i32, depth: i32, names: &[String]) -> Option<Node> {
        let p = self.properties(id, names)?;
        let mut children = Vec::new();
        if depth != 0 {
            for (i, row) in self.list.iter().enumerate() {
                if row.parent == id {
                    children.push(Value::from(self.subtree(
                        i as i32,
                        depth.saturating_sub(1),
                        names,
                    )?));
                }
            }
        }
        Some((id, p, children))
    }
}
struct Menu {
    state: Arc<Mutex<State>>,
    send: SyncSender<Message>,
    ctx: Context,
}
impl Menu {
    fn dispatch(&self, id: i32, event: &str) -> bool {
        let data = self.state.lock().unwrap();
        let Some(row) = data.list.get(id as usize) else {
            return false;
        };
        if event == "clicked"
            && let Some(action) = row.command
        {
            if !data.enabled[id as usize] || self.send.try_send(Message::Action(action)).is_err() {
                return false;
            }
            self.ctx.request_repaint();
        }
        true
    }
}
fn invalid() -> fdo::Error {
    fdo::Error::InvalidArgs(tr("Élément de menu inconnu").into())
}
#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: Vec<String>,
    ) -> fdo::Result<(u32, Node)> {
        let state = self.state.lock().unwrap();
        let tree = state
            .subtree(parent_id, recursion_depth, &property_names)
            .ok_or_else(invalid)?;
        Ok((state.revision, tree))
    }
    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        property_names: Vec<String>,
    ) -> Vec<(i32, Attrs)> {
        let state = self.state.lock().unwrap();
        let ids = if ids.is_empty() {
            (0..state.list.len() as i32).collect()
        } else {
            ids
        };
        ids.into_iter()
            .filter_map(|id| state.properties(id, &property_names).map(|p| (id, p)))
            .collect()
    }
    fn get_property(&self, id: i32, name: String) -> fdo::Result<Value<'static>> {
        self.state
            .lock()
            .unwrap()
            .properties(id, &[])
            .and_then(|mut p| p.remove(&name))
            .ok_or_else(invalid)
    }
    fn event(
        &self,
        id: i32,
        event_id: String,
        _data: OwnedValue,
        _timestamp: u32,
    ) -> fdo::Result<()> {
        self.dispatch(id, &event_id)
            .then_some(())
            .ok_or_else(invalid)
    }
    fn event_group(&self, events: Vec<Event>) -> Vec<i32> {
        events
            .into_iter()
            .filter_map(|(id, event, _, _)| (!self.dispatch(id, &event)).then_some(id))
            .collect()
    }
    fn about_to_show(&self, id: i32) -> fdo::Result<bool> {
        self.state
            .lock()
            .unwrap()
            .list
            .get(id as usize)
            .map(|_| false)
            .ok_or_else(invalid)
    }
    fn about_to_show_group(&self, ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        let n = self.state.lock().unwrap().list.len();
        (
            vec![],
            ids.into_iter().filter(|&i| i as usize >= n).collect(),
        )
    }
    #[zbus(signal)]
    async fn layout_updated(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}

pub(super) fn serve(
    window: u32,
    list: Vec<Entry>,
    updates: Receiver<Vec<bool>>,
    send: SyncSender<Message>,
    ctx: Context,
) -> zbus::Result<()> {
    let Ok(enabled) = updates.recv() else {
        return Ok(());
    };
    let state = Arc::new(Mutex::new(State {
        list,
        enabled,
        revision: 1,
    }));
    let conn = Builder::session()?
        .method_timeout(Duration::from_secs(3))
        .serve_at(
            PATH,
            Menu {
                state: state.clone(),
                send,
                ctx,
            },
        )?
        .build()?;
    let path = ObjectPath::from_static_str(PATH)?;
    conn.call_method(
        Some(REGISTRAR),
        REGISTRY,
        Some(REGISTRAR),
        "RegisterWindow",
        &(window, path),
    )?;
    while let Ok(enabled) = updates.recv() {
        let revision = {
            let mut s = state.lock().unwrap();
            s.enabled = enabled;
            s.revision = s.revision.wrapping_add(1);
            s.revision
        };
        conn.emit_signal(
            None::<&str>,
            PATH,
            INTERFACE,
            "LayoutUpdated",
            &(revision, 0i32),
        )?;
    }
    let _ = conn.call_method(
        Some(REGISTRAR),
        REGISTRY,
        Some(REGISTRAR),
        "UnregisterWindow",
        &(window,),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_depth_attribute_filter_and_invalid_ids() {
        let list = crate::desktop::entries();
        let mut data = State {
            enabled: vec![true; list.len()],
            list,
            revision: 1,
        };
        assert_eq!(
            data.subtree(0, -1, &[]).unwrap().2.len(),
            super::super::GROUPS.len()
        );
        assert!(data.subtree(0, 0, &[]).unwrap().2.is_empty());
        assert!(data.subtree(-1, -1, &[]).is_none());
        assert_eq!(data.properties(1, &["label".into()]).unwrap().len(), 1);
        data.enabled[2] = false;
        assert_eq!(
            data.properties(2, &[]).unwrap()["enabled"],
            Value::Bool(false)
        );
    }
}
