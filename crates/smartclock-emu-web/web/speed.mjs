// The browser build's speed (docs/emulator.md, "In a browser"): a
// display frame's work at the run's speed (`runFrames`), the speed
// the run achieves and whether the page keeps up (`Gauge`), and the
// page's default sequence (`FastForward`): the 58503A's power-up at
// real time, through the lamp test and the banner's scroll, then the
// warm-up skipped and the run flat out until the GPS Lock lamp lights,
// then real time again, the synthetic engine started early
// (`gpsStart`) so that the receiver's clock is near this browser's when
// the fast-forward ends.  No document here: loader.mjs draws it, and
// Node's test (tests/node.test.mjs) runs it on the module.

// The speeds the page offers, as `setSpeed` takes them.
export const SPEEDS = ["1", "2", "5", "10", "max"];
export const REAL_TIME = "1";
export const MAX = "max";

// How long a display frame may run the board flat out, milliseconds of
// the page's clock: most of a 60 Hz frame, the rest left to draw it.
const FLAT_OUT_WORK_MS = 12;

// How often the default sequence looks at the run, milliseconds of the
// page's clock.
export const SEQUENCE_EVERY_MS = 100;

// The window the achieved speed is measured over, milliseconds of the
// page's clock.
const GAUGE_WINDOW_MS = 1000;
// A gap between display frames past which the page is taken to have
// been hidden, milliseconds: the time a hidden page drops is not a page
// that cannot keep up.
const HIDDEN_GAP_MS = 1000;

// The 58503A's power-up as /state shows it (docs/emulator.md, "What
// the boot shows"): the lamp test, every lamp lit then out, then `HP`
// scrolling in to this banner, which gives way to the next text, `OCXO
// WARM UP`: the scroll is over when the display leaves the banner.
export const BANNER = "HP 58503A";
// The most board time the boot is shown at real time, seconds, should
// the banner never give way: past where it does.
const SCROLL_LIMIT_S = 30;
// The lamp that says the receiver has locked, as /state names it.
export const LOCK_LAMP = "gps_lock";
// The most board time the run goes flat out for the lock, seconds,
// before it goes back to real time without it.
const LOCK_LIMIT_S = 1800;

// What the synthetic engine's start is put early by: the board time the
// sequence is expected to end at, seconds (the scroll's end, then the
// lock with the warm-up skipped there), and the speed `max` is expected
// to reach, board seconds a second; tests/node.test.mjs holds the first
// two to a run.
export const EXPECTED_SCROLL_S = 12;
export const EXPECTED_LOCK_S = 132;
export const EXPECTED_MAX_SPEED = 12;
const MILLISECONDS_PER_SECOND = 1000;
const SECONDS_PER_MINUTE = 60;

// The wall time the sequence is expected to take, seconds: the boot at
// real time, the rest at `EXPECTED_MAX_SPEED`.
export function expectedWallSeconds() {
  return EXPECTED_SCROLL_S + (EXPECTED_LOCK_S - EXPECTED_SCROLL_S) / EXPECTED_MAX_SPEED;
}

// The synthetic engine's start for a run started at UTC `now`,
// milliseconds since 1970, as `--gps-start` takes it, to the second:
// early by the board time the sequence is expected to gain on the
// wall's, so that its UTC, the start plus board seconds, is the wall's
// when the sequence ends as expected.
export function gpsStart(now) {
  const early = (EXPECTED_LOCK_S - expectedWallSeconds()) * MILLISECONDS_PER_SECOND;
  return new Date(now - early).toISOString().replace(/\.\d+Z$/, "Z");
}

// `seconds` as minutes and seconds, `2:12`.
export function clock(seconds) {
  const whole = Math.floor(seconds);
  const minutes = Math.floor(whole / SECONDS_PER_MINUTE);
  return `${minutes}:${String(whole % SECONDS_PER_MINUTE).padStart(2, "0")}`;
}

// The receiver's clock less this browser's, milliseconds: the
// synthetic engine's UTC is its `start`, as `--gps-start` takes it, plus
// the board's `seconds`; this browser's, `now`, milliseconds since 1970.
export function ahead(start, seconds, now) {
  return Date.parse(start) + seconds * MILLISECONDS_PER_SECOND - now;
}

// How the receiver's clock stands against this browser's, `ahead`
// milliseconds, in words.
export function clockNote(ahead) {
  const seconds = Math.round(Math.abs(ahead) / MILLISECONDS_PER_SECOND);
  if (seconds === 0) return "the receiver's clock on this browser's";
  return `the receiver's clock ${seconds} s ${ahead > 0 ? "ahead of" : "behind"} this browser's`;
}

// A display frame's work for `emulator` at the page's clock reading
// `time`, milliseconds: one frame, or flat out (`flatOut`) frames until
// FLAT_OUT_WORK_MS of `now`, a clock in milliseconds, has gone.
// Whether the run goes on, the board time its frames dropped,
// milliseconds, and the board's seconds since the run's start.
export function runFrames(emulator, time, flatOut, now) {
  const until = now() + FLAT_OUT_WORK_MS;
  let running;
  let dropped = 0;
  let seconds;
  do {
    const frame = emulator.frame(time);
    try {
      running = frame.running;
      dropped += frame.dropped;
      seconds = frame.seconds;
    } finally {
      frame.free();
    }
  } while (running && flatOut && now() < until);
  return { running, dropped, seconds };
}

// The speed the run achieves, board seconds a second of the page's
// clock over the last GAUGE_WINDOW_MS, and whether its frames dropped
// board time in it: a page that cannot keep up.
export class Gauge {
  constructor() {
    // { wall, seconds, dropped } a display frame, oldest first
    this.samples = [];
  }

  // A display frame's: the page's clock `wall`, milliseconds, the
  // board's `seconds`, and the board time it dropped, milliseconds.  A
  // gap a hidden page leaves, or a run started again, starts the window
  // again, the time it dropped not counted.
  add(wall, seconds, dropped) {
    const last = this.samples.at(-1);
    if (last && (wall - last.wall > HIDDEN_GAP_MS || seconds < last.seconds)) this.samples = [];
    this.samples.push({ wall, seconds, dropped: this.samples.length > 0 ? dropped : 0 });
    while (this.samples.length > 2 && wall - this.samples[1].wall >= GAUGE_WINDOW_MS) this.samples.shift();
  }

  // Board seconds a second of the page's clock, or null before a
  // window has gone.
  get achieved() {
    const [first, last] = [this.samples[0], this.samples.at(-1)];
    if (!first || last.wall - first.wall < GAUGE_WINDOW_MS / 2) return null;
    return ((last.seconds - first.seconds) * MILLISECONDS_PER_SECOND) / (last.wall - first.wall);
  }

  // Whether a frame in the window dropped board time.
  get dropping() {
    return this.samples.some((sample) => sample.dropped > 0);
  }
}

// The default sequence's phases.
export const BOOT = "boot";
export const FAST = "fast";
export const LOCKED = "locked";
export const GAVE_UP = "gave up";
export const CANCELED = "canceled";

// The page's default sequence for a run it starts: the boot at real
// time until the banner's scroll is over, then the warm-up skipped and
// the run at `max` until the lock lamp lights, then real time.  `run`
// sets the run's speed (`setSpeed(speed)`) and takes a control
// (`post(name)`); `look(state)`, /state's, moves it on.
export class FastForward {
  constructor(run) {
    this.run = run;
    this.phase = BOOT;
    // whether the display has shown the banner
    this.banner = false;
    // board seconds where the fast-forward started and ended
    this.from = null;
    this.to = null;
  }

  // Whether it still sets the speed.
  get active() {
    return this.phase === BOOT || this.phase === FAST;
  }

  // The run's `state`, /state's: the next phase when it is due.
  look(state) {
    const text = state.display?.text ?? "";
    if (this.phase === BOOT) {
      this.banner ||= text === BANNER;
      if ((this.banner && text !== BANNER) || state.seconds >= SCROLL_LIMIT_S) {
        if (state.controls?.warming) this.run.post("skip-warm-up");
        this.run.setSpeed(MAX);
        this.phase = FAST;
        this.from = state.seconds;
      }
    } else if (this.phase === FAST) {
      const locked = state.indicators.some(
        (indicator) => indicator.bank === "lamp" && indicator.name === LOCK_LAMP && indicator.lit,
      );
      if (locked || state.seconds >= LOCK_LIMIT_S) {
        this.run.setSpeed(REAL_TIME);
        this.phase = locked ? LOCKED : GAVE_UP;
        this.to = state.seconds;
      }
    }
  }

  // The visitor took over: the sequence sets the speed no more.
  cancel() {
    if (this.active) this.phase = CANCELED;
  }

  // What the page says of it at the board's `seconds`.
  note(seconds) {
    switch (this.phase) {
      case BOOT:
        return "power-up at real time, then fast-forward to lock";
      case FAST:
        return `fast-forwarding to lock: board time ${clock(seconds)}`;
      case LOCKED:
        return `fast-forwarded to the lock at board time ${clock(this.to)}`;
      case GAVE_UP:
        return `no lock by board time ${clock(this.to)}: fast-forward stopped`;
      default:
        return "fast-forward stopped";
    }
  }
}
