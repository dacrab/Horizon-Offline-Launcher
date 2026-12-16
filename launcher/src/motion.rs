//! The launcher's remaining motion: a mouse wheel's notch glides over `move` ([`GLIDE`],
//! [`crate::glide`]) so scrolling stays smooth. UI state changes and page switches are
//! immediate; the sunset scene and a theme's sky own their quiet ambient motion on their own
//! views. Under reduced motion nothing moves.
use horizon_theme as tokens;

/// A mouse wheel's notch: `move`, the design's ease-out with a long tail (240 ms), so most of the
/// notch is there within a few frames.
pub const GLIDE: tokens::Motion = tokens::MOVE;

/// Whether the player's system asks for reduced motion (or `HORIZON_LAUNCHER_MOTION=off`).
pub fn still() -> bool {
    crate::sky::motion() == crate::sky::Motion::Still
}
