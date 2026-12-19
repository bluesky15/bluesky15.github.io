# hellor-rust — Cloudflare Worker in Rust

Standalone Rust Worker (separate from the JS worker in `../worker`).

- `GET /hellor` → hello world, "I am from Rust", current UTC date/time

```text
Hello World!
I am from Rust.
Logged in as: <username>
Current date and time (UTC): 2026-12-19 09:02:03 UTC
Epoch milliseconds: 1766133723000
```

`/hello` is an alias in this worker. All other paths return 404.

## Auth

`/hellor` is gated exactly like the JS worker's `/hello`: it requires the
`lkb_session` cookie issued by `onlinelkb.in/login` (HMAC-SHA256 signed,
see `src/auth.rs`, mirroring `readSession` in `../worker/src/index.js`).
Without a valid cookie it returns `302` to `/login` on the same origin.
Both workers must share the same `SESSION_SECRET`:

```sh
# set the SAME value on both workers (rotating invalidates existing sessions;
# users must log in again at https://onlinelkb.in/login)
npx wrangler secret put SESSION_SECRET                  # hellor-rust (this dir)
npx wrangler secret put SESSION_SECRET --name onlinelkb-login
```

Local `wrangler dev` without a `.dev.vars` secret falls back to
`local-dev-secret`, same as the JS worker.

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

Deployed (worker `hellor-rust`, auth-gated; latest version `4c6a325d-9d62-4c88-8fac-cd7200bc8831`):

- https://hellor-rust.lalit143-er.workers.dev/hellor
- https://onlinelkb.in/hellor — route `onlinelkb.in/hellor*` in
  `wrangler.toml`. It is more specific than the JS worker's `hello*`
  route, so `/hellor` goes to Rust while `/hello`/`/login` stay on
  the JS worker in `../worker` (verified live after deploy).

## Files

- `src/lib.rs` — fetch handler / routing / auth gate
- `src/auth.rs` — `lkb_session` HMAC validation, same scheme as JS worker (unit-tested)
- `src/timefmt.rs` — pure epoch-millis → UTC conversion (unit-tested)
- `wrangler.toml` — `worker-build --release` build command
