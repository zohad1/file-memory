//! The window, the sign next to the clock, and what holds them together.

use crate::keeper::{Keeper, State, Task, now};
use crate::pages::Pages;
use crate::system::Signal;
use crate::watch::watcher;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopWindowTarget};
use tao::platform::windows::IconExtWindows;
use tao::window::{Icon, Window, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use wry::{WebContext, WebView, WebViewBuilder};

enum Call {
    /// `true` if a person asked for it, and not the program itself.
    Show(bool),
    Say(String),
    Quit,
}

/// If nothing could be saved for so long, the window opens by itself. Milliseconds.
const TOO_LONG: i64 = 10 * 60_000;

/// One line about how it is, and something that nobody may miss.
fn summary(state: &State, bad_since: Option<i64>) -> (String, Option<String>) {
    if let Some(alarm) = state.alarms.last() {
        let text = format!("File Memory: {} files changed at once!", alarm.files);
        return (text, Some(format!("alarm {}", alarm.id)));
    }
    if let Some(trouble) = &state.trouble {
        let long = bad_since.is_some_and(|since| now() - since > TOO_LONG);
        let text = format!("File Memory: NOTHING IS SAVED. {trouble}");
        return (text, long.then(|| "trouble".into()));
    }
    if state.place.is_none() || state.folders.is_empty() {
        return ("File Memory: not set up yet".into(), None);
    }
    let text = match state.saved.map(|time| (now() - time) / 60_000) {
        _ if state.left > 0 => format!("File Memory: saving, {} to go", state.left),
        Some(0) => "File Memory: saved just now".into(),
        Some(minutes @ 1..60) => format!("File Memory: saved {minutes} min ago"),
        _ => "File Memory: everything is saved".into(),
    };
    (text, None)
}

struct Shown {
    // The page has to go before the window that it is in.
    _page: WebView,
    window: Window,
}

fn show(
    target: &EventLoopWindowTarget<Call>,
    context: &mut WebContext,
    pages: &Pages,
    focused: bool,
) -> Result<Shown, Box<dyn std::error::Error>> {
    let window = WindowBuilder::new()
        .with_title("File Memory")
        .with_inner_size(LogicalSize::new(1080.0, 760.0))
        .with_min_inner_size(LogicalSize::new(420.0, 480.0))
        .with_window_icon(Icon::from_resource(1, None).ok())
        .with_focused(focused)
        .build(target)?;
    let pages = pages.clone();
    let dialog = rfd::FileDialog::new().set_parent(&window);
    let page = WebViewBuilder::new_with_web_context(context)
        .with_asynchronous_custom_protocol("memory".into(), move |_, request, responder| {
            pages.answer(&request, dialog.clone(), responder);
        })
        .with_url("memory://localhost/")
        .with_navigation_handler(|url| url.starts_with("http://memory.localhost/"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_devtools(cfg!(debug_assertions))
        .with_focused(focused)
        .build(&window)?;
    Ok(Shown {
        _page: page,
        window,
    })
}

fn sign() -> Result<(TrayIcon, MenuItem, MenuItem), Box<dyn std::error::Error>> {
    let open = MenuItem::new("Open File Memory", true, None);
    let quit = MenuItem::new("Stop saving and quit", true, None);
    let icon = TrayIconBuilder::new()
        .with_icon(tray_icon::Icon::from_resource(1, None)?)
        .with_tooltip("File Memory")
        .with_menu(Box::new(Menu::with_items(&[&open, &quit])?))
        .with_menu_on_left_click(false)
        .build()?;
    Ok((icon, open, quit))
}

/// Runs until the person quits.
pub fn run(home: PathBuf, hidden: bool, signal: Signal) -> ! {
    let state = Arc::new(Mutex::new(State::default()));
    let (tasks, inbox) = channel();
    let keeper = {
        let (home, state, watch) = (home.clone(), state.clone(), watcher(tasks.clone()));
        thread::spawn(move || Keeper::new(&home, state, watch).run(&inbox))
    };
    let mut keeper = Some(keeper);

    let events = EventLoopBuilder::<Call>::with_user_event().build();
    let call = events.create_proxy();
    thread::spawn(move || {
        while signal.wait() {
            let _ = call.send_event(Call::Show(true));
        }
    });
    let (call, seen) = (events.create_proxy(), state.clone());
    thread::spawn(move || {
        let (mut said, mut warned, mut bad_since) = (String::new(), None, None);
        loop {
            thread::sleep(Duration::from_secs(2));
            let Ok(state) = seen.lock().map(|state| state.clone()) else {
                continue;
            };
            bad_since = state.trouble.as_ref().map(|_| bad_since.unwrap_or(now()));
            let (text, warning) = summary(&state, bad_since);
            if text != said {
                said.clone_from(&text);
                let _ = call.send_event(Call::Say(text));
            }
            if warning.is_some() && warning != warned {
                let _ = call.send_event(Call::Show(false));
            }
            warned = warning;
        }
    });

    let proxy = events.create_proxy();
    let pages = Pages { tasks, state };
    let mut context = WebContext::new(Some(home.join("window")));
    let (mut shown, mut tray) = (None, None);
    events.run(move |event, target, flow| {
        *flow = ControlFlow::Wait;
        let mut wanted = None;
        match event {
            Event::NewEvents(StartCause::Init) => {
                if let Ok((icon, open, quit)) = sign() {
                    let call = proxy.clone();
                    let (open, quit) = (open.id().clone(), quit.id().clone());
                    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
                        let what = if event.id == open {
                            Call::Show(true)
                        } else if event.id == quit {
                            Call::Quit
                        } else {
                            return;
                        };
                        let _ = call.send_event(what);
                    })));
                    let call = proxy.clone();
                    TrayIconEvent::set_event_handler(Some(move |event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let _ = call.send_event(Call::Show(true));
                        }
                    }));
                    tray = Some(icon);
                }
                if !hidden {
                    wanted = Some(true);
                }
            }
            Event::UserEvent(Call::Show(focused)) => wanted = Some(focused),
            Event::UserEvent(Call::Say(text)) => {
                if let Some(tray) = &tray {
                    // Windows shows no more than 127 letters.
                    let text: String = text.chars().take(120).collect();
                    let _ = tray.set_tooltip(Some(text));
                }
            }
            Event::UserEvent(Call::Quit) => {
                shown = None;
                tray = None;
                let _ = pages.tasks.send(Task::Stop);
                if let Some(keeper) = keeper.take() {
                    let _ = keeper.join();
                }
                *flow = ControlFlow::Exit;
            }
            // Saving goes on. Without its window the program needs far less memory.
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => shown = None,
            _ => {}
        }
        if let Some(focused) = wanted {
            if let Some(Shown { window, .. }) = &shown {
                window.set_minimized(false);
                if focused {
                    window.set_focus();
                }
            } else {
                match show(target, &mut context, &pages, focused) {
                    Ok(new) => shown = Some(new),
                    Err(error) => complain(&format!(
                        "The window could not be opened, but your files are saved. ({error})"
                    )),
                }
            }
        }
    })
}

/// Shows a message that does not need the window.
pub fn complain(text: &str) {
    rfd::MessageDialog::new()
        .set_title("File Memory")
        .set_level(rfd::MessageLevel::Error)
        .set_description(text)
        .show();
}
