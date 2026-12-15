use std::net::SocketAddr;

/// `steam://connect/ip:port[/password]`.
pub fn steam_url(addr: SocketAddr, password: Option<&str>) -> String {
    match password.filter(|p| !p.is_empty()) {
        Some(p) => format!("steam://connect/{addr}/{}", percent_encode(p)),
        None => format!("steam://connect/{addr}"),
    }
}

/// Command for the in-game console, used as fallback.
pub fn console_command(addr: SocketAddr, password: Option<&str>) -> String {
    match password.filter(|p| !p.is_empty()) {
        Some(p) => format!("connect {addr}; password \"{p}\""),
        None => format!("connect {addr}"),
    }
}

/// Ask the OS to open the steam:// link (Steam then starts CS2 and joins).
pub fn open(addr: SocketAddr, password: Option<&str>) -> std::io::Result<()> {
    open::that_detached(steam_url(addr, password))
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        let a: SocketAddr = "1.2.3.4:27015".parse().unwrap();
        assert_eq!(steam_url(a, None), "steam://connect/1.2.3.4:27015");
        assert_eq!(steam_url(a, Some("")), "steam://connect/1.2.3.4:27015");
        assert_eq!(
            steam_url(a, Some("a b/c")),
            "steam://connect/1.2.3.4:27015/a%20b%2Fc"
        );
        assert_eq!(
            console_command(a, Some("pw")),
            "connect 1.2.3.4:27015; password \"pw\""
        );
    }
}
