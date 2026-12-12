mod cli;
mod probe;
mod tree;

use cli::Plan;
use std::{
    env, io,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use tree::Tree;

static CANCELLED: AtomicBool = AtomicBool::new(false);
const TICK: Duration = Duration::from_millis(20);

#[derive(Debug)]
struct Failure(i32, String);

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self(1, e.to_string())
    }
}

fn check(servers: &mut [Tree]) -> Result<(), Failure> {
    if CANCELLED.load(Ordering::Relaxed) {
        return Err(Failure(130, "interrupted".into()));
    }
    for (i, server) in servers.iter_mut().enumerate() {
        if let Some(status) = server.status()? {
            return Err(Failure(
                1,
                format!("service {} exited unexpectedly ({status})", i + 1),
            ));
        }
    }
    Ok(())
}

fn ready(servers: &mut [Tree], plan: &Plan) -> Result<(), Failure> {
    let index = servers.len();
    let start = Instant::now();
    let (tx, rx) = mpsc::channel();
    let targets = &plan.services[index - 1].targets;
    let mut pending = vec![Some("no response".to_string()); targets.len()];
    let (interval, expect) = (plan.interval, plan.expect);
    let agent = probe::agent();

    // Blocking network calls never hold up the process supervisor or its deadline.
    for (i, target) in targets.iter().cloned().enumerate() {
        let tx = tx.clone();
        let agent = agent.clone();
        thread::Builder::new().spawn(move || {
            loop {
                let error = target.check(&agent, expect).err();
                let done = error.is_none();
                if tx.send((i, error)).is_err() || done {
                    break;
                }
                thread::sleep(interval);
            }
        })?;
    }
    drop(tx);
    loop {
        check(servers)?;
        let left = plan.timeout.saturating_sub(start.elapsed());
        if left.is_zero() {
            let errors = pending
                .iter()
                .enumerate()
                .filter_map(|(i, e)| e.as_ref().map(|s| format!("#{} {s}", i + 1)))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(Failure(
                124,
                format!(
                    "service {index} timed out after {} ms ({errors})",
                    plan.timeout.as_millis()
                ),
            ));
        }
        match rx.recv_timeout(left.min(TICK)) {
            Ok((i, error)) => {
                pending[i] = error;
                if pending.iter().all(Option::is_none) {
                    eprintln!(
                        "[servetill] service {index} ready in {} ms",
                        start.elapsed().as_millis()
                    );
                    return check(servers);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => (),
            Err(_) => return Err(Failure(1, "readiness worker stopped".into())),
        }
    }
}

fn supervise(plan: &Plan, servers: &mut Vec<Tree>) -> Result<i32, Failure> {
    for (i, service) in plan.services.iter().enumerate() {
        if plan.guard {
            for target in &service.targets {
                target.guard().map_err(|e| Failure(1, e))?;
            }
        }
        check(servers)?;
        eprintln!(
            "[servetill] starting service {}/{}",
            i + 1,
            plan.services.len()
        );
        servers.push(Tree::start(&service.command, true)?);
        ready(servers, plan)?;
    }
    eprintln!("[servetill] running tests");
    let start = Instant::now();
    let mut test = Tree::start(&plan.test, false)?;
    loop {
        check(servers)?;
        if let Some(status) = test.status()? {
            eprintln!(
                "[servetill] tests finished in {} ms ({status})",
                start.elapsed().as_millis()
            );
            return Ok(status.code().unwrap_or(1));
        }
        if let Some(limit) = plan.test_timeout
            && start.elapsed() >= limit
        {
            return Err(Failure(
                124,
                format!("tests timed out after {} ms", limit.as_millis()),
            ));
        }
        thread::sleep(TICK);
    }
}

fn run() -> Result<i32, Failure> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--help" | "-h") | None => {
            println!("{}", cli::HELP);
            return Ok(if args.is_empty() { 2 } else { 0 });
        }
        Some("--version" | "-V") => {
            println!("servetill {}", env!("CARGO_PKG_VERSION"));
            return Ok(0);
        }
        _ => (),
    }
    let plan = cli::parse(args)
        .map_err(|e| Failure(2, format!("{e}\nRun servetill --help for usage.")))?;
    ctrlc::set_handler(|| CANCELLED.store(true, Ordering::Relaxed))
        .map_err(|e| Failure(1, e.to_string()))?;
    let mut servers = Vec::new();
    let result = supervise(&plan, &mut servers);
    if !servers.is_empty() {
        eprintln!("[servetill] stopping services");
    }
    while let Some(server) = servers.pop() {
        drop(server);
    }
    result
}

fn main() {
    let code = run().unwrap_or_else(|Failure(code, message)| {
        eprintln!("[servetill] {message}");
        code
    });
    std::process::exit(code);
}
