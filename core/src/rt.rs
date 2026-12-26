//! The async runtime the core's tasks run on. A shell hands in its own with
//! [`set`] before using the core; without one (tests) the core starts a
//! runtime of its own.

use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::{Handle, Runtime};
use tokio::task::JoinHandle;

static HANDLE: OnceLock<Handle> = OnceLock::new();

/// Returns false if a runtime was already in use.
pub fn set(handle: Handle) -> bool {
    HANDLE.set(handle).is_ok()
}

fn handle() -> &'static Handle {
    HANDLE.get_or_init(|| {
        static OWN: OnceLock<Runtime> = OnceLock::new();
        OWN.get_or_init(|| Runtime::new().expect("cannot start the async runtime"))
            .handle()
            .clone()
    })
}

pub fn spawn<F>(future: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    handle().spawn(future)
}

pub fn spawn_blocking<F, R>(f: F) -> JoinHandle<R>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    handle().spawn_blocking(f)
}

pub fn block_on<F: Future>(future: F) -> F::Output {
    handle().block_on(future)
}
