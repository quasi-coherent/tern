//! # tern-executor
//!
//! This crate builds compatibility between the `tern` API and external database
//! client crates.  It is not meant to be used directly.  See the
//! [homepage](https://github.com/quasi-coherent/tern) or the main
//! [crate](https://crates.io/crates/tern) for more.
#![cfg_attr(docsrs, feature(doc_cfg))]
mod backend;
#[cfg(feature = "_sqlx")]
pub mod sqlx_executor;
#[cfg(feature = "testing")]
pub mod testing;
