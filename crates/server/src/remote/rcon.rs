use std::io::ErrorKind;
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::generic::{GenericThread, current_thread};
use super::rcon_client;
use crate::log;
use crate::messages::EventSender;
use crate::properties::ServerProperties;

const LISTENER: &str = "RCON Listener";
const ANY_ADDRESS: &str = "0.0.0.0";
const ACCEPT_POLL: Duration = Duration::from_millis(500);

struct Client {
    thread: GenericThread,
    stream: TcpStream,
}

pub struct Rcon {
    listener: GenericThread,
    clients: Arc<Mutex<Vec<Client>>>,
}

pub fn create(properties: &ServerProperties, events: EventSender, caller: &str) -> Option<Rcon> {
    let ip = if properties.server_ip.is_empty() {
        ANY_ADDRESS
    } else {
        &properties.server_ip
    };
    let port = properties.rcon_port;
    if !(1..=65535).contains(&port) {
        log::warn_from(
            caller,
            &format!("Invalid rcon port {port} found in server.properties, rcon disabled!"),
        );
        return None;
    }
    if properties.rcon_password.is_empty() {
        log::warn_from(
            caller,
            "No rcon password set in server.properties, rcon disabled!",
        );
        return None;
    }
    let socket = match TcpListener::bind((ip, port as u16))
        .and_then(|socket| socket.set_nonblocking(true).map(|()| socket))
    {
        Ok(socket) => socket,
        Err(error) => {
            log::warn_from(
                caller,
                &format!(
                    "Unable to initialise RCON on {ip}:{port}\njava.net.BindException: {error}"
                ),
            );
            return None;
        }
    };
    let clients = Arc::new(Mutex::new(Vec::new()));
    let password = Arc::new(properties.rcon_password.clone());
    let accepted = Arc::clone(&clients);
    let listener = GenericThread::start(LISTENER.to_owned(), caller, move |running| {
        accept(&socket, &running, &password, &events, &accepted)
    })
    .ok()?;
    log::info_from(caller, &format!("RCON running on {ip}:{port}"));
    Some(Rcon { listener, clients })
}

fn accept(
    socket: &TcpListener,
    running: &AtomicBool,
    password: &Arc<String>,
    events: &EventSender,
    clients: &Mutex<Vec<Client>>,
) {
    while running.load(Ordering::Relaxed) {
        match socket.accept() {
            Ok((stream, address)) => {
                if let Some(client) = start_client(
                    stream,
                    crate::network::java_peer(address).ip(),
                    password,
                    events,
                ) {
                    let mut clients = clients
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    clients.push(client);
                    clients.retain(|client| client.thread.is_running());
                }
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                clients
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .retain(|client| client.thread.is_running());
                thread::sleep(ACCEPT_POLL);
            }
            Err(error) => log::info_from(&current_thread(), &format!("IO exception: \n{error}")),
        }
    }
}

fn start_client(
    stream: TcpStream,
    ip: IpAddr,
    password: &Arc<String>,
    events: &EventSender,
) -> Option<Client> {
    stream.set_nonblocking(false).ok()?;
    let handle = stream.try_clone().ok()?;
    let name = format!("RCON Client /{}", log::host_address(ip));
    let (password, events) = (Arc::clone(password), events.clone());
    let client_name = name.clone();
    let thread = GenericThread::start(name, &current_thread(), move |running| {
        rcon_client::serve(stream, &client_name, &password, &events, &running)
    })
    .ok()?;
    Some(Client {
        thread,
        stream: handle,
    })
}

impl Rcon {
    pub fn stop(mut self, caller: &str) {
        self.listener.stop(caller);
        let clients = std::mem::take(
            &mut *self
                .clients
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
        for mut client in clients {
            if client.thread.is_running() {
                let _ = client.stream.shutdown(Shutdown::Both);
                client.thread.stop(caller);
            }
        }
    }
}
