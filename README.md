# xdg-desktop-portal-gigas

Extensible XDG Desktop Portal backend with script-driven terminal file chooser

## Install

```sh
cargo install --path crates/xdg-desktop-portal-gigas
```

## Usage

```sh
xdg-desktop-portal-gigas --help
```

## Development

```sh
scripts/gates.sh      # every check CI runs: fmt, typos, crate rules, deny, clippy and tests x3, docs
scripts/stress.sh 20  # every test binary 20 times in parallel
```

[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) describes the layout and the rules;
[`crates/README.md`](crates/README.md) the crates and what each may depend on.

## License

GPL-3.0-or-later, see [LICENSE](LICENSE).
