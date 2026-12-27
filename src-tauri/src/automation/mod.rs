//! Local screen analysis. The worker owns the capture session and all input.
pub mod runner;
mod search;
pub mod task;
pub mod vision;
#[cfg(windows)]
pub mod windows;
