//! Dashboard widgets that plugins contribute.
//!
//! A plugin declares what a widget is called and how to load its data. The
//! `dashboard` plugin arranges the widgets and serves them one at a time, so a
//! slow or failing one never holds up the rest.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use sea_orm::DatabaseConnection;
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_core::{SiteBackups, Trash};

/// The same text in every language of the admin.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, Schema)]
pub struct WidgetText {
    pub en: String,
    pub ko: String,
}

impl WidgetText {
    pub fn new(en: impl Into<String>, ko: impl Into<String>) -> Self {
        Self {
            en: en.into(),
            ko: ko.into(),
        }
    }
}

/// How many there are of something, such as unread responses.
#[derive(Clone, Debug, PartialEq, Serialize, Schema)]
pub struct NumberData {
    pub value: f64,
    pub unit: WidgetText,
    /// What the number covers, such as "today".
    pub note: Option<WidgetText>,
}

/// Something counted per day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
pub struct ChartData {
    /// What is counted, such as "form responses".
    pub subject: WidgetText,
    pub unit: WidgetText,
    /// What people should know about the count, such as what it leaves out.
    pub note: Option<WidgetText>,
    /// One entry for every day asked for, oldest first.
    pub days: Vec<DayCount>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Schema)]
pub struct DayCount {
    /// Calendar date, such as `2026-12-23`.
    pub date: String,
    pub count: u64,
}

/// Consecutive days in the time zone of the site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayRange {
    /// Start of every day, oldest first.
    starts: Vec<(chrono::NaiveDate, chrono::DateTime<chrono::Utc>)>,
    until: chrono::DateTime<chrono::Utc>,
}

impl DayRange {
    /// `until` is the moment the last day ends.
    pub fn new(
        starts: Vec<(chrono::NaiveDate, chrono::DateTime<chrono::Utc>)>,
        until: chrono::DateTime<chrono::Utc>,
    ) -> Self {
        Self { starts, until }
    }

    /// Nothing before this moment belongs to the range.
    pub fn since(&self) -> chrono::DateTime<chrono::Utc> {
        self.starts.first().map_or(self.until, |(_, start)| *start)
    }

    /// This moment and everything after it no longer belong to the range.
    pub fn until(&self) -> chrono::DateTime<chrono::Utc> {
        self.until
    }

    /// Count moments per day. Days without any are part of the result.
    pub fn count(
        &self,
        moments: impl IntoIterator<Item = chrono::DateTime<chrono::FixedOffset>>,
    ) -> Vec<DayCount> {
        let mut counts = vec![0; self.starts.len()];
        for moment in moments.into_iter().filter(|moment| *moment < self.until) {
            let later = self.starts.partition_point(|(_, start)| *start <= moment);
            if let Some(day) = later.checked_sub(1) {
                counts[day] += 1;
            }
        }
        self.starts
            .iter()
            .zip(counts)
            .map(|((date, _), count)| DayCount {
                date: date.to_string(),
                count,
            })
            .collect()
    }
}

/// Something that a chart adds up, such as a board, with what it contributes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetPart {
    pub id: String,
    pub name: WidgetText,
    /// The same days as in the chart.
    pub days: Vec<DayCount>,
}

/// What a widget can load its data from.
#[derive(Clone)]
pub struct WidgetContext {
    pub db: DatabaseConnection,
    /// Only today for a number, in the time zone of the site.
    pub days: DayRange,
    /// Whether what people delete can come back, so whether to speak of the trash.
    pub trash: Trash,
    /// Of a site whose database is a file.
    pub backups: Option<SiteBackups>,
}

/// A function of a plugin that looks something up.
pub(crate) type Ask<Input, Output> = Arc<
    dyn Fn(Input) -> Pin<Box<dyn Future<Output = anyhow::Result<Output>> + Send>> + Send + Sync,
>;

type Load<Output> = Ask<WidgetContext, Output>;

#[derive(Clone)]
pub enum WidgetSource {
    Number(Load<NumberData>),
    Chart(Load<ChartData>),
}

/// One widget as its plugin declares it.
#[derive(Clone)]
pub struct Widget {
    id: &'static str,
    title: WidgetText,
    path: Option<&'static str>,
    admin_only: bool,
    shown: bool,
    condition: Option<Ask<DatabaseConnection, bool>>,
    parts: Option<(WidgetText, Load<Vec<WidgetPart>>)>,
    source: WidgetSource,
}

impl Widget {
    /// A number that leads to the list behind it.
    ///
    /// It shows up at the end of the dashboard as soon as the plugin is
    /// installed; see [`Self::hidden`].
    pub fn number<F, Fut>(id: &'static str, title: WidgetText, path: &'static str, load: F) -> Self
    where
        F: Fn(WidgetContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<NumberData>> + Send + 'static,
    {
        Self {
            id,
            title,
            path: Some(path),
            admin_only: false,
            shown: true,
            condition: None,
            parts: None,
            source: WidgetSource::Number(Arc::new(move |context| Box::pin(load(context)))),
        }
    }

    /// A trend over a period. An administrator has to turn it on.
    ///
    /// `load` must return one entry for every day of the range; see
    /// [`DayRange::count`].
    pub fn chart<F, Fut>(id: &'static str, title: WidgetText, load: F) -> Self
    where
        F: Fn(WidgetContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<ChartData>> + Send + 'static,
    {
        Self {
            id,
            title,
            path: None,
            admin_only: false,
            shown: false,
            condition: None,
            parts: None,
            source: WidgetSource::Chart(Arc::new(move |context| Box::pin(load(context)))),
        }
    }

    /// Leave it to an administrator to turn the widget on.
    #[must_use]
    pub fn hidden(mut self) -> Self {
        self.shown = false;
        self
    }

    /// Only for administrators, like the pages it takes its data from.
    #[must_use]
    pub fn admin_only(mut self) -> Self {
        self.admin_only = true;
        self
    }

    /// Offer the widget only while this is true, such as while there is a board that
    /// needs approvals. Its place on the dashboard is kept in the meantime.
    #[must_use]
    pub fn only_if<F, Fut>(mut self, condition: F) -> Self
    where
        F: Fn(DatabaseConnection) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<bool>> + Send + 'static,
    {
        self.condition = Some(Arc::new(move |db| Box::pin(condition(db))));
        self
    }

    /// Let people see on the details page of a chart what each of its parts contributes.
    ///
    /// `title` says what one of them is, such as "board". `load` returns all of them in
    /// the order in which people know them, also those that contribute nothing.
    #[must_use]
    pub fn parts<F, Fut>(mut self, title: WidgetText, load: F) -> Self
    where
        F: Fn(WidgetContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<Vec<WidgetPart>>> + Send + 'static,
    {
        self.parts = Some((title, Arc::new(move |context| Box::pin(load(context)))));
        self
    }

    /// Whether the plugin offers it at the moment.
    pub async fn is_offered(&self, db: &DatabaseConnection) -> anyhow::Result<bool> {
        match &self.condition {
            Some(condition) => condition(db.clone()).await,
            None => Ok(true),
        }
    }

    /// What a part is, and all of them, if the chart has some.
    pub async fn load_parts(
        &self,
        context: WidgetContext,
    ) -> anyhow::Result<Option<(WidgetText, Vec<WidgetPart>)>> {
        let Some((title, load)) = &self.parts else {
            return Ok(None);
        };
        Ok(Some((title.clone(), load(context).await?)))
    }

    pub fn title(&self) -> &WidgetText {
        &self.title
    }

    /// Page of the admin with the list behind a number.
    pub fn path(&self) -> Option<&'static str> {
        self.path
    }

    pub fn is_admin_only(&self) -> bool {
        self.admin_only
    }

    /// Whether it shows before anyone has arranged the dashboard.
    pub fn is_shown_at_first(&self) -> bool {
        self.shown
    }

    pub fn source(&self) -> &WidgetSource {
        &self.source
    }
}

/// A widget together with the plugin it came from.
#[derive(Clone)]
pub struct InstalledWidget {
    /// `<plugin>.<widget>`, unique in the application.
    pub id: String,
    pub plugin: &'static str,
    pub widget: Widget,
}

/// Every widget of the installed plugins, in the order they were registered.
#[derive(Clone, Default)]
pub struct WidgetRegistry(Arc<Vec<InstalledWidget>>);

impl WidgetRegistry {
    /// # Panics
    ///
    /// When a plugin declares the same id twice.
    pub fn new(widgets: impl IntoIterator<Item = (&'static str, Widget)>) -> Self {
        let mut installed: Vec<InstalledWidget> = vec![];
        for (plugin, widget) in widgets {
            let id = format!("{plugin}.{}", widget.id);
            assert!(
                installed.iter().all(|other| other.id != id),
                "dashboard widget `{id}` is declared twice"
            );
            installed.push(InstalledWidget { id, plugin, widget });
        }
        Self(Arc::new(installed))
    }

    pub fn iter(&self) -> impl Iterator<Item = &InstalledWidget> {
        self.0.iter()
    }

    pub fn get(&self, id: &str) -> Option<&InstalledWidget> {
        self.0.iter().find(|widget| widget.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(value: &str) -> chrono::DateTime<chrono::FixedOffset> {
        chrono::DateTime::parse_from_rfc3339(value).unwrap()
    }

    #[test]
    fn moments_fall_into_the_days_of_the_site() {
        // Midnight in Seoul is 15:00 UTC the day before.
        let day = |day, start| {
            (
                chrono::NaiveDate::from_ymd_opt(2026, 12, day).unwrap(),
                moment(start).to_utc(),
            )
        };
        let range = DayRange::new(
            vec![
                day(22, "2026-12-21T15:00:00Z"),
                day(23, "2026-12-22T15:00:00Z"),
            ],
            moment("2026-12-23T15:00:00Z").to_utc(),
        );

        let counted = range.count([
            moment("2026-12-21T14:59:59Z"),
            moment("2026-12-21T15:00:00Z"),
            moment("2026-12-22T14:59:59Z"),
            moment("2026-12-23T00:10:00+09:00"),
            moment("2026-12-23T15:00:00Z"),
        ]);

        let counts: Vec<_> = counted.iter().map(|day| (&*day.date, day.count)).collect();
        assert_eq!(counts, [("2026-12-22", 2), ("2026-12-23", 1)]);
    }

    #[test]
    #[should_panic(expected = "declared twice")]
    fn an_id_belongs_to_one_widget() {
        let widget = || {
            Widget::number(
                "new",
                WidgetText::new("New", "새"),
                "/x",
                |_| async { anyhow::bail!("unused") },
            )
        };
        WidgetRegistry::new([("forms", widget()), ("forms", widget())]);
    }
}
