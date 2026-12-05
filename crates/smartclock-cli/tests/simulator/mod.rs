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

/// A port that keeps everything it is sent.
struct Recording {
    port: SimTransport,
    sent: Arc<Mutex<Vec<u8>>>,
}

impl Read for Recording {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.port.read(buf)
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
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let device = format!("tcp://{}", listener.local_addr().expect("address"));
    let receiver = SimTransport::new(receiver);
    let sent = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&sent);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let port = Recording {
                port: receiver.clone(),
                sent: Arc::clone(&log),
            };
            std::thread::spawn(move || serve(stream, port));
        }
    });
    (device, sent)
}

pub(crate) fn text(sent: &Arc<Mutex<Vec<u8>>>) -> String {
    String::from_utf8_lossy(&sent.lock().expect("sent")).into_owned()
}
