//! The player's own download of a pinned Minecraft Java Edition version from Mojang: the
//! version JSON, the client jar, this system's libraries and the assets (the sounds), each
//! checked against its SHA-1, written in the official launcher's layout. A download stopped
//! halfway keeps the files it finished; the next one fetches only the rest.
//!
//! This crate is a shared port of `launcher/src/{downloads,mojang,sources}.rs` for the King
//! client, which does not bundle the main launcher binary. It keeps the implementation and its
//! resumable segment transfers; the King client supplies the real HTTP backend at the boundary.

pub mod sources;
pub mod downloads;
pub mod mojang;
pub mod proxy;
pub mod backend;
pub mod downloads_build;

pub use downloads::{run, shared, get_bytes, install_metadata, CANCELLED, Artifact, Config, Downloader};
pub use downloads_build::Progress;
pub use sources::{Pins, Fetch};
