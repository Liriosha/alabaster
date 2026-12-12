use crate::clock::Moment;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use calcite_java::json::JsonElement;

use super::auth::Authentication;
use super::discover::{object, text};
use super::dto;
use super::spec::spec;
use crate::messages::EventSender;

pub struct Hub {
    pub(super) running: AtomicBool,
    pub(super) authentication: Authentication,
    pub(super) tls: Option<Arc<rustls::ServerConfig>>,
    loops: AtomicUsize,
    loop_count: usize,
    connection_ids: AtomicU32,
    connections: Mutex<Vec<(u32, Sender<String>)>>,
    threads: Mutex<Vec<JoinHandle<()>>>,
    started: AtomicBool,
    events: Mutex<Option<EventSender>>,
    status: Mutex<JsonElement>,
    heartbeat: Mutex<Option<Sender<()>>>,
    activity: Mutex<Option<Moment>>,
}

impl Hub {
    pub(super) fn new(
        authentication: Authentication,
        tls: Option<Arc<rustls::ServerConfig>>,
    ) -> Hub {
        Hub {
            running: AtomicBool::new(true),
            authentication,
            tls,
            loops: AtomicUsize::new(0),
            loop_count: crate::config::event_loops(),
            connection_ids: AtomicU32::new(0),
            connections: Mutex::new(Vec::new()),
            threads: Mutex::new(Vec::new()),
            started: AtomicBool::new(false),
            events: Mutex::new(None),
            status: Mutex::new(dto::server_state(false, &[])),
            heartbeat: Mutex::new(None),
            activity: Mutex::new(None),
        }
    }

    pub(super) fn next_loop(&self) -> usize {
        self.loops.fetch_add(1, Ordering::Relaxed) % self.loop_count
    }

    pub(super) fn loop_name(&self, index: usize) -> String {
        format!("{}{index}", spec().io_thread_name)
    }

    pub(super) fn next_connection_id(&self) -> u32 {
        self.connection_ids.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub(super) fn register(&self, id: u32) -> Receiver<String> {
        let (sender, receiver) = mpsc::channel();
        lock(&self.connections).push((id, sender));
        receiver
    }

    pub(super) fn unregister(&self, id: u32) {
        lock(&self.connections).retain(|(known, _)| *known != id);
    }

    pub(super) fn keep_thread(&self, handle: JoinHandle<()>) {
        let mut threads = lock(&self.threads);
        threads.retain(|thread| !thread.is_finished());
        threads.push(handle);
    }

    pub(super) fn events(&self) -> Option<EventSender> {
        lock(&self.events).clone()
    }

    pub(super) fn is_started(&self) -> bool {
        self.started.load(Ordering::Relaxed)
    }

    pub fn attach(&self, events: EventSender) {
        *lock(&self.events) = Some(events);
    }

    pub fn server_created(&self) {
        self.started.store(true, Ordering::Relaxed);
    }

    pub fn publish_status(&self, status: JsonElement) {
        *lock(&self.status) = status;
    }

    pub fn broadcast(&self, name: &str, param: Option<JsonElement>) {
        if !self.is_started()
            && !spec()
                .notification(name)
                .is_some_and(|notification| notification.before_start)
        {
            return;
        }
        let mut members = vec![
            ("jsonrpc", text(&spec().jsonrpc)),
            ("method", text(&spec().notification_identifier(name))),
        ];
        if let Some(param) = param {
            members.push(("params", JsonElement::Array(vec![param])));
        }
        let message = object(members).to_string();
        for (_, sender) in lock(&self.connections).iter() {
            let _ = sender.send(message.clone());
        }
    }

    pub fn report_login_activity(&self) {
        let mut last = lock(&self.activity);
        let due =
            last.is_none_or(|at| at.elapsed() >= Duration::from_secs(spec().activity_seconds));
        if due {
            *last = Some(Moment::now());
            drop(last);
            self.broadcast("server/activity", None);
        }
    }

    pub fn schedule_heartbeat(self: &Arc<Self>, seconds: i32) -> bool {
        let mut heartbeat = lock(&self.heartbeat);
        if let Some(cancel) = heartbeat.take() {
            let _ = cancel.send(());
        }
        if seconds > 0 {
            self.next_loop();
            let (cancel, cancelled) = mpsc::channel();
            *heartbeat = Some(cancel);
            let hub = Arc::clone(self);
            let period = Duration::from_secs(seconds as u64);
            let _ = thread::Builder::new()
                .name(self.loop_name(0))
                .spawn(move || beat(&hub, &cancelled, period));
        }
        true
    }

    pub(super) fn stop(&self) {
        if let Some(cancel) = lock(&self.heartbeat).take() {
            let _ = cancel.send(());
        }
        lock(&self.connections).clear();
        let threads = std::mem::take(&mut *lock(&self.threads));
        for thread in threads {
            let _ = thread.join();
        }
    }
}

fn beat(hub: &Hub, cancelled: &Receiver<()>, period: Duration) {
    loop {
        match cancelled.recv_timeout(crate::clock::real(period)) {
            Err(RecvTimeoutError::Timeout) => {
                let status = lock(&hub.status).clone();
                hub.broadcast("server/status", Some(status));
            }
            _ => return,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Clone, Default)]
pub struct Notifier(Option<Arc<Hub>>);

impl Notifier {
    pub fn new(hub: Option<Arc<Hub>>) -> Notifier {
        Notifier(hub)
    }

    pub fn notify(&self, name: &str, param: Option<JsonElement>) {
        if let Some(hub) = &self.0 {
            hub.broadcast(name, param);
        }
    }

    pub fn report_login_activity(&self) {
        if let Some(hub) = &self.0 {
            hub.report_login_activity();
        }
    }

    pub fn hub(&self) -> Option<&Arc<Hub>> {
        self.0.as_ref()
    }
}
