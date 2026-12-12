//! The simulator on a local TCP port, recording what it is sent, for
//! the tests that run `smartclock-cli` directly against a receiver.

use std::io::Read;
use std::io::Write;
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::Mutex;

use smartclock_sim::net::serve;
use smartclock_sim::receiver::Receiver;
use smartclock_sim::transport::SimTransport;

/// What a reply that never ends sends, a byte at a time.
const FILLER: u8 = b'.';

/// A port that keeps everything it is sent.
struct Recording {
    port: SimTransport,
    sent: Arc<Mutex<Vec<u8>>>,
    /// A command whose reply, once it is sent, never ends.
    endless: Option<&'static str>,
}

impl Read for Recording {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let sent = self.sent.lock().expect("sent");
        let endless = self
            .endless
            .is_some_and(|command| String::from_utf8_lossy(&sent).contains(command));
        drop(sent);
        match buf.first_mut() {
            Some(slot) if endless => {
                *slot = FILLER;
                Ok(1)
            }
            _ => self.port.read(buf),
        }
    }
}

impl Write for Recording {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.sent.lock().expect("sent").extend_from_slice(buf);
        self.port.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.port.flush()
    }
}

/// The simulator on a local TCP port: its `--device`, and everything
/// every connection sent it.
pub(crate) fn simulator() -> (String, Arc<Mutex<Vec<u8>>>) {
    simulating(Receiver::default())
}

/// [`simulator`], simulating `receiver`.
pub(crate) fn simulating(receiver: Receiver) -> (String, Arc<Mutex<Vec<u8>>>) {
    simulating_endless(receiver, None)
}

/// [`simulating`], where once `endless` is sent the receiver answers
/// it a byte at a time, without end, as a long reply looks from inside
/// a deadline it cannot meet.
pub(crate) fn simulating_endless(
    receiver: Receiver,
    endless: Option<&'static str>,
) -> (String, Arc<Mutex<Vec<u8>>>) {
    let (device, sent, _) = simulating_shared(receiver, endless);
    (device, sent)
}

/// The receiver a simulator serves, shared by its connections.
pub(crate) type Shared = Arc<Mutex<Receiver>>;

/// [`simulating_endless`], and the receiver itself, to see what was
/// done to it.
pub(crate) fn simulating_shared(
    receiver: Receiver,
    endless: Option<&'static str>,
) -> (String, Arc<Mutex<Vec<u8>>>, Shared) {
    let receiver = SimTransport::new(receiver);
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let device = format!("tcp://{}", listener.local_addr().expect("address"));
    let shared = Arc::clone(receiver.receiver());
    let sent = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&sent);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let port = Recording {
                port: receiver.clone(),
                sent: Arc::clone(&log),
                endless,
            };
            std::thread::spawn(move || serve(stream, port));
        }
    });
    (device, sent, shared)
}

pub(crate) fn text(sent: &Arc<Mutex<Vec<u8>>>) -> String {
    String::from_utf8_lossy(&sent.lock().expect("sent")).into_owned()
}
