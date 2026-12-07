use std::process::{Command, Output};

fn probe(vars: &[(&str, &str)]) -> Output {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", "transport_child", "--nocapture"])
        .env_clear()
        .env("TRANSPORT_PROBE", "1")
        .env("PGPORT", "1")
        .env("PGUSER", "synthetic")
        .env("PGDATABASE", "synthetic");
    command.envs(vars.iter().copied()).output().unwrap()
}

#[test]
fn transport_child() {
    if std::env::var_os("TRANSPORT_PROBE").is_some()
        && let Err(err) = smarthome_cli::storage::ready()
    {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

#[test]
fn transport_configuration_is_explicit_and_local() {
    let cases: &[(&[(&str, &str)], &str)] = &[
        (&[("PGHOST", "127.0.0.1")], "absolute Unix socket"),
        (&[("PGHOST", "relative")], "absolute Unix socket"),
        (
            &[
                ("PGHOST", "127.0.0.1"),
                ("SMARTHOME_PG_TRANSPORT", "unexpected"),
            ],
            "unsupported PostgreSQL transport",
        ),
        (
            &[
                ("PGHOST", "localhost"),
                ("SMARTHOME_PG_TRANSPORT", "loopback-tcp"),
            ],
            "requires PGHOST=127.0.0.1",
        ),
        (
            &[
                ("PGHOST", "127.0.0.2"),
                ("SMARTHOME_PG_TRANSPORT", "loopback-tcp"),
            ],
            "requires PGHOST=127.0.0.1",
        ),
        (
            &[
                ("PGHOST", "/tmp"),
                ("SMARTHOME_PG_TRANSPORT", "loopback-tcp"),
            ],
            "requires PGHOST=127.0.0.1",
        ),
        (
            &[
                ("PGHOST", "127.0.0.1"),
                ("SMARTHOME_PG_TRANSPORT", "loopback-tcp"),
            ],
            "requires a nonempty PGPASSWORD",
        ),
        (
            &[
                ("PGHOST", "127.0.0.1"),
                ("SMARTHOME_PG_TRANSPORT", "loopback-tcp"),
                ("PGPASSWORD", ""),
            ],
            "requires a nonempty PGPASSWORD",
        ),
    ];
    for (vars, expected) in cases {
        let output = probe(vars);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
    }
    for vars in [
        vec![("PGHOST", "/nonexistent-synthetic-socket")],
        vec![
            ("PGHOST", "127.0.0.1"),
            ("SMARTHOME_PG_TRANSPORT", "loopback-tcp"),
            ("PGPASSWORD", "synthetic-password"),
        ],
    ] {
        let output = probe(&vars);
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("error connecting to server"), "{stderr}");
        assert!(!stderr.contains("synthetic-password"));
    }
}
