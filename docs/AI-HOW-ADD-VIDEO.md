# GIC Review API: how to add a video

**For:** an AI assistant (or script) that adds videos to GIC Review **through the REST API
only**. You have no access to the source code and don't need it.
Typical job: *"Upload these lecture recordings to the HCI subject"* or *"Add this YouTube video
to the Networks subject"*.

Videos are hosted on **YouTube** and shown in an embedded player on the subject's **Videos**
page. A subject can have many videos. You add one in either of two ways:

| Way | When | Needs |
|---|---|---|
| **A. Upload a file** | you have the video file (mp4, mov, webm, …) | the server's YouTube upload to be set up (`can_upload: true`, see #3) |
| **B. Link a YouTube video** | the video is already on YouTube | a **public** or **unlisted** video that allows embedding |

Everything you need is in this file. (Quizzes: `AI-HOW-ADD-QUIZ.md`. Interactive reviews:
`AI-HOW-ADD-INTERACTIVE-REVIEW.md`.)

---

## 1. Quick start

You need two values from the human:

| Value | Example | Notes |
|---|---|---|
| `BASE` (API base URL) | `https://api.example.com/api` | Every endpoint below is `BASE` + path. |
| `KEY` (API key) | `gic_3f9a…` (68 chars) | Made by a manager or admin in **Dashboard → API key**, permission **`videos:write`**. Secret: never show it or put it in a title or description. |

Every request that needs the key sends this header:

```
Authorization: Bearer KEY
```

Test it:

```bash
curl -H "Authorization: Bearer $KEY" $BASE/auth/me
# 200 → { "role": "manager", "auth_method": "api_key", "api_key_scopes": ["videos:write"], … }
```

`401` → the key is wrong, expired or revoked. `403 missing_scope` → the key lacks
`videos:write`. In both cases stop and ask the human for a new key.

The server may sleep when idle: the first request can take up to a minute. If it times out,
try again.

---

## 2. Endpoint list (everything you may call)

Full URL = `BASE` + path. `{id}` = a video id, `{upload_id}` = an upload id.

| # | Method | Path | Key? | Use it to… |
|---|---|---|---|---|
| 1 | `GET` | `/auth/me` | yes | check the key works and has `videos:write` |
| 2 | `GET` | `/admin/categories` | yes | **list categories and subjects with `can_add_content`** (where you may add videos) |
| 3 | `GET` | `/admin/videos/config` | yes | check whether file uploads work (`can_upload`) and get `chunk_size` |
| 4 | `GET` | `/admin/videos?subject_id={n}` | yes | list videos you can manage (avoid duplicates, find ids) |
| 5 | `POST` | `/admin/videos` | yes | **B: add an existing YouTube video by its link** |
| 6 | `POST` | `/admin/videos/uploads` | yes | **A: start a file upload** → `upload_id` |
| 7 | `PUT` | `/admin/videos/uploads/{upload_id}?offset={n}` | yes | A: send one piece of the file |
| 8 | `GET` | `/admin/videos/uploads/{upload_id}` | yes | A: ask where the upload stands (resume after an error) |
| 9 | `DELETE` | `/admin/videos/uploads/{upload_id}` | yes | A: cancel an unfinished upload |
| 10 | `GET` | `/admin/videos/{id}` | yes | read one video |
| 11 | `PUT` | `/admin/videos/{id}` | yes | change title, description, subject, order, published |
| 12 | `DELETE` | `/admin/videos/{id}` | yes | delete a video (owner only; **ask the human first**) |
| 13 | `GET` | `/categories/{category_slug}/subjects/{subject_slug}/videos` | no | see what students see (published videos only) |
| 14 | `GET` | `/admin/video-languages` | yes | list the languages a video can be in (`language_id`) |

**A file upload needs #1, #2, #3, #6 and #7 (and #8 if a piece fails). A link needs #1, #2 and #5.**

Don't call anything else under `/admin/…` (users, subjects, API keys, sharing). Those are for
humans in the dashboard and refuse API keys (`403 api_key_not_allowed`). You can't create
categories or subjects either: a human does that in the dashboard. If what you need is missing,
ask.

**What your key can reach:** it acts as the person who made it. You see and edit videos in
**their categories** and in **categories or subjects shared with them** (plus anything they
created); others return `404`. Items you reach through a share (`"access": "shared"`) can be
edited and published but not deleted (`403 owner_only`). An **admin's** key reaches everything.

---

## 3. Recipe A: upload a video file

The file goes up in pieces. The server passes each piece straight on to YouTube, so files of
any size YouTube accepts (up to 256 GB) work.

**Step 1. Check the key** (#1). Expect `"videos:write"` in `"api_key_scopes"`.

**Step 2. Find a subject you may add to** (#2): pick a subject with `"can_add_content": true`
and note its numeric `id`.

```bash
curl -H "Authorization: Bearer $KEY" $BASE/admin/categories
# [ { "id": 3, "name": "I4", "slug": "i4", "can_add_content": true,
#     "subjects": [ { "id": 7, "slug": "hci-i4", "name": "Human Computer Interaction",
#                     "can_add_content": true, … } ] } ]
```

**Step 3. Check uploads are available** (#3)

```bash
curl -H "Authorization: Bearer $KEY" $BASE/admin/videos/config
# { "can_upload": true, "chunk_size": 4194304, "max_size_bytes": 274877906944,
#   "privacy_status": "unlisted" }
```

`"can_upload": false` → the server has no YouTube upload set up. Tell the human, and offer to
add the video by its YouTube link instead (recipe B) once they have put it on YouTube.

**Step 4. Avoid duplicates** (#4): list the subject's videos; if one with the same title already
exists, ask the human before adding another.

**Step 5. Start the upload** (#6) with the exact file size in bytes:

```bash
curl -X POST -H "Authorization: Bearer $KEY" -H 'Content-Type: application/json' \
  $BASE/admin/videos/uploads -d '{
    "subject_id": 7,
    "title": "Lecture 3: Usability heuristics",
    "description": "Nielsen’s 10 heuristics with examples.",
    "language_id": 1,
    "sort_order": 3,
    "is_published": false,
    "size": 734003200,
    "content_type": "video/mp4"
  }'
# 201 → { "upload_id": "5c1e…", "size": 734003200, "received": 0, "chunk_size": 4194304,
#         "done": false, "video": null }
```

**Step 6. Send the pieces** (#7), in order. Each piece is the raw bytes
`offset … offset + chunk_size - 1` of the file, sent with `?offset=<offset>`. Every piece is
exactly `chunk_size` bytes except the last, which is the rest of the file. After each piece,
continue from the `received` value in the answer. The answer to the last piece has
`"done": true` and the new `video`.

Python (standard library only):

```python
import json, os, time, urllib.request, urllib.error

BASE, KEY = "https://api.example.com/api", "gic_…"
PATH = "lecture3.mp4"
HEADERS = {"Authorization": f"Bearer {KEY}", "Accept": "application/json"}

def call(method, path, body=None, raw=None):
    data, headers = None, dict(HEADERS)
    if body is not None:
        data, headers["Content-Type"] = json.dumps(body).encode(), "application/json"
    if raw is not None:
        data, headers["Content-Type"] = raw, "application/octet-stream"
    req = urllib.request.Request(BASE + path, data=data, method=method, headers=headers)
    with urllib.request.urlopen(req, timeout=300) as res:
        return json.loads(res.read() or b"null")

size = os.path.getsize(PATH)
state = call("POST", "/admin/videos/uploads", {
    "subject_id": 7, "title": "Lecture 3: Usability heuristics",
    "description": None, "sort_order": 3, "is_published": False,
    "size": size, "content_type": "video/mp4",
})
upload = state["upload_id"]
failures = 0
with open(PATH, "rb") as f:
    while not state["done"]:
        f.seek(state["received"])
        piece = f.read(state["chunk_size"])
        try:
            state = call("PUT", f"/admin/videos/uploads/{upload}?offset={state['received']}", raw=piece)
            failures = 0
            print(f"{state['received'] / size:.0%}")
        except (urllib.error.URLError, TimeoutError) as e:
            code = getattr(e, "code", 0)
            if code and code < 500 and code not in (408, 409):
                raise  # a real error: read its message (section 6)
            failures += 1
            if failures > 6:
                raise
            time.sleep(min(30, 2 ** failures))
            state = call("GET", f"/admin/videos/uploads/{upload}")  # where YouTube got to
print("video id:", state["video"]["id"])
```

With `curl`, send one piece like this (`dd` cuts piece number `N` out of the file):

```bash
CHUNK=4194304; N=0; OFFSET=$((N * CHUNK))
dd if=lecture3.mp4 bs=$CHUNK skip=$N count=1 status=none > piece.bin
curl -X PUT -H "Authorization: Bearer $KEY" -H 'Content-Type: application/octet-stream' \
  --data-binary @piece.bin "$BASE/admin/videos/uploads/$UPLOAD_ID?offset=$OFFSET"
# 200 → { "received": 4194304, "done": false, … }   (repeat with N=1, 2, … until "done": true)
```

**If a piece fails** (network error, timeout, `5xx`, `502 upstream_error`, or
`409` "offset does not match"): wait a few seconds, call #8 and continue from its `received`.
Do not restart from zero. #8 may also answer `"done": true` with the video if the last piece
did arrive.

**Step 7. Tell the human** the video id and title. YouTube needs a few minutes to process a
new upload; until then the player says the video is being processed. That's normal.

---

## 4. Recipe B: add an existing YouTube video

Steps 1, 2 and 4 as above, then #5:

```bash
curl -X POST -H "Authorization: Bearer $KEY" -H 'Content-Type: application/json' \
  $BASE/admin/videos -d '{
    "subject_id": 7,
    "youtube_url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
    "title": "Lecture 3: Usability heuristics",
    "description": "Nielsen’s 10 heuristics with examples.",
    "sort_order": 3,
    "is_published": false
  }'
# 201 → { "id": 12, "youtube_id": "dQw4w9WgXcQ", "embed_url": "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ",
#         "uploaded_by_site": false, "is_published": false, … }
```

- `youtube_url` accepts any YouTube video link (`watch?v=`, `youtu.be/`, `/embed/`, `/shorts/`,
  `/live/`) or the bare 11-character id.
- `title` is optional: without it, the video's YouTube title is used.
- The server checks the video exists and allows embedding. `422` with "turned off embedding" or
  "no public or unlisted video" → the video can't be shown; tell the human.
- Deleting a linked video later only removes it from GIC Review; it stays on YouTube.

---

## 5. Endpoint details

### #3 `GET /admin/videos/config`
`{ can_upload, chunk_size, max_size_bytes, privacy_status }`. `privacy_status` is how uploaded
files appear on YouTube (`unlisted` = only people with the link, `public`).

### #4 `GET /admin/videos?subject_id={n}`
Plain array of video objects. Add `search`, `language_id`, `offset`, `limit` (max 20) for one
page `{ "items": [...], "has_more": bool }`.

### #5 `POST /admin/videos` (JSON)
`subject_id` (required), `youtube_url` (required), `title` (≤ 200, optional), `description`
(≤ 5000, optional), `language_id` (the language spoken in the video, from #14; default `1` =
English), `sort_order` (default `0`, lower comes first), `is_published` (default `false`).
→ `201` video object.

### #6 `POST /admin/videos/uploads` (JSON)
`subject_id`, `title` (≤ 200) and `size` (bytes, ≥ 1) are required; `description`,
`language_id`, `sort_order`, `is_published` as in #5; `content_type` (default `video/*`, must be a `video/…`
type). The title and description are also used on YouTube. → `201` upload state:
`{ upload_id, size, received, chunk_size, done, video }`. `503 not_configured` → uploads are
not set up (use recipe B).

### #7 `PUT /admin/videos/uploads/{upload_id}?offset={n}` (raw bytes)
Body: the bytes of one piece, `Content-Type: application/octet-stream`, with a
`Content-Length` (curl and most HTTP libraries add it). `offset` must equal the upload's
`received`. → `200` upload state; on the last piece `"done": true` and `video` set.
Only the key's owner can continue their upload.

### #8 `GET /admin/videos/uploads/{upload_id}`
Asks YouTube how much it has and returns the upload state (finishes the upload if YouTube has
everything). `404` → no such unfinished upload (it finished, was cancelled, or expired after a
week).

### #9 `DELETE /admin/videos/uploads/{upload_id}`
Cancels an unfinished upload. → `204`.

### #11 `PUT /admin/videos/{id}` (JSON)
Any of `subject_id`, `title`, `description` (`""` clears it), `language_id`, `sort_order`,
`is_published`.
Only the given fields change. For a video the site uploaded (`"uploaded_by_site": true`), a new
`title` or `description` is also saved on YouTube; if YouTube refuses (`502 upstream_error`),
nothing changes. A linked video changes on GIC Review only.

### #12 `DELETE /admin/videos/{id}`
Owner only (`403 owner_only` for shared items). A video the site uploaded is **also deleted on
YouTube**; add `?keep_on_youtube=true` to only remove it from GIC Review. Always ask the human
before deleting.

### #14 `GET /admin/video-languages`
`[{ "id": 1, "name": "English", "video_count": 12 }, { "id": 2, "name": "Khmer", … }]`. Pick
the `language_id` the video is spoken in; if you can't tell, ask the human (English is the
default). You **can't add a language** with an API key: if the one you need is missing, ask the
human to add it in **Dashboard → Videos → Add language**.

### The video object (returned by #4, #5, #7, #8, #10, #11)

```json
{
  "id": 12,
  "subject_id": 7,
  "title": "Lecture 3: Usability heuristics",
  "description": "Nielsen’s 10 heuristics with examples.",
  "language_id": 1,
  "language_name": "English",
  "youtube_id": "dQw4w9WgXcQ",
  "embed_url": "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ",
  "watch_url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
  "thumbnail_url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg",
  "uploaded_by_site": true,
  "sort_order": 3,
  "is_published": false,
  "created_by_name": "Jane",
  "created_at": "2026-11-30T10:00:00",
  "updated_at": "2026-11-30T10:00:00",
  "access": "owner",
  "owner_id": 4,
  "owner_name": "Jane"
}
```

---

## 6. Errors

Every error is JSON: `{ "error": { "code": "...", "message": "..." } }`. Read `message`: it
says what to fix.

| Status | Code | Meaning / what to do |
|---|---|---|
| 401 | `unauthorized` | key wrong, expired or revoked → ask for a new key |
| 403 | `missing_scope` | key lacks `videos:write` → ask for a key with it |
| 403 | `not_your_category` | you can't add to that subject; the message lists where you can |
| 403 | `owner_only` | shared item: you can edit it but not delete it |
| 404 | `not_found` | no such video/upload, or you can't reach it |
| 409 | `conflict` | wrong `offset` → call #8 and continue from `received`; or the upload session expired → start again (#6) |
| 415 | `unsupported_media_type` | `content_type` isn't a video type |
| 422 | `validation_error` | a field is wrong (title missing or too long, bad link, piece size, …) |
| 502 | `upstream_error` | YouTube refused or failed. If the message says the **daily upload quota** is used up, stop and tell the human (it resets the next day). Otherwise retry the piece after #8 |
| 503 | `not_configured` | file uploads are not set up on this server → use recipe B |

---

## 7. Final checklist

- [ ] The key has `videos:write`, and the subject has `"can_add_content": true`.
- [ ] No video with the same title already exists in the subject (or the human said it's fine).
- [ ] Each video has the right `language_id` (#14), or the human agreed to English.
- [ ] Titles are clear (e.g. "Lecture 3: Usability heuristics"), at most 200 characters.
- [ ] Uploads: every piece except the last is exactly `chunk_size` bytes; after an error you
      resumed from #8's `received`, not from zero.
- [ ] Videos stay unpublished (`"is_published": false`) unless the human said to publish.
- [ ] You told the human the video ids and titles, and that YouTube may need a few minutes to
      process new uploads.
