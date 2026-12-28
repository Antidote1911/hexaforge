mod activity;
use crate::interface::tr;
pub use activity::Activity;
use std::{sync::OnceLock, time::Instant};

pub(crate) enum Outcome {
    Permission,
    Success,
    Canceled,
    Failed(String),
}
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
};

#[derive(Default)]
struct State {
    stop: AtomicBool,
    percent: AtomicU32,
    outcome: OnceLock<(Instant, Outcome)>,
}

pub struct Job<T> {
    pub finishing_label: Option<String>,
    state: Arc<State>,
    worker: Option<thread::JoinHandle<io::Result<T>>>,
}
impl<T: Send + 'static> Job<T> {
    pub fn spawn(
        run: impl FnOnce(&mut dyn FnMut(u64, u64) -> bool) -> io::Result<T> + Send + 'static,
    ) -> Self {
        Self::start(None, |_| Outcome::Success, run)
    }
    pub fn named(
        label: impl Into<String>,
        run: impl FnOnce(&mut dyn FnMut(u64, u64) -> bool) -> io::Result<T> + Send + 'static,
    ) -> Self {
        Self::start(Some((label.into(), false, true)), |_| Outcome::Success, run)
    }
    pub fn blocking(
        label: impl Into<String>,
        run: impl FnOnce(&mut dyn FnMut(u64, u64) -> bool) -> io::Result<T> + Send + 'static,
    ) -> Self {
        Self::start(Some((label.into(), true, true)), |_| Outcome::Success, run)
    }
    pub fn finishing(
        label: impl Into<String>,
        run: impl FnOnce(&mut dyn FnMut(u64, u64) -> bool) -> io::Result<T> + Send + 'static,
    ) -> Self {
        Self::start(Some((label.into(), true, false)), |_| Outcome::Success, run)
    }
    pub fn classified(
        label: impl Into<String>,
        classify: fn(&T) -> Outcome,
        run: impl FnOnce(&mut dyn FnMut(u64, u64) -> bool) -> io::Result<T> + Send + 'static,
    ) -> Self {
        Self::start(Some((label.into(), false, true)), classify, run)
    }
    fn start(
        info: Option<(String, bool, bool)>,
        classify: fn(&T) -> Outcome,
        run: impl FnOnce(&mut dyn FnMut(u64, u64) -> bool) -> io::Result<T> + Send + 'static,
    ) -> Self {
        let finishing_label = info
            .as_ref()
            .filter(|(_, _, cancel)| !*cancel)
            .map(|(name, _, _)| name.clone());
        let state = Arc::new(State::default());
        let wake =
            info.and_then(|(label, block, cancel)| activity::record(&state, label, block, cancel));
        let signal = state.clone();
        let language = crate::interface::Language::current();
        let worker = thread::spawn(move || {
            let _scope = language.enter();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run(&mut |n, total| {
                    signal.percent.store(
                        ((n as u128 * 100) / total.max(1) as u128) as u32,
                        Ordering::Relaxed,
                    );
                    !signal.stop.load(Ordering::Relaxed)
                })
            }))
            .unwrap_or_else(|_| Err(io::Error::other(tr("Tâche interrompue"))));
            if let Some(ctx) = wake {
                let outcome = match &result {
                    Ok(value) => classify(value),
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => Outcome::Canceled,
                    Err(e) => Outcome::Failed(e.to_string()),
                };
                let _ = signal.outcome.set((Instant::now(), outcome));
                ctx.request_repaint();
            }
            result
        });
        Self {
            state,
            worker: Some(worker),
            finishing_label,
        }
    }
    pub fn join(mut self) -> io::Result<T> {
        self.worker
            .take()
            .ok_or_else(|| io::Error::other(tr("Tâche terminée")))?
            .join()
            .unwrap_or_else(|_| Err(io::Error::other(tr("Tâche interrompue"))))
    }
    pub fn percent(&self) -> u32 {
        self.state.percent.load(Ordering::Relaxed)
    }
    pub fn cancel_requested(&self) -> bool {
        self.state.stop.load(Ordering::Relaxed)
    }
    pub fn cancel(&self) {
        self.state.stop.store(true, Ordering::Relaxed);
    }
    pub fn finished(&mut self) -> Option<io::Result<T>> {
        if !self.worker.as_ref()?.is_finished() {
            return None;
        }
        Some(
            self.worker
                .take()?
                .join()
                .unwrap_or_else(|_| Err(io::Error::other(tr("Tâche interrompue")))),
        )
    }
    pub fn poll(slot: &mut Option<Self>) -> Option<io::Result<T>> {
        let result = slot.as_mut()?.finished()?;
        *slot = None;
        Some(result)
    }
}
impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Relaxed);
    }
}

#[test]
fn background_diagnostics_use_the_callers_language() {
    use crate::interface::{Language, tr};
    let task = {
        let _english = Language::En.enter();
        Job::spawn(|_| Ok(tr("Image encodée")))
    };
    assert_eq!(task.join().unwrap(), "Encoded image");
    assert_eq!(Language::current(), Language::Fr);
}
