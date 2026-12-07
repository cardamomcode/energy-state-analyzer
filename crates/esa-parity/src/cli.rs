//! # Cli
//!
//! Command-line parsing for the harness. Pure: it turns tokens into a request and touches neither
//! the file system nor the analyzer.

use std::path::PathBuf;

use crate::path::RelativePath;

pub const USAGE: &str = "\
Usage: esa-parity check [options] [-- <analyzer command...>]
       esa-parity bless [options] [-- <analyzer command...>]

check   run every case and compare its output with parity/golden/
bless   run every case and rewrite parity/golden/ from its output

Options:
  --root <dir>    repository root holding parity/cases.json (default: current directory)
  --case <name>   run only this case; repeat for more than one
  --only <dir>    check only files under this corpus directory, e.g. python (check only)

The analyzer command defaults to the native analyzer, <root>/target/release/esa. It runs inside
each case's corpus directory, so name a different analyzer by absolute path.

Exit codes: 0 every case matches, 1 a case differs, 2 usage or harness error";

/// What to do with each case's fresh snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Compare with the golden snapshot; `only` narrows the comparison to one corpus directory.
    Check { only: Option<RelativePath> },
    /// Replace the golden snapshot.
    Bless,
}

/// A parsed invocation. Absent options keep their absence so the caller owns the defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub mode: Mode,
    pub root: Option<PathBuf>,
    /// Case names to run; empty means every case.
    pub cases: Vec<String>,
    /// The analyzer command after `--`, program first.
    pub analyzer: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    Run(Request),
    Help,
}

/// Parse the arguments that follow the program name.
///
/// invariant: `bless` never carries `--only` — golden files are always written from a full run, so
/// a narrowed run cannot leave a case directory holding documents from two different runs.
pub fn parse(arguments: &[String]) -> Result<Invocation, String> {
    let separator = arguments
        .iter()
        .position(|argument| argument == ANALYZER_SEPARATOR);
    let (own, analyzer) = match separator {
        Some(index) => (&arguments[..index], Some(arguments[index + 1..].to_vec())),
        None => (arguments, None),
    };
    if own
        .iter()
        .any(|argument| matches!(argument.as_str(), "--help" | "-h"))
    {
        return Ok(Invocation::Help);
    }
    if analyzer.as_ref().is_some_and(Vec::is_empty) {
        return Err("expected an analyzer command after --".to_owned());
    }

    let (subcommand, options) = own
        .split_first()
        .ok_or("expected a subcommand: check or bless")?;
    let subcommand = Subcommand::parse(subcommand)?;
    let options = parse_options(options)?;
    let mode = match (subcommand, options.only) {
        (Subcommand::Check, only) => Mode::Check { only },
        (Subcommand::Bless, None) => Mode::Bless,
        (Subcommand::Bless, Some(_)) => {
            return Err("--only applies to check; bless always writes a full run".to_owned());
        }
    };
    Ok(Invocation::Run(Request {
        mode,
        root: options.root,
        cases: options.cases,
        analyzer,
    }))
}

/// Token that ends the harness's own options and starts the analyzer command.
const ANALYZER_SEPARATOR: &str = "--";

#[derive(Clone, Copy)]
enum Subcommand {
    Check,
    Bless,
}

impl Subcommand {
    fn parse(word: &str) -> Result<Self, String> {
        match word {
            "check" => Ok(Self::Check),
            "bless" => Ok(Self::Bless),
            other => Err(format!("unknown subcommand: {other}")),
        }
    }
}

#[derive(Default)]
struct Options {
    root: Option<PathBuf>,
    cases: Vec<String>,
    only: Option<RelativePath>,
}

fn parse_options(tokens: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut remaining = tokens.iter();
    while let Some(flag) = remaining.next() {
        let mut value = || {
            remaining
                .next()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--root" => options.root = Some(PathBuf::from(value()?)),
            "--case" => options.cases.push(value()?.clone()),
            "--only" => options.only = Some(RelativePath::try_from(value()?.as_str())?),
            other => return Err(format!("unknown option: {other}")),
        }
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_words(line: &str) -> Result<Invocation, String> {
        let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        parse(&words)
    }

    fn request(line: &str) -> Request {
        match parse_words(line) {
            Ok(Invocation::Run(request)) => request,
            other => panic!("expected a request, got {other:?}"),
        }
    }

    #[test]
    fn a_bare_check_runs_every_case_with_the_default_analyzer() {
        let parsed = request("check");
        assert_eq!(parsed.mode, Mode::Check { only: None });
        assert_eq!(
            (parsed.root, parsed.cases, parsed.analyzer),
            (None, vec![], None)
        );
    }

    #[test]
    fn options_and_the_analyzer_command_are_separated_by_a_double_dash() {
        let parsed =
            request("check --root /repo --case a --case b --only python -- /bin/esa --fast");
        assert_eq!(
            parsed.mode,
            Mode::Check {
                only: Some(RelativePath::try_from("python").unwrap())
            }
        );
        assert_eq!(parsed.root, Some(PathBuf::from("/repo")));
        assert_eq!(parsed.cases, ["a", "b"]);
        assert_eq!(parsed.analyzer.unwrap(), ["/bin/esa", "--fast"]);
    }

    #[test]
    fn help_wins_but_only_before_the_analyzer_command() {
        assert_eq!(parse_words("check --help"), Ok(Invocation::Help));
        assert!(matches!(
            parse_words("check -- /bin/esa --help"),
            Ok(Invocation::Run(_))
        ));
    }

    #[test]
    fn malformed_invocations_are_rejected() {
        for line in [
            "",
            "verify",
            "check --root",
            "check --what",
            "check --only ../x",
            "bless --only python",
            "check --",
        ] {
            assert!(parse_words(line).is_err(), "{line:?}");
        }
    }
}
