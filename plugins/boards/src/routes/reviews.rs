//! What waits for an approval, mounted at `/api/boards/reviews`. Everyone who works in the
//! admin decides, but nobody about their own requests.

use std::collections::{BTreeMap, HashMap};

use axum::{extract::Query, Extension, Json};
use sea_orm::{
    ColumnTrait, DatabaseConnection, DatabaseTransaction, EntityTrait, Order, PaginatorTrait,
    QueryFilter, QueryOrder,
};
use serde::{Deserialize, Serialize};
use site::Clock;
use vespera::Schema;
use yeollin_plugin::{
    yeollin_core::{find_copies, ContentSeenChanged, Images},
    Authorize, ContentError, ContentRecord, ContentRepository, ContentStatus, CurrentUser,
    EventBus, PluginError, PluginResult, RuntimeStorage,
};

use crate::{
    attachments::remove_files,
    audit::{PostStep, ReviewApproved, ReviewRejected},
    edits::{finish, publish, Finished},
    models::{post_edits, posts},
    post::{copies, repository, Post, PostFields, COLLECTION},
    review::{self, PostReview, ReviewState},
    visibility::{PostClock, PostStatus},
};

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;
/// The most that one request decides, which is a page of the list.
const MAX_REVIEWS: usize = 100;
const MAX_REASON_LETTERS: usize = 500;

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListReviewsQuery {
    /// `requested` when left out.
    pub state: Option<ReviewState>,
    /// ID of a board. Those of every board when left out.
    pub board: Option<String>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListReviewsResponse {
    /// The latest first.
    pub reviews: Vec<Review>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
    /// How many there are in this state, by the ID of the board. Without those that have
    /// none.
    pub counts: BTreeMap<String, u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub enum ReviewKind {
    /// Visitors have not seen the post yet, or it was taken down.
    New,
    /// Changes to a post that is on the site, or has a time for it.
    Edit,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    /// ID of the post.
    pub id: String,
    pub number: i32,
    pub board_id: String,
    /// As it is after an approval.
    pub title: String,
    pub kind: ReviewKind,
    /// When an approval publishes it. Nothing for at once.
    pub publish_at: Option<String>,
    /// Last day on the site after an approval.
    pub ends_on: Option<String>,
    /// When the post appears as it was approved before, if it still waits for its time.
    /// Nobody has seen it yet, although these are changes to it.
    pub scheduled_at: Option<String>,
    pub review: PostReview,
}

/// A request as someone has seen it.
#[derive(Clone, Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct SeenReview {
    /// ID of the post.
    pub id: String,
    /// Tells it from a later request, which may be about something else.
    pub requested_at: String,
}

#[derive(Debug, Deserialize, Schema)]
pub struct ApproveRequest {
    pub reviews: Vec<SeenReview>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct RejectRequest {
    pub reviews: Vec<SeenReview>,
    /// The writers see it. At most 500 characters.
    pub reason: String,
}

#[derive(Debug, Default, Serialize, Schema)]
pub struct DecideResponse {
    /// IDs of the posts.
    pub decided: Vec<String>,
    /// Somebody else has decided, or the request is not there any more.
    pub gone: Vec<String>,
    /// Requests of the same person, who cannot decide about them.
    pub own: Vec<String>,
    /// They lack a text by now, such as after a change of the default language.
    pub unfinished: Vec<String>,
}

/// List what waits for an approval, or was rejected.
#[vespera::route(get, tags = ["posts"])]
pub async fn list_reviews(
    Extension(db): Extension<DatabaseConnection>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListReviewsQuery>,
) -> Result<Json<ListReviewsResponse>, PluginError> {
    current.require_staff()?;
    let state = query.state.unwrap_or_default();
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let in_state = posts::Entity::find().filter(posts::Column::Review.eq(state.stored()));

    let mut counts = BTreeMap::new();
    for post in in_state.clone().all(&db).await? {
        *counts.entry(post.board_id).or_default() += 1;
    }
    let found = match query.board {
        Some(board) => in_state.filter(posts::Column::BoardId.eq(board)),
        None => in_state,
    };
    let found = match state {
        ReviewState::Requested => found.order_by(posts::Column::ReviewRequestedAt, Order::Desc),
        ReviewState::Rejected => found.order_by(posts::Column::ReviewDecidedAt, Order::Desc),
    };
    let pages = found.order_by(posts::Column::Number, Order::Desc).paginate(&db, page_size);
    let total = pages.num_items().await?;
    let found = pages.fetch_page(page - 1).await?;

    let ids: Vec<_> = found.iter().map(|post| post.entry_id.clone()).collect();
    let copied = find_copies(&db, COLLECTION, &ids).await?;
    let clock = Clock::read(&db).await?;
    let mut edits: HashMap<_, _> = post_edits::Entity::find()
        .filter(post_edits::Column::EntryId.is_in(ids))
        .all(&db)
        .await?
        .into_iter()
        .map(|edit| (edit.entry_id.clone(), edit))
        .collect();
    let (repository, copies) = (repository(db.clone(), images), copies(db, images));
    let mut reviews = vec![];
    for own in found {
        let Some(review) = PostReview::of(&own) else { continue };
        let copy = copied.iter().find(|copy| copy.of == own.entry_id);
        let record = repository.get(&own.entry_id).await?;
        let waits = clock.status_of(&own, &record) == PostStatus::Scheduled;
        let title = match copy {
            Some(copy) => copies.get(&copy.id).await?.title,
            None => record.title,
        };
        let edit = edits.remove(&own.entry_id);
        let kind = if edit.is_some() { ReviewKind::Edit } else { ReviewKind::New };
        let (publish_at, ends_on) =
            edit.map_or((own.publish_at, own.ends_on), |edit| (edit.publish_at, edit.ends_on));
        reviews.push(Review {
            id: own.entry_id,
            number: own.number,
            board_id: own.board_id,
            title,
            kind,
            publish_at: publish_at.map(|time| time.to_rfc3339()),
            ends_on: ends_on.map(|day| day.to_string()),
            scheduled_at: record.published_at.filter(|_| waits),
            review,
        });
    }
    Ok(Json(ListReviewsResponse {
        reviews,
        total,
        page,
        page_size,
        counts,
    }))
}

/// Put posts and changes on the site, each at the time that it has.
///
/// One whose time is over by now is published at once.
#[vespera::route(post, path = "/approve", tags = ["posts"])]
pub async fn approve_reviews(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<ApproveRequest>,
) -> Result<Json<DecideResponse>, PluginError> {
    current.require_staff()?;
    check_count(&request.reviews)?;
    let (repository, copies) = (repository(db.clone(), images), copies(db, images));
    let mut response = DecideResponse::default();
    for asked in request.reviews {
        let mut transaction = events.begin().await?;
        let db = transaction.connection();
        let clock = Clock::read(db).await?;
        let found = open(db, &repository, &asked, &current, &mut response).await?;
        let Some((mut post, record)) = found else { continue };
        match post.check_complete(db, &repository, &copies).await {
            Err(ContentError::Incomplete(_)) => {
                response.unfinished.push(asked.id);
                continue;
            }
            checked => checked?,
        }
        review::approve(&mut post.own, &current.sub);
        let title = record.title.clone();
        let Finished { record, content, removed } = if record.status == ContentStatus::Published {
            let status = clock.status_of(&post.own, &record);
            finish(db, &repository, &clock, &current.sub, &mut post, status).await?
        } else {
            let record = publish(db, &repository, &clock, &current.sub, &mut post).await?;
            let seen = post.is_seen(clock.status_of(&post.own, &record));
            let content = post.tell(repository.snapshot(&record)?, seen);
            post.save(db).await?;
            Finished { record, content, removed: vec![] }
        };
        let step = PostStep {
            published_at: record.published_at,
            ..post.step(&current.sub, title)
        };
        transaction.emit(&ReviewApproved(step)).await?;
        transaction.emit(&ContentSeenChanged { content }).await?;
        transaction.commit().await?;
        remove_files(&storage, removed).await;
        response.decided.push(asked.id);
    }
    Ok(Json(response))
}

/// Send posts and changes back to their writers. Visitors go on to see what they did.
#[vespera::route(post, path = "/reject", tags = ["posts"])]
pub async fn reject_reviews(
    Extension(db): Extension<DatabaseConnection>,
    Extension(events): Extension<EventBus>,
    Extension(images): Extension<Images>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<RejectRequest>,
) -> Result<Json<DecideResponse>, PluginError> {
    current.require_staff()?;
    check_count(&request.reviews)?;
    let reason = request.reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_REASON_LETTERS {
        return Err(PluginError::bad_request(format!(
            "reason must have 1 to {MAX_REASON_LETTERS} characters"
        ))
        .with_code("REASON_REQUIRED"));
    }
    let repository = repository(db, images);
    let mut response = DecideResponse::default();
    for asked in request.reviews {
        let mut transaction = events.begin().await?;
        let db = transaction.connection();
        let found = open(db, &repository, &asked, &current, &mut response).await?;
        let Some((mut post, record)) = found else { continue };
        review::reject(&mut post.own, &current.sub, reason);
        post.save(db).await?;
        let step = PostStep {
            reason: Some(reason.to_string()),
            ..post.step(&current.sub, record.title)
        };
        transaction.emit(&ReviewRejected(step)).await?;
        transaction.commit().await?;
        response.decided.push(asked.id);
    }
    Ok(Json(response))
}

fn check_count(reviews: &[SeenReview]) -> PluginResult<()> {
    if reviews.is_empty() || reviews.len() > MAX_REVIEWS {
        return Err(PluginError::bad_request(format!("Name 1 to {MAX_REVIEWS} reviews")));
    }
    Ok(())
}

/// The post of a request that this person can decide about. The others go to the lists of
/// the response.
async fn open(
    db: &DatabaseTransaction,
    repository: &ContentRepository<PostFields>,
    seen: &SeenReview,
    current: &CurrentUser,
    response: &mut DecideResponse,
) -> PluginResult<Option<(Post, ContentRecord<PostFields>)>> {
    let found = posts::Entity::find()
        .filter(posts::Column::EntryId.eq(&seen.id))
        .filter(posts::Column::Review.eq(ReviewState::Requested.stored()))
        .one(db)
        .await?;
    let asked = found.as_ref().and_then(PostReview::of);
    let Some(asked) = asked.filter(|asked| asked.requested_at == seen.requested_at) else {
        response.gone.push(seen.id.clone());
        return Ok(None);
    };
    if asked.requested_by == current.sub {
        response.own.push(seen.id.clone());
        return Ok(None);
    }
    Post::open(db, repository, &seen.id).await.map(Some)
}
