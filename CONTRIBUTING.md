# Contributing to Arakun

Thanks for helping out. Issues, ideas and pull requests are all welcome.

## Ways to help

- **Report a bug** with the [bug report form](https://github.com/arakunai/arakun/issues/new/choose).
  Steps to reproduce, the version or commit, and the platform help most. Run `arakun`
  from a terminal with `RUST_BACKTRACE=1` for the output, or on Windows read
  `%LOCALAPPDATA%\arakun\arakun.log`. Remove tokens and private paths first.
- **Suggest a feature** with the feature request form. Say what gets in the way today,
  not only the fix you have in mind.
- **Try Arakun on Windows or macOS.** Linux is the only platform used every day, and
  CI only compiles the Windows build, without running its tests (see
  [docs/windows.md](docs/windows.md)). Reports of what works there are useful too, not
  only of what breaks.
- **Translate the desktop app** on POEditor: see
  [Words in other languages](#words-in-other-languages) for how to join.
- **Send a pull request.** Every change starts from an issue, small fixes included.
  Before you start, find the issue or open one that says what is wrong or missing, and
  assign it to yourself (or comment that you are on it) so no one else does the same
  work. For anything bigger than a small fix, wait until we agree on the approach in
  the issue before you spend time on it. Link the issue from the pull request.
- **Where issues live.** Members of the ArakunAI organization open and track issues in
  [Linear](https://linear.app/arakun). Everyone else uses
  [GitHub issues](https://github.com/arakunai/arakun/issues). The two sync both ways:
  an issue opened in Linear also appears on GitHub, and the other way round, with
  comments, status and assignees kept in step, so search either one before you open a
  new issue.
- **Fill in the fields in Linear.** Put the issue in the Arakun team (Website is
  only for the website's own repository), give it a type label (Bug, Feature or
  Improvement) and an `area:` label, a priority and an estimate of its size (XS to
  XL; split anything XL), and link a parent or blocking issue when there is one.
  Then it can be sorted and planned. An epic, work that needs several pull
  requests, is a Linear project with one issue per part and sub-issues for the
  steps. [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md) says how to
  choose each value.
- **Coding agents track every task in an issue** the same way. Before it changes
  anything, the agent finds or opens the issue, assigns it to the person running the
  agent, sets it to In Progress in Linear, keeps the plan and progress in it up to
  date, and links the pull request. AGENTS.md has the commands.

**Security problems:** do not open a public issue. Follow [SECURITY.md](SECURITY.md).

## Contributor License Agreement

First-time contributors are asked to sign our [CLA](CLA.md). That includes anyone
named in a `Co-authored-by` line, except coding agents such as Claude Code. A bot
comments on your first pull request, and signing is a reply with only this
sentence:

```
I have read the CLA Document and I hereby sign the CLA
```

In short: **you keep the copyright to your work** and grant the maintainer the
right to distribute it under other terms too (for example a commercial license).
The released code stays AGPL-3.0; the CLA is what keeps dual licensing possible
without chasing every past contributor. Unsigned pull requests can't be merged.

## Setting up

A script installs what you need to build Arakun and run the checks CI runs: the
system libraries, Rust with clippy, and with the flags below Node for the relay and the
[Git hooks](#git-hooks). It asks before it installs anything, and you can run it again
safely.

```sh
tools/setup-dev.sh --hooks             # Linux (apt, dnf or pacman) and macOS
tools/setup-dev.sh --check             # only report what is missing
```

```powershell
# Windows (winget; Visual Studio Build Tools asks for administrator rights)
powershell -ExecutionPolicy Bypass -File tools\setup-dev.ps1 -Hooks
```

`--hooks` (`-Hooks`) runs `lefthook install`; on Windows it installs lefthook with winget
first, and elsewhere it says how to install it if it is missing. It also installs
[gitleaks](https://github.com/gitleaks/gitleaks), which the secret scan before a commit
needs (winget on Windows, a release binary in Cargo's `bin` folder elsewhere).
`--relay` (`-Relay`) adds Node 24 and the relay's npm packages, `--display` adds Xvfb and
tesseract for `arakun dev` (on macOS only tesseract, through Homebrew), `--browser`
fetches the CEF SDK a macOS build with the browser needs and links it at `.cef-sdk`,
`--ci-tools` (`-CiTools`) adds cargo-deny and zizmor (the version CI pins) with
`cargo install`, `--build` (`-Build`) builds the tests once, and `--yes`
(`-Yes`) never asks. `--help` (`-Help`) lists them all. To do it by hand instead,
follow [Build from source](docs/building.md).

**Coding agents** run `tools/setup-dev.sh --yes --relay` (on Windows,
`tools\setup-dev.ps1 -Yes -Relay`). In Claude Code on the web, `.claude/settings.json`
already runs it when a session starts. For other hosted agents, such as Codex cloud, put it
in the environment's setup script.

For most work, build **without the browser**. You do not need CEF, and it is what CI
does:

```sh
cargo run --no-default-features --features extras
```

You only need the `browser` feature (and CEF) if you work on `src/browser` or
`arakun page`. Dependencies are optimized in dev builds as well, so the first build takes
a while and later ones are quick.

### Optional parts

A part of the app that is not central sits behind a cargo feature, so a build can
leave it out. `shipped` turns on the ones a release has besides the browser, and
`extras` turns on all of them except the browser:

| Feature | What it adds | In a release |
| --- | --- | --- |
| `browser` | Browser tabs and `arakun page`; needs CEF | yes |
| `canvas` | The Canvas tab and `arakun canvas`: design frames drawn natively by `crates/lienzo` | yes |
| `chief` | The Chief tab: the sessions an orchestrator started with `arakun agent start`, their tools and their permission requests | no |
| `cloudflare` | The Cloudflare tab: the account's Workers, tunnels and DNS | yes |
| `gallery` | The Design system tab, for work on Arakun's own interface | no |
| `posthog` | The PostHog tab: the PostHog project of the open project | yes |
| `voice` | Droid's questions read aloud with an ElevenLabs voice | yes |

`--no-default-features` alone builds none of them. Always add `--features extras`, or
the code behind a feature is not compiled, linted or tested. CI also runs Clippy once
with no optional part, so gate everything that only the part uses: its module, its tab
kind, its settings and the buttons that open it.

To add one, name the feature in `[features]` in `Cargo.toml`, add it to `shipped` if
releases have it and to `extras` if not, and add a row here. To build a release from
source without CEF, use `--no-default-features --features shipped`.

The Cloudflare Worker in [`cloud/`](cloud), with the phone relay and the teams API, is a
separate TypeScript project. It needs Node 24 or newer; see
[cloud/README.md](cloud/README.md). The Android app in
[`android/`](android) is a Gradle project that needs JDK 17 and the Android SDK; see
[android/README.md](android/README.md). The Expo app in [`mobile/`](mobile), which
will replace the phone page and both apps, needs Node 22.13 or newer; see
[mobile/README.md](mobile/README.md).

### Features you can ignore

`team` and `coderlabs` are private parts that are not in the public build. Leave them
off, and do not add code behind them.

## Checks

CI runs the checks below that a pull request can affect. A change to docs or
`tools/` (apart from `tools/rustfmt.sh` and the layout audit) alone skips the Rust
jobs, the cloud job runs only when `cloud/`, `phone/`, `mobile/`, `artifacts-kit/` or CI itself changes, the iOS job only when `ios/`, `phone/`,
the mascot's drawing or the fonts in `assets/`, or CI itself changes (a change to `ios/`
alone skips the Rust jobs), the Android job likewise for `android/`, cargo-deny runs only
when `Cargo.toml`, `Cargo.lock` or `deny.toml` changes, and zizmor runs only when
`.github/` changes. Every pull request also checks that the relative links and
`#anchors` in the AGENTS.md and CLAUDE.md files, CONTRIBUTING.md and `docs/agents/`
still point at a file and heading (`tools/check-doc-links.py`). Every pull request is scanned for secrets by TruffleHog, a required
check: it fails on a secret in the new commits that it verified as live, and on any
secret, verified or not, in a file the pull request adds. A fake secret in a new file,
such as a test fixture, ends its line with a `trufflehog:ignore` comment. A pull request that changes a manifest,
lockfile or workflow
gets a dependency review that fails on a new high or critical advisory. CodeQL and
OpenSSF Scorecard run on `main` and weekly, with results in the Security tab.

When CI finishes, a **PR report** comment on the pull request (one, updated on each
push) compares it with `main`: the size of the desktop app's Linux release binary
(a release build on every pull request that changes Rust), of `phone/dist`,
`artifacts-kit/dist`, the cloud Workers and the Android release bundle; the crates and
npm packages its lockfiles add, remove or update; the number of Rust tests; and each CI
job's time against `main`'s median. Growth of 1% or more is in bold. It is information,
not a check: nothing fails on it. The jobs measure with
`.github/scripts/pr-report/measure.mjs`, and `.github/workflows/pr-report.yml` posts
the comment; see the comment at its top for why a fork's pull request is safe there.

CI is the gate, not your machine. Before you push, run the quick checks for what you
changed: `tools/rustfmt.sh --check` and clippy for Rust, and the tests of the modules
you touched (`cargo test --locked --no-default-features --features extras <module>`, for example
`terminal` or `design_lint` for a UI change). For `phone/`, run
`(cd phone && npm ci && npm test && npm run build)` and commit the rebuilt
`phone/dist`. For `artifacts-kit/`, run
`(cd artifacts-kit && npm ci && npm test && npm run build)` and commit the rebuilt
`artifacts-kit/dist`. The full test suite, cargo-deny, zizmor
and the other platforms can be left to CI on your draft pull request; fix what it
finds there. These are the commands CI runs:

```sh
# the app and core/ (with CEF set up, you can leave out --no-default-features)
# `extras` is every optional part but the browser; see "Optional parts"
tools/rustfmt.sh --check
cargo clippy --locked --all-targets --no-default-features --features extras -- -D warnings
cargo test --locked --no-default-features --features extras

# server/ or core/ changed
cargo clippy --locked -p arakun-server -- -D warnings

# the Canvas tab (src/canvas*, the `canvas` feature) or lienzo (crates/lienzo)
cargo clippy --locked --all-targets --no-default-features --features arakun/canvas -p arakun -p lienzo -- -D warnings
cargo test --locked -p lienzo
cargo test --locked --no-default-features --features canvas --bin arakun canvas

# Cargo.toml, Cargo.lock or deny.toml changed (tools/setup-dev.sh --ci-tools)
cargo deny check

# cloud/ or phone/ changed
(cd cloud && npm ci && npx tsc --noEmit && npx vitest run)
(cd cloud/admin && npm ci && npm run check && npm test && npm run build)
(cd cloud/artifacts && npm ci && npm run check && npm test && npm run build)
(cd cloud/canvas && npm ci && npm run check && npm test)
(cd phone && npm ci && npm test && tools/check-dist.sh)
# mobile/ changed
(cd mobile && npm ci && npm run check && npm test)
# assets/icons changed: regenerate the Expo app's icon table (CI runs --check)
tools/mobile-icons.py
# artifacts-kit/ changed
(cd artifacts-kit && npm ci && npm test && npm run check)
# design/tokens.json changed: regenerate the phone, Expo, iOS and Android tokens, then
# rebuild phone/dist and run the theme test
tools/design-tokens.py
cargo test --locked --no-default-features -p arakun-core theme

# ios/ changed (macOS with Xcode; brew install xcodegen)
(cd ios/ArakunKit && swift test)
(cd ios && xcodegen generate && xcodebuild build -quiet -project Arakun.xcodeproj \
  -scheme Arakun -destination "generic/platform=iOS Simulator" CODE_SIGNING_ALLOWED=NO)

# android/ changed (JDK 17 and the Android SDK)
(cd android && ./gradlew :kit:test :app:testDebugUnitTest :app:lintDebug :app:assembleDebug)
# CI also builds the release bundle, signed with a throwaway key; R8 is slow, so leave it to CI.

# AGENTS.md, CLAUDE.md, CONTRIBUTING.md or docs/agents/ changed, or a file they link to moved
python3 tools/check-doc-links.py

# .github/ changed (tools/setup-dev.sh --ci-tools, brew install zizmor or pipx install zizmor)
zizmor .github
```

Some notes:

- The code the app shares with `arakun-server` and the examples is the `arakun-core`
  library in `core/`: agents, the phone, the server, the terminal, the browser, and the
  platform, theme and UI kit they draw with. The app (`src/`), `arakun-server` and the
  examples are thin binaries over it. The app names its modules as its own
  (`use arakun_core::{agent, ...}` in `src/main.rs`), so `crate::agent` works in both.
  What the binaries answer differently (the memory prompt, the control socket), core
  asks through `core/src/host.rs`. A core item the app uses has to be `pub`. A
  dependency more than one package uses goes in `[workspace.dependencies]` in the
  root `Cargo.toml`.
- `arakun-server` (in `server/`) is the app's server built for a machine with no
  display: a package of its own, against GPUI without Wayland and X11. Its code and
  tests are in `core/` (`core/src/server/`), so `cargo test` covers them. CI also
  builds it alone and fails if the binary needs a desktop library
  (`tools/check-server-libs.sh`).

- The code is formatted with rustfmt's default settings. `tools/rustfmt.sh` formats
  it; it runs `cargo fmt`, which on its own stops at the private modules this
  repository does not have. Format-on-save in your editor is fine.
- The Rust version is pinned in `rust-toolchain.toml`, so a new stable release does not
  bring new lints or formatting into your pull request. Bump it in its own pull request
  that also fixes what the new version changes. A weekly workflow opens an issue when
  clippy fails on the latest stable.
- `--locked` fails if `Cargo.lock` would change. If you add or update a dependency,
  commit the new `Cargo.lock` in the same pull request.
- `cargo deny check` reads [`deny.toml`](deny.toml). It fails on a crate with a
  RustSec advisory, a license that is not allowed, or a git source that is not listed.
  It also runs on `main` every day, because new advisories appear without any change.
- `zizmor .github` checks the workflows for security problems. Pin every action to a
  full commit SHA with its version as a comment (`uses: owner/action@<sha> # v1.2.3`);
  Dependabot updates both. Give `actions/checkout` `persist-credentials: false` unless
  the job pushes, and a job only the `permissions:` it uses. If a finding is safe
  where it is, add `# zizmor: ignore[<rule>]` to the line it points at and say why.
  Set `GH_TOKEN` to also run the audits that look up the actions online.
- [Qlty](https://qlty.sh) lints the scripts, workflows, Dockerfiles, Kotlin and Python
  with one command, set up in [`.qlty/qlty.toml`](.qlty/qlty.toml). `qlty check` looks
  at the files you changed, and `qlty check --all` at everything, which is clean. Fix
  what it finds; a rule that does not fit this code goes off in `.qlty/qlty.toml` with
  the reason (the linters' own settings are in `.github/actionlint.yaml`,
  `android/.editorconfig` and `tools/ruff.toml`). It is a local aid, not a CI check,
  and it leaves out clippy, zizmor and Biome, which the commands above run the way CI
  does.
  Install it with `curl https://qlty.sh | bash`.
- Warnings fail clippy. Fix what causes them. Use `#[allow(...)]` only with a comment
  that says why the lint is wrong in that place.
- Tests marked `#[ignore]` read this machine's own state (Claude Code, the Cloudflare
  sign-in and so on), so CI skips them. Run one with `cargo test <name> -- --ignored` if
  you work on that part.
- The phone's encryption, relay link and model live in `mobile/src/lib` (`e2e.js`,
  `relay.js`, `link.ts`, `model.ts` and the rest), which the phone page and the Expo app
  share; its tests (`npm test` in `mobile/`) check it against
  vectors the Rust side writes, and so do the Android app's (`android/kit`) and the iOS
  app's. If you change the format in `core/src/phone`, update every side.
- The phone page in `phone/` is built: the app embeds `phone/dist` and the Worker in
  `cloud/` serves it, so `phone/dist` is committed. `npm run build` in `phone/` writes
  it, and `tools/check-dist.sh` fails when it is not what the build writes now.

### Git hooks

[`lefthook.yml`](lefthook.yml) runs these checks for you, only for the parts you
changed. Install [lefthook](https://lefthook.dev/installation/) (for example
`brew install lefthook`, `npm install -g lefthook` or `winget install evilmartians.lefthook`),
then turn the hooks on in your checkout:

```sh
lefthook install
```

- **On commit:** a secret scan of the staged changes with gitleaks, every time
  (`tools/setup-dev.sh --hooks` installs it; a fake secret in a test ends its line with
  `gitleaks:allow`), clippy (also with the `canvas` feature) if Rust files changed, the cloud Worker's types if `cloud/` changed, the phone tests if `phone/` or
  `core/src/phone/` changed, the Expo app's checks and tests if `mobile/`, the tokens, the
  vectors or the fonts, icons and mascot it reads from `assets/` changed, `tools/design-tokens.py --check` if the tokens or their
  generated copies changed, and `tools/mobile-icons.py --check` if the icons or the
  Expo app's icon table changed. Apart from the secret scan, they check the files on disk, not only what you staged.
- **On push:** `cargo test` and the Canvas tab's and lienzo's tests, the cloud tests, on macOS the iOS
  protocol tests (`swift test` in `ios/ArakunKit`), and the Android app's tests, lint
  and build, if the commits you push change those parts.
- **On the commit message:** the Conventional Commits check (see
  [Pull requests](#pull-requests)).

Skip the hooks for one command with `LEFTHOOK=0 git commit ...`, or one job with
`LEFTHOOK_EXCLUDE=clippy git commit ...`. To leave the full test suite to CI, push with
`LEFTHOOK_EXCLUDE=cargo-test git push`. Put your own changes in `lefthook-local.yml`,
which git ignores. Turn the hooks off with `lefthook uninstall`.

### Benchmarks

[`tools/bench/bench.py`](tools/bench/bench.py) measures Arakun. CI doesn't run it on
pull requests. Run it when a change could make the app slower, and put the `compare`
table in the pull request.

```sh
cargo build --release --locked --no-default-features --features shipped
tools/bench/bench.py perf --out target/bench/after.json     # frame times, CPU, memory
tools/bench/bench.py compare target/bench/before.json target/bench/after.json --markdown
tools/bench/bench.py agent --tasks fix-bug --model haiku    # Claude Code on a task, in Arakun
```

`perf` plays scenarios (palette, sidebar, zoom, dialogs, the Workspace panel and tabs
coming and going, scrolling, a terminal flood, a repository
full of untracked files, the Artifacts tab, a start from a large saved state, and on Linux
a session at work, a long transcript of edits streaming or waiting on a permission) in a
test Arakun (`arakun dev`, Linux and macOS) and reads the time GPUI took for each frame.
`--all` adds the long ones: an idle window with the mascot asleep, and the memory over a
long session.
`agent` gives Claude Code the coding tasks in `tools/bench/tasks/`, in Arakun and, with
`--runner arakun,claude`, as bare `claude -p`, and scores each run with tests the
agent never saw. It uses your Claude account or API key, so it costs money. The
[`bench` skill](.claude/skills/bench/SKILL.md) has the details.

To compare two releases, start the **Benchmark releases** workflow from the Actions
tab, or with `gh`. It downloads both Linux builds, runs `perf` on one after the other
on the same runner and puts the `compare` table on the run's summary page. The run
fails when the newer release is slower past the threshold.

```sh
gh workflow run bench-releases.yml -f before=v0.10.0 -f after=v0.11.1
gh workflow run bench-releases.yml            # the latest release against the one before
tools/bench/releases.sh v0.10.0 v0.11.1       # the same on your own Linux machine
```

## Writing code

- **Tests** go in a `#[cfg(test)] mod tests` at the bottom of the file they test. Add a
  test for a bug fix where you can, and for logic that does not need a window (parsing,
  state, git, the control protocol).
- **Style.** rustfmt with its default settings, checked by CI (see [Checks](#checks)).
  Beyond what rustfmt decides, match the code around you.
- **Comments** say why, not what. A new module starts with a `//!` comment that says what
  it is for. Write plain, short sentences, as in the existing code and docs.
- **New dependencies:** prefer pure Rust crates and crates GPUI already pulls in. Put a
  comment above each new entry in `Cargo.toml` that says what uses it, as the other
  entries have. Its license, and those of the crates it pulls in, must be on the
  allow-list in [`deny.toml`](deny.toml): Arakun is also offered under commercial licenses,
  so GPL, LGPL and AGPL crates can't be used, and MPL-2.0 is allowed one crate at a
  time. Ask in the issue before you add a license to the list.
- **Platforms.** Code for one platform goes behind `cfg(...)`, and the others must still
  build. If you can, run clippy for another target too (for example
  `--target x86_64-pc-windows-gnu`). In the pull request, say which platforms you tested
  on.
- **Docs.** If you change a command, a flag, a shortcut or a storage path, update the
  docs: the README keeps the pitch, install, first steps and the main commands, and
  the rest is in [docs/](docs) (and [docs/windows.md](docs/windows.md) if it is
  different on Windows).
  Every file in the data folder is named in the list in `core/src/paths.rs`, and
  `paths::store` and `paths::shared` take only names from it. The storage tables in
  docs/windows.md and docs/storage-and-env.md are written from that list: after you
  change it, run `ARAKUN_BLESS=1 cargo test -p arakun-core paths`. The shortcuts in
  docs/shortcuts.md and the commands in docs/cli.md come from `src/keymap.rs` and the
  help in `src/control.rs` the same way (`ARAKUN_BLESS=1 cargo test
  --no-default-features --features extras keymap control`).

### The iOS app

- `ios/ArakunKit` is the phone page's protocol in Swift: a change to its encryption,
  framing or messages must match `core/src/phone` and `phone/`, and its tests read
  `phone/test/vectors`.
- Pairing credentials stay in the Keychain (`ios/Arakun/Keychain.swift`), never in
  `UserDefaults` or logs.
- Views take colors, fonts and corners from `ios/Arakun/Theme.swift`, never
  hand-written values.
- The `-demo` mode is behind `#if DEBUG` and must not reach a release build.

### The Android app

- `android/kit` is the phone page's protocol in Kotlin (`E2E.kt`, `RelayLink.kt`,
  `Models.kt`): a change to its encryption, framing or messages must match
  `core/src/phone` and `phone/`, and its tests read `phone/test/vectors`.
- Check that a peer's point is on the curve before ECDH, and never reuse a handshake.
- Pairing credentials stay sealed by the Android Keystore (`CredentialStore.kt`). Never
  log keys, tokens or message contents.

### UI changes

- **Use the design system.** Colors, grays, text styles and fonts come from `theme` and
  `ui` (`theme::text_muted()`, `theme::border()`, `.ty(Type::Body)`, `theme::FONT_MONO`...).
  Text takes a `Type` role by what it is: `Body` for running text, `Label` for
  controls, `Caption` for hints and meta, `Heading` and `Title` for headings, `Mono`
  for code. A test in `src/design_lint.rs` fails on hand-written values where the
  system has a name for them, on a text color made with `theme::mix(…)`, and on the
  retired `ui::TEXT_*` sizes, `ui::badge` and `theme::stroke()`, `hover()` and `selection()`. The **Design system** tab (Settings → Design system → Open) shows every
  token and component live.
- **One of each control.** The kit has one tab (`ui::tabs`, `ui::tab`), one
  segmented control (`ui::segmented`, `ui::segment`), one text field (`ui::field`),
  one tinted label (`ui::tag`, with `ui::state_pill` for a state with its icon) and
  one key cap (`ui::keycap`, `ui::shortcut`, `ui::key_hint`). Use them instead of
  drawing your own; if one doesn't fit, change it in `core/src/ui`.
- **Space on the scale.** Padding and gaps go through `ui::sp(n)` with `n` a step of
  `ui::space` (2, 4, 6, 8, 12, 16, 24, 32), so the Spacing setting reaches them and
  screens keep one rhythm. `design_lint` fails on a value off the scale. The files
  counted in `src/spacing_baseline.txt` may only get fewer; lower a count with
  `ARAKUN_BLESS=1 cargo test --no-default-features --features extras --bin arakun design_lint`.
- **One set of tokens for every surface.** `design/tokens.json` holds the default
  theme's colors, corners, spacing, type and motion. `tools/design-tokens.py` writes
  it into the phone page (`phone/src/styles/tokens.css`), the Expo app
  (`mobile/src/theme/tokens.ts`), iOS (`ios/Arakun/Tokens.swift`)
  and Android (`android/.../ui/Tokens.kt`); never edit those by hand, CI runs
  `tools/design-tokens.py --check`. The desktop derives its colors in `theme.rs`, and
  a test there fails when they no longer match the file: change both together.
- **Follow the shared patterns.** [docs/design.md](docs/design.md) has one rule each for
  the page header, the empty, loading, error and offline states, status, the
  permission card, the composer and mobile navigation, with a picture per surface. A
  screen on any surface follows them; a change to a rule changes that page first.
- **Give controls a role and a name.** Screen readers only see an element with a role.
  The kit's controls set both; a clickable `div` of your own needs
  `.role(Role::…)` and `.aria_label(…)`, or `ui::labelled`. A test in
  `src/a11y_lint.rs` fails on an `on_click` element without a role. The files
  counted in `src/a11y_baseline.txt` may only get fewer; lower a count with
  `ARAKUN_BLESS=1 cargo test --no-default-features --features extras --bin arakun a11y_lint`.
- **Show new text with `t!`.** Interface text is in `locales/en.arb`, so it can be
  translated: a key next to its area's other keys, and an `"@key"` whose description
  says where the text shows. A count goes in as `{count, plural, one {…} other {…}}`.
  A test in `src/l10n_lint.rs` fails on prose written inline; text that stays English,
  such as a git word, says why in an `// l10n: …` comment. The steps are under
  [Words in other languages](#words-in-other-languages).
- **See your change.** `arakun dev start` runs a second, fresh Arakun from your build,
  with data of its own. On Linux it runs on a virtual display (it needs `Xvfb`). On
  macOS it opens a window that never takes the focus, and `dev shot` has it render
  that window itself, so it needs no Screen Recording permission. Both need
  `tesseract` for `dev text` and clicking by text. Input goes into the test Arakun
  directly, so it never touches your pointer, your keyboard or your own Arakun:

  ```sh
  cargo build --no-default-features --features extras
  ./target/debug/arakun dev start          # this checkout as its project
  ./target/debug/arakun dev click "Settings"
  ./target/debug/arakun dev shot after.png
  ./target/debug/arakun dev stop
  ```

  `arakun dev` with no arguments lists every subcommand. `dev start --seed DIR` starts
  it from `DIR/state.json` (if there is one) and `DIR/data` instead of an empty state,
  so it opens with sessions already there. Each start clears the files of the last one. `tools/product-shots-seed.py` makes such a folder: a demo
  project with history, uncommitted edits and a finished Claude Code session that made
  them. `tools/product-shots.sh` uses it for the README screenshots.
- **Check the drawn layout.** `tools/layout-audit.sh` opens the main screens in a test
  Arakun (as above, so Linux with `Xvfb`) with `GPUI_LAYOUT_AUDIT` set, and
  `tools/layout_audit.py` checks the boxes GPUI drew: corners that don't nest, uneven
  insets, children cut by a border. It fails on a problem and on a screen it could not
  read, so an empty or stale dump never passes. CI does not run it, since it needs the
  app on a display; a test in `src/design_lint.rs` checks the script itself.

  ```sh
  cargo build --locked --no-default-features --features extras
  tools/layout-audit.sh
  ```
- **Add a screenshot** to the pull request, before and after if something changed.
  Drag it into the description. With write access to
  [ArakunAI/pr-assets](https://github.com/ArakunAI/pr-assets), `tools/pr-assets.sh
  <file>...` uploads it there instead and prints the Markdown to paste; agents do
  this, since GitHub has no API to upload images. That repository is public: no
  real accounts, tokens, email addresses or home-directory paths in the picture.

### Motion

Everything that moves goes through `ui::motion` (`core/src/ui/motion.rs`), so the app
moves one way and Reduce motion reaches all of it.

- **Use a named duration.** A test in `src/design_lint.rs` fails on
  `Animation::new(Duration::from_millis(…))` and other literal durations outside
  `ui::motion`.

  | Duration | For |
  | --- | --- |
  | `FAST` (140 ms) | Tooltips, small menus, a tab's page coming in, anything leaving |
  | `BASE` (220 ms) | Dialogs and their backdrops, the sidebar and the Workspace panel sliding |
  | `SLOW` (280 ms) | Things that travel, such as a row sliding to its new place |
  | `HOVER`, `HOVER_OUT` | A hover color coming in and going back; `ui::hover_fill` uses them |

  Ease with `ease_out` for anything that arrives or moves, and `ease_in_out` for
  something that crosses and leaves again. The enter helpers land with
  `ease_out_back`, a hair past the end. A switch's knob springs with `SNAP`.
- **Enter with a helper.** `motion::enter` fades a surface in as it slides a few
  pixels into place: `From::Above` for a menu that opens below its anchor,
  `From::Below` for dialogs. `rise` is for something pinned to a bottom edge,
  `enter_from_right` and `enter_from_side` for sheets and drawers, and `fade_in` for
  a backdrop.
- **Leave the way you came.** gpui removes an element the frame it leaves the tree.
  Keep a `motion::Leaving` in the view, pass what is open to `Leaving::track` on every
  render, and draw what it returns with `leave_at`, wrapped in `motion::inert` so the
  closing surface takes no clicks. A side card that opens and closes eases its width
  with `motion::Slide`.
- **Reduce motion is already handled.** gpui draws a one-shot animation at its end
  when motion is reduced, `Leaving` and `Slide` snap, and `looping` draws a still
  frame. A drawing with a timer of its own checks `cx.reduce_motion()`. Don't add a
  setting or a check of your own.
- **Nothing redraws while idle.** A loop (a spinner, a shimmer, a pulse) goes through
  `motion::looping`, which redraws only its own view on the shared loop clock and only
  while it is on screen. Never use `.repeat()` or `.repeat_synced()`: they redraw
  the whole window at the display's rate, and the lint fails on them. Show a loop only
  while something is at work. A fade in progress asks for its next frame with
  `motion::redraw_on_tick`; keep `request_animation_frame` for what moves under the
  hand.
- **Measure it.** `tools/bench/bench.py perf --only transitions` opens and closes a
  dialog, slides the Workspace panel and switches tabs; `frames_over_budget` counts
  the dropped frames. Put the `compare` table from before and after in the pull
  request (see [Benchmarks](#benchmarks)). The `idle` scenario catches a loop that
  never stops.

### Words in the interface

One thing has one name in everything a person reads: labels, tooltips, messages,
the README. Use these:

| Say | For | Not |
|---|---|---|
| **environment** | a checkout to work in: the main one or a git worktree, on a branch, with its own sessions, terminals and browser tabs | worktree. Say "git worktree" only to explain what an environment is on disk. |
| **space** | a plain folder kept like a project, without git, for work that is not code. **Chats** is the name of the built-in one, the only place "chat" is said | workspace, folder project |
| **focus** | what a session is for: Code, Talk, Research, Write or Plan | mode, which is the agent's permission level |
| **session** | one talk with an agent, and what is in it | chat, conversation (GitHub's own Conversation tab keeps its name) |
| **palette** | what `Ctrl+K` opens | Go to, Find anything. The sidebar's Search button opens it. |
| **color scheme** | a set of colors in Customize | palette, which is the above |
| **Workspace panel** | the panel on the right of a session | workspace on its own |
| **notice** | something Arakun tells you, on the island and in the Inbox | notification, alert. A notice can also show as a desktop notification, and GitHub's notifications keep their name. |
| **check** | the project's check command, run after a turn that edits files | |
| **checks** | GitHub's checks on a pull request | CI, when you mean the checks |
| **Computers** | the tab that lists this computer and your servers | Servers tab. A machine running `arakun server` is still a server, and the program keeps its name. |
| **Remove** | taking a server out of the Computers tab, and off your account when it is on it | Forget or Disconnect, for a server |
| **Marketplace** | the tab with the MCP servers, plugins, skills and widgets your agents get; its two sections are **Installed** and **Browse** | Extensions, Toolkit, Discover, Add |
| **item** | one MCP server, plugin, skill or widget, the four kinds the Marketplace holds | extension, tool (a tool is what an MCP server gives an agent) |
| **Set for** | who gets an item: everyone in the project, or just you | scope, on its own |
| **place** | where your agents run: this computer, a Computer, Cloud | target, host |
| **Tabs** | Arakun's own optional tabs, turned on in Settings › Tabs | extensions |

Stored names stay as they are (`palettes.json`, `extensions.json`, `arakun notices`,
`~/arakun-workspaces`).
A test in `src/words_lint.rs` fails on a retired word in a string of prose; a phrase
that keeps one on purpose goes on its allow-list.

### Words in other languages

The desktop app's interface text is in `locales/en.arb`, so it can be translated
([docs/adr/0004-arb-and-poeditor.md](docs/adr/0004-arb-and-poeditor.md)). English is
the source. To add or change text:

1. **Add a key to `locales/en.arb`**, next to the other keys of its area, which comes
   first in the key: `settings-language-title`. Beside it, an `"@key"` with a
   `description` that says where the text shows and what a translator needs to know.
   POEditor shows the description to translators. Every key has one.

   ```json
   "sessions-open-count": "{count, plural, one {# session open} other {# sessions open}}",
   "@sessions-open-count": {
     "description": "Sidebar, under a project's name: how many of its sessions are open."
   },
   ```

2. **Show it with `t!`**: `t!("settings-language-title")`, or with arguments,
   `t!("sessions-open-count", count = n)`. A test in `src/l10n_lint.rs` fails on prose
   written inline. Text that stays English, such as a git word or a command, says why
   in an `// l10n: …` comment on its line.
3. **Put numbers and names in the message, not in `format!`.** Other languages change
   the word order and have more plural forms than English. Use `{name}` for an
   argument, `{count, plural, one {…} other {…}}` with `#` for the number (and `=0`
   for none), and `{kind, select, a {…} other {…}}` to choose between words. Nothing
   else of ICU works: `{n, number}` fails a test. An apostrophe is text; it quotes
   only before a brace, `'{'`.
4. **Keep the key when the wording changes a little**, such as a fixed typo or a
   better word for the same thing; the translations still fit. Use a new key when the
   meaning changes, so no language shows the old meaning. Remove a key when its text
   goes: a test in `core/src/l10n.rs` fails on a key nobody uses, and on one with no
   description.
5. **Never edit `locales/<language>.arb` by hand.** POEditor exports those files to
   the `l10n` branch, and its next export overwrites a hand edit. Fix a translation in
   POEditor instead. Only `en.arb` changes in a pull request of your own.

**Translating.** Translators work on POEditor, not in pull requests. To join, sign up
for [the POEditor project](https://poeditor.com/join/project/8rgde3jrKS); a maintainer
approves you. You agree to [CLA.md](CLA.md) there,
as the project's description says. Only proofread text ships, and a language ships once
90% of it is translated.

## Pull requests

- **One fix or feature per pull request.** Split unrelated cleanups into their own.
- **Link the issue.** Every pull request has one: `Closes #<number>` when it does
  the whole job, `Refs #<number>` when it does part of it. Open the issue first if
  there is none. For an issue opened in Linear, use the number of its synced GitHub
  issue, so the link works for readers without Linear access.
- **Fill in the template:** what changed and why, the issue it fixes, and how you
  checked it (the commands you ran and what you tried by hand).
- **Commit messages** follow [Conventional Commits](https://www.conventionalcommits.org/):

  ```
  <type>(<scope>): <what the commit does>

  <why, if it is not obvious>
  ```

  - **type:** `feat` (a new feature), `fix` (a bug fix), `docs`, `refactor` (no change
    in behavior), `perf`, `test`, `build` (Cargo, dependencies, tools), `ci`, `chore`
    or `revert` (`revert: <the title of the change you undo>`).
  - **scope** (optional): the part of Arakun it touches, usually the module or folder:
    `terminal`, `agent`, `browser`, `phone`, `mobile`, `cloud`, `server`, `teams`, `ios`,
    `android`, `iso`, `windows`... `cloud` is the Worker in `cloud/` and replaces
    `relay`.
  - **description:** imperative and lower case, with no period at the end, for example
    `fix(terminal): keep the tab name on resize` or
    `feat(phone): answer permission prompts`.
  - **Breaking changes** (a CLI flag, a setting or a stored file format that no longer
    works as before): add `!` after the type or scope, and a `BREAKING CHANGE:` line in
    the body that says what to do instead.

  Give the pull request title the same format. Pull requests are squashed, so the title
  becomes the commit message on `main`. The **Pull request title** check fails on a title
  that does not follow it; edit the title and the check runs again by itself. GitHub's
  Revert button writes `Revert "…"`, so reword that to `revert: …`.

  Commits inside the pull request are not checked, because they do not reach `main`. To
  check them as you write them, turn on the [Git hooks](#git-hooks).
- **Open it as a draft** (`gh pr create --draft`, or "Create draft pull request" on
  GitHub). Nobody is asked to review a draft, so you can push while CI runs. Greptile (the
  review bot) skips drafts to save credits: it reviews once you mark the pull
  request ready. Once the required checks pass, mark it ready with `gh pr ready` or the
  button on GitHub. `tools/wait-checks.sh` waits for them, for the macOS job only
  when the diff touches macOS code, and for the iOS or Android job only when the diff
  touches what that job builds (the paths under "Checks"). Don't wait for the other checks
  (macOS for other changes, CodeQL), which can queue for a long time. Don't wait for the **Human approval**
  status either: for a pull request from outside the team it is required, but it only
  resolves after a person approves, and marking ready is what asks for the review. It
  stays a merge gate, not a pre-ready one. The Reviewers workflow asks people to review
  only once the pull request is ready, Greptile has finished and you have resolved or
  answered every Greptile comment, and not at all if Greptile approved and every review thread
  is resolved. A maintainer who runs it by hand skips the wait for Greptile and for its
  comments. A pull request from outside the team always needs a
  maintainer's approval: a workflow dismisses Greptile's, and the **Human approval**
  status waits for a person.
- **Answer every Greptile comment.** Fix it and push, or reply with the reason you
  won't. Once the pull request is ready, Greptile reviews each push. It labels each
  comment P0 to P2 and gives the pull request a confidence score; it approves a pull
  request from the team only after a clean 5/5 review of the latest commit, and never
  one that touches the paths a person must approve. Each comment has a prompt you can
  hand to your coding agent to fix it. When a commit you pushed fixes a comment, resolve
  that thread yourself, right after the push. Only resolve what you fixed: leave a
  comment you declined open for the reviewer. If Greptile approves with comments still
  open, a workflow dismisses its approval and asks a person, who resolves them and
  approves. To have Greptile review again, comment `@greptileai`. A 👍 or 👎 on its
  comments teaches it what matters here. Its review rules are in
  [.greptile/](.greptile/README.md). Greptile reads them from the pull request's
  branch, so a change applies at once, but its approval rules (`autoApprove`) come
  from `main`. If you change a rule in this guide, check the rules there too.
- **Keep the branch up to date** with `main`, and make sure the required checks pass before you
  ask for a review. If a check fails and you think it is not your change, say so in the pull
  request.
- **A version bump** also adds the release's changelog entry,
  `release-notes/v<version>.md`, written for people who use the app. The **Changelog
  entry** check fails the pull request without it. See
  [release-notes/README.md](release-notes/README.md).
- **Stack pull requests** when one step needs another that is not merged yet. See
  [Stacked pull requests](#stacked-pull-requests).
- **Coding agents are welcome.** Arakun is a tool for working with them, after all. You
  are still responsible for the change: read the diff, run the checks, and make sure you
  can explain it. [AGENTS.md](AGENTS.md) gives agents the rules from this guide
  (`CLAUDE.md` loads it for Claude Code, and a hook in `.claude/hooks/` stops Claude Code
  from running the commands it bans). Its [Work modes](AGENTS.md#work-modes) give agents
  a skill for each kind of task, and another hook picks the skill from the message. If you change a rule here, change it there too.

You don't need to set labels. A workflow gives pull requests area labels
(`area: cloud`, `area: ci`, ...) from the paths they change, and issues from
their title prefix (`CI:`, `Relay:`) or the issue form's Area field. The release
notes are grouped by these labels. The labels themselves live in
`.github/labels.yml`.

### Stacked pull requests

A stack is a chain of pull requests where each one builds on the one below it. The
bottom one targets `main`. Each one above targets the branch below it, so its diff
shows only its own step.

**Stack** when a change splits into steps that each make sense on their own, and a later
step needs an earlier one. For example, a refactor and then the feature that uses it, or
a new `ui` component and then the views that use it. Each step is reviewed on its own,
and you can keep working without waiting for the first one to merge.

**Don't stack:**

- Changes that don't depend on each other. Branch each one from `main`, so each can
  merge without the others.
- On a pull request whose approach is still being discussed. If that changes, you must
  rewrite everything above it.
- More than about four deep. Get the bottom ones merged first.

**How:** use [`gh stack`](https://docs.github.com/en/pull-requests/how-tos/stacked-pull-requests),
GitHub's stacked pull requests extension (`gh extension install github/gh-stack`). It
tracks the stack, rebases every branch in one command, and links the pull requests
into a stack on GitHub. There, reviewers see the stack in order, and when the bottom one
merges, GitHub moves the next one to `main` and rebases the rest for you.

1. Start the stack from `main` and name each branch `pr/<topic>`. Commit with a
   Conventional Commits message as usual:

   ```sh
   gh stack init pr/refactor        # a new branch on main
   # ...commit, run the checks...
   gh stack add pr/feature          # a new branch on top of pr/refactor
   # ...commit, run the checks...
   ```

   `gh stack init pr/refactor pr/feature` adopts branches you already have, bottom first.
2. Push and open each pull request as a draft against the branch below, with a full
   title and the filled-in template. End Changes with `Stacked on #<number>.`, for
   readers outside the stack view. Then link them into a stack on GitHub:

   ```sh
   gh stack push
   # refactor.md and feature.md: the filled-in pull request template
   gh pr create --draft --base main --head pr/refactor --title "<title>" --body-file refactor.md
   gh pr create --draft --base pr/refactor --head pr/feature --title "<title>" --body-file feature.md
   gh stack submit --auto           # sets the bases and links the stack
   ```

   Don't let `gh stack submit` open the pull requests: its editor creates them ready
   for review, and `--auto` gives them generated titles that fail the title check.
   Don't pass `--open` either; mark each one ready on its own once its checks pass.
3. To change a lower pull request, commit on its branch (`gh stack down`, or
   `git switch pr/refactor`), then rebase every branch above it and push them all:

   ```sh
   gh stack rebase --upstack
   gh stack push
   ```

   If the rebase stops on a conflict, fix it, `git add` the files and run
   `gh stack rebase --continue`, or `gh stack rebase --abort` to restore every branch.
4. Merge from the bottom, always into `main`. Merging a pull request in a stack on
   GitHub (or with `gh stack merge`) merges every one below it too, each squashed into
   its own commit on `main`. Don't merge a pull request into the branch below it: its
   title then never becomes a commit on `main`, and the release notes lose it.
5. When the bottom one merges, GitHub moves the next pull request to `main` and rebases
   the branches above. Bring your local branches up to date and delete the merged one:

   ```sh
   gh stack sync --prune
   ```

   `gh stack view` shows each branch with the state of its pull request.

**Without `gh stack`** (it is not installed, or the stack holds a branch from a fork,
which stacks don't support), do the same with Git and `gh pr`:

1. Branch each from the one below: `git switch -c pr/feature pr/refactor`, and open it
   with `gh pr create --draft --base pr/refactor`.
2. To change a lower pull request, commit on its branch. Then rebase the top branch on
   the branch you changed. `--update-refs` (git 2.38 or newer) moves every branch in
   between with it, except a branch checked out in another worktree; switch that
   worktree to another branch first. Push every branch above the one you changed:

   ```sh
   git switch pr/top
   git rebase --update-refs pr/refactor
   git push --force-with-lease origin pr/feature pr/top
   ```

3. When the bottom one merges, GitHub deletes its branch and moves the next pull request
   to `main`. Pull requests are squashed, so the branches above still hold the merged
   pull request's commits. Drop them by rebasing the top branch onto `main`, from the
   merged pull request's last commit. Take that commit from GitHub, not from your local
   branch, which can be behind it. Then push every remaining branch:

   ```sh
   old=$(gh pr view <number> --json headRefOid --jq .headRefOid)
   git fetch origin main "pull/<number>/head"
   git switch pr/top
   git rebase --update-refs --onto origin/main "$old"
   git push --force-with-lease origin pr/feature pr/top
   ```

   Check that the next pull request now targets `main`. If not, run
   `gh pr edit <next number> --base main`; without the number, `gh` edits the pull
   request of the branch you are on, which is the top one.

## License

Where you contribute decides the license of your contribution (the table under
"License" in the [README](README.md) lists the parts):

- **Outside `cloud/`:** released under the
  [GNU Affero General Public License v3.0](LICENSE) (AGPL-3.0-only).
- **In `cloud/`,** Arakun's cloud (the cloud Worker, the admin panel, the artifact
  share server and the cloud machine image): released under the
  [PolyForm Noncommercial License 1.0.0](cloud/LICENSE). Only Arakun may sell it or
  use it commercially. Start every new file there that can hold a comment with the
  SPDX line the others have.

Don't copy code between `cloud/` and the rest of the repository. Both parts also
come with the grants in the [CLA](CLA.md), which let Arakun offer them under
commercial licenses.
