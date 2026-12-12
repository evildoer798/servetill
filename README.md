# servetill

[![CI](https://github.com/evildoer798/servetill/actions/workflows/ci.yml/badge.svg)](https://github.com/evildoer798/servetill/actions/workflows/ci.yml)
[Downloads](https://github.com/evildoer798/servetill/releases/latest) · [简体中文](README.zh-CN.md) · [MIT](LICENSE)

Start a server, wait for a real response, run your tests, then stop the process tree.
A standalone Rust reimplementation of the core [start-server-and-test](https://github.com/bahmutov/start-server-and-test) CLI for Windows, Linux and macOS.

```sh
servetill --guard dev 5173 test:e2e
```

If your package.json defines `dev` and `test:e2e`, this starts `npm run dev`, waits for
`HEAD http://127.0.0.1:5173/` to return 200, then runs `npm run test:e2e`.
If a previous dev server already owns the port, `--guard` stops before launching anything.

## Install

Download the [release](https://github.com/evildoer798/servetill/releases/latest) for your host, unpack it and put the executable on PATH. The archives are unsigned. Use the accompanying SHA256SUMS to check the download.

| Host | Archive suffix |
| --- | --- |
| Windows x64 | `x86_64-pc-windows-msvc.zip` |
| Linux x64 / ARM64 (glibc) | `x86_64-unknown-linux-gnu.tar.gz` / `aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple silicon / Intel | `aarch64-apple-darwin.tar.gz` / `x86_64-apple-darwin.tar.gz` |

Or build with stable Rust, a native C toolchain and CMake from a checkout using `cargo install --locked --path .`.

## Try it

Reproduce the [503 → 503 → 200 demo](examples/first-response) with Node and npm. Watch the test wait through two failed checks, then verify that you can bind the same port again.

This smoke test needs Python 3 and curl. Use `python3` if that is your local command.
Only the commands you choose need their own runtimes. The runner has no Node.js dependency.

```sh
servetill --guard "python -m http.server 8000 --bind 127.0.0.1" 8000 "curl -fsSI http://127.0.0.1:8000/"
```

### Chain a backend and frontend

```sh
servetill --timeout 30000 --test-timeout 120000 "cargo run --bin api" http-get://127.0.0.1:8080/health dev 5173 test:e2e
```

The backend must pass its GET check before the frontend starts. Each service has
its own readiness deadline. If either server exits while testing, the run fails.
Teardown runs in reverse order, including on timeout or Ctrl+C.

### CLI

```text
servetill [OPTIONS] [START] TARGET [TEST]
servetill [OPTIONS] START TARGET [START TARGET ...] TEST
```

- Omitted commands default to `npm start` and `npm test`. A simple name matching a script in the current package.json expands to `npm run NAME`. Use `--no-scripts` for literal commands. Quote each command containing spaces as one argument.
- A port such as `8080`, `:8080` or `8080/health` uses HTTP HEAD on 127.0.0.1. Full HTTP(S) URLs use HEAD. Use `http-get://`, `https-get://`, `http-options://` or `https-options://` to change the method.
- `tcp:127.0.0.1:5432` checks only whether a connection opens. Quote a list like `"8080|tcp:127.0.0.1:5432"` to check concurrently. Each target must pass at least once.
- Commands run under `cmd.exe /d /s /c` on Windows and `/bin/sh -c` on Unix. Use trusted commands and projects. Avoid inserting untrusted branch names or other external input into shell strings.

| Option | Default | Effect |
| --- | --- | --- |
| `--timeout MS` | `WAIT_ON_TIMEOUT` or 300000 | Readiness per service |
| `--interval MS` | `WAIT_ON_INTERVAL` or 250 | Delay after a failed probe |
| `--test-timeout MS` | unlimited | Bound the test command |
| `--expect CODE`, `--expected CODE` | 200 | Exact HTTP status, e.g. 403 |
| `--guard` | off | Check loopback ports before starting each service |
| `--no-scripts` | off | Skip reading package.json |

Diagnostics go to stderr. The test exit code passes through. Runner failures use 1 for a service or launch failure, 2 for invalid arguments, 124 for a deadline, and 130 for interruption. Tests can also return these codes.

## Scope and differences

- Independent implementation inspired by [Gleb Bahmutov's project](https://github.com/bahmutov/start-server-and-test). See [the comparison](COMPARISON.md) for the shared scenarios and differences. No npm library API or proxy flags. HTTP probes connect directly, verify TLS with bundled public roots, and check the first response without following redirects. An individual HTTP attempt has a two-second limit.
- This is a foreground test runner. It forcibly stops Windows Job Objects or Unix process groups. Avoid commands that daemonize, escape the group, or need graceful persistence. Unix SIGKILL of the runner itself cannot trigger cleanup. The optional guard checks existing listeners at a point in time and cannot reserve a port.
- For npm scripts, install npm. For pnpm, Yarn or other runners, pass an explicit command like `"pnpm run dev"`.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
node tests/e2e.mjs
```

The end-to-end fixtures use Node.js 24 and npm with no package install. Test Windows console interruption separately with `python tests/windows_break.py`.
