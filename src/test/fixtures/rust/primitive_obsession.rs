// flagged — primitive obsession (swap risk): two borrowed strings are interchangeable
pub fn flagged_borrowed_strings(first: &str, last: &str) -> usize {
    first.len() + last.len()
}

// flagged — primitive obsession (boolean blindness): a borrowed boolean is a boolean, not a swap risk
pub fn flagged_borrowed_booleans(compress: &bool, notify: &bool) -> bool {
    *compress && *notify
}

// flagged — primitive obsession (boolean blindness): the booleans need not be adjacent
pub fn flagged_non_adjacent_booleans(compress: &bool, level: u8, notify: bool) -> bool {
    *compress && notify && level > 0
}

// clean — not flagged by primitive obsession: one boolean and distinct types
pub fn clean_single_boolean(name: &str, level: u8, notify: &bool) -> bool {
    *notify && level > 0 && !name.is_empty()
}
