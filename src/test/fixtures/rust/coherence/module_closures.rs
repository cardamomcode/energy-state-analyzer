// Sixteen closures over sixteen types, each the value of a `const` or `static` in the file.
// flagged: a closure bound by a module-level item is one of the module's functions, so this
// file sprawls exactly as sixteen `fn` items would.

pub const LOAD: fn(Invoice) -> Invoice = |value: Invoice| value;
pub const STORE: fn(Badge) -> Badge = |value: Badge| value;
pub const PRUNE: fn(Thread) -> Thread = |value: Thread| value;
pub static STAMP: fn(Sample) -> Sample = |value: Sample| value;
pub const MERGE: fn(Release) -> Release = |value: Release| value;
pub const SPLIT: fn(Cursor) -> Cursor = |value: Cursor| value;
pub const FLUSH: fn(Token) -> Token = |value: Token| value;
pub static AUDIT: fn(Parcel) -> Parcel = |value: Parcel| value;
pub const FREEZE: fn(Ledger) -> Ledger = |value: Ledger| value;
pub const RENAME: fn(Route) -> Route = |value: Route| value;
pub const ARCHIVE: fn(Draft) -> Draft = |value: Draft| value;
pub static RESTORE: fn(Shard) -> Shard = |value: Shard| value;
pub const PRICE: fn(Quota) -> Quota = |value: Quota| value;
pub const LABEL: fn(Lease) -> Lease = |value: Lease| value;
pub const WEIGH: fn(Probe) -> Probe = |value: Probe| value;
pub static COUNT: fn(Batch) -> Batch = |value: Batch| value;

// clean: a closure bound by a `let`, or by a `const` inside a function, is a detail of that
// function and is not counted.
pub fn details(value: Invoice) -> Invoice {
    let keep = |inner: Invoice| inner;
    const SAME: fn(Invoice) -> Invoice = |inner: Invoice| inner;
    SAME(keep(value))
}
