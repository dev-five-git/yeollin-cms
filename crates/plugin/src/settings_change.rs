//! What a plugin gets to see of a change of its settings.

use yeollin_core::{ContentCollections, EventTransaction, Trash};

use crate::NameTables;

/// A change on its way into the database, for `settings_check`.
///
/// Refusing it, or failing, takes back everything that the check has written in the
/// transaction.
pub struct SettingsChange<'a, T> {
    pub transaction: &'a mut EventTransaction,
    /// What is stored now.
    pub before: &'a T,
    /// What will be. The check can complete it.
    pub after: &'a mut T,
    pub collections: &'a ContentCollections,
    pub trash: Trash,
    pub names: &'a NameTables,
}
