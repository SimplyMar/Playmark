use super::games::Game;
use serde_json::{json, Value};
use std::{
    io,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::windows::named_pipe::{ClientOptions, NamedPipeClient},
    time::timeout,
};
pub type Pipe = NamedPipeClient;
static NEXT: AtomicU64 = AtomicU64::new(1);
fn fail(e: &str) -> io::Error {
    io::Error::other(e.to_owned())
}
async fn send<T: AsyncWrite + Unpin>(p: &mut T, op: u32, bytes: &[u8]) -> io::Result<()> {
    let mut frame = Vec::with_capacity(8 + bytes.len());
    frame.extend(op.to_le_bytes());
    frame.extend((bytes.len() as u32).to_le_bytes());
    frame.extend(bytes);
    p.write_all(&frame).await
}
async fn receive<T: AsyncRead + AsyncWrite + Unpin>(p: &mut T) -> io::Result<Value> {
    loop {
        let op = p.read_u32_le().await?;
        let n = p.read_u32_le().await?;
        if n > 1024 * 1024 {
            return Err(fail("Response too large"));
        }
        let mut b = vec![0; n as usize];
        p.read_exact(&mut b).await?;
        if op == 3 {
            send(p, 4, &b).await?;
            continue;
        }
        if op == 4 {
            continue;
        }
        let data: Value = serde_json::from_slice(&b)?;
        if op == 2 || data["evt"] == "ERROR" {
            return Err(fail(
                data["data"]["message"]
                    .as_str()
                    .or(data["message"].as_str())
                    .unwrap_or("Discord rejected the request."),
            ));
        }
        if op == 1 {
            return Ok(data);
        }
    }
}
pub async fn connect(id: &str) -> io::Result<Pipe> {
    if !valid_id(id) {
        return Err(fail("Check your Application ID."));
    }
    for i in 0..10 {
        if let Ok(mut p) = ClientOptions::new().open(format!(r"\\.\pipe\discord-ipc-{i}")) {
            send(
                &mut p,
                0,
                json!({"v":1,"client_id":id}).to_string().as_bytes(),
            )
            .await?;
            if receive(&mut p).await?["evt"] == "READY" {
                return Ok(p);
            }
            return Err(fail("Discord is still starting."));
        }
    }
    Err(fail("Open the Discord desktop app and sign in."))
}
pub fn valid_id(s: &str) -> bool {
    (17..=20).contains(&s.len())
        && s.bytes().all(|v| v.is_ascii_digit())
        && s.parse::<u64>().is_ok()
}
pub fn card(g: &Game, start: u64) -> Value {
    let mut a = json!({"type":0,"name":g.name,"timestamps":{"start":start}});
    if g.icon.starts_with("https://cdn.discordapp.com/app-icons/")
        || g.icon.starts_with("https://shared.akamai.steamstatic.com/")
        || g.icon.starts_with("https://shared.fastly.steamstatic.com/")
    {
        a["assets"] = json!({"large_image":g.icon,"large_text":g.name});
    }
    a
}
async fn publish<T: AsyncRead + AsyncWrite + Unpin>(
    p: &mut T,
    activity: Value,
) -> io::Result<Value> {
    let nonce = NEXT.fetch_add(1, Ordering::Relaxed).to_string();
    let req = json!({"cmd":"SET_ACTIVITY","nonce":nonce,"args":{"pid":std::process::id(),"activity":activity}});
    send(p, 1, req.to_string().as_bytes()).await?;
    loop {
        let reply = receive(p).await?;
        if reply["nonce"] == nonce && reply["cmd"] == "SET_ACTIVITY" {
            return Ok(reply["data"].clone());
        }
    }
}
pub async fn start(id: &str, g: &Game, ts: u64) -> Result<(Pipe, String), String> {
    timeout(Duration::from_secs(8), async {
        let mut pipe = connect(id).await?;
        let mut activity = card(g, ts);
        let mut detail = String::new();
        let response = match publish(&mut pipe, activity.clone()).await {
            Ok(v) => v,
            Err(e) if activity.get("assets").is_some() && e.kind() == io::ErrorKind::Other => {
                activity.as_object_mut().unwrap().remove("assets");
                detail = "Discord rejected the image. Shared the activity without it.".into();
                publish(&mut pipe, activity.clone()).await?
            }
            Err(e) => return Err(e),
        };
        if response["name"].as_str().is_some_and(|s| s != g.name) {
            activity["details"] = json!(g.name);
            activity["status_display_type"] = json!(2);
            publish(&mut pipe, activity).await?;
            detail = "Discord used the app name as the heading. Look for the game in the details."
                .into();
        }
        Ok((pipe, detail))
    })
    .await
    .map_err(|_| "Discord did not respond. Try again.".to_string())?
    .map_err(|e| e.to_string())
}
pub async fn clear(p: &mut Option<Pipe>) {
    if let Some(mut pipe) = p.take() {
        let _ = timeout(Duration::from_secs(2), publish(&mut pipe, Value::Null)).await;
    }
}
pub async fn monitor(p: &mut Option<Pipe>) -> io::Result<()> {
    if let Some(p) = p {
        // Read only after data arrives. A partial frame timeout invalidates the connection.
        if timeout(Duration::from_millis(5), p.readable())
            .await
            .is_ok()
        {
            let mut head = [0; 1];
            match p.try_read(&mut head) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Ok(0) => return Err(fail("Lost connection to Discord.")),
                Err(e) => return Err(e),
                _ => {}
            }
            timeout(Duration::from_secs(1), async {
                let mut rest = [0; 7];
                p.read_exact(&mut rest).await?;
                let n = u32::from_le_bytes(rest[3..].try_into().unwrap());
                if n > 1024 * 1024 || head[0] == 2 {
                    return Err(fail("Discord closed the connection."));
                }
                let mut bytes = vec![0; n as usize];
                p.read_exact(&mut bytes).await?;
                if head[0] == 3 {
                    send(p, 4, &bytes).await?
                }
                Ok(())
            })
            .await??;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_activity_fields_leave_the_app() {
        let mut game = Game {
            name: "Terraria".into(),
            icon: "https://example.com/private.png".into(),
            steam: "105600".into(),
            genre: "Sandbox".into(),
            ..Default::default()
        };
        let expected = json!({"type":0,"name":"Terraria","timestamps":{"start":1234}});
        assert_eq!(card(&game, 1234), expected);
        game.icon.clear();
        assert_eq!(card(&game, 1234), expected);
        game.icon = "https://cdn.discordapp.com/app-icons/123/example.png".into();
        assert_eq!(card(&game, 1234)["assets"]["large_image"], game.icon);
    }
    #[tokio::test]
    async fn simulated_discord() {
        let (mut a, mut b) = tokio::io::duplex(8192);
        let game = Game {
            name: "Terraria".into(),
            ..Default::default()
        };
        let peer = tokio::spawn(async move {
            for clear in [false, true] {
                let v = receive(&mut b).await.unwrap();
                assert_eq!(v["cmd"], "SET_ACTIVITY");
                let act = &v["args"]["activity"];
                if clear {
                    assert!(act.is_null())
                } else {
                    assert_eq!(act["name"], "Terraria");
                    assert_eq!(act["type"], 0);
                    assert_eq!(act["timestamps"]["start"], 1234)
                }
                send(
                    &mut b,
                    1,
                    json!({"nonce":v["nonce"],"cmd":v["cmd"],"data":act})
                        .to_string()
                        .as_bytes(),
                )
                .await
                .unwrap();
            }
        });
        publish(&mut a, card(&game, 1234)).await.unwrap();
        publish(&mut a, Value::Null).await.unwrap();
        peer.await.unwrap()
    }
    #[tokio::test]
    #[ignore]
    async fn discord_handshake() {
        let _pipe = timeout(
            Duration::from_secs(6),
            connect(&std::env::var("PLAYMARK_ID").unwrap()),
        )
        .await
        .unwrap()
        .unwrap();
    }
    #[tokio::test]
    #[ignore]
    async fn discord_live() {
        let g = super::super::games::Catalog::parse(include_bytes!("../catalog.json"))
            .unwrap()
            .search("Terraria", 1)
            .remove(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let (p, info) = start(&std::env::var("PLAYMARK_ID").unwrap(), &g, now)
            .await
            .unwrap();
        println!("Discord ACK {info}");
        let mut p = Some(p);
        tokio::time::sleep(Duration::from_secs(6)).await;
        monitor(&mut p).await.unwrap();
        timeout(
            Duration::from_secs(3),
            publish(p.as_mut().unwrap(), Value::Null),
        )
        .await
        .unwrap()
        .unwrap();
    }
}
