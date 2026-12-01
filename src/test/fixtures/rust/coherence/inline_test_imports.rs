// One production import; the inline test module draws on eleven crates of its own.
use ledger::Entry;

pub fn run(entry: Entry) -> Entry {
    entry
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpha::ProbeAlpha;
    use beta::ProbeBeta;
    use gamma::ProbeGamma;
    use delta::ProbeDelta;
    use epsilon::ProbeEpsilon;
    use zeta::ProbeZeta;
    use eta::ProbeEta;
    use theta::ProbeTheta;
    use iota::ProbeIota;
    use kappa::ProbeKappa;
    use lambda::ProbeLambda;

    #[test]
    fn runs() {}
}
