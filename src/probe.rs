use std::{
    net::{IpAddr, TcpStream, ToSocketAddrs},
    time::Duration,
};
use ureq::http::{Uri, uri::Authority};

#[derive(Debug, Clone)]
pub enum Target {
    Http(Uri, Verb),
    Tcp(Authority),
}

#[derive(Debug, Clone, Copy)]
pub enum Verb {
    Head,
    Get,
    Options,
}

fn port(s: &str) -> Result<u16, String> {
    s.parse::<u16>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or("port must be between 1 and 65535".into())
}

fn validate(a: &Authority) -> Result<(), String> {
    if a.host().is_empty() || a.as_str().contains('@') {
        return Err("expected a host without credentials".into());
    }
    if let Some(rest) = a.as_str().strip_prefix(a.host()).filter(|s| !s.is_empty()) {
        port(rest.strip_prefix(':').ok_or("invalid host")?)?;
    }
    Ok(())
}

impl Target {
    pub fn list(s: &str) -> Result<Vec<Self>, String> {
        s.split('|').map(|v| Self::parse(v.trim())).collect()
    }

    fn parse(s: &str) -> Result<Self, String> {
        if let Some(raw) = s.strip_prefix("tcp:") {
            let a: Authority = raw
                .strip_prefix("//")
                .unwrap_or(raw)
                .parse()
                .map_err(|_| "expected tcp:host:port")?;
            validate(&a)?;
            a.port_u16().ok_or("missing TCP port")?;
            return Ok(Self::Tcp(a));
        }

        let (url, verb) = if let Some((prefix, rest)) = s.split_once("://") {
            let (scheme, verb) = prefix.split_once('-').unwrap_or((prefix, "head"));
            if !matches!(scheme, "http" | "https") {
                return Err("unsupported scheme".into());
            }
            let method = match verb {
                "head" => Verb::Head,
                "get" => Verb::Get,
                "options" => Verb::Options,
                _ => return Err("expected HEAD, GET or OPTIONS".into()),
            };
            (format!("{scheme}://{rest}"), method)
        } else if s.starts_with("localhost:")
            || s.starts_with("127.0.0.1:")
            || s.starts_with("[::1]:")
        {
            (format!("http://{s}"), Verb::Head)
        } else {
            let raw = s.strip_prefix(':').unwrap_or(s);
            let first = raw.split(['/', '?']).next().unwrap_or("");
            port(first)?;
            (format!("http://127.0.0.1:{raw}"), Verb::Head)
        };
        let uri: Uri = url.parse().map_err(|_| "invalid HTTP URL")?;
        validate(uri.authority().ok_or("missing HTTP host")?)?;
        Ok(Self::Http(uri, verb))
    }

    fn address(&self) -> (&str, u16) {
        let (a, default) = match self {
            Self::Tcp(a) => (a, 0),
            Self::Http(u, _) => (
                u.authority().unwrap(),
                if u.scheme_str() == Some("https") {
                    443
                } else {
                    80
                },
            ),
        };
        (
            a.host().trim_matches(['[', ']']),
            a.port_u16().unwrap_or(default),
        )
    }

    pub fn guard(&self) -> Result<(), String> {
        let (host, port) = self.address();
        if !host.eq_ignore_ascii_case("localhost")
            && !host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
        {
            return Err("--guard requires loopback targets".into());
        }
        let addresses = (host, port).to_socket_addrs().map_err(|e| e.to_string())?;
        for addr in addresses {
            if TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_ok() {
                return Err(format!(
                    "port {port} already in use, refusing to run against an existing service"
                ));
            }
        }
        Ok(())
    }

    pub fn check(&self, agent: &ureq::Agent, expect: u16) -> Result<(), String> {
        match self {
            Self::Tcp(_) => {
                let mut last = "no matching address".to_owned();
                for addr in self
                    .address()
                    .to_socket_addrs()
                    .map_err(|e| e.to_string())?
                {
                    match TcpStream::connect_timeout(&addr, Duration::from_millis(500)) {
                        Ok(_) => return Ok(()),
                        Err(e) => last = e.to_string(),
                    }
                }
                Err(last)
            }
            Self::Http(uri, verb) => {
                let request = match verb {
                    Verb::Head => agent.head(uri.clone()),
                    Verb::Get => agent.get(uri.clone()),
                    Verb::Options => agent.options(uri.clone()),
                };
                let res = request
                    .header("Accept", "*/*")
                    .call()
                    .map_err(|e| match e {
                        ureq::Error::Io(io) => io.to_string(),
                        ureq::Error::Timeout(_) => "request timed out".to_owned(),
                        _ => "request failed (check host, protocol and TLS certificate)".to_owned(),
                    })?;
                let status = res.status().as_u16();
                if status == expect {
                    Ok(())
                } else {
                    Err(format!("HTTP {status}, expected {expect}"))
                }
            }
        }
    }
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .new_agent()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalize() {
        for s in [
            "80",
            ":80",
            "80/path",
            "http-get://127.0.0.1/a",
            "tcp://127.0.0.1:80",
        ] {
            assert_eq!(Target::parse(s).unwrap().address(), ("127.0.0.1", 80));
        }
        assert_eq!(
            Target::parse("https://[::1]").unwrap().address(),
            ("::1", 443)
        );
        assert_eq!(
            Target::parse("tcp:[::1]:3333").unwrap().address(),
            ("::1", 3333)
        );
    }
    #[test]
    fn invalid() {
        for s in [
            "0",
            "80xyz",
            ":",
            "80|",
            "tcp:localhost",
            "https://x:65536",
            "http://x:0",
            "file://host",
            "http://user@x",
            "http://x:no",
        ] {
            assert!(Target::list(s).is_err(), "{s}");
        }
    }
}
