# Contributing to Quota

Bug reports, fixes and new providers are welcome. By taking part you agree to the
[Code of Conduct](CODE_OF_CONDUCT.md). Contributions are under the [MIT license](LICENSE).

## Set up

You need Windows 10 or 11 (x64) and Rust 1.82 or later.

```bat
git clone https://github.com/Abiram08/quota.git
cd quota
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p quota-tray -- --open
```

On the GNU toolchain, if the folder path contains a space, use `scripts\cargo.cmd` in place of `cargo`.

Two more checks, for changes you can see:

```bat
:: Every popup page, light and dark, off-screen. Look at the images.
target\debug\quota-tray.exe --preview home.bmp --light --open

:: The website at desktop and phone width: no script errors, nothing that
:: stays invisible, no sideways scrolling, no missing files or icons.
:: Needs Node 22 and Chrome or Edge.
node scripts\check-site.mjs
```

`scripts\test-app.ps1` installs the built installer and drives the real app with mouse, keyboard and UI Automation.

To try a build without touching your own settings, set `QUOTA_CONFIG_DIR` and
`QUOTA_DATA_DIR` to an empty folder first.

The installer needs [Inno Setup 6](https://jrsoftware.org/isinfo.php):
`powershell -File scripts\build-installer.ps1`.

## Rules that do not change

1. Another tool's sign-in is read only. Never refresh, rewrite or delete it.
2. Tokens never reach logs, errors, saved files, tests or screenshots.
3. Nothing is read before the user chooses **Connect**.
4. No telemetry. The only requests are each provider's own usage endpoint.
5. Do not guess an endpoint, path or response shape. If you could not see it work,
   say so and leave the provider reporting "unavailable".
6. A failing provider shows its reason. It never takes the app down.

## Add a provider

1. Find where the tool stores its sign-in on Windows and which address it calls for usage.
2. Implement the `Provider` trait in `crates/core/src/providers/<id>.rs`. Keep parsing in a
   pure function and return a short `ProviderError` with no secret in it.
3. Register it in `providers/mod.rs` and `providers/detect.rs`.
4. Add a test using a response with every secret and personal detail removed.
5. List what it reads in `README.md` and `site/privacy.html`.

## Pull requests

- Branch from `dev` and open the pull request against `dev`.
- Keep one change per pull request.
- Add or update a test for behaviour you change.
- Colours, sizes and spacing come from `crates/tray/ui/style.css`.
- Fill in the pull request template. CI runs clippy, tests and a release build on Windows.
