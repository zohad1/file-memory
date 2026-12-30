//! The program: it watches folders, and answers the pages in its window.

pub mod folder;
pub mod keeper;
#[cfg(windows)]
pub mod pages;
pub mod settings;
#[cfg(windows)]
pub mod system;
pub mod walk;
#[cfg(windows)]
pub mod watch;
#[cfg(windows)]
pub mod window;
