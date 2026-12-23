use super::{
    games::{Catalog, Game},
    plans,
    session::Session,
};
use serde::Serialize;
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, RwLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, State};
use tokio::sync::{
    mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender},
    oneshot,
};

#[derive(Serialize, Clone, Default)]
struct Status {
    discord: bool,
    running: Vec<Game>,
    active: Option<Game>,
    start: u64,
    detected: u64,
    note: String,
    automatic: bool,
    session_file: String,
    session_pid: Option<u32>,
}
enum Action {
    Show(Game, oneshot::Sender<Result<Status, String>>),
    Stop(oneshot::Sender<Status>),
    Quit,
    Auto(bool),
}
struct Core {
    catalog: RwLock<Catalog>,
    status: Mutex<Status>,
    tx: UnboundedSender<Action>,
    dir: PathBuf,
    client: reqwest::Client,
}
impl Core {
    fn update(&self, s: &Status) {
        *self.status.lock().unwrap() = s.clone()
    }
    fn scan(&self, s: &mut Status, session: &Option<Session>) {
        let (discord, games) = self
            .catalog
            .read()
            .unwrap()
            .running(s.automatic, session.as_ref().map(Session::pid));
        s.discord = discord;
        if games.first().map(|g| &g.id) != s.running.first().map(|g| &g.id) {
            s.detected = if games.is_empty() { 0 } else { now() };
        }
        s.running = games;
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn prefer_native(s: &Status) -> bool {
    s.automatic && !s.running.is_empty()
}
fn end_session(s: &mut Status, session: &mut Option<Session>) {
    drop(session.take());
    s.active = None;
    s.start = 0;
    s.session_pid = None;
    s.note.clear();
    s.session_file.clear();
}
fn check_games(db: &Core, s: &mut Status, session: &mut Option<Session>) {
    db.scan(s, session);
    if prefer_native(s) && session.is_some() {
        end_session(s, session);
        s.note = "Session ended because a game opened.".into();
    }
}
fn tick_session(s: &mut Status, session: &mut Option<Session>) {
    if session.as_mut().is_some_and(|w| !w.is_open()) {
        end_session(s, session);
    }
}
async fn worker(app: tauri::AppHandle, db: Arc<Core>, mut rx: UnboundedReceiver<Action>) {
    let mut s = db.status.lock().unwrap().clone();
    let mut session: Option<Session> = None;
    let mut ticker = tokio::time::interval(Duration::from_millis(500));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut ticks = 0;
    loop {
        let action = tokio::select! {
            msg=rx.recv()=>msg,
            _=ticker.tick()=>{
                tick_session(&mut s,&mut session);
                if ticks==0 {check_games(&db,&mut s,&mut session);}
                ticks=(ticks+1)%6;
                db.update(&s);
                continue
            }
        };
        match action {
            Some(Action::Show(g, reply)) => {
                check_games(&db, &mut s, &mut session);
                if prefer_native(&s) {
                    db.update(&s);
                    let _ = reply.send(Err("A running game has priority.".into()));
                    continue;
                }
                end_session(&mut s, &mut session);
                db.update(&s);
                let base = db.dir.clone();
                let game = g.clone();
                let launched =
                    tauri::async_runtime::spawn_blocking(move || Session::start(&base, &game))
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r);
                let result = match launched {
                    Ok(child) => {
                        s.start = now();
                        s.session_file = child.file.clone();
                        if child.temporary_fallback {
                            s.note =
                                "The usual folder is occupied. This session uses a temporary path."
                                    .into();
                        }
                        s.session_pid = Some(child.pid());
                        s.active = Some(g);
                        session = Some(child);
                        Ok(s.clone())
                    }
                    Err(e) => Err(e),
                };
                db.update(&s);
                let _ = reply.send(result);
            }
            Some(Action::Stop(reply)) => {
                end_session(&mut s, &mut session);
                db.update(&s);
                let _ = reply.send(s.clone());
            }
            Some(Action::Quit) | None => {
                end_session(&mut s, &mut session);
                app.exit(0);
                break;
            }
            Some(Action::Auto(value)) => {
                s.automatic = value;
                check_games(&db, &mut s, &mut session);
                db.update(&s);
            }
        }
    }
}

#[tauri::command]
fn status(db: State<'_, Arc<Core>>) -> Status {
    db.status.lock().unwrap().clone()
}
#[tauri::command]
fn settings(db: State<'_, Arc<Core>>) -> usize {
    db.catalog.read().unwrap().all.len()
}
#[tauri::command]
fn session_info(game: Game) -> plans::Plan {
    plans::resolve(&game)
}
#[tauri::command]
fn configure(db: State<'_, Arc<Core>>, automatic: bool) -> Result<(), String> {
    fs::write(db.dir.join("auto.txt"), automatic.to_string())
        .map_err(|_| "Could not save settings.")?;
    db.tx
        .send(Action::Auto(automatic))
        .map_err(|_| "Playmark has stopped.".to_string())
}
#[tauri::command]
async fn search(
    db: State<'_, Arc<Core>>,
    query: String,
    limit: usize,
    matched_only: Option<bool>,
) -> Result<Vec<Game>, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.catalog
            .read()
            .unwrap()
            .search_filtered(&query, limit, matched_only)
    })
    .await
    .map_err(|e| e.to_string())
}
#[tauri::command]
async fn steam(db: State<'_, Arc<Core>>, query: String) -> Result<Vec<Game>, String> {
    super::games::steam_search(&db.client, &query).await
}
#[tauri::command]
async fn banner(db: State<'_, Arc<Core>>, steam: String) -> Result<String, ()> {
    let app = steam.parse::<u32>().map_err(|_| ())?.to_string();
    let data: serde_json::Value = db
        .client
        .get("https://store.steampowered.com/api/appdetails")
        .query(&[
            ("appids", app.as_str()),
            ("filters", "basic"),
            ("l", "english"),
            ("cc", "us"),
        ])
        .send()
        .await
        .map_err(|_| ())?
        .json()
        .await
        .map_err(|_| ())?;
    let url = data[&app]["data"]["header_image"].as_str().ok_or(())?;
    if url.starts_with("https://shared.akamai.steamstatic.com/")
        || url.starts_with("https://shared.fastly.steamstatic.com/")
    {
        Ok(url.into())
    } else {
        Err(())
    }
}
#[tauri::command]
async fn refresh(db: State<'_, Arc<Core>>) -> Result<usize, String> {
    let raw = db
        .client
        .get("https://discord.com/api/v10/applications/detectable")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| "Could not download the Discord catalog.")?
        .bytes()
        .await
        .map_err(|_| "The download was interrupted.")?;
    let next = Catalog::parse(&raw)?;
    let n = next.all.len();
    if n < 1000 {
        return Err("The update is incomplete. Your previous catalog is still available.".into());
    }
    let temp = db.dir.join("catalog.tmp");
    fs::write(&temp, &raw)
        .and_then(|_| fs::rename(temp, db.dir.join("catalog.json")))
        .map_err(|_| "Could not save the catalog.")?;
    *db.catalog.write().unwrap() = next;
    Ok(n)
}
#[tauri::command]
async fn show_game(db: State<'_, Arc<Core>>, mut game: Game) -> Result<Status, String> {
    game.name = game.name.trim().to_string();
    if game.name.is_empty()
        || game.name.chars().count() > 256
        || game.name.chars().any(char::is_control)
    {
        return Err("Enter a title between 1 and 256 characters.".into());
    }
    let (tx, rx) = oneshot::channel();
    db.tx
        .send(Action::Show(game, tx))
        .map_err(|_| "Playmark has stopped.")?;
    rx.await.map_err(|_| "Connection lost.".to_string())?
}
#[tauri::command]
async fn stop(db: State<'_, Arc<Core>>) -> Result<Status, String> {
    let (tx, rx) = oneshot::channel();
    db.tx
        .send(Action::Stop(tx))
        .map_err(|_| "Playmark has stopped.")?;
    rx.await.map_err(|_| "Connection lost.".into())
}
#[tauri::command]
fn quit(db: State<'_, Arc<Core>>) {
    let _ = db.tx.send(Action::Quit);
}
fn reveal(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| reveal(app)))
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            fs::create_dir_all(&dir)?;
            let catalog = fs::read(dir.join("catalog.json"))
                .ok()
                .and_then(|v| Catalog::parse(&v).ok())
                .unwrap_or_else(|| {
                    Catalog::parse(include_bytes!("../catalog.json")).expect("snapshot")
                });
            let automatic = fs::read_to_string(dir.join("auto.txt")).unwrap_or_default() != "false";
            let (tx, rx) = unbounded_channel();
            let client = reqwest::Client::builder()
                .user_agent("Playmark/1.6 (Windows)")
                .timeout(Duration::from_secs(18))
                .build()?;
            let core = Arc::new(Core {
                catalog: RwLock::new(catalog),
                status: Mutex::new(Status {
                    automatic,
                    ..Default::default()
                }),
                tx,
                dir,
                client,
            });
            app.manage(core.clone());
            tauri::async_runtime::spawn(worker(app.handle().clone(), core, rx));
            Ok(())
        })
        .on_window_event(|w, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let core = w.state::<Arc<Core>>();
                if core.tx.send(Action::Quit).is_err() {
                    w.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            status,
            settings,
            session_info,
            configure,
            search,
            steam,
            banner,
            refresh,
            show_game,
            stop,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("Could not start Playmark")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn priority() {
        let mut s = Status {
            automatic: true,
            ..Default::default()
        };
        assert!(!prefer_native(&s));
        s.running.push(Game::default());
        assert!(prefer_native(&s));
        s.automatic = false;
        assert!(!prefer_native(&s));
    }
    #[test]
    fn running_scan() {
        let c = Catalog::parse(include_bytes!("../catalog.json")).unwrap();
        let (_, games) = c.running(false, None);
        assert!(games.is_empty());
    }
}
