use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "mysmarthome-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_smarthome"))
            .current_dir(&self.0)
            .args(args)
            .arg("scenario")
            .output()
            .unwrap()
    }

    fn output(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn restart_recovers_active_and_interrupted_session_without_double_counting() {
    let sandbox = Sandbox::new();
    let waiting = sandbox.output(&["advance", "1"]);
    assert!(waiting.contains("state=waiting"));
    assert!(!waiting.contains("session=1"));

    let active = sandbox.output(&["advance", "2"]);
    assert!(active.contains("power_w=2400"));
    assert!(active.contains("power_w=1440"));
    assert!(active.contains("session=1 state=charging estimated_kwh=12.000"));
    assert_eq!(active, sandbox.output(&["show"]));

    let interrupted = sandbox.output(&["advance", "99"]);
    assert!(interrupted.contains("source=simulator"));
    assert!(interrupted.contains("quality=missing"));
    assert!(interrupted.contains("session=1 state=interrupted estimated_kwh=19.200"));
    assert!(!interrupted.contains("session=2"));
    assert_eq!(interrupted, sandbox.output(&["show"]));
    assert_eq!(interrupted, sandbox.output(&["advance", "99"]));
}

#[test]
fn corrupt_journal_is_rejected_and_preserved() {
    let sandbox = Sandbox::new();
    sandbox.output(&["advance", "1"]);
    let journal = sandbox.0.join("scenario/events.v1");
    fs::write(&journal, b"damaged\n").unwrap();
    assert!(!sandbox.run(&["advance", "1"]).status.success());
    assert_eq!(fs::read(journal).unwrap(), b"damaged\n");
}

#[test]
fn concurrent_advances_commit_distinct_steps() {
    let sandbox = Sandbox::new();
    let launch = || {
        Command::new(env!("CARGO_BIN_EXE_smarthome"))
            .current_dir(&sandbox.0)
            .args(["advance", "1", "scenario"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap()
    };
    let mut first = launch();
    let mut second = launch();
    assert!(first.wait().unwrap().success());
    assert!(second.wait().unwrap().success());
    let output = sandbox.output(&["show"]);
    assert_eq!(output.matches("source=simulator quality=").count(), 2);
    assert!(output.contains("session=1 state=charging"));
}
