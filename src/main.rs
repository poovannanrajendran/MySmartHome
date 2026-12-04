use std::{
    env,
    ffi::OsString,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use smarthome_cli::journal;

const USAGE: &str =
    "Usage: smarthome advance <steps> <state-directory> | smarthome show <state-directory>";

fn run(args: &[OsString]) -> io::Result<String> {
    match args {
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
