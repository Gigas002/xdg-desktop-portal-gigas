# xdg-desktop-portal-gigas

xdg-desktop-portal-gigas's command line: a slim `main` (docs/ARCHITECTURE.md §1.2) over `xdg-desktop-portal-gigas-app`. It
prints for scripts and pipes; the interactive frontend is `xdg-desktop-portal-gigas-tui`.

May depend on: `xdg-desktop-portal-gigas-app` ([crates/README.md](../README.md)).

```sh
xdg-desktop-portal-gigas            # Hello, world!
xdg-desktop-portal-gigas Ada        # Hello, Ada!
```

As the project grows, the binary gets the modules of ARCHITECTURE.md §4.2 (`cli/` with
clap, `config/`, `settings/`, `logger/`, `commands/`) as it needs them; `app/` stays the
place that runs the use case and writes to the `Write` it is given.

Exit codes: 0 success (a closed stdout too), 1 the output couldn't be written.

Features: `extra` (forwards `xdg-desktop-portal-gigas-app/extra`; prints a second greeting).
