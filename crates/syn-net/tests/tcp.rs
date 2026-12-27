//! Hub and players over real sockets on this machine.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use syn_engine::network::{Company, Event, Sent, Turn};
use syn_engine::newgame::Recruit;
use syn_engine::orders::Order;
use syn_net::client::{Client, Status, Why};
use syn_net::hub::Offer;
use syn_net::message::{Copies, No, Played};
use syn_net::serve::Server;

fn offer() -> Offer {
    Offer {
        version: "1".into(),
        played: Played::default(),
        data: 1,
        mission: 90,
    }
}

fn copies(data: u64) -> Copies {
    Copies {
        syndicate: Some(data),
        revolt: None,
    }
}

fn company() -> Company {
    Company {
        roster: [Recruit::NOBODY; 18],
        money: 5,
    }
}

fn join(port: u16, name: &str, token: u64) -> Client {
    let to = format!("127.0.0.1:{port}");
    let mut c = Client::join(&to, "1", copies(1), name, token);
    // (Said before there is a connection, it goes with the welcome.)
    c.company(company());
    c
}

/// All looked after until it is so, or for ten seconds.
fn until(all: &mut [&mut Client], so: impl Fn(&[&mut Client]) -> bool) {
    let began = Instant::now();
    loop {
        all.iter_mut().for_each(|c| c.poll());
        if so(all) {
            return;
        }
        let states: Vec<_> = all.iter().map(|c| c.status.clone()).collect();
        assert!(began.elapsed() < Duration::from_secs(10), "{states:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn walk(a: u16) -> Sent {
    Sent {
        order: Order {
            code: 3,
            a,
            b: 0,
            c: 0,
        },
        purse: 0,
    }
}

fn turns(c: &Client) -> &[Turn] {
    c.game.as_ref().map_or(&[], |g| &g.turns)
}

#[test]
fn a_match_is_joined_played_and_left() {
    let server = Server::start_at(offer(), 0, false).unwrap();
    let mut host = join(server.port, "Ann", server.token);
    until(&mut [&mut host], |c| c[0].status == Status::In);
    let mut guest = join(server.port, "Ann", 0);
    until(&mut [&mut host, &mut guest], |c| {
        c[0].lobby.people.len() == 2 && c[1].status == Status::In
    });
    assert!(host.is_host() && !guest.is_host());
    assert_eq!(guest.me().unwrap().name, "Ann 2");
    host.mission(93);
    guest.ready(true);
    until(&mut [&mut host, &mut guest], |c| {
        c[0].lobby.people[1].ready && c[1].lobby.mission == 93
    });
    host.begin();
    until(&mut [&mut host, &mut guest], |c| {
        c.iter().all(|c| c.game.is_some())
    });
    assert_eq!(guest.game.as_ref().unwrap().begin.you, 1);
    host.played(0, 0);
    guest.played(0, 0);
    (0..5).for_each(|n| guest.order(walk(n)));
    let began = Instant::now();
    until(&mut [&mut host, &mut guest], |c| {
        c.iter().all(|c| turns(c).len() >= 20)
    });
    // 20 turns of 96 ms, the first of them at once. (A busy machine may take longer.)
    let took = began.elapsed().as_millis();
    assert!((1700..6000).contains(&took), "{took}");
    assert_eq!(turns(&host)[..20], turns(&guest)[..20]);
    let orders: Vec<_> = turns(&host).iter().flatten().collect();
    let want: Vec<_> = (0..5).map(|n| Event::Order(1, walk(n))).collect();
    assert_eq!(orders, want.iter().collect::<Vec<_>>());
    guest.leave();
    until(&mut [&mut host, &mut guest], |c| {
        turns(c[0]).iter().flatten().any(|e| *e == Event::Left(1))
    });
    host.leave();
    until(&mut [&mut host, &mut guest], |c| {
        c.iter().all(|c| !c.lobby.on)
    });
    // The hub closes.
    drop(server);
    until(&mut [&mut host, &mut guest], |c| {
        c.iter()
            .all(|c| c.status == Status::Out(Why::Refused(No::Closed)))
    });
}

#[test]
fn who_cannot_get_in_is_told() {
    // A port nobody listens at.
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let mut c = join(port, "x", 0);
    until(&mut [&mut c], |c| matches!(c[0].status, Status::Out(_)));
    assert_eq!(
        c.status,
        Status::Out(Why::NotReached(format!(
            "Nobody is hosting a game at 127.0.0.1:{port}."
        )))
    );
    let server = Server::start_at(offer(), 0, false).unwrap();
    let to = format!("127.0.0.1:{}", server.port);
    let mut c = Client::join(&to, "1", copies(2), "x", 0);
    until(&mut [&mut c], |c| matches!(c[0].status, Status::Out(_)));
    assert_eq!(c.status, Status::Out(Why::Refused(No::Data)));
    // Something else altogether on the line is told and hung up on; and
    // the hub goes on.
    let mut web = TcpStream::connect(&to).unwrap();
    web.write_all(b"\x05\0\0\0GET /").unwrap();
    let mut all = Vec::new();
    web.read_to_end(&mut all).unwrap();
    assert_eq!(all, [2, 0, 0, 0, 0, 5]);
    let mut c = join(server.port, "x", 0);
    until(&mut [&mut c], |c| c[0].status == Status::In);
}

/// A line to a port that can be cut and mended.
struct Middle {
    port: u16,
    cut: Arc<AtomicBool>,
}

fn middle(to: u16) -> Middle {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let cut = Arc::new(AtomicBool::new(false));
    let is_cut = cut.clone();
    std::thread::spawn(move || {
        for a in listener.incoming().flatten() {
            if is_cut.load(Ordering::Relaxed) {
                continue;
            }
            let b = TcpStream::connect(("127.0.0.1", to)).unwrap();
            for (mut from, mut into) in [
                (a.try_clone().unwrap(), b.try_clone().unwrap()),
                (b.try_clone().unwrap(), a.try_clone().unwrap()),
            ] {
                let is_cut = is_cut.clone();
                from.set_read_timeout(Some(Duration::from_millis(5)))
                    .unwrap();
                std::thread::spawn(move || {
                    let mut buf = [0; 4096];
                    while !is_cut.load(Ordering::Relaxed) {
                        match from.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => {
                                if into.write_all(&buf[..n]).is_err() {
                                    break;
                                }
                            }
                            Err(_) => {}
                        }
                    }
                    let _ = into.shutdown(std::net::Shutdown::Both);
                    let _ = from.shutdown(std::net::Shutdown::Both);
                });
            }
        }
    });
    Middle { port, cut }
}

#[test]
fn a_line_cut_and_mended_misses_nothing() {
    let server = Server::start_at(offer(), 0, false).unwrap();
    let line = middle(server.port);
    let mut host = join(server.port, "Ann", server.token);
    let mut guest = join(line.port, "Bob", 0);
    until(&mut [&mut host, &mut guest], |c| {
        c[0].lobby.people.len() == 2 && c[1].status == Status::In
    });
    host.begin();
    until(&mut [&mut host, &mut guest], |c| {
        c.iter().all(|c| c.game.is_some())
    });
    host.played(0, 0);
    guest.played(0, 0);
    until(&mut [&mut host, &mut guest], |c| turns(c[1]).len() > 3);
    line.cut.store(true, Ordering::Relaxed);
    until(&mut [&mut host, &mut guest], |c| {
        c[1].status == Status::Away
    });
    let had = turns(&guest).len();
    // The other plays on.
    host.order(walk(9));
    until(&mut [&mut host, &mut guest], |c| {
        turns(c[0]).len() > had + 10
    });
    line.cut.store(false, Ordering::Relaxed);
    until(&mut [&mut host, &mut guest], |c| {
        c[1].status == Status::In && turns(c[1]).len() >= turns(c[0]).len()
    });
    let n = turns(&host).len();
    assert_eq!(turns(&host), &turns(&guest)[..n]);
    assert!(turns(&guest)[had..].iter().flatten().count() == 1);
}
