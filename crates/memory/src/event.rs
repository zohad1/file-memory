use serde::{Deserialize, Serialize};

/// Something that happened to a file. Events are never changed. If a version is no longer needed,
/// another event says so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: u64,
    /// Milliseconds since 1970, when it was noticed.
    pub time: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
    #[serde(flatten)]
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "lowercase")]
pub enum What {
    Saved {
        size: u64,
        /// Milliseconds since 1970, as the file says it.
        modified: i64,
        /// Fingerprints of its pieces, in their order.
        pieces: Vec<String>,
        /// The path that it had before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
    },
    Gone {
        /// The path that it has now, if it was only moved.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
    },
    /// So many files changed in a short time that a program may be destroying them.
    Alarm {
        /// Milliseconds since 1970, when the first of these changes was noticed.
        since: i64,
    },
    /// Somebody has looked at an alarm, and it was fine.
    Calm { alarm: u64 },
    /// These versions are no longer needed.
    Forget { ids: Vec<u64> },
}
