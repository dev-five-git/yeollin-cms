//! What people choose for a post besides its content.

use chrono::NaiveDate;
use sea_orm::prelude::DateTimeWithTimeZone;
use yeollin_plugin::{PluginError, PluginResult};

use crate::{board::Board, models::posts, visibility::Clock};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Options {
    pub category_id: Option<String>,
    pub pinned: bool,
    /// Nothing for at once.
    pub publish_at: Option<DateTimeWithTimeZone>,
    /// Nothing if it stays.
    pub ends_on: Option<NaiveDate>,
}

/// As they were sent. What is left out stays, and an empty text removes the value.
#[derive(Debug, Default)]
pub(crate) struct OptionChanges {
    pub category_id: Option<String>,
    pub pinned: Option<bool>,
    pub publish_at: Option<String>,
    pub ends_on: Option<String>,
}

impl Options {
    pub fn of(own: &posts::Model) -> Self {
        Self {
            category_id: own.category_id.clone(),
            pinned: own.pinned,
            publish_at: own.publish_at,
            ends_on: own.ends_on,
        }
    }

    /// Values that stay as they are may be past, or no longer fit the board.
    pub fn change(
        mut self,
        changes: OptionChanges,
        board: &Board,
        clock: &Clock,
    ) -> PluginResult<Self> {
        let before = self.clone();
        if let Some(category) = changes.category_id {
            self.category_id = board.category(category)?;
        }
        if let Some(pinned) = changes.pinned {
            self.pinned = pinned;
        }
        if let Some(time) = changes.publish_at {
            self.publish_at = read(&time, |time| clock.moment(time).map(Into::into))?;
        }
        if let Some(day) = changes.ends_on {
            self.ends_on = read(&day, str::parse)?;
        }
        let starts_elsewhere = self.publish_at != before.publish_at;
        let ends_elsewhere = self.ends_on != before.ends_on;
        if starts_elsewhere {
            self.check_start(clock)?;
        }
        if ends_elsewhere && !board.board.periods_enabled && before.ends_on.is_none() {
            return Err(PluginError::bad_request("Posts of this board do not end")
                .with_code("PERIODS_DISABLED"));
        }
        // Nobody would ever see a post that starts after its last day.
        if starts_elsewhere || ends_elsewhere {
            self.check_end(clock)?;
        }
        Ok(self)
    }

    /// Nobody can plan something for the past.
    pub fn check_start(&self, clock: &Clock) -> PluginResult<()> {
        if self.publish_at.is_some_and(|time| time <= clock.now) {
            return Err(PluginError::bad_request("publishAt must be later than now")
                .with_code("PAST_TIME"));
        }
        Ok(())
    }

    /// The last day may be the first one, but not a day before it.
    pub fn check_end(&self, clock: &Clock) -> PluginResult<()> {
        let start = self.publish_at.map_or(clock.now, |time| time.to_utc().max(clock.now));
        if self.ends_on.is_some_and(|last| last < clock.day_of(start)) {
            return Err(PluginError::bad_request("endsOn must not be before the first day")
                .with_code("END_TOO_EARLY"));
        }
        Ok(())
    }

    pub fn put(self, own: &mut posts::Model, actor: &str) {
        own.category_id = self.category_id;
        own.pinned = self.pinned;
        own.publish_at = self.publish_at;
        own.ends_on = self.ends_on;
        own.options_edit += 1;
        own.options_edited_at = Some(chrono::Utc::now().into());
        own.options_edited_by = Some(actor.to_string());
    }
}

fn read<T>(
    text: &str,
    parse: impl FnOnce(&str) -> Result<T, chrono::ParseError>,
) -> PluginResult<Option<T>> {
    match text.trim() {
        "" => Ok(None),
        text => parse(text)
            .map(Some)
            .map_err(|error| PluginError::bad_request(format!("`{text}` is no time: {error}"))),
    }
}
