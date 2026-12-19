# Architecture — Workers, Routing & Login (onlinelkb.in)

How the Cloudflare Workers in this repo fit together, and how login works.
For the static portfolio site itself (React/Vite build, Wasm flags, blog
pipeline) see [README.md](./README.md) — this document covers everything
*behind* the zone routes: the two JavaScript workers, the Rust worker,
D1/KV storage, and the shared session-cookie auth.

> Verified against the code and live endpoints on 2026-12-19. Worker
> version IDs churn on every deploy — use `wrangler deployments list`
> for the current ones.

---

## 1. Worker inventory

| Worker | Directory | Runtime | Reachable at | Bindings / secrets |
|---|---|---|---|---|
| `onlinelkb-login` (live) | `worker/` | JavaScript (V8 isolates) | Zone routes on `onlinelkb.in` (see §3) | D1 `DB`, KV `MEDIA`, secret `SESSION_SECRET` |
| `lkb-staging` | `worker-staging/` | JavaScript — **re-exports** `worker/src/index.js` verbatim | `lkb-staging.<account>.workers.dev` | Static assets `ASSETS` (`../dist`), **same D1 + KV IDs as live**, its own `SESSION_SECRET` |
| `hellor-rust` | `worker-rust/` | Rust (`workers-rs` 0.9 → Wasm, built by `worker-build`) | `hellor-rust.<account>.workers.dev` **and** `onlinelkb.in/hellor*` | Secret `SESSION_SECRET` (same value as live JS); no DB/KV |
| — (not a worker) | `wasm/` | Rust → Wasm (`flags`, `quiz_csv` crates) | Loaded by the static site in the browser | Feature flags / quiz data for GitHub Pages build |

Key facts:

- **Staging is a re-export, not a copy.** `worker-staging/src/index.js` is
  `export { default } from "../../worker/src/index.js"`, so staging and live
  run identical code. The difference is the catch-all: live has no `ASSETS`
  binding, so unmatched paths fall through to the GitHub Pages origin;
  staging binds `../dist` as `ASSETS`, so it serves your local static build.
  A staging *deployment* only picks up code changes when you redeploy it —
  check `wrangler deployments list --name lkb-staging` dates before trusting it.
- **Staging shares production data.** Its `wrangler.toml` uses the same D1
  database ID and KV namespace ID as live. Notes/images written through
  staging are written to the live database. Treat staging as read-mostly.
- **The Rust worker is deliberately independent** — no D1/KV, no login page
  of its own. It only *validates* the cookie the JS worker issued, which is
  why the two must share `SESSION_SECRET` (§6).

---

## 2. System diagram

```mermaid
flowchart TD
    B["Browser<br/>onlinelkb.in"]

    subgraph CF["Cloudflare zone: onlinelkb.in"]
        R{"Zone route match<br/>(most specific pattern wins)"}
        JS["<b>onlinelkb-login</b> (JS)<br/>worker/src/index.js<br/>/login /hello /logout<br/>/api/* /img/* /trade_journal<br/>/trading_rules"]
        RS["<b>hellor-rust</b> (Rust)<br/>worker-rust/src/lib.rs<br/>/hellor*"]
        ORIGIN["GitHub Pages origin<br/>static React site (dist/)"]
        R -->|"hellor*"| RS
        R -->|"hello*, login*, api/*, ..." | JS
        R -->|"no worker route matches"| ORIGIN
    end

    subgraph STAGE["workers.dev (no zone routes)"]
        STG["<b>lkb-staging</b> (JS re-export)<br/>ASSETS = ../dist"]
    end
    WDEV["hellor-rust.*.workers.dev<br/>/hellor (auth-gated)"]

    B --> R
    B -.-> STG
    B -.-> WDEV

    JS --> DB[("D1: lkb-auth<br/>users · entries · login_failures<br/>trade_journal · trading_rules")]
    JS --> KV[("KV: MEDIA<br/>uploaded image bytes")]
    STG --> DB
    STG --> KV
```

Notes:

- Route precedence is why `/hellor` works: the Rust worker's `hellor*`
  pattern is longer/more specific than the JS worker's pre-existing
  `hello*`, so `/hellor` goes to Rust while `/hello` stays on JS
  (verified live — see §3).
- The `*` in patterns matters: an exact pattern like `onlinelkb.in/login`
  does **not** match `/login?error=1`, and the request would fall through
  to GitHub Pages (observed live 404 — see the comment in `worker/wrangler.toml`).

---

## 3. Routing table (zone `onlinelkb.in`)

| Pattern | Worker | Handler | Auth behavior |
|---|---|---|---|
| `onlinelkb.in/login*` | JS `onlinelkb-login` | Login form; `POST` checks credentials | Public, but IP-lockout applies (§5) |
| `onlinelkb.in/hello*` | JS | Admin app (notes) | No session → `302 /login` |
| `onlinelkb.in/hellor*` | Rust `hellor-rust` | Hello world + UTC time | No session → `302 /login` |
| `onlinelkb.in/logout*` | JS | Clears `lkb_session`, `302 /` | Always (cookie cleared regardless) |
| `onlinelkb.in/trade_journal*` | JS | 100-day trading journal page | No session → `302 /login` |
| `onlinelkb.in/api/trade_journal*` | JS | Journal JSON API + `/calendar` | No session → `401 {"ok":false,...}` |
| `onlinelkb.in/trading_rules*` | JS | Daily rules board page | No session → `302 /login` |
| `onlinelkb.in/api/trading_rules*` | JS | Rules JSON API | No session → `401` JSON |
| `onlinelkb.in/api/entries*` | JS | Notes JSON API (CRUD + images) | No session → `401` JSON |
| `onlinelkb.in/img/*` | JS | Serves image bytes from KV | No session → `302 /login` |
| *(no route matches)* | — | GitHub Pages origin | Public static site |

Same path on `*.workers.dev`: staging serves `/login`, `/hello`, … from the
re-exported JS code (cookie host = the workers.dev subdomain, separate from
the `onlinelkb.in` cookie); `hellor-rust.*.workers.dev/hellor` is gated too,
but there is no `/login` on that host — in practice use `/hellor` on
`onlinelkb.in`, where the JS worker owns login.

Authorization style is consistent: **pages redirect** (`302` to `/login`),
**JSON APIs return `401`**. Both workers behave this way.

---

## 4. How login works

```mermaid
sequenceDiagram
    actor U as Browser
    participant JS as JS worker<br/>(onlinelkb-login)
    participant DB as D1 (lkb-auth)
    participant RS as Rust worker<br/>(hellor-rust)

    U->>JS: GET /hello (no cookie)<br/>or GET /hellor
    JS-->>U: 302 Location: /login
    U->>JS: GET /login
    JS->>DB: SELECT fails, locked_until<br/>FROM login_failures WHERE ip = ?
    alt IP currently locked
        JS-->>U: Locked page ("closed for N minutes")
    else not locked
        JS-->>U: Login form (+ attempts left)
        U->>JS: POST /login (username, password)
        JS->>DB: SELECT salt, password_hash FROM users
        JS->>JS: PBKDF2-SHA256(password, salt, 100k iters)<br/>constant-time compare with stored hash
        alt credentials valid
            JS->>DB: DELETE login_failures row for IP
            JS->>JS: exp = now + 24h<br/>sig = HMAC-SHA256(secret, "user|exp")
            JS-->>U: 302 /hello<br/>Set-Cookie: lkb_session=user.exp.sig
            U->>JS: GET /hello + Cookie
            JS->>JS: readSession: HMAC + expiry check
            JS-->>U: Admin app (200)
            U->>RS: GET /hellor + same Cookie
            RS->>RS: read_session: same HMAC + expiry check
            RS-->>U: Hello World! + UTC time (200)
        else invalid credentials
            JS->>DB: recordFailure(ip): fails + 1<br/>(>= 3 within 10 min -> lock 15 min)
            JS-->>U: 303 /login?error=1
        end
    end
```

Step by step (`worker/src/index.js`):

1. **Gated page without a cookie** — `/hello`, `/trade_journal`,
   `/trading_rules`, `/hellor` call `readSession()`; on failure they return
   `302` to `{origin}/login`. APIs return `401` JSON instead.
2. **`GET /login`** — checks the per-IP lockout row first (below); if locked,
   renders the locked page with minutes remaining. Otherwise renders the
   form with how many attempts are left.
3. **`POST /login`** — validates username against `^[A-Za-z0-9._-]{1,32}$`,
   looks up `users` in D1, derives PBKDF2-HMAC-SHA256 (100,000 iterations,
   256-bit) from the submitted password and the stored per-user salt, and
   compares hashes in constant time (`crypto.subtle.timingSafeEqual`).
4. **Success** — the IP's failure counter is deleted, a session cookie is
   issued (§5), and the browser is redirected to `/hello`.
5. **Failure** — the attempt is counted (§5) and the browser gets
   `303 /login?error=1`. D1/hashing errors are treated as failures, never
   as success; lockout bookkeeping failing open (see §5) can never brick login.

### Brute-force lockout (per IP)

| Constant | Value | Meaning |
|---|---|---|
| `LOCK_MAX` | 3 | Bad logins that trip the lock |
| `ATTEMPT_WINDOW_MS` | 10 min | Failures older than this stop counting |
| `LOCK_MS` | 15 min | How long `/login` stays closed once tripped |

Keyed by `CF-Connecting-IP`. State lives in D1 `login_failures`
(`ip, fails, locked_until, updated_at`); tripping the lock resets `fails`
to 0, so the window restarts when it lifts. If the D1 lookup itself errors,
the guard fails open (login page still renders) — storage trouble can't
lock you out permanently. A successful login deletes the IP's row.

---

## 5. Session cookie

Issued by the JS worker at login; validated identically by **both** the JS
worker (`readSession`, `worker/src/index.js:100`) and the Rust worker
(`read_session`, `worker-rust/src/auth.rs`):

```
Set-Cookie: lkb_session=<username>.<expiryMs>.<hexSignature>; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=86400

hexSignature = HMAC-SHA256(SESSION_SECRET, "<username>|<expiryMs>")   (hex)
expiryMs     = login time + TTL_MS        (TTL_MS = 24h, "while testing")
```

Validation, in order: cookie present → exactly 3 dot-separated parts →
`expiryMs` parses and is in the future → percent-decode username →
recompute HMAC over `username|expiryMs` → constant-time compare.
`/logout` clears the cookie (`Max-Age=0`) and redirects to `/`.

Because the cookie is **host-only for `onlinelkb.in`** (`Path=/`, no
`Domain` attribute), any worker serving a route on that host receives it —
this is what lets `hellor-rust` reuse the JS login with no login code of
its own. Cookies do not cross hosts: staging (`*.workers.dev`) and live
(`onlinelkb.in`) sessions are separate logins.

Known limitation: usernames containing `.` pass the login regex but produce
more than 3 cookie parts, so such a session would never validate. Avoid
dots in usernames (the current user has none).

---

## 6. Secrets

| Secret | Workers | Notes |
|---|---|---|
| `SESSION_SECRET` | `onlinelkb-login` **and** `hellor-rust` (**same value**) | Signs session cookies. The pair was rotated together on 2026-12-19 — existing sessions were invalidated and the user logged in again. |
| `SESSION_SECRET` | `lkb-staging` (independent value) | Separate host/cookie jar; rotating the live pair does not affect staging logins. |

- Set with `wrangler secret put SESSION_SECRET` (add `--name onlinelkb-login`
  for the JS worker). Values are write-only — Cloudflare never returns them,
  so a lost secret can only be rotated, not recovered.
- **Rotate both live workers together**, in the same session, or `/hellor`
  and `/hello` will disagree about cookies until both are updated.
  Expectation after rotation: everyone is logged out once and logs in again.
- **Fallback:** if `SESSION_SECRET` is unset, both workers fall back to the
  literal `local-dev-secret` (mirrored in `worker/src/index.js:49` and
  `worker-rust/src/auth.rs`). That value is public in this repo — fine for
  local `wrangler dev`, **never acceptable in production**. Both live
  workers have a real secret set (verified via `wrangler secret list`).
- **Creating users:** `node scripts/gen-admin-hash.mjs <username> <password>`
  prints an `INSERT … ON CONFLICT` SQL upsert with a random 16-byte salt +
  PBKDF2 hash. Pipe it to a file, apply with
  `wrangler d1 execute lkb-auth --remote --file <file>`, and **never commit
  the generated SQL** (it contains the password hash).

---

## 7. Storage

```mermaid
flowchart LR
    JS["JS worker<br/>(live + staging)"] --> DB[("D1 lkb-auth · binding DB")]
    JS --> KV[("KV MEDIA")]
    RS["Rust worker"] -.->|"no bindings<br/>(secret only)"| NONE["—"]
```

| Store | Contents |
|---|---|
| D1 `users` | `username` (PK), `salt`, `password_hash` (PBKDF2) |
| D1 `entries` | Notes: `entry_date`, `note`, ordered image keys as JSON in `images` (`image_key` mirrors the first key for pre-migration rows). Max 10 images/entry, 15 MB each |
| D1 `login_failures` | Per-IP lockout state (§4) |
| D1 `trade_journal` | Per-user journal JSON blob (100-day entries + calendar) |
| D1 `trading_rules` | Per-user rules text + client revision stamp |
| KV `MEDIA` | Image bytes; key `img-<date>_<ts>_<rand>.<ext>`, content type in KV metadata |

Schema: `worker/schema.sql` (fresh installs). Incremental changes live in
`worker/migrations/` (`0001` multiple images, `0002` trade journal,
`0003` trading rules) — apply migrations **before** deploying code that
needs them (`wrangler d1 migrations apply lkb-auth --remote`). The
`trade_journal` / `trading_rules` handlers also `CREATE TABLE IF NOT EXISTS`
lazily at runtime, so those two tables self-heal if a migration was missed;
`entries.images` does not (writes fail until `0001` is applied).

---

## 8. Deployments & local development

| Piece | Deploy | Local dev |
|---|---|---|
| Static site (GitHub Pages) | Push to `main` → GitHub Actions builds (`npm run build`) and publishes `dist/` to `gh-pages`; `CNAME` maps `onlinelkb.in` | `npm run dev` (Vite, :3001) |
| JS worker (live) | `npx wrangler deploy --config worker/wrangler.toml` (after D1 migrations) | `npx wrangler dev --config worker/wrangler.toml --local` (state in `worker/.wrangler/`) |
| Staging worker | `npm run build` first (it serves `../dist`), then `npx wrangler deploy --config worker-staging/wrangler.toml` | Same, via `wrangler dev` in `worker-staging/` |
| Rust worker | `npx wrangler deploy` in `worker-rust/` (runs `worker-build --release` via `[build]`; one-time `cargo install worker-build@^0.9`) | `npx wrangler dev` in `worker-rust/` · `http://localhost:8787/hellor` |

Rust config gotcha (learned the hard way): in `wrangler.toml`, top-level
keys such as `routes` must appear **before** any `[table]` header —
after `[build]`, `routes` is silently parsed as `build.routes` and ignored.

---

## 9. File map

```
worker/                  Live JS worker (source of truth)
  src/index.js           Auth/session, router, notes + journal + rules APIs
  src/trading_days.js    NSE calendar math (next 100 trading days)
  src/pages/*.html       login, locked, admin, trade_journal, trading_rules
  schema.sql             D1 schema for fresh installs
  migrations/            0001 images · 0002 trade_journal · 0003 trading_rules
  wrangler.toml          Zone routes, D1 + KV bindings (no ASSETS -> origin fall-through)
worker-staging/          Staging JS worker
  src/index.js           Re-export of ../../worker/src/index.js (6 lines)
  wrangler.toml          workers.dev + ASSETS=../dist, same D1/KV IDs
worker-rust/             Rust worker
  src/lib.rs             /hellor handler + auth gate + /login redirect
  src/auth.rs            lkb_session HMAC validation (hmac + sha2 crates)
  src/timefmt.rs         Epoch-millis -> UTC date/time (pure, unit-tested)
  Cargo.toml             worker 0.9, worker-macros, hmac, sha2
  wrangler.toml          workers.dev + onlinelkb.in/hellor* route
wasm/                    Browser Wasm for the static site (NOT a worker)
scripts/gen-admin-hash.mjs   Create/update a D1 user (never commit output)
.github/workflows/deploy.yml GitHub Pages pipeline for the static site
```

---

*Related: [README.md](./README.md) (static site), [worker-rust/README.md](./worker-rust/README.md) (Rust worker details).*

