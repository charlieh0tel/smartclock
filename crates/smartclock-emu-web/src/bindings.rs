//! The emulator's JavaScript API, through wasm-bindgen: an `Emulator`
//! started from its arguments, its files and UTC now, stepped by
//! `frame` from `requestAnimationFrame` at the speed `setSpeed` sets,
//! the panel page's requests
//! answered by `respond`, and the EEPROM's cells and protection given
//! by `eeprom`;
//! `onPanic`, where a panic is reported.  The trace's lines go to the
//! console, `console.log`.

use std::cell::RefCell;
use std::sync::Once;
use std::time::Duration;

use js_sys::Function;
use smartclock::http::Method;
use smartclock::http::Request;
use smartclock::http::Response;
use smartclock_emu::mc683xx::KeptEeprom;
use smartclock_emu::mc683xx::Step;
use smartclock_emu::trace;
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::error::Error;
use crate::values::body_of;
use crate::values::files_of;

/// Milliseconds a second, for the page's clock readings.
pub(crate) const MILLISECONDS_PER_SECOND: f64 = 1000.0;

#[wasm_bindgen]
extern "C" {
    /// `console.log`.
    #[wasm_bindgen(js_namespace = console, js_name = log)]
    fn console_log(text: &str);
    /// `console.error`.
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(text: &str);
}

thread_local! {
    /// What a panic is reported to, `onPanic`'s.
    static PANIC_REPORT: RefCell<Option<Function>> = const { RefCell::new(None) };
}

/// The panic hook, set once.
static PANIC_HOOK: Once = Once::new();
/// The trace's sink, set once.
static TRACE_SINK: Once = Once::new();

/// Each panic from now on written to the console, `console.error`, and
/// given to `report` as its message, a string, for the page to show: the
/// run is over, and the module is not to be called again.
#[wasm_bindgen(js_name = onPanic)]
pub fn on_panic(report: Function) {
    PANIC_REPORT.with(|kept| *kept.borrow_mut() = Some(report));
    PANIC_HOOK.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let message = info.to_string();
            console_error(&message);
            PANIC_REPORT.with(|kept| {
                if let Some(report) = kept.borrow().as_ref() {
                    // nothing to report a failure to
                    let _ = report.call1(&JsValue::NULL, &JsValue::from_str(&message));
                }
            });
        }));
    });
}

/// The emulator, a run in the page.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Emulator {
    /// The run.
    emulator: crate::emulator::Emulator,
}

#[wasm_bindgen]
impl Emulator {
    /// The run `args`, an array of strings, asks for, as the command
    /// line's without the program's name: the image by its path in
    /// `files`, `--eeprom-protected` (`true` or `false`), the EEPROM's
    /// protection a run before kept, and the options every host takes
    /// (`--model`, `--board`, `--gps-latitude`, ...).  `files` is a `Map`
    /// or an object from a path to a `Uint8Array`: the image, the board
    /// file and what it names (the EEPROM's image: the dump, or the
    /// cells a run before kept), a board file's
    /// `../` taken out as a file system would take it.  `now` is UTC, milliseconds since 1970 (`Date.now()`),
    /// the synthetic engine's start without `--gps-start`.
    ///
    /// # Errors
    ///
    /// Files of another shape, a time that is none, and as
    /// `emulator::Emulator::start`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        args: Vec<String>,
        #[wasm_bindgen(
            unchecked_param_type = "Map<string, Uint8Array> | Record<string, Uint8Array>"
        )]
        files: &JsValue,
        now: f64,
    ) -> Result<Self, Error> {
        TRACE_SINK.call_once(|| {
            // a sink already given is the one the lines go to
            let _ = trace::set_sink(Box::new(|text| console_log(&text.to_string())));
        });
        let files = files_of(files)?;
        let now = utc(now)?;
        Ok(Self {
            emulator: crate::emulator::Emulator::start(&args, files, now)?,
        })
    }

    /// A frame of the run, to the board time due by the page's clock
    /// reading `wall`, milliseconds (`performance.now()`, or the time
    /// `requestAnimationFrame` gives), at the run's speed, but no more
    /// than 50 ms of the clock's worth of board time or two intervals
    /// since the last frame, the rest owed to the next frames, and
    /// dropped past a second of it, a tab hidden a while, and said; at
    /// `max`, 20 ms of board time flat out, for the page to call again
    /// while its frame has time left.  The first frame, and the first
    /// after `setSpeed`, runs nothing: it starts the pacing.
    ///
    /// # Errors
    ///
    /// A reading that is no time, or a board that stalled or halted.
    pub fn frame(&mut self, wall: f64) -> Result<Frame, Error> {
        let step = self.emulator.frame(wall_of(wall)?)?;
        let seconds = self
            .emulator
            .run_time()
            .map_or(0.0, |time| time.as_secs_f64());
        Ok(Frame::of(step, seconds))
    }

    /// The run at `speed` from its next frame, kept across power cycles
    /// and resets: `"max"`, as fast as the page runs it, or a number of
    /// board seconds a second of the page's clock, as a string (`"1"`,
    /// `"2.5"`), as `--speed` takes it.  The pacing starts again from
    /// where the board is, so a slower speed does not catch up.
    ///
    /// # Errors
    ///
    /// A speed that is none.
    #[wasm_bindgen(js_name = setSpeed)]
    pub fn set_speed(&mut self, speed: &str) -> Result<(), Error> {
        self.emulator.set_speed(speed.parse()?)
    }

    /// The run's speed, as `setSpeed` takes it.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn speed(&self) -> String {
        self.emulator.speed().to_string()
    }

    /// The run flat out from its next frame until `target` holds, then
    /// at the speed set before: `"lock"`, the receiver locked to GPS, or
    /// a board time since the run's start, seconds, as a string, as
    /// `--fast-forward` takes it.  `setSpeed` cancels it.
    ///
    /// # Errors
    ///
    /// A target that is none, or a fast-forward the run cannot make.
    #[wasm_bindgen(js_name = fastForward)]
    pub fn fast_forward(&mut self, target: &str) -> Result<(), Error> {
        self.emulator.fast_forward(target.parse()?)
    }

    /// The fast-forward going canceled, the run back at the speed set
    /// before it.
    #[wasm_bindgen(js_name = cancelFastForward)]
    pub fn cancel_fast_forward(&mut self) {
        self.emulator.cancel_fast_forward();
    }

    /// Where the run's last fast-forward stands, `running`, `reached`,
    /// `canceled` or `gave-up`; undefined without one.
    #[wasm_bindgen(getter, js_name = fastForwardState)]
    #[must_use]
    pub fn fast_forward_state(&self) -> Option<String> {
        self.emulator
            .fast_forward_report()
            .map(|report| report.phase.as_str().to_owned())
    }

    /// Where the page's default sequence stands, with
    /// `--fast-forward-after-boot`: `boot`, `fast`, `locked`, `gave up`
    /// or `canceled`; undefined without it.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn sequence(&self) -> Option<String> {
        self.emulator
            .sequence()
            .map(|phase| phase.name().to_owned())
    }

    /// UTC at the page's clock's origin, milliseconds since 1970
    /// (`performance.timeOrigin`), which `frame`'s readings count from:
    /// the browser's clock, against which the receiver's is measured
    /// (`clockAhead`); `now` until it is given.
    ///
    /// # Errors
    ///
    /// A time that is none.
    #[wasm_bindgen(js_name = setClockOrigin)]
    pub fn set_clock_origin(&mut self, origin: f64) -> Result<(), Error> {
        self.emulator.set_clock_origin(utc(origin)?);
        Ok(())
    }

    /// How far the receiver's clock, the synthetic engine's start plus
    /// board time, is ahead of the browser's, the clock's origin plus
    /// the page's clock's latest reading, milliseconds; behind if
    /// negative; undefined once the run has failed.
    #[wasm_bindgen(getter, js_name = clockAhead)]
    #[must_use]
    pub fn clock_ahead(&mut self) -> Option<f64> {
        self.emulator
            .clock_ahead()
            .map(|ahead| ahead.as_secs_f64() * MILLISECONDS_PER_SECOND)
    }

    /// The synthetic engine's UTC at the run's start, milliseconds since
    /// 1970: `--gps-start`, or `now`, put early with
    /// `--fast-forward-after-boot`.
    #[wasm_bindgen(getter, js_name = gpsStart)]
    #[must_use]
    pub fn gps_start(&self) -> f64 {
        // milliseconds since 1970, far inside f64's exact integers
        self.emulator.gps_start().as_millisecond() as f64
    }

    /// The answer to the panel page's request: `method` (`GET`, `HEAD`,
    /// `POST`, or any other), `target`, its path and query, and `body`,
    /// a `Uint8Array` or nothing.
    ///
    /// # Errors
    ///
    /// A body that is not a `Uint8Array`.
    pub fn respond(
        &mut self,
        method: &str,
        target: &str,
        #[wasm_bindgen(unchecked_param_type = "Uint8Array | null | undefined")] body: &JsValue,
    ) -> Result<Answer, Error> {
        let request = Request {
            method: method_of(method),
            target: target.to_owned(),
            body: body_of(body)?,
        };
        Ok(self.emulator.respond(&request).into())
    }

    /// The EEPROM as it stands, its `cells` and whether it is
    /// `protected`, to keep and give a later run as the board file's
    /// EEPROM image and its `--eeprom-protected`; undefined once the run
    /// has failed.
    ///
    /// # Errors
    ///
    /// The EEPROM not on the board.
    pub fn eeprom(&mut self) -> Result<Option<Eeprom>, Error> {
        Ok(self.emulator.eeprom()?.map(|kept| Eeprom { kept }))
    }
}

/// The EEPROM as a run leaves it (Rust's `KeptEeprom`).
#[wasm_bindgen]
#[derive(Debug)]
pub struct Eeprom {
    /// Its cells and protection.
    kept: KeptEeprom,
}

#[wasm_bindgen]
impl Eeprom {
    /// Its cells, a `Uint8Array` of the part's 8 KiB.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn cells(&self) -> Vec<u8> {
        self.kept.cells.clone()
    }

    /// Whether its software data protection is on.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn protected(&self) -> bool {
        self.kept.protected
    }
}

/// What a frame left (Rust's `Step`), and the board time it left the
/// run at.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Whether the run goes on.
    running: bool,
    /// How far the board is behind the page's clock, milliseconds.
    behind: f64,
    /// The board time the frame's bound dropped, milliseconds.
    dropped: f64,
    /// Board time since the run's start, seconds.
    seconds: f64,
}

#[wasm_bindgen]
impl Frame {
    /// Whether the run goes on: false once its time is up or the board
    /// stopped it.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn running(&self) -> bool {
        self.running
    }

    /// How far the board is behind the page's clock, milliseconds, the
    /// time it owes: zero once it has caught up.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn behind(&self) -> f64 {
        self.behind
    }

    /// The board time due by the page's clock that the frame dropped,
    /// milliseconds: zero but for a frame that ran its most and owed
    /// more than a second of the page's clock, a page that cannot keep
    /// up at the run's speed or that was hidden.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn dropped(&self) -> f64 {
        self.dropped
    }

    /// Board time since the run's start, seconds, as `/state`'s
    /// `seconds`.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.seconds
    }
}

impl Frame {
    /// What `step` left, the run at `seconds` of board time.
    fn of(step: Step, seconds: f64) -> Self {
        let milliseconds = |time: Duration| time.as_secs_f64() * MILLISECONDS_PER_SECOND;
        match step {
            Step::Running { behind, dropped } => Self {
                running: true,
                behind: milliseconds(behind),
                dropped: milliseconds(dropped),
                seconds,
            },
            Step::Ended => Self {
                running: false,
                behind: 0.0,
                dropped: 0.0,
                seconds,
            },
        }
    }
}

/// An answer to the page (Rust's `Response`).
#[wasm_bindgen]
#[derive(Debug)]
pub struct Answer {
    /// The answer.
    response: Response,
}

#[wasm_bindgen]
impl Answer {
    /// The status code: 200, 400, 404, ...
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn status(&self) -> u16 {
        self.response.status.code()
    }

    /// The media type, `Content-Type`'s value.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn kind(&self) -> String {
        self.response.kind.to_owned()
    }

    /// The body.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn body(&self) -> String {
        self.response.body.clone()
    }

    /// The methods the path takes, `Allow`'s value, with a 405;
    /// undefined otherwise.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn allow(&self) -> Option<String> {
        self.response.allow().map(str::to_owned)
    }
}

impl From<Response> for Answer {
    fn from(response: Response) -> Self {
        Self { response }
    }
}

/// `method` as the page's routes tell methods apart: `GET` and `HEAD`
/// alike, `POST`, any other; in any case, as HTTP's methods are not.
fn method_of(method: &str) -> Method {
    match method {
        "GET" | "HEAD" => Method::Get,
        "POST" => Method::Post,
        _ => Method::Other,
    }
}

/// The page's clock reading `wall`, milliseconds, as a time since its
/// origin.
fn wall_of(wall: f64) -> Result<Duration, Error> {
    Duration::try_from_secs_f64(wall / MILLISECONDS_PER_SECOND).map_err(|_| Error::Wall(wall))
}

/// UTC `milliseconds` since 1970.
fn utc(milliseconds: f64) -> Result<jiff::Timestamp, Error> {
    if !milliseconds.is_finite() {
        return Err(Error::Utc(milliseconds));
    }
    // a finite reading, whole milliseconds; jiff refuses one past its range
    jiff::Timestamp::from_millisecond(milliseconds as i64).map_err(|_| Error::Utc(milliseconds))
}

#[cfg(test)]
mod tests {
    use smartclock::http::Method;

    use super::method_of;
    use super::utc;
    use super::wall_of;

    #[test]
    fn a_method_is_its_case_and_head_is_a_get() {
        assert_eq!(method_of("GET"), Method::Get);
        assert_eq!(method_of("HEAD"), Method::Get);
        assert_eq!(method_of("POST"), Method::Post);
        assert_eq!(method_of("post"), Method::Other);
        assert_eq!(method_of("PUT"), Method::Other);
    }

    #[test]
    fn a_clock_reading_is_a_finite_time_not_before_its_origin() {
        assert_eq!(
            wall_of(1500.0).expect("a time"),
            std::time::Duration::from_millis(1500)
        );
        for wall in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(wall_of(wall).is_err(), "{wall}");
        }
        assert!(utc(1_792_670_400_000.0).is_ok());
        assert!(utc(f64::NAN).is_err());
        assert!(utc(1e300).is_err());
    }
}
