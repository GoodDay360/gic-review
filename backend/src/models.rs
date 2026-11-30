//! Database rows and API response types.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use crate::{quiz_modes::QuizMode, storage::Storage};

// ---------- Categories ----------

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct CategoryRow {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub sort_order: i32,
    /// Owner (creator) of the category; not exposed publicly.
    #[serde(skip)]
    pub created_by: Option<i64>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

/// Column list for SELECTs (a macro so queries stay `&'static str` literals).
macro_rules! category_columns {
    () => {
        "id, slug, name, description, sort_order, created_by, created_at, updated_at"
    };
}
pub(crate) use category_columns;

#[derive(Debug, Serialize)]
pub struct CategoryDto {
    #[serde(flatten)]
    pub category: CategoryRow,
    /// Number of subjects in this category.
    pub subject_count: i64,
}

#[derive(Debug, Deserialize, Default)]
pub struct PageQuery {
    pub search: Option<String>,
    pub slug: Option<String>,
    pub offset: Option<i64>,
    pub limit: Option<i64>,
}

impl PageQuery {
    pub fn search(&self) -> Option<String> {
        self.search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }

    pub fn offset(&self) -> i64 {
        self.offset.unwrap_or(0).max(0)
    }

    pub fn limit(&self) -> i64 {
        self.limit.unwrap_or(20).clamp(1, 20)
    }
}

/// Filters for the manager lists (`/admin/quizzes`, `/admin/reviews`, `/admin/videos`). Without `category_id`,
/// `search`, `offset` and `limit` the endpoint returns a plain array (older clients, API keys);
/// with any of them it returns one `Page` (max 20 items).
#[derive(Debug, Deserialize, Default)]
pub struct AdminListQuery {
    pub subject_id: Option<i64>,
    pub category_id: Option<i64>,
    /// `/admin/videos` only: videos in this language.
    pub language_id: Option<i64>,
    // Not `#[serde(flatten)]` of `PageQuery`: flatten breaks number parsing in query strings.
    pub search: Option<String>,
    pub offset: Option<i64>,
    pub limit: Option<i64>,
}

impl AdminListQuery {
    pub fn is_paged(&self) -> bool {
        self.category_id.is_some()
            || self.language_id.is_some()
            || self.search.is_some()
            || self.offset.is_some()
            || self.limit.is_some()
    }

    pub fn page(&self) -> PageQuery {
        PageQuery {
            search: self.search.clone(),
            slug: None,
            offset: self.offset,
            limit: self.limit,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub has_more: bool,
}

// ---------- Subjects ----------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SubjectRow {
    pub id: i64,
    pub category_id: i64,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub color: String,
    pub sort_order: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

/// Column list for SELECTs (a macro so queries stay `&'static str` literals).
macro_rules! subject_columns {
    () => {
        "id, category_id, slug, name, description, color, sort_order, created_at, updated_at"
    };
}
pub(crate) use subject_columns;

#[derive(Debug, Clone, Serialize)]
pub struct SubjectDto {
    pub id: i64,
    pub category_id: i64,
    pub category_slug: String,
    pub category_name: String,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub color: String,
    pub sort_order: i32,
    pub has_review: bool,
    pub review_count: i64,
    pub quiz_count: i64,
    pub video_count: i64,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl SubjectDto {
    pub fn from_row(
        r: SubjectRow,
        category: &CategoryRow,
        review_count: i64,
        quiz_count: i64,
        video_count: i64,
    ) -> Self {
        Self {
            id: r.id,
            category_id: r.category_id,
            category_slug: category.slug.clone(),
            category_name: category.name.clone(),
            slug: r.slug,
            name: r.name,
            description: r.description,
            color: r.color,
            sort_order: r.sort_order,
            has_review: review_count > 0,
            review_count,
            quiz_count,
            video_count,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

// ---------- Interactive reviews ----------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ReviewRow {
    pub id: i64,
    pub subject_id: i64,
    pub title: String,
    pub slug: String,
    pub r2_key: String,
    pub sort_order: i32,
    pub is_published: bool,
    pub created_by: Option<i64>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    /// Display name of the creator (`None` if the account was deleted).
    pub created_by_name: Option<String>,
}

/// Column list for SELECTs (a macro so queries stay `&'static str` literals).
/// The table must not be aliased: the creator subquery refers to `interactive_reviews`.
macro_rules! review_columns {
    () => {
        "id, subject_id, title, slug, r2_key, sort_order, is_published, created_by, created_at, \
         updated_at, (SELECT u.display_name FROM users u \
         WHERE u.id = interactive_reviews.created_by) AS created_by_name"
    };
}
pub(crate) use review_columns;

#[derive(Debug, Serialize)]
pub struct ReviewDto {
    pub id: i64,
    pub subject_id: i64,
    pub title: String,
    pub slug: String,
    pub r2_key: String,
    pub url: String,
    pub sort_order: i32,
    pub is_published: bool,
    /// Display name of whoever created it ("Created by …"); `None` if that account is gone.
    pub created_by_name: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl ReviewDto {
    pub fn from_row(r: ReviewRow, storage: &Storage) -> Self {
        // `?v=` busts CDN/browser caches when a review is replaced under the same key.
        let url = format!(
            "{}?v={}",
            storage.public_url(&r.r2_key),
            r.updated_at.and_utc().timestamp()
        );
        Self {
            id: r.id,
            subject_id: r.subject_id,
            title: r.title,
            slug: r.slug,
            r2_key: r.r2_key,
            url,
            sort_order: r.sort_order,
            is_published: r.is_published,
            created_by_name: r.created_by_name,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

// ---------- Videos ----------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct VideoRow {
    pub id: i64,
    pub subject_id: i64,
    pub title: String,
    pub description: Option<String>,
    pub language_id: i64,
    pub language_name: String,
    pub youtube_id: String,
    pub embed_url: String,
    pub uploaded_by_site: bool,
    pub sort_order: i32,
    pub is_published: bool,
    pub created_by: Option<i64>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    /// Display name of the creator (`None` if the account was deleted).
    pub created_by_name: Option<String>,
}

/// Column list for SELECTs (a macro so queries stay `&'static str` literals).
/// The table must not be aliased: the creator subquery refers to `videos`.
macro_rules! video_columns {
    () => {
        "id, subject_id, title, description, language_id, (SELECT l.name FROM video_languages l \
         WHERE l.id = videos.language_id) AS language_name, youtube_id, embed_url, \
         uploaded_by_site, sort_order, is_published, created_by, created_at, updated_at, \
         (SELECT u.display_name FROM users u WHERE u.id = videos.created_by) AS created_by_name"
    };
}
pub(crate) use video_columns;

#[derive(Debug, Serialize)]
pub struct VideoDto {
    pub id: i64,
    pub subject_id: i64,
    pub title: String,
    pub description: Option<String>,
    /// Language the video is spoken in (`video_languages`; English if none was given).
    pub language_id: i64,
    pub language_name: String,
    pub youtube_id: String,
    /// Privacy-enhanced YouTube embed URL (`youtube-nocookie.com/embed/<id>`).
    pub embed_url: String,
    pub watch_url: String,
    pub thumbnail_url: String,
    /// Uploaded to the site's channel by the backend (deleting here deletes it on YouTube too).
    pub uploaded_by_site: bool,
    pub sort_order: i32,
    pub is_published: bool,
    /// Display name of whoever created it ("Created by …"); `None` if that account is gone.
    pub created_by_name: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl From<VideoRow> for VideoDto {
    fn from(r: VideoRow) -> Self {
        Self {
            id: r.id,
            subject_id: r.subject_id,
            title: r.title,
            description: r.description,
            language_id: r.language_id,
            language_name: r.language_name,
            watch_url: crate::youtube::watch_url(&r.youtube_id),
            thumbnail_url: crate::youtube::thumbnail_url(&r.youtube_id),
            youtube_id: r.youtube_id,
            embed_url: r.embed_url,
            uploaded_by_site: r.uploaded_by_site,
            sort_order: r.sort_order,
            is_published: r.is_published,
            created_by_name: r.created_by_name,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

// ---------- Quizzes ----------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct QuizRow {
    pub id: i64,
    pub subject_id: i64,
    pub title: String,
    pub description: Option<String>,
    pub cover_image_key: Option<String>,
    pub is_published: bool,
    pub created_by: Option<i64>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    /// Display name of the creator (`None` if the account was deleted).
    pub created_by_name: Option<String>,
}

/// Column list for SELECTs (a macro so queries stay `&'static str` literals).
macro_rules! quiz_columns {
    () => {
        "z.id, z.subject_id, z.title, z.description, z.cover_image_key, \
     z.is_published, z.created_by, z.created_at, z.updated_at, \
     (SELECT u.display_name FROM users u WHERE u.id = z.created_by) AS created_by_name"
    };
}
pub(crate) use quiz_columns;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct QuestionRow {
    pub id: i64,
    pub quiz_id: i64,
    pub position: i32,
    pub prompt: Option<String>,
    pub image_key: Option<String>,
    pub image_alt: Option<String>,
    pub answer_text: Option<String>,
    pub answer_image_key: Option<String>,
    pub answer_image_alt: Option<String>,
    pub explanation: Option<String>,
    pub explanation_image_key: Option<String>,
    pub multi_select: bool,
    pub text_format: String,
}

/// Column list for SELECTs (a macro so queries stay `&'static str` literals).
macro_rules! question_columns {
    () => {
        "q.id, q.quiz_id, q.position, q.prompt, q.image_key, \
     q.image_alt, q.answer_text, q.answer_image_key, q.answer_image_alt, q.explanation, \
     q.explanation_image_key, q.multi_select, q.text_format"
    };
}
pub(crate) use question_columns;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OptionRow {
    pub id: i64,
    pub question_id: i64,
    pub position: i32,
    pub text: Option<String>,
    pub image_key: Option<String>,
    pub image_alt: Option<String>,
    pub is_correct: bool,
}

/// Column list for SELECTs (a macro so queries stay `&'static str` literals).
macro_rules! option_columns {
    () => {
        "o.id, o.question_id, o.position, o.text, o.image_key, o.image_alt, o.is_correct"
    };
}
pub(crate) use option_columns;

#[derive(Debug, Clone, Serialize)]
pub struct OptionDto {
    pub id: i64,
    pub position: i32,
    pub text: Option<String>,
    pub image_key: Option<String>,
    pub image_url: Option<String>,
    pub image_alt: Option<String>,
    pub is_correct: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuestionDto {
    pub id: i64,
    pub position: i32,
    pub prompt: Option<String>,
    pub image_key: Option<String>,
    pub image_url: Option<String>,
    pub image_alt: Option<String>,
    pub answer_text: Option<String>,
    pub answer_image_key: Option<String>,
    pub answer_image_url: Option<String>,
    pub answer_image_alt: Option<String>,
    pub explanation: Option<String>,
    pub explanation_image_key: Option<String>,
    pub explanation_image_url: Option<String>,
    pub multi_select: bool,
    pub text_format: TextFormat,
    pub options: Vec<OptionDto>,
}

/// How a question's text is displayed. `Plain` (the default) shows it as typed; `Markdown`
/// renders Markdown (code blocks, lists, tables, …). Applies to the prompt, options, answer and
/// explanation together.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextFormat {
    #[default]
    Plain,
    Markdown,
}

impl TextFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Markdown => "markdown",
        }
    }

    /// Unknown stored values fall back to plain text (the safe display).
    pub fn from_db(s: &str) -> Self {
        if s == "markdown" {
            Self::Markdown
        } else {
            Self::Plain
        }
    }
}

impl QuestionDto {
    pub fn build(q: QuestionRow, options: Vec<OptionRow>, storage: &Storage) -> Self {
        let options = options
            .into_iter()
            .map(|o| OptionDto {
                id: o.id,
                position: o.position,
                text: o.text,
                image_url: storage.public_url_opt(o.image_key.as_deref()),
                image_key: o.image_key,
                image_alt: o.image_alt,
                is_correct: o.is_correct,
            })
            .collect();
        Self {
            id: q.id,
            position: q.position,
            prompt: q.prompt,
            image_url: storage.public_url_opt(q.image_key.as_deref()),
            image_key: q.image_key,
            image_alt: q.image_alt,
            answer_text: q.answer_text,
            answer_image_url: storage.public_url_opt(q.answer_image_key.as_deref()),
            answer_image_key: q.answer_image_key,
            answer_image_alt: q.answer_image_alt,
            explanation: q.explanation,
            explanation_image_url: storage.public_url_opt(q.explanation_image_key.as_deref()),
            explanation_image_key: q.explanation_image_key,
            multi_select: q.multi_select,
            text_format: TextFormat::from_db(&q.text_format),
            options,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct QuizSummary {
    pub id: i64,
    pub subject_id: i64,
    pub title: String,
    pub description: Option<String>,
    pub cover_image_key: Option<String>,
    pub cover_image_url: Option<String>,
    pub is_published: bool,
    pub question_count: usize,
    pub available_modes: Vec<QuizMode>,
    /// Display name of whoever created it ("Created by …"); `None` if that account is gone.
    pub created_by_name: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Serialize)]
pub struct QuizDetail {
    #[serde(flatten)]
    pub summary: QuizSummary,
    pub subject_slug: String,
    pub subject_name: String,
    /// Subject slugs are unique per category: links need both.
    pub category_slug: String,
    pub category_name: String,
    pub questions: Vec<QuestionDto>,
}

impl QuizSummary {
    pub fn build(z: QuizRow, questions: &[QuestionDto], storage: &Storage) -> Self {
        Self {
            id: z.id,
            subject_id: z.subject_id,
            title: z.title,
            description: z.description,
            cover_image_url: storage.public_url_opt(z.cover_image_key.as_deref()),
            cover_image_key: z.cover_image_key,
            is_published: z.is_published,
            question_count: questions.len(),
            available_modes: crate::quiz_modes::available_modes(questions),
            created_by_name: z.created_by_name,
            created_at: z.created_at,
            updated_at: z.updated_at,
        }
    }
}

/// All R2 keys referenced by a question and its options.
pub fn question_image_keys(q: &QuestionDto) -> Vec<String> {
    let mut keys: Vec<String> = [&q.image_key, &q.answer_image_key, &q.explanation_image_key]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    keys.extend(q.options.iter().filter_map(|o| o.image_key.clone()));
    keys
}

// ---------- Video languages ----------

/// The language a video is spoken in. English (id 1) is the default.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct VideoLanguage {
    pub id: i64,
    pub name: String,
    /// Videos in this language (published only on public endpoints).
    pub video_count: i64,
}

/// Videos added without a language are in this one.
pub const DEFAULT_VIDEO_LANGUAGE_ID: i64 = 1;
