//! Media library routes mounted at `/api/media`.

use std::io::ErrorKind;

use axum::{
    body::Body,
    extract::Query,
    http::{header, HeaderMap, HeaderValue, Response, StatusCode},
    Extension, Json,
};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use serde::{Deserialize, Serialize};
use tokio_util::io::ReaderStream;
use vespera::{
    multipart::{FieldData, TypedMultipart},
    Schema,
};
use yeollin_plugin::yeollin_core::{contains, media_uses, MediaUse};
use yeollin_plugin::{
    format::{safe_file_name, Format, MediaKind, PDF},
    Authorize, CurrentUser, Event, EventBus, PluginError, PluginResult, RuntimeStorage,
    SettingsStore, StorageError, Trash,
};

use crate::{models::asset, trash::discard, MediaSettings, PLUGIN_NAME};

const DEFAULT_PAGE_SIZE: u64 = 24;
const MAX_PAGE_SIZE: u64 = 100;
const REFERENCE_PREFIX: &str = "media:";
const ID_BYTES: usize = 16;
const MAX_ALT_CHARACTERS: usize = 240;
/// Pattern for the MIME types of images.
const IMAGES: &str = "image/%";

/// One uploaded media object.
#[derive(Clone, Debug, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MediaResponse {
    pub id: String,
    pub reference: String,
    pub original_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub uploaded_by: String,
    pub created_at: String,
    /// Describes an image to people who cannot see it. Content that shows the
    /// image has a description of its own.
    pub alt_text: String,
    pub url: String,
}

impl From<asset::Model> for MediaResponse {
    fn from(model: asset::Model) -> Self {
        let url = format!("/api/media/file?reference={}", model.reference);
        Self {
            id: model.id,
            reference: model.reference,
            original_name: model.original_name,
            mime_type: model.mime_type,
            size_bytes: model.size_bytes,
            uploaded_by: model.uploaded_by,
            created_at: model.created_at.to_rfc3339(),
            alt_text: model.alt_text,
            url,
        }
    }
}

#[derive(Debug, Default, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListMediaQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    /// Part of the file name.
    pub search: Option<String>,
    pub kind: Option<MediaKind>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct ListMediaResponse {
    pub media: Vec<MediaResponse>,
    /// How many files match.
    pub total: u64,
    /// Size of the files that match.
    pub total_bytes: i64,
    pub page: u64,
    pub page_size: u64,
    /// Largest image, which people see before choosing a file.
    pub max_upload_megabytes: u32,
    /// Largest document.
    pub max_document_megabytes: u32,
}

/// Multipart upload contract. A hard cap protects the temporary file before the
/// cap for its kind is checked, which administrators can lower.
#[derive(vespera::Multipart, Schema)]
#[try_from_multipart(strict)]
pub struct UploadMediaRequest {
    #[form_data(limit = "50MiB")]
    pub file: FieldData<vespera::tempfile::NamedTempFile>,
}

#[derive(Debug, Deserialize, Schema)]
pub struct MediaFileQuery {
    pub reference: String,
}

#[derive(Debug, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMediaRequest {
    /// At most 240 characters. Only for images.
    pub alt_text: String,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MediaUsesResponse {
    /// Entries that refer to the file in any of their languages.
    pub uses: Vec<MediaUse>,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteMediaResponse {
    pub success: bool,
    pub deleted_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaUploaded {
    media: MediaResponse,
}

impl Event for MediaUploaded {
    const NAME: &'static str = "media.uploaded";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.media.uploaded_by.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.media.original_name.clone())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaUpdated {
    actor: String,
    media: MediaResponse,
}

impl Event for MediaUpdated {
    const NAME: &'static str = "media.updated";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.media.original_name.clone())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaDeleted {
    actor: String,
    id: String,
    reference: String,
    original_name: String,
}

impl Event for MediaDeleted {
    const NAME: &'static str = "media.deleted";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.original_name.clone())
    }
}

/// List media newest first.
#[vespera::route(get, tags = ["media"])]
pub async fn list_media(
    Extension(db): Extension<DatabaseConnection>,
    Extension(settings): Extension<SettingsStore>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<ListMediaQuery>,
) -> Result<Json<ListMediaResponse>, PluginError> {
    current.require_staff()?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let mut found = asset::Entity::find();
    let search = query.search.as_deref().map(str::trim).unwrap_or_default();
    if !search.is_empty() {
        found = found.filter(contains(asset::Column::OriginalName, search));
    }
    found = match query.kind {
        Some(MediaKind::Image) => found.filter(asset::Column::MimeType.like(IMAGES)),
        Some(MediaKind::Document) => found.filter(asset::Column::MimeType.not_like(IMAGES)),
        None => found,
    };
    let total_bytes = found
        .clone()
        .select_only()
        .column_as(asset::Column::SizeBytes.sum(), "bytes")
        .into_tuple::<Option<i64>>()
        .one(&db)
        .await?
        .flatten()
        .unwrap_or(0);
    let paginator = found
        .order_by(asset::Column::CreatedAt, Order::Desc)
        .paginate(&db, page_size);
    let total = paginator.num_items().await?;
    let media = paginator
        .fetch_page(page - 1)
        .await?
        .into_iter()
        .map(MediaResponse::from)
        .collect();

    let settings = settings.get::<MediaSettings>(PLUGIN_NAME).await?;

    Ok(Json(ListMediaResponse {
        media,
        total,
        total_bytes,
        page,
        page_size,
        max_upload_megabytes: settings.max_upload_megabytes,
        max_document_megabytes: settings.max_document_megabytes,
    }))
}

/// Upload one image or document into the runtime object store.
#[vespera::route(post, tags = ["media"])]
pub async fn upload_media(
    Extension(events): Extension<EventBus>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(settings): Extension<SettingsStore>,
    Extension(current): Extension<CurrentUser>,
    TypedMultipart(upload): TypedMultipart<UploadMediaRequest>,
) -> Result<Json<MediaResponse>, PluginError> {
    current.require_staff()?;
    let settings = settings.get::<MediaSettings>(PLUGIN_NAME).await?;
    let file_path = upload.file.contents.path();
    let metadata = tokio::fs::metadata(file_path).await.map_err(|error| {
        tracing::error!(%error, "Could not inspect multipart temporary file");
        PluginError::internal()
    })?;
    let size_bytes = metadata.len();
    if size_bytes == 0 {
        return Err(PluginError::bad_request("The uploaded file is empty"));
    }

    let format = Format::of_upload(file_path).await?;
    let limit_megabytes = settings.limit_megabytes(format.kind);
    if size_bytes > u64::from(limit_megabytes) * 1024 * 1024 {
        return Err(PluginError::payload_too_large(format!(
            "The file exceeds the configured {limit_megabytes} MiB limit"
        )));
    }
    let mime_type = format.mime;
    if let Some(declared) = upload.file.metadata.content_type.as_deref() {
        let declared = declared.trim().to_ascii_lowercase();
        // Computers have several names for the types of documents.
        let comparable = format.kind == MediaKind::Image || declared.starts_with("image/");
        if comparable && declared != "application/octet-stream" && declared != mime_type {
            return Err(PluginError::unsupported_media_type(format!(
                "Declared MIME type `{declared}` does not match `{mime_type}`"
            )));
        }
    }
    let original_name = safe_file_name(upload.file.metadata.file_name.as_deref());
    let (id, reference) = store_with_new_id(&storage, file_path).await?;
    let stored_size = i64::try_from(size_bytes).map_err(|error| {
        tracing::error!(%error, size_bytes, "Media size does not fit the database type");
        PluginError::internal()
    })?;
    let now = chrono::Utc::now();

    let write: PluginResult<MediaResponse> = async {
        let mut transaction = events.begin().await?;
        let model = asset::ActiveModel {
            id: Set(id.clone()),
            reference: Set(reference.clone()),
            original_name: Set(original_name),
            mime_type: Set(mime_type.to_string()),
            size_bytes: Set(stored_size),
            uploaded_by: Set(current.sub),
            created_at: Set(now.into()),
            alt_text: Set(String::new()),
        }
        .insert(transaction.connection())
        .await?;
        let response = MediaResponse::from(model);
        transaction
            .emit(&MediaUploaded {
                media: response.clone(),
            })
            .await?;
        transaction.commit().await?;
        Ok(response)
    }
    .await;

    match write {
        Ok(response) => Ok(Json(response)),
        Err(error) => {
            if let Err(cleanup_error) = storage.remove_file(PLUGIN_NAME, &id).await {
                tracing::warn!(%cleanup_error, %id, "Could not clean up media after a failed database write");
            }
            Err(error)
        }
    }
}

/// Serve one media object by its stable reference. Browsers and proxies may keep
/// a copy, but ask here every time they show it, so a deleted file is gone.
#[vespera::route(get, path = "/file", tags = ["media"])]
pub async fn serve_media(
    Extension(db): Extension<DatabaseConnection>,
    Extension(storage): Extension<RuntimeStorage>,
    request: HeaderMap,
    Query(query): Query<MediaFileQuery>,
) -> Result<Response<Body>, PluginError> {
    let id = parse_reference(&query.reference)
        .ok_or_else(|| PluginError::not_found("Media not found"))?;
    let Some(model) = asset::Entity::find_by_id(id).one(&db).await? else {
        return Err(PluginError::not_found("Media not found"));
    };

    // The content of an id never changes, so the id says which copy it is.
    let etag = HeaderValue::from_str(&format!("\"{}\"", model.id)).map_err(|error| {
        tracing::error!(%error, id = %model.id, "Stored media ID cannot form an ETag");
        PluginError::internal()
    })?;
    let caching = [
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, no-cache"),
        ),
        (header::ETAG, etag),
    ];
    if has_copy(&request, &model.id) {
        let mut unchanged = Response::new(Body::empty());
        *unchanged.status_mut() = StatusCode::NOT_MODIFIED;
        unchanged.headers_mut().extend(caching);
        return Ok(unchanged);
    }

    let file = match storage.open_file(PLUGIN_NAME, &model.id).await {
        Ok(file) => file,
        Err(StorageError::Io(error)) if error.kind() == ErrorKind::NotFound => {
            tracing::error!(id = %model.id, "Media metadata points to a missing runtime object");
            return Err(PluginError::internal());
        }
        Err(error) => return Err(error.into()),
    };
    let content_type = HeaderValue::from_str(&model.mime_type).map_err(|error| {
        tracing::error!(%error, mime_type = %model.mime_type, "Stored media MIME type is invalid");
        PluginError::internal()
    })?;
    let disposition = HeaderValue::from_str(&disposition(&model)).map_err(|error| {
        tracing::error!(%error, id = %model.id, "Stored media name cannot form a header");
        PluginError::internal()
    })?;
    let mut response = Response::new(Body::from_stream(ReaderStream::new(file)));
    *response.status_mut() = StatusCode::OK;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, content_type);
    headers.insert(header::CONTENT_DISPOSITION, disposition);
    headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&model.size_bytes.to_string()).map_err(|error| {
            tracing::error!(%error, "Stored media size cannot form a header");
            PluginError::internal()
        })?,
    );
    headers.extend(caching);
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}

/// Whether the browser or proxy that asks still has the file with this id.
fn has_copy(request: &HeaderMap, id: &str) -> bool {
    request
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        // Proxies that compress a file mark its tag as weak.
        .map(|tag| tag.trim().trim_start_matches("W/").trim_matches('"'))
        .any(|tag| tag == id)
}

/// Tell what is asked of files, to everyone who uploads or describes them.
#[vespera::route(get, path = "/rules", tags = ["media"])]
pub async fn media_rules(
    Extension(settings): Extension<SettingsStore>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<MediaSettings>, PluginError> {
    current.require_staff()?;
    Ok(Json(settings.get::<MediaSettings>(PLUGIN_NAME).await?))
}

/// Tell the name and size of one file, for content that refers to it.
#[vespera::route(get, path = "/{id}", tags = ["media"])]
pub async fn get_media(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<MediaResponse>, PluginError> {
    current.require_staff()?;
    Ok(Json(find(&db, &id).await?.into()))
}

/// List the content that refers to one file, which breaks if it is deleted.
#[vespera::route(get, path = "/{id}/uses", tags = ["media"])]
pub async fn list_media_uses(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<MediaUsesResponse>, PluginError> {
    current.require_staff()?;
    let model = find(&db, &id).await?;
    Ok(Json(MediaUsesResponse {
        uses: media_uses(&db, &model.reference).await?,
    }))
}

/// Change the alternative text of an image. Content that already shows the
/// image keeps the text it has.
#[vespera::route(patch, path = "/{id}", tags = ["media"])]
pub async fn update_media(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Json(input): Json<UpdateMediaRequest>,
) -> Result<Json<MediaResponse>, PluginError> {
    current.require_staff()?;
    let alt_text = input.alt_text.trim();
    if alt_text.chars().count() > MAX_ALT_CHARACTERS {
        return Err(PluginError::bad_request(format!(
            "altText must be at most {MAX_ALT_CHARACTERS} characters"
        )));
    }

    let mut transaction = events.begin().await?;
    let model = find(transaction.connection(), &id).await?;
    if !model.mime_type.starts_with("image/") {
        return Err(PluginError::bad_request(
            "Only images have an alternative text",
        ));
    }
    let mut active = model.into_active_model();
    active.alt_text = Set(alt_text.to_string());
    let media = MediaResponse::from(active.update(transaction.connection()).await?);
    transaction
        .emit(&MediaUpdated {
            actor: current.sub,
            media: media.clone(),
        })
        .await?;
    transaction.commit().await?;
    Ok(Json(media))
}

/// Delete a file. If the trash keeps it, it can come back for 30 days, and its address
/// finds nothing until then.
#[vespera::route(delete, path = "/{id}", tags = ["media"])]
pub async fn delete_media(
    Extension(events): Extension<EventBus>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(trash): Extension<Trash>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<DeleteMediaResponse>, PluginError> {
    current.require_staff()?;
    if !is_media_id(&id) {
        return Err(PluginError::not_found("Media not found"));
    }

    let mut transaction = events.begin().await?;
    let Some(model) = asset::Entity::find_by_id(&id)
        .one(transaction.connection())
        .await?
    else {
        return Err(PluginError::not_found("Media not found"));
    };
    let deleted = MediaDeleted {
        actor: current.sub,
        id: model.id.clone(),
        reference: model.reference.clone(),
        original_name: model.original_name.clone(),
    };
    discard(transaction.connection(), trash, &deleted.actor, model).await?;
    transaction.emit(&deleted).await?;
    transaction.commit().await?;

    if trash == Trash::Skipped {
        match storage.remove_file(PLUGIN_NAME, &id).await {
            Ok(true) => {}
            Ok(false) => tracing::warn!(%id, "Deleted media metadata had no runtime object"),
            Err(error) => tracing::warn!(%error, %id, "Could not reclaim deleted media object"),
        }
    }

    Ok(Json(DeleteMediaResponse {
        success: true,
        deleted_id: id,
    }))
}

async fn find(db: &impl ConnectionTrait, id: &str) -> PluginResult<asset::Model> {
    asset::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| PluginError::not_found("Media not found"))
}

/// Browsers show images and PDF files themselves and save the others.
fn disposition(model: &asset::Model) -> String {
    let shown = model.mime_type.starts_with("image/") || model.mime_type == PDF.mime;
    let name = match Format::of_mime(&model.mime_type) {
        Some(format) => format.file_name(&model.original_name),
        None => model.original_name.clone(),
    };
    format!(
        "{}; filename*=UTF-8''{}",
        if shown { "inline" } else { "attachment" },
        utf8_percent_encode(&name, NON_ALPHANUMERIC)
    )
}

async fn store_with_new_id(
    storage: &RuntimeStorage,
    source: &std::path::Path,
) -> PluginResult<(String, String)> {
    for _ in 0..3 {
        let id = random_id();
        match storage.store_file(PLUGIN_NAME, &id, source).await {
            Ok(_) => return Ok((id.clone(), format!("{REFERENCE_PREFIX}{id}"))),
            Err(StorageError::AlreadyExists(_)) => continue,
            Err(error) => return Err(error.into()),
        }
    }
    tracing::error!("Could not mint a unique media object ID after three attempts");
    Err(PluginError::internal())
}

fn random_id() -> String {
    use std::fmt::Write;
    rand::random::<[u8; ID_BYTES]>().iter().fold(
        String::with_capacity(ID_BYTES * 2),
        |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        },
    )
}

fn parse_reference(reference: &str) -> Option<&str> {
    let id = reference.strip_prefix(REFERENCE_PREFIX)?;
    is_media_id(id).then_some(id)
}

fn is_media_id(id: &str) -> bool {
    id.len() == ID_BYTES * 2
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::nothing(None, false)]
    #[case::this_file(Some(r#""0123""#), true)]
    #[case::weak(Some(r#"W/"0123""#), true)]
    #[case::one_of_several(Some(r#""4567", "0123""#), true)]
    #[case::other_file(Some(r#""4567""#), false)]
    fn a_kept_copy_is_known_by_its_tag(#[case] tag: Option<&'static str>, #[case] kept: bool) {
        let request: HeaderMap = tag
            .map(|tag| (header::IF_NONE_MATCH, HeaderValue::from_static(tag)))
            .into_iter()
            .collect();
        assert_eq!(has_copy(&request, "0123"), kept);
    }

    #[test]
    fn references_are_canonical_and_path_free() {
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(parse_reference(&format!("media:{id}")), Some(id));
        for invalid in [
            id,
            "media:0123",
            "media:0123456789ABCDEF0123456789ABCDEF",
            "media:../../etc/passwd.............",
            "other:0123456789abcdef0123456789abcdef",
        ] {
            assert_eq!(parse_reference(invalid), None, "accepted `{invalid}`");
        }
    }
}
