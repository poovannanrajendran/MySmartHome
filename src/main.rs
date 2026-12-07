use std::{
    env,
    ffi::OsString,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use smarthome_cli::{buffer, collector, journal, metrics, storage};

const USAGE: &str = "Usage: smarthome serve | smarthome collect <state-directory> | smarthome session worker | smarthome session work-once | smarthome observation buffer <state-directory> <device-uuid> <source> <id> <utc-time> <state> <power-w|missing> [counter-mwh|missing reset-verified] | smarthome observation replay <state-directory> | smarthome session refresh <device-uuid> <source> | smarthome session list <device-uuid> <source> <limit> [max-gap-seconds] | smarthome advance <steps> <state-directory> | smarthome show <state-directory> | smarthome observation ingest <device-uuid> <source> <id> <utc-time> <state> <power-w|missing> [counter-mwh|missing reset-verified] | smarthome observation list <device-uuid> <source> | smarthome observation history <device-uuid> <source> <limit> [cursor-time cursor-id] | smarthome device register <device-uuid> <source> <external-id> <name> <type> <adapter> | smarthome metric declare <device-uuid> <key> <unit> <kind> | smarthome metric ingest <device-uuid> <source> <sample-id> <key> <observed-at> <value|missing> <quality> <epoch|missing> | smarthome metric history <device-uuid> <source> <key> <limit>";

fn supplied_counter(
    counter: Option<&OsString>,
    reset: Option<&OsString>,
) -> io::Result<(Option<i64>, bool)> {
    match (counter, reset) {
        (None, None) => Ok((None, false)),
        (Some(counter), Some(reset)) => {
            let text = counter
                .to_str()
                .ok_or_else(|| io::Error::other("invalid counter"))?;
            let counter = if text == "missing" {
                None
            } else {
                Some(
                    text.parse::<i64>()
                        .map_err(|_| io::Error::other("invalid counter"))?,
                )
            };
            let reset = reset
                .to_str()
                .and_then(|s| s.parse::<bool>().ok())
                .ok_or_else(|| io::Error::other("invalid reset flag"))?;
            Ok((counter, reset))
        }
        _ => Err(io::Error::other(
            "counter and reset flag must be supplied together",
        )),
    }
}

fn supplied_power(power: &OsString) -> io::Result<Option<i32>> {
    let text = power
        .to_str()
        .ok_or_else(|| io::Error::other("invalid power"))?;
    if text == "missing" {
        Ok(None)
    } else {
        Ok(Some(
            text.parse::<i32>()
                .map_err(|_| io::Error::other("invalid power"))?,
        ))
    }
}

fn run(args: &[OsString]) -> io::Result<String> {
    match args {
        [
            command,
            action,
            device,
            source,
            external_id,
            name,
            device_type,
            adapter,
        ] if command == "device" && action == "register" => metrics::register_device(
            &device.to_string_lossy(),
            &source.to_string_lossy(),
            &external_id.to_string_lossy(),
            &name.to_string_lossy(),
            &device_type.to_string_lossy(),
            &adapter.to_string_lossy(),
        ),
        [command, action, device, key, unit, kind]
            if command == "metric" && action == "declare" =>
        {
            metrics::declare_metric(
                &device.to_string_lossy(),
                &key.to_string_lossy(),
                &unit.to_string_lossy(),
                &kind.to_string_lossy(),
            )
        }
        [
            command,
            action,
            device,
            source,
            id,
            key,
            observed,
            value,
            quality,
            epoch,
        ] if command == "metric" && action == "ingest" => {
            let value = value
                .to_str()
                .ok_or_else(|| io::Error::other("invalid metric value"))?;
            let value = if value == "missing" {
                None
            } else {
                Some(value)
            };
            let epoch = epoch
                .to_str()
                .ok_or_else(|| io::Error::other("invalid metric epoch"))?;
            let epoch = if epoch == "missing" {
                None
            } else {
                Some(epoch)
            };
            metrics::ingest(
                &device.to_string_lossy(),
                &source.to_string_lossy(),
                &id.to_string_lossy(),
                &key.to_string_lossy(),
                &observed.to_string_lossy(),
                value,
                &quality.to_string_lossy(),
                epoch,
            )
        }
        [command, action, device, source, key, limit]
            if command == "metric" && action == "history" =>
        {
            let limit = limit
                .to_str()
                .and_then(|value| value.parse::<usize>().ok())
                .filter(|limit| *limit > 0)
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "invalid metric history limit")
                })?;
            metrics::history(
                &device.to_string_lossy(),
                &source.to_string_lossy(),
                &key.to_string_lossy(),
                limit,
            )
        }
        [command, action, directory] if command == "observation" && action == "replay" => {
            buffer::replay(Path::new(directory))
        }
        [
            command,
            action,
            directory,
            device,
            source,
            id,
            time,
            state,
            power,
        ] if command == "observation" && action == "buffer" => {
            let power = supplied_power(power)?;
            buffer::enqueue(
                Path::new(directory),
                buffer::Observation {
                    device: device.to_string_lossy().into_owned(),
                    source: source.to_string_lossy().into_owned(),
                    id: id.to_string_lossy().into_owned(),
                    time: time.to_string_lossy().into_owned(),
                    state: state.to_string_lossy().into_owned(),
                    power,
                    counter: storage::CounterReading::default(),
                },
            )
        }
        [
            command,
            action,
            directory,
            device,
            source,
            id,
            time,
            state,
            power,
            counter,
            reset,
        ] if command == "observation" && action == "buffer" => {
            let power = supplied_power(power)?;
            let (counter, reset) = supplied_counter(Some(counter), Some(reset))?;
            buffer::enqueue(
                Path::new(directory),
                buffer::Observation {
                    device: device.to_string_lossy().into_owned(),
                    source: source.to_string_lossy().into_owned(),
                    id: id.to_string_lossy().into_owned(),
                    time: time.to_string_lossy().into_owned(),
                    state: state.to_string_lossy().into_owned(),
                    power,
                    counter: storage::CounterReading {
                        counter_mwh: counter,
                        reset_verified: reset,
                    },
                },
            )
        }
        [command, action] if command == "session" && action == "work-once" => {
            storage::projection_work_once()
        }
        [command, action] if command == "session" && action == "worker" => {
            storage::projection_worker()
        }
        [command, action, device, source] if command == "session" && action == "refresh" => {
            storage::refresh_sessions(&device.to_string_lossy(), &source.to_string_lossy())
        }
        [command, action, device, source, limit] if command == "session" && action == "list" => {
            session_list(device, source, limit, None)
        }
        [command, action, device, source, limit, gap]
            if command == "session" && action == "list" =>
        {
            session_list(device, source, limit, Some(gap))
        }
        [command, action, device, source] if command == "observation" && action == "list" => {
            storage::list(&device.to_string_lossy(), &source.to_string_lossy())
        }
        [command, action, device, source, limit]
            if command == "observation" && action == "history" =>
        {
            history_list(device, source, limit, None)
        }
        [
            command,
            action,
            device,
            source,
            limit,
            cursor_time,
            cursor_id,
        ] if command == "observation" && action == "history" => {
            history_list(device, source, limit, Some((cursor_time, cursor_id)))
        }
        [command, action, device, source, id, time, state, power]
            if command == "observation" && action == "ingest" =>
        {
            let power = supplied_power(power)?;
            storage::ingest(
                &device.to_string_lossy(),
                &source.to_string_lossy(),
                &id.to_string_lossy(),
                &time.to_string_lossy(),
                &state.to_string_lossy(),
                power,
                storage::CounterReading::default(),
            )
        }
        [
            command,
            action,
            device,
            source,
            id,
            time,
            state,
            power,
            counter,
            reset,
        ] if command == "observation" && action == "ingest" => {
            let power = supplied_power(power)?;
            let (counter, reset) = supplied_counter(Some(counter), Some(reset))?;
            storage::ingest(
                &device.to_string_lossy(),
                &source.to_string_lossy(),
                &id.to_string_lossy(),
                &time.to_string_lossy(),
                &state.to_string_lossy(),
                power,
                storage::CounterReading {
                    counter_mwh: counter,
                    reset_verified: reset,
                },
            )
        }
        [command] if command == "serve" => smarthome_cli::api::serve(),
        [flag] if flag == "--help" || flag == "-h" => Ok(format!("{USAGE}\n")),
        [command, directory] if command == "show" => journal::show(Path::new(directory)),
        [command, count, directory] if command == "advance" => {
            let count = count
                .to_str()
                .and_then(|text| text.parse::<usize>().ok())
                .filter(|count| *count > 0)
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "steps must be a positive integer",
                    )
                })?;
            journal::advance(Path::new(directory), count)
        }
        _ => Err(io::Error::new(io::ErrorKind::InvalidInput, USAGE)),
    }
}

fn history_list(
    device: &OsString,
    source: &OsString,
    limit: &OsString,
    cursor: Option<(&OsString, &OsString)>,
) -> io::Result<String> {
    let limit = limit
        .to_str()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid history limit"))?;
    let cursor = cursor.map(|(time, id)| (time.to_string_lossy(), id.to_string_lossy()));
    let cursor = cursor
        .as_ref()
        .map(|(time, id)| (time.as_ref(), id.as_ref()));
    storage::history(
        &device.to_string_lossy(),
        &source.to_string_lossy(),
        limit,
        cursor,
    )
}

fn session_list(
    device: &OsString,
    source: &OsString,
    limit: &OsString,
    gap: Option<&OsString>,
) -> io::Result<String> {
    let parse = |value: &OsString| {
        value
            .to_str()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "limit and max gap must be positive integers",
                )
            })
    };
    let limit = usize::try_from(parse(limit)?)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid limit"))?;
    let gap = gap.map(parse).transpose()?.unwrap_or(900);
    storage::sessions(
        &device.to_string_lossy(),
        &source.to_string_lossy(),
        limit,
        gap,
    )
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let [command, directory] = args.as_slice()
        && command == "collect"
    {
        return match collector::collect(
            Path::new(directory),
            io::stdin().lock(),
            io::stdout().lock(),
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("smarthome: {error}");
                ExitCode::FAILURE
            }
        };
    }
    match run(&args).and_then(|output| io::stdout().write_all(output.as_bytes())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("smarthome: {error}");
            ExitCode::FAILURE
        }
    }
}
