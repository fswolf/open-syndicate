use super::*;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

const SOON: Duration = Duration::from_millis(40);

fn activity(details: &str) -> Activity {
    Activity {
        details: details.into(),
        state: "On a mission".into(),
        party: Some((2, 4)),
        since: 1_800_000_000,
    }
}

/// A directory of a test's own, with Discord's socket within it, and a thread that tells what
/// comes from the sender.
struct There {
    dir: PathBuf,
    to: Sender<Option<Activity>>,
    done: thread::JoinHandle<()>,
}

fn there(name: &str) -> There {
    let dir = std::env::temp_dir().join(format!("osd-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let (to, from) = mpsc::channel();
    let at = dir.clone();
    let done = thread::spawn(move || {
        let open = || open_in([at.clone()].into_iter());
        tell("123", &from, open, SOON, Duration::from_millis(5));
    });
    There { dir, to, done }
}

fn listen(dir: &std::path::Path, name: &str) -> UnixListener {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::remove_file(&path).ok();
    UnixListener::bind(path).unwrap()
}

/// Discord lets the game in, and says so.
fn let_in(l: &UnixListener) -> UnixStream {
    let mut s = l.accept().unwrap().0;
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let hello = answer(&mut s).unwrap();
    assert_eq!(hello, (HELLO, r#"{"v":1,"client_id":"123"}"#.into()));
    send(&mut s, FRAME, r#"{"cmd":"DISPATCH","evt":"READY"}"#).unwrap();
    s
}

/// What it is told next, which it takes.
fn told(s: &mut UnixStream) -> String {
    let (kind, words) = answer(s).unwrap();
    assert_eq!(kind, FRAME);
    send(s, FRAME, r#"{"cmd":"SET_ACTIVITY","evt":null}"#).unwrap();
    words
}

#[test]
fn what_is_on_is_told_as_discord_wants_it() {
    let mut a = activity("Syndicate: \"Côte d'Ivoire\"\n");
    let pid = std::process::id();
    assert_eq!(
        command(&a, 7),
        format!(
            "{{\"cmd\":\"SET_ACTIVITY\",\"nonce\":\"7\",\"args\":{{\"pid\":{pid},\"activity\":{{\
             \"details\":\"Syndicate: \\\"Côte d'Ivoire\\\"\\u000a\",\"state\":\"On a mission\",\
             \"party\":{{\"id\":\"{pid}\",\"size\":[2,4]}},\"timestamps\":{{\"start\":1800000000000}},\
             \"assets\":{{\"large_image\":\"{ICON}\",\"large_text\":\"Open Syndicate\"}},\
             \"buttons\":[{{\"label\":\"{}\",\"url\":\"{}\"}}]}}}}}}",
            LINK.0, LINK.1
        )
    );
    // A line of one letter would have all of it refused.
    (a.details, a.state, a.party) = ("x".into(), String::new(), None);
    let words = command(&a, 1);
    assert!(!words.contains("details") && !words.contains("state") && !words.contains("party"));
    assert_eq!(quoted(&"é".repeat(300)).chars().count(), 130);
    // (What Discord takes of a button.)
    assert!(LINK.0.len() <= 32 && LINK.1.len() <= 512);
}

#[test]
fn discord_is_told_what_is_on_and_when_it_has_come_back() {
    let t = there("back");
    // Not there yet; then there, where Flatpak has it.
    t.to.send(Some(activity("one"))).unwrap();
    thread::sleep(SOON);
    let within = "app/com.discordapp.Discord/discord-ipc-3";
    let l = listen(&t.dir, within);
    let mut s = let_in(&l);
    assert!(told(&mut s).contains(r#""details":"one""#));
    // Told again now and then; a ping in between is answered.
    let (kind, _) = answer(&mut s).unwrap();
    assert_eq!(kind, FRAME);
    send(&mut s, PING, "x").unwrap();
    assert_eq!(answer_raw(&mut s), (PONG, "x".into()));
    send(&mut s, FRAME, "{}").unwrap();
    t.to.send(Some(activity("two"))).unwrap();
    while !told(&mut s).contains(r#""details":"two""#) {}
    // Discord is closed, and started again.
    drop((s, l));
    thread::sleep(SOON);
    let l = listen(&t.dir, within);
    let mut s = let_in(&l);
    assert!(told(&mut s).contains(r#""details":"two""#));
    // Nothing is to be shown: the line is closed. And then something is again.
    t.to.send(None).unwrap();
    while let Ok((FRAME, _)) = answer(&mut s) {
        send(&mut s, FRAME, "{}").ok();
    }
    t.to.send(Some(activity("three"))).unwrap();
    let mut s = let_in(&l);
    assert!(told(&mut s).contains(r#""details":"three""#));
    // The game ends, and with it all this.
    drop(t.to);
    while let Ok((FRAME, _)) = answer(&mut s) {
        send(&mut s, FRAME, "{}").ok();
    }
    t.done.join().unwrap();
    std::fs::remove_dir_all(t.dir).ok();
}

/// A message as it comes, a pong too.
fn answer_raw(s: &mut UnixStream) -> (u32, String) {
    let mut head = [0; 8];
    s.read_exact(&mut head).unwrap();
    let mut words = vec![0; head[4] as usize];
    s.read_exact(&mut words).unwrap();
    (head[0] as u32, String::from_utf8(words).unwrap())
}

#[test]
fn an_application_discord_does_not_know_is_not_tried_again() {
    let t = there("unknown");
    let l = listen(&t.dir, "discord-ipc-0");
    t.to.send(Some(activity("one"))).unwrap();
    let mut s = l.accept().unwrap().0;
    answer(&mut s).unwrap();
    send(
        &mut s,
        CLOSE,
        r#"{"code":4000,"message":"Invalid Client ID"}"#,
    )
    .unwrap();
    t.done.join().unwrap();
    std::fs::remove_dir_all(t.dir).ok();
}

#[test]
fn what_makes_no_sense_ends_the_line_and_no_more() {
    let t = there("nonsense");
    let l = listen(&t.dir, "discord-ipc-0");
    t.to.send(Some(activity("one"))).unwrap();
    let mut s = l.accept().unwrap().0;
    answer(&mut s).unwrap();
    s.write_all(&[0xFF; 8]).unwrap();
    let mut s = let_in(&l);
    assert!(told(&mut s).contains("one"));
    drop(t.to);
    drop(s);
    t.done.join().unwrap();
    std::fs::remove_dir_all(t.dir).ok();
}
