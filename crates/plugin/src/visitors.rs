//! Visitors of the site who have signed in there.
//!
//! One plugin of the application may know them. Others ask [`Visitors`] who sends a request,
//! and work without that plugin as if nobody ever signed in.

use std::{future::Future, pin::Pin};

use axum::http::HeaderMap;
use sea_orm::DatabaseConnection;

use crate::PluginError;

/// Finds the random ID of whoever sends a request. Nothing for requests that do not say so,
/// and an error for those whose session is over: nobody should believe to be known when that
/// is not so.
pub type FindVisitor = for<'a> fn(
    &'a DatabaseConnection,
    &'a HeaderMap,
) -> Pin<
    Box<dyn Future<Output = Result<Option<String>, PluginError>> + Send + 'a>,
>;

/// Says to administrators whom an ID belongs to. Nothing if the person is gone.
pub type ShowVisitor = for<'a> fn(
    &'a DatabaseConnection,
    &'a str,
) -> Pin<
    Box<dyn Future<Output = Result<Option<ShownVisitor>, PluginError>> + Send + 'a>,
>;

/// A visitor on the screens of other plugins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownVisitor {
    /// The username, or else the name without its middle. Nothing if there is neither. It is on
    /// screens that do not show how to reach the person, so it is never an address.
    pub name: Option<String>,
    /// Address of the person in the admin, such as `/members?id=…`.
    pub page: String,
}

/// What the plugin that knows them does for the others.
#[derive(Clone, Copy)]
pub struct VisitorBook {
    pub find: FindVisitor,
    pub show: ShowVisitor,
}

/// Tells who sends a request of the public API, and who that is.
#[derive(Clone, Copy, Default)]
pub struct Visitors(Option<VisitorBook>);

impl Visitors {
    pub fn new(book: Option<VisitorBook>) -> Self {
        Self(book)
    }

    /// Whether anyone can sign in on the site.
    pub fn can_sign_in(&self) -> bool {
        self.0.is_some()
    }

    /// See [`FindVisitor`].
    pub async fn find(
        &self,
        db: &DatabaseConnection,
        headers: &HeaderMap,
    ) -> Result<Option<String>, PluginError> {
        match self.0 {
            Some(book) => (book.find)(db, headers).await,
            None => Ok(None),
        }
    }

    /// See [`ShowVisitor`].
    pub async fn show(
        &self,
        db: &DatabaseConnection,
        id: &str,
    ) -> Result<Option<ShownVisitor>, PluginError> {
        match self.0 {
            Some(book) => (book.show)(db, id).await,
            None => Ok(None),
        }
    }
}
