//! Keeps every version of files.
//!
//! The store is a list of files that are written once and never changed. Each round of changes is
//! one such file, so it is there completely or not at all. This crate does not know where the store
//! is: that is the task of a [`Disk`], which can also be one that loses its power.

mod change;
mod disk;
mod event;
mod mirror;
mod office;
mod pack;
mod pieces;
mod rule;
mod store;
mod tidy;
mod view;
mod zip;

pub use change::{Cell, Change, Line, Part, compare, text};
pub use disk::{Disk, PretendDisk};
pub use event::{Event, What};
pub use mirror::{Mirrored, mirror};
pub use rule::Rule;
pub use store::{Done, Memory, Round, Version};
pub use tidy::Tidied;
