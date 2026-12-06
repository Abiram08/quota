## What changes

<!-- One or two sentences: what is different for someone using Quota. -->

## Why

<!-- The problem this fixes. Link the issue: "Fixes #123". -->

## How I checked it

<!-- Commands you ran and what you saw. A screenshot for anything visible. -->

- [ ] `cargo test --workspace`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] Ran the app, if the change is visible

## Rules Quota keeps

- [ ] Another tool's sign-in is only read, never refreshed, rewritten or deleted
- [ ] No token appears in logs, errors, saved files, tests or screenshots
- [ ] Nothing is read before the user chooses Connect
- [ ] No telemetry, and no network request beyond a provider's own usage endpoint
- [ ] Endpoints, file paths and response shapes were observed, not guessed
- [ ] Docs updated (README, CHANGELOG, `site/privacy.html`) if behaviour changed
