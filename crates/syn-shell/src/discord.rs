//! What is being played, for Discord to show beside the player's name ("Rich Presence").
//!
//! Discord's own program on this machine is told, by the socket it has for that (`discord-ipc-0`
//! to `-9`; on Windows a pipe): nothing goes over the network from here, and nothing is heard of
//! where there is no Discord. Both ways a message is a number for its kind, its length and so
//! much JSON; the first says which application it is, of those Discord knows, and every one
//! after what is shown now.
//!
//! It is all done on a thread of its own (`Presence`), so that no game waits for it.

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The number of the application "Open Syndicate" at Discord, which is no secret: it gives the
/// name shown. Empty: there is none, and nothing of all this either.
const APPLICATION: &str = "1586695779035127962";

/// The picture beside it: the port's own icon.
const ICON: &str =
    "https://raw.githubusercontent.com/fswolf/open-syndicate/main/icon/open-syndicate-512.png";
/// The button under it, for others.
const LINK: (&str, &str) = (
    "Get Open Syndicate",
    "https://github.com/fswolf/open-syndicate",
);

/// How often Discord is looked for, and told again: that finds out, too, that it has been
/// closed or started anew.
const AGAIN: Duration = Duration::from_secs(20);
/// Discord takes five changes in 20 seconds.
const APART: Duration = Duration::from_secs(4);
/// The longest an answer is waited for.
#[cfg(unix)]
const ANSWER: Duration = Duration::from_secs(5);

/// The application's number, if there is one. OPEN_SYNDICATE_DISCORD is another's.
pub fn application() -> Option<String> {
    let other = std::env::var("OPEN_SYNDICATE_DISCORD").ok();
    Some(other.unwrap_or(APPLICATION.into())).filter(|id| !id.is_empty())
}

/// What is shown: two lines, how many play of how many could, and since when (in seconds since
/// 1970).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Activity {
    pub details: String,
    pub state: String,
    pub party: Option<(usize, usize)>,
    pub since: u64,
}

/// The time now, as an activity has it.
pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |s| s.as_secs())
}

/// Where Discord is told what is on.
#[derive(Default)]
pub struct Presence {
    to: Option<Sender<Option<Activity>>>,
    shown: Option<Activity>,
}

impl Presence {
    /// This is on now; `None`: nothing is to be shown.
    pub fn show(&mut self, activity: Option<Activity>) {
        if self.shown == activity {
            return;
        }
        if self.to.is_none() {
            let Some(id) = application() else { return };
            let (to, from) = mpsc::channel();
            let run = move || tell(&id, &from, open, AGAIN, APART);
            let name = thread::Builder::new().name("discord".into());
            if name.spawn(run).is_err() {
                return;
            }
            self.to = Some(to);
        }
        // (It has ended if Discord does not know the application.)
        if let Some(to) = &self.to {
            to.send(activity.clone()).ok();
        }
        self.shown = activity;
    }
}

/// What Discord is reached by.
trait Pipe: Read + Write {}
impl<T: Read + Write> Pipe for T {}

/// Tells Discord whatever comes, the last of it if there is more at a time; until nothing can
/// come any more, or Discord says that there is no such application.
fn tell(
    id: &str,
    from: &Receiver<Option<Activity>>,
    open: impl Fn() -> Option<Box<dyn Pipe>>,
    again: Duration,
    apart: Duration,
) {
    let mut wanted: Option<Activity> = None;
    let mut line: Option<Box<dyn Pipe>> = None;
    let mut number = 0u32;
    loop {
        match from.recv_timeout(again) {
            Ok(a) => wanted = a,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let began = Instant::now();
        while let Ok(a) = from.try_recv() {
            wanted = a;
        }
        // (With the line closed Discord shows nothing any more.)
        let Some(activity) = &wanted else {
            line = None;
            continue;
        };
        // (A line that was there and is gone may be there anew.)
        for _ in 0..if line.is_some() { 2 } else { 1 } {
            if line.is_none() {
                line = open();
                match line.as_mut().map(|l| greet(l, id)) {
                    None | Some(Ok(None)) => {}
                    Some(Ok(Some(why))) => {
                        eprintln!("Discord does not show what is played: {why}");
                        return;
                    }
                    Some(Err(_)) => line = None,
                }
            }
            let Some(l) = &mut line else { break };
            number = number.wrapping_add(1);
            match send(l, FRAME, &command(activity, number)).and_then(|()| answer(l)) {
                Ok((FRAME, said)) => {
                    if said.contains(r#""evt":"ERROR""#) {
                        eprintln!("Discord does not show what is played: {said}");
                    }
                    break;
                }
                _ => line = None,
            }
        }
        thread::sleep(apart.saturating_sub(began.elapsed()));
    }
}

/// The kinds of messages.
const HELLO: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

/// The longest answer looked at. (Who the player is comes with the first.)
const LONGEST: u32 = 64 * 1024;

fn send(to: &mut dyn Pipe, kind: u32, words: &str) -> io::Result<()> {
    // (In one piece: Discord takes half a message for a broken one.)
    let mut all = kind.to_le_bytes().to_vec();
    all.extend((words.len() as u32).to_le_bytes());
    all.extend(words.as_bytes());
    to.write_all(&all)?;
    to.flush()
}

/// The next message that is one: a ping is answered.
fn answer(from: &mut dyn Pipe) -> io::Result<(u32, String)> {
    loop {
        let mut head = [0; 8];
        from.read_exact(&mut head)?;
        let [a, b, c, d, e, f, g, h] = head;
        let (kind, long) = (
            u32::from_le_bytes([a, b, c, d]),
            u32::from_le_bytes([e, f, g, h]),
        );
        if long > LONGEST {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut words = vec![0; long as usize];
        from.read_exact(&mut words)?;
        let words = String::from_utf8_lossy(&words).into_owned();
        match kind {
            PING => send(from, PONG, &words)?,
            PONG => {}
            _ => return Ok((kind, words)),
        }
    }
}

/// Which application this is. If Discord will not have it, why.
fn greet(line: &mut dyn Pipe, id: &str) -> io::Result<Option<String>> {
    send(
        line,
        HELLO,
        &format!(r#"{{"v":1,"client_id":{}}}"#, quoted(id)),
    )?;
    let (kind, said) = answer(line)?;
    Ok((kind == CLOSE).then_some(said))
}

/// An activity as Discord is told it.
fn command(a: &Activity, number: u32) -> String {
    let (pid, icon) = (std::process::id(), quoted(ICON));
    let mut all = String::new();
    // (Two letters are the least a line can have.)
    for (name, words) in [("details", &a.details), ("state", &a.state)] {
        if words.chars().count() >= 2 {
            _ = write!(all, r#""{name}":{},"#, quoted(words));
        }
    }
    if let Some((here, most)) = a.party {
        _ = write!(all, r#""party":{{"id":"{pid}","size":[{here},{most}]}},"#);
    }
    let (label, link) = (quoted(LINK.0), quoted(LINK.1));
    format!(
        r#"{{"cmd":"SET_ACTIVITY","nonce":"{number}","args":{{"pid":{pid},"activity":{{{all}"timestamps":{{"start":{}}},"assets":{{"large_image":{icon},"large_text":"Open Syndicate"}},"buttons":[{{"label":{label},"url":{link}}}]}}}}}}"#,
        a.since * 1000
    )
}

/// Words as JSON has them, 128 letters at the most.
fn quoted(words: &str) -> String {
    let mut q = String::from('"');
    for c in words.chars().take(128) {
        match c {
            '"' | '\\' => q.extend(['\\', c]),
            c if c < ' ' => _ = write!(q, "\\u{:04x}", c as u32),
            c => q.push(c),
        }
    }
    q + "\""
}

/// Discord's line, the first of ten there is.
#[cfg(windows)]
fn open() -> Option<Box<dyn Pipe>> {
    let mut all = std::fs::OpenOptions::new();
    all.read(true).write(true);
    (0..10).find_map(|n| {
        let pipe = all.open(format!(r"\\.\pipe\discord-ipc-{n}")).ok()?;
        Some(Box::new(pipe) as Box<dyn Pipe>)
    })
}

#[cfg(unix)]
fn open() -> Option<Box<dyn Pipe>> {
    let vars = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"];
    let dirs = vars.into_iter().filter_map(std::env::var_os);
    open_in(dirs.map(Into::into).chain(["/tmp".into()]))
}

/// Where it is in the user's own directory: there itself, or where Flatpak and Snap put it.
#[cfg(unix)]
const WITHIN: [&str; 6] = [
    "",
    "app/com.discordapp.Discord",
    "app/dev.vencord.Vesktop",
    ".flatpak/com.discordapp.Discord/xdg-run",
    ".flatpak/dev.vencord.Vesktop/xdg-run",
    "snap.discord",
];

#[cfg(unix)]
fn open_in(dirs: impl Iterator<Item = std::path::PathBuf>) -> Option<Box<dyn Pipe>> {
    use std::os::unix::net::UnixStream;
    let places = dirs.flat_map(|dir| WITHIN.map(|w| dir.join(w)));
    let mut all = places.flat_map(|dir| (0..10).map(move |n| dir.join(format!("discord-ipc-{n}"))));
    all.find_map(|path| {
        // (One left behind by a Discord that is gone lets nobody in.)
        let line = UnixStream::connect(path).ok()?;
        line.set_read_timeout(Some(ANSWER)).ok()?;
        line.set_write_timeout(Some(ANSWER)).ok()?;
        Some(Box::new(line) as Box<dyn Pipe>)
    })
}

#[cfg(all(test, unix))]
#[path = "discord_tests.rs"]
mod tests;
