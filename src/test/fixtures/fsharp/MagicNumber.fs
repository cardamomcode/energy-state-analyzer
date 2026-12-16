module MagicNumber

let maxRetries = 5

// clean — not flagged by magic number
let cleanCommonValues (x: float) =
    let total = x * 1.0
    total + 0.0

// flagged — magic number
let flaggedMagicNumbers (price: float) =
    let total = price * 1.08
    if total > 50.0 then total + 15.75 else total

// clean — not flagged by magic number
let cleanNegativeValue (flag: bool) = if flag then -1 else 1

// flagged — magic number written in another radix
let flaggedOtherRadix (flags: int) = (flags &&& 0xFF) + 0o17 + 0b101

// flagged — magic number with a type suffix, reported once with its suffix
let flaggedSuffixed (count: int64) (ratio: float32) = float32 (count + 10L) * ratio * 2.5f

// clean — a suffixed number on the allowlist
let cleanSuffixedCommonValue (count: int64) = count + 1L

// flagged — magic number: a let inside a function does not name its number
let flaggedLocalLet (price: float) =
    let rate = 0.25
    price * rate

// clean — not flagged by magic number: each enum case names its value
type StatusCode =
    | Good = 0x0
    | Uncertain = 0x40000000
    | Bad = 100
