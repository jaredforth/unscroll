<p align="center"><img src="assets/logo.svg" width="96" alt="unscroll"></p>

<p align="center"><a href="https://github.com/jaredforth/unscroll/actions/workflows/ci.yml"><img src="https://github.com/jaredforth/unscroll/actions/workflows/ci.yml/badge.svg" alt="CI: tests, 100% coverage required"></a> <img src="https://img.shields.io/badge/coverage-100%25-brightgreen" alt="coverage 100%"></p>

# unscroll

A tiny Rust CLI that blocks social media websites on your machine. No dependencies, no daemon, no account.

It downloads [StevenBlack's social-only hosts list](https://github.com/StevenBlack/hosts) (Facebook, Instagram, Threads, X/Twitter, TikTok, Reddit, Snapchat, LinkedIn, Pinterest, ...), de-duplicates it, and writes it into the hosts file inside a marked block pointing every domain at `0.0.0.0`. Everything outside the block is left alone. Sibling of `ungaze`.

## Install

```sh
cargo install unscroll
```

## Use

```sh
sudo unscroll apply    # download the list and append it to /etc/hosts
sudo unscroll remove   # remove the block
unscroll status        # how many domains are blocked
```

Works on macOS, Linux and Windows. Needs `curl` and root / an administrator shell. `apply` only appends a marked block; `remove` strips it (atomic write, one-time backup at `<hosts>.unscroll.bak`). To refresh the list, `remove` then `apply`.

## Limits

- Anyone with sudo can run `remove`.
- Browsers using DNS-over-HTTPS bypass `/etc/hosts`; turn that off or use a DNS filter as well.
- Domain-level only. Doesn't cover YouTube; add a list in `LISTS`.

## Development

```sh
cargo llvm-cov --fail-under-lines 100 --fail-under-functions 100 --fail-under-regions 100
```

CI enforces 100% line, function and region coverage. Tests run the real binary against a temp hosts file (`UNSCROLL_HOSTS`) and `file://` lists (`UNSCROLL_LISTS`).

## License

MIT
