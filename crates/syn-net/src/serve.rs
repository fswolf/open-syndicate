//! The sockets around the hub: a thread that listens and runs it, and two for
//! every connection, one reading and one writing, so that nobody's slow line
//! holds up another's.

use crate::hub::{Hub, Peer};
use crate::message::Build;
use crate::wire;
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Connections at once, those included that have yet to say hello.
const MOST: usize = 24;
/// Who has not been welcomed by then is hung up on.
const STRANGER: Duration = Duration::from_secs(10);
/// Messages on their way to somebody: more, and the connection is no good.
/// (The turns of an hour come in some ten.)
const BACKLOG: usize = 4096;
/// A write that takes longer than this is to nobody.
const STUCK: Duration = Duration::from_secs(10);

enum Heard {
    Bytes(Peer, Vec<u8>),
    Gone(Peer),
}

pub struct Server {
    /// Where it listens.
    pub port: u16,
    /// For the hub's own player.
    pub token: u64,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

/// Something nobody can guess: what the standard library's hash maps are
/// seeded with, which it has from the system.
fn chance() -> u64 {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(Instant::now().elapsed().as_nanos());
    h.finish()
}

fn listener(at: SocketAddr) -> io::Result<TcpListener> {
    let s = Socket::new(Domain::for_address(at), Type::STREAM, Some(Protocol::TCP))?;
    if at.is_ipv6() {
        // IPv4 has a listener of its own, on every system.
        s.set_only_v6(true)?;
    }
    // (On Windows this would let another program take the port as well.)
    #[cfg(not(windows))]
    s.set_reuse_address(true)?;
    s.bind(&at.into())?;
    s.listen(16)?;
    s.set_nonblocking(true)?;
    Ok(s.into())
}

impl Server {
    /// Listens at the port, for IPv4 and, where there is any, IPv6. (Port 0: any that is
    /// free.)
    pub fn start(build: Build, mission: u16, port: u16) -> io::Result<Server> {
        Server::start_at(build, mission, port, true)
    }

    /// `open`: to others, too; or only to programs on this machine.
    pub fn start_at(build: Build, mission: u16, port: u16, open: bool) -> io::Result<Server> {
        let (four, six) = match open {
            true => (Ipv4Addr::UNSPECIFIED, Ipv6Addr::UNSPECIFIED),
            false => (Ipv4Addr::LOCALHOST, Ipv6Addr::LOCALHOST),
        };
        let first = listener((four, port).into())?;
        let port = first.local_addr()?.port();
        let mut listeners = vec![first];
        listeners.extend(listener((six, port).into()));
        let hub = Hub::new(build, mission, chance());
        let token = hub.host_token();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let run = move || Running::new(hub, listeners).run(&stopping);
        let thread = thread::Builder::new().name("hub".into()).spawn(run)?;
        Ok(Server {
            port,
            token,
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Line {
    to: SyncSender<Vec<u8>>,
    stream: TcpStream,
    since: Duration,
}

struct Running {
    hub: Hub,
    listeners: Vec<TcpListener>,
    lines: HashMap<Peer, Line>,
    welcomed: HashSet<Peer>,
    last: Peer,
    began: Instant,
    heard: Receiver<Heard>,
    say: SyncSender<Heard>,
}

impl Running {
    fn new(hub: Hub, listeners: Vec<TcpListener>) -> Running {
        let (say, heard) = sync_channel(1024);
        Running {
            hub,
            listeners,
            lines: HashMap::new(),
            welcomed: HashSet::new(),
            last: 0,
            began: Instant::now(),
            heard,
            say,
        }
    }

    fn run(mut self, stop: &AtomicBool) {
        while !stop.load(Ordering::Relaxed) {
            self.let_in();
            let now = self.began.elapsed();
            let wait = self.hub.due(now).saturating_sub(now);
            match self.heard.recv_timeout(wait) {
                Ok(h) => self.take(h),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            for _ in 0..256 {
                let Ok(h) = self.heard.try_recv() else { break };
                self.take(h);
            }
            self.hub.tick(self.began.elapsed());
            self.send();
            self.strangers();
        }
        self.hub.close();
        self.send();
        // (The writers send what they have, and hang up.)
    }

    fn take(&mut self, h: Heard) {
        let now = self.began.elapsed();
        match h {
            Heard::Bytes(peer, bytes) if self.lines.contains_key(&peer) => {
                self.hub.heard(peer, &bytes, now)
            }
            Heard::Bytes(..) => {}
            Heard::Gone(peer) => {
                self.lines.remove(&peer);
                self.welcomed.remove(&peer);
                self.hub.gone(peer, now);
            }
        }
        self.send();
    }

    fn send(&mut self) {
        let (out, closing) = self.hub.take();
        for (peer, down) in out {
            let Some(line) = self.lines.get(&peer) else {
                continue;
            };
            if matches!(down, crate::message::Down::Welcome { .. }) {
                self.welcomed.insert(peer);
            }
            if let Err(TrySendError::Full(_)) = line.to.try_send(down.bytes()) {
                // Its reader finds the end, and says so.
                let _ = line.stream.shutdown(Shutdown::Both);
            }
        }
        for peer in closing {
            // The writer ends when it has sent what it has.
            self.lines.remove(&peer);
            self.welcomed.remove(&peer);
        }
    }

    fn strangers(&mut self) {
        let now = self.began.elapsed();
        let welcomed = &self.welcomed;
        self.lines.retain(|peer, line| {
            welcomed.contains(peer) || now.saturating_sub(line.since) < STRANGER
        });
    }

    fn let_in(&mut self) {
        for n in 0..self.listeners.len() {
            while let Ok((stream, _)) = self.listeners[n].accept() {
                if self.lines.len() < MOST {
                    // (One that cannot be set up is let go of again.)
                    let _ = self.line(stream);
                }
            }
        }
    }

    fn line(&mut self, stream: TcpStream) -> io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(STUCK))?;
        self.last += 1;
        let peer = self.last;
        let (mut from, mut into) = (stream.try_clone()?, stream.try_clone()?);
        let say = self.say.clone();
        let (to, messages) = sync_channel::<Vec<u8>>(BACKLOG);
        thread::Builder::new()
            .name("from a player".into())
            .spawn(move || {
                while let Ok(b) = wire::receive(&mut from) {
                    if say.send(Heard::Bytes(peer, b)).is_err() {
                        return;
                    }
                }
                let _ = say.send(Heard::Gone(peer));
            })?;
        thread::Builder::new()
            .name("to a player".into())
            .spawn(move || {
                while let Ok(b) = messages.recv() {
                    if wire::send(&mut into, &b).is_err() {
                        break;
                    }
                }
                let _ = into.shutdown(Shutdown::Both);
            })?;
        let since = self.began.elapsed();
        self.lines.insert(peer, Line { to, stream, since });
        Ok(())
    }
}
