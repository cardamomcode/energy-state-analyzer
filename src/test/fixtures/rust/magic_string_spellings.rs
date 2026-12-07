fn kind(s: &str, t: &[u8]) -> u8 {
    if s == r"raw" || s == "raw" {
        return 1;
    }
    if s == r#"guard"# || s == "guard" {
        return 2;
    }
    if t == b"by" || t == b"by" {
        return 3;
    }
    0
}
