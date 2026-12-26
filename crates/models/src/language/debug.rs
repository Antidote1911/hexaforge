//! Arrêts avant une instruction de l’interpréteur, sans accès supplémentaire aux fichiers.
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    pub line: usize,
    pub offset: u64,
    pub depth: usize,
}
#[derive(Debug)]
pub struct Frame {
    pub location: Location,
    pub calls: Vec<(String, usize)>,
    pub locals: BTreeMap<String, i128>,
    pub fields: BTreeMap<String, i128>,
    pub truncated: bool,
}
pub trait Debugger {
    fn should_pause(&mut self, location: Location) -> bool;
    /// Retourner faux pour arrêter définitivement le calcul.
    fn pause(&mut self, frame: Frame, cancelled: &mut dyn FnMut() -> bool) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{Language, Request, evaluate_with_debugger};
    use hexaforge_core::Snapshot;
    use std::time::Duration;

    struct Delay(usize);
    impl Debugger for Delay {
        fn should_pause(&mut self, _: Location) -> bool {
            true
        }
        fn pause(&mut self, frame: Frame, _: &mut dyn FnMut() -> bool) -> bool {
            self.0 += 1;
            if self.0 == 1 {
                std::thread::sleep(Duration::from_millis(160));
            }
            if self.0 == 2 {
                assert_eq!(frame.fields["taille"], 3);
            }
            true
        }
    }
    #[test]
    fn waiting_does_not_consume_execution_budget() {
        let data = Snapshot::bytes(vec![3, 4, 5, 6]);
        let mut request = Request::new(Language::Pattern, 0..4);
        request.limits.time = Duration::from_millis(100);
        let mut debug = Delay(0);
        let result = evaluate_with_debugger(
            "u8 taille @ 0;\nu8 bloc[taille] @ $;",
            &data,
            request,
            &mut |_, _| true,
            Some(&mut debug),
        )
        .unwrap();
        assert_eq!(debug.0, 2);
        assert_eq!(result.root.children.len(), 2);
    }
}
