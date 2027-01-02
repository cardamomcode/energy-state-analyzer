// flagged — the conditions in a macro block are nested like any other
fn flagged_nested_in_block(a: bool, b: bool, c: bool, d: bool, e: bool) -> Result<u8, String> {
    result! {
        let! first = load(a);
        if first {
            if b {
                if c {
                    if d {
                        if e {
                            do! store(first);
                        }
                    }
                }
            }
        }
        return 1;
    }
}

// flagged — the macro is inside a loop, and its conditions are nested in that loop
fn flagged_nested_around_block(items: &[Item], limit: Limit) {
    for item in items {
        if item.is_open() {
            builder! {
                for! part in item.parts() {
                    match! find(part) {
                        Some(found) => {
                            if found.exceeds(&limit) {
                                do! report(found);
                            }
                        }
                        None => {}
                    }
                }
            }
        }
    }
}

// flagged — a closure in the arguments of a macro takes a bare boolean to another call
fn flagged_boolean_in_arguments(name: &str) -> String {
    format!("{}", render(name, true))
}

// flagged — the items in a macro are items of the file
cfg_unix! {
    fn flagged_in_item_macro(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8) -> u8 {
        a + b + c + d + e + f + g
    }
}

// clean — steps in order, joined steps, and a handler are no branches
fn clean_steps(input: &Input) -> Result<Person, String> {
    result! {
        -> Result<_, String>;
        try! {
            let! name = name(input);
            and! age = age(input);
            return Person { name, age };
        } with error => {
            return! recover(error);
        }
    }
}

// clean — a constant in a macro is a constant
thread_local! {
    static CLEAN_CAPACITY: Cell<usize> = Cell::new(4096);
}

// clean — a limitation: these arguments are not Rust, so the nested conditions are not read
fn clean_other_syntax(a: bool, b: bool) -> Value {
    json!({ "kind": { if a { if b { if a { if b { if a { 1 } } } } } } })
}

// clean — the branches belong to the generated code, not to this function
fn clean_generated_code() -> TokenStream {
    quote! { if a { if b { if c { if d { if e { work(); } } } } } }
}

// flagged — a comment before the error type, and a tab after a keyword, change nothing
fn flagged_after_comment_and_tab(a: bool, b: bool, c: bool, d: bool, e: bool) -> Result<u8, String> {
    result! {
        // what can go wrong
        -> Result<_, String>;
        let!	first = load(a);
        if first { if b { if c { if d { if e { do! store(first); } } } } }
        return 1;
    }
}

// clean — types written as macros are no code, in any field
struct CleanTypeMacros(Token![fn], Token![self]);

// clean — the code is only spelled out, never run
fn clean_spelled_out() -> &'static str {
    stringify!({ if a { if b { if c { if d { if e { work(); } } } } } })
}

// clean — every item of a macro for tests is test code
#[cfg(test)]
quickcheck! {
    fn clean_first_property(x: u8) -> bool { check(x, true) }
    fn clean_second_property(x: u8) -> bool { check(x, true) }
}
