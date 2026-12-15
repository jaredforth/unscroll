use std::{env, fs, io::Write, process::{exit, Command}};

#[cfg(windows)]
const HOSTS: &str = r"C:\Windows\System32\drivers\etc\hosts";
#[cfg(not(windows))]
const HOSTS: &str = "/etc/hosts";
const BEGIN: &str = "# BEGIN unscroll";
const END: &str = "# END unscroll";
// Hosts-format or one-domain-per-line lists, merged and de-duplicated.
// ponytail: add more URLs here (e.g. a YouTube list); StevenBlack's social list omits YouTube on purpose.
const LISTS: &[&str] = &[
    "https://raw.githubusercontent.com/StevenBlack/hosts/master/alternates/social-only/hosts",
];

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
        .filter_map(|l| l.split('#').next()?.split_whitespace().last())
        .filter(|d| d.contains('.') && !d.contains('*') && d.parse::<std::net::Ipv4Addr>().is_err())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter().map(|d| format!("0.0.0.0 {d}\n")).collect()
}

/// Best-effort DNS cache flush for the current OS.
fn flush_dns() {
    let (cmd, args): (&str, &[&str]) = match env::consts::OS {
        "macos" => ("dscacheutil", &["-flushcache"]),
        "windows" => ("ipconfig", &["/flushdns"]),
        _ => ("resolvectl", &["flush-caches"]), // systemd-resolved; other distros: restart nscd/dnsmasq
    };
    let _ = Command::new(cmd).args(args).output();
}

fn die(m: &str) -> ! { eprintln!("error: {m}"); exit(1) }

fn write(s: &str) {
    let e = |e: std::io::Error| die(&format!("{HOSTS}: {e} (run as root/administrator)"));
    // only `remove` rewrites the file; keep a one-time backup of the original, never overwritten
    let bak = format!("{HOSTS}.unscroll.bak");
    if !std::path::Path::new(&bak).exists() { fs::copy(HOSTS, &bak).map_err(e).ok(); }
    // write a temp file and rename over it, so a failure never leaves a half-written hosts file
    let tmp = format!("{HOSTS}.unscroll.tmp");
    fs::write(&tmp, s).unwrap_or_else(|x| e(x));
    fs::set_permissions(&tmp, fs::metadata(HOSTS).unwrap().permissions()).unwrap_or_else(|x| e(x));
    fs::rename(&tmp, HOSTS).unwrap_or_else(|x| e(x));
    flush_dns();
}

fn main() {
    let cur = fs::read_to_string(HOSTS).unwrap_or_else(|e| die(&format!("{HOSTS}: {e}")));
    match env::args().nth(1).as_deref() {
        Some("apply") => {
            let lists: Vec<String> = LISTS.iter().filter_map(|u| {
                match Command::new("curl").args(["-fsSL", "-m", "120", u]).output() {
                    Ok(o) if o.status.success() => Some(String::from_utf8_lossy(&o.stdout).into_owned()),
                    _ => { eprintln!("warning: could not fetch {u}"); None }
                }
            }).collect();
            let e = entries(&lists);
            if e.is_empty() { die("downloaded list was empty"); }
            if cur.lines().any(|l| l == BEGIN) { die("already applied; run `unscroll remove` first to refresh"); }
            // append only: existing content is never rewritten
            let mut f = fs::OpenOptions::new().append(true).open(HOSTS)
                .unwrap_or_else(|x| die(&format!("{HOSTS}: {x} (run as root/administrator)")));
            let nl = if cur.ends_with('\n') || cur.is_empty() { "" } else { "\n" };
            f.write_all(format!("{nl}{BEGIN}\n{e}{END}\n").as_bytes()).unwrap_or_else(|x| die(&x.to_string()));
            flush_dns();
            println!("blocked {} domains", e.lines().count());
        }
        Some("remove") => { write(&strip(&cur)); println!("removed"); }
        Some("status") => {
            let n = cur.lines().skip_while(|l| *l != BEGIN).skip(1).take_while(|l| *l != END).count();
            println!("{n} domains blocked");
        }
        _ => die("usage: unscroll <apply|remove|status>  (apply/remove need sudo / an administrator shell)"),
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
