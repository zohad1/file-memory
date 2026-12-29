use crate::keeper::{Task, Watch};
use notify::{EventKind, RecursiveMode, Watcher, recommended_watcher};
use std::path::PathBuf;
use std::sync::mpsc::Sender;

/// Tells the keeper what Windows tells about the chosen folders.
pub fn watcher(tasks: Sender<Task>) -> Watch {
    let mut running = None;
    Box::new(move |folders: &[PathBuf]| {
        // The old folders are not watched any more.
        drop(running.take());
        let tasks = tasks.clone();
        let tell = move |event: notify::Result<notify::Event>| {
            let task = match event {
                Ok(event) if event.need_rescan() => Task::Missed,
                Ok(event) if matches!(event.kind, EventKind::Access(_)) => return,
                Ok(event) => Task::Changed(event.paths),
                Err(_) => Task::Missed,
            };
            // If the keeper is gone, the program is ending.
            let _ = tasks.send(task);
        };
        running = recommended_watcher(tell).ok();
        for folder in folders {
            if let Some(watcher) = &mut running {
                // A folder that is not there is watched as soon as it is back.
                let _ = watcher.watch(folder, RecursiveMode::Recursive);
            }
        }
    })
}
