use crate::event::{Event, What};
use serde::{Deserialize, Serialize};

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

/// Which versions are kept. The last one of each file always is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Days in which every version stays.
    pub all: i64,
    /// Days in which the last version of each hour stays. After that it is the last of each day.
    pub hourly: i64,
    /// Days until a deleted file is forgotten.
    pub gone: i64,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            all: 7,
            hourly: 60,
            gone: 365,
        }
    }
}

impl Rule {
    /// The versions of one file that are no longer needed. `alarms` are the times of alarms that
    /// nobody has looked at yet: what was there before them stays.
    pub fn to_forget(&self, versions: &[Event], now: i64, alarms: &[i64]) -> Vec<u64> {
        let Some(last) = versions.last() else {
            return Vec::new();
        };
        let mut old = Vec::new();
        let gone = matches!(last.what, What::Gone { .. });
        if gone && alarms.is_empty() && now - last.time > self.gone * DAY {
            return versions.iter().map(|one| one.id).collect();
        }
        for (one, next) in versions.iter().zip(&versions[1..]) {
            if !matches!(one.what, What::Saved { .. }) {
                continue;
            }
            let age = now - one.time;
            let part = match age {
                _ if age < self.all * DAY => continue,
                _ if age < self.hourly * DAY => HOUR,
                _ => DAY,
            };
            let same_part = one.time.div_euclid(part) == next.time.div_euclid(part);
            let before_alarm = alarms
                .iter()
                .any(|&alarm| one.time < alarm && next.time >= alarm);
            // The last version before it was deleted is the one that somebody will look for.
            if same_part && !before_alarm && matches!(next.what, What::Saved { .. }) {
                old.push(one.id);
            }
        }
        old
    }
}
