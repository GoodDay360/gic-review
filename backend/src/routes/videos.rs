//! Videos: hosted on YouTube and embedded on the subject's Videos page. A subject can have
//! many. A video is added in one of two ways:
//!
//! - **Upload** (needs `YOUTUBE_*` in `backend/.env`): `POST /admin/videos/uploads` opens a
//!   YouTube upload session, then the client sends the file in `chunk_size` pieces with
//!   `PUT /admin/videos/uploads/{id}?offset=N`. Each piece is streamed straight to YouTube
//!   (no memory or disk used for the file). The piece that completes the file creates the
//!   video. Deleting such a video also deletes it on YouTube.
//! - **Link**: `POST /admin/videos` with an existing public/unlisted `youtube_url`.
//!
//! Each video has a language (`GET /admin/video-languages`; English when none is given).
//! Managers add languages from the dashboard (`POST /admin/video-languages`, not with API keys).
//!
//! Access rules are the same as for quizzes and reviews (see `access`).

use crate::db::{self, Db, DbTx, QueryBuilder};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};

use crate::{
    access::{self, AccessInfo, Actor, Content},
    auth::{AuthUser, RequireEditor, RequireEditorSession, VideoManager},
    cache::KeepCache,
    error::{AppError, AppResult},
    extract::AppJson,
    models::{
        AdminListQuery, DEFAULT_VIDEO_LANGUAGE_ID, Page, VideoDto, VideoLanguage, VideoRow,
        video_columns,
    },
    state::AppState,
    youtube::{self, CHUNK_SIZE, MAX_VIDEO_BYTES, Progress},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/videos", get(list_videos).post(link_video))
        .route("/admin/videos/config", get(video_config))
        .route(
            "/admin/video-languages",
            get(list_languages).post(create_language),
        )
        .route("/admin/videos/uploads", post(start_upload))
        .route(
            "/admin/videos/uploads/{id}",
            get(upload_status).put(upload_chunk).delete(cancel_upload),
        )
        .route(
            "/admin/videos/{id}",
            get(get_video).put(update_video).delete(delete_video),
        )
}

/// YouTube allows 5000 bytes of description; keep ours within that.
const MAX_DESCRIPTION_CHARS: usize = 5000;
/// YouTube keeps an unfinished upload session for about a week.
const UPLOAD_SESSION_DAYS: i64 = 7;

/// A video as seen by a manager: the video plus who owns it and whether it is shared.
#[derive(Debug, Serialize)]
pub struct ManagedVideo {
    #[serde(flatten)]
    pub video: VideoDto,
    #[serde(flatten)]
    pub access: AccessInfo,
}

async fn load(state: &AppState, id: i64) -> AppResult<VideoRow> {
    db::query_as(concat!(
        "SELECT ",
        video_columns!(),
        " FROM videos WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound("video"))
}

async fn managed(state: &AppState, id: i64, actor: Actor) -> AppResult<ManagedVideo> {
    let access = access::require(&state.db, Content::Video, id, actor).await?;
    let row = load(state, id).await?;
    Ok(ManagedVideo {
        video: row.into(),
        access,
    })
}

// ---------- validation ----------

fn clean_title(title: &str) -> AppResult<String> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(AppError::Validation(
            "title: is required (max 200 characters)".into(),
        ));
    }
    Ok(title.to_string())
}

/// Empty means none.
fn clean_description(description: Option<String>) -> AppResult<Option<String>> {
    let description = description
        .map(|d| d.trim().to_string())
        .filter(|d| !d.is_empty());
    if let Some(d) = &description
        && d.chars().count() > MAX_DESCRIPTION_CHARS
    {
        return Err(AppError::Validation(format!(
            "description: max {MAX_DESCRIPTION_CHARS} characters"
        )));
    }
    Ok(description)
}

/// The given language (it must exist), or English.
async fn check_language(state: &AppState, language_id: Option<i64>) -> AppResult<i64> {
    let Some(id) = language_id else {
        return Ok(DEFAULT_VIDEO_LANGUAGE_ID);
    };
    let exists: Option<(i64,)> = db::query_as("SELECT id FROM video_languages WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.db)
        .await?;
    exists
        .map(|(id,)| id)
        .ok_or_else(|| AppError::Validation("language_id: language not found".into()))
}

async fn check_subject(state: &AppState, actor: Actor, subject_id: i64) -> AppResult<()> {
    let exists: Option<(i64,)> = db::query_as("SELECT id FROM subjects WHERE id = ?")
        .bind(subject_id)
        .fetch_optional(&state.db)
        .await?;
    if exists.is_none() {
        return Err(AppError::Validation("subject_id: subject not found".into()));
    }
    access::check_can_add_to_subject(&state.db, actor, subject_id).await
}

// ---------- list / get / config ----------

/// Videos the manager owns or that were shared with them (unpublished included).
/// Same filters and paging as `/admin/reviews`; `search` matches title or description.
async fn list_videos(
    RequireEditor(user, _): VideoManager,
    State(state): State<AppState>,
    Query(q): Query<AdminListQuery>,
) -> AppResult<Response> {
    let actor = Actor::of(&user);
    let page = q.page();
    let limit = q.is_paged().then(|| page.limit());
    let mut query = QueryBuilder::new(concat!(
        "SELECT ",
        video_columns!(),
        " FROM videos WHERE TRUE"
    ));
    if let Some(subject_id) = q.subject_id {
        query
            .push(" AND videos.subject_id = ")
            .push_bind(subject_id);
    }
    if let Some(category_id) = q.category_id {
        query
            .push(" AND videos.subject_id IN (SELECT id FROM subjects WHERE category_id = ")
            .push_bind(category_id)
            .push(")");
    }
    if let Some(language_id) = q.language_id {
        query
            .push(" AND videos.language_id = ")
            .push_bind(language_id);
    }
    if let Some(search) = page.search() {
        let pattern = format!("%{search}%");
        query
            .push(" AND (LOWER(videos.title) LIKE LOWER(")
            .push_bind(pattern.clone())
            .push(") OR LOWER(COALESCE(videos.description, '')) LIKE LOWER(")
            .push_bind(pattern)
            .push("))");
    }
    access::push_manageable_filter(&mut query, "videos", actor);
    query.push(" ORDER BY subject_id, sort_order, title, id");
    if let Some(limit) = limit {
        query
            .push(" LIMIT ")
            .push_bind(limit + 1)
            .push(" OFFSET ")
            .push_bind(page.offset());
    }
    let mut rows: Vec<VideoRow> = query.build_query_as().fetch_all(&state.db).await?;
    let has_more = limit.is_some_and(|limit| rows.len() > limit as usize);
    if let Some(limit) = limit {
        rows.truncate(limit as usize);
    }
    let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
    let mut access = access::accessible(&state.db, Content::Video, actor, &ids).await?;
    let items: Vec<ManagedVideo> = rows
        .into_iter()
        .filter_map(|r| {
            access.remove(&r.id).map(|access| ManagedVideo {
                video: r.into(),
                access,
            })
        })
        .collect();
    Ok(if limit.is_some() {
        Json(Page { items, has_more }).into_response()
    } else {
        Json(items).into_response()
    })
}

async fn get_video(
    RequireEditor(user, _): VideoManager,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> AppResult<Json<ManagedVideo>> {
    Ok(Json(managed(&state, id, Actor::of(&user)).await?))
}

#[derive(Serialize)]
struct VideoConfig {
    /// File uploads are set up (`YOUTUBE_*`); linking always works.
    can_upload: bool,
    /// Send the file in pieces of exactly this many bytes (the last one may be smaller).
    chunk_size: u64,
    max_size_bytes: u64,
    /// `unlisted` or `public`: how uploaded videos appear on YouTube.
    privacy_status: String,
}

async fn video_config(
    RequireEditor(_, _): VideoManager,
    State(state): State<AppState>,
) -> Json<VideoConfig> {
    Json(VideoConfig {
        can_upload: state.youtube.can_upload(),
        chunk_size: CHUNK_SIZE,
        max_size_bytes: MAX_VIDEO_BYTES,
        privacy_status: state.config.youtube_privacy_status.clone(),
    })
}

// ---------- languages ----------

/// All languages, with how many videos (published or not) are in each.
async fn list_languages(
    RequireEditor(_, _): VideoManager,
    State(state): State<AppState>,
) -> AppResult<Json<Vec<VideoLanguage>>> {
    Ok(Json(all_languages(&state).await?))
}

async fn all_languages(state: &AppState) -> AppResult<Vec<VideoLanguage>> {
    Ok(db::query_as(
        "SELECT l.id, l.name, (SELECT COUNT(*) FROM videos v WHERE v.language_id = l.id) \
         AS video_count FROM video_languages l ORDER BY l.id",
    )
    .fetch_all(&state.db)
    .await?)
}

#[derive(Deserialize)]
struct LanguageInput {
    name: String,
}

/// Add a language. Dashboard only (a signed-in manager or admin, not an API key).
async fn create_language(
    RequireEditorSession(user): RequireEditorSession,
    State(state): State<AppState>,
    AppJson(body): AppJson<LanguageInput>,
) -> AppResult<(StatusCode, Json<VideoLanguage>)> {
    let name = body.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > 50 {
        return Err(AppError::Validation(
            "name: is required (max 50 characters)".into(),
        ));
    }
    // Language names are unique and matched case-insensitively ("khmer" matches "Khmer").
    let existing: Option<(i64,)> =
        db::query_as("SELECT id FROM video_languages WHERE lower(name) = lower(?)")
            .bind(&name)
            .fetch_optional(&state.db)
            .await?;
    if existing.is_some() {
        return Err(AppError::Conflict(format!(
            "the language {name} already exists"
        )));
    }
    let id = db::query("INSERT INTO video_languages (name, created_by) VALUES (?, ?) RETURNING id")
        .mysql("INSERT INTO video_languages (name, created_by) VALUES (?, ?)")
        .bind(&name)
        .bind(user.id)
        .return_id(&state.db)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(VideoLanguage {
            id,
            name,
            video_count: 0,
        }),
    ))
}

// ---------- link an existing YouTube video ----------

#[derive(Deserialize)]
struct LinkInput {
    subject_id: i64,
    /// Any YouTube link (watch, youtu.be, embed, shorts, live) or the 11-character id.
    youtube_url: String,
    /// Defaults to the video's YouTube title.
    title: Option<String>,
    description: Option<String>,
    /// Defaults to English.
    language_id: Option<i64>,
    sort_order: Option<i32>,
    is_published: Option<bool>,
}

async fn link_video(
    RequireEditor(user, _): VideoManager,
    State(state): State<AppState>,
    AppJson(body): AppJson<LinkInput>,
) -> AppResult<(StatusCode, Json<ManagedVideo>)> {
    let actor = Actor::of(&user);
    let youtube_id = youtube::parse_video_id(&body.youtube_url)
        .ok_or_else(|| AppError::Validation("youtube_url: not a YouTube video link".into()))?;
    let description = clean_description(body.description)?;
    let given_title = body.title.as_deref().map(clean_title).transpose()?;
    let language_id = check_language(&state, body.language_id).await?;
    check_subject(&state, actor, body.subject_id).await?;
    // Also confirms the video exists and can be embedded.
    let youtube_title = youtube::oembed_title(&youtube_id).await?;
    let title = match given_title {
        Some(t) => t,
        None => clean_title(&youtube_title.chars().take(200).collect::<String>())?,
    };
    let id = insert_video(
        &state.db,
        NewVideo {
            subject_id: body.subject_id,
            title: &title,
            description: description.as_deref(),
            language_id,
            youtube_id: &youtube_id,
            uploaded_by_site: false,
            sort_order: body.sort_order.unwrap_or(0),
            is_published: body.is_published.unwrap_or(false),
            created_by: user.id,
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(managed(&state, id, actor).await?)))
}

struct NewVideo<'a> {
    subject_id: i64,
    title: &'a str,
    description: Option<&'a str>,
    language_id: i64,
    youtube_id: &'a str,
    uploaded_by_site: bool,
    sort_order: i32,
    is_published: bool,
    created_by: i64,
}

fn insert_video_query(v: NewVideo<'_>) -> db::DbQuery {
    db::query(
        "INSERT INTO videos (subject_id, title, description, language_id, youtube_id, embed_url, \
         uploaded_by_site, sort_order, is_published, created_by) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .mysql(
        "INSERT INTO videos (subject_id, title, description, language_id, youtube_id, embed_url, \
         uploaded_by_site, sort_order, is_published, created_by) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(v.subject_id)
    .bind(v.title)
    .bind(v.description)
    .bind(v.language_id)
    .bind(v.youtube_id)
    .bind(youtube::embed_url(v.youtube_id))
    .bind(v.uploaded_by_site)
    .bind(v.sort_order)
    .bind(v.is_published)
    .bind(v.created_by)
}

async fn insert_video(db: &Db, v: NewVideo<'_>) -> AppResult<i64> {
    Ok(insert_video_query(v).return_id(db).await?)
}

async fn insert_video_tx(tx: &mut DbTx<'_>, v: NewVideo<'_>) -> AppResult<i64> {
    Ok(insert_video_query(v).return_id_tx(tx).await?)
}

// ---------- edit / delete ----------

/// All fields optional; only the given ones change. An empty `description` clears it.
/// For a video the site uploaded, a new title or description is also saved on YouTube
/// (YouTube first: if it refuses, nothing changes here). Linked videos change on this site only.
#[derive(Deserialize)]
struct UpdateInput {
    subject_id: Option<i64>,
    title: Option<String>,
    description: Option<String>,
    language_id: Option<i64>,
    sort_order: Option<i32>,
    is_published: Option<bool>,
}

async fn update_video(
    RequireEditor(user, _): VideoManager,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    AppJson(body): AppJson<UpdateInput>,
) -> AppResult<Json<ManagedVideo>> {
    let actor = Actor::of(&user);
    access::require(&state.db, Content::Video, id, actor).await?;
    let existing = load(&state, id).await?;
    if let Some(subject_id) = body.subject_id
        && subject_id != existing.subject_id
    {
        check_subject(&state, actor, subject_id).await?;
    }
    let title = match body.title {
        Some(t) => clean_title(&t)?,
        None => existing.title.clone(),
    };
    let language_id = match body.language_id {
        Some(id) => check_language(&state, Some(id)).await?,
        None => existing.language_id,
    };
    let description = match body.description {
        Some(d) => clean_description(Some(d))?,
        None => existing.description.clone(),
    };
    if existing.uploaded_by_site && (title != existing.title || description != existing.description)
    {
        let found = state
            .youtube
            .update_details(
                &existing.youtube_id,
                &title,
                description.as_deref().unwrap_or(""),
            )
            .await?;
        if !found {
            tracing::warn!(
                video_id = id,
                youtube_id = existing.youtube_id,
                "video no longer exists on YouTube; updated it on this site only"
            );
        }
    }
    db::query(
        "UPDATE videos SET subject_id = ?, title = ?, description = ?, language_id = ?, \
         sort_order = ?, is_published = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(body.subject_id.unwrap_or(existing.subject_id))
    .bind(title)
    .bind(description)
    .bind(language_id)
    .bind(body.sort_order.unwrap_or(existing.sort_order))
    .bind(body.is_published.unwrap_or(existing.is_published))
    .bind(id)
    .execute(&state.db)
    .await?;
    Ok(Json(managed(&state, id, actor).await?))
}

#[derive(Deserialize, Default)]
struct DeleteQuery {
    /// Only remove the video from this site; leave it on YouTube.
    #[serde(default)]
    keep_on_youtube: bool,
}

/// Owner only. A video the site uploaded is also deleted on YouTube (unless
/// `?keep_on_youtube=true`); a linked video is only removed from this site.
async fn delete_video(
    RequireEditor(user, _): VideoManager,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<DeleteQuery>,
) -> AppResult<StatusCode> {
    access::require(&state.db, Content::Video, id, Actor::of(&user))
        .await?
        .require_owner("delete this video")?;
    let existing = load(&state, id).await?;
    if existing.uploaded_by_site && !q.keep_on_youtube {
        // Delete on YouTube first: if that fails, the video stays listed here so it can be retried.
        state.youtube.delete(&existing.youtube_id).await?;
    }
    db::query("DELETE FROM videos WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- chunked upload ----------

#[derive(Deserialize)]
struct StartUploadInput {
    subject_id: i64,
    title: String,
    description: Option<String>,
    /// Defaults to English.
    language_id: Option<i64>,
    sort_order: Option<i32>,
    is_published: Option<bool>,
    /// File size in bytes.
    size: u64,
    /// The file's type, e.g. `video/mp4` (default `video/*`).
    content_type: Option<String>,
}

#[derive(sqlx::FromRow)]
struct UploadRow {
    id: String,
    session_url: String,
    subject_id: i64,
    title: String,
    description: Option<String>,
    language_id: i64,
    sort_order: i32,
    is_published: bool,
    size: i64,
    received: i64,
    created_by: i64,
}

/// Progress of an upload. `video` is set once YouTube has the whole file.
#[derive(Serialize)]
struct UploadState {
    upload_id: String,
    size: u64,
    /// Bytes YouTube has confirmed; send the next piece from this offset.
    received: u64,
    chunk_size: u64,
    done: bool,
    video: Option<ManagedVideo>,
}

impl UploadState {
    fn pending(row: &UploadRow, received: u64) -> Self {
        Self {
            upload_id: row.id.clone(),
            size: row.size as u64,
            received,
            chunk_size: CHUNK_SIZE,
            done: false,
            video: None,
        }
    }
}

async fn start_upload(
    RequireEditor(user, _): VideoManager,
    State(state): State<AppState>,
    AppJson(body): AppJson<StartUploadInput>,
) -> AppResult<(StatusCode, Json<UploadState>)> {
    let actor = Actor::of(&user);
    if !state.youtube.can_upload() {
        // Same message as the client would get from YouTube::credentials.
        return Err(AppError::ServiceUnavailable(
            "video uploads are not set up on this server (YOUTUBE_* in backend/.env); \
             add the video by its YouTube link instead"
                .into(),
        ));
    }
    let title = clean_title(&body.title)?;
    let description = clean_description(body.description)?;
    if body.size == 0 || body.size > MAX_VIDEO_BYTES {
        return Err(AppError::Validation(
            "size: must be between 1 byte and 256 GB (YouTube's limit)".into(),
        ));
    }
    let content_type = body
        .content_type
        .map(|c| c.trim().to_ascii_lowercase())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| "video/*".into());
    if !content_type.starts_with("video/") && content_type != "application/octet-stream" {
        return Err(AppError::UnsupportedMediaType(format!(
            "content_type: expected a video type, got {content_type}"
        )));
    }
    let language_id = check_language(&state, body.language_id).await?;
    check_subject(&state, actor, body.subject_id).await?;

    db::query(
        "DELETE FROM video_uploads WHERE created_at < NOW() - make_interval(days => ?::integer)",
    )
    .mysql("DELETE FROM video_uploads WHERE created_at < NOW() - INTERVAL ? DAY")
    .bind(UPLOAD_SESSION_DAYS as i32)
    .execute(&state.db)
    .await?;

    let session = state
        .youtube
        .start_upload(
            body.size,
            &content_type,
            &title,
            description.as_deref().unwrap_or(""),
        )
        .await?;
    let id = uuid::Uuid::new_v4().to_string();
    db::query(
        "INSERT INTO video_uploads (id, session_url, subject_id, title, description, language_id, \
         sort_order, is_published, size, created_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&session)
    .bind(body.subject_id)
    .bind(&title)
    .bind(description.as_deref())
    .bind(language_id)
    .bind(body.sort_order.unwrap_or(0))
    .bind(body.is_published.unwrap_or(false))
    .bind(body.size as i64)
    .bind(user.id)
    .execute(&state.db)
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(UploadState {
            upload_id: id,
            size: body.size,
            received: 0,
            chunk_size: CHUNK_SIZE,
            done: false,
            video: None,
        }),
    ))
}

/// The caller's own unfinished upload.
async fn load_upload(state: &AppState, id: &str, user: &AuthUser) -> AppResult<UploadRow> {
    db::query_as(
        "SELECT id, session_url, subject_id, title, description, language_id, sort_order, \
         is_published, size, received, created_by FROM video_uploads WHERE id = ? AND created_by = ?",
    )
    .bind(id)
    .bind(user.id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound("upload"))
}

/// YouTube has the whole file: create the video and drop the upload row (once, even if two
/// requests get here together).
async fn finish_upload(
    state: &AppState,
    row: &UploadRow,
    youtube_id: &str,
    actor: Actor,
) -> AppResult<UploadState> {
    let mut tx = state.db.begin().await?;
    let removed = db::query("DELETE FROM video_uploads WHERE id = ?")
        .bind(&row.id)
        .execute_tx(&mut tx)
        .await?
        .rows_affected();
    let video_id = if removed == 1 {
        let id = insert_video_tx(
            &mut tx,
            NewVideo {
                subject_id: row.subject_id,
                title: &row.title,
                description: row.description.as_deref(),
                language_id: row.language_id,
                youtube_id,
                uploaded_by_site: true,
                sort_order: row.sort_order,
                is_published: row.is_published,
                created_by: row.created_by,
            },
        )
        .await?;
        tx.commit().await?;
        // `GET .../uploads/{id}` can finish an upload too, and GETs don't clear the cache.
        state.cache.invalidate_all();
        id
    } else {
        tx.rollback().await?;
        let found: Option<(i64,)> =
            db::query_as("SELECT id FROM videos WHERE youtube_id = ? ORDER BY id DESC LIMIT 1")
                .bind(youtube_id)
                .fetch_optional(&state.db)
                .await?;
        found.ok_or(AppError::NotFound("upload"))?.0
    };
    Ok(UploadState {
        upload_id: row.id.clone(),
        size: row.size as u64,
        received: row.size as u64,
        chunk_size: CHUNK_SIZE,
        done: true,
        video: Some(managed(state, video_id, actor).await?),
    })
}

async fn apply_progress(
    state: &AppState,
    row: &UploadRow,
    progress: Progress,
    actor: Actor,
) -> AppResult<UploadState> {
    match progress {
        Progress::Done(youtube_id) => finish_upload(state, row, &youtube_id, actor).await,
        Progress::Incomplete(next) => {
            db::query("UPDATE video_uploads SET received = ? WHERE id = ?")
                .bind(next as i64)
                .bind(&row.id)
                .execute(&state.db)
                .await?;
            Ok(UploadState::pending(row, next))
        }
    }
}

#[derive(Deserialize)]
struct ChunkQuery {
    /// Byte offset of this piece in the file; must equal the upload's `received`.
    offset: u64,
}

/// Body: the raw bytes of one piece (`Content-Length` required). Every piece except the
/// last must be exactly `chunk_size` bytes. The body is streamed to YouTube as it arrives.
async fn upload_chunk(
    RequireEditor(user, _): VideoManager,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<ChunkQuery>,
    headers: HeaderMap,
    body: Body,
) -> AppResult<Response> {
    let row = load_upload(&state, &id, &user).await?;
    let size = row.size as u64;
    let len: u64 = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| {
            AppError::BadRequest("send the piece with a Content-Length header".into())
        })?;
    if q.offset != row.received as u64 {
        return Err(AppError::Conflict(format!(
            "offset {} does not match the upload's progress: send the piece at offset {}",
            q.offset, row.received
        )));
    }
    let is_last = q.offset + len == size;
    if len == 0 || q.offset + len > size || len > CHUNK_SIZE || (!is_last && len != CHUNK_SIZE) {
        return Err(AppError::Validation(format!(
            "each piece must be exactly {CHUNK_SIZE} bytes (the last one: the rest of the file, \
             {} bytes from this offset)",
            size - q.offset.min(size)
        )));
    }
    let progress = state
        .youtube
        .send_chunk(
            &row.session_url,
            q.offset,
            len,
            size,
            reqwest::Body::wrap_stream(body.into_data_stream()),
        )
        .await?;
    let upload = apply_progress(&state, &row, progress, Actor::of(&user)).await?;
    let done = upload.done;
    let mut response = Json(upload).into_response();
    if !done {
        // Nothing students can see changed yet: keep the public response cache.
        response.extensions_mut().insert(KeepCache);
    }
    Ok(response)
}

/// Where the upload stands according to YouTube (use it to resume after a failed piece).
async fn upload_status(
    RequireEditor(user, _): VideoManager,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<UploadState>> {
    let row = load_upload(&state, &id, &user).await?;
    let progress = state
        .youtube
        .upload_status(&row.session_url, row.size as u64)
        .await?;
    Ok(Json(
        apply_progress(&state, &row, progress, Actor::of(&user)).await?,
    ))
}

async fn cancel_upload(
    RequireEditor(user, _): VideoManager,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let row = load_upload(&state, &id, &user).await?;
    state.youtube.cancel_upload(&row.session_url).await;
    db::query("DELETE FROM video_uploads WHERE id = ?")
        .bind(&row.id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
