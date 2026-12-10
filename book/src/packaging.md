# Debian Packaging

`tangibles-chess` is packaged as a Debian package (`.deb`) using
[`cargo-deb`](https://github.com/kornelski/cargo-deb). The package metadata
lives in `[package.metadata.deb]` of `crates/app/Cargo.toml` — the crate that
produces the `tangibles-chess` binary.

## Package contents

| Source | Installed to | Purpose |
| --- | --- | --- |
| `target/release/tangibles-chess` | `/usr/bin/tangibles-chess` | Application binary |
| `crates/app/assets/icons/io.github.smearor.tangibles_chess.svg` | `/usr/share/icons/hicolor/scalable/apps/` | Theme icon |
| `crates/app/packaging/io.github.smearor.tangibles_chess.desktop` | `/usr/share/applications/` | Desktop entry |
| `crates/app/packaging/io.github.smearor.tangibles_chess.metainfo.xml` | `/usr/share/metainfo/` | AppStream metadata |

Runtime dependencies (GTK4, libadwaita, ...) are resolved automatically via
`depends = "$auto"`.

## Build

```bash
cargo install cargo-deb   # once
cargo deb -p tangibles-chess
```

`cargo-deb` builds the release binary and writes the package to
`target/debian/tangibles-chess_<version>_<arch>.deb`.

## Install

```bash
sudo dpkg -i target/debian/tangibles-chess_*.deb
```

Verify with:

```bash
which tangibles-chess
desktop-file-validate /usr/share/applications/io.github.smearor.tangibles_chess.desktop
gtk4-update-icon-cache -q /usr/share/icons/hicolor   # refresh icon cache
```

The desktop entry then shows up as **Tangibles Chess** in launchers; the
swipe launcher references it via `desktop_file_path` (`app_launcher_widget`)
in `games_area`.

## Runtime requirements

The tangible modes additionally need the `tangible-objects` daemon reachable
at `http://127.0.0.1:8080` (see [Tangible Setup](./tangible-setup.md)).
Without it the app falls back to multi-touch play.
