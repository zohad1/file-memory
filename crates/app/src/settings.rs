use memory::Rule;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Folders whose files are kept.
    pub folders: Vec<String>,
    /// Where the memory is, and a second place for the same, such as a USB drive.
    pub place: Option<String>,
    pub second: Option<String>,
    /// Names of folders that are left out, wherever they are.
    pub skip: Vec<String>,
    /// Bytes. Larger files are left out.
    pub largest: u64,
    pub rule: Rule,
}

impl Default for Settings {
    fn default() -> Self {
        let skip = "node_modules .git .venv __pycache__ target $RECYCLE.BIN AppData";
        Self {
            folders: Vec::new(),
            place: None,
            second: None,
            skip: skip.split(' ').map(str::to_owned).collect(),
            largest: 2 << 30,
            rule: Rule::default(),
        }
    }
}

const NAME: &str = "settings.json";

impl Settings {
    pub fn read(home: &Path) -> Self {
        let text = fs::read(home.join(NAME)).unwrap_or_default();
        serde_json::from_slice(&text).unwrap_or_default()
    }

    pub fn write(&self, home: &Path) -> io::Result<()> {
        let draft = home.join("settings.draft");
        fs::write(&draft, serde_json::to_vec_pretty(self)?)?;
        fs::rename(draft, home.join(NAME))
    }
}
