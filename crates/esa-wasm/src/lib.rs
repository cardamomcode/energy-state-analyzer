//! # esa-wasm
//!
//! The analysis core as a WebAssembly module for a JavaScript host, such as the editor
//! extension. One module holds the core and the grammar of one language, so a host loads only
//! the languages it meets (`build-modules.sh` builds one module per cargo feature).
//!
//! The host writes a JSON request into the module's memory, calls `esa_analyze`, and reads a
//! JSON response back. `request` defines both documents; `abi` moves the bytes.
//!
//! One more module holds no grammar and answers the history requests of `hotspots`: the editor's
//! hotspots view loads it (`--features hotspots`).
//!
//! A language's module also answers the requests of `duplicates`, which compare every file of
//! that language a host sends with each other.
//!
//! Reading path: `request` (what is asked and answered) → `duplicates` (comparing files) →
//! `hotspots` (history requests) → `fields` (the reading of JSON they share) → `abi` (the
//! exported functions).

#[cfg(target_arch = "wasm32")]
mod abi;
pub mod duplicates;
mod fields;
pub mod hotspots;
pub mod request;
