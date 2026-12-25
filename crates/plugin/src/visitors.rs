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

/// Tells who sends a request of the public API.
#[derive(Clone, Copy, Default)]
pub struct Visitors(Option<FindVisitor>);

impl Visitors {
    pub fn new(find: Option<FindVisitor>) -> Self {
        Self(find)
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
            Some(find) => find(db, headers).await,
            None => Ok(None),
        }
    }
}
