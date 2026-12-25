//! site plugin routes, mounted under the plugin API namespace.

use std::collections::BTreeMap;

use axum::{
    body::Body,
    extract::{Path, Query},
    http::{header, HeaderValue, Response},
    Extension, Json,
};
use serde::{Deserialize, Serialize};
use tokio_util::io::ReaderStream;
use vespera::{
    multipart::{FieldData, TypedMultipart},
    Schema,
};
use yeollin_plugin::{
    format::safe_file_name,
    sea_orm::DatabaseConnection,
    yeollin_core::{
        count_content_in_trash, language_progress, ContentCollections, ContentLanguage, ContentLanguages, LanguageProgress,
    },
    Authorize, CurrentUser, EventBus, NameTables, PluginError, RuntimeStorage, SettingChange, SettingsChanged,
    SettingsStore, StorageError, Trash,
};

use crate::{
    logo::{measure, Background, Logo, Logos},
    SiteSettings, PLUGIN_NAME, TITLES,
};

fn address(logo: &Logo) -> String {
    format!("/api/site/logo?id={}", logo.id)
}

/// A logo as the browser needs it.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicLogo {
    /// Another one for every file.
    pub url: String,
    pub width: u32,
    pub height: u32,
}

impl From<Logo> for PublicLogo {
    fn from(logo: Logo) -> Self {
        Self {
            url: address(&logo),
            width: logo.width,
            height: logo.height,
        }
    }
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicSite {
    /// In the language asked for.
    pub name: String,
    /// By language, without those that have none of their own.
    pub names: BTreeMap<String, String>,
    /// What the admin calls itself. Empty to call it after the site.
    pub admin_name: String,
    pub default_locale: String,
    /// The others that visitors can choose.
    pub languages: Vec<ContentLanguage>,
    pub time_zone: String,
    /// For light backgrounds. One logo stands in for both if there is no other.
    pub logo_light: Option<PublicLogo>,
    /// For dark backgrounds.
    pub logo_dark: Option<PublicLogo>,
    /// The language asked for, or the default one if visitors cannot choose that. It has
    /// `name`, `info`, and `search`. The default language stands in for what is empty.
    pub locale: String,
    pub info: PublicSiteInfo,
    pub search: PublicSiteSearch,
}

/// For the footer and for pages about the organization. Whatever nobody has written is
/// empty.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PublicSiteInfo {
    /// The organization or company behind the site.
    pub organization: String,
    pub representative: String,
    /// Such as `123-45-67890`.
    pub registration_number: String,
    pub address: String,
    pub phone: String,
    pub fax: String,
    pub email: String,
    pub copyright: String,
    /// Anything else. It can have several lines.
    pub note: String,
}

/// For search engines, on pages without a title or a description of their own.
#[derive(Debug, Serialize, Schema)]
pub struct PublicSiteSearch {
    /// The name of the site if nobody has written one.
    pub title: String,
    pub description: String,
}

#[derive(Debug, Deserialize, Schema)]
pub struct PublicSiteQuery {
    /// Language code. The default language when left out.
    pub locale: Option<String>,
}

/// Site identity for anyone, including the sign-in page
#[vespera::route(get, path = "/public", tags = ["site"])]
pub async fn public_site(
    Extension(db): Extension<DatabaseConnection>,
    Extension(settings): Extension<SettingsStore>,
    Query(query): Query<PublicSiteQuery>,
) -> Result<Json<PublicSite>, PluginError> {
    let mut site = settings.get::<SiteSettings>(PLUGIN_NAME).await?;
    let default = site.default_locale.clone();
    site.languages.retain(|language| language.public && language.code != default);
    let is_public =
        |code: &String| *code == default || site.languages.iter().any(|other| other.code == *code);
    let locale = query.locale.filter(is_public).unwrap_or_else(|| default.clone());
    let names = site.texts.iter().filter(|(code, texts)| is_public(code) && !texts.name.is_empty());
    let names = names.map(|(code, texts)| (code.clone(), texts.name.clone())).collect();
    let texts = site.texts_in(&locale);
    let contact = site.contact;
    let logos = Logos::load(&db).await?;
    Ok(Json(PublicSite {
        name: texts.name,
        names,
        admin_name: site.admin_name,
        default_locale: site.default_locale,
        languages: site.languages,
        time_zone: site.time_zone,
        logo_light: logos.light.map(PublicLogo::from),
        logo_dark: logos.dark.map(PublicLogo::from),
        locale,
        info: PublicSiteInfo {
            organization: texts.organization,
            representative: texts.representative,
            registration_number: contact.registration_number,
            address: texts.address,
            phone: contact.phone,
            fax: contact.fax,
            email: contact.email,
            copyright: texts.copyright,
            note: texts.note,
        },
        search: PublicSiteSearch {
            title: texts.search_title,
            description: texts.search_description,
        },
    }))
}

/// Codes of every content language, the default one first. Unlike the public
/// answer, it has those that visitors cannot see yet.
#[vespera::route(get, path = "/languages", tags = ["site"])]
pub async fn site_languages(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<Vec<String>>, PluginError> {
    current.require_staff()?;
    Ok(Json(ContentLanguages::load(&db).await?.codes()))
}

/// A logo as administrators uploaded it.
#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LogoResponse {
    pub url: String,
    pub file_name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LogosResponse {
    pub light: Option<LogoResponse>,
    pub dark: Option<LogoResponse>,
}

impl From<Logos> for LogosResponse {
    fn from(Logos { light, dark }: Logos) -> Self {
        let [light, dark] = [light, dark].map(|logo| {
            logo.map(|logo| LogoResponse {
                url: address(&logo),
                file_name: logo.file_name,
                size_bytes: logo.size_bytes,
            })
        });
        Self { light, dark }
    }
}

#[derive(Debug, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct LanguagesProgressResponse {
    /// The default language first. Has those that were taken off the site as well, if
    /// something is written in them.
    pub languages: Vec<LanguageProgress>,
    /// Entries that can come back from the trash, in whatever language.
    pub entries_in_trash: u64,
    /// Codes of the languages that would take over names, or what the site says about
    /// itself, from the default one if they became it.
    pub lacking: Vec<String>,
}

/// How much of the content there is in each language
#[vespera::route(get, path = "/languages/progress", tags = ["site"])]
pub async fn progress_of_languages(
    Extension(db): Extension<DatabaseConnection>,
    Extension(collections): Extension<ContentCollections>,
    Extension(trash): Extension<Trash>,
    Extension(names): Extension<NameTables>,
    Extension(settings): Extension<SettingsStore>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<LanguagesProgressResponse>, PluginError> {
    current.require_role("admin")?;
    let site = settings.get::<SiteSettings>(PLUGIN_NAME).await?;
    let languages = language_progress(&db, &collections, trash).await?;
    let mut lacking = vec![];
    for code in languages.iter().map(|language| &language.code) {
        if *code != site.default_locale && (site.lacks(code) || names.lack(&db, code).await?) {
            lacking.push(code.clone());
        }
    }
    Ok(Json(LanguagesProgressResponse {
        languages,
        lacking,
        entries_in_trash: match trash {
            Trash::Kept => count_content_in_trash(&db).await?,
            Trash::Skipped => 0,
        },
    }))
}

/// The logos with their file names, for administrators
#[vespera::route(get, path = "/logos", tags = ["site"])]
pub async fn site_logos(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<LogosResponse>, PluginError> {
    current.require_role("admin")?;
    Ok(Json(Logos::load(&db).await?.into()))
}

/// One PNG image of at most 2 MB, at least 80 pixels high.
#[derive(vespera::Multipart, Schema)]
#[try_from_multipart(strict)]
pub struct UploadLogoRequest {
    // Somewhat more than allowed, so that a larger file gets an answer that says why.
    #[form_data(limit = "4MiB")]
    pub file: FieldData<vespera::tempfile::NamedTempFile>,
}

/// Show a logo on one kind of background, in place of the one before
#[vespera::route(put, path = "/logos/{background}", tags = ["site"])]
pub async fn upload_logo(
    Extension(events): Extension<EventBus>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Path(background): Path<Background>,
    TypedMultipart(upload): TypedMultipart<UploadLogoRequest>,
) -> Result<Json<LogosResponse>, PluginError> {
    current.require_role("admin")?;
    let file = upload.file.contents.path();
    let size_bytes = tokio::fs::metadata(file).await.map_err(StorageError::from)?.len();
    let (width, height) = measure(file, size_bytes).await?;
    let logo = Logo {
        id: format!("{:032x}", rand::random::<u128>()),
        file_name: safe_file_name(upload.file.metadata.file_name.as_deref()),
        size_bytes,
        width,
        height,
    };
    storage.store_file(PLUGIN_NAME, &logo.id, file).await?;

    let id = logo.id.clone();
    let changed = change(&events, &storage, current.sub, background, Some(logo)).await;
    if changed.is_err() {
        forget(&storage, &id).await;
    }
    Ok(Json(changed?.into()))
}

/// Go without a logo of its own on one kind of background
#[vespera::route(delete, path = "/logos/{background}", tags = ["site"])]
pub async fn delete_logo(
    Extension(events): Extension<EventBus>,
    Extension(storage): Extension<RuntimeStorage>,
    Extension(current): Extension<CurrentUser>,
    Path(background): Path<Background>,
) -> Result<Json<LogosResponse>, PluginError> {
    current.require_role("admin")?;
    let logos = change(&events, &storage, current.sub, background, None).await?;
    Ok(Json(logos.into()))
}

async fn change(
    events: &EventBus,
    storage: &RuntimeStorage,
    by: String,
    background: Background,
    logo: Option<Logo>,
) -> Result<Logos, PluginError> {
    let mut transaction = events.begin().await?;
    let mut logos = Logos::load(transaction.connection()).await?;
    let name = |logo: &Option<Logo>| {
        logo.as_ref().map(|logo| logo.file_name.clone()).unwrap_or_default().into()
    };
    let after = name(&logo);
    let gone = logos.replace(background, logo);
    if gone.is_none() && after == "" {
        return Ok(logos);
    }
    logos.save(transaction.connection()).await?;
    transaction
        .emit(&SettingsChanged {
            plugin: PLUGIN_NAME.to_string(),
            titles: TITLES.map(str::to_string).to_vec(),
            by,
            changes: vec![SettingChange {
                key: background.key().to_string(),
                before: name(&gone),
                after,
            }],
        })
        .await?;
    transaction.commit().await?;
    // Nothing leads to the old file any more.
    if let Some(gone) = gone {
        forget(storage, &gone.id).await;
    }
    Ok(logos)
}

async fn forget(storage: &RuntimeStorage, id: &str) {
    if let Err(error) = storage.remove_file(PLUGIN_NAME, id).await {
        tracing::warn!(%error, %id, "Could not remove the file of an old logo");
    }
}

#[derive(Debug, Deserialize, Schema)]
pub struct LogoQuery {
    pub id: String,
}

/// The image of a logo that is in use
#[vespera::route(get, path = "/logo", tags = ["site"])]
pub async fn serve_logo(
    Extension(db): Extension<DatabaseConnection>,
    Extension(storage): Extension<RuntimeStorage>,
    Query(LogoQuery { id }): Query<LogoQuery>,
) -> Result<Response<Body>, PluginError> {
    let missing = || PluginError::not_found("No such logo");
    if !Logos::load(&db).await?.has(&id) {
        return Err(missing());
    }
    let file = match storage.open_file(PLUGIN_NAME, &id).await {
        Ok(file) => file,
        Err(StorageError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            tracing::error!(%id, "The file of a logo is missing");
            return Err(missing());
        }
        Err(error) => return Err(error.into()),
    };
    let mut response = Response::new(Body::from_stream(ReaderStream::new(file)));
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, "image/png"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        // Another file has another address.
        (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    Ok(response)
}
