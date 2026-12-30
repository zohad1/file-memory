use crate::folder::Folder;
use crate::settings::Settings;
use crate::walk::{Choice, OURS, modified};
use memory::{Memory, Round, Tidied};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A file is saved when nobody has written to it for so long. Word writes a file several times.
const QUIET: Duration = Duration::from_millis(1500);
/// If somebody never stops writing, it is saved after this time anyway.
const PATIENCE: Duration = Duration::from_secs(20);
/// Windows does not promise to tell every change, so all files are looked at once in this time.
const LOOK: Duration = Duration::from_secs(60 * 60);
/// A round ends after this time, so that what is read already is safe.
const ROUND: Duration = Duration::from_secs(4);
/// How often a file that is locked is tried again.
const AGAIN: Duration = Duration::from_secs(30);
const TIDY: Duration = Duration::from_secs(10 * 60);
/// Bytes of the store that are compared with their fingerprints each hour.
const CHECK: u64 = 256 << 20;

pub fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as i64)
}

pub enum Reply {
    Json(Value),
    Bytes(Vec<u8>),
    Error(String),
}

pub enum Task {
    Ask {
        name: String,
        ask: Value,
        reply: Box<dyn FnOnce(Reply) + Send>,
    },
    Changed(Vec<PathBuf>),
    /// Some changes were not told. Everything has to be looked at.
    Missed,
    Stop,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Second {
    pub place: String,
    pub there: bool,
    /// When it was equal to the first place the last time.
    pub time: Option<i64>,
    pub trouble: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Alarm {
    pub id: u64,
    pub since: i64,
    pub files: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Problem {
    pub path: String,
    pub why: String,
}

/// What the window shows at any time, also while the keeper is busy.
#[derive(Clone, Debug, Default, Serialize)]
pub struct State {
    pub folders: Vec<String>,
    pub place: Option<String>,
    pub second: Option<Second>,
    /// Why nothing can be saved.
    pub trouble: Option<String>,
    /// The file that is saved at the moment, and how many come after it.
    pub saving: Option<String>,
    pub left: usize,
    pub files: usize,
    pub versions: usize,
    pub bytes: u64,
    /// When something was saved, and when all files were looked at.
    pub saved: Option<i64>,
    pub looked: Option<i64>,
    /// When the whole store was compared with its fingerprints, and what was wrong.
    pub checked: Option<i64>,
    pub damaged: Vec<String>,
    pub problems: Vec<Problem>,
    pub alarms: Vec<Alarm>,
}

/// Told when the folders change, so that the right ones are watched.
pub type Watch = Box<dyn FnMut(&[PathBuf]) + Send>;

/// Does all the work with the store, one thing after another.
pub struct Keeper {
    home: PathBuf,
    settings: Settings,
    choice: Choice,
    memory: Option<Memory<Folder>>,
    state: Arc<Mutex<State>>,
    watch: Watch,
    /// Paths that changed: when it began, and the last time.
    fresh: BTreeMap<PathBuf, (Instant, Instant)>,
    queue: VecDeque<PathBuf>,
    problems: BTreeMap<PathBuf, (String, Instant)>,
    round: Round,
    round_since: Instant,
    looked: Option<Instant>,
    tidied: Instant,
    to_copy: bool,
    copied: Option<Instant>,
    check: usize,
}

fn text(path: &Path) -> Option<&str> {
    // A name that is not Unicode cannot be written down without changing it.
    path.to_str()
}

fn why(error: &io::Error) -> String {
    match error.raw_os_error() {
        Some(32 | 33) => "It is open in another program.".into(),
        Some(5) => "Windows does not allow reading it.".into(),
        Some(39 | 112) => "The disk is full.".into(),
        _ => error.to_string(),
    }
}

impl Keeper {
    pub fn new(home: &Path, state: Arc<Mutex<State>>, watch: Watch) -> Self {
        let settings = Settings::read(home);
        let mut keeper = Self {
            home: home.to_owned(),
            choice: Choice::of(&settings),
            settings,
            memory: None,
            state,
            watch,
            fresh: BTreeMap::new(),
            queue: VecDeque::new(),
            problems: BTreeMap::new(),
            round: Round::new(now()),
            round_since: Instant::now(),
            looked: None,
            tidied: Instant::now(),
            to_copy: true,
            copied: None,
            check: 0,
        };
        keeper.open();
        keeper
    }

    pub fn run(mut self, tasks: &Receiver<Task>) {
        loop {
            let wait = if self.queue.is_empty() { 250 } else { 0 };
            match tasks.recv_timeout(Duration::from_millis(wait)) {
                Ok(Task::Ask { name, ask, reply }) => reply(self.answer(&name, &ask)),
                Ok(Task::Changed(paths)) => self.changed(paths),
                Ok(Task::Missed) => self.looked = None,
                Ok(Task::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.work();
        }
        self.finish_round();
    }

    fn tell(&self, change: impl FnOnce(&mut State)) {
        if let Ok(mut state) = self.state.lock() {
            change(&mut state);
        }
    }

    /// Opens the store that the settings name, and forgets what belonged to another one.
    fn open(&mut self) {
        self.choice = Choice::of(&self.settings);
        self.memory = None;
        self.queue.clear();
        self.fresh.clear();
        self.problems.clear();
        self.round = Round::new(now());
        (self.looked, self.copied, self.to_copy, self.check) = (None, None, true, 0);
        let place = self.settings.place.clone();
        let mut trouble = None;
        if let Some(place) = &place {
            match Folder::open(Path::new(place)).and_then(Memory::open) {
                Ok(memory) => self.memory = Some(memory),
                Err(error) => trouble = Some(why(&error)),
            }
        }
        let folders = if self.memory.is_some() {
            self.choice.folders.clone()
        } else {
            Vec::new()
        };
        (self.watch)(&folders);
        let settings = &self.settings;
        let state = State {
            folders: settings.folders.clone(),
            place,
            second: settings.second.clone().map(|place| Second {
                there: Path::new(&place).is_dir(),
                place,
                ..Second::default()
            }),
            trouble,
            ..State::default()
        };
        self.tell(|old| *old = state);
        self.count();
    }

    fn count(&self) {
        let Some(memory) = &self.memory else { return };
        let (versions, files) = memory.count();
        let alarms = (memory.open_alarms().into_iter())
            .map(|(id, since, files)| Alarm { id, since, files })
            .collect();
        self.tell(|state| {
            (state.versions, state.files) = (versions, files);
            state.bytes = memory.size();
            state.damaged = memory.damaged().to_vec();
            state.alarms = alarms;
        });
    }

    fn changed(&mut self, paths: Vec<PathBuf>) {
        let time = Instant::now();
        for path in paths {
            if self.choice.wants(&path) {
                self.fresh.entry(path).or_insert((time, time)).1 = time;
            }
        }
    }

    fn work(&mut self) {
        if self.memory.is_none() {
            return;
        }
        if self.looked.is_none_or(|time| time.elapsed() > LOOK) && self.queue.is_empty() {
            self.look_at_all();
        }
        let quiet = |(first, last): &(Instant, Instant)| {
            last.elapsed() > QUIET || first.elapsed() > PATIENCE
        };
        // All paths of one moment go together, so that a move is seen as a move.
        if self.fresh.values().any(quiet) {
            let ready = self.fresh.extract_if(.., |_, times| quiet(times));
            self.queue.extend(ready.map(|(path, _)| path));
        }
        if let Some(path) = self.queue.pop_front() {
            self.look(&path);
            let long = self.round_since.elapsed() > ROUND;
            // The other half of a move may still be in the queue.
            if self.queue.is_empty() || (long && !self.round.has_gone()) {
                self.finish_round();
            }
            return;
        }
        self.try_again();
        self.copy();
        if self.tidied.elapsed() > TIDY {
            self.tidy();
        }
    }

    /// Finds what is different from the last versions, without reading the files.
    fn look_at_all(&mut self) {
        self.looked = Some(Instant::now());
        let Some(memory) = &self.memory else { return };
        let mut found: Vec<(u64, PathBuf)> = Vec::new();
        self.problems.retain(|_, (why, _)| why != AWAY);
        for root in &self.choice.folders {
            if !root.is_dir() {
                // The drive is not there. That does not mean that its files were deleted.
                let trouble = (AWAY.to_owned(), Instant::now());
                self.problems.insert(root.clone(), trouble);
                continue;
            }
            let (files, closed) = self.choice.walk(root);
            let mut there = HashSet::new();
            for (path, data) in files {
                let Some(name) = text(&path) else { continue };
                there.insert(name.to_owned());
                if memory.known(name) != Some((data.len(), modified(&data))) {
                    found.push((data.len(), path));
                }
            }
            let start = format!("{}\\", root.display()).replace("\\\\", "\\");
            for old in memory.at(&start, i64::MAX) {
                let path = PathBuf::from(&old.path);
                let hidden = closed.iter().any(|folder| path.starts_with(folder));
                if !there.contains(&old.path) && !hidden {
                    found.push((0, path));
                }
            }
        }
        // Small files first. They are the ones that somebody wrote.
        found.sort();
        self.queue.extend(found.into_iter().map(|(_, path)| path));
        let time = now();
        self.tell(|state| state.looked = Some(time));
        self.show_problems();
    }

    /// Looks at one path and puts it into the round if it is different.
    fn look(&mut self, path: &Path) {
        let Some(memory) = &mut self.memory else {
            return;
        };
        if self.round.is_empty() {
            self.round = Round::new(now());
            self.round_since = Instant::now();
        }
        let (Some(name), Some(root)) = (text(path), self.choice.root(path)) else {
            return;
        };
        let data = match fs::symlink_metadata(path) {
            Ok(data) => data,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if root.is_dir() {
                    self.round.gone(memory, name);
                    // If it was a folder, everything in it is gone.
                    for old in memory.at(&format!("{name}\\"), i64::MAX) {
                        self.round.gone(memory, &old.path);
                    }
                }
                self.problems.remove(path);
                return;
            }
            Err(error) => {
                self.problem(path, &error);
                return;
            }
        };
        if data.is_dir() {
            let (files, _) = self.choice.walk(path);
            let new = files.into_iter().filter(|(path, data)| {
                text(path)
                    .is_some_and(|name| memory.known(name) != Some((data.len(), modified(data))))
            });
            self.queue.extend(new.map(|(path, _)| path));
            return;
        }
        if !self.choice.takes(&data) || memory.known(name) == Some((data.len(), modified(&data))) {
            return;
        }
        let left = self.queue.len();
        if let Ok(mut state) = self.state.lock() {
            (state.saving, state.left) = (Some(name.to_owned()), left);
        }
        let time = modified(&data);
        let read =
            File::open(path).and_then(|mut file| self.round.saved(memory, name, time, &mut file));
        if let Err(error) = read {
            self.round.leave(name);
            self.problem(path, &error);
            return;
        }
        self.problems.remove(path);
        // If it was written in the meantime, the copy may be half old and half new.
        let same = fs::symlink_metadata(path)
            .is_ok_and(|after| after.len() == data.len() && modified(&after) == time);
        if !same {
            let time = Instant::now();
            let first = self.fresh.get(path).map_or(time, |times| times.0);
            if first.elapsed() < PATIENCE {
                self.round.leave(name);
            }
            self.fresh.insert(path.to_owned(), (first, time));
        }
    }

    fn problem(&mut self, path: &Path, error: &io::Error) {
        let problem = (why(error), Instant::now());
        self.problems.insert(path.to_owned(), problem);
        self.show_problems();
    }

    fn show_problems(&self) {
        let problems = (self.problems.iter())
            .map(|(path, (why, _))| Problem {
                path: path.display().to_string(),
                why: why.clone(),
            })
            .collect();
        self.tell(|state| state.problems = problems);
    }

    fn finish_round(&mut self) {
        let round = std::mem::take(&mut self.round);
        let Some(memory) = &mut self.memory else {
            return;
        };
        let written = !round.is_empty();
        match round.finish(memory) {
            Ok(_) => {
                let time = now();
                self.tell(|state| {
                    state.trouble = None;
                    if written {
                        state.saved = Some(time);
                    }
                });
                self.to_copy |= written;
            }
            Err(error) => {
                // Nothing is lost: the files are still there, and are looked at again soon.
                self.looked = Some(Instant::now() - LOOK + AGAIN);
                self.tell(|state| state.trouble = Some(why(&error)));
            }
        }
        self.tell(|state| (state.saving, state.left) = (None, 0));
        self.show_problems();
        self.count();
    }

    fn try_again(&mut self) {
        let away = |(path, (why, _)): (&PathBuf, &(String, Instant))| why == AWAY && path.is_dir();
        if self.problems.iter().any(away) {
            // A drive came back.
            self.looked = None;
            (self.watch)(&self.choice.folders);
        }
        let old: Vec<PathBuf> = (self.problems.iter())
            .filter(|(_, (why, time))| why != AWAY && time.elapsed() > AGAIN)
            .map(|(path, _)| path.clone())
            .collect();
        for path in &old {
            self.problems.remove(path);
        }
        self.queue.extend(old);
    }

    /// Brings the second place up to date, if it is there.
    fn copy(&mut self) {
        let Some(place) = self.settings.second.clone() else {
            return;
        };
        let due = self.copied.is_none_or(|time| time.elapsed() > AGAIN);
        if !due {
            return;
        }
        self.copied = Some(Instant::now());
        let there = Path::new(&place).is_dir();
        self.tell(|state| {
            if let Some(second) = &mut state.second {
                second.there = there;
            }
        });
        let Some(memory) = self.memory.take_if(|_| there && self.to_copy) else {
            return;
        };
        let done = match Folder::open(Path::new(&place)) {
            Ok(mut second) => {
                let (memory, done) = memory.copy_to(&mut second);
                match memory {
                    Ok(memory) => self.memory = Some(memory),
                    Err(error) => self.tell(|state| state.trouble = Some(why(&error))),
                }
                done
            }
            Err(error) => {
                self.memory = Some(memory);
                Err(error)
            }
        };
        self.to_copy = done.is_err();
        let time = now();
        self.tell(|state| {
            if let Some(second) = &mut state.second {
                match done {
                    Ok(_) => (second.time, second.trouble) = (Some(time), None),
                    Err(error) => second.trouble = Some(why(&error)),
                }
            }
        });
        self.count();
    }

    fn tidy(&mut self) {
        self.tidied = Instant::now();
        let Some(memory) = &mut self.memory else {
            return;
        };
        match memory.tidy(now(), &self.settings.rule) {
            Ok(done) if done == Tidied::default() => {
                let next = memory.check(self.check, CHECK / 6);
                self.check = next.unwrap_or(0);
                if next.is_none() {
                    let time = now();
                    self.tell(|state| state.checked = Some(time));
                }
            }
            Ok(_) => self.to_copy = true,
            Err(error) => self.tell(|state| state.trouble = Some(why(&error))),
        }
        self.to_copy |= self
            .memory
            .as_ref()
            .is_some_and(|one| !one.damaged().is_empty());
        self.count();
    }

    fn answer(&mut self, name: &str, ask: &Value) -> Reply {
        let done = match name {
            "settings" => return Reply::Json(json!(self.settings)),
            "set" => self.set(ask),
            "restore" => self.restore(ask),
            "restore-folder" => self.restore_folder(ask),
            "calm" => self.calm(ask),
            "copy" => {
                let (path, id) = (ask["path"].as_str(), ask["id"].as_u64());
                let memory = self.memory.as_ref().zip(path.zip(id));
                return match memory.map(|(memory, (path, id))| memory.bytes(path, id)) {
                    Some(Ok(bytes)) => Reply::Bytes(bytes),
                    Some(Err(error)) => Reply::Error(why(&error)),
                    None => Reply::Error("There is no such copy.".into()),
                };
            }
            _ => match self.memory.as_ref().map(|memory| memory.answer(name, ask)) {
                Some(Some(answer)) => answer,
                Some(None) => Err(io::Error::other("There is no such question.")),
                None => Err(io::Error::other("The memory is not open.")),
            },
        };
        match done {
            Ok(value) => Reply::Json(value),
            Err(error) => Reply::Error(why(&error)),
        }
    }

    fn set(&mut self, ask: &Value) -> io::Result<Value> {
        let mut new = json!(self.settings);
        for (key, value) in ask.as_object().into_iter().flatten() {
            new[key] = value.clone();
        }
        let new: Settings = serde_json::from_value(new)?;
        let inside = |one: &String, other: &String| Path::new(one).starts_with(other);
        if let (Some(place), Some(second)) = (&new.place, &new.second)
            && (inside(place, second) || inside(second, place))
        {
            let text = "The second place has to be somewhere else than the first one.";
            return Err(io::Error::other(text));
        }
        self.finish_round();
        new.write(&self.home)?;
        self.settings = new;
        self.open();
        Ok(json!(self.settings))
    }

    fn calm(&mut self, ask: &Value) -> io::Result<Value> {
        if let (Some(memory), Some(id)) = (&mut self.memory, ask["alarm"].as_u64()) {
            memory.calm(now(), id)?;
        }
        self.count();
        Ok(Value::Null)
    }

    /// Writes a version to a path, so that the file there is the old or the new one at any time.
    fn write(&self, path: &str, id: u64, to: &Path) -> io::Result<()> {
        let memory = self.memory.as_ref().ok_or(ErrorKind::NotFound)?;
        let folder = to.parent().ok_or(ErrorKind::NotFound)?;
        fs::create_dir_all(folder)?;
        let mut name = to.file_name().unwrap_or_default().to_owned();
        name.push(OURS);
        let draft = folder.join(name);
        let written = File::create(&draft).and_then(|mut file| {
            memory.read(path, id, &mut file)?;
            file.sync_all()
        });
        let done = written.and_then(|()| fs::rename(&draft, to));
        if done.is_err() {
            let _ = fs::remove_file(&draft);
        }
        done
    }

    /// Saves a file as it is now, before something else takes its place.
    fn keep_first(&mut self, path: &Path) -> io::Result<()> {
        let Ok(data) = fs::symlink_metadata(path) else {
            return Ok(());
        };
        self.look(path);
        self.finish_round();
        let memory = self.memory.as_ref().zip(text(path));
        let known = memory.and_then(|(memory, name)| memory.known(name));
        if known == Some((data.len(), modified(&data))) {
            return Ok(());
        }
        let why = self.problems.get(path).map(|(why, _)| why.as_str());
        let text = "There is another file in this place, and it is not in the memory.";
        Err(io::Error::other(why.unwrap_or(text).to_owned()))
    }

    fn restore(&mut self, ask: &Value) -> io::Result<Value> {
        let path = ask["path"].as_str().ok_or(ErrorKind::NotFound)?;
        let id = ask["id"].as_u64().ok_or(ErrorKind::NotFound)?;
        // The place where it is now, which may be another one than when it was saved.
        let mut to = PathBuf::from(ask["to"].as_str().unwrap_or(path));
        if let Some(label) = ask["beside"].as_str() {
            let label: String = (label.chars())
                .map(|sign| {
                    if r#"\/:*?"<>|"#.contains(sign) {
                        '-'
                    } else {
                        sign
                    }
                })
                .collect();
            let stem = to
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let end = (to.extension()).map_or(String::new(), |end| format!(".{}", end.display()));
            let names = (1..).map(|i| match i {
                1 => format!("{stem} ({label}){end}"),
                _ => format!("{stem} ({label}) {i}{end}"),
            });
            let folder = to.parent().ok_or(ErrorKind::NotFound)?.to_owned();
            to = (names.map(|name| folder.join(name)))
                .find(|path| !path.exists())
                .ok_or(ErrorKind::NotFound)?;
        } else {
            self.keep_first(&to)?;
        }
        self.write(path, id, &to)?;
        Ok(json!(to))
    }

    /// Brings all files of a folder back as they were at a time. Files that came later stay.
    fn restore_folder(&mut self, ask: &Value) -> io::Result<Value> {
        let start = ask["start"].as_str().ok_or(ErrorKind::NotFound)?.to_owned();
        let time = ask["time"].as_i64().unwrap_or(i64::MAX);
        let memory = self.memory.as_ref().ok_or(ErrorKind::NotFound)?;
        let all = memory.at(&start, time);
        let (mut done, mut failed) = (0, Vec::new());
        let left = all.len();
        for (i, version) in all.into_iter().enumerate() {
            let to = match ask["to"].as_str() {
                // Without the sign for the drive, a whole path fits into another folder.
                Some(folder) => Path::new(folder).join(version.path.replace(':', "")),
                None => PathBuf::from(&version.path),
            };
            self.tell(|state| {
                (state.saving, state.left) = (Some(version.path.clone()), left - i - 1);
            });
            let memory = self.memory.as_ref().ok_or(ErrorKind::NotFound)?;
            let same = memory.versions(&version.path)[0].id == version.id && to.exists();
            if same {
                continue;
            }
            let written = self
                .keep_first(&to)
                .and_then(|()| self.write(&version.path, version.id, &to));
            match written {
                Ok(()) => done += 1,
                Err(error) => failed.push(json!({ "path": version.path, "why": why(&error) })),
            }
        }
        self.tell(|state| (state.saving, state.left) = (None, 0));
        self.looked = None;
        Ok(json!({ "done": done, "failed": failed }))
    }
}

const AWAY: &str = "This folder is not there at the moment.";
