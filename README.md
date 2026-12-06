# Quota

See how much of your AI coding limits you have left, and when they reset, from the Windows taskbar.

Quota is a small Windows tray app for 13 AI coding subscriptions and APIs: Claude Code, Codex / ChatGPT, GitHub Copilot, Grok, OpenRouter, Gemini CLI, OpenCode Go, Z.AI, Kimi Code, MiniMax, Command Code, DeepSeek and Kimi API. It reads the sign-in each tool already keeps on your PC. It runs entirely on your machine: no Quota account, no server, and no telemetry.

Quota is free and open source under the [MIT license](LICENSE). Every line that reads a sign-in or calls a provider is in this repository, so you can check exactly what it does.

[![MIT license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![Windows release](https://img.shields.io/github/v/release/Abiram08/quota)](https://github.com/Abiram08/quota/releases/latest)
[![PRs welcome](https://img.shields.io/badge/PRs-welcome-brightgreen)](CONTRIBUTING.md)
[![Website](https://img.shields.io/badge/site-abiram08.github.io%2Fquota-ff5a0a)](https://abiram08.github.io/quota/)

<a href="https://slint.dev"><img alt="Made with Slint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" height="48"></a>

Quota is in **public beta** for Windows 10 and 11 (x64). It is not code-signed yet.

## Install

1. Download [quota-setup-x64.exe](https://github.com/Abiram08/quota/releases/latest/download/quota-setup-x64.exe) from [Releases](https://github.com/Abiram08/quota/releases) or the [website](https://abiram08.github.io/quota/). (Releases up to 1.0.0-beta.2 have only the zip.)
2. Run it. It installs for your user, with no admin prompt, and adds Start menu and desktop shortcuts.
3. Open Quota: a welcome screen, then **Add account**, then your limits.

Windows SmartScreen may say the publisher is unknown. If you downloaded the file from this repository or from the website above, choose **More info**, then **Run anyway**. Remove Quota from **Settings > Apps**.

The optional [zip](https://github.com/Abiram08/quota/releases/latest/download/quota-windows-x64.zip) is a portable copy. The release page lists SHA-256 checksums:

```powershell
Get-FileHash .\quota-setup-x64.exe -Algorithm SHA256
```

## Try it

Quota has no login of its own. Sign in to a tool on this PC, then choose **Connect** for it in Quota. Quota reads nothing before that. Subscriptions use the sign-in their own app keeps; API accounts use the key you already set. [Providers](#providers) lists where each one is read from.

| Tool | How Quota finds it |
|---|---|
| Claude Code | Run `claude` and sign in |
| Codex / ChatGPT | Run `codex login` |
| GitHub Copilot | Sign in to Copilot in your editor, or in OpenCode |
| Grok | Run `grok login` |
| OpenRouter | Set `OPENROUTER_API_KEY`, or sign in to OpenRouter in OpenCode |
| The other 8 | Sign in to Gemini CLI, OpenCode or Command Code, or set the API key named in [Providers](#providers) |

Then:

1. Click the Quota icon in the notification area. If it is hidden, open the overflow arrow (^) on the taskbar and drag the icon onto the taskbar.
2. Open a tool's row on **Add account** and choose **Connect**. If you are not signed in, the row offers the tool's own login.
3. Click anywhere else, or press Esc, to close it. Quota opens as a flyout from its tray icon, like the clock or volume, with no taskbar button and no Alt+Tab entry.

A health report, with no secrets, is:

```bat
quota-tray.exe --doctor
```

The first check can take a few seconds. Until it finishes, tools sit under **Checking** and the footer says **Not checked yet**.

## What you see

The tray icon is the Quota mark: white on a dark taskbar, dark on a light one, and red while a limit is almost gone. Hover for a short summary. Click for the full list.

Each connected tool is one row. Its tightest limit is the large number on the right (*9% left*, or *$15.00 left* for a balance; *used* if Settings says so). Under the name: its plan, which limit that is and when it resets (*Monthly · resets in 1d 5h*), and a bar of the same number. The number and bar are green, then amber at 30% left and red at 10% left. Rows are grouped as **Pinned**, **Running out**, **On track** and **Used up**; a pinned row also says **Running low** or **Almost gone**, and any row says **Older data** when its last check failed.

Click a row to open every limit and today's tokens for Claude Code and Codex, and to pin it. Click a limit to copy its reset time. One row is open at a time. Tools that are connected but show no limits sit under the list with the reason: under **Checking** before their first check, and under **Needs attention**, with **Open Add account**, when a check failed.

The footer says how fresh the numbers are and when they update next: *Updated 2m ago · next in 3m*.

### Settings

Open **Settings** from the **…** menu. Changes are written to `config.toml` immediately. Comments you added to that file are kept.

| Setting | Options |
|---|---|
| Start with Windows | On or off |
| Notifications | On or off |
| Check every | 3, 5, 10, or 15 minutes |
| Theme | System, Light, or Dark |
| Show | Figures and bars as what is left (the default), or what is used. |
| Reset times | Countdown (*Resets in 3h 22m*) or clock time |
| Manage accounts | Connect or disconnect each provider |

Notifications fire at 20% left for a session (5-hour) limit and 10% left for weekly and monthly limits (30% and 10% for others), and when your current pace would use up a limit before it resets.

### Keyboard

| Key | Action |
|---|---|
| `R` or `F5` | Refresh now |
| `T` | Cycle the theme |
| `Esc` | Close the menu or the open row, leave Add account or Settings, then close the popup |

Right-click the tray icon for **Open Quota**, **Refresh**, and **Quit** (it asks first). The popup's ••• menu has **Close**, which hides the popup and leaves Quota in the tray.

## Providers

| Provider | Key or sign-in read from | Usage source | How it was checked |
|---|---|---|---|
| Claude Code | `%USERPROFILE%\.claude\.credentials.json` | Claude Code's own cache, else `api.anthropic.com` | Checked against a signed-in install |
| Codex / ChatGPT | `%USERPROFILE%\.codex\auth.json` | `chatgpt.com` usage endpoint | Checked on a Free plan |
| GitHub Copilot | Copilot's or OpenCode's sign-in files | `api.github.com` | Endpoint checked. Quota fields are best-effort. |
| Grok | `%USERPROFILE%\.grok\auth.json` | `cli-chat-proxy.grok.com` | Checked against Grok CLI on Windows |
| OpenRouter | `OPENROUTER_API_KEY`, or OpenCode's sign-in | `openrouter.ai` | Checked on the free tier |
| Gemini CLI | `%USERPROFILE%\.gemini\oauth_creds.json` | `cloudcode-pa.googleapis.com` | Endpoint and sign-in file checked; sign-in on the test PC had expired |
| OpenCode Go | `OPENCODE_API_KEY`, or OpenCode's sign-in | `opencode.ai` | Endpoint checked; the test PC's key was rejected |
| Z.AI | `ZAI_API_KEY` | `api.z.ai` | Endpoint and error replies checked; parser from public client code |
| Kimi Code | `KIMI_CODE_API_KEY` | `api.kimi.com` | Endpoint checked; parser from public client code |
| MiniMax | `MINIMAX_API_KEY` | `api.minimax.io` | Endpoint and error replies checked; parser from public client code |
| Command Code | `COMMAND_CODE_API_KEY`, or `%USERPROFILE%\.commandcode\auth.json` | `api.commandcode.ai` | Endpoint and sign-in file checked; the test PC's key had expired |
| DeepSeek | `DEEPSEEK_API_KEY` | `api.deepseek.com` | Endpoint checked; parser from the official docs |
| Kimi API (Moonshot) | `MOONSHOT_API_KEY` | `api.moonshot.ai` | Endpoint checked; parser from the official docs |

Providers not yet checked with real numbers carry a **Beta** label in the app. "Endpoint checked" means the address answered a made-up key with *unauthorised*, and Quota understood the reply; without a paid account the numbers themselves could not be compared with the provider's website. A prepaid balance has no fixed total, so it shows as an amount left, not a percentage. Rerun every check with `cargo test -p quota-core live -- --ignored --nocapture`.

These endpoints are the ones the tools call. They are not stable public APIs and can change. Quota ignores fields it does not know. If one provider fails, the others still load, and the failed row keeps its last good data marked **Older data**.

Cursor is not metered. It often encrypts its sign-in at rest, and Quota does not decrypt another app's secrets. Amp, Antigravity, Ollama, Devin, and Muse leave no remaining-quota API that Quota can read from local Windows files without a Quota-owned login.

## Configuration

| Path | Contents |
|---|---|
| `%APPDATA%\quota\config.toml` | Settings |
| `%LOCALAPPDATA%\quota\snapshot.json` | The last known limits, used by the app |
| `%LOCALAPPDATA%\quota\notified.json` | Notifications already shown for the current window |
| `%LOCALAPPDATA%\quota\tokens-cache.json` | Daily token totals |

You can edit `config.toml` yourself:

```toml
poll_interval_secs = 180              # 60 or more; failures back off up to 30 minutes
token_scan_interval_secs = 900        # how often Claude and Codex logs are re-read
theme = "system"                      # system, light, or dark
usage_mode = "left"                   # left or used
reset_timers = "relative"             # relative (countdown) or absolute (clock)
enabled_providers = ["claude", "codex", "grok"]   # ids from the table above

[notifications]
enabled = true
session_percent_left = 20
weekly_percent_left = 10
monthly_percent_left = 10
thresholds_percent_left = [30, 10]            # any other limit
pace_warnings = true
```

`QUOTA_CONFIG_DIR` and `QUOTA_DATA_DIR` point Quota at other folders. That is the way to try a build without touching the profile you already use.

## Privacy

- Quota's only network requests go to each provider's own usage endpoint, using the sign-in already on this PC.
- It does not refresh, rewrite, or delete another tool's tokens. If a sign-in has expired, open that tool and let it renew its own.
- Tokens are not written to logs, errors, or Quota's saved files.
- There is no account, no analytics, and no update check.

## Requirements

| | |
|---|---|
| Operating system | Windows 10 version 1809 or later, or Windows 11, x64 |
| To show data | At least one supported tool signed in on this PC |
| To build | Rust 1.82 or later (MSVC or GNU) |

## Build from source

```bat
git clone https://github.com/Abiram08/quota.git
cd quota
cargo build --release
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Release binaries are in `target\release\`.

| Crate | Contents |
|---|---|
| `crates/core` | Providers, limits, pace, configuration, and saved data |
| `crates/tray` | `quota-tray.exe`: the tray icon and the popup |

The popup is drawn with [Slint](https://slint.dev) and its software renderer. There is no WebView and no browser engine. The window is created when you click the tray icon and destroyed when you close it, so Quota uses about 7 MB while it sits in the tray. Its screens are in `crates/tray/ui/*.slint`; `src/model.rs` turns saved data into the rows they show.

`.cargo/config.toml` caps the build at two parallel jobs for machines with little memory. Delete that setting if you do not need it.

On the GNU toolchain, `dlltool` fails when the project path contains a space. Run `scripts\cargo.cmd` instead of `cargo`. It takes the same arguments and builds through a junction at `<drive>:\quota`. Deleting the junction does not delete the project.

To run the app against a scratch profile, set `QUOTA_DATA_DIR` and `QUOTA_CONFIG_DIR` to another folder, such as `.quota` in this repository. `.quota` is gitignored. To build the installer, run `powershell -File scripts\build-installer.ps1` ([Inno Setup 6](https://jrsoftware.org/isinfo.php)).

## Known issues

| What you see | What to do |
|---|---|
| The tray icon is gone after sleep or after Explorer restarts | End `quota-tray.exe` in Task Manager if it is still listed, then start it again. |
| A row says **Older data** | Choose **Refresh**. Open the row to see why; an expired sign-in is renewed by running the tool once. |
| Copilot limits are missing or look wrong | An active Copilot plan is required. The fields are best-effort. |
| **Not checked yet**, for a few seconds after launch | Normal. The first check is still running. |
| SmartScreen says the publisher is unknown | Expected for this unsigned beta. Download only from this repository's Releases or from the website linked above. |

## Feedback

Bugs and gaps go in [GitHub Issues](https://github.com/Abiram08/quota/issues). Include the Windows version, the Quota version from the About dialog or the release tag, the provider, and what you expected. A screenshot or the output of `quota-tray.exe --doctor` helps. Do not paste tokens or `auth.json`.

## Contributing

Quota is open source and built in the open. Issues and pull requests are welcome, from a typo fix to a new provider.

Good places to start:

- **Add a provider.** Open a [new provider request](https://github.com/Abiram08/quota/issues/new/choose) with where the tool keeps its sign-in and which address it calls for usage, or send the code. [CONTRIBUTING.md](CONTRIBUTING.md#add-a-provider) lists the steps.
- **Confirm a Beta provider.** If you pay for one of the providers marked **Beta**, compare Quota's numbers with the provider's own page and report what you see.
- **Report an endpoint change.** Providers change their usage endpoints without notice. A row that goes **Older data** for everyone is worth an issue.
- **Fix a bug.** A small open issue makes a good first pull request.

Before you open a pull request:

```bat
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

[CONTRIBUTING.md](CONTRIBUTING.md) covers setup, previews, the end-to-end test and the rules Quota keeps: another tool's sign-in is read only, tokens never reach logs, and there is no telemetry. Please follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report security problems privately, as [SECURITY.md](SECURITY.md) describes, not in a public issue.

## Support

Quota is free. There are no ads and no paid tier. If it is useful, you can sponsor development on [GitHub Sponsors](https://github.com/sponsors/Abiram08), or choose **Sponsor Quota** in the **…** menu. That opens the page in your browser. Quota itself does not send a request.

## License

[MIT](LICENSE). Copyright (c) 2025 Abiram08.

- **[Slint](https://slint.dev) 1.18** draws the popup under the Slint Royalty-free License 2.0. Attribution is the *Made with Slint* badge at the top of this file and on the website's download page. The app does not show the badge. If a download is offered somewhere else, put the badge on that page too. Terms were checked in November 2026. Forks should read <https://slint.dev/terms-and-conditions> again.
- **[Geist](https://github.com/vercel/geist-font) 1.9.2** by Vercel is the interface font, under the SIL Open Font License 1.1. The licence is in `crates/tray/ui/fonts/OFL.txt`.
- **[Lucide](https://lucide.dev) 0.460.0** provides the interface icons, under the ISC License. The licence is in `crates/tray/ui/icons/LUCIDE-LICENSE.txt`.
- **[simple-icons](https://simpleicons.org) 15.22.0** provides the Claude, OpenAI, Copilot, OpenRouter, Gemini and MiniMax logos, under CC0 1.0.
- **[Lobe Icons](https://github.com/lobehub/lobe-icons) 1.102.0** provides the DeepSeek, Kimi, Z.ai, OpenCode and Command Code logos, under the MIT License. The licence is in `crates/tray/ui/icons/LOBE-ICONS-LICENSE.txt`.
- Provider names and logos are trademarks of their owners. Quota uses them only to show which account a row belongs to.
- The popup layout follows **[OpenUsage](https://github.com/robinebers/openusage)** by Robin Ebers (MIT). No code or assets from OpenUsage are included.

Claude, ChatGPT, Codex, GitHub Copilot, Grok, OpenRouter, and other product names and logos are trademarks of their respective owners. They are used only to name each provider.
