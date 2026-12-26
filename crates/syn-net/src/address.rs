//! Where a game is: what somebody types for it, and what this machine is
//! called by others.

use crate::PORT;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs, UdpSocket};

/// `203.0.113.7`, `203.0.113.7:19930`, `my.house.example`, `2001:db8::1` or
/// `[2001:db8::1]:19930`: the name or number and the port.
pub fn split(typed: &str) -> Option<(String, u16)> {
    let t = typed.trim();
    if let Some(rest) = t.strip_prefix('[') {
        let (host, port) = rest.split_once(']')?;
        let port = match port {
            "" => PORT,
            p => p.strip_prefix(':')?.parse().ok()?,
        };
        return Some((host.to_string(), port)).filter(|h| !h.0.is_empty());
    }
    // More than one colon: an address of IPv6 by itself.
    let (host, port) = match t.matches(':').count() {
        1 => {
            let (host, port) = t.split_once(':')?;
            (host, port.parse().ok()?)
        }
        _ => (t, PORT),
    };
    let fine = !host.is_empty() && !host.contains(char::is_whitespace);
    fine.then(|| (host.to_string(), port))
}

pub fn find(typed: &str) -> Result<Vec<SocketAddr>, String> {
    let (host, port) = split(typed).ok_or("That is not an address.")?;
    let found = (host.as_str(), port).to_socket_addrs();
    let found: Vec<_> = found
        .map_err(|_| format!("There is no address for {host}."))?
        .collect();
    match found.is_empty() {
        true => Err(format!("There is no address for {host}.")),
        false => Ok(found),
    }
}

/// The addresses of this machine that others may reach it by: on its own
/// network, and over IPv6 perhaps from anywhere. Nothing is sent to find them:
/// the system is only asked which it would send from.
pub fn own() -> Vec<IpAddr> {
    let from = |bind: &str, to: &str| {
        let s = UdpSocket::bind(bind).ok()?;
        s.connect(to).ok()?;
        s.local_addr().ok().map(|a| a.ip())
    };
    // (Addresses kept for examples: nobody's.)
    [
        from("0.0.0.0:0", "192.0.2.1:9"),
        from("[::]:0", "[2001:db8::1]:9"),
    ]
    .into_iter()
    .flatten()
    .filter(|a| !a.is_loopback() && !a.is_unspecified())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_read_however_they_are_typed() {
        let is = |t: &str, host: &str, port: u16| {
            assert_eq!(split(t), Some((host.to_string(), port)), "{t}");
        };
        is(" 203.0.113.7 ", "203.0.113.7", PORT);
        is("203.0.113.7:4000", "203.0.113.7", 4000);
        is("house.example", "house.example", PORT);
        is("2001:db8::1", "2001:db8::1", PORT);
        is("[2001:db8::1]", "2001:db8::1", PORT);
        is("[2001:db8::1]:4000", "2001:db8::1", 4000);
        for t in ["", "  ", "a b", "x:port", "x:70000", "[::1", "[::1]9", "[]"] {
            assert_eq!(split(t), None, "{t}");
        }
        assert_eq!(find("127.0.0.1:7").unwrap().len(), 1);
    }
}
