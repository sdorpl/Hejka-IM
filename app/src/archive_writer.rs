//! Kolejka zapisu archiwum: jeden wątek wykonuje zapisy po kolei, więc ani zdarzenia sieci, ani okna
//! nie czekają na dysk. Gdy kolejka się opróżni (a przy ciągłym napływie – co [`SYNC_EVERY`]),
//! dopisane wiadomości są utrwalane jednym `fsync`.
//!
//! Odczyt archiwum najpierw czeka na wcześniej zlecone zapisy ([`Writer::wait`]), więc zawsze widzi
//! wysłaną przed chwilą wiadomość.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

/// Najwięcej zleceń w kolejce; dalsze czekają (synchronizacja z serwerem szybsza niż dysk).
const MAX_QUEUE: usize = 1000;
/// Najdłuższy czas bez utrwalenia przy ciągłym zapisie.
const SYNC_EVERY: Duration = Duration::from_secs(1);

type Job = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct State {
    jobs: VecDeque<Job>,
    /// Zlecenia przyjęte, wykonane i utrwalone od początku.
    queued: u64,
    done: u64,
    synced: u64,
    /// Wątek zapisu; `None` – nie ma go (jeszcze albo nie dał się uruchomić).
    thread: Option<ThreadId>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn sleep<'a>(&self, st: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed.wait(st).unwrap_or_else(|p| p.into_inner())
    }
}

/// Kolejka zapisu.
#[derive(Default)]
pub struct Writer {
    shared: Arc<Shared>,
}

/// Błąd programu w jednym zleceniu nie zatrzymuje następnych.
fn run(job: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(job)).is_err() {
        eprintln!("Hejka IM: przerwany zapis archiwum");
    }
}

fn work(shared: &Shared, sync: &dyn Fn()) {
    let mut last_sync = Instant::now();
    let mut st = shared.lock();
    loop {
        if st.synced < st.done && (st.jobs.is_empty() || last_sync.elapsed() >= SYNC_EVERY) {
            let upto = st.done;
            drop(st);
            run(sync);
            last_sync = Instant::now();
            st = shared.lock();
            st.synced = upto;
            shared.changed.notify_all();
        } else if let Some(job) = st.jobs.pop_front() {
            if st.synced == st.done {
                last_sync = Instant::now();
            }
            drop(st);
            run(job);
            st = shared.lock();
            st.done += 1;
            shared.changed.notify_all();
        } else {
            st = shared.sleep(st);
        }
    }
}

impl Writer {
    /// Zleca zapis; `sync` (z pierwszego zlecenia) utrwala wykonane zapisy.
    pub fn push(&self, sync: impl Fn() + Send + 'static, job: impl FnOnce() + Send + 'static) {
        let mut st = self.shared.lock();
        if st.thread.is_none() {
            let shared = self.shared.clone();
            let started = std::thread::Builder::new()
                .name("archiwum".into())
                .spawn(move || work(&shared, &sync));
            match started {
                Ok(t) => st.thread = Some(t.thread().id()),
                // Bez wątku zapis jak dawniej – od razu, na miejscu wywołania.
                Err(e) => {
                    drop(st);
                    eprintln!("Hejka IM: brak wątku archiwum: {e}");
                    return run(job);
                }
            }
        }
        let own = st.thread == Some(std::thread::current().id());
        while st.jobs.len() >= MAX_QUEUE && !own {
            st = self.shared.sleep(st);
        }
        st.jobs.push_back(Box::new(job));
        st.queued += 1;
        self.shared.changed.notify_all();
    }

    /// Czeka na wykonanie zapisów zleconych do tej chwili.
    pub fn wait(&self) {
        let mut st = self.shared.lock();
        if st.thread == Some(std::thread::current().id()) {
            return;
        }
        let upto = st.queued;
        while st.done < upto {
            st = self.shared.sleep(st);
        }
    }

    /// Czeka na wykonanie i utrwalenie zapisów zleconych do tej chwili, najwyżej `limit`.
    /// `false` – nie zdążyły.
    pub fn flush(&self, limit: Duration) -> bool {
        let st = self.shared.lock();
        let upto = st.queued;
        let (st, _) = self
            .shared
            .changed
            .wait_timeout_while(st, limit, |st| st.synced < upto)
            .unwrap_or_else(|p| p.into_inner());
        st.synced >= upto
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn jobs_run_in_order_and_are_synced_together() {
        let w = Writer::default();
        // Nic nie zlecono – nie ma na co czekać.
        w.wait();
        assert!(w.flush(Duration::ZERO));
        let log = Arc::new(Mutex::new(Vec::new()));
        let syncs = Arc::new(AtomicUsize::new(0));
        // Więcej niż mieści kolejka: zlecający czeka, nic nie ginie.
        let total = MAX_QUEUE * 2;
        for i in 0..total {
            let (log, syncs) = (log.clone(), syncs.clone());
            w.push(
                move || {
                    syncs.fetch_add(1, Ordering::Relaxed);
                },
                move || {
                    if i == 0 {
                        std::thread::sleep(Duration::from_millis(30));
                    }
                    log.lock().unwrap().push(i);
                },
            );
        }
        w.wait();
        assert_eq!(*log.lock().unwrap(), (0..total).collect::<Vec<_>>());
        assert!(w.flush(Duration::from_secs(10)));
        let n = syncs.load(Ordering::Relaxed);
        assert!((1..total / 2).contains(&n), "{n}");
    }

    #[test]
    fn slow_or_broken_job_does_not_stop_the_queue() {
        let w = Writer::default();
        w.push(|| {}, || std::thread::sleep(Duration::from_millis(200)));
        assert!(!w.flush(Duration::from_millis(5)));
        w.push(|| {}, || panic!("celowo"));
        let done = Arc::new(AtomicUsize::new(0));
        let d = done.clone();
        w.push(
            || {},
            move || {
                d.store(1, Ordering::Relaxed);
            },
        );
        w.wait();
        assert_eq!(done.load(Ordering::Relaxed), 1);
        assert!(w.flush(Duration::from_secs(10)));
    }
}
