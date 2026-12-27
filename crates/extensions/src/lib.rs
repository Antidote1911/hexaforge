#![doc = include_str!("../README.md")]
//! Versioned, static Rust extension interfaces for HexaForge.
//!
//! The application links trusted implementations at compile time. The traits
//! have no binary ABI guarantee. A host and its modules must be rebuilt together.
//! The API only uses the standard library.
#![forbid(unsafe_code)]

pub mod v1;
