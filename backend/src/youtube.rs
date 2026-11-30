//! YouTube Data API v3: upload and delete videos on the site's channel, and recognise
//! YouTube links.
//!
//! Uploads use YouTube's resumable protocol, chunk by chunk: the backend opens an upload
//! session, then the browser sends the file in `CHUNK_SIZE` pieces and the backend streams
//! each piece straight through to the session. Nothing is buffered in memory or written to
//! disk, so a video of any size YouTube accepts goes through a small server. After a
//! failed piece the client asks for the session's offset and resumes from there.
//!
//! Access tokens come from the OAuth refresh token in `backend/.env` and are cached until
//! shortly before they expire.

use std::time::{Duration, Instant};

use reqwest::{StatusCode, header};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::Mutex;

use crate::{
    config::{Config, YouTubeCredentials},
    error::{AppError, AppResult},
};

const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const UPLOAD_URL: &str = "https://www.googleapis.com/upload/youtube/v3/videos";
const VIDEOS_URL: &str = "https://www.googleapis.com/youtube/v3/videos";
const OEMBED_URL: &str = "https://www.youtube.com/oembed";
/// YouTube's "Education" category.
const EDUCATION_CATEGORY: &str = "27";
/// Size of each piece the client sends (except the last). YouTube requires a multiple of
/// 256 KiB. Small enough that one piece finishes well within the request timeout on a slow
/// connection.
pub const CHUNK_SIZE: u64 = 16 * 256 * 1024;
/// YouTube's maximum file size (256 GB).
pub const MAX_VIDEO_BYTES: u64 = 256 * 1024 * 1024 * 1024;

pub struct YouTube {
    credentials: Option<YouTubeCredentials>,
    privacy_status: String,
    http: reqwest::Client,
    /// (access token, when it stops being usable)
    token: Mutex<Option<(String, Instant)>>,
}

/// Result of sending a piece of the file, or of asking YouTube how much it has.
pub enum Progress {
    Done(String),
    /// YouTube has bytes `0..next`; continue from `next`.
    Incomplete(u64),
}

impl YouTube {
    pub fn new(config: &Config) -> Self {
        Self {
            credentials: config.youtube.clone(),
            privacy_status: config.youtube_privacy_status.clone(),
            // No overall timeout: a large upload can take a long time.
            http: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(15))
                .build()
                .expect("reqwest client builds"),
            token: Mutex::new(None),
        }
    }

    /// True when the YouTube credentials are set (uploading is possible).
    pub fn can_upload(&self) -> bool {
        self.credentials.is_some()
    }

    fn credentials(&self) -> AppResult<&YouTubeCredentials> {
        self.credentials.as_ref().ok_or_else(|| {
            AppError::ServiceUnavailable(
                "video uploads are not set up on this server (YOUTUBE_* in backend/.env); \
                 add the video by its YouTube link instead"
                    .into(),
            )
        })
    }

    async fn access_token(&self) -> AppResult<String> {
        let mut cached = self.token.lock().await;
        if let Some((token, until)) = cached.as_ref()
            && Instant::now() < *until
        {
            return Ok(token.clone());
        }
        let creds = self.credentials()?;
        let res = self
            .http
            .post(TOKEN_URL)
            .timeout(Duration::from_secs(30))
            .form(&[
                ("client_id", creds.client_id.as_str()),
                ("client_secret", creds.client_secret.as_str()),
                ("refresh_token", creds.refresh_token.as_str()),
                ("grant_type", "refresh_token"),
            ])
            .send()
            .await
            .map_err(|e| upstream(format!("could not reach Google sign-in: {e}")))?;
        if !res.status().is_success() {
            let status = res.status();
            let body = res.text().await.unwrap_or_default();
            tracing::error!(%status, body, "YouTube token refresh failed");
            return Err(upstream(
                "YouTube sign-in failed: the refresh token was rejected (expired or revoked). \
                 Create a new YOUTUBE_REFRESH_TOKEN (see docs/AI-SPEC.md, Videos)"
                    .into(),
            ));
        }
        #[derive(Deserialize)]
        struct Token {
            access_token: String,
            expires_in: u64,
        }
        let token: Token = res
            .json()
            .await
            .map_err(|e| upstream(format!("unexpected Google sign-in response: {e}")))?;
        let until = Instant::now() + Duration::from_secs(token.expires_in.saturating_sub(120));
        *cached = Some((token.access_token.clone(), until));
        Ok(token.access_token)
    }

    /// Open a resumable upload session for a `size`-byte file; returns the session URL.
    /// The URL itself authorises the upload, so keep it private.
    pub async fn start_upload(
        &self,
        size: u64,
        content_type: &str,
        title: &str,
        description: &str,
    ) -> AppResult<String> {
        let token = self.access_token().await?;
        let metadata = json!({
            "snippet": {
                "title": youtube_title(title),
                "description": youtube_description(description),
                "categoryId": EDUCATION_CATEGORY,
            },
            "status": {
                "privacyStatus": self.privacy_status,
                "embeddable": true,
                "selfDeclaredMadeForKids": false,
            },
        });
        let res = self
            .http
            .post(UPLOAD_URL)
            .timeout(Duration::from_secs(60))
            .query(&[("uploadType", "resumable"), ("part", "snippet,status")])
            .bearer_auth(&token)
            .header("X-Upload-Content-Length", size.to_string())
            .header("X-Upload-Content-Type", content_type)
            .json(&metadata)
            .send()
            .await
            .map_err(|e| upstream(format!("could not reach YouTube: {e}")))?;
        if !res.status().is_success() {
            return Err(api_error(res).await);
        }
        res.headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| upstream("YouTube did not return an upload session".into()))
    }

    /// Stream bytes `offset..offset + len` of the file (out of `size`) to the session.
    /// `body` is passed through as it arrives; nothing is buffered.
    pub async fn send_chunk(
        &self,
        session: &str,
        offset: u64,
        len: u64,
        size: u64,
        body: reqwest::Body,
    ) -> AppResult<Progress> {
        let res = self
            .http
            .put(session)
            .header(header::CONTENT_LENGTH, len)
            .header(
                header::CONTENT_RANGE,
                format!("bytes {offset}-{}/{size}", offset + len - 1),
            )
            .body(body)
            .send()
            .await
            .map_err(|e| upstream(format!("sending to YouTube failed: {e}")))?;
        progress_of(res).await
    }

    /// Ask YouTube how many bytes of the session it has (to resume after a failure).
    pub async fn upload_status(&self, session: &str, size: u64) -> AppResult<Progress> {
        let res = self
            .http
            .put(session)
            .timeout(Duration::from_secs(30))
            .header(header::CONTENT_LENGTH, 0)
            .header(header::CONTENT_RANGE, format!("bytes */{size}"))
            .send()
            .await
            .map_err(|e| upstream(format!("could not reach YouTube: {e}")))?;
        progress_of(res).await
    }

    /// Abandon an upload session (best effort; YouTube also expires sessions after a week).
    pub async fn cancel_upload(&self, session: &str) {
        let res = self
            .http
            .delete(session)
            .timeout(Duration::from_secs(15))
            .send()
            .await;
        if let Err(e) = res {
            tracing::warn!(error = %e, "cancelling a YouTube upload session failed");
        }
    }

    /// Change the title and description of a video on the channel. Reads the current
    /// snippet first so its category, tags and language stay as they are. Returns `false`
    /// when the video no longer exists on YouTube.
    pub async fn update_details(
        &self,
        youtube_id: &str,
        title: &str,
        description: &str,
    ) -> AppResult<bool> {
        let token = self.access_token().await?;
        let res = self
            .http
            .get(VIDEOS_URL)
            .timeout(Duration::from_secs(30))
            .query(&[("part", "snippet"), ("id", youtube_id)])
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| upstream(format!("could not reach YouTube: {e}")))?;
        if !res.status().is_success() {
            return Err(api_error(res).await);
        }
        let list: serde_json::Value = res
            .json()
            .await
            .map_err(|e| upstream(format!("unexpected YouTube response: {e}")))?;
        let Some(current) = list["items"].get(0).map(|item| &item["snippet"]) else {
            return Ok(false);
        };
        // Only writable snippet fields; anything left out of an update is cleared by YouTube.
        let mut snippet = json!({
            "title": youtube_title(title),
            "description": youtube_description(description),
            "categoryId": current["categoryId"].as_str().unwrap_or(EDUCATION_CATEGORY),
        });
        for field in ["tags", "defaultLanguage"] {
            if !current[field].is_null() {
                snippet[field] = current[field].clone();
            }
        }
        let res = self
            .http
            .put(VIDEOS_URL)
            .timeout(Duration::from_secs(30))
            .query(&[("part", "snippet")])
            .bearer_auth(&token)
            .json(&json!({ "id": youtube_id, "snippet": snippet }))
            .send()
            .await
            .map_err(|e| upstream(format!("could not reach YouTube: {e}")))?;
        match res.status() {
            s if s.is_success() => Ok(true),
            StatusCode::NOT_FOUND => Ok(false),
            _ => Err(api_error(res).await),
        }
    }

    /// Delete a video from the channel. A video that is already gone counts as deleted.
    pub async fn delete(&self, youtube_id: &str) -> AppResult<()> {
        let token = self.access_token().await?;
        let res = self
            .http
            .delete(VIDEOS_URL)
            .timeout(Duration::from_secs(30))
            .query(&[("id", youtube_id)])
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| upstream(format!("could not reach YouTube: {e}")))?;
        match res.status() {
            s if s.is_success() || s == StatusCode::NOT_FOUND => Ok(()),
            _ => Err(api_error(res).await),
        }
    }
}

/// Look up a public/unlisted video through oEmbed (no API key needed). Returns its title,
/// or a validation error when the video doesn't exist, is private, or can't be embedded.
pub async fn oembed_title(youtube_id: &str) -> AppResult<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| AppError::Internal(e.into()))?;
    let res = client
        .get(OEMBED_URL)
        .query(&[("url", watch_url(youtube_id).as_str()), ("format", "json")])
        .send()
        .await
        .map_err(|e| upstream(format!("could not reach YouTube: {e}")))?;
    match res.status() {
        StatusCode::OK => {}
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            return Err(AppError::Validation(
                "youtube_url: the owner of this video turned off embedding".into(),
            ));
        }
        StatusCode::NOT_FOUND | StatusCode::BAD_REQUEST => {
            return Err(AppError::Validation(
                "youtube_url: no public or unlisted video found at this link (private videos can't be embedded)"
                    .into(),
            ));
        }
        other => return Err(upstream(format!("YouTube answered HTTP {other}"))),
    }
    #[derive(Deserialize)]
    struct OEmbed {
        title: String,
    }
    let body: OEmbed = res
        .json()
        .await
        .map_err(|e| upstream(format!("unexpected YouTube response: {e}")))?;
    Ok(body.title)
}

async fn progress_of(res: reqwest::Response) -> AppResult<Progress> {
    let status = res.status();
    if status == StatusCode::PERMANENT_REDIRECT {
        // 308 Resume Incomplete; `Range: bytes=0-N` says what YouTube has (none: nothing yet).
        let next = res
            .headers()
            .get(header::RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|r| r.rsplit('-').next())
            .and_then(|n| n.trim().parse::<u64>().ok())
            .map_or(0, |last| last + 1);
        return Ok(Progress::Incomplete(next));
    }
    if status.is_success() {
        #[derive(Deserialize)]
        struct Uploaded {
            id: String,
        }
        let video: Uploaded = res
            .json()
            .await
            .map_err(|e| upstream(format!("unexpected YouTube response: {e}")))?;
        return Ok(Progress::Done(video.id));
    }
    if status == StatusCode::NOT_FOUND || status == StatusCode::GONE {
        return Err(AppError::Conflict(
            "this upload session expired on YouTube; start the upload again".into(),
        ));
    }
    Err(api_error(res).await)
}

async fn api_error(res: reqwest::Response) -> AppError {
    let status = res.status();
    let body = res.text().await.unwrap_or_default();
    upstream(error_message(status, &body))
}

/// A readable message from a Google API error body.
fn error_message(status: StatusCode, body: &str) -> String {
    #[derive(Deserialize)]
    struct Body {
        error: Inner,
    }
    #[derive(Deserialize)]
    struct Inner {
        message: Option<String>,
        #[serde(default)]
        errors: Vec<Reason>,
    }
    #[derive(Deserialize)]
    struct Reason {
        reason: Option<String>,
    }
    tracing::warn!(%status, body, "YouTube API error");
    let Ok(parsed) = serde_json::from_str::<Body>(body) else {
        return format!("YouTube answered HTTP {status}");
    };
    let reason = parsed
        .error
        .errors
        .first()
        .and_then(|e| e.reason.as_deref());
    match reason {
        Some("quotaExceeded") | Some("uploadLimitExceeded") => {
            "the YouTube upload quota for today is used up; try again tomorrow, or upload the \
             video on YouTube yourself and add it by its link"
                .into()
        }
        _ => format!(
            "YouTube: {}",
            parsed
                .error
                .message
                .unwrap_or_else(|| format!("HTTP {status}"))
        ),
    }
}

fn upstream(message: String) -> AppError {
    AppError::Upstream(message)
}

/// YouTube titles: at most 100 characters, no `<` or `>`.
fn youtube_title(title: &str) -> String {
    let clean: String = title.chars().filter(|c| *c != '<' && *c != '>').collect();
    let clean = clean.trim();
    let clean = if clean.is_empty() { "Video" } else { clean };
    clean.chars().take(100).collect()
}

/// YouTube descriptions: at most 5000 bytes, no `<` or `>`.
fn youtube_description(description: &str) -> String {
    let mut out = String::new();
    for c in description.chars().filter(|c| *c != '<' && *c != '>') {
        if out.len() + c.len_utf8() > 5000 {
            break;
        }
        out.push(c);
    }
    out
}

fn is_video_id(s: &str) -> bool {
    s.len() == 11
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The video id from a YouTube link (`watch?v=`, `youtu.be/`, `/embed/`, `/shorts/`, `/live/`,
/// youtube-nocookie.com, mobile and music hosts) or a bare 11-character id.
pub fn parse_video_id(input: &str) -> Option<String> {
    let input = input.trim();
    if is_video_id(input) {
        return Some(input.to_string());
    }
    let with_scheme = if input.contains("://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    let url = reqwest::Url::parse(&with_scheme).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.trim_start_matches("www.");
    let mut segments = url.path_segments()?.filter(|s| !s.is_empty());
    let id = match host {
        "youtu.be" => segments.next().map(str::to_owned),
        "youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtube-nocookie.com" => {
            match segments.next() {
                Some("watch") => url
                    .query_pairs()
                    .find(|(k, _)| k == "v")
                    .map(|(_, v)| v.into_owned()),
                Some("embed" | "shorts" | "live" | "v") => segments.next().map(str::to_owned),
                _ => None,
            }
        }
        _ => None,
    }?;
    is_video_id(&id).then_some(id)
}

/// Privacy-enhanced embed URL stored with the video.
pub fn embed_url(youtube_id: &str) -> String {
    format!("https://www.youtube-nocookie.com/embed/{youtube_id}")
}

pub fn watch_url(youtube_id: &str) -> String {
    format!("https://www.youtube.com/watch?v={youtube_id}")
}

pub fn thumbnail_url(youtube_id: &str) -> String {
    format!("https://i.ytimg.com/vi/{youtube_id}/hqdefault.jpg")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_youtube_links() {
        let id = "dQw4w9WgXcQ";
        for link in [
            "dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtube.com/watch?feature=share&v=dQw4w9WgXcQ&t=42",
            "youtube.com/watch?v=dQw4w9WgXcQ",
            "https://m.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ?si=abc",
            "https://www.youtube.com/embed/dQw4w9WgXcQ",
            "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?start=3",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/live/dQw4w9WgXcQ",
        ] {
            assert_eq!(parse_video_id(link).as_deref(), Some(id), "{link}");
        }
        for bad in [
            "",
            "https://vimeo.com/123",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/@channel",
            "javascript:alert(1)",
            "https://evil.com/watch?v=dQw4w9WgXcQ",
        ] {
            assert_eq!(parse_video_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn cleans_titles_for_youtube() {
        assert_eq!(youtube_title("  <b>Intro</b> "), "bIntro/b");
        assert_eq!(youtube_title("<>"), "Video");
        assert_eq!(youtube_title(&"x".repeat(150)).chars().count(), 100);
    }
}
