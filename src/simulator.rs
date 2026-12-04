use std::fmt::Write;

use crate::domain::{Observation, Session, Signal};

// Journal v1 depends on this immutable fixture and its text representation.
const SCENARIO: [Observation; 5] = [
    Observation {
        elapsed_s: 0,
        signal: Signal::Waiting,
    },
    charging(60, 10),
    charging(18_060, 6),
    charging(36_060, 6),
    Observation {
        elapsed_s: 36_061,
        signal: Signal::Offline,
    },
];

const fn charging(elapsed_s: u64, amps: u32) -> Observation {
    Observation {
        elapsed_s,
        signal: Signal::Charging { volts: 240, amps },
    }
}

pub(crate) const STEP_COUNT: usize = SCENARIO.len();

pub(crate) fn readings(steps: usize) -> String {
    let mut text = String::new();
    for observation in &SCENARIO[..steps] {
        writeln!(&mut text, "{observation}").expect("writing to String succeeds");
    }
    text
}

pub(crate) fn report(steps: usize) -> String {
    let mut session = Session::default();
    for observation in &SCENARIO[..steps] {
        session.observe(*observation);
    }
    format!("{}{session}", readings(steps))
}
