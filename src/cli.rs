use crate::probe::Target;
use std::{env, fs, time::Duration};

pub const HELP: &str = "\
servetill — keep servers alive just long enough to run tests

Usage:
  servetill [OPTIONS] [START] TARGET [TEST]
  servetill [OPTIONS] START TARGET [START TARGET ...] TEST

Examples:
  servetill dev 5173 test:e2e
  servetill \"python -m http.server 8000\" 8000 \"python -m unittest\"
  servetill api \"3000|http-get://localhost:3000/health\" web 5173 e2e

Commands are shell strings or package.json script names (defaults: npm start, npm test).
Targets: port, :port, http[s]:// (HEAD), http[s]-get://, tcp:host:port.
Separate checks with | and quote the whole argument.

Options:
  --timeout MS        Readiness deadline per service (WAIT_ON_TIMEOUT, 300000)
  --interval MS       Pause between retries (WAIT_ON_INTERVAL, 250)
  --test-timeout MS   Deadline for tests (default: unlimited)
  --expect CODE       Required HTTP status (default: 200, alias: --expected)
  --guard             Reject already listening loopback ports before startup
  --no-scripts        Skip package.json script resolution
  -h, --help          Show this help
  -V, --version       Print the version";

pub struct Service {
    pub command: String,
    pub targets: Vec<Target>,
}

pub struct Plan {
    pub services: Vec<Service>,
    pub test: String,
    pub timeout: Duration,
    pub interval: Duration,
    pub test_timeout: Option<Duration>,
    pub expect: u16,
    pub guard: bool,
}

fn ms(value: &str, key: &str) -> Result<Duration, String> {
    value
        .parse::<u64>()
        .ok()
        .filter(|n| *n > 0)
        .map(Duration::from_millis)
        .ok_or_else(|| format!("{key} needs a positive number of milliseconds"))
}

fn duration(flag: Option<Duration>, key: &str, default: u64) -> Result<Duration, String> {
    if let Some(d) = flag {
        return Ok(d);
    }
    match env::var(key) {
        Ok(v) => ms(&v, key),
        Err(_) => Ok(Duration::from_millis(default)),
    }
}

fn scripts(enabled: bool) -> Result<serde_json::Value, String> {
    if enabled {
        match fs::read_to_string("package.json") {
            Ok(data) => {
                return serde_json::from_str(data.trim_start_matches('\u{feff}'))
                    .map_err(|e| format!("package.json: {e} (or pass --no-scripts)"));
            }
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("package.json: {e}"));
            }
            _ => (),
        }
    }
    Ok(serde_json::Value::Null)
}

fn command(name: &str, package: &serde_json::Value) -> Result<String, String> {
    if name.trim().is_empty() {
        return Err("empty command".into());
    }
    if package["scripts"][name].is_string() {
        if name.starts_with('-')
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._:-/".contains(&c))
        {
            return Err("unusual npm script name, pass an explicit, quoted npm command".into());
        }
        return Ok(format!("npm run {name}"));
    }
    Ok(name.to_owned())
}

pub fn parse(args: Vec<String>) -> Result<Plan, String> {
    let mut pos = Vec::new();
    let mut args = args.iter().map(String::as_str);
    let (mut timeout, mut interval, mut test_timeout) = (None, None, None);
    let (mut expect, mut guard, mut use_scripts) = (200, false, true);
    while let Some(arg) = args.next() {
        let (key, inline) = arg
            .split_once('=')
            .map_or((arg, None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .or_else(|| args.next())
                .ok_or_else(|| format!("missing value for {key}"))
        };
        match key {
            "--" if inline.is_none() => {
                pos.extend(args);
                break;
            }
            "--timeout" => timeout = Some(ms(value()?, key)?),
            "--interval" => interval = Some(ms(value()?, key)?),
            "--test-timeout" => test_timeout = Some(ms(value()?, key)?),
            "--expect" | "--expected" => {
                expect = value()?
                    .parse()
                    .ok()
                    .filter(|v| (100..=599).contains(v))
                    .ok_or("expected an HTTP status between 100 and 599")?
            }
            "--guard" if inline.is_none() => guard = true,
            "--no-scripts" if inline.is_none() => use_scripts = false,
            _ if arg.starts_with('-') => return Err(format!("unknown option {key}")),
            _ => pos.push(arg),
        }
    }

    match pos.len() {
        1 => {
            pos.insert(0, "npm start");
            pos.push("npm test");
        }
        2 if Target::list(pos[0]).is_ok() => {
            pos.insert(0, "npm start");
        }
        2 => pos.push("npm test"),
        n if n >= 3 && n % 2 == 1 => (),
        _ => return Err("expected [START] TARGET [TEST] or START TARGET ... TEST".into()),
    }
    let package = scripts(use_scripts)?;
    let test = command(pos.pop().unwrap(), &package)?;
    let mut services = Vec::new();
    for &[start, target] in pos.as_chunks::<2>().0 {
        services.push(Service {
            command: command(start, &package)?,
            targets: Target::list(target)?,
        });
    }
    Ok(Plan {
        services,
        test,
        expect,
        guard,
        test_timeout,
        timeout: duration(timeout, "WAIT_ON_TIMEOUT", 300_000)?,
        interval: duration(interval, "WAIT_ON_INTERVAL", 250)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan(s: &str) -> Result<Plan, String> {
        parse(s.split_whitespace().map(str::to_owned).collect())
    }

    #[test]
    fn shorthand() {
        let p = plan("3000").unwrap();
        assert_eq!(
            (&*p.services[0].command, &*p.test),
            ("npm start", "npm test")
        );
        assert_eq!(plan(":3010 e2e").unwrap().test, "e2e");
        assert_eq!(plan("serve 80").unwrap().services[0].command, "serve");
    }
    #[test]
    fn multi() {
        let p = plan("api 8080|8081 web :3000 e2e --expected=403").unwrap();
        assert_eq!(
            (p.services.len(), p.services[0].targets.len(), p.expect),
            (2, 2, 403)
        );
    }
    #[test]
    fn bad_options() {
        for s in [
            "",
            "dev 0",
            "dev 90 foo 80",
            "--timeout 0 80",
            "--expect 601 80",
            "--bogus 80",
            "80 --interval",
        ] {
            assert!(plan(s).is_err(), "{s}");
        }
    }
    #[test]
    fn npm_names() {
        let pkg = serde_json::json!({"scripts":{"test:e2e":"foo","x && y":"foo"}});
        assert_eq!(command("test:e2e", &pkg).unwrap(), "npm run test:e2e");
        assert_eq!(command("cargo test", &pkg).unwrap(), "cargo test");
        assert!(command("x && y", &pkg).is_err());
    }
}
