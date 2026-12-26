//! The way in from outside. A router at home lets nobody in from the internet
//! who was not asked for; most can be told, by the machine itself (UPnP), to
//! pass what comes to a port on to it. That is asked here, in a thread of its own, for as
//! long as the hub is there; without it the port has to be opened by hand.

use igd_next::{search_gateway, PortMappingProtocol, SearchOptions};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// How long the router is asked to keep it open, should this program not be
/// able to say when it is done; asked again after half of it.
const LEASE: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Door {
    /// The router is being asked.
    Asking,
    /// Open: others reach the hub here.
    Open(SocketAddr),
    /// Open, but the router's own address is not one of the internet's: the provider
    /// has many customers behind one, or there is another router before it.
    Behind(IpAddr),
    /// There is no router that can be asked, or it says no.
    Shut,
}

pub struct Doorman {
    door: Arc<Mutex<Door>>,
    done: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

/// Can it be reached from anywhere?
pub fn public(a: IpAddr) -> bool {
    match a {
        IpAddr::V4(a) => {
            let [x, y, ..] = a.octets();
            // (100.64/10: a provider's own.)
            let shared = x == 100 && (64..128).contains(&y);
            !(a.is_private()
                || a.is_loopback()
                || a.is_link_local()
                || a.is_unspecified()
                || a.is_documentation()
                || shared)
        }
        IpAddr::V6(a) => a.segments()[0] & 0xE000 == 0x2000,
    }
}

impl Doorman {
    pub fn ask(port: u16) -> Doorman {
        Doorman::ask_with(port, SearchOptions::default())
    }

    pub fn ask_with(port: u16, options: SearchOptions) -> Doorman {
        let door = Arc::new(Mutex::new(Door::Asking));
        let (done, over) = channel();
        let said = door.clone();
        let say = move |d: Door| {
            if let Ok(mut door) = said.lock() {
                *door = d;
            }
        };
        let run = move || {
            let Ok(gateway) = search_gateway(options) else {
                return say(Door::Shut);
            };
            // This machine as the router knows it.
            let here = UdpSocket::bind("0.0.0.0:0").and_then(|s| {
                s.connect(gateway.addr)?;
                s.local_addr()
            });
            let Ok(here) = here else {
                return say(Door::Shut);
            };
            let (tcp, to) = (PortMappingProtocol::TCP, SocketAddr::new(here.ip(), port));
            let open = |lease| gateway.add_port(tcp, port, to, lease, "Open Syndicate");
            loop {
                // (Some routers know only leases without an end.)
                let lease = LEASE.as_secs() as u32;
                if open(lease).or_else(|_| open(0)).is_err() {
                    return say(Door::Shut);
                }
                say(match gateway.get_external_ip() {
                    Ok(ip) if public(ip) => Door::Open(SocketAddr::new(ip, port)),
                    Ok(ip) => Door::Behind(ip),
                    Err(_) => Door::Shut,
                });
                match over.recv_timeout(LEASE / 2) {
                    Err(RecvTimeoutError::Timeout) => {}
                    _ => break,
                }
            }
            let _ = gateway.remove_port(tcp, port);
        };
        let thread = thread::Builder::new().name("door".into()).spawn(run).ok();
        if thread.is_none() {
            if let Ok(mut d) = door.lock() {
                *d = Door::Shut;
            }
        }
        Doorman {
            door,
            done: Some(done),
            thread,
        }
    }

    pub fn door(&self) -> Door {
        self.door.lock().map_or(Door::Shut, |d| d.clone())
    }
}

impl Drop for Doorman {
    fn drop(&mut self) {
        // (While it still asks there is nothing to close, and no need to wait.)
        let asking = self.door() == Door::Asking;
        self.done = None;
        if let Some(t) = self.thread.take().filter(|_| !asking) {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Instant;

    #[test]
    fn addresses_of_the_internet_are_told_from_others() {
        for a in ["8.8.8.8", "100.128.0.1", "2001:4860::1"] {
            assert!(public(a.parse().unwrap()), "{a}");
        }
        for a in [
            "192.168.1.1",
            "10.0.0.1",
            "100.64.0.9",
            "0.0.0.0",
            "fe80::1",
        ] {
            assert!(!public(a.parse().unwrap()), "{a}");
        }
    }

    /// A router that lets itself be told, as far as is asked of it: every
    /// action it is given is noted.
    fn router(outside: &'static str) -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
        let http = TcpListener::bind("127.0.0.1:0").unwrap();
        let web = http.local_addr().unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = udp.local_addr().unwrap();
        thread::spawn(move || {
            let mut b = [0; 2048];
            while let Ok((_, from)) = udp.recv_from(&mut b) {
                let answer = format!(
                    "HTTP/1.1 200 OK\r\nST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\nLOCATION: http://{web}/root.xml\r\n\r\n"
                );
                udp.send_to(answer.as_bytes(), from).unwrap();
            }
        });
        let asked = Arc::new(Mutex::new(Vec::new()));
        let note = asked.clone();
        thread::spawn(move || {
            for s in http.incoming() {
                let mut s = s.unwrap();
                s.set_read_timeout(Some(Duration::from_millis(100)))
                    .unwrap();
                let (mut all, mut b) = (Vec::new(), [0; 4096]);
                while let Ok(n) = s.read(&mut b) {
                    all.extend(&b[..n]);
                    let text = String::from_utf8_lossy(&all);
                    let got = text.starts_with("GET") && text.ends_with("\r\n\r\n");
                    if n == 0 || text.contains("</s:Envelope>") || got {
                        break;
                    }
                }
                let text = String::from_utf8_lossy(&all).to_string();
                let service = "urn:schemas-upnp-org:service:WANIPConnection:1";
                let body = if text.starts_with("GET /root.xml") {
                    format!("<?xml version=\"1.0\"?><root xmlns=\"urn:schemas-upnp-org:device-1-0\"><device><deviceType>urn:schemas-upnp-org:device:InternetGatewayDevice:1</deviceType><deviceList><device><deviceType>urn:schemas-upnp-org:device:WANDevice:1</deviceType><deviceList><device><deviceType>urn:schemas-upnp-org:device:WANConnectionDevice:1</deviceType><serviceList><service><serviceType>{service}</serviceType><controlURL>/ctl</controlURL><SCPDURL>/scpd.xml</SCPDURL></service></serviceList></device></deviceList></device></deviceList></device></root>")
                } else if text.starts_with("GET") {
                    let args = [
                        "NewRemoteHost",
                        "NewExternalPort",
                        "NewProtocol",
                        "NewInternalPort",
                        "NewInternalClient",
                        "NewEnabled",
                        "NewPortMappingDescription",
                        "NewLeaseDuration",
                    ];
                    let args: String = args.iter().map(|a| format!("<argument><name>{a}</name><direction>in</direction><relatedStateVariable>x</relatedStateVariable></argument>")).collect();
                    let actions = [
                        "AddPortMapping",
                        "DeletePortMapping",
                        "GetExternalIPAddress",
                    ];
                    let actions: String = actions.iter().map(|n| format!("<action><name>{n}</name><argumentList>{args}</argumentList></action>")).collect();
                    format!("<?xml version=\"1.0\"?><scpd xmlns=\"urn:schemas-upnp-org:service-1-0\"><actionList>{actions}</actionList></scpd>")
                } else {
                    let names = [
                        "AddPortMapping",
                        "GetExternalIPAddress",
                        "DeletePortMapping",
                    ];
                    let name = names.into_iter().find(|n| text.contains(n)).unwrap();
                    note.lock().unwrap().push(text.clone());
                    format!("<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><u:{name}Response xmlns:u=\"{service}\"><NewExternalIPAddress>{outside}</NewExternalIPAddress></u:{name}Response></s:Body></s:Envelope>")
                };
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (at, asked)
    }

    fn asked(outside: &'static str) -> (Door, Vec<String>) {
        let (at, asked) = router(outside);
        let mut options = SearchOptions::default();
        options.bind_addr = "127.0.0.1:0".parse().unwrap();
        options.broadcast_address = at;
        // (An address no real one would have.)
        options.allowed_gateway_ips = vec![at.ip()];
        let man = Doorman::ask_with(19930, options);
        let began = Instant::now();
        while man.door() == Door::Asking && began.elapsed() < Duration::from_secs(15) {
            thread::sleep(Duration::from_millis(5));
        }
        let door = man.door();
        drop(man);
        let all = asked.lock().unwrap().clone();
        (door, all)
    }

    #[test]
    fn a_router_opens_the_port_and_closes_it_again() {
        let (door, all) = asked("8.8.4.4");
        assert_eq!(door, Door::Open("8.8.4.4:19930".parse().unwrap()));
        let what = |n: usize, s: &str| assert!(all[n].contains(s), "{s}: {}", all[n]);
        what(0, "AddPortMapping");
        what(0, "<NewInternalPort>19930<");
        what(0, "<NewInternalClient>127.0.0.1<");
        what(0, "<NewProtocol>TCP<");
        what(1, "GetExternalIPAddress");
        what(2, "DeletePortMapping");
        assert_eq!(all.len(), 3);
        // One behind another.
        let (door, _) = asked("100.70.1.2");
        assert_eq!(door, Door::Behind("100.70.1.2".parse().unwrap()));
    }
}
