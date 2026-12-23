//! Memory and CPU of the launcher and of the running game. Polled only while the page is open.

use serde::Serialize;
use std::collections::HashSet;
use std::sync::Mutex;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// One started instance. `pid` is None while its files are still being prepared.
#[derive(Default, Clone)]
pub struct Game {
    pub pid: Option<u32>,
    pub stop: Arc<AtomicBool>,
}

/// Instance id -> its game. Several can run at the same time.
#[derive(Default)]
pub struct GameState(pub Mutex<HashMap<String, Game>>);

pub struct PerfState(pub Mutex<System>);

impl PerfState {
    pub fn new() -> Self {
        PerfState(Mutex::new(System::new()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Perf {
    pub launcher_mb: u64,
    pub games: Vec<GamePerf>,
    pub total_mb: u64,
}

#[derive(Serialize)]
pub struct GamePerf {
    pub id: String,
    pub mb: u64,
    pub cpu: f32,
    pub secs: u64,
}

const MB: u64 = 1024 * 1024;

pub fn sample(sys: &mut System, games: &[(String, u32)]) -> Perf {
    // Only what is shown: no command lines, disks or users.
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::new().with_memory().with_cpu(),
    );
    sys.refresh_memory();
    let procs = sys.processes();

    // The launcher is its own process plus the web view processes it started.
    let me = Pid::from_u32(std::process::id());
    let mut family: HashSet<Pid> = HashSet::new();
    family.insert(me);
    loop {
        let before = family.len();
        for (pid, p) in procs {
            if let Some(parent) = p.parent() {
                if family.contains(&parent) {
                    family.insert(*pid);
                }
            }
        }
        if family.len() == before {
            break;
        }
    }
    for (_, pid) in games {
        family.remove(&Pid::from_u32(*pid));
    }
    let launcher_bytes: u64 = family.iter().filter_map(|pid| procs.get(pid)).map(|p| p.memory()).sum();

    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    Perf {
        launcher_mb: launcher_bytes / MB,
        games: games
            .iter()
            .filter_map(|(id, pid)| {
                procs.get(&Pid::from_u32(*pid)).map(|p| GamePerf {
                    id: id.clone(),
                    mb: p.memory() / MB,
                    cpu: p.cpu_usage() / cores,
                    secs: p.run_time(),
                })
            })
            .collect(),
        total_mb: sys.total_memory() / MB,
    }
}
