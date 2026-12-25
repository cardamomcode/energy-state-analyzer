// Two types with nothing between them: neither holds, takes, returns, nor names the other, and
// their names share no word. Reported with the blocks below as four unrelated groups.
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

// A type written with a path is declared in another module: the `Socket` above is not its
// declaration, so the `Invoice` it holds relates nothing. The block still joins the `Socket`
// above, because it writes that name and names are matched by text.
pub mod wire {
    pub struct Socket {
        pub billed: super::Invoice,
    }
}

impl wire::Socket {
    pub fn is_billed(&self) -> bool {
        self.billed.total > 0
    }
}

// A type the file does not declare keeps its arguments, and a field of that type is no relation:
// `Invoice` holds a `Vec` and is still not related to this block.
impl Summary for Vec<u8> {
    fn summary(&self) -> usize {
        self.len()
    }
}

// Only a type is held. A variant named like another type, and the last name of a path into
// another crate, relate nothing: `State` stands alone.
pub enum State {
    Invoice,
    Failed(std::io::Socket),
}

impl State {
    pub fn is_failed(&self) -> bool {
        matches!(self, Self::Failed(_))
    }
}
