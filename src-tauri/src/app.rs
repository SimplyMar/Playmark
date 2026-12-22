use super::{
    games::{Catalog, Game},
    rpc,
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
    ready: bool,
}
enum Action {
    Show(Game, oneshot::Sender<Result<Status, String>>),
    Stop,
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
    fn id(&self) -> String {
        fs::read_to_string(self.dir.join("application-id.txt"))
            .unwrap_or_default()
            .trim()
            .to_string()
    }
    fn update(&self, s: &Status) {
        *self.status.lock().unwrap() = s.clone()
    }
    fn scan(&self, s: &mut Status) {
        let (discord, games) = self.catalog.read().unwrap().running(s.automatic);
        s.discord = discord;
        if games.first().map(|g| &g.id) != s.running.first().map(|g| &g.id) {
            s.detected = if games.is_empty() { 0 } else { now() };
        }
        s.running = games;
        s.ready = rpc::valid_id(&self.id());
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
async fn worker(app: tauri::AppHandle, db: Arc<Core>, mut rx: UnboundedReceiver<Action>) {
    let mut s = db.status.lock().unwrap().clone();
    let mut pipe = None;
    let mut ticker = tokio::time::interval(Duration::from_secs(3));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            Some(msg)=rx.recv()=>match msg{
                Action::Show(g,reply)=>{
                    db.scan(&mut s);
                    if prefer_native(&s){
                        let _=reply.send(Err("A game is running. Discord handles its activity.".into()));continue
                    }
                    let id=db.id();
                    if !rpc::valid_id(&id){let _=reply.send(Err("Enter your Application ID in Settings.".into()));continue}
                    rpc::clear(&mut pipe).await;
                    s.active=None;s.note.clear();s.start=now();
                    let result=match rpc::start(&id,&g,s.start).await{
                        Ok((p,note))=>{pipe=Some(p);s.active=Some(g);s.note=note;s.discord=true;Ok(s.clone())}
                        Err(e)=>{s.note=format!("Connection failed. {e}");Err(s.note.clone())}
                    };
                    db.update(&s);let _=reply.send(result);
                }
                Action::Stop=>{rpc::clear(&mut pipe).await;s.active=None;s.note.clear();}
                Action::Quit=>{rpc::clear(&mut pipe).await;app.exit(0);break}
                Action::Auto(value)=>{s.automatic=value;db.scan(&mut s);}
            },
            _=ticker.tick()=>{
                db.scan(&mut s);
                if rpc::monitor(&mut pipe).await.is_err(){
                    pipe=None;s.active=None;s.note="Discord disconnected. Click Show on Discord to start again.".into();
                }
            }
        }
        if prefer_native(&s) && s.active.is_some() {
            rpc::clear(&mut pipe).await;
            s.active = None;
            s.note = "Manual sharing stopped when the game opened.".into()
        }
        db.update(&s)
    }
}

#[tauri::command]
fn status(db: State<'_, Arc<Core>>) -> Status {
    db.status.lock().unwrap().clone()
}
#[tauri::command]
fn settings(db: State<'_, Arc<Core>>) -> (String, usize) {
    (db.id(), db.catalog.read().unwrap().all.len())
}
#[tauri::command]
fn configure(db: State<'_, Arc<Core>>, id: String, automatic: bool) -> Result<(), String> {
    if !id.is_empty() && !rpc::valid_id(&id) {
        return Err("The Application ID must contain 17 to 20 digits.".into());
    }
    if db.id() != id && db.status.lock().unwrap().active.is_some() {
        return Err("Stop sharing before changing the ID.".into());
    }
    fs::write(db.dir.join("application-id.txt"), id)
        .and_then(|_| fs::write(db.dir.join("auto.txt"), automatic.to_string()))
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
) -> Result<Vec<Game>, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || db.catalog.read().unwrap().search(&query, limit))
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
        || game.name.chars().count() > 128
        || game.name.chars().any(char::is_control)
    {
        return Err("Enter a title between 1 and 128 characters.".into());
    }
    let (tx, rx) = oneshot::channel();
    db.tx
        .send(Action::Show(game, tx))
        .map_err(|_| "Playmark has stopped.")?;
    rx.await.map_err(|_| "Connection lost.".to_string())?
}
#[tauri::command]
fn stop(db: State<'_, Arc<Core>>) {
    let _ = db.tx.send(Action::Stop);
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
                .user_agent("Playmark/1.1 (Windows)")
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
            status, settings, configure, search, steam, banner, refresh, show_game, stop, quit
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
        let (_, games) = c.running(false);
        assert!(games.is_empty());
    }
}
