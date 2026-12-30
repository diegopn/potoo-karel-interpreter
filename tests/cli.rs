use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FILE: AtomicUsize = AtomicUsize::new(0);

struct Source(std::path::PathBuf);
impl Source {
    fn new(text: &str) -> Self {
        let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("potoo-karel-test-{}-{id}.java", std::process::id()));
        fs::write(&path, text).unwrap();
        Self(path)
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn cli_help_options_and_errors() {
    let binary = env!("CARGO_BIN_EXE_potoo-karel");
    let help = Command::new(binary).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("--size"));
    let source = Source::new("class A extends Karel { public void run() { move(); } }");
    let output = Command::new(binary)
        .arg(&source.0)
        .args(["--size", "2", "1", "--seed", "42"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("(2, 1)"));
    let failure = Command::new(binary)
        .arg(&source.0)
        .args(["--size", "1", "1"])
        .output()
        .unwrap();
    assert!(!failure.status.success());
    assert!(String::from_utf8_lossy(&failure.stderr).contains("wall"));
    let invalid = Command::new(binary)
        .arg(&source.0)
        .arg("--unknown")
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("Usage:"));
}
