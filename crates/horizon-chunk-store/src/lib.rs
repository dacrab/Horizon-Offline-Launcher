//! Opaque chunk records. Serialization and compression happen above this layer.
//!
//! Stores use [`vfs::Vfs`] for all file access so tests can run the same code on
//! the real filesystem and a simulated drive.
pub mod vfs;

/// Simulated filesystem for store tests. Enable `test-support` to use it from another crate.
#[cfg(any(test, feature = "test-support"))]
#[path = "tests/sim.rs"]
pub mod sim;

#[cfg(test)]
mod tests;

/// The record kinds vanilla keeps per chunk, one region folder each. Stores that are not
/// bound to region folders accept any kind; kinds from [`KIND_PART`] up are free for
/// sub-chunk records (sections).
pub const KIND_CHUNK: u8 = 0;
pub const KIND_PART: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub kind: u8,
    pub x: i32,
    pub z: i32,
}
impl Key {
    pub const fn new(kind: u8, x: i32, z: i32) -> Self {
        Self { kind, x, z }
    }
    pub const fn chunk(x: i32, z: i32) -> Self {
        Self::new(KIND_CHUNK, x, z)
    }
    /// The 32x32 region the chunk lies in.
    pub const fn region(self) -> (i32, i32) {
        (self.x >> 5, self.z >> 5)
    }
    /// The chunk's slot in its region, `x + z * 32`.
    pub const fn slot(self) -> usize {
        ((self.x & 31) + (self.z & 31) * 32) as usize
    }
}
