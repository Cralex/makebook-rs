//! Build Game Boy and Game Boy Advance ebook ROMs compatible with
//! Pat Crowe's Makebook 4.92.
//!
//! This is an independent reimplementation. File formats are documented
//! in `docs/formats.md`.

pub mod arabic;
pub mod art;
pub mod bdf;
pub mod builtin;
pub mod codepage;
pub mod font;
pub mod gb;
pub mod gba;
pub mod image;
pub mod midi;
pub mod style;
pub mod writing;

pub use font::{Font, Glyph};
pub use gba::build::Typesetting;
pub use writing::Writing;

/// Errors returned by this crate.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid file: {0}")]
    Format(String),
    #[error("not supported yet: {0}")]
    Unsupported(String),
}
