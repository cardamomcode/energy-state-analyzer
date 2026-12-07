// A `match` whose arms each name a case and hand over is a table: its flat arms are one outcome.

// clean — complexity 1: twelve flat arms, among them a call, a construction, and a wrapped call
fn clean_lookup_table(kind: Kind) -> Name {
    match kind {
        Kind::Alpha => "alpha",
        Kind::Bravo => label(kind),
        Kind::Charlie => Name::Short("c"),
        Kind::Delta => {
            label(kind)
        },
        Kind::Echo => "echo",
        Kind::Foxtrot => "foxtrot",
        Kind::Golf => "golf",
        Kind::Hotel => "hotel",
        Kind::India => "india",
        Kind::Juliet => "juliet",
        Kind::Kilo => "kilo",
        Kind::Lima => "lima",
    }
}

// flagged — complexity 12: every arm has two steps, so every arm is an outcome
fn flagged_working_arms(kind: Kind) -> Name {
    match kind {
        Kind::Alpha => {
            let text = label(kind);
            trim(text)
        }
        Kind::Bravo => {
            let text = label(kind);
            trim(text)
        }
        Kind::Charlie => {
            let text = label(kind);
            trim(text)
        }
        Kind::Delta => {
            let text = label(kind);
            trim(text)
        }
        Kind::Echo => {
            let text = label(kind);
            trim(text)
        }
        Kind::Foxtrot => {
            let text = label(kind);
            trim(text)
        }
        Kind::Golf => {
            let text = label(kind);
            trim(text)
        }
        Kind::Hotel => {
            let text = label(kind);
            trim(text)
        }
        Kind::India => {
            let text = label(kind);
            trim(text)
        }
        Kind::Juliet => {
            let text = label(kind);
            trim(text)
        }
        Kind::Kilo => {
            let text = label(kind);
            trim(text)
        }
        Kind::Lima => {
            let text = label(kind);
            trim(text)
        }
    }
}

// clean — complexity 4: ten flat arms, a guarded arm, and an arm with a decision of its own
fn clean_mostly_flat(kind: Kind) -> Name {
    match kind {
        Kind::Alpha => "alpha",
        Kind::Bravo => "bravo",
        Kind::Charlie => "charlie",
        Kind::Delta => "delta",
        Kind::Echo => "echo",
        Kind::Foxtrot => "foxtrot",
        Kind::Golf => "golf",
        Kind::Hotel => "hotel",
        Kind::India => "india",
        Kind::Juliet => "juliet",
        Kind::Kilo if ready() => "kilo",
        _ => {
            if ready() { "ready" } else { "waiting" }
        }
    }
}
