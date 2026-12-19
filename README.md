# Lalit Kumar Behera — Portfolio

A fully **static portfolio website** built with React + Vite and served on GitHub Pages. No backend server — all content is driven by static JSON, Markdown, and a tiny WebAssembly feature-flag module.

**Live:** [https://onlinelkb.in](https://onlinelkb.in) · [https://bluesky15.github.io](https://bluesky15.github.io)

---

## Tech Stack

| Layer | Technology |
|---|---|
| UI | React 19 + Vite 7 |
| Styling | Plain CSS (custom properties, light/dark "retro CRT" theme) |
| Content | Markdown (`marked`, `gray-matter`) |
| Config/Flags | Rust → WebAssembly (`no_std`, 234 bytes) |
| Hosting | GitHub Pages (custom domain via `CNAME`) |
| CI/CD | GitHub Actions |
| Tooling | ESLint 9, Node 24 (`.nvmrc`) |

---

## Project Structure

```
.
├── .github/workflows/deploy.yml   # CI: build & deploy on push to main
├── .nvmrc                         # Node version pin (24.x)
├── CNAME                          # Custom domain config (published with dist/)
├── content/
│   └── posts/                     # ✍️ Blog source files (Markdown + frontmatter)
├── public/
│   ├── data/
│   │   ├── profile.json           # Site content (skills, experience, projects…)
│   │   ├── blogs.json             # Generated blog index (do not edit by hand)
│   │   ├── posts/*.html           # Generated post HTML (do not edit by hand)
│   │   └── flags.wasm             # Compiled feature-flag module (see below)
│   ├── resume.pdf
│   └── CNAME                      # Copied into dist/ at build time
├── scripts/
│   ├── build-posts.mjs            # Markdown → JSON index + HTML files
│   └── build-wasm.sh              # Rust → flags.wasm (TinyGo/Go fallbacks removed)
├── src/
│   ├── App.jsx                    # Root component, flag loading, view switching
│   ├── components/
│   │   ├── Nav.jsx                # Nav links, login modal, theme toggle (flag-gated)
│   │   ├── Profile.jsx            # Hero, about, skills, experience, projects, contact
│   │   └── Blogs.jsx              # Blog archive list + reader view
│   └── styles.css
├── wasm/                          # Cargo workspace for WebAssembly modules
│   ├── Cargo.toml                 # Workspace root
│   └── flags/
│       ├── Cargo.toml
│       ├── flags.json             # 🔧 Feature flags source of truth (edit this)
│       └── src/lib.rs             # Exports get_flags_ptr / get_flags_len
├── dist/                          # Build output (generated)
└── vite.config.js                 # base: "./" for portable static hosting
```

---

## Architecture

```
┌────────────────────  BUILD TIME  ────────────────────┐
│                                                      │
│  content/posts/*.md ──build-posts.mjs──► blogs.json  │
│                                    └─► posts/*.html  │
│                                                      │
│  wasm/flags/flags.json ──cargo──► public/data/flags.wasm │
│                                                      │
│  public/** ──vite build──► dist/ (+ CNAME copied)    │
└──────────────────────────────────────────────────────┘
                        │ git push → GitHub Actions
                        ▼
┌────────────────────  RUNTIME (browser)  ─────────────┐
│                                                      │
│  App.jsx                                             │
│    1. fetch flags.wasm ── instantiate ── read        │
│       memory[get_flags_ptr() .. get_flags_len()]     │
│       ── JSON.parse ──► feature flags                 │
│    2. fetch profile.json ──► Profile page            │
│    3. fetch blogs.json  ──► Blog archive             │
│           └─ click post ──► lazy-fetch posts/<slug>.html │
└──────────────────────────────────────────────────────┘
```

Everything runs client-side; GitHub Pages only serves files.

---

## Feature Flags (WebAssembly)

Feature toggles are compiled **into** a 234-byte Wasm module — the browser never sees a plain config file.

**1. Edit** `wasm/flags/flags.json`:
```json
{
  "blogs": true,
  "login": false,
  "resume": true,
  "themeToggle": true
}
```

**2. Rebuild:**
```bash
npm run wasm
```

**3. What each flag controls**

| Flag | Controls |
|---|---|
| `blogs` | "Blogs" nav link + blog route access |
| `login` | Login/logout button and its modal |
| `resume` | Nav Resume link **and** hero "Resume ↓" button |
| `themeToggle` | retro/modern theme switcher |

If the module fails to load, safe defaults are used so the site never breaks.

---

## Writing a Blog Post

Create `content/posts/my-post-slug.md` (filename = URL slug):

```markdown
---
title: "My Post Title"
summary: "One-line teaser shown in the archive."
date: "2026-08-24"
tags: ["Android", "Kotlin"]
readTime: "5 min"
---

Body in regular **Markdown** — headings, code blocks, tables,
and lists are all supported in the reader view.
```

Then rebuild (`npm run dev` or `npm run build` does it automatically). The script validates required frontmatter and sorts posts newest-first.

---

## Getting Started

```bash
nvm use          # picks Node 24 from .nvmrc
npm install
npm run dev      # http://localhost:3001
```

Optional but recommended for rebuilding the flag module locally:
```bash
rustup target add wasm32-unknown-unknown
```
No Rust? The script keeps using the last committed `flags.wasm`.

---

## Scripts

| Command | What it does |
|---|---|
| `npm run dev` | Build posts → build wasm → Vite dev server (:3001) |
| `npm run build` | Same chain → production bundle in `dist/` |
| `npm run blogs` | Regenerate `blogs.json` + post HTML from Markdown |
| `npm run wasm` | Compile `wasm/flags/flags.json` → `flags.wasm` |
| `npm run lint` | ESLint |
| `npm run test` | Run unit + component tests once |
| `npm run test:watch` | Tests in watch mode |
| `npm run test:coverage` | Tests with V8 coverage report |
| `npm run preview` | Serve `dist/` locally |

---

## Tests

Unit and component tests run on [Vitest](https://vitest.dev) with Testing Library (jsdom):

| Suite | Covers |
|---|---|
| `tests/build-posts.test.mjs` | Frontmatter parsing & validation, slug rules, date coercion, markdown/GFM rendering, sorting, file generation, error paths |
| `tests/flags-wasm.test.mjs` | The compiled `flags.wasm`: valid binary, instantiates import-free, correct keys/types, **in sync with `wasm/flags/flags.json`** |
| `src/__tests__/Nav.test.jsx` | Section links, flag-gating of Blogs/Resume/login/theme toggle, section numbering after filtering |
| `src/__tests__/Profile.test.jsx` | Loading/error states, content rendering, social icons, Resume gating |
| `src/__tests__/Blogs.test.jsx` | Archive list, count pluralization, year/tag filters, reader view lazy-loading, error states |
| `src/__tests__/App.test.jsx` | Wasm flag loading, render gating until flags resolve, fallback defaults |
| `tests/trading-days.test.mjs` | Next-Monday math, 100-day generation, weekday/holiday filtering, seed-calendar parity |

Run `npm test` before pushing; the flags-wasm suite will fail if you edited `wasm/flags/flags.json` but forgot `npm run wasm`.

---

## Private notes worker (`worker/`)

The GitHub Pages build is static; a small Cloudflare Worker serves the private
admin tool at `onlinelkb.in/login` → `/hello`. Staging (`worker-staging/`) just
re-exports the same worker code.

> **All workers & login:** see [ARCHITECTURE.md](./ARCHITECTURE.md) for the
> system/routing diagrams, the Rust `/hellor` worker, session-cookie and
> lockout details, storage, and secret rotation.

| Path | Purpose |
|---|---|
| `worker/src/index.js` | auth/session, notes API, trading-days API, gated image serving |
| `worker/src/trading_days.js` | shared NSE calendar: seed days, holiday gaps, next-100 generator |
| `worker/src/pages/*.html` | login, lockout, admin, trading-journal and trading-rules page templates |
| `worker/schema.sql` | D1 tables for a fresh install |
| `worker/migrations/` | incremental D1 changes (apply before deploying) |

Each entry holds a note plus up to **10 images** (15 MB each). Image bytes live
in the `MEDIA` KV namespace; D1 stores the ordered key list in
`entries.images` (JSON) and mirrors the first key in the legacy `image_key`
column. The admin view previews images as small thumbnails, supports selecting
several files at once, and lets you delete individual images from a note (✕ on
the thumbnail, or in the edit form).

```bash
# one-time / after new migration files: add entries.images and backfill it
npx wrangler d1 migrations apply lkb-auth --remote --config worker/wrangler.toml

# deploy the worker (run the migration first so writes never hit a missing column)
npx wrangler deploy --config worker/wrangler.toml
```

The 100-day trading journal (`/trade_journal`) stores its day entries **and**
its calendar in D1. Its action bar has two day-management tools:

| Button | What it does |
|---|---|
| `✂️ Drop days till today` | Deletes every trading day dated on/before today, discards their entries and renumbers the remaining days from Day 1. |
| `↺ Reset & Reload Days` | Restores the Day 1 default and calls `GET /api/trade_journal/calendar`, which returns a fresh 100-day weekday calendar starting **next Monday**. |

`GET /api/trade_journal/calendar?from=YYYY-MM-DD` is session-gated; `from`
defaults to next Monday. Trading days are Mon–Fri minus the market holidays
encoded as gaps in the shipped calendar (`worker/src/trading_days.js`); dates
past that curated range are weekdays only.

The **Trading Rules** page (`/trading_rules`, linked from the journal and admin
topbars) is a daily reading board: edit one rule per line on the left, and the
right pane renders them in large serif type. `# ` starts a heading, `- ` a
bullet, `**text**` bold and `*text*` italic. `@red ` colors a whole line and
`[red]text[/red]` colors just a phrase (red/green/blue/yellow/orange/purple/cyan/
white/gray); the swatch buttons insert these markers. Edits auto-save to D1 via
`GET/POST /api/trading_rules`; `⛶ Reading mode` hides the editor for a clean
full-screen view.

Local development uses `--local` instead of `--remote` and stores state under
`worker/.wrangler/`.

---

## Deployment

1. Push to `main`
2. GitHub Actions (`.github/workflows/deploy.yml`) installs deps, runs `npm run build`, publishes `dist/` to the `gh-pages` branch
3. GitHub Pages serves it; `CNAME` inside makes `onlinelkb.in` resolve

> **Note:** CI has no Rust toolchain — it deploys whatever `flags.wasm` was last committed. Always run `npm run wasm` before pushing when you change flags.
