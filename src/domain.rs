use std::fmt;

#[derive(Clone, Copy)]
pub(crate) enum Signal {
    Waiting,
    Charging { volts: u32, amps: u32 },
    Offline,
}

#[derive(Clone, Copy)]
pub(crate) struct Observation {
    pub elapsed_s: u64,
    pub signal: Signal,
}

impl fmt::Display for Observation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "elapsed_s={} source=simulator ", self.elapsed_s)?;
        match self.signal {
            Signal::Waiting => write!(f, "quality=simulated state=waiting"),
            Signal::Charging { volts, amps } => write!(
                f,
                "quality=simulated state=charging voltage_v={volts} current_a={amps} power_w={}",
                u64::from(volts) * u64::from(amps)
            ),
            Signal::Offline => write!(f, "quality=missing state=offline"),
        }
    }
}

#[derive(Default)]
pub(crate) struct Session {
    start_s: Option<u64>,
    last_charging: Option<Observation>,
    end_s: Option<u64>,
    watt_seconds: u64,
    active_seconds: u64,
}

impl Session {
    pub fn observe(&mut self, observation: Observation) {
        match observation.signal {
            Signal::Waiting => {}
            Signal::Charging { .. } => {
                self.start_s.get_or_insert(observation.elapsed_s);
                if let Some(previous) = self.last_charging
                    && let Signal::Charging { volts, amps } = previous.signal
                {
                    let seconds = observation.elapsed_s - previous.elapsed_s;
                    self.watt_seconds += u64::from(volts) * u64::from(amps) * seconds;
                    self.active_seconds += seconds;
                }
                self.last_charging = Some(observation);
            }
            Signal::Offline => {
                if self.last_charging.take().is_some() {
                    self.end_s = Some(observation.elapsed_s);
                }
            }
        }
    }
}

impl fmt::Display for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(start_s) = self.start_s else {
            return Ok(());
        };
        let state = if self.end_s.is_some() {
            "interrupted"
        } else {
            "charging"
        };
        let milli_kwh = (self.watt_seconds + 1800) / 3600;
        write!(
            f,
            "session=1 state={state} estimated_kwh={}.{:03} measured_kwh=unknown start_s={start_s} active_s={}",
            milli_kwh / 1000,
            milli_kwh % 1000,
            self.active_seconds
        )?;
        if let Some(end_s) = self.end_s {
            write!(
                f,
                " offline_observed_s={end_s} end_s=unknown completeness=partial"
            )?;
        }
        writeln!(f)
    }
}
