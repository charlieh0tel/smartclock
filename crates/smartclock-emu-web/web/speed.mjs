// The browser build's speed (docs/emulator.md, "In a browser"): a
// display frame's work at the run's speed (`runFrames`), the speed the
// run achieves and whether the page keeps up (`Gauge`), and where the
// receiver's clock stands against this browser's once the page's
// default sequence (crates/smartclock-emu-web/src/sequence.rs) has put
// the synthetic engine's start early and fast-forwarded the run.  No
// document here: loader.mjs draws it, and Node's test
// (tests/node.test.mjs) runs it on the module.

// The speed the page's frames go flat out at, as the run names it.
export const MAX = "max";

// How long a display frame may run the board flat out, milliseconds of
// the page's clock: most of a 60 Hz frame, the rest left to draw it.
const FLAT_OUT_WORK_MS = 12;

// The window the achieved speed is measured over, milliseconds of the
// page's clock.
const GAUGE_WINDOW_MS = 1000;
// A gap between display frames past which the page is taken to have
// been hidden, milliseconds: the time a hidden page drops is not a page
// that cannot keep up.
const HIDDEN_GAP_MS = 1000;

const MILLISECONDS_PER_SECOND = 1000;

// The receiver's clock less this browser's, milliseconds: the
// synthetic engine's UTC is its `start`, milliseconds since 1970, plus
// the board's `seconds`; this browser's, `now`, milliseconds since 1970.
export function ahead(start, seconds, now) {
  return start + seconds * MILLISECONDS_PER_SECOND - now;
}

// How far past the half second between two whole ones the receiver's
// clock must stand before the note moves to the other, seconds: the
// board's frames put it a frame either way, which would flip the note.
const CLOCK_HYSTERESIS_S = 0.25;

// How the receiver's clock stands against this browser's, in words, to
// the whole second, which moves only CLOCK_HYSTERESIS_S past the half.
export class ClockNote {
  constructor() {
    // the whole seconds ahead shown, null before the first
    this.shown = null;
  }

  // The note for the receiver's clock `ahead` milliseconds of this
  // browser's.
  text(ahead) {
    const exact = ahead / MILLISECONDS_PER_SECOND;
    if (this.shown === null || Math.abs(exact - this.shown) > 0.5 + CLOCK_HYSTERESIS_S) {
      this.shown = Math.round(exact);
    }
    const seconds = Math.abs(this.shown);
    if (seconds === 0) return "the receiver's clock on this browser's";
    return `the receiver's clock ${seconds} s ${this.shown > 0 ? "ahead of" : "behind"} this browser's`;
  }
}

// A display frame's work for `emulator` at the page's clock reading
// `time`, milliseconds: one frame, or flat out (`flatOut`) frames until
// FLAT_OUT_WORK_MS of `now`, a clock in milliseconds, has gone.
// Whether the run goes on, the board time its frames dropped,
// milliseconds, the page's clock the board owes after them,
// milliseconds, and the board's seconds since the run's start.
export function runFrames(emulator, time, flatOut, now) {
  const until = now() + FLAT_OUT_WORK_MS;
  let running;
  let dropped = 0;
  let owed;
  let seconds;
  do {
    const frame = emulator.frame(time);
    try {
      running = frame.running;
      dropped += frame.dropped;
      owed = frame.behind;
      seconds = frame.seconds;
    } finally {
      frame.free();
    }
  } while (running && flatOut && now() < until);
  return { running, dropped, owed, seconds };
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

// The default sequence's phases, as the run's `sequence` names them.
export const BOOT = "boot";
export const FAST = "fast";
export const CATCHING_UP = "catching up";
export const WAITING = "waiting";
export const LOCKED = "locked";
export const GAVE_UP = "gave up";
export const BEHIND = "behind";
export const CANCELED = "canceled";

// Whether the sequence in `phase` still sets the speed.
export function active(phase) {
  return phase === BOOT || phase === FAST || phase === CATCHING_UP || phase === WAITING;
}
