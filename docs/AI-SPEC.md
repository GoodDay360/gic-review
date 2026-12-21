# GIC Review: AI-SPEC (project status sheet)

## Keep this file up to date (rules for every AI or developer)

1. **`prompt.md` is frozen.** It is the original build brief, kept for reference only. Do **not**
   read it for routine work and do **not** update it when features change (saves tokens). This
   file is the single source of truth for the current state of the project.
2. **Adding or changing a feature:** add or update its line in the **"Features"** checklist below
   (⏳ or 🚧) → implement it → mark it ✅. Do this in the **same commit/PR** as the code.
3. **Removing a feature:** remove its line here and say so in the commit message. Never delete a
   feature line silently.
4. Keep schema, endpoints, run steps and known limitations here accurate when they change.
5. If a change affects how quizzes, interactive reviews or videos are added (schema, JSON import
   format, image fields, quiz modes, HTML rules, video upload protocol, API keys), also update
   `docs/AI-HOW-ADD-QUIZ.md`, `docs/AI-HOW-ADD-INTERACTIVE-REVIEW.md` and/or `docs/AI-HOW-ADD-VIDEO.md`.
6. Add a dated entry to the **Changelog** at the bottom of this file.

---

## Summary

GIC Review is an exam-review website. Students pick a subject, then open its **Interactive Review**
(a static HTML page in a sandboxed iframe), watch its **Videos** (YouTube embeds) or practise with
**Quizzes** in **QCM** or **Flashcard** mode, without logging in. **Managers** create the content in the dashboard or through the API with
their personal **API key** (how AI assistants add quizzes, reviews and videos). **Admins** have every manager
permission on all content, plus account, API key, category and subject management and image cleanup.

Stack: Vue 3 + TypeScript + Vite + Vuetify 4 (components, `@mdi/font` icons) + Tailwind CSS 4 (layout/utilities) + AOS + animate.css + Pinia + Vue Router (**Bun**) in `frontend/`;
Rust + Axum + Tokio + SQLx (PostgreSQL / MySQL, selected with `DB_TYPE`) + Cloudflare R2 (`aws-sdk-s3`) in `backend/`.

## How to run

```bash
# Backend
cd backend
cp .env.example .env               # fill in DB, JWT, admin and R2 values
cargo run -- migrate               # optional: the server also runs migrations on start
cargo run                          # http://127.0.0.1:8080/api/health

# Frontend (Bun only)
cd frontend
cp .env.example .env
bun install
bun run dev                        # http://localhost:5173
```

Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
(DB tests use `DB_*` from `backend/.env` with the `DB_TEST_NAME` database; skipped when empty), `bun run lint`, `bun run format:check`,
`bun run build`.

### Videos: YouTube setup

Videos can always be added by pasting a YouTube link. To also let managers **upload video files**
from the dashboard (or AI clients through the API), give the backend the YouTube account it should
upload to. **Every manager uploads to this one channel**: managers never see the Google login, the
backend's access rules decide who may add and delete which video.

1. [Google Cloud Console](https://console.cloud.google.com/) → create a project → **APIs & Services →
   Library** → enable **YouTube Data API v3**.
2. **Google Auth Platform / OAuth consent screen**: user type *External*, any app name, your email.
   Under *Data access* add the scope `https://www.googleapis.com/auth/youtube`. Under *Audience*
   click **Publish app** (status *In production*). In *Testing* status Google expires the refresh
   token after 7 days. The app doesn't need Google's verification for your own channel; you only
   see an "unverified app" warning once, when you sign in at step 4.
3. **Clients → Create client** → type **Web application** → authorised redirect URI
   `https://developers.google.com/oauthplayground`. Copy the client ID and secret.
4. Open the [OAuth 2.0 Playground](https://developers.google.com/oauthplayground) → ⚙ → tick **Use
   your own OAuth credentials** → paste the client ID and secret. In step 1 type the scope
   `https://www.googleapis.com/auth/youtube` → **Authorize APIs** → sign in with the Google account
   that owns the channel (pick the channel if asked) → **Exchange authorization code for tokens** →
   copy the **refresh token**.
5. Set in `backend/.env` (and in the hosting platform's environment): `YOUTUBE_CLIENT_ID`,
   `YOUTUBE_CLIENT_SECRET`, `YOUTUBE_REFRESH_TOKEN`, optionally `YOUTUBE_PRIVACY_STATUS`
   (`unlisted` default, or `public`). Restart: the log says `video uploads to YouTube enabled`, and
   the dashboard's Videos page offers *Upload file*.

Know before relying on uploads:

- **Audit:** YouTube locks videos uploaded through an **unaudited** API project (any project
  created after 28 July 2020) to **private**, and private videos can't be embedded. To lift it,
  submit the free [YouTube API Services audit form](https://support.google.com/youtube/contact/yt_api_form).
  Until it is approved, upload in YouTube Studio (as *unlisted*) and add the video by its link.
- **Quota:** a project gets 10,000 units a day; an upload costs about 1,600 (≈ 6 uploads a day for
  all managers together), a delete 50, a link 0. The API answers `502 upstream_error` with a
  "quota used up" message when it runs out; it resets daily (Pacific time).
- **Memory and disk:** the browser sends the file in 4 MiB pieces and the backend streams each one
  straight to the YouTube upload session (`youtube.rs`, `routes/videos.rs`), so the server needs
  no RAM or disk for the file: any size YouTube accepts (256 GB) works on a 512 MB instance.
- A new upload plays once YouTube has processed it (usually a few minutes).

---

## Features

Legend: ✅ built · 🚧 in progress / partial · ⏳ planned

### Public site
- ✅ Header with the "GIC Review" name, a small "Staff login" link (Dashboard + logout when logged in), a flavor picker, and an icon-only link to the documentation
- ✅ Default font Plus Jakarta Sans, self-hosted at build time by `vite-plugin-webfont-dl` (zero config) and set via Tailwind `--font-sans`; Vuetify reads the same font from `--v-font-body` / `--v-font-heading` (`src/styles/main.css`)
- ✅ Link previews: meta description, Open Graph + Twitter card tags with a 1200×630 preview image, absolute URLs from `VITE_SITE_URL`; favicon.ico/PNG/Apple/Android icons and web manifest
- ✅ Footer credit "Made by: @GoodDay360" linking to https://github.com/GoodDay360 (new tab)
- ✅ Home page: subject cards from `GET /api/subjects`, loading skeletons, empty and error states
- ✅ Category picker first: Home shows category cards (`I3`, `I4`, any custom name) from `GET /api/categories`, last opened category highlighted
- ✅ Category page `/categories/:categorySlug` lists that category's subjects; subject pages link back to their category
- ✅ Only one seeded subject: Human Computer Interaction (`hci`), in the default category "General" (renamable)
- ✅ Activity modal per subject (Interactive Review / Quiz / Video); review and video shown disabled with "Coming soon" when there are none
- ✅ Videos page per subject (`/categories/:category/:subject/videos`): published videos as thumbnail cards with search, a language filter and infinite scroll; `?v=<id>` opens the YouTube player (`youtube-nocookie.com` embed, only YouTube embed URLs accepted) with title, description, creator and the subject's other videos; resumes where the viewer stopped (position read through the YouTube IFrame API and saved per video in this browser's IndexedDB `gic-review` → `video-positions`, max 100,000 with the oldest replaced; cleared when the video is finished); a *Finished* toggle on every video card and under the player marks a video as finished (saved per video in IndexedDB `gic-review` → `finished-videos`, max 100,000, marking again replaces the video's record, a new one replaces the oldest at the limit); subject cards show the video count
- ✅ Interactive review page: list when there are several, sandboxed iframe (`sandbox="allow-scripts"`, no `allow-same-origin`) loaded from the R2 domain, back button
- ✅ Review theme sync via `postMessage({ type: 'gic-theme', flavor, accent })`
- ✅ Per-review scroll position saved in browser `localStorage` and restored through the sandbox-safe `postMessage` bridge; review HTML must implement the scroll protocol
- ✅ Quiz list per subject: published quizzes with title, description, question count, available modes
- ✅ Quiz mode modal built from the mode registry (only modes the quiz supports)
- ✅ Image lightbox (full screen, zoom, Esc closes), `loading="lazy"`, next question's images preloaded
- ✅ Anonymous quiz progress and results kept in the browser only (Pinia + `localStorage`): resume one unfinished QCM/Flashcard attempt, confirm before replacing it, retain completed results, redo completed quizzes, and cap saved results with oldest-first eviction (`VITE_MAX_SAVED_RESULTS`)

### Quiz modes
- ✅ Mode registry `frontend/src/quiz-modes/registry.ts` + backend `QuizMode` enum, `available_modes` computed by the backend
- ✅ QCM: one question at a time, optional question image, text/image options (image grid), single or multi answer, explanation text + image, progress bar and score, shuffled options, question-shuffle toggle (on by default), resumable in-progress attempts, end screen with score, percentage, missed list, Retry and Retry missed only
- ✅ Flashcard: text/image front and back (falls back to the correct options), explanation, `object-contain` images with tap-to-zoom that doesn't flip, click/Space to flip, "I knew it" / "Didn't know" with missed cards returning once at the end of the round, resumable in-progress attempts, Space/←/→/1/2 shortcuts, end screen with "Study missed cards again"
- ✅ Per-question text format (`questions.text_format`): `plain` (default; every question created before this, and any that doesn't say) shows text as typed; `markdown` renders the prompt, options, answer and explanation with markdown-it (raw HTML off, links in a new tab) and highlight.js code blocks in Catppuccin colors (`components/QuizText.vue`, `utils/markdown.ts`, `.md` styles in `main.css`). Plain/Markdown toggle in the question editor
- ⏳ More modes (True/False, Matching, Fill-in-the-blank), see `docs/AI-HOW-ADD-QUIZ.md`

### Staff / Admin
- ✅ `/login` with email + password, no public sign-up
- ✅ My account page: change your own password (current password verified first, rate-limited); signs out every other session
- ✅ Role-based dashboard: managers get Quizzes, Bulk import, Interactive reviews, API key; admins get Managers, API keys, Subjects
- ✅ Admins have every manager permission: create content, own API key, and owner rights on **all** quizzes/reviews (`access: "admin"`, "Owned by …" badge)
- ✅ Content ownership: quizzes and reviews are private to the manager who created them (others get 404)
- ✅ Sharing categories and subjects by email (Share buttons on the Categories and Subjects pages): recipients can add content there and view, edit and publish everything in it, but not delete others' items; the category owner/admin manages access, recipients can leave. No per-item sharing (removed).
- ✅ Deleting a manager hands each of their categories to the person it was first shared with
- ✅ Quizzes (manager): create, edit, delete, publish/unpublish (refused while no mode is available)
- ✅ Questions (manager): add, edit, delete, reorder (drag & drop and ↑/↓), options add/remove/reorder
- ✅ `ImageUploader` for every image field (cover, question, options, flashcard back, explanation): browse, drag & drop, Ctrl+V paste, progress bar, preview, alt text, Replace/Remove
- ✅ Images uploaded in an editor session that end up unused are deleted again
- ✅ Preview of a question exactly as students see it, in QCM and Flashcard mode
- ✅ Interactive reviews (manager): upload `.html`, set title/slug/order/published, replace (same URL), delete
- ✅ Videos (manager, Dashboard → Videos): many per subject. **Upload file**: the backend sends it to the site's YouTube channel (YouTube Data API v3, one channel for everyone, `YOUTUBE_*` env) through a resumable session, chunk by chunk: the browser sends 4 MiB pieces and the backend streams each one to YouTube without buffering (no RAM/disk for the file, any size up to 256 GB, resumes after a failed piece, progress bar, cancel). **YouTube link**: add an existing public/unlisted video (checked via oEmbed, title taken from YouTube when empty). Edit title/description/subject/order/published (a new title/description of a site-uploaded video is also saved on YouTube: `videos.list` + `videos.update` keeping its category, tags and language, 51 quota units; linked videos change on the site only), publish toggle, delete (site-uploaded videos are deleted on YouTube too, optional "keep on YouTube"). Same ownership/sharing rules as quizzes and reviews
- ✅ Bulk import (manager): paste or upload JSON, "Load HCI sample"
- ✅ External API guides for AI clients without code access (`AI-HOW-ADD-QUIZ.md`, `AI-HOW-ADD-INTERACTIVE-REVIEW.md`, `AI-HOW-ADD-VIDEO.md`: self-contained; quick start, numbered endpoint list, step-by-step PDF recipe with curl, per-endpoint details, full schema/template, errors; every documented call verified against the live API) and a developer guide `DEV-ADD-QUIZ-MODE.md`
- ✅ Manager API key page: create one key (shown once with copy button and curl examples), choose permissions and expiry, last-used time, regenerate, revoke
- ✅ Managers (admin only): create, reset password, activate/deactivate, delete
- ✅ API keys overview (admin only): every manager's keys with owner, prefix, scopes, dates and status; filter; revoke
- ✅ Categories belong to their creator: any editor creates categories in the dashboard ("Yours" / "Owned by …"), only the owner or an admin edits/deletes them; seeded "General" has no owner (admins only)
- ✅ Categories and subjects can only be created in the dashboard (API keys get `403 api_key_not_allowed`)
- ✅ New quizzes/reviews only in subjects of categories you own or that are shared with you (category or subject); `403 not_your_category` lists where you can add; admins: all; `GET /admin/categories` (works with API keys) shows `can_manage`, `shared_with_you` and `can_add_content` per category and subject
- ✅ Subjects: managers create/edit/delete them in their own categories, and can also create them in categories shared with them (by email or with all managers); admins in all (category, name, slug, description, color, order; delete when empty); subject pickers show `Category · Subject` and only offer your own categories for new content
- ✅ "Clean up orphaned images" (admin only, on the Subjects page); the backend also runs it automatically at startup and then every 24 hours. Both the button and the worker are production only (`APP_ENV=production` on the backend; the button is disabled in a Vite dev build). It works in batches of 50: list 50 R2 objects, check only those keys against the (indexed) image key columns, delete the unreferenced ones, continue
- ✅ Frontend route guards per role, mirrored by the backend

### Security
- ✅ Argon2id password hashing
- ✅ JWT session in an httpOnly, SameSite=Strict cookie, Secure in production, expiry from `JWT_EXPIRES_IN_HOURS`
- ✅ Role and `is_active` re-checked from the DB on every authenticated request (deactivation is immediate, for sessions and API keys)
- ✅ API keys: `gic_` + 64 hex chars, only SHA-256 hash stored, shown once, Bearer auth, max 1 active per manager, scopes `quizzes:write` / `reviews:write` / `videos:write`, optional expiry, revocable by owner or admin
- ✅ API keys refused on session-only endpoints (users, API key management, sharing, subjects, cleanup), so a leaked key cannot escalate
- ✅ Access checks on every content endpoint (creator, category owner, admin, or shared category/subject; else 404; delete needs full rights → 403 `owner_only`), also for drafts on `GET /quizzes/:id`
- ✅ Login rate limit (5 attempts / minute / IP)
- ✅ In-memory response cache for anonymous public reads (`CACHE_MAX_MB`, `CACHE_TTL_SECONDS`; `x-cache` header); any successful `/api/admin/` write clears it at once (generation-stamped entries), logged-in requests bypass it
- ✅ Password change / admin reset bumps `session_version`; session JWTs with an older `sv` are rejected (other devices signed out)
- ✅ Input validation and parameterized SQL only
- ✅ Uploads: MIME + extension + magic-number checks, size limits from `.env`, random UUID keys, re-encoding strips EXIF (at most `MAX_CONCURRENT_IMAGE_UPLOADS` at once, others queue); stills stored as AVIF (`ravif`), animated GIFs as animated WebP (`webp`/libwebp)
- ✅ CORS limited to `FRONTEND_URL` (credentials + `Authorization` header)
- ✅ JSON errors `{ "error": { "code", "message" } }` without stack traces or SQL, including malformed/incomplete JSON bodies (`AppJson` extractor)
- ✅ First admin bootstrapped from `.env`; no API path creates admins; created users are always managers
- ✅ `ADMIN_PASSWORD` changes in `backend/.env` are applied on restart (sessions signed out); unchanged `.env` keeps a password changed in the dashboard (`users.env_password_hash`)

### Infrastructure
- ✅ Separate `frontend/` and `backend/` projects with their own `.env.example` and `.gitignore`, plus the root `.gitignore`
- ✅ Frontend uses Bun only (`bun.lock`, `packageManager` field, no npm/yarn/pnpm lockfiles)
- ✅ Catppuccin theme: Latte, Frappé, Macchiato, Mocha + System, CSS variables generated from `@catppuccin/palette`, Tailwind `ctp-*` colors, `dark:` for dark flavors, saved in `localStorage`, applied before mount; one Vuetify theme per flavor built from the same palette in `src/plugins/vuetify.ts` (`primary` = chosen accent, `ctp-<color>` theme colors), switched by the theme store
- ✅ Accent picker with the 14 Catppuccin accents (`--ctp-accent`), readable text on every accent
- ✅ Accessible modals (focus trap, Esc, backdrop click, aria labels) and error toasts
- ✅ SQLx migrations for all tables (`users`, `subjects`, `interactive_reviews`, `quizzes`, `questions`, `question_options`, `api_keys`)
- ✅ R2 storage stores keys only; URLs built from `R2_PUBLIC_BASE_URL`; images deleted from R2 when replaced or when their row is deleted
- ✅ Backend fails fast at startup with a clear list of missing/invalid variables
- ✅ Integration tests for auth, roles and API keys (database tests use one test database from `DB_TEST_NAME`, wiped before each test, run one at a time; skipped when `DB_*` is empty)
- ✅ No `DATABASE_URL`: the server, `cargo run -- migrate` and the tests build the connection from `DB_*`
- ✅ `DB_TYPE=postgresql|mysql` (default `postgresql`) selects the database engine; both have the same schema and migrations
- ✅ `DB_SSL_REQUIRED=true|false` (default `true`) to require an SSL connection (validated at startup); TLS via OpenSSL (native-tls)
- 🚧 Compile-time checked queries (`sqlx::query!`) and committed `.sqlx/`: not used yet, needs a dev database
- ✅ Backend Dockerfile (multi-stage, non-root, `PORT` support) for Render/Railway, with deployment notes in the README
- ⏳ CI pipeline, frontend deployment docs

---

## Database schema (current)

```
users               id, email UNIQUE, password_hash, session_version, env_password_hash NULL, display_name, role ('admin' | 'manager', CHECK-constrained VARCHAR),
                    is_active, created_by NULL → users (SET NULL), created_at, updated_at
categories               id, slug UNIQUE, name, description NULL, sort_order, created_by NULL → users (SET NULL)
                    (owner; NULL = admins only), shared_with_all (every manager has shared access), created_at, updated_at
subjects            id, category_id → categories (RESTRICT), slug (UNIQUE per category), name, description NULL, color (accent name), sort_order,
                    shared_with_all, created_at, updated_at
interactive_reviews id, subject_id → subjects (RESTRICT), title, slug (UNIQUE per subject), r2_key,
                    sort_order, is_published, created_by NULL → users (SET NULL), images_indexed, created_at, updated_at
review_images       review_id → interactive_reviews (CASCADE), image_key (indexed), PK (review_id, image_key)
video_languages     id, name (unique, case-insensitive), created_by NULL → users (SET NULL), created_at;
                    seeded 1 = English (the default), 2 = Khmer; managers add more in the dashboard
videos              id, subject_id → subjects (RESTRICT), title, description NULL,
                    language_id → video_languages (RESTRICT, default 1 = English), youtube_id, embed_url
                    (youtube-nocookie embed), uploaded_by_site (TRUE = uploaded to the site's channel; deleted there
                    too), sort_order, is_published, created_by NULL → users (SET NULL), created_at, updated_at
video_uploads       id CHAR(36), session_url (YouTube resumable session, secret), subject_id → subjects (CASCADE),
                    title, description NULL, language_id, sort_order, is_published, size, received, created_by → users (CASCADE),
                    created_at (rows older than 7 days are dropped when a new upload starts)
quizzes             id, subject_id → subjects (RESTRICT), title, description NULL, cover_image_key NULL,
                    is_published, created_by NULL → users (SET NULL), created_at, updated_at
questions           id, quiz_id → quizzes (CASCADE), position, prompt NULL, image_key NULL,
                    image_alt NULL, answer_text NULL, answer_image_key NULL, answer_image_alt NULL,
                    explanation NULL, explanation_image_key NULL, multi_select,
                    text_format ('plain' | 'markdown', default 'plain'), created_at, updated_at
question_options    id, question_id → questions (CASCADE), position, text NULL, image_key NULL,
                    image_alt NULL, is_correct
category_shares         category_id → categories (CASCADE), user_id → users (CASCADE), granted_by NULL → users,
                    created_at, PK (category_id, user_id)
subject_shares      subject_id → subjects (CASCADE), user_id → users (CASCADE),
                    granted_by NULL → users, created_at, PK (subject_id, user_id)
api_keys            id, user_id → users (CASCADE), name, key_prefix, key_hash UNIQUE (sha-256 hex),
                    scopes ('quizzes:write,reviews:write,videos:write'), expires_at NULL, last_used_at NULL,
                    revoked_at NULL, created_at
```

Migrations: `migrations/postgres/20261221000001_init.sql` and `migrations/mysql/20261221000001_init.sql` (one consolidated, idempotent schema + seed per engine; old incremental migration history is ignored via `ignore_missing`). R2 key formats: `quizzes/{quiz_id}/{uuid}.{ext}`, `images/{uuid}.{ext}` (images uploaded without a quiz),
`reviews/{subject_id}/{uuid}.html`.

## API endpoints (current, prefix `/api`)

Auth column: **public**, **M** = manager or admin via session or API key (scope shown), **M-s** = manager
or admin session only, **A-s** = admin session only, **any** = any session or API key.

| Method & path | Auth | Notes |
|---|---|---|
| `GET /health` | public | 503 when the DB is down |
| `GET /categories`, `GET /categories/:slug` | public | categories with `subject_count`; one category with its `subjects` |
| `GET /subjects[?category=slug]` | public | `category_id`, `category_slug`, `category_name`, `has_review`, `review_count`, `quiz_count`, `video_count` |
| `GET /categories/:slug/subjects/:subject` | public | one subject (subject slugs are unique per category) |
| `GET /categories/:slug/subjects/:subject/reviews` | public | published reviews with `url` (`?v=` cache-buster) |
| `GET /categories/:slug/subjects/:subject/quizzes` | public | published, with `question_count`, `available_modes` |
| `GET /categories/:slug/subjects/:subject/videos[?search=&id=&language_id=&offset=&limit=]` | public | published videos, always paged (`Page`, max 20); `id` = one video (direct link) |
| `GET /categories/:slug/subjects/:subject/video-languages` | public | every language with the subject's published video count `[{id, name, video_count}]`, 0 included (the page's language filter) |
| `GET /subjects/:slug[/reviews\|/quizzes]` | public | legacy: only while one category uses the slug, else `422` |
| `GET /quizzes/:id` | public / M | unpublished only for managers |
| `POST /auth/login`, `POST /auth/logout` | public | login is rate-limited |
| `GET /auth/me` | any | adds `auth_method` and `api_key_scopes` |
| `POST /auth/change-password` | session | `{current_password, new_password}`; signs out other sessions |
| `GET/POST /admin/quizzes`, `GET/PUT/DELETE /admin/quizzes/:id` | M `quizzes:write` | |
| `PATCH /admin/quizzes/:id/publish` | M `quizzes:write` | |
| `POST /admin/quizzes/:id/questions`, `PUT/DELETE …/questions/:qid`, `PUT …/questions/reorder` | M `quizzes:write` | |
| `POST /admin/quizzes/import` | M `quizzes:write` | one transaction |
| `POST /admin/uploads/image`, `DELETE /admin/uploads/image/*key` | M `quizzes:write` or `reviews:write` | |
| `GET/POST /admin/reviews`, `GET/PUT/DELETE /admin/reviews/:id` | M `reviews:write` | multipart `.html`; delete owner-only |
| `GET /admin/video-languages` | M `videos:write` | all languages `[{id, name, video_count}]` |
| `POST /admin/video-languages` | M session only | `{name}` (≤ 50, unique ignoring case → `409`) → `201`; API keys get `403 api_key_not_allowed` |
| `GET /admin/videos/config` | M `videos:write` | `{ can_upload, chunk_size, max_size_bytes, privacy_status }` |
| `GET/POST /admin/videos`, `GET/PUT/DELETE /admin/videos/:id` | M `videos:write` | POST = link `{subject_id, youtube_url, title?, …}` (oEmbed check); PUT JSON partial; DELETE owner-only, also deletes on YouTube when `uploaded_by_site` (`?keep_on_youtube=true` to skip) |
| `POST /admin/videos/uploads` | M `videos:write` | `{subject_id, title, size, content_type?, …}` → opens a YouTube session, `503 not_configured` without `YOUTUBE_*` |
| `PUT /admin/videos/uploads/:id?offset=n` | M `videos:write` | raw piece (`chunk_size` bytes, last = rest), streamed to YouTube; `409` on a wrong offset; last piece creates the video (`done: true`); non-final pieces keep the response cache |
| `GET/DELETE /admin/videos/uploads/:id` | M `videos:write` | status from YouTube (resume) / cancel; only the uploader's own uploads |
| `GET/POST /admin/categories/:id/shares`, `DELETE …/shares/:user_id` | M-s | view: category owner/admin/recipients; add (`{email}`): category owner or admin; delete: category owner/admin, or yourself to leave |
| `GET/POST /admin/subjects/:id/shares`, `DELETE …/shares/:user_id` | M-s | same rules (managed by the subject's category owner or an admin) |
| `PUT /admin/{categories\|subjects}/:id/shares/all` `{enabled}` | M-s | category owner or admin: share with every manager at once (response = shares list with `shared_with_all`, `category_shared_with_all`) |
| `GET /admin/api-keys/mine`, `POST /admin/api-keys` | M-s | 409 when an active key exists (unless `replace_existing`) |
| `DELETE /admin/api-keys/:id` (also `POST …/:id/revoke`) | M-s own / A-s any | |
| `GET /admin/api-keys[?user_id=]` | A-s | all managers' keys |
| `GET/POST /admin/users`, `PATCH/DELETE /admin/users/:id`, `POST …/:id/reset-password` | A-s | managers only |
| `POST /admin/subjects`, `PUT/DELETE /admin/subjects/:id` | M-s | `category_id` required; create in categories you own or that are shared with you, edit/delete only in categories you own (admins: any) |
| `GET /admin/categories` | M (any scope) | every category with `owner_id`, `owner_name`, `can_manage`, `subjects` |
| `POST /admin/categories`, `PUT/DELETE /admin/categories/:id` | M-s | create: you become owner; edit/delete: owner or admin; delete refused (409) while it has subjects |
| `POST /admin/uploads/cleanup-orphans` | A-s | production only (`400` otherwise); returns `{ scanned, deleted }` |

All editor content endpoints only reach items the caller created, items in their categories, or items in a
category/subject shared with them (admins: all; 404 otherwise), and return `access`
(`owner`/`admin`/`category_owner`/`shared`), `owner_id`, `owner_name` (creator).

Error codes worth knowing: `unauthorized` (401), `forbidden` (403, wrong role), `owner_only` (403),
`api_key_not_allowed` (403), `missing_scope` (403), `conflict` (409), `validation_error` (422),
`too_many_requests` (429), `upstream_error` (502, YouTube refused/failed), `not_configured` (503).

---

## Known limitations and next steps

- Queries are parameterized `&'static str` SQL, not `query!` macros; no `.sqlx/` yet (no DB was
  available while building). Next: convert hot queries and run `cargo sqlx prepare`.
- The database integration tests need `DB_*` filled in and `DB_TEST_NAME` set to an existing database
  (e.g. `gic_review_test`, never the same as `DB_NAME`) the user has all privileges on; without `DB_*` they are skipped.
- Login rate limiting and the response cache are in memory (per process): with several backend
  instances, another instance may serve a cached response for up to `CACHE_TTL_SECONDS` after an edit.
- Login rate limiting: behind a proxy the client IP is the proxy's.
- Cookie auth needs frontend and API on the same site (`SameSite=Strict`). API keys work from anywhere.
- API key timestamps use the PostgreSQL server clock (`NOW()`); the dashboard shows them in the browser's
  local time, so keep the DB server on UTC or the same timezone.
- No per-key rate limit yet; keys are long random secrets, but a busy AI client is only limited by
  the server.
- Serve R2 from its own domain (not the API host).
- With `DB_SSL_REQUIRED=true` the connection is encrypted but the server certificate is not verified
  (managed PostgreSQL services often use self-signed certificates); there is no CA-pinning option yet.
- Import URL downloads check for private IPs before connecting (DNS rebinding could race it).
- `images/` image keys are not moved under `quizzes/{id}/` once the quiz exists.
- Video uploads need an audited YouTube API project, otherwise YouTube makes them private (not
  embeddable); see "Videos: YouTube setup". The daily YouTube quota allows about 6 uploads for
  everyone together.
- Editing a **linked** video's title or description only changes it on this site (it isn't on the
  site's channel). Changing a site-uploaded video's title or description on YouTube Studio is not
  copied back to the site.
- A subject with videos can't be deleted (409) until its videos are deleted or moved, like with
  quizzes and reviews.

---

## Changelog

- 2026-12-21: Backend supports PostgreSQL and MySQL via `DB_TYPE=postgresql|mysql` (default
  `postgresql`); SQL is portable (`?` placeholders translated for PostgreSQL, per-engine
  migrations and app-level query helpers). Consolidated migrations into one idempotent init file
  per engine (`migrations/{postgres,mysql}/20261221000001_init.sql`) so existing production data
  and seeds are kept. Local dev uses local PostgreSQL.
- 2026-12-21: GitHub Actions workflow `.github/workflows/build.yml` builds only the backend on push/PR
to the `build` branch, producing `gic-review-server-linux-amd64` and `gic-review-server-linux-armv7`.
- 2026-11-30: **Video languages.** Each video has a language (`videos.language_id`; existing videos and videos added without one are English). Seeded English and Khmer; managers add more from Dashboard → Videos → *Add language* (session only, not API keys). The public Videos page filters by language (a searchable dropdown of every language with its video count; no sign-in needed) and the dashboard has a searchable Language filter and language picker in the video form. `language_id` on link/upload/update and as a filter on `/admin/videos` and the public list. Migration `20261130000002_video_languages`.
- 2026-11-30: Hide the floating *Continue quiz* button while a video is playing.
- 2026-11-30: Editing the title or description of a video the site uploaded also updates it on YouTube (YouTube first; if it refuses, nothing changes). The edit form says whether the change reaches YouTube.
- 2026-11-30: **Videos.** Subjects get a third activity, Video, next to Interactive Review and Quiz, with any number of videos per subject. Videos are hosted on YouTube and embedded (`youtube-nocookie.com`). Managers upload a file in Dashboard → Videos (the backend uploads it to the site's channel through the YouTube Data API v3, with `YOUTUBE_CLIENT_ID` / `YOUTUBE_CLIENT_SECRET` / `YOUTUBE_REFRESH_TOKEN` / `YOUTUBE_PRIVACY_STATUS`) or paste an existing YouTube link. Uploads are chunked: 4 MiB pieces streamed straight through to YouTube, so a 512 MB server handles files of any size. Deleting a site-uploaded video also deletes it on YouTube. New API key scope `videos:write`, `video_count` on subjects, public `GET …/videos`, admin `/admin/videos…` endpoints, new error codes `upstream_error` (502) and `not_configured` (503). Migration `20261130000001_videos`. New guide `docs/AI-HOW-ADD-VIDEO.md`; YouTube setup in this file.

- 2026-11-25: **Images embedded in interactive reviews are no longer deleted by the orphan cleanup.** Their keys only lived inside the review HTML, so the cleanup saw them as unreferenced. Creating or replacing a review's HTML now scans it for uploaded-image keys (full URLs or bare keys) and records them in the new `review_images` table, which the cleanup and `DELETE /admin/uploads/image` treat as references. Existing reviews are scanned (HTML read from R2) at the start of the next cleanup run, before anything is deleted (`interactive_reviews.images_indexed`). Migration `20261125000002_review_images`. Deleting a review leaves its images to the next cleanup.
- 2026-11-25: **Markdown in questions, per question.** New `text_format` field on each question (`"plain"` default, or `"markdown"`) in the import JSON, the question endpoints and every quiz response; unknown values are rejected (`422`). Migration `20261125000001_question_text_format` (existing questions stay `plain`, so nothing changes for them). Markdown questions render code blocks with syntax highlighting, inline code, lists, tables, quotes and links in QCM, Flashcard and the admin preview; the editor has a Plain/Markdown toggle and the question list marks Markdown questions. AI quiz guide updated.
- 2026-11-19: Orphaned-image cleanup also runs in a background worker: once at startup, then every hour (failures are logged, never fatal). Same rules as the manual button: only unreferenced files older than one hour. A lock ensures the button and the worker never run at the same time.
- 2026-11-23: The startup orphan cleanup runs on its own thread (a blocking-pool thread driven by the main runtime), started only after the listener is bound, so it doesn't compete with the first requests after a cold start. The daily worker is spawned only once that startup run has finished; its first run is 24 hours later.
- 2026-11-20: The automatic cleanup worker runs once at startup and then every 24 hours (was every hour).
- 2026-11-20: Orphan cleanup runs in batches of 50 (one R2 page, one DB lookup for just those keys, then delete) instead of loading every R2 key and every referenced key into memory. New migration indexes all image key columns; the endpoint no longer returns `deleted_keys` (deleted keys are logged instead).
- 2026-11-20: The automatic cleanup worker only runs when `APP_ENV=production`, so a local dev server (local DB, shared bucket) never deletes images that production still uses. The manual admin button is also production only: the backend refuses it with `400` outside production, and the dashboard disables it in a dev build.
- 2026-11-19: `prompt.md` frozen as the original build brief; only this file is kept up to date
  (no more syncing the Features list into `prompt.md`).
- 2026-11-19: **Share with all managers.** Category owners and admins can share a category or a subject with every
  manager at once (switch in the Share dialog; `PUT /admin/{categories|subjects}/:id/shares/all`). Same rights as an
  email share; recipients can't leave it. Migration `20261119000002_share_with_all_managers`.
- 2026-11-19: **Vuetify 4 UI.** All buttons, forms, inputs, selects, switches, dialogs, menus, alerts, chips,
  progress bars and toasts (`v-snackbar-queue`) are Vuetify components; icons are Material Design Icons
  (`@mdi/font`, `mdi-*` names, `AppIcon.vue` removed). CSS layer order in `main.css` keeps Tailwind utilities
  above Vuetify's layers. AOS (`data-aos`, init in `main.ts`, off for reduced motion) and animate.css
  (`animate__*` page/alert/result entrances). Login shows specific messages: wrong email/password (error),
  too many attempts (warning), server/network errors, empty fields and Caps Lock (warning), "sign in to
  continue" (info) and a welcome toast (success). Toasts take an optional title.
- 2026-11-19: **Years renamed to categories** everywhere (UI, API, database). Endpoints `/categories`, `/admin/categories`, `?category=`; fields `category_id`, `category_slug`, `category_name`; access value `category_owner`; error `not_your_category`; route `/categories/:categorySlug`. Migration `20261119000001_rename_years_to_categories`.
- 2026-11-18: Configurable local quiz-result cap (`VITE_MAX_SAVED_RESULTS`, default 1,000,000) with oldest-first eviction.
- 2026-11-18: QCM and Flashcard progress: resume one unfinished client-side attempt, confirm before replacing it, retain completed results, and show saved results with a redo action.
- 2026-11-18: Interactive review progress: save each review's scroll position in browser storage and restore it through the sandbox-safe iframe message protocol; updated the starter HTML and AI review guide.
- 2026-11-18: Response cache (moka) for anonymous public reads, sized by `CACHE_MAX_MB` / `CACHE_TTL_SECONDS`;
  cleared on every successful editor write; `Cache-Control: no-cache` so browsers never keep old data.
- 2026-11-18: Admin from `.env` synced on every start: a changed `ADMIN_PASSWORD` is applied (sessions
  signed out), an unchanged one keeps dashboard password changes; a new `ADMIN_EMAIL` creates that admin.
- 2026-11-18: My account page with password change (current password required, rate-limited);
  `users.session_version` + JWT `sv` claim so password changes/resets sign out other sessions.
- 2026-11-18: Default font Plus Jakarta Sans, self-hosted with `vite-plugin-webfont-dl`.
- 2026-11-18: Link previews (Open Graph/Twitter tags, `og-image.png`), full icon set (`favicon.ico`, PNGs,
  `apple-touch-icon.png`, `site.webmanifest`) and `VITE_SITE_URL`; fixed Vite's native-config-loader warning.
- 2026-11-18: AI quiz guide: "How to create a new quiz" box; `POST /admin/quizzes` (create an empty quiz)
  added to the endpoint list as #17 (it was missing). Both creation paths verified with an API key.
- 2026-11-18: Sharing moved to categories and subjects (`category_shares`, `subject_shares`, Share buttons on the
  Categories/Subjects pages); per-item quiz/review sharing **removed** (tables dropped). Access values now
  `owner`/`admin`/`category_owner`/`shared`; `share_count` removed. Category owners get full rights on content in their categories.
- 2026-11-18: Categories belong to their creator; managers create categories and subjects in the dashboard (never via
  API keys) and can only add content to subjects of their own categories (`403 not_your_category`). New
  `GET /admin/categories` (works with API keys) shows `can_manage`. Migration `0006_year_owners`.
- 2026-11-18: Admins get every manager permission back: content creation, own API key, and owner
  rights on all content (`access: "admin"`). Extractors renamed `RequireEditor*` / `MaybeEditor`.
- 2026-11-18: Categories: students pick a category (I3, I4, custom names) before a subject. `categories` table,
  `subjects.category_id`, default category "General", public `/categories` endpoints, admin Categories page, category in the
  subject form. Bad JSON bodies now return the standard JSON error.
- 2026-11-18: MySQL TLS switched from rustls to OpenSSL (native-tls): the cloud MySQL's X.509 v1
  certificate failed with `UnsupportedCertVersion`. Dockerfile installs libssl. All tests pass on the cloud DB.
- 2026-11-18: External AI guides restructured around a numbered endpoint list and a step-by-step recipe;
  all 25 documented calls verified against the live API.
- 2026-11-18: Content ownership and sharing between managers by email (`quiz_shares`, `review_shares`,
  share endpoints, Share dialog, owner-only delete, handover on manager deletion).
- 2026-11-18: `AI-HOW-ADD-QUIZ.md` and `AI-HOW-ADD-INTERACTIVE-REVIEW.md` rewritten as self-contained
  external API guides for AI clients; quiz-mode developer guide moved to `DEV-ADD-QUIZ-MODE.md`.
- 2026-11-18: Footer credit "Made by: @GoodDay360" → https://github.com/GoodDay360.
- 2026-11-18: Added `backend/Dockerfile` + `.dockerignore`; the server uses `PORT` when the platform sets it.
- 2026-11-18: Initial build. Scaffold, Catppuccin theme system, MySQL schema + HCI seed + admin
  bootstrap, public browsing, QCM and Flashcard players with the mode registry, staff area (quiz CRUD,
  image uploads to R2, preview, bulk import), admin features, interactive reviews, docs.
- 2026-11-18: Manager API keys (one per manager, scopes, expiry, regenerate, revoke) with Bearer
  authentication for quiz and review endpoints; admin API key overview.
- 2026-11-18: Roles changed: admins now only manage manager accounts, API keys, subjects and orphan
  cleanup; quizzes, reviews and uploads are manager-only.
- 2026-11-18: Frontend switched to Bun (`bun.lock`, `packageManager`), per the updated build brief.
- 2026-11-18: Database tests use a single database named by `DB_TEST_NAME` (`gic_review_test`); all 7 pass against MySQL 8.4
- 2026-11-18: Database tests use a single `gic_review_test` database (wiped per test, run serially)
  instead of creating `gic_test_*` databases; only one extra grant is needed.
- 2026-11-18: Added `DB_SSL_REQUIRED` (true/false, default true) to require SSL for the MySQL connection.
- 2026-11-18: Removed `DATABASE_URL`; added `cargo run -- migrate`; database tests create their own
  temporary database from `DB_*` instead of using `#[sqlx::test]`.
- 2026-11-18: AI-SPEC restructured to the "Keep features in sync" rules (Features checklist only is
  shared with `prompt.md`).
