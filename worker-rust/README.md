# hellor-rust — Cloudflare Worker in Rust

Standalone Rust Worker (separate from the JS worker in `../worker`).

- `GET /hellor` → hello world, "I am from Rust", current UTC date/time

```text
Hello World!
I am from Rust.
Current date and time (UTC): 2026-12-19 09:02:03 UTC
Epoch milliseconds: 1766133723000
```

`/hello` is an alias in this worker. All other paths return 404.

## Prerequisites (once)

```sh
rustup target add wasm32-unknown-unknown
cargo install worker-build@^0.9
```

## Run locally

```sh
cd worker-rust
npx wrangler dev
curl http://localhost:8787/hellor
```

## Deploy

```sh
npx wrangler deploy
```

Deployed (worker `hellor-rust`, version `69e275c7-7a2d-4a22-9d22-c278f52075af`):

- https://hellor-rust.lalit143-er.workers.dev/hellor
- https://onlinelkb.in/hellor — route `onlinelkb.in/hellor*` in
  `wrangler.toml`. It is more specific than the JS worker's `hello*`
  route, so `/hellor` goes to Rust while `/hello`/`/login` stay on
  the JS worker in `../worker` (verified live after deploy).

## Files

- `src/lib.rs` — fetch handler / routing
- `src/timefmt.rs` — pure epoch-millis → UTC conversion (unit-tested)
- `wrangler.toml` — `worker-build --release` build command
