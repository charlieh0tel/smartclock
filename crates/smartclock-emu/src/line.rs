//! A serial line between one of the board's ports and whoever is on
//! the far end: a TCP client, or nobody.
//!
//! The device side is the emulator's thread; the far end is a
//! connection's.  Bytes the device sends while nobody is attached are
//! lost, as on a port with nothing plugged in.  A far end that sets
//! its own line settings (RFC 2217) sends each byte with the settings
//! it has stated then, and its breaks, for the device to judge where
//! its UART takes them; the device says what settings its UART is at,
//! and each byte it sends carries them, for such a far end to hear it
//! only at them.

use std::collections::VecDeque;
use std::io::Read;
use std::io::Write;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;

use rfc2217::PartialSettings;
use rfc2217::PortSettings;
use smartclock_sim::net::ServedPort;
use smartclock_sim::net::agree;

use crate::trace;

/// What a far end puts on the line for the device, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToDevice {
    /// A character.
    Character {
        /// The character.
        byte: u8,
        /// The settings the far end had stated when it sent it, if it
        /// sets the line (RFC 2217); `None` from one that does not, a
        /// raw TCP client, standard input or a script, whose every
        /// byte the line carries.
        stated: Option<PartialSettings>,
    },
    /// The far end holds the line low, a break, or lets it go.
    Break(bool),
}

/// A character the device sent.
#[derive(Debug, Clone, Copy)]
struct Sent {
    /// As a far end that does not set the line reads it.
    byte: u8,
    /// The settings the device's UART was at when it sent it, and the
    /// character as a far end at them reads it: `None` at settings
    /// RFC 2217 cannot express, which no such far end hears.
    at: Option<(PortSettings, u8)>,
}

/// The bytes in flight each way, and whether a far end is attached.
#[derive(Debug, Default)]
struct Queues {
    /// Sent by the far end, not yet taken by the device.
    to_device: VecDeque<ToDevice>,
    /// Sent by the device, not yet read by the far end.
    to_far: VecDeque<Sent>,
    /// Whether a far end is attached.
    attached: bool,
    /// Whether the far end holds the line in break, as it last said.
    breaking: bool,
    /// The settings the device's UART is at, as it last said: `None`
    /// before it has, or at settings RFC 2217 cannot express.
    settings: Option<PortSettings>,
}

impl Queues {
    /// The line let go, if the far end held it in break.
    fn release(&mut self) {
        if self.breaking {
            self.breaking = false;
            self.to_device.push_back(ToDevice::Break(false));
        }
    }
}

/// One serial line, shared by the device and its far end.
#[derive(Clone)]
pub(crate) struct Line {
    /// Its name, for messages and the tap: `host`, `sci` or `gps`
    /// (`ports`).
    name: &'static str,
    /// Copy what the device sends to standard error, a line at a time.
    tap: bool,
    /// The bytes each way.
    queues: Arc<Mutex<Queues>>,
    /// What the tap has of a line not yet ended.
    tapped: Arc<Mutex<Vec<u8>>>,
    /// Where every byte the device sends is written, raw, if anywhere:
    /// natively a file (`host::Ports::capture`).
    capture: Option<Arc<Mutex<Box<dyn Write + Send>>>>,
}

impl std::fmt::Debug for Line {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Line")
            .field("name", &self.name)
            .field("tap", &self.tap)
            .field("queues", &self.queues)
            .field("captured", &self.capture.is_some())
            .finish_non_exhaustive()
    }
}

impl Line {
    /// A line named `name`, its output copied to standard error with
    /// `tap`.
    pub(crate) fn new(name: &'static str, tap: bool) -> Self {
        Self {
            name,
            tap,
            queues: Arc::default(),
            tapped: Arc::default(),
            capture: None,
        }
    }

    /// The same line with every byte the device sends written to
    /// `capture`, raw, as it is sent.
    pub(crate) fn capturing(mut self, capture: Box<dyn Write + Send>) -> Self {
        self.capture = Some(Arc::new(Mutex::new(capture)));
        self
    }

    /// Its name.
    pub(crate) fn name(&self) -> &'static str {
        self.name
    }

    fn queues(&self) -> MutexGuard<'_, Queues> {
        // A thread that panicked holding the lock left nothing half
        // done: each use is one push or pop.
        self.queues
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The next character the far end sent that the device's UART, at
    /// the settings it last said, takes: one sent at settings that
    /// disagree with them is lost, and a break is not seen.
    pub(crate) fn receive(&self) -> Option<u8> {
        let mut queues = self.queues();
        let settings = queues.settings;
        while let Some(sent) = queues.to_device.pop_front() {
            if let ToDevice::Character { byte, stated } = sent
                && stated.is_none_or(|stated| agree(stated, settings))
            {
                return Some(byte);
            }
        }
        None
    }

    /// The next thing the far end put on the line, for a device that
    /// judges each itself.
    #[cfg(any(test, feature = "mc683xx"))]
    pub(crate) fn take(&self) -> Option<ToDevice> {
        self.queues().to_device.pop_front()
    }

    /// Whether a byte waits for the device.
    pub(crate) fn waiting(&self) -> bool {
        !self.queues().to_device.is_empty()
    }

    /// A byte the device sends, at the settings it last said.
    pub(crate) fn transmit(&self, byte: u8) {
        let settings = self.queues().settings;
        self.transmit_at(byte, settings.map(|settings| (settings, byte)));
    }

    /// A byte the device sends, `byte` as a far end that does not set
    /// the line reads it, `at` the settings its UART is at and the
    /// character as a far end at them reads it.
    pub(crate) fn transmit_at(&self, byte: u8, at: Option<(PortSettings, u8)>) {
        {
            let mut queues = self.queues();
            if queues.attached {
                queues.to_far.push_back(Sent { byte, at });
            }
        }
        if self.tap {
            self.copy(byte);
        }
        if let Some(capture) = &self.capture {
            let written = capture
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .write_all(&[byte]);
            if let Err(error) = written {
                trace::note(format_args!("{} capture: {error}", self.name));
            }
        }
    }

    /// The device's UART is at `settings` now.
    pub(crate) fn set_settings(&self, settings: Option<PortSettings>) {
        self.queues().settings = settings;
    }

    /// The tap: a line of what the device sent, escaped, at its end.
    fn copy(&self, byte: u8) {
        let mut tapped = self
            .tapped
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if byte != b'\n' && byte != b'\r' {
            tapped.push(byte);
        }
        if byte == b'\n' || tapped.len() >= TAP_WIDTH {
            trace::note(format_args!("{} < {}", self.name, tapped.escape_ascii()));
            tapped.clear();
        }
    }

    /// Whether a far end is attached: on a TCP port, a client
    /// connected.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn connected(&self) -> bool {
        self.queues().attached
    }

    /// `bytes` for the device, if no far end is attached: a line typed
    /// on the panel page's console, where nobody is attached to type
    /// instead.  Whether they went on: checked and put on under one
    /// lock, so a TCP client that attaches meanwhile either gets the
    /// line's answer or never sees the line, not half of a session that
    /// is not its own.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn inject_unattached(&self, bytes: &[u8]) -> bool {
        let mut queues = self.queues();
        if queues.attached {
            return false;
        }
        queues.to_device.extend(unstated(bytes));
        true
    }

    /// `bytes` for the device, whoever is attached: a command the
    /// emulator gives as a client would (`--time-code-off`), after what
    /// the far end has sent.  A far end that attaches before the device
    /// takes them drops them, as it drops what an earlier one left.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn inject(&self, bytes: &[u8]) {
        self.queues().to_device.extend(unstated(bytes));
    }

    /// Attaches a far end, from which a new connection starts afresh:
    /// what an earlier one left unread either way is dropped, and the
    /// line is let go if it held it in break.
    pub(crate) fn attach(&self) -> FarEnd {
        let mut queues = self.queues();
        queues.to_device.clear();
        queues.to_far.clear();
        queues.release();
        queues.attached = true;
        FarEnd { line: self.clone() }
    }

    /// Bytes the device sent that the far end has not read, for a test.
    #[cfg(test)]
    pub(crate) fn sent(&self) -> Vec<u8> {
        self.queues()
            .to_far
            .drain(..)
            .map(|sent| sent.byte)
            .collect()
    }
}

/// `bytes` from a far end that does not set the line.
fn unstated(bytes: &[u8]) -> impl Iterator<Item = ToDevice> + '_ {
    bytes
        .iter()
        .map(|&byte| ToDevice::Character { byte, stated: None })
}

/// The longest tap line before it is broken.
const TAP_WIDTH: usize = 160;

/// The far end of a line, attached until dropped.
#[derive(Debug)]
pub struct FarEnd {
    /// The line.
    line: Line,
}

impl FarEnd {
    /// Whether bytes it wrote wait for the device, not yet on the line.
    pub fn unsent(&self) -> bool {
        self.line.waiting()
    }

    /// The line settings the device's UART is at, if it has said and
    /// RFC 2217 can express them.
    pub fn settings(&self) -> Option<PortSettings> {
        self.line.queues().settings
    }

    /// Holds the line low, a break, or lets it go: the device's UART
    /// sees a break for as long as it is held.
    pub fn set_break(&self, on: bool) {
        let mut queues = self.line.queues();
        queues.breaking = on;
        queues.to_device.push_back(ToDevice::Break(on));
    }
}

impl Read for FarEnd {
    /// What the device has sent, without waiting: zero bytes when it
    /// has sent nothing.
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let mut queues = self.line.queues();
        let count = buffer.len().min(queues.to_far.len());
        for (slot, sent) in buffer.iter_mut().zip(queues.to_far.drain(..count)) {
            *slot = sent.byte;
        }
        Ok(count)
    }
}

impl Write for FarEnd {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.line.queues().to_device.extend(unstated(buffer));
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The far end of an RFC 2217 client: each byte it sends, and each it
/// hears, judged where the device's UART takes or sends it.
impl ServedPort for FarEnd {
    fn send(&mut self, bytes: &[u8], stated: PartialSettings) -> std::io::Result<()> {
        self.line
            .queues()
            .to_device
            .extend(bytes.iter().map(|&byte| ToDevice::Character {
                byte,
                stated: Some(stated),
            }));
        Ok(())
    }

    fn heard(&mut self, buffer: &mut [u8], stated: PartialSettings) -> std::io::Result<usize> {
        let mut queues = self.line.queues();
        let mut count = 0;
        while count < buffer.len()
            && let Some(sent) = queues.to_far.pop_front()
        {
            if let Some((settings, byte)) = sent.at
                && agree(stated, Some(settings))
            {
                buffer[count] = byte;
                count += 1;
            }
        }
        Ok(count)
    }

    fn set_break(&mut self, on: bool) -> std::io::Result<()> {
        FarEnd::set_break(self, on);
        Ok(())
    }
}

/// Detaches it, letting the line go if it held it in break, as a port
/// closed does.
impl Drop for FarEnd {
    fn drop(&mut self) {
        let mut queues = self.line.queues();
        queues.attached = false;
        queues.release();
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::io::Write;

    use rfc2217::PartialSettings;
    use smartclock::transport::rfc2217::port_settings;
    use smartclock::types::BaudRate;
    use smartclock::types::Framing;
    use smartclock_sim::net::ServedPort;

    use super::Line;
    use super::ToDevice;

    /// What a client that has stated every one of `baud` and `framing`
    /// has stated.
    fn stated(baud: BaudRate, framing: Framing) -> PartialSettings {
        let settings = port_settings(baud, framing);
        PartialSettings {
            baud_rate: Some(settings.baud_rate),
            data_bits: Some(settings.data_bits),
            parity: Some(settings.parity),
            stop_bits: Some(settings.stop_bits),
            flow_control: Some(settings.flow_control),
        }
    }

    /// A client's byte is taken at the settings the device is at when
    /// it takes it, not those when it was sent, and each the device
    /// sends is heard at the settings it was sent at.
    #[test]
    fn a_far_end_that_sets_the_line_is_judged_where_the_device_is() {
        let line = Line::new("host", false);
        let mut far = line.attach();
        let fast = stated(BaudRate::B19200, Framing::EightNone);
        far.send(b"a", fast).expect("sent");
        far.send(b"b", stated(BaudRate::B9600, Framing::EightNone))
            .expect("sent");
        far.send(b"c", fast).expect("sent");
        assert_eq!(line.receive(), None, "no settings said yet");
        far.send(b"d", fast).expect("sent");
        line.set_settings(Some(port_settings(BaudRate::B19200, Framing::EightNone)));
        assert_eq!(line.receive(), Some(b'd'));
        line.transmit(b'x');
        line.set_settings(Some(port_settings(BaudRate::B9600, Framing::EightNone)));
        line.transmit(b'y');
        let mut buffer = [0; 4];
        assert_eq!(far.heard(&mut buffer, fast).expect("heard"), 1);
        assert_eq!(buffer[0], b'x', "y dropped at the wrong rate");
        assert_eq!(far.heard(&mut buffer, fast).expect("heard"), 0);
    }

    /// A break is on the line in order with the bytes, and a far end
    /// that detaches holding one lets the line go.
    #[test]
    fn a_break_is_let_go_when_its_far_end_detaches() {
        let line = Line::new("host", false);
        let mut far = line.attach();
        far.write_all(b"a").expect("written");
        far.set_break(true);
        assert_eq!(
            line.take(),
            Some(ToDevice::Character {
                byte: b'a',
                stated: None
            })
        );
        assert_eq!(line.take(), Some(ToDevice::Break(true)));
        drop(far);
        assert_eq!(line.take(), Some(ToDevice::Break(false)));
        let far = line.attach();
        drop(far);
        assert_eq!(line.take(), None, "nothing to let go");
    }

    #[test]
    fn bytes_cross_each_way_while_attached() {
        let line = Line::new("host", false);
        let mut far = line.attach();
        far.write_all(b"*I").expect("written");
        assert_eq!(line.receive(), Some(b'*'));
        assert_eq!(line.receive(), Some(b'I'));
        assert_eq!(line.receive(), None);
        line.transmit(b'>');
        let mut buffer = [0; 4];
        assert_eq!(far.read(&mut buffer).expect("read"), 1);
        assert_eq!(buffer[0], b'>');
    }

    #[test]
    fn a_capture_has_every_byte_sent_raw_attached_or_not() {
        let path = std::env::temp_dir().join(format!(
            "smartclock-emu-line-capture-{}.bin",
            std::process::id()
        ));
        let file = std::fs::File::create(&path).expect("the capture made");
        let line = Line::new("sci", false).capturing(Box::new(file));
        for byte in [0x07, b'\r', b'\n', 0xff] {
            line.transmit(byte);
        }
        assert_eq!(
            std::fs::read(&path).expect("read"),
            [0x07, b'\r', b'\n', 0xff]
        );
        let _ = std::fs::remove_file(&path);
    }

    /// A line for the device goes on while nobody is attached, and not
    /// while a far end is.
    #[cfg(feature = "mc683xx")]
    #[test]
    fn an_injected_line_goes_on_only_with_nobody_attached() {
        let line = Line::new("host", false);
        assert!(line.inject_unattached(b"a"));
        let far = line.attach();
        assert!(!line.inject_unattached(b"b"));
        assert_eq!(line.receive(), None, "the attach starts afresh");
        drop(far);
        assert!(line.inject_unattached(b"c"));
        assert_eq!(line.receive(), Some(b'c'));
    }

    #[test]
    fn what_the_device_sends_with_nobody_attached_is_lost() {
        let line = Line::new("host", false);
        line.transmit(b'x');
        drop(line.attach());
        line.transmit(b'y');
        let mut far = line.attach();
        line.transmit(b'z');
        let mut buffer = [0; 4];
        assert_eq!(far.read(&mut buffer).expect("read"), 1);
        assert_eq!(buffer[0], b'z');
    }
}
