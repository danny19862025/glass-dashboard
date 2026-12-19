use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// Runs `job` on its own thread: once now, then every `every`, and again
/// whenever a message arrives on `wake` (several queued wake-ups run it once).
pub fn run(name: &str, wake: Receiver<()>, every: Duration, mut job: impl FnMut() + Send + 'static) {
    let spawned = std::thread::Builder::new().name(name.to_string()).spawn(move || loop {
        job();
        match wake.recv_timeout(every) {
            Ok(()) => while wake.try_recv().is_ok() {},
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    });
    if let Err(e) = spawned {
        eprintln!("could not start the {name} thread: {e}");
    }
}
