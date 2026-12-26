use crate::gocompat::time::Time;

/// The clock and the random numbers of the provider. Tests replace them.
pub trait Environment: Send + Sync + 'static {
    fn now(&self) -> Time;

    /// Must be cryptographically secure outside of tests.
    fn fill_random(&self, out: &mut [u8]);
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemEnvironment;

impl Environment for SystemEnvironment {
    fn now(&self) -> Time {
        Time::now()
    }

    fn fill_random(&self, out: &mut [u8]) {
        rand::fill(out);
    }
}
