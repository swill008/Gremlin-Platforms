// SPDX-License-Identifier: GPL-3.0-only

//! `QtHost`: the model performing its state's effects (signals, queued work, threads,
//! timers).

use super::*;

/// The model performing its state's effects.
pub(super) struct QtHost<'a> {
    model: Pin<&'a mut qobject::DeviceLibraryModel>,
    backend: Arc<dyn Backend>,
}

impl<'a> QtHost<'a> {
    /// `None` for a model made without a backend (it stays empty).
    pub(super) fn new(model: Pin<&'a mut qobject::DeviceLibraryModel>) -> Option<QtHost<'a>> {
        let backend = model.backend.clone()?;
        Some(QtHost { model, backend })
    }

    fn queue(&self, task: impl FnOnce(&mut QtHost<'_>) + Send + 'static) {
        // The window closed and the model is gone: the work's value is dropped.
        let _ = self.model.qt_thread().queue(move |model| {
            if let Some(mut host) = QtHost::new(model) {
                task(&mut host);
            }
        });
    }

    fn after(
        &self,
        name: &str,
        delay: Duration,
        task: impl FnOnce(&mut QtHost<'_>) + Send + 'static,
    ) -> TimerHandle {
        let handle = self.model.qt_thread();
        // The program clock (Python's `gremlin.clock`): tests swap in a virtual one.
        gremlin_core::clock::program().call_after(
            name,
            delay,
            Box::new(move || {
                let _ = handle.queue(move |model| {
                    if let Some(mut host) = QtHost::new(model) {
                        task(&mut host);
                    }
                });
            }),
        )
    }
}

impl Host for QtHost<'_> {
    fn ops(&self) -> &RefCell<Ops> {
        &self.model.ops
    }

    fn backend(&self) -> Arc<dyn Backend> {
        Arc::clone(&self.backend)
    }

    fn refresh_later(&self) -> &Cell<bool> {
        &self.model.refresh_later
    }

    fn perform(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Changed => self.model.as_mut().changed(),
                Effect::RevisionChanged => self.model.as_mut().revision_changed(),
                Effect::StatusChanged => self.model.as_mut().status_changed(),
                Effect::BusyChanged => self.model.as_mut().busy_changed(),
                Effect::StepsChanged => self.model.as_mut().steps_changed(),
                Effect::PlanningChanged => self.model.as_mut().planning_changed(),
                Effect::Result(value) => {
                    let map = map_value(&value);
                    self.model.as_mut().result(&map);
                }
                Effect::Main(job) => self.queue(move |host| ops::run_main(host, job)),
                Effect::Thread(job) => {
                    let backend = Arc::clone(&self.backend);
                    let handle = self.model.qt_thread();
                    let spare = (job.op.clone(), job.ticket, job.change);
                    let name = format!("Device Library {}", job.op);
                    let started = gremlin_core::threads::start(
                        &name,
                        move || {
                            let value = job.execute(backend.as_ref());
                            let _ = handle.queue(move |model| {
                                if let Some(mut host) = QtHost::new(model) {
                                    ops::finish(&mut host, &job.op, job.ticket, &value, job.change);
                                }
                            });
                        },
                        None,
                    );
                    if let Err(e) = started {
                        let value = json!({"ok": false, "error": e.to_string()});
                        ops::finish(self, &spare.0, spare.1, &value, spare.2);
                    }
                }
                Effect::PlanTimer {
                    op,
                    generation,
                    delay_ms,
                } => {
                    let name = op.clone();
                    let timer = self.after(
                        "Device Library plan",
                        Duration::from_millis(delay_ms),
                        move |host| ops::plan_timeout(host, &name, generation),
                    );
                    let mut timers = self.model.timers.borrow_mut();
                    if let Some(at) = timers.iter().position(|(o, _)| *o == op) {
                        timers[at].1.cancel();
                        timers[at].1 = timer;
                    } else {
                        timers.push((op, timer));
                    }
                }
                Effect::GroupTimer { token } => {
                    // Never cancelled: a stale token is ignored, as Python's single shot did.
                    let _ = self.after(
                        "Device Library group",
                        Duration::from_millis(GROUP_LIMIT_MS),
                        move |host| ops::group_timeout(host, &token),
                    );
                }
                Effect::Measure => {
                    let backend = Arc::clone(&self.backend);
                    let handle = self.model.qt_thread();
                    let started = gremlin_core::threads::start(
                        "Device Library size",
                        move || {
                            let value = ops::measure(backend.as_ref());
                            let _ = handle.queue(move |model| {
                                if let Some(mut host) = QtHost::new(model) {
                                    ops::take_size(&mut host, value);
                                }
                            });
                        },
                        None,
                    );
                    if started.is_err() {
                        ops::with(self, |ops, _| ops.measure_failed());
                    }
                }
            }
        }
    }
}
