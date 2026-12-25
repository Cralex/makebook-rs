//! The parts of the makebook GBA reader that don't touch the hardware.
//!
//! `no_std` and without allocation, so the same code runs in the reader on
//! a GBA and in tests (and previews) on a computer. See `docs/formats.md`
//! for the book format and `docs/reader.md` for the reader.

#![no_std]

pub mod book;
pub mod decompress;
pub mod draw;
pub mod lz77;
pub mod music;
pub mod text;
pub mod ui;

pub use book::Book;
