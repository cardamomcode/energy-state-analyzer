// Two types with nothing between them: neither holds, takes, returns, nor names the other, and
// their names share no word. Reported as two unrelated groups.
pub struct Invoice {
    pub total: u64,
    pub lines: Vec<u64>,
}

pub struct Socket {
    pub port: u16,
    pub host: String,
}

impl Invoice {
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
}

impl Socket {
    pub fn is_local(&self) -> bool {
        self.host == "localhost"
    }
}

// Limitation: a type declared in another inline module is not this `impl`'s declaration, even
// under the same name, so its fields relate nothing here.
pub mod wire {
    pub struct Socket {
        pub billed: super::Invoice,
    }
}
