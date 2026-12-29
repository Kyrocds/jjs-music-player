//! Phone remote: a small page in your own Wi-Fi. Off until it is switched on, and only
//! someone who has the secret address can use it.
use crate::core::{Core, Job, View};
use std::{io::{BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream, UdpSocket}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, time::Duration};

pub struct Remote { stop: Arc<AtomicBool>, pub url: String }
impl Drop for Remote { fn drop(&mut self) { self.stop.store(true, Relaxed); } }

pub fn start(core: Arc<Mutex<Core>>, secret: String, wake: impl Fn() + Send + Clone + 'static) -> Result<Remote, String> {
    let listener = (8421..8431).find_map(|p| TcpListener::bind(("0.0.0.0", p)).ok()).ok_or("No free network port for the phone remote")?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    // Asks Windows which address this PC has in the network. Nothing is sent.
    let ip = UdpSocket::bind("0.0.0.0:0").and_then(|s| { s.connect("192.168.0.1:9")?; s.local_addr() }).map(|a| a.ip().to_string()).unwrap_or("127.0.0.1".into());
    let stop = Arc::new(AtomicBool::new(false));
    let (s, url) = (stop.clone(), format!("http://{ip}:{port}/{secret}/"));
    std::thread::spawn(move || {
        let busy = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        while !s.load(Relaxed) {
            match listener.accept() {
                Ok((c, _)) if busy.load(Relaxed) < 16 => {
                    let (core, secret, wake, busy) = (core.clone(), secret.clone(), wake.clone(), busy.clone());
                    busy.fetch_add(1, Relaxed);
                    std::thread::spawn(move || { let _ = serve(c, &core, &secret); busy.fetch_sub(1, Relaxed); wake(); });
                }
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(40)),
            }
        }
    });
    Ok(Remote { stop, url })
}

fn serve(c: TcpStream, core: &Mutex<Core>, secret: &str) -> std::io::Result<()> {
    c.set_nonblocking(false)?;
    c.set_read_timeout(Some(Duration::from_secs(4)))?;
    c.set_write_timeout(Some(Duration::from_secs(4)))?;
    let mut r = BufReader::new(c.try_clone()?.take(8192));
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut w = line.split_whitespace();
    let (method, path) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
    loop { let mut h = String::new(); if r.read_line(&mut h)? == 0 || h.trim().is_empty() { break; } }
    let mut c = c;
    let Some(what) = path.strip_prefix('/').and_then(|p| p.strip_prefix(secret)).and_then(|p| p.strip_prefix('/')) else {
        std::thread::sleep(Duration::from_millis(400)); // makes guessing pointless
        return c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    };
    let (kind, body) = match (method, what) {
        ("GET", "") => ("text/html; charset=utf-8", PAGE.to_string()),
        ("GET", "state") => ("application/json", state(&core.lock().unwrap())),
        ("POST", w) => { act(&mut core.lock().unwrap(), w); ("application/json", state(&core.lock().unwrap())) }
        _ => ("text/plain", String::new()),
    };
    write!(c, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}", body.len())
}

pub fn state(c: &Core) -> String {
    let songs: Vec<_> = c.list(c.view).iter().take(400).map(|f| serde_json::json!([f.id, f.name])).collect();
    let lists: Vec<_> = c.library.lists.iter().map(|l| l.name.clone()).collect();
    serde_json::json!({ "song": c.song.as_ref().map(|s| s.name.clone()), "id": c.song.as_ref().map(|s| s.id.clone()), "playing": c.player.running() && c.job == Job::Song, "at": c.now().max(0.0), "length": c.length,
        "speed": c.now_prefs().speed, "human": c.settings.human.on, "drums": c.is_drums(), "songs": songs, "lists": lists }).to_string()
}
pub fn act(c: &mut Core, what: &str) {
    let playing = c.player.running();
    match what.split_once('/').unwrap_or((what, "")) {
        ("play", "") => { let p = playing && c.preview; c.toggle(p) }
        ("stop", _) => c.stop(), ("next", _) => c.step(1, playing), ("previous", _) => c.step(-1, playing),
        ("faster", _) => c.tune(|p| p.speed += 5), ("slower", _) => c.tune(|p| p.speed = p.speed.saturating_sub(5)),
        ("human", _) => { let on = !c.settings.human.on; c.change(|s| s.human.on = on) }
        ("song", n) => if let Some(f) = n.parse::<usize>().ok().and_then(|n| c.list(c.view).get(n).cloned()) { c.select(f); c.preview = false; c.start(); },
        ("list", n) => match n.parse::<usize>() { Ok(n) if n < c.library.lists.len() => c.view = View::List(n), _ => c.view = View::All },
        _ => {}
    }
}

const PAGE: &str = r##"<!DOCTYPE html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>Music Player</title>
<style>*{box-sizing:border-box}body{margin:0;background:#2b2b2b;color:#e6e6e6;font:16px "Segoe UI",system-ui,sans-serif}header{position:sticky;top:0;background:#363636;border-bottom:1px solid #1c1c1c;padding:12px}
h1{font-size:18px;margin:0 0 2px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}#t{color:#a3a3a3;font-size:14px}#bar{height:6px;background:#1c1c1c;margin:10px 0}#bar i{display:block;height:100%;background:#ffad33;width:0}
.r{display:flex;gap:4px;margin-top:4px}button,select{flex:1;min-height:46px;background:#474747;color:inherit;border:1px solid #1c1c1c;border-radius:2px;font:inherit}button:active,.on{background:#ffad33;color:#161616}
ol{list-style:none;margin:0;padding:0}li{padding:13px 12px;border-bottom:1px solid #222}li.now{background:#ffad33;color:#161616}</style>
<header><h1 id=s></h1><div id=t></div><div id=bar><i></i></div><div class=r><button data-a=previous>Back</button><button data-a=play id=p>Play</button><button data-a=stop>Stop</button><button data-a=next>Next</button></div>
<div class=r><button data-a=slower>Slower</button><button data-a=faster>Faster</button><button data-a=human id=h>Human</button><select id=l></select></div></header><ol id=o></ol>
<script>let k='';const $=i=>document.getElementById(i),m=s=>Math.floor(s/60)+':'+String(Math.floor(s%60)).padStart(2,'0');
async function go(a){try{show(await(await fetch(a||'state',{method:a?'POST':'GET'})).json())}catch(e){$('t').textContent='No connection to the PC'}}
function show(d){$('s').textContent=d.song||'No song';$('t').textContent=m(d.at)+' / '+m(d.length)+'   '+d.speed+'%';document.querySelector('#bar i').style.width=(d.length?d.at/d.length*100:0)+'%';
$('p').textContent=d.playing?'Pause':'Play';$('p').className=d.playing?'on':'';$('h').className=d.human?'on':'';const n=JSON.stringify([d.songs,d.id,d.lists]);if(n==k)return;k=n;
const o=$('o');o.replaceChildren(...d.songs.map((x,i)=>{const e=document.createElement('li');e.textContent=x[1];if(x[0]==d.id)e.className='now';e.onclick=()=>go('song/'+i);return e}));
const v=$('l').value;$('l').replaceChildren(...['All songs',...d.lists].map((x,i)=>{const e=document.createElement('option');e.textContent=x;e.value=i-1;return e}));if(v)$('l').value=v}
document.querySelectorAll('[data-a]').forEach(b=>b.onclick=()=>go(b.dataset.a));$('l').onchange=()=>go('list/'+$('l').value);go();setInterval(go,1000)</script>"##;
