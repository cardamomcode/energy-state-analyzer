//! Declares the `all_languages` configuration, set when every language feature is on.
//!
//! A unit test that parses source in several languages carries `#[cfg(all_languages)]`, so that
//! `cargo test --no-default-features --features <language>` runs the tests that language can run.

const LANGUAGES: [&str; 8] = [
    "CPP",
    "CSHARP",
    "ERLANG",
    "FSHARP",
    "KOTLIN",
    "PYTHON",
    "RUST",
    "TYPESCRIPT",
];

fn main() {
    println!("cargo::rustc-check-cfg=cfg(all_languages)");
    let every = LANGUAGES
        .iter()
        .all(|language| std::env::var_os(format!("CARGO_FEATURE_{language}")).is_some());
    if every {
        println!("cargo::rustc-cfg=all_languages");
    }
}
