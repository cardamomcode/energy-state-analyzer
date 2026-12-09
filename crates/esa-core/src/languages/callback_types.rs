//! # Callback types
//!
//! Reads the parameter types out of the text of a function type, such as Python's
//! `Callable[[int, int], bool]`, so a detector can ask whether a callback's signature has
//! adjacent parameters of one primitive type. It reads text only; an alias that hides the shape
//! (`Predicate = Callable[[int, int], bool]`) is not a function type here.
//!
//! invariant: every reader returns the stated type of each parameter in order, or `None` when the
//! text is not a function type it can read in full (a `Callable[..., R]`, a nullable function, a
//! type with a receiver). It never guesses a partial signature.

/// The text between the bracket at `open` and its match, and the index just past the match.
///
/// invariant: `->` and `=>` are arrows and do not close an angle bracket.
fn enclosed(text: &str, open: usize) -> Option<(&str, usize)> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    for (index, &byte) in bytes.iter().enumerate().skip(open) {
        match byte {
            b'(' | b'[' | b'<' | b'{' => depth += 1,
            b'>' if index > 0 && matches!(bytes[index - 1], b'-' | b'=') => {}
            b')' | b']' | b'>' | b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some((&text[open + 1..index], index + 1));
                }
            }
            _ => {}
        }
    }
    None
}

/// The comma-separated items of a list, outside any nested brackets, trimmed and without empty
/// ones. A trailing comma adds nothing.
fn items(list: &str) -> Vec<&str> {
    let bytes = list.as_bytes();
    let mut depth = 0usize;
    let mut start = 0;
    let mut found = Vec::new();
    for (index, &byte) in bytes.iter().enumerate() {
        match byte {
            b'(' | b'[' | b'<' | b'{' => depth += 1,
            b'>' if index > 0 && matches!(bytes[index - 1], b'-' | b'=') => {}
            b')' | b']' | b'>' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                found.push(&list[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    found.push(&list[start..]);
    found
        .into_iter()
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect()
}

/// The text after the first colon outside brackets (`count: number` gives `number`); the whole
/// text when there is none.
fn after_name(parameter: &str) -> &str {
    let bytes = parameter.as_bytes();
    let mut depth = 0usize;
    for (index, &byte) in bytes.iter().enumerate() {
        match byte {
            b'(' | b'[' | b'<' | b'{' => depth += 1,
            b')' | b']' | b'>' | b'}' => depth = depth.saturating_sub(1),
            b':' if depth == 0 => return parameter[index + 1..].trim(),
            _ => {}
        }
    }
    parameter
}

/// The arrow that follows the parameter list of a function type: TypeScript writes it `=>`, Kotlin
/// `->`.
///
/// decision: a closed set and not a string, so the text of the type and the arrow cannot be
/// passed in the wrong order.
#[derive(Clone, Copy)]
enum Arrow {
    Fat,
    Thin,
}

impl Arrow {
    fn token(self) -> &'static str {
        match self {
            Arrow::Fat => "=>",
            Arrow::Thin => "->",
        }
    }
}

/// The parameter types of `(a: T, b: U) <arrow> R` when the text starts with the list.
fn arrow_parameters(text: &str, arrow: Arrow) -> Option<Vec<String>> {
    let (list, end) = enclosed(text, text.find('(').filter(|&open| open == 0)?)?;
    text[end..]
        .trim_start()
        .starts_with(arrow.token())
        .then_some(())?;
    items(list)
        .into_iter()
        .map(|parameter| (!parameter.starts_with("...")).then(|| after_name(parameter).to_owned()))
        .collect()
}

/// `Callable[[int, int], bool]`, with or without a module prefix.
pub fn python(text: &str) -> Option<Vec<String>> {
    let open = text.find("Callable[")? + "Callable".len();
    let (arguments, _) = enclosed(text, open)?;
    let arguments = arguments.trim_start();
    arguments.starts_with('[').then_some(())?;
    let (list, _) = enclosed(arguments, 0)?;
    Some(items(list).into_iter().map(str::to_owned).collect())
}

/// `(a: number, b: number) => boolean`.
pub fn typescript(text: &str) -> Option<Vec<String>> {
    arrow_parameters(text.trim(), Arrow::Fat)
}

/// `(Int, Int) -> Boolean`, with or without parameter names or a `suspend` prefix.
pub fn kotlin(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    arrow_parameters(
        text.strip_prefix("suspend").unwrap_or(text).trim_start(),
        Arrow::Thin,
    )
}

/// `Func<int, int, bool>` (the last argument is the result) and `Action<int, int>`.
pub fn csharp(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    let (name, open) = (text.find('<').map(|open| (&text[..open], open)))?;
    let (list, _) = enclosed(text, open)?;
    let mut types: Vec<String> = items(list).into_iter().map(str::to_owned).collect();
    match name.rsplit('.').next()? {
        "Func" => types.pop().map(|_| types),
        "Action" => Some(types),
        _ => None,
    }
}

/// `Fn(i32, i32) -> bool`, also `FnMut`, `FnOnce` and `fn`, behind `impl`, `dyn`, `&` or `Box<…>`.
pub fn rust(text: &str) -> Option<Vec<String>> {
    ["FnOnce(", "FnMut(", "Fn(", "fn("]
        .iter()
        .find_map(|token| {
            let at = text.find(token)?;
            let standalone = text[..at]
                .chars()
                .next_back()
                .is_none_or(|before| !(before.is_alphanumeric() || before == '_'));
            let (list, _) = enclosed(text, at + token.len() - 1)?;
            standalone.then(|| items(list).into_iter().map(str::to_owned).collect())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(types: &[&str]) -> Option<Vec<String>> {
        Some(types.iter().map(|text| (*text).to_owned()).collect())
    }

    #[test]
    fn python_reads_the_parameter_list_of_a_callable() {
        assert_eq!(python("Callable[[int, int], bool]"), owned(&["int", "int"]));
        assert_eq!(
            python("collections.abc.Callable[[dict[str, int], str], None]"),
            owned(&["dict[str, int]", "str"])
        );
        assert_eq!(python("Callable[[], int]"), owned(&[]));
        assert_eq!(python("Callable[..., int]"), None);
        assert_eq!(python("list[int]"), None);
    }

    #[test]
    fn typescript_reads_named_parameters_of_an_arrow_type() {
        assert_eq!(
            typescript("(value: number, index: number) => boolean"),
            owned(&["number", "number"])
        );
        assert_eq!(
            typescript("(a: Map<string, number>, b: string) => void"),
            owned(&["Map<string, number>", "string"])
        );
        assert_eq!(typescript("(...rest: number[]) => void"), None);
        assert_eq!(typescript("string"), None);
    }

    #[test]
    fn kotlin_reads_a_function_type_with_or_without_names() {
        assert_eq!(kotlin("(Int, Int) -> Boolean"), owned(&["Int", "Int"]));
        assert_eq!(
            kotlin("suspend (a: Int, b: Int) -> Unit"),
            owned(&["Int", "Int"])
        );
        assert_eq!(kotlin("Int.(Int) -> Unit"), None);
        assert_eq!(kotlin("List<Int>"), None);
    }

    #[test]
    fn csharp_reads_func_without_its_result_and_action_whole() {
        assert_eq!(csharp("Func<int, int, bool>"), owned(&["int", "int"]));
        assert_eq!(
            csharp("System.Action<string, string>"),
            owned(&["string", "string"])
        );
        assert_eq!(csharp("Func<bool>"), owned(&[]));
        assert_eq!(csharp("List<int>"), None);
    }

    #[test]
    fn rust_reads_a_closure_bound_behind_any_pointer() {
        assert_eq!(rust("impl Fn(i32, i32) -> bool"), owned(&["i32", "i32"]));
        assert_eq!(rust("Box<dyn FnMut(&str, &str)>"), owned(&["&str", "&str"]));
        assert_eq!(rust("fn(u8, u8) -> u8"), owned(&["u8", "u8"]));
        assert_eq!(rust("Vec<u8>"), None);
    }
}
