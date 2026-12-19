use std::panic::resume_unwind;
use std::thread::{JoinHandle, spawn};

/// Slow work on another thread, such as filling a level, while the game goes on.
#[derive(Debug)]
pub struct Loading<T> {
    /// `None` if nothing is loading or the result was taken.
    worker: Option<JoinHandle<T>>,
}

impl<T> Default for Loading<T> {
    /// Nothing is loading.
    fn default() -> Self {
        Self { worker: None }
    }
}

impl<T: Send + 'static> Loading<T> {
    /// Dropping it, or putting another one in its place, forgets the result. The
    /// function still runs to its end.
    pub fn start(function: impl FnOnce() -> T + Send + 'static) -> Self {
        Self {
            worker: Some(spawn(function)),
        }
    }

    /// The result, once, as soon as it is there. Panics if the function did.
    pub fn take(&mut self) -> Option<T> {
        let worker = self.worker.take_if(|worker| worker.is_finished())?;
        Some(result_of(worker))
    }

    /// Waits for the result. `None` if nothing is loading. Panics if the function did.
    pub fn wait(&mut self) -> Option<T> {
        self.worker.take().map(result_of)
    }

    /// Whether there is a result to come or to take.
    pub fn is_busy(&self) -> bool {
        self.worker.is_some()
    }
}

fn result_of<T>(worker: JoinHandle<T>) -> T {
    worker.join().unwrap_or_else(|panic| resume_unwind(panic))
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::mpsc::channel;
    use std::thread::yield_now;

    use super::*;

    #[test]
    fn the_result_is_there_once_and_not_before_its_time() {
        let (finish, is_finished) = channel();
        let mut loading = Loading::start(move || is_finished.recv());
        assert_eq!(loading.take(), None);
        assert!(loading.is_busy());
        finish.send(7).unwrap();
        let result = loop {
            match loading.take() {
                Some(result) => break result,
                None => yield_now(),
            }
        };
        assert_eq!(result, Ok(7));
        assert!(!loading.is_busy() && loading.take().is_none());
    }

    #[test]
    fn waiting_gives_the_result_of_the_latest_start() {
        let mut loading = Loading::default();
        assert_eq!(loading.wait(), None);
        loading = Loading::start(|| 1);
        assert!(loading.is_busy());
        loading = Loading::start(|| 2);
        assert_eq!(loading.wait(), Some(2));
        assert_eq!(loading.wait(), None);
    }

    #[test]
    fn a_panic_comes_out_where_the_result_is_taken() {
        let mut loading: Loading<()> = Loading::start(|| resume_unwind(Box::new("no")));
        let caught = catch_unwind(AssertUnwindSafe(|| loading.wait()));
        let panic = caught.unwrap_err();
        assert_eq!(panic.downcast_ref(), Some(&"no"));
    }
}
