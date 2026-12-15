//! End-to-end tests: run the real binary against a temp hosts file and file:// lists.
use std::{fs, path::{Path, PathBuf}, process::{Command, Output}};

struct Env { dir: PathBuf, hosts: PathBuf, list: PathBuf }

fn env(name: &str, hosts: &str) -> Env {
    let dir = std::env::temp_dir().join(format!("unscroll-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (h, l) = (dir.join("hosts"), dir.join("list"));
    fs::write(&h, hosts).unwrap();
    fs::write(&l, "0.0.0.0 b.com\n0.0.0.0 a.com\n").unwrap();
    Env { dir, hosts: h, list: l }
}

fn run(e: &Env, arg: &[&str], lists: &[&Path]) -> Output {
    let urls: Vec<String> = lists.iter().map(|p| format!("file://{}", p.display())).collect();
    Command::new(env!("CARGO_BIN_EXE_unscroll")).args(arg)
        .env("UNSCROLL_HOSTS", &e.hosts).env("UNSCROLL_LISTS", urls.join(" ")).output().unwrap()
}
fn out(o: &Output) -> String { String::from_utf8_lossy(&o.stdout).trim().into() }
fn err(o: &Output) -> String { String::from_utf8_lossy(&o.stderr).trim().into() }

#[test]
fn apply_status_remove_roundtrip() {
    let e = env("rt", "127.0.0.1 localhost\n");
    let o = run(&e, &["apply"], &[&e.list]);
    assert_eq!(out(&o), "blocked 2 domains");
    let h = fs::read_to_string(&e.hosts).unwrap();
    assert_eq!(h, "127.0.0.1 localhost\n# BEGIN unscroll\n0.0.0.0 a.com\n0.0.0.0 b.com\n# END unscroll\n");
    assert_eq!(out(&run(&e, &["status"], &[])), "2 domains blocked");
    assert_eq!(out(&run(&e, &["remove"], &[])), "removed");
    assert_eq!(fs::read_to_string(&e.hosts).unwrap(), "127.0.0.1 localhost\n");
    assert_eq!(out(&run(&e, &["status"], &[])), "0 domains blocked");
    // second remove reuses the existing backup
    assert_eq!(out(&run(&e, &["remove"], &[])), "removed");
    assert!(e.dir.join("hosts.unscroll.bak").exists());
}

#[test]
fn apply_adds_missing_newline_and_works_on_empty_file() {
    let e = env("nl", "127.0.0.1 localhost");
    run(&e, &["apply"], &[&e.list]);
    assert!(fs::read_to_string(&e.hosts).unwrap().starts_with("127.0.0.1 localhost\n# BEGIN"));
    let e = env("empty", "");
    run(&e, &["apply"], &[&e.list]);
    assert!(fs::read_to_string(&e.hosts).unwrap().starts_with("# BEGIN"));
}

#[test]
fn apply_twice_is_refused() {
    let e = env("twice", "");
    run(&e, &["apply"], &[&e.list]);
    let o = run(&e, &["apply"], &[&e.list]);
    assert!(!o.status.success());
    assert!(err(&o).contains("already applied"));
}

#[test]
fn unreachable_list_warns_but_others_apply() {
    let e = env("warn", "");
    let o = run(&e, &["apply"], &[&e.dir.join("missing"), &e.list]);
    assert_eq!(out(&o), "blocked 2 domains");
    assert!(err(&o).contains("warning: could not fetch"));
}

#[test]
fn all_lists_failing_is_an_error_and_leaves_hosts_alone() {
    let e = env("empty-list", "x\n");
    let o = run(&e, &["apply"], &[&e.dir.join("missing")]);
    assert!(err(&o).contains("downloaded list was empty"));
    assert_eq!(fs::read_to_string(&e.hosts).unwrap(), "x\n");
}

#[test]
fn usage_and_missing_hosts() {
    let e = env("usage", "");
    for a in [&[][..], &["bogus"][..]] {
        let o = run(&e, a, &[]);
        assert_eq!(o.status.code(), Some(1));
        assert!(err(&o).contains("usage: unscroll"));
    }
    fs::remove_file(&e.hosts).unwrap();
    assert!(err(&run(&e, &["status"], &[])).contains("No such file"));
}

#[test]
fn default_lists_and_hosts_are_used_without_overrides() {
    // No env overrides: reads the real hosts file (read-only `status`).
    let o = Command::new(env!("CARGO_BIN_EXE_unscroll")).arg("status")
        .env_remove("UNSCROLL_HOSTS").env_remove("UNSCROLL_LISTS").output().unwrap();
    assert!(out(&o).ends_with("domains blocked"));
}

#[cfg(unix)]
#[test]
fn permission_errors_are_reported() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |p: &Path, m| fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
    // apply: hosts file not writable
    let e = env("ro-file", "");
    mode(&e.hosts, 0o444);
    let o = run(&e, &["apply"], &[&e.list]);
    // remove: directory not writable, so the backup can't be created
    let e2 = env("ro-dir", "");
    mode(&e2.dir, 0o555);
    let o2 = run(&e2, &["remove"], &[]);
    mode(&e2.dir, 0o755);
    if unsafe { libc_geteuid() } != 0 {
        assert!(err(&o).contains("run as root/administrator"));
        assert!(err(&o2).contains("run as root/administrator"));
    }
}

#[cfg(unix)]
extern "C" { #[link_name = "geteuid"] fn libc_geteuid() -> u32; }
