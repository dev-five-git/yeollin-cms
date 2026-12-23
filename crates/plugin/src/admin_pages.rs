//! Addresses that belong to the admin itself.

use std::sync::Arc;

/// Every page of the admin, from the framework, the application, and its plugins.
///
/// Requests carry it as an extension, so a plugin that gives out addresses can
/// keep clear of them.
#[derive(Clone, Debug, Default)]
pub struct AdminPages(Arc<[String]>);

impl AdminPages {
    pub fn new(paths: impl IntoIterator<Item = String>) -> Self {
        Self(paths.into_iter().collect())
    }

    /// Whether the admin has a page at `path`. A dynamic segment such as `[id]`
    /// stands for any single segment.
    pub fn contains(&self, path: &str) -> bool {
        self.0.iter().any(|page| {
            let mut page = segments(page);
            let mut path = segments(path);
            loop {
                match (page.next(), path.next()) {
                    (None, None) => return true,
                    (Some(own), Some(asked)) if own == asked || own.starts_with('[') => {}
                    _ => return false,
                }
            }
        })
    }
}

fn segments(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|segment| !segment.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_match_as_a_whole() {
        let pages = AdminPages::new(["/", "/signin", "/reports/[id]"].map(String::from));
        for path in ["/", "/signin", "/signin/", "/reports/7"] {
            assert!(pages.contains(path), "{path}");
        }
        for path in ["/sign", "/signin/old", "/reports", "/reports/7/print"] {
            assert!(!pages.contains(path), "{path}");
        }
    }
}
