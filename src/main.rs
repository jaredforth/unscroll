use std::{env, error::Error, fs, io, io::Write, process::{exit, Command}};

#[cfg(windows)]
const HOSTS: &str = r"C:\Windows\System32\drivers\etc\hosts";
#[cfg(not(windows))]
const HOSTS: &str = "/etc/hosts";
#[cfg(target_os = "macos")]
const FLUSH: (&str, &[&str]) = ("dscacheutil", &["-flushcache"]);
#[cfg(windows)]
const FLUSH: (&str, &[&str]) = ("ipconfig", &["/flushdns"]);
// systemd-resolved; other distros: restart nscd/dnsmasq
#[cfg(not(any(target_os = "macos", windows)))]
const FLUSH: (&str, &[&str]) = ("resolvectl", &["flush-caches"]);

const BEGIN: &str = "# BEGIN unscroll";
const END: &str = "# END unscroll";
// Hosts-format or one-domain-per-line lists, merged and de-duplicated.
// ponytail: add more URLs here (e.g. a YouTube list); StevenBlack's social list omits YouTube on purpose.
const LISTS: &[&str] = &[
    "https://raw.githubusercontent.com/StevenBlack/hosts/master/alternates/social-only/hosts",
];
const USAGE: &str = "usage: unscroll <apply|remove|status>  (apply/remove need sudo / an administrator shell)";

type R<T> = Result<T, Box<dyn Error>>;

/// Remove our managed block (if any) from a hosts file.
fn strip(hosts: &str) -> String {
    let (mut out, mut skip) = (String::new(), false);
    for l in hosts.lines() {
        match l {
            BEGIN => skip = true,
            END => skip = false,
            _ if !skip => { out.push_str(l); out.push('\n'); }
            _ => {}
        }
    }
    out
}

/// Turn upstream lists (hosts format or bare domains) into sorted, unique `0.0.0.0 domain` lines.
fn entries(lists: &[String]) -> String {
    lists.iter().flat_map(|l| l.lines())
        .filter_map(|l| l.split_once('#').map_or(l, |x| x.0).split_whitespace().last())
        .filter(|d| d.contains('.') && !d.contains('*') && d.parse::<std::net::Ipv4Addr>().is_err())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter().map(|d| format!("0.0.0.0 {d}\n")).collect()
}

/// Best-effort DNS cache flush for the current OS.
fn flush_dns() {
    let _ = Command::new(FLUSH.0).args(FLUSH.1).output();
}

/// Download one list with curl; `None` (plus a warning) on failure.
fn fetch(url: &str) -> Option<String> {
    match Command::new("curl").args(["-fsSL", "-m", "120", url]).output() {
        Ok(o) if o.status.success() => Some(String::from_utf8_lossy(&o.stdout).into_owned()),
        _ => { eprintln!("warning: could not fetch {url}"); None }
    }
}

/// Add path and a root hint to an I/O error.
fn ctx(path: &str) -> impl Fn(io::Error) -> String + '_ {
    move |e| format!("{path}: {e} (run as root/administrator)")
}

/// Rewrite the hosts file atomically, keeping a one-time backup of the original.
fn write(path: &str, s: &str) -> io::Result<()> {
    let bak = format!("{path}.unscroll.bak");
    if !std::path::Path::new(&bak).exists() { fs::copy(path, &bak)?; }
    let tmp = format!("{path}.unscroll.tmp");
    fs::write(&tmp, s)
        .and_then(|_| fs::metadata(path))
        .and_then(|m| fs::set_permissions(&tmp, m.permissions()))
        .and_then(|_| fs::rename(&tmp, path))
}

fn run(cmd: Option<&str>, path: &str, urls: &[String]) -> R<String> {
    let cur = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    match cmd {
        Some("apply") => {
            let lists: Vec<String> = urls.iter().filter_map(|u| fetch(u)).collect();
            let e = entries(&lists);
            if e.is_empty() { return Err("downloaded list was empty".into()); }
            if cur.lines().any(|l| l == BEGIN) { return Err("already applied; run `unscroll remove` first to refresh".into()); }
            // append only: existing content is never rewritten
            let nl = if cur.is_empty() || cur.ends_with('\n') { "" } else { "\n" };
            fs::OpenOptions::new().append(true).open(path)
                .and_then(|mut f| f.write_all(format!("{nl}{BEGIN}\n{e}{END}\n").as_bytes()))
                .map_err(ctx(path))?;
            flush_dns();
            Ok(format!("blocked {} domains", e.lines().count()))
        }
        Some("remove") => { write(path, &strip(&cur)).map_err(ctx(path))?; flush_dns(); Ok("removed".into()) }
        Some("status") => {
            let n = cur.lines().skip_while(|l| *l != BEGIN).skip(1).take_while(|l| *l != END).count();
            Ok(format!("{n} domains blocked"))
        }
        _ => Err(USAGE.into()),
    }
}

fn main() {
    // UNSCROLL_HOSTS / UNSCROLL_LISTS (space-separated URLs, file:// ok) exist for tests.
    let path = env::var("UNSCROLL_HOSTS").unwrap_or_else(|_| HOSTS.into());
    let urls: Vec<String> = match env::var("UNSCROLL_LISTS") {
        Ok(v) => v.split_whitespace().map(String::from).collect(),
        Err(_) => LISTS.iter().map(|s| s.to_string()).collect(),
    };
    match run(env::args().nth(1).as_deref(), &path, &urls) {
        Ok(m) => println!("{m}"),
        Err(e) => { eprintln!("error: {e}"); exit(1) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let base = "127.0.0.1 localhost\n";
        let e = entries(&["# c
0.0.0.0 0.0.0.0
0.0.0.0 bad.com # x
127.0.0.1 localhost
".into(), "bad.com
also.net
*.wild.org
".into()]);
        assert_eq!(e, "0.0.0.0 also.net
0.0.0.0 bad.com
");
        let with = format!("{base}{BEGIN}\n{e}{END}\n");
        assert_eq!(strip(&with), base);
        assert_eq!(strip(base), base);
    }
}
