use std::{
    env,
    ffi::OsString,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use smarthome_cli::{journal, storage};

const USAGE: &str = "Usage: smarthome advance <steps> <state-directory> | smarthome show <state-directory> | smarthome observation ingest <device-uuid> <source> <id> <utc-time> <state> <power-w|missing> | smarthome observation list <device-uuid> <source>";

fn run(args: &[OsString]) -> io::Result<String> {
    match args {
        [command, action, device, source] if command == "observation" && action == "list" => {
            storage::list(&device.to_string_lossy(), &source.to_string_lossy())
        }
        [command, action, device, source, id, time, state, power]
            if command == "observation" && action == "ingest" =>
        {
            let power = power
                .to_str()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid power"))?;
            let power =
                if power == "missing" {
                    None
                } else {
                    Some(power.parse::<i32>().map_err(|_| {
                        io::Error::new(io::ErrorKind::InvalidInput, "invalid power")
                    })?)
                };
            storage::ingest(
                &device.to_string_lossy(),
                &source.to_string_lossy(),
                &id.to_string_lossy(),
                &time.to_string_lossy(),
                &state.to_string_lossy(),
                power,
            )
        }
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

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match run(&args).and_then(|output| io::stdout().write_all(output.as_bytes())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("smarthome: {error}");
            ExitCode::FAILURE
        }
    }
}
