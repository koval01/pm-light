//! What the long run costs the person at the window, measured beside it while it goes on:
//!
//! - how long the window keeps them waiting: a thread of its own asks the window's thread for an answer a few times a
//!   second, and the wait is what a click or a key would have waited;
//! - the memory between the minutes, as it is, with nothing given back first: a peak of a few seconds;
//! - the processor's time, of the app and of the web engine's processes, those that have ended since included.
//!
//! Numbers and the names of the run's own actions only.

use crate::memory;
use parking_lot::Mutex;
use std::{
    collections::{BTreeMap, HashMap},
    fmt::Write as _,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

const ASK_EVERY: Duration = Duration::from_millis(200);
/// Reading the memory walks the list of processes, which is not free itself.
const WEIGH_EVERY: u32 = 15;
/// A wait a person notices, one that reads as a hang, and one after which they think the app has died.
const NOTICED: u32 = 100;
const HANGS: u32 = 500;
const DEAD: u32 = 2000;

#[derive(Default)]
struct Readings {
    /// The action taken last, which is what the window's thread is busy with.
    doing: &'static str,
    waits: Vec<u32>,
    longest: BTreeMap<&'static str, u32>,
    /// The highest of this minute, of each minute before, and of all with what was being done.
    peak: u64,
    peaks: Vec<u64>,
    /// The pages of files beside it, each minute, where the system tells them apart.
    of_files: Vec<u64>,
    highest: (u64, &'static str),
    /// The processor's time of each process seen, in milliseconds: one that ended keeps what it had.
    spent: HashMap<u32, u64>,
    spent_by_minute: Vec<u64>,
}

impl Readings {
    fn waited(&mut self, wait: Duration) {
        let wait = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
        self.waits.push(wait);
        let longest = self.longest.entry(self.doing).or_default();
        *longest = wait.max(*longest);
    }

    fn weighed(&mut self, megabytes: u64) {
        self.peak = self.peak.max(megabytes);
        if megabytes > self.highest.0 {
            self.highest = (megabytes, self.doing);
        }
    }

    fn minute(&mut self) {
        self.peaks.push(std::mem::take(&mut self.peak));
        self.of_files.extend(memory::file_megabytes());
        let before: u64 = self.spent_by_minute.iter().sum();
        self.spent_by_minute.push(self.total().saturating_sub(before));
    }

    fn total(&self) -> u64 {
        self.spent.values().sum()
    }

    fn over(&self, limit: u32) -> usize {
        self.waits.iter().filter(|wait| **wait > limit).count()
    }

    /// The wait that `share` of a hundred stayed within.
    fn within(&self, share: usize) -> u32 {
        let mut waits = self.waits.clone();
        waits.sort_unstable();
        let last = waits.len().saturating_sub(1);
        waits.get(last * share / 100).copied().unwrap_or(0)
    }

    fn report(&self) -> String {
        let mut text = String::new();
        let _ = writeln!(
            text,
            "waits asked={}\nwaits half ms={}\nwaits most ms={}\nwaits longest ms={}\nwaits over {NOTICED} ms={}\n\
             waits over {HANGS} ms={}\nwaits over {DEAD} ms={}",
            self.waits.len(),
            self.within(50),
            self.within(99),
            self.waits.iter().max().copied().unwrap_or(0),
            self.over(NOTICED),
            self.over(HANGS),
            self.over(DEAD)
        );
        for (action, wait) in &self.longest {
            let _ = writeln!(text, "longest wait {action}={wait}");
        }
        let joined = |figures: &[u64]| figures.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        let _ = writeln!(text, "peak memory MB={}", joined(&self.peaks));
        let _ = writeln!(text, "highest memory {}={}", self.highest.1, self.highest.0);
        if !self.of_files.is_empty() {
            let _ = writeln!(text, "pages of files MB={}", joined(&self.of_files));
        }
        let _ = writeln!(text, "processor ms={}", joined(&self.spent_by_minute));
        text
    }
}

pub struct Watch {
    readings: Arc<Mutex<Readings>>,
    ended: Arc<AtomicBool>,
}

impl Watch {
    pub fn start() -> Self {
        let (readings, ended) = (Arc::new(Mutex::new(Readings::default())), Arc::new(AtomicBool::new(false)));
        let (theirs, over) = (readings.clone(), ended.clone());
        let started = thread::Builder::new().name("long run".to_string()).spawn(move || {
            crate::guard::contain("the watch of the long run", || watch(&theirs, &over));
        });
        if started.is_err() {
            log::error!("the long run is not watched: no thread");
        }
        Self { readings, ended }
    }

    pub fn doing(&self, action: &'static str) {
        self.readings.lock().doing = action;
    }

    pub fn minute(&self) {
        self.readings.lock().minute();
    }

    /// Ends the watch, which keeps the processor awake itself, and gives what it read.
    pub fn end(&self) -> String {
        self.ended.store(true, Ordering::Relaxed);
        self.readings.lock().report()
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.ended.store(true, Ordering::Relaxed);
    }
}

fn watch(readings: &Arc<Mutex<Readings>>, ended: &AtomicBool) {
    let mut clock = Clock::default();
    let answered = Arc::new(AtomicBool::new(true));
    for turn in 0_u32.. {
        if ended.load(Ordering::Relaxed) {
            return;
        }
        // One question at a time: those asked during a long wait would all count it again.
        if answered.swap(false, Ordering::Relaxed) {
            let (asked, readings, answer) = (Instant::now(), readings.clone(), answered.clone());
            let sent = slint::invoke_from_event_loop(move || {
                readings.lock().waited(asked.elapsed());
                answer.store(true, Ordering::Relaxed);
            });
            if sent.is_err() {
                return;
            }
        }
        if turn.is_multiple_of(WEIGH_EVERY) {
            let memory = memory::parts_now();
            let spent = clock.read();
            let mut readings = readings.lock();
            if let Some(parts) = memory {
                readings.weighed(parts.megabytes);
            }
            readings.spent.extend(spent);
        }
        thread::sleep(ASK_EVERY);
    }
}

/// Reads the processor's time of the app and the web engine's processes.
#[derive(Default)]
pub struct Clock {
    system: System,
}

impl Clock {
    /// Each process and its milliseconds so far.
    pub fn read(&mut self) -> Vec<(u32, u64)> {
        let pids: Vec<Pid> = memory::counted_processes().into_iter().map(Pid::from_u32).collect();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&pids),
            true,
            ProcessRefreshKind::nothing().with_cpu(),
        );
        pids.iter()
            .filter_map(|pid| self.system.process(*pid).map(|process| (pid.as_u32(), process.accumulated_cpu_time())))
            .collect()
    }
}

/// How much of the processor's time passed between two readings. A process that ended between them took its share
/// along, and one that began counts whole.
pub fn spent_between(before: &[(u32, u64)], after: &[(u32, u64)]) -> u64 {
    let was = |pid: u32| before.iter().find(|(known, _)| *known == pid).map_or(0, |(_, spent)| *spent);
    after.iter().map(|(pid, spent)| spent.saturating_sub(was(*pid))).sum()
}

#[cfg(test)]
mod tests;
