//! TCP transport bridge between the LAN runtime and the relay.
//!
//! The pure `bc-lan` models are synchronous: [`bc_lan::wire::read_frame`] and
//! [`bc_lan::wire::write_frame`] block on a stream. The adapter therefore owns
//! a small socket pair on background threads and exchanges text messages with
//! the Bevy world through channels. A connection attempt or an unexpected close
//! is reported as [`TransportEvent::Closed`]; the runtime turns that into
//! [`bc_lan::LanClient::connection_lost`].

use std::io;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use bc_lan::relay::FIRST_PORT;
use bc_lan::{read_frame, write_frame, LanRelay, RelayConfig};
use bevy::prelude::*;

/// Relay address used when `BC_RELAY` is unset.
pub const DEFAULT_RELAY_ADDR: &str = "127.0.0.1:8080";
/// Environment variable with the relay `host:port`.
pub const ENV_RELAY: &str = "BC_RELAY";
/// Environment variable enabling the in-process relay host (`1` or `true`).
pub const ENV_RELAY_HOST: &str = "BC_RELAY_HOST";
/// Environment variable overriding the in-process relay port.
pub const ENV_RELAY_PORT: &str = "BC_RELAY_PORT";
/// Environment variable with comma-separated shareable lobby URLs.
pub const ENV_RELAY_URLS: &str = "BC_RELAY_URLS";

/// Event delivered from the socket threads to the runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportEvent {
    /// One received text frame.
    Text(String),
    /// The connection attempt failed or the socket closed.
    Closed,
}

/// Command delivered from the runtime to the writer thread.
enum Command {
    /// Write and flush one text frame.
    Send(String),
    /// Stop the socket threads.
    Close,
}

/// Background TCP connection to the relay.
pub struct Transport {
    incoming: Receiver<TransportEvent>,
    outgoing: Sender<Command>,
    open: Arc<AtomicBool>,
}

impl Transport {
    /// Starts a background connection attempt to `address`.
    pub fn connect(address: &str) -> Self {
        let (event_tx, event_rx) = mpsc::channel();
        let (command_tx, command_rx) = mpsc::channel::<Command>();
        let open = Arc::new(AtomicBool::new(true));
        let connector_open = Arc::clone(&open);
        let connector_events = event_tx.clone();
        let connector_commands = command_tx.clone();
        let target = String::from(address);
        thread::spawn(move || {
            let stream = match resolve(&target) {
                Some(addr) => match TcpStream::connect(addr) {
                    Ok(stream) => stream,
                    Err(error) => {
                        bevy::log::debug!(%error, address = %target, "lan connect failed");
                        connector_open.store(false, Ordering::SeqCst);
                        let _ = connector_events.send(TransportEvent::Closed);
                        return;
                    }
                },
                None => {
                    bevy::log::debug!(address = %target, "lan address unresolved");
                    connector_open.store(false, Ordering::SeqCst);
                    let _ = connector_events.send(TransportEvent::Closed);
                    return;
                }
            };
            let Ok(mut reader) = stream.try_clone() else {
                connector_open.store(false, Ordering::SeqCst);
                let _ = connector_events.send(TransportEvent::Closed);
                return;
            };
            let Ok(mut writer) = stream.try_clone() else {
                connector_open.store(false, Ordering::SeqCst);
                let _ = connector_events.send(TransportEvent::Closed);
                return;
            };
            let writer_events = connector_events.clone();
            let writer_open = Arc::clone(&connector_open);
            thread::spawn(move || {
                while let Ok(command) = command_rx.recv() {
                    match command {
                        Command::Send(text) => {
                            if let Err(error) = write_frame(&mut writer, &text) {
                                bevy::log::debug!(%error, "lan frame write failed");
                                writer_open.store(false, Ordering::SeqCst);
                                let _ = writer_events.send(TransportEvent::Closed);
                                break;
                            }
                        }
                        Command::Close => break,
                    }
                }
                let _ = writer.shutdown(std::net::Shutdown::Both);
            });
            bevy::log::debug!(address = %target, "lan connected");
            loop {
                match read_frame(&mut reader) {
                    Ok(Some(text)) => {
                        if connector_events.send(TransportEvent::Text(text)).is_err() {
                            break;
                        }
                    }
                    Ok(None) => break,
                    Err(bc_lan::FrameError::NotUtf8) => continue,
                    Err(bc_lan::FrameError::TooLarge(length)) => {
                        bevy::log::debug!(length, "lan oversized frame, closing");
                        break;
                    }
                    Err(bc_lan::FrameError::Io(error)) => {
                        bevy::log::debug!(%error, "lan connection read failed");
                        break;
                    }
                }
            }
            connector_open.store(false, Ordering::SeqCst);
            let _ = connector_events.send(TransportEvent::Closed);
            let _ = connector_commands.send(Command::Close);
        });
        Self {
            incoming: event_rx,
            outgoing: command_tx,
            open,
        }
    }

    /// Sends one text frame if the socket is still open.
    pub fn send(&self, text: String) -> bool {
        if !self.open.load(Ordering::SeqCst) {
            return false;
        }
        self.outgoing.send(Command::Send(text)).is_ok()
    }

    /// Stops the socket threads; pending events may still arrive.
    pub fn close(&mut self) {
        self.open.store(false, Ordering::SeqCst);
        let _ = self.outgoing.send(Command::Close);
    }

    /// Whether the socket has not reported a close yet.
    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::SeqCst)
    }

    /// Pops the next pending event without blocking.
    pub fn try_recv(&self) -> Option<TransportEvent> {
        match self.incoming.try_recv() {
            Ok(event) => Some(event),
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => None,
        }
    }

    /// Waits up to `timeout` for the next event.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<TransportEvent> {
        self.incoming.recv_timeout(timeout).ok()
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.close();
    }
}

/// Resolves the first socket address of a relay string.
fn resolve(address: &str) -> Option<SocketAddr> {
    address.to_socket_addrs().ok()?.next()
}

/// Relay address configured for the client.
pub fn relay_address() -> String {
    std::env::var(ENV_RELAY).unwrap_or_else(|_| String::from(DEFAULT_RELAY_ADDR))
}

/// Whether the in-process relay host was requested.
pub fn relay_host_enabled() -> bool {
    std::env::var(ENV_RELAY_HOST)
        .map(|value| matches!(value.as_str(), "1" | "true" | "TRUE" | "True"))
        .unwrap_or(false)
}

/// Probes whether the configured relay accepts a TCP connection.
///
/// The probe tries every resolved address with a short timeout. Any failure
/// (resolution, refused connection, timeout) means the LAN entry stays hidden.
pub fn relay_reachable() -> bool {
    let address = relay_address();
    let Ok(addresses) = address.to_socket_addrs() else {
        bevy::log::debug!(%address, "LAN relay probe could not resolve the address");
        return false;
    };
    let timeout = Duration::from_millis(200);
    for candidate in addresses {
        if TcpStream::connect_timeout(&candidate, timeout).is_ok() {
            bevy::log::debug!(%address, "LAN relay probe connected");
            return true;
        }
    }
    bevy::log::debug!(%address, "LAN relay probe found no reachable relay");
    false
}

/// Relay host configuration built from the environment.
///
/// The host binds every interface starting at `BC_RELAY_PORT` (default 8080)
/// and announces `BC_RELAY_URLS` when set, otherwise the loopback address of
/// the configured port.
pub fn relay_host_config() -> RelayConfig {
    let port = std::env::var(ENV_RELAY_PORT)
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(FIRST_PORT);
    let lan_urls = match std::env::var(ENV_RELAY_URLS) {
        Ok(value) => value
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect(),
        Err(_) => vec![format!("127.0.0.1:{port}")],
    };
    RelayConfig {
        host: String::from("0.0.0.0"),
        port,
        lan_urls,
    }
}

/// Running in-process relay host, if one was started.
#[derive(Resource, Default)]
pub struct RelayHost {
    relay: Option<LanRelay>,
    local_addr: Option<SocketAddr>,
}

impl RelayHost {
    /// Binds a relay with the given configuration.
    pub fn start(config: &RelayConfig) -> io::Result<Self> {
        let relay = LanRelay::bind(config)?;
        let local_addr = Some(relay.local_addr());
        bevy::log::debug!(?local_addr, "lan relay host started");
        Ok(Self {
            relay: Some(relay),
            local_addr,
        })
    }

    /// Starts the relay host when `BC_RELAY_HOST` enables it.
    pub fn from_env() -> io::Result<Option<Self>> {
        if !relay_host_enabled() {
            return Ok(None);
        }
        let config = relay_host_config();
        Self::start(&config).map(Some)
    }

    /// Address the relay listens on, while running.
    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.local_addr
    }

    /// Stops the relay and drops every connection; idempotent.
    pub fn shutdown(&mut self) {
        if let Some(mut relay) = self.relay.take() {
            relay.shutdown();
        }
        self.local_addr = None;
    }
}

impl Drop for RelayHost {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/lan_transport.rs"]
mod tests;
