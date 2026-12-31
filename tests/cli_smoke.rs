use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_HOME: AtomicU64 = AtomicU64::new(0);

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_del")
}

fn home_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = NEXT_HOME.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "del_cli_smoke_{}_{}_{}",
        std::process::id(),
        seq,
        nanos
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(home: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("DEL_LANG", "es")
        .output()
        .unwrap()
}

#[test]
fn delete_history_and_undo() {
    let home = home_dir();
    let file = home.join("a.txt");
    fs::write(&file, b"hola").unwrap();

    let del = run(&home, &[file.to_str().unwrap()]);
    assert!(del.status.success());
    assert!(!file.exists());

    let history = run(&home, &["--history"]);
    assert!(history.status.success());
    let exported = run(&home, &["--history", "--export", "json"]);
    assert!(exported.status.success());
    let stdout = String::from_utf8_lossy(&exported.stdout);
    assert!(stdout.contains("a.txt"));

    let undo = run(&home, &["undo"]);
    assert!(undo.status.success());
    assert_eq!(fs::read(&file).unwrap(), b"hola");

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn dry_run_and_force_work() {
    let home = home_dir();
    let file = home.join("b.txt");
    fs::write(&file, b"data").unwrap();

    let dry = run(&home, &["--dry-run", file.to_str().unwrap()]);
    assert!(dry.status.success());
    assert!(file.exists());

    let forced = run(&home, &["--permanent", "--force", file.to_str().unwrap()]);
    assert!(forced.status.success());
    assert!(!file.exists());

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn stats_export_and_import_roundtrip() {
    let home = home_dir();
    let file = home.join("c.txt");
    fs::write(&file, b"stats").unwrap();
    assert!(run(&home, &[file.to_str().unwrap()]).status.success());

    let stats = run(&home, &["stats"]);
    assert!(stats.status.success());
    assert!(String::from_utf8_lossy(&stats.stdout).contains("1"));

    let export = run(&home, &["--history", "--export", "json"]);
    assert!(export.status.success());
    let exported = home.join("export.json");
    fs::write(&exported, &export.stdout).unwrap();

    let imported = run(&home, &["--import", exported.to_str().unwrap()]);
    assert!(imported.status.success());

    let _ = fs::remove_dir_all(&home);
}

#[cfg(unix)]
#[test]
fn broken_symlink_is_deleted_and_restored() {
    use std::os::unix::fs::symlink;

    let home = home_dir();
    let link = home.join("broken");
    symlink(home.join("missing-target"), &link).unwrap();

    let del = run(&home, &[link.to_str().unwrap()]);
    assert!(del.status.success());
    assert!(fs::symlink_metadata(&link).is_err());

    let undo = run(&home, &["undo"]);
    assert!(undo.status.success());
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );

    let _ = fs::remove_dir_all(&home);
}
