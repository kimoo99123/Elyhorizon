//! The step Play is on before the game's process exists, as the start's threads say it. Checking
//! the assets, updating registry mods, reading the sign-in, a pack's carried mods and the Java
//! jars can take minutes on a modded instance, and the window said only "Starting".
use horizon_launcher::backend::{self, Msg};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Instant;

/// Says the start's step: a line on stderr, so a terminal run shows where Play stops (#12179),
/// and `shown` to the window's label and Console.
pub(crate) fn say(tx: &Sender<Msg>, stderr: &str, shown: String) {
    backend::play_step(stderr);
    let _ = tx.send(Msg::PlayStep(shown));
}

/// Starts a timed Play step: announces it on stderr and to the window, returning a timer that logs
/// its elapsed duration on completion or category-only failure.
pub(crate) fn begin(tx: &Sender<Msg>, stderr: &str, shown: String) -> backend::PlayStepTimer {
    let _ = tx.send(Msg::PlayStep(shown));
    backend::PlayStepTimer::start(stderr)
}

/// The step the start in progress said last.
#[derive(Default)]
pub(crate) struct PlayStep(Option<String>);

impl PlayStep {
    /// A step a start said, while one is `starting`: the line for the Console. One arriving
    /// after its start ended is dropped.
    pub(crate) fn said(&mut self, starting: bool, step: String) -> Option<String> {
        starting.then(|| {
            self.0 = Some(step.clone());
            step
        })
    }

    /// After the window's messages: with no start in progress (the game started, or the start
    /// failed or was refused), no step.
    pub(crate) fn settle(&mut self, starting: bool) {
        if !starting {
            self.0 = None;
        }
    }

    pub(crate) fn now(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    /// Closing the window sets the Stop of the start under way, which `backend::start_game`
    /// reads once the run folder is set up; a start that ended (its Stop dropped) is left alone.
    #[test]
    fn closing_the_window_stops_the_start_under_way() {
        let stop = Arc::new(AtomicBool::new(false));
        track(&stop);
        stop_on_quit();
        assert!(stop.load(Ordering::Relaxed));
        drop(stop);
        stop_on_quit();
    }

    /// The steps a start's thread says reach the window in their order, each shown as it arrives
    /// and kept for the Console, each timed once it ends, and the step clears when the start
    /// ends; one said after the end is dropped.
    #[test]
    fn steps_reach_the_window_in_order_and_clear_when_the_start_ends() {
        let (tx, rx) = std::sync::mpsc::channel();
        let steps = [
            "Checking the game's assets…",
            "Reading the sign-in…",
            "Preparing Java jars…",
        ];
        let names = ["assets", "sign_in", "jars"];
        std::thread::spawn(move || {
            let mut timed = Steps::new(&tx);
            for (name, step) in names.into_iter().zip(steps) {
                timed.say(name, "a step", step.to_owned());
            }
            timed.end();
            send_now(
                &tx,
                Msg::JarClient {
                    run: None,
                    started: Box::new(Err("refused".into())),
                    found: Box::default(),
                },
            );
            say(&tx, "late", "Too late…".to_owned());
        })
        .join()
        .unwrap();

        let mut step = PlayStep::default();
        let (mut starting, mut shown, mut console) = (true, Vec::new(), Vec::new());
        let mut times = Vec::new();
        for message in rx.try_iter() {
            match message {
                Msg::PlayTime(name, _) => {
                    times.push(name);
                    continue;
                }
                Msg::PlayStep(said) => console.extend(step.said(starting, said)),
                Msg::JarClient { .. } => starting = false,
                _ => panic!("another message"),
            }
            step.settle(starting);
            shown.push(step.now().map(str::to_owned));
        }
        assert_eq!(console, steps);
        assert_eq!(times, names, "every step timed once, in order");
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(
            shown,
            [some(steps[0]), some(steps[1]), some(steps[2]), None, None]
        );
    }
}
