//! Engine-owned registration sockets: the seal of load-time registration and the platform's
//! services.
use std::sync::Mutex;

// Process state: the registration boundary belongs to this game process.
static LIFECYCLE: Lifecycle = Lifecycle::new();

/// A refused load-time change to the engine's registration boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Sealed,
}
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("engine registration is sealed")
    }
}
impl std::error::Error for Refusal {}

enum State {
    Open,
    Sealed,
}
struct Lifecycle(Mutex<State>);
impl Lifecycle {
    const fn new() -> Self {
        Self(Mutex::new(State::Open))
    }
    fn seal(&self) -> Result<(), Refusal> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*state, State::Sealed) {
            return Err(Refusal::Sealed);
        }
        *state = State::Sealed;
        Ok(())
    }
}

/// Finish listener registration once.
/// Repeat and concurrent calls return [`Refusal::Sealed`].
pub fn seal() -> Result<(), Refusal> {
    LIFECYCLE.seal()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeat_seal_is_refused() {
        let lifecycle = Lifecycle::new();
        assert_eq!(lifecycle.seal(), Ok(()));
        assert_eq!(lifecycle.seal(), Err(Refusal::Sealed));
    }
}

mod platform;
pub use platform::{Platform, PlatformRefusal, ProfilerCall, install_platform, platform};
