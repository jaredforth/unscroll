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

## License

MIT
