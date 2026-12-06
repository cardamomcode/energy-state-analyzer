//! # esa-wasm
//!
//! The analysis core as a WebAssembly module for a JavaScript host, such as the editor
//! extension. One module holds the core and the grammar of one language, so a host loads only
//! the languages it meets (`build-modules.sh` builds one module per cargo feature).
//!
//! The host writes a JSON request into the module's memory, calls `esa_analyze`, and reads a
//! JSON response back. `request` defines both documents; `abi` moves the bytes.
//!
//! Reading path: `request` (what is asked and answered) → `abi` (the exported functions).

#[cfg(target_arch = "wasm32")]
mod abi;
pub mod request;
