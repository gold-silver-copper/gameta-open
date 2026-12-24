//! The threads the gate runs its proofs on: std's scoped ones, or, in a browser (which has
//! none), each job run where it is spawned.

#[cfg(not(target_family = "wasm"))]
pub use std::thread::{ScopedJoinHandle, scope};

#[cfg(target_family = "wasm")]
pub use here::{ScopedJoinHandle, scope};

#[cfg(target_family = "wasm")]
mod here {
    use std::marker::PhantomData;

    pub struct Scope;

    /// A job already done.
    pub struct ScopedJoinHandle<'a, T>(T, PhantomData<&'a ()>);

    impl Scope {
        /// `job` run now, as on a thread of its own: what a law is asked wrong around here,
        /// and who hears it answer, are not the job's.
        pub fn spawn<T>(&self, job: impl FnOnce() -> T) -> ScopedJoinHandle<'_, T> {
            ScopedJoinHandle(crate::law::apart(job), PhantomData)
        }
    }

    impl<T> ScopedJoinHandle<'_, T> {
        pub fn join(self) -> std::thread::Result<T> {
            Ok(self.0)
        }
    }

    pub fn scope<T>(jobs: impl FnOnce(&Scope) -> T) -> T {
        jobs(&Scope)
    }
}
