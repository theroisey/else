//! Calendar "today" in the configured timezone.

use chrono::{NaiveDate, Utc};

use crate::config::Config;

pub fn today(config: &Config) -> NaiveDate {
    Utc::now().with_timezone(&config.timezone).date_naive()
}
