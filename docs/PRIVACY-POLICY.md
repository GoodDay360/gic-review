# Privacy Policy

**GIC Review** · Last updated: 30 November 2026

GIC Review is a free exam-review website. Students browse subjects, read interactive reviews,
watch lesson videos and practise with quizzes. Staff (managers and admins) create that content in
a dashboard. This policy explains what data the site uses and why.

## 1. Students and visitors

You can use the public site **without an account**. We don't ask for your name or email, and we
don't use analytics, advertising or tracking cookies.

Stored **only in your own browser** (`localStorage`), never sent to our server:

- your theme and accent color;
- quiz progress and results, and where you stopped reading an interactive review.

You can delete this at any time by clearing the site's data in your browser.

Our server (like every web server) receives technical request data such as your IP address and
browser type. It is used only to deliver pages, to protect the login from abuse (rate limiting) and
in short-lived server logs.

## 2. Staff accounts (managers and admins)

Staff accounts are created by an admin; there is no public sign-up. For each account we store:

- **email address** and **display name** (the name is shown as "Created by …" on content);
- the **password**, only as a one-way Argon2id hash;
- a **session cookie** (httpOnly) that keeps you logged in; it is required for the dashboard;
- **API keys** you create, only as a SHA-256 hash, with their name, permissions, expiry and
  last-used time;
- the **content you create** (quizzes, questions, images, interactive reviews, videos) and who
  shared categories or subjects with whom.

## 3. YouTube (videos)

Videos on GIC Review are hosted on **YouTube**. GIC Review uses the **YouTube API Services**:

- **Uploading and deleting videos.** When a manager uploads a video in the dashboard, our server
  sends it to **the site's own YouTube channel** with the YouTube Data API, updates its title and
  description there when the manager edits them, and deletes it there when the manager deletes it
  on GIC Review. The site is authorised (OAuth) for that one channel
  only, by its operator. **We never ask students or staff to sign in with Google, and we never
  access anyone else's YouTube or Google account.**
- **Data we keep from YouTube:** the video's id, its embed link and the title and description
  entered on GIC Review. The access token for the site's channel is kept in the server's memory
  only and never shown to users. For videos added by link, we read the public title once through
  YouTube's oEmbed service.
- **Watching videos.** Videos play in an embedded YouTube player (`youtube-nocookie.com`). When
  you play one, YouTube (Google) may collect data and set cookies under its own policies.

By watching or uploading videos on GIC Review you are also bound by the
[YouTube Terms of Service](https://www.youtube.com/t/terms), and Google's handling of data is
described in the [Google Privacy Policy](https://policies.google.com/privacy).

The site's operator can revoke GIC Review's access to the YouTube channel at any time in the
[Google security settings](https://myaccount.google.com/permissions).

## 4. Service providers

We use these services to run the site. They process data only to provide their service:

| Provider | Used for |
|---|---|
| Google / YouTube | hosting and playing videos (YouTube API Services) |
| Cloudflare (R2) | storing and serving images and interactive review pages |
| Our hosting providers (e.g. Render, a managed PostgreSQL host) | running the website, the API and the database |

We don't sell, rent or share personal data with anyone else, and we don't use it for advertising.

## 5. Retention and deletion

- Browser data (section 1) stays until you clear it.
- Staff accounts and their data are kept while the account exists. An admin can delete an account;
  your content then stays on the site (shown without your name) unless it is deleted too.
- API keys stop working when revoked or expired; their records stay for the admin's overview.
- Deleting a video on GIC Review that the site uploaded also deletes it from YouTube.
- Unfinished video uploads are discarded after 7 days.

To ask for your data or for its deletion, contact us (section 7).

## 6. Security

Passwords and API keys are stored only as hashes, connections are encrypted (HTTPS), and the
dashboard checks permissions on every request. No system is perfectly secure, but we work to
protect the data we hold.

## 7. Contact and changes

Questions or requests: open an issue at
[github.com/GoodDay360/gic-review](https://github.com/GoodDay360/gic-review/issues) or contact
the maintainer, [@GoodDay360](https://github.com/GoodDay360).

We may update this policy; the date at the top shows the latest version. See also the
[Terms of Service](TERMS-OF-SERVICE.md).
