# Probe

[![Latest release](https://img.shields.io/github/v/release/crizant/probe)](https://github.com/crizant/probe/releases/latest)
[![CI](https://github.com/crizant/probe/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/crizant/probe/actions/workflows/ci.yml)
[![GitHub stars](https://img.shields.io/github/stars/crizant/probe)](https://github.com/crizant/probe)
[![License: Apache-2.0](https://img.shields.io/github/license/crizant/probe)](LICENSE)

<img src="docs/assets/probe-app-icon.png" alt="Probe app icon" width="128" height="128" />

A fast, native, local-first API client for macOS, Windows, and Linux.

Built with Rust, GPUI, and Longbridge GPUI Kit's unstyled base layer, with
OpenCollection YAML as the primary workspace format.

The project provides two first-class interfaces:

- CLI — for developers, automation, CI, and AI agents
- Desktop — a native GPUI application for interactive API development

Both interfaces use the same Rust application and domain layers.

![Probe CLI demo](demo/demo.gif)

![Probe screenshot](docs/assets/screenshot.png)

## Goals

- Fast native desktop experience
- Powerful agent-friendly CLI
- OpenCollection YAML as the primary workspace format
- Filesystem-first and Git-friendly
- No account or cloud service required
- Instant navigation in very large collections
- Compatible with existing OpenCollection collections
- Low memory usage
- Fast startup
- Native GPU-rendered desktop UI without Electron or WebView
- Automation-friendly and suitable for AI coding agents

## Feature support

| Feature | Desktop | CLI |
| --- | --- | --- |
| HTTP requests and response inspection | Yes | Yes |
| GraphQL over HTTP (GET/POST) | Yes | Yes |
| Native WebSocket sessions | Connect, message editor, live timeline, and literal text sending | `request run`; streaming, `--send`, `--max-messages`, `--timeout`, NDJSON `--json` |
| OpenCollection YAML (bundled files and directories) | Read and edit | Read, validate, and edit |
| Environments, inheritance, and `{{variables}}` | Yes | Yes; runtime `--var` overrides |
| Secret variables | OS credential store | Process environment (`--secret-provider env`) |
| Basic, Bearer, and API Key authentication | Yes | Yes |
| Postman and Yaak imports | Yes | Yes |
| Postman environment import | Yes | — |
| cURL import | Sidebar Add menu or File → Import From → cURL | `request import curl` |
| Copy as cURL | Send menu | — |
| HTTP and GraphQL body variants | Yes | `request variant`; `request run --variant` |
| Client certificates (mTLS, PEM and PKCS#12) | Environment Manager | Yes |
| Request and folder organization | Yes | Yes |
| Response assertions | [Assertions editor and execution results](docs/ASSERTIONS.md#desktop) | Persisted declarations and `--assert` |
| Dry runs and versioned JSON | — | `--dry-run`, `--json` |

OAuth and AWS Signature authentication can be retained in YAML but are not executed.
See [the CLI reference](docs/CLI.md) for command details and import limitations.
To check response status codes and JSON fields, follow
[Write your first assertion](docs/ASSERTIONS.md#write-your-first-assertion).

## Installation

Download the latest version of Probe for your platform from the [GitHub Releases](https://github.com/crizant/probe/releases) page.

### macOS

Download the macOS release and move **Probe.app** to your Applications folder.

Probe is currently distributed without Apple code signing or notarization. Because of this, macOS may prevent the application from opening and show a warning that the developer cannot be verified.

To open Probe:

1. Try to open **Probe.app** normally.
2. Open **System Settings → Privacy & Security**.
3. Scroll down to the Security section and find the message about Probe being blocked.
4. Click **Open Anyway**, then confirm by clicking **Open**.

Alternatively, right-click **Probe.app** in Finder and choose **Open**. Depending on your macOS version, this may allow you to open the application anyway.

> [!NOTE]
> Probe is a free and open-source project. Apple requires a paid Apple Developer Program membership to distribute a properly signed and notarized macOS application. At the moment, I don't plan to pay the recurring developer fee for this free project, so macOS releases are distributed unsigned.
>
> If you prefer not to run an unsigned binary, you can inspect the source code and build Probe yourself.

### Windows

Download the Windows release, extract the archive, and run **Probe.exe**.

Because Probe is currently distributed without a code-signing certificate, Windows may display a Microsoft Defender SmartScreen warning when you launch it for the first time.

If SmartScreen blocks the application:

1. Click **More info** on the warning.
2. Verify that the application is **Probe**.
3. Click **Run anyway**.

Probe does not require installation and can be run directly from the extracted folder.

### Linux

Download the Linux `.deb`, `.rpm`, or `.tar.gz` assets from the release.

On Debian and Ubuntu, install either or both x86_64 DEB packages with APT:

```bash
sudo apt install ./probe-cli-*-linux-x64.deb ./probe-desktop-*-linux-x64.deb
```

The RPM assets are upstream x86_64 packages for current Fedora, RHEL 10 and
newer, and current openSUSE Tumbleweed and Leap 15.6 or newer. Install either
or both:

```bash
sudo dnf install ./probe-cli-*-linux-x64.rpm ./probe-desktop-*-linux-x64.rpm
```

On openSUSE, install the same files with `zypper`:

```bash
sudo zypper install ./probe-cli-*-linux-x64.rpm ./probe-desktop-*-linux-x64.rpm
```

These packages are unsigned upstream builds, so the package manager may ask for
confirmation. After installation, `probe` and `probe-desktop` are on `PATH`.

The `.tar.gz` archives remain available. Extract one and run the binary from
the extracted directory:

```bash
tar -xzf probe-*.tar.gz
```

If necessary, make the executable runnable:

```bash
chmod +x probe
```

Then launch Probe:

```bash
./probe
```

You can optionally move the executable somewhere on your `PATH`, for example:

```bash
sudo mv probe /usr/local/bin/
```

After that, Probe can be launched from anywhere:

```bash
probe
```

### CLI

Probe also includes a command-line interface.

After downloading the CLI release for your platform, place the `probe` executable somewhere on your `PATH`.

On macOS and Linux, for example:

```bash
chmod +x probe
sudo mv probe /usr/local/bin/
```

Then verify the installation:

```bash
probe --version
```

On Windows, place `probe.exe` in a directory included in your `PATH`, or add its directory to `PATH`.

## Getting started

In Desktop, choose **Open Collection…** to open an OpenCollection YAML file or
collection directory, select a request, and send it. Choose an environment when
requests use variables.

For workspaces stored in Git, add `.*.probe-lock` to the repository's `.gitignore`.
It covers Probe's persistent lock sidecars in all nested directories. Keep these
local files out of commits: checked-out sidecars can have permissions that prevent
Unix saves, or belong to another user in a shared checkout. Leave sidecars in place while writers are running; see
[the persistence locking policy](docs/ARCHITECTURE.md#persistence-and-filesystem-synchronization).

The desktop app reads an optional user configuration file before it opens the
main window. A missing file uses the built-in defaults and is not created. Set
`theme` to `system`, `light`, or `dark`:

```toml
theme = "system"
```

`system` follows the OS appearance. `light` and `dark` stay fixed. The file
location and loading behavior are described in
[Architecture](docs/ARCHITECTURE.md#user-configuration).

### CLI

The CLI is a first-class, non-interactive interface for developers, AI agents,
shell automation, CI, testing, debugging, and headless environments. It supports
human-readable output and deterministic, versioned JSON.

```bash
probe collection validate ./api

cat collection.yml | probe collection validate - --json

probe request list ./api --json

probe request run ./api users/list-users.yml \
  --environment development --json

probe collection import postman ./postman-collection.json ./imported.yml --json
```

See [docs/CLI.md](docs/CLI.md) for the complete command surface, selectors, JSON
schemas, and exit codes.

## Technology

- Rust
- GPUI
- Longbridge [GPUI Kit](https://github.com/longbridge/gpui-kit) (unstyled base layer)
- OpenCollection YAML
- Git-compatible filesystem storage

GPUI provides the native application and rendering framework.

Probe uses GPUI Kit's unstyled `gpui_kit::base` layer for interaction, focus,
accessibility, and default chrome tokens. GPUI Kit coordinates the GPUI and base
versions; see the [dependency policy](docs/DEVELOPMENT.md#dependencies).

Desktop chrome uses Probe's Porcelain Honey light theme and Graphite Honey dark
theme through Probe's semantic theme. Domain colors (HTTP methods, status,
syntax) stay distinct.

## Development

Install [rustup](https://rustup.rs/) and enter the repository. The checked-in
`rust-toolchain.toml` automatically selects Rust 1.100.0 and installs the `rustfmt`
and `clippy` components. Verify the environment with:

```bash
rustc --version
cargo --version
cargo fmt --check
```

On macOS, desktop builds also require the full Xcode developer tools (not only the
standalone Command Line Tools), because GPUI resolved through GPUI Kit compiles
Metal shaders.

The repository is a Cargo workspace. Read [AGENTS.md](AGENTS.md) before changing
code; it routes each task to the relevant reference without requiring the entire
documentation set. Start with the [documentation index](docs/README.md) when
exploring the project.

```bash
cargo run -p probe-cli -- --help
cargo run -p probe-desktop
cargo fmt --check
cargo clippy --all-targets --all-features
cargo test
```

## Releases

Release builds are created by GitHub Actions when a version tag such as `v0.2.0`
is pushed. CI and release validation check compatibility with the declared Rust
1.100 MSRV using Rust 1.100.0. Production CLI and desktop artifacts are built with
explicitly pinned Rust 1.100.1. Use the release helper from a clean worktree:

```bash
scripts/release.sh 0.2.0
```

The script updates the workspace version in `Cargo.toml`, moves unreleased
changelog notes under the new version and Australia/Brisbane date, runs the
release checks, commits those updates, creates an annotated tag, and pushes the
branch and tag to `origin`. The tag then triggers CLI and desktop release
artifacts, including Linux RPM packages built from those release binaries.

Core performance baselines cover parsing, workspace construction, request lookup,
CLI startup, and practical peak-memory profiling at 100, 1,000, and 10,000 requests.
See [docs/PERFORMANCE.md](docs/PERFORMANCE.md) for reproducible commands and fixture
generation.

Desktop work follows the native, platform-aware contract in
[docs/DESIGN.md](docs/DESIGN.md).

## Contact

Have questions, feedback, or suggestions? Feel free to reach out to me on [X (@CodeFurioso)](https://x.com/CodeFurioso).