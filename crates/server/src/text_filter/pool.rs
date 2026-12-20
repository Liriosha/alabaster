use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

static WORKER_COUNT: AtomicUsize = AtomicUsize::new(1);

pub type Job = Box<dyn FnOnce() + Send>;

pub struct Pool {
    shared: Arc<Shared>,
    limit: usize,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    ready: Condvar,
}

#[derive(Default)]
struct State {
    jobs: VecDeque<Job>,
    workers: usize,
}

impl Pool {
    pub fn new(limit: usize) -> Pool {
        Pool {
            shared: Arc::default(),
            limit,
        }
    }

    pub fn execute(&self, job: Job) {
        let mut state = self
            .shared
            .state
            .lock()
            .expect("jobs never panic while queued");
        if state.workers == self.limit {
            state.jobs.push_back(job);
            self.shared.ready.notify_one();
            return;
        }
        state.workers += 1;
        drop(state);
        let shared = Arc::clone(&self.shared);
        let name = format!(
            "Chat-Filter-Worker-{}",
            WORKER_COUNT.fetch_add(1, Ordering::Relaxed)
        );
        thread::Builder::new()
            .name(name)
            .spawn(move || work(&shared, job))
            .expect("the system has room for a filter worker");
    }
}

fn work(shared: &Shared, first: Job) {
    first();
    loop {
        let mut state = shared.state.lock().expect("jobs never panic while queued");
        let job = loop {
            match state.jobs.pop_front() {
                Some(job) => break job,
                None => {
                    state = shared
                        .ready
                        .wait(state)
                        .expect("jobs never panic while queued")
                }
            }
        };
        drop(state);
        job();
    }
}

#[derive(Default)]
pub struct Stream {
    state: Mutex<Line>,
}

#[derive(Default)]
struct Line {
    jobs: VecDeque<Job>,
    running: bool,
}

impl Stream {
    pub fn schedule(self: &Arc<Stream>, pool: &Arc<Pool>, job: Job) {
        let mut line = self.state.lock().expect("jobs run outside the lock");
        line.jobs.push_back(job);
        if !line.running {
            line.running = true;
            drop(line);
            self.register(pool);
        }
    }

    fn register(self: &Arc<Stream>, pool: &Arc<Pool>) {
        let stream = Arc::clone(self);
        let next = Arc::clone(pool);
        pool.execute(Box::new(move || stream.run_one(&next)));
    }

    fn run_one(self: &Arc<Stream>, pool: &Arc<Pool>) {
        let job = self
            .state
            .lock()
            .expect("jobs run outside the lock")
            .jobs
            .pop_front();
        if let Some(job) = job {
            job();
        }
        let mut line = self.state.lock().expect("jobs run outside the lock");
        if line.jobs.is_empty() {
            line.running = false;
        } else {
            drop(line);
            self.register(pool);
        }
    }
}
