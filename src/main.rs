#![forbid(unsafe_code)]

mod view;

use std::process::Command;
use std::time::Duration;

use rune::{
    Align, App, AppHandle, AppSpec, DisplayTarget, Key, KeyEvent, OverlayPlacement, ScreenEdge, Tray, TrayEvent,
    TrayIcon, TrayItem, TraySpec, Tx, WindowOptions,
};
use serde::Deserialize;

const SHORTCUT: &str = "ctrl+alt+d";
const POLL: Duration = Duration::from_secs(3);
const PANEL_WIDTH: f32 = 340.0;

pub struct Stack {
    pub name: String,
    pub running: u32,
    pub total: u32,
    /// Other projects depend on it, so Stop asks for a second press.
    pub shared: bool,
}

#[derive(Default)]
pub struct State {
    pub stacks: Vec<Stack>,
    /// Stacks with a start or stop in flight.
    pub busy: Vec<String>,
    /// A shared stack whose Stop was pressed once and waits for the confirming press.
    pub confirm: Option<String>,
    pub error: Option<String>,
    me: Option<AppHandle<State>>,
    tray: Option<Tray>,
}

impl State {
    fn apply(&mut self, listed: Result<Vec<Stack>, String>) {
        match listed {
            Ok(stacks) => {
                self.stacks = stacks;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
        if let Some(tray) = &self.tray {
            let up = self.stacks.iter().filter(|s| s.running > 0).count();
            tray.set_title(if up > 0 { up.to_string() } else { String::new() });
        }
    }

    pub fn press(&mut self, name: &str) {
        let Some(stack) = self.stacks.iter().find(|s| s.name == name) else { return };
        if self.busy.iter().any(|b| b == name) {
            return;
        }
        let stopping = stack.running > 0;
        if stopping && stack.shared && self.confirm.as_deref() != Some(name) {
            self.confirm = Some(name.to_owned());
            return;
        }
        self.confirm = None;
        self.busy.push(name.to_owned());
        // Headless scenes and tests have no handle, so they never touch Docker.
        if let Some(me) = self.me.clone() {
            let name = name.to_owned();
            std::thread::spawn(move || {
                // start/stop rather than up/down: `ls --all` only lists stacks that still have
                // containers, so `down` would drop the stack from the list.
                let result = docker(&["compose", "-p", &name, if stopping { "stop" } else { "start" }]);
                let listed = list();
                me.update(move |s, _| {
                    s.busy.retain(|b| *b != name);
                    s.apply(listed);
                    if let Err(e) = result {
                        s.error = Some(e);
                    }
                });
            });
        }
    }
}

fn docker(args: &[&str]) -> Result<String, String> {
    let out = Command::new("docker").args(args).output().map_err(|e| format!("docker: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

fn list() -> Result<Vec<Stack>, String> {
    #[derive(Deserialize)]
    struct Row {
        #[serde(rename = "Name")]
        name: String,
        #[serde(rename = "Status")]
        status: String,
    }
    let rows: Vec<Row> = serde_json::from_str(&docker(&["compose", "ls", "--all", "--format", "json"])?)
        .map_err(|e| format!("docker compose ls: {e}"))?;
    let shared = std::env::var("COMPOSE_TRAY_SHARED").unwrap_or_default();
    let shared: Vec<&str> = shared.split(',').map(str::trim).collect();
    let mut stacks: Vec<Stack> = rows
        .into_iter()
        .map(|r| {
            let (running, total) = parse_status(&r.status);
            let shared = shared.contains(&r.name.as_str());
            Stack { name: r.name, running, total, shared }
        })
        .collect();
    stacks.sort_by(|a, b| b.shared.cmp(&a.shared).then_with(|| a.name.cmp(&b.name)));
    Ok(stacks)
}

/// `"exited(1), running(14)"` -> `(14, 15)`.
fn parse_status(status: &str) -> (u32, u32) {
    let mut running = 0;
    let mut total = 0;
    for part in status.split(',') {
        let Some((state, n)) = part.trim().split_once('(') else { continue };
        let n: u32 = n.trim_end_matches(')').parse().unwrap_or(0);
        total += n;
        if state == "running" {
            running += n;
        }
    }
    (running, total)
}

fn toggle(s: &mut State, tx: &mut Tx) {
    let Some(me) = &s.me else { return };
    if me.is_visible() {
        tx.close_window();
    } else {
        // Top-right, just under the menu bar, where the tray icon lives.
        me.place(DisplayTarget::UnderPointer, OverlayPlacement::Edge {
            edge: ScreenEdge::Top,
            margin: 40.0,
            align: Align::End,
            inset: 12.0,
        });
        me.open();
    }
}

fn on_key(_: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Escape | Key::Command('w') => tx.close_window(),
        _ => return false,
    }
    true
}

fn demo() -> Vec<Stack> {
    [
        ("dev-services", 14, 15, true),
        ("blog", 2, 2, false),
        ("billing-api", 0, 2, false),
        ("billing-api-worker", 0, 2, false),
    ]
    .into_iter()
    .map(|(name, running, total, shared)| Stack { name: name.into(), running, total, shared })
    .collect()
}

fn main() {
    let headless = std::env::args().any(|a| {
        matches!(a.as_str(), "--snap" | "--tree" | "--script" | "--list-scenes" | "--trace" | "--strip" | "--video" | "--html")
    });
    let spec = AppSpec::<State> {
        scenes: &[
            ("demo", |s| s.stacks = demo()),
            ("busy", |s| {
                s.stacks = demo();
                s.busy = vec!["blog".into()];
            }),
            ("confirm", |s| {
                s.stacks = demo();
                s.confirm = Some("dev-services".into());
            }),
            ("error", |s| {
                s.stacks = Vec::new();
                s.error = Some("Cannot connect to the Docker daemon. Is the docker daemon running?".into());
            }),
        ],
        on_key: Some(on_key),
        ..AppSpec::new("Compose Tray", (PANEL_WIDTH, 200.0), State::default, view::view)
    };
    let app = App::new(spec)
        .windowless()
        .accessory()
        .configured_options(WindowOptions::launcher_panel())
        .fit_content_height()
        .on_focus(|_, focused, tx| {
            if !focused {
                tx.close_window();
            }
        })
        .global_shortcut(SHORTCUT, toggle);
    let me = app.handle();
    let app = app.init(move || {
        let mut s = State { me: Some(me), ..State::default() };
        s.apply(list());
        s
    });

    if !headless {
        let poller = app.handle();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(POLL);
                let listed = list();
                poller.update(move |s, _| s.apply(listed));
            }
        });

        let events = app.handle();
        let spec = TraySpec::new("dev.compose-tray", "Compose Tray", tray_icon())
            .tooltip("Compose stacks")
            .menu(vec![TrayItem::action("open", "Open"), TrayItem::Separator, TrayItem::action("quit", "Quit")]);
        match Tray::new(spec, move |event| match event {
            TrayEvent::Activate { .. } => events.update(toggle),
            TrayEvent::Menu(id) if id == "open" => events.update(toggle),
            TrayEvent::Menu(id) if id == "quit" => events.quit(),
            _ => {}
        }) {
            Ok(tray) => app.handle().update(move |s, _| {
                s.tray = Some(tray);
                // Re-apply the current list so the tray title shows the count right away.
                let stacks = std::mem::take(&mut s.stacks);
                s.apply(Ok(stacks));
            }),
            Err(e) => eprintln!("compose-tray: tray unavailable: {e}"),
        }
    }

    app.run();
}

/// Three stacked bars at 2x for a 22pt menu bar, as a template image so macOS tints it.
fn tray_icon() -> TrayIcon {
    const SIZE: u32 = 44;
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let bar = [9..15, 19..25, 29..35].iter().any(|r| r.contains(&y)) && (8..36).contains(&x);
            if bar {
                let i = ((y * SIZE + x) * 4) as usize;
                pixels[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
    }
    TrayIcon::rgba(SIZE, SIZE, pixels).template(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn status_counts_running_and_total_containers() {
        assert_eq!(parse_status("running(2)"), (2, 2));
        assert_eq!(parse_status("exited(1), running(14)"), (14, 15));
        assert_eq!(parse_status("exited(2)"), (0, 2));
    }

    #[test]
    fn stopping_a_shared_stack_takes_a_second_press() {
        let state = State { stacks: demo(), ..State::default() };
        let env = Env { system_dark: true, scale: 2.0 };
        let mut rt = Runtime::new(state, view::view, (PANEL_WIDTH, 400.0), env);
        rt.frame(0.0);
        let mut press = |rt: &mut Runtime<State>, key: &str| {
            let (x, y) = rt.find(key).unwrap();
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
        };

        press(&mut rt, "action-dev-services");
        assert_eq!(rt.state.confirm.as_deref(), Some("dev-services"));
        assert!(rt.state.busy.is_empty());

        press(&mut rt, "action-dev-services");
        assert_eq!(rt.state.confirm, None);
        assert_eq!(rt.state.busy, ["dev-services"]);

        press(&mut rt, "action-blog");
        assert_eq!(rt.state.busy, ["dev-services", "blog"]);
    }
}
