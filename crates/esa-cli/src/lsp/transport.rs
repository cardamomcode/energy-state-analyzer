//! # Transport
//!
//! The framing of the Language Server Protocol's base protocol: each message is a header part,
//! a blank line, and a JSON body whose length in bytes the `Content-Length` header states.

use std::io::{self, BufRead, Write};

use serde_json::Value;

/// The header that states the length of the body, compared without regard to letter case.
const CONTENT_LENGTH: &str = "content-length";
/// What separates a header's name from its value.
const HEADER_SEPARATOR: char = ':';
/// What ends a header line and, on a line of its own, the header part.
const LINE_END: &str = "\r\n";

/// The length the header part states, or `None` when the input ended before a header part began.
///
/// invariant: a header other than `Content-Length` is read and ignored, as the protocol asks.
/// invariant: an input that ends inside a header part, and a header part without a usable
/// `Content-Length`, are errors.
fn body_length(input: &mut impl BufRead) -> Result<Option<usize>, String> {
    let mut length = None;
    let mut line = String::new();
    loop {
        line.clear();
        let read = input
            .read_line(&mut line)
            .map_err(|error| format!("could not read a message header: {error}"))?;
        let header = line.trim_end_matches(['\r', '\n']);
        match (read, header.split_once(HEADER_SEPARATOR)) {
            (0, _) if length.is_none() => return Ok(None),
            (0, _) => return Err("the input ended inside a message header".to_owned()),
            (_, None) if header.is_empty() => break,
            (_, None) => return Err(format!("not a message header: {header}")),
            (_, Some((name, value))) if name.eq_ignore_ascii_case(CONTENT_LENGTH) => {
                let stated = value.trim().parse::<usize>();
                length = Some(stated.map_err(|_| format!("not a content length: {header}"))?);
            }
            (_, Some(_)) => {}
        }
    }
    length
        .map(Some)
        .ok_or_else(|| "a message header states no content length".to_owned())
}

/// The next message, or `None` when the input has ended between messages.
///
/// invariant: a body that is shorter than its header states, or is not JSON, is an error. The
/// stream cannot be read further after either, because where the next message starts is unknown.
pub fn read_message(input: &mut impl BufRead) -> Result<Option<Value>, String> {
    let Some(length) = body_length(input)? else {
        return Ok(None);
    };
    let mut body = vec![0; length];
    input
        .read_exact(&mut body)
        .map_err(|error| format!("could not read a message body: {error}"))?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|error| format!("a message body is not JSON: {error}"))
}

/// Write one message and hand it to the reader at once.
///
/// invariant: the output is flushed after every message; the client waits for each one.
pub fn write_message(output: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = message.to_string();
    write!(
        output,
        "Content-Length: {}{LINE_END}{LINE_END}{body}",
        body.len()
    )?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn framed(body: &str) -> String {
        format!("Content-Length: {}\r\n\r\n{body}", body.len())
    }

    #[test]
    fn a_written_message_is_read_back_and_the_end_of_input_is_no_message() {
        let message = json!({"jsonrpc": "2.0", "method": "exit", "note": "blåbær"});
        let mut written = Vec::new();
        write_message(&mut written, &message).unwrap();
        let mut input = written.as_slice();

        assert_eq!(read_message(&mut input), Ok(Some(message)));
        assert_eq!(read_message(&mut input), Ok(None));
    }

    #[test]
    fn other_headers_are_ignored_and_the_header_name_has_no_letter_case() {
        let text = "content-LENGTH: 2\r\nContent-Type: application/vscode-jsonrpc\r\n\r\n{}";

        assert_eq!(read_message(&mut text.as_bytes()), Ok(Some(json!({}))));
    }

    #[test]
    fn a_header_part_without_a_length_and_a_short_or_malformed_body_are_errors() {
        let failure = |text: &str| read_message(&mut text.as_bytes()).unwrap_err();

        assert_eq!(
            failure("Content-Type: x\r\n\r\n{}"),
            "a message header states no content length"
        );
        assert_eq!(
            failure("Content-Length: 2\r\n"),
            "the input ended inside a message header"
        );
        assert_eq!(
            failure("Content-Length: two\r\n\r\n"),
            "not a content length: Content-Length: two"
        );
        assert!(
            failure("Content-Length: 9\r\n\r\n{}").starts_with("could not read a message body")
        );
        assert!(failure(&framed("{ nope")).starts_with("a message body is not JSON"));
    }
}
