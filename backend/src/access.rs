//! Who may manage which content.
//!
//! **Categories** belong to their creator. The category owner (or an admin) manages the category, its
//! subjects, and who it is shared with. A category, or one subject of a category, can be **shared** with
//! other users by email, or with every manager at once (dashboard only). There is no per-item sharing: access to a category or
//! subject covers every quiz, interactive review and video inside it.
//!
//! Access to a quiz/review/video, from strongest to weakest:
//! - `owner`: you created the item;
//! - `admin`: you are an admin (every item);
//! - `category_owner`: the item is in a category you own;
//! - `shared`: its category, or its subject, is shared with you (or with all managers).
//!
//! The first three have full rights (edit, publish, delete). `shared` can view, edit and publish
//! but not delete. Without any of them the item is invisible (`404`).
//!
//! **Adding content** (or moving it into a subject) requires owning the subject's category, having
//! the category or that subject shared with you, or being an admin (`403 not_your_category` otherwise).
//!
//! Students are unaffected: published content is public.

use std::collections::{HashMap, HashSet};

use crate::db::{self, Db, QueryBuilder};
use serde::Serialize;

use crate::{
    auth::{AuthUser, Role},
    error::{AppError, AppResult},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    Quiz,
    Review,
    Video,
}

impl Content {
    pub fn label(self) -> &'static str {
        match self {
            Self::Quiz => "quiz",
            Self::Review => "review",
            Self::Video => "video",
        }
    }

    /// The item's table (aliased `z` in access queries).
    fn table(self) -> &'static str {
        match self {
            Self::Quiz => "quizzes",
            Self::Review => "interactive_reviews",
            Self::Video => "videos",
        }
    }
}

/// Who is asking: their user id and whether they are an admin.
#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub id: i64,
    pub is_admin: bool,
}

impl Actor {
    pub fn of(user: &AuthUser) -> Self {
        Self {
            id: user.id,
            is_admin: user.role == Role::Admin,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// You created it.
    Owner,
    /// You are an admin.
    Admin,
    /// It is in a category you own.
    CategoryOwner,
    /// Its category or subject is shared with you: view, edit and publish, but not delete.
    Shared,
}

/// Access details returned with every item in the editor API.
#[derive(Debug, Clone, Serialize)]
pub struct AccessInfo {
    /// `owner`, `admin`, `category_owner` or `shared`.
    pub access: Access,
    /// Who created the item.
    pub owner_id: Option<i64>,
    pub owner_name: Option<String>,
}

impl AccessInfo {
    /// Full rights: delete the item (owner, admin or the category's owner).
    pub fn can_manage(&self) -> bool {
        self.access != Access::Shared
    }

    pub fn require_owner(&self, what: &str) -> AppResult<()> {
        if self.can_manage() {
            Ok(())
        } else {
            Err(AppError::OwnerOnly(what.to_string()))
        }
    }
}

fn access_for(
    actor: Actor,
    owner_id: Option<i64>,
    category_owner: Option<i64>,
    shared: bool,
) -> Option<Access> {
    if owner_id == Some(actor.id) {
        Some(Access::Owner)
    } else if actor.is_admin {
        Some(Access::Admin)
    } else if category_owner == Some(actor.id) {
        Some(Access::CategoryOwner)
    } else if shared {
        Some(Access::Shared)
    } else {
        None
    }
}

/// (item owner, owner name, category owner, shared with actor via category or subject)
type AccessRow = (
    Option<i64>,
    Option<String>,
    Option<i64>,
    bool,
    bool,
    bool,
    bool,
);
/// (id, item owner, owner name, category owner, shared with actor via category or subject)
type AccessListRow = (
    i64,
    Option<i64>,
    Option<String>,
    Option<i64>,
    bool,
    bool,
    bool,
    bool,
);

/// Access of `actor` to one item, or `NotFound` if it doesn't exist or isn't accessible.
pub async fn require(db: &Db, kind: Content, id: i64, actor: Actor) -> AppResult<AccessInfo> {
    macro_rules! access_sql {
        ($table:literal) => {
            concat!(
                "SELECT z.created_by, u.display_name, y.created_by, \
                 y.shared_with_all, sj.shared_with_all, \
                 EXISTS(SELECT 1 FROM category_shares ys WHERE ys.category_id = y.id AND ys.user_id = ?), \
                 EXISTS(SELECT 1 FROM subject_shares ss WHERE ss.subject_id = sj.id AND ss.user_id = ?) \
                 FROM ",
                $table,
                " z JOIN subjects sj ON sj.id = z.subject_id JOIN categories y ON y.id = sj.category_id \
                 LEFT JOIN users u ON u.id = z.created_by WHERE z.id = ?"
            )
        };
    }
    let sql: &'static str = match kind {
        Content::Quiz => access_sql!("quizzes"),
        Content::Review => access_sql!("interactive_reviews"),
        Content::Video => access_sql!("videos"),
    };
    let row: Option<AccessRow> = db::query_as(sql)
        .bind(actor.id)
        .bind(actor.id)
        .bind(id)
        .fetch_optional(db)
        .await?;
    let (owner_id, owner_name, category_owner, y_shared, sj_shared, cat_shared, subj_shared) =
        row.ok_or(AppError::NotFound(kind.label()))?;
    let access = access_for(
        actor,
        owner_id,
        category_owner,
        y_shared || sj_shared || cat_shared || subj_shared,
    )
    .ok_or(AppError::NotFound(kind.label()))?;
    Ok(AccessInfo {
        access,
        owner_id,
        owner_name,
    })
}

/// Access info for the items `actor` can manage among `ids`, keyed by item id.
pub async fn accessible(
    db: &Db,
    kind: Content,
    actor: Actor,
    ids: &[i64],
) -> AppResult<HashMap<i64, AccessInfo>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let table = kind.table();
    let mut query = QueryBuilder::new(
        "SELECT z.id, z.created_by, u.display_name, y.created_by, \
         y.shared_with_all, sj.shared_with_all, \
         EXISTS(SELECT 1 FROM category_shares ys WHERE ys.category_id = y.id AND ys.user_id = ",
    );
    query
        .push_bind(actor.id)
        .push("), EXISTS(SELECT 1 FROM subject_shares ss WHERE ss.subject_id = sj.id AND ss.user_id = ")
        .push_bind(actor.id)
        .push(") FROM ")
        .push(table)
        .push(" z JOIN subjects sj ON sj.id = z.subject_id \
               JOIN categories y ON y.id = sj.category_id \
               LEFT JOIN users u ON u.id = z.created_by WHERE z.id IN (");
    {
        let mut list = query.separated(", ");
        for id in ids {
            list.push_bind(*id);
        }
    }
    query.push(")");
    let rows: Vec<AccessListRow> = query.build_query_as().fetch_all(db).await?;
    Ok(rows
        .into_iter()
        .filter_map(
            |(
                id,
                owner_id,
                owner_name,
                category_owner,
                y_shared,
                sj_shared,
                cat_shared,
                subj_shared,
            )| {
                let access = access_for(
                    actor,
                    owner_id,
                    category_owner,
                    y_shared || sj_shared || cat_shared || subj_shared,
                )?;
                Some((
                    id,
                    AccessInfo {
                        access,
                        owner_id,
                        owner_name,
                    },
                ))
            },
        )
        .collect())
}

/// Append `AND <the item aliased `alias` is manageable by actor>` to a query (SQL twin of
/// `access_for`), so lists can filter and paginate in the database.
pub fn push_manageable_filter(query: &mut QueryBuilder, alias: &str, actor: Actor) {
    if actor.is_admin {
        return;
    }
    query
        .push(format!(" AND ({alias}.created_by = "))
        .push_bind(actor.id)
        .push(format!(
            " OR EXISTS(SELECT 1 FROM subjects sj JOIN categories y ON y.id = sj.category_id \
             WHERE sj.id = {alias}.subject_id AND (y.created_by = "
        ))
        .push_bind(actor.id)
        .push(
            " OR y.shared_with_all OR sj.shared_with_all \
             OR EXISTS(SELECT 1 FROM category_shares ys WHERE ys.category_id = y.id AND ys.user_id = ",
        )
        .push_bind(actor.id)
        .push(") OR EXISTS(SELECT 1 FROM subject_shares ss WHERE ss.subject_id = sj.id AND ss.user_id = ")
        .push_bind(actor.id)
        .push("))))");
}

// ---------- Categories and subjects ----------

/// Owner rights on a category: edit/delete it, manage its subjects and who it is shared with.
pub fn can_manage_category(actor: Actor, category_owner: Option<i64>) -> bool {
    actor.is_admin || category_owner == Some(actor.id)
}

/// Require owner rights on a category (`404` if it doesn't exist, `403 owner_only` otherwise).
pub async fn require_category(
    db: &Db,
    actor: Actor,
    category_id: i64,
    what: &str,
) -> AppResult<()> {
    let row: Option<(Option<i64>,)> =
        db::query_as("SELECT created_by FROM categories WHERE id = ?")
            .bind(category_id)
            .fetch_optional(db)
            .await?;
    let (owner,) = row.ok_or(AppError::NotFound("category"))?;
    if can_manage_category(actor, owner) {
        Ok(())
    } else {
        Err(AppError::OwnerOnly(what.to_string()))
    }
}

/// Add subjects to a category: its owner, an admin, or anyone the whole category is shared with
/// (by email or with all managers). `404` if it doesn't exist, `403 owner_only` otherwise.
pub async fn require_category_contributor(
    db: &Db,
    actor: Actor,
    category_id: i64,
    what: &str,
) -> AppResult<()> {
    let row: Option<(Option<i64>, bool, bool)> = db::query_as(
        "SELECT y.created_by, y.shared_with_all, \
           EXISTS(SELECT 1 FROM category_shares ys WHERE ys.category_id = y.id AND ys.user_id = ?) \
         FROM categories y WHERE y.id = ?",
    )
    .bind(actor.id)
    .bind(category_id)
    .fetch_optional(db)
    .await?;
    let (owner, shared_all, shared_with_actor) = row.ok_or(AppError::NotFound("category"))?;
    if can_manage_category(actor, owner) || shared_all || shared_with_actor {
        Ok(())
    } else {
        Err(AppError::OwnerOnly(what.to_string()))
    }
}

/// The categories and subjects shared with a user (by email, or with all managers).
#[derive(Debug, Default)]
pub struct SharedWithMe {
    pub categories: HashSet<i64>,
    pub subjects: HashSet<i64>,
}

pub async fn shared_with(db: &Db, user_id: i64) -> AppResult<SharedWithMe> {
    let categories: Vec<(i64,)> = db::query_as(
        "SELECT category_id FROM category_shares WHERE user_id = ? \
         UNION SELECT id FROM categories WHERE shared_with_all",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let subjects: Vec<(i64,)> = db::query_as(
        "SELECT subject_id FROM subject_shares WHERE user_id = ? \
         UNION SELECT id FROM subjects WHERE shared_with_all",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(SharedWithMe {
        categories: categories.into_iter().map(|(y,)| y).collect(),
        subjects: subjects.into_iter().map(|(s,)| s).collect(),
    })
}

/// Content may only be added to (or moved into) a subject whose category you own, whose category or
/// subject is shared with you, or anywhere if you are an admin. The error lists where you can
/// add content, so an API client knows its options.
pub async fn check_can_add_to_subject(db: &Db, actor: Actor, subject_id: i64) -> AppResult<()> {
    if actor.is_admin {
        return Ok(());
    }
    let row: Option<(i64, Option<i64>, String, String)> = db::query_as(
        "SELECT y.id, y.created_by, y.name, s.name FROM subjects s JOIN categories y ON y.id = s.category_id \
         WHERE s.id = ?",
    )
    .bind(subject_id)
    .fetch_optional(db)
    .await?;
    let (category_id, owner, category_name, subject_name) =
        row.ok_or(AppError::NotFound("subject"))?;
    let shared = shared_with(db, actor.id).await?;
    if owner == Some(actor.id)
        || shared.categories.contains(&category_id)
        || shared.subjects.contains(&subject_id)
    {
        return Ok(());
    }
    let places: Vec<(String,)> = db::query_as(
        "SELECT y.name FROM categories y WHERE y.created_by = ? OR y.shared_with_all \
           OR EXISTS(SELECT 1 FROM category_shares ys WHERE ys.category_id = y.id AND ys.user_id = ?) \
         UNION \
         SELECT CONCAT(y.name, ' · ', s.name) FROM subjects s JOIN categories y ON y.id = s.category_id \
         WHERE s.shared_with_all \
           OR EXISTS(SELECT 1 FROM subject_shares ss WHERE ss.subject_id = s.id AND ss.user_id = ?)",
    )
    .bind(actor.id)
    .bind(actor.id)
    .bind(actor.id)
    .fetch_all(db)
    .await?;
    let yours = if places.is_empty() {
        "you can't add content anywhere yet: create a category in the dashboard, or ask a category's \
         owner to share it (or one of its subjects) with you"
            .to_string()
    } else {
        format!(
            "you can add content to: {}",
            places
                .into_iter()
                .map(|(p,)| p)
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    Err(AppError::NotYourCategory(format!(
        "\"{category_name} · {subject_name}\" isn't yours or shared with you ({yours})"
    )))
}
