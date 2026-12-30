//! The keeper with real files in real folders.
#![cfg(windows)]

use file_memory::keeper::{Keeper, Reply, State, Task};
use file_memory::settings::Settings;
use file_memory::watch::watcher;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, sleep};
use std::time::{Duration, Instant};

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("file-memory-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("mine")).unwrap();
        Self(path)
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn name(&self, name: &str) -> String {
        self.at(name).display().to_string()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Running {
    tasks: Sender<Task>,
    state: Arc<Mutex<State>>,
    thread: Option<JoinHandle<()>>,
}

impl Running {
    fn start(home: &Path) -> Self {
        let (tasks, inbox) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let (home, shown, watch) = (home.to_owned(), state.clone(), watcher(tasks.clone()));
        let run = move || Keeper::new(&home, shown, watch).run(&inbox);
        let thread = Some(std::thread::spawn(run));
        Self {
            tasks,
            state,
            thread,
        }
    }

    fn reply(&self, name: &str, ask: Value) -> Reply {
        let (send, receive) = channel();
        let task = Task::Ask {
            name: name.to_owned(),
            ask,
            reply: Box::new(move |reply| send.send(reply).unwrap()),
        };
        self.tasks.send(task).unwrap();
        receive.recv_timeout(Duration::from_secs(30)).unwrap()
    }

    fn ask(&self, name: &str, ask: Value) -> Value {
        match self.reply(name, ask) {
            Reply::Json(value) => value,
            Reply::Bytes(_) => panic!("bytes"),
            Reply::Error(text) => panic!("{name}: {text}"),
        }
    }

    fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    fn wait(&self, what: &str, good: impl Fn(&State) -> bool) {
        let clock = Instant::now();
        while !good(&self.state()) {
            assert!(clock.elapsed().as_secs() < 60, "{what}: {:?}", self.state());
            sleep(Duration::from_millis(50));
        }
    }

    fn versions(&self, path: &Path) -> Vec<Value> {
        let all = self.ask("file", json!({ "path": path }));
        all.as_array().unwrap().clone()
    }

    fn bytes(&self, path: &Path, version: &Value) -> Vec<u8> {
        match self.reply("copy", json!({ "path": path, "id": version["id"] })) {
            Reply::Bytes(bytes) => bytes,
            _ => panic!("no bytes"),
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.tasks.send(Task::Stop);
        let _ = self.thread.take().unwrap().join();
    }
}

fn begin(place: &Place, second: bool) -> Running {
    let settings = Settings {
        folders: vec![place.name("mine")],
        place: Some(place.name("memory")),
        second: second.then(|| place.name("usb")),
        ..Settings::default()
    };
    settings.write(&place.0).unwrap();
    Running::start(&place.0)
}

#[test]
fn saves_what_is_written_and_brings_it_back() {
    let place = Place::new("saves");
    let file = place.at("mine\\letter.txt");
    fs::write(&file, "one").unwrap();
    fs::write(place.at("mine\\~$letter.docx"), "noise").unwrap();
    let keeper = begin(&place, false);
    keeper.wait("the first look", |state| state.files == 1);

    fs::write(&file, "one and two").unwrap();
    keeper.wait("the second version", |state| state.versions == 2);
    fs::remove_file(&file).unwrap();
    keeper.wait("the end", |state| state.versions == 2 && state.files == 0);

    let all = keeper.versions(&file);
    assert!(all[0]["size"].is_null());
    assert_eq!(keeper.bytes(&file, &all[1]), b"one and two");
    assert_eq!(keeper.bytes(&file, &all[2]), b"one");

    keeper.ask("restore", json!({ "path": file, "id": all[2]["id"] }));
    assert_eq!(fs::read(&file).unwrap(), b"one");
    // The file that is there now was not looked at yet. It must not be lost.
    fs::write(&file, "just written").unwrap();
    keeper.ask("restore", json!({ "path": file, "id": all[1]["id"] }));
    assert_eq!(fs::read(&file).unwrap(), b"one and two");
    let saved = keeper.versions(&file);
    let texts: Vec<_> = (saved.iter().filter(|one| !one["size"].is_null()))
        .map(|one| keeper.bytes(&file, one))
        .collect();
    assert!(texts.contains(&b"just written".to_vec()));

    let ask = json!({ "path": file, "id": all[2]["id"], "beside": "30 Dec, 21:05" });
    let beside = keeper.ask("restore", ask);
    assert_eq!(
        beside,
        json!(place.name("mine\\letter (30 Dec, 21-05).txt"))
    );
}

#[test]
fn a_file_that_is_not_in_the_memory_is_never_overwritten() {
    let place = Place::new("other");
    let file = place.at("mine\\a.txt");
    fs::write(&file, "mine").unwrap();
    let keeper = begin(&place, false);
    keeper.wait("the first look", |state| state.files == 1);
    fs::create_dir_all(place.at("other")).unwrap();
    fs::write(place.at("other\\a.txt"), "somebody else's").unwrap();
    let id = keeper.versions(&file)[0]["id"].clone();
    let ask = json!({ "path": file, "id": id, "to": place.name("other\\a.txt") });
    assert!(matches!(keeper.reply("restore", ask), Reply::Error(_)));
    assert_eq!(
        fs::read(place.at("other\\a.txt")).unwrap(),
        b"somebody else's"
    );
}

#[test]
fn follows_moves_and_folders() {
    let place = Place::new("moves");
    fs::create_dir_all(place.at("mine\\old")).unwrap();
    for i in 0..5 {
        fs::write(
            place.at(&format!("mine\\old\\{i}.txt")),
            format!("text {i}"),
        )
        .unwrap();
    }
    let keeper = begin(&place, false);
    keeper.wait("the first look", |state| state.files == 5);
    fs::rename(place.at("mine\\old"), place.at("mine\\new")).unwrap();
    let new = place.at("mine\\new\\3.txt");
    keeper.wait("the move", |state| state.versions == 10 && state.files == 5);
    let all = keeper.versions(&new);
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(all[0]["from"], json!(place.name("mine\\old\\3.txt")));
}

#[test]
fn waits_for_a_file_that_another_program_keeps_closed() {
    use std::os::windows::fs::OpenOptionsExt;
    let place = Place::new("locked");
    let file = place.at("mine\\accounts.txt");
    fs::write(&file, "numbers").unwrap();
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&file)
        .unwrap();
    let keeper = begin(&place, false);
    keeper.wait("the problem", |state| state.problems.len() == 1);
    assert_eq!(
        keeper.state().problems[0].why,
        "It is open in another program."
    );
    drop(lock);
    keeper.wait("the file", |state| {
        state.files == 1 && state.problems.is_empty()
    });
}

#[test]
fn copies_to_a_second_place_and_heals_from_it() {
    let place = Place::new("second");
    fs::write(place.at("mine\\a.txt"), "a".repeat(5000)).unwrap();
    let keeper = begin(&place, true);
    keeper.wait("the first look", |state| state.files == 1);
    // The stick is not there at first.
    assert!(!keeper.state().second.unwrap().there);
    fs::create_dir_all(place.at("usb")).unwrap();
    keeper.wait("the copy", |state| {
        state.second.as_ref().unwrap().time.is_some()
    });
    drop(keeper);

    let name = "00000001-00000001.0.fmem";
    let mut bytes = fs::read(place.at("memory").join(name)).unwrap();
    assert_eq!(bytes, fs::read(place.at("usb").join(name)).unwrap());
    let end = bytes.len() - 60;
    bytes[end] ^= 1;
    fs::write(place.at("memory").join(name), bytes).unwrap();
    let keeper = Running::start(&place.0);
    keeper.wait("the healing", |state| {
        state.files == 1
            && state.damaged.is_empty()
            && state.second.as_ref().unwrap().time.is_some()
    });
    let file = place.at("mine\\a.txt");
    let all = keeper.versions(&file);
    assert_eq!(
        keeper.bytes(&file, all.last().unwrap()),
        "a".repeat(5000).as_bytes()
    );
}

#[test]
fn a_drive_that_is_away_is_not_a_deleted_folder() {
    let place = Place::new("away");
    fs::write(place.at("mine\\a.txt"), "a").unwrap();
    let keeper = begin(&place, false);
    keeper.wait("the first look", |state| state.files == 1);
    drop(keeper);
    fs::rename(place.at("mine"), place.at("away")).unwrap();
    let keeper = Running::start(&place.0);
    keeper.wait("the look", |state| {
        state.looked.is_some() && !state.problems.is_empty()
    });
    assert_eq!(keeper.state().files, 1);
    fs::rename(place.at("away"), place.at("mine")).unwrap();
    fs::write(place.at("mine\\b.txt"), "b").unwrap();
    keeper.wait("the drive", |state| {
        state.files == 2 && state.problems.is_empty()
    });
}

#[test]
fn undoes_what_a_harmful_program_did() {
    let place = Place::new("harm");
    for i in 0..80 {
        fs::write(place.at(&format!("mine\\{i}.txt")), format!("photo {i}")).unwrap();
    }
    let keeper = begin(&place, false);
    keeper.wait("the first look", |state| state.files == 80);
    sleep(Duration::from_millis(50));
    for i in 0..80 {
        let old = place.at(&format!("mine\\{i}.txt"));
        fs::write(&old, vec![i as u8 ^ 0x5a; 300]).unwrap();
        fs::rename(&old, place.at(&format!("mine\\{i}.txt.locked"))).unwrap();
    }
    keeper.wait("the alarm", |state| state.alarms.len() == 1);
    keeper.wait("the end", |state| {
        state.saving.is_none() && state.alarms[0].files == 80
    });
    let alarm = keeper.state().alarms[0].clone();
    let start = place.name("mine\\");
    let ask = json!({ "start": start, "time": alarm.since - 1 });
    let done = keeper.ask("restore-folder", ask);
    assert_eq!(done, json!({ "done": 80, "failed": [] }));
    for i in 0..80 {
        let text = fs::read_to_string(place.at(&format!("mine\\{i}.txt"))).unwrap();
        assert_eq!(text, format!("photo {i}"));
    }
    keeper.ask("calm", json!({ "alarm": alarm.id }));
    assert!(keeper.state().alarms.is_empty());
}
