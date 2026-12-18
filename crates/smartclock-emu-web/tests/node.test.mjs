// The browser's module in Node (`make test-emulator-web`): the static
// build's bindings, through their Node entry, which instantiates the
// module a browser runs, boot the 58503A from the build's files to its
// prompt, and its console, asked through `respond` as the panel page
// asks, answers `*IDN?`.  The page's clock is the test's, going a frame's
// most at a time, so the board runs as fast as Node runs it.  The speed
// the page sets is honored, and the page's default sequence
// (`--fast-forward-after-boot`, src/sequence.rs), on the wall's clock as
// a page runs it, boots at real time through the banner, fast-forwards
// to the lock, catches the receiver's clock up to Node's and goes back
// to real time; on hosts of several speeds, the page's clock driven by
// hand, and with a lock earlier and later than the start was put early
// for, it ends on the browser's clock, and a host too slow gives the
// catch-up up; a speed the page posts, the one going too, takes over
// from it, during the catch-up too, and a fast-forward asked by hand
// after a power cycle runs until a speed is set.  EMULATOR_WEB names
// the static build.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

const ROOT = process.env.EMULATOR_WEB ?? assert.fail("EMULATOR_WEB names the static build");
const { Emulator } = await import(pathToFileURL(join(ROOT, "pkg/node.mjs")));
const speed = await import(pathToFileURL(join(ROOT, "speed.mjs")));

// The files the loader gives the run, at their paths in the build.
const IMAGE = "third_party/firmware/images/58503a-3704.bin";
const DUMP = "third_party/firmware/images/eeprom/58503a-3710A01056-eeprom.bin";
const FILES = ["boards/58503a.toml", IMAGE, DUMP];
// The AT28C64B's cells, bytes.
const EEPROM_BYTES = 8192;
// UTC as the run starts, milliseconds since 1970.
const START = Date.parse("2026-10-22T12:00:00Z");
// How far the test's clock goes a frame, milliseconds: the most a frame
// runs.
const FRAME_MS = 50;
// The most board time the test waits for anything, milliseconds.
const LIMIT_MS = 20_000;
const CLIENT = "node";
// What the run puts the engine's start early by: the board time the
// banner's scroll is expected to end at (src/sequence.rs,
// EXPECTED_SCROLL), the 58503A's expected lock (smartclock-emu's
// mc683xx/lock.rs) and the speed a fast-forward is expected to reach
// (fast_forward.rs, EXPECTED_SPEED); and how far from the first two a
// run may end them, board seconds: the scroll's end, a frame's worth at
// real time; the lock, the sky's.
const EXPECTED_SCROLL_S = 12;
const EXPECTED_LOCK_S = 132;
// How much later than expected the start is put early for a lock to
// come besides (src/sequence.rs, LOCK_MARGIN), board seconds.
const LOCK_MARGIN_S = 15;
const SCROLL_TOLERANCE_S = 2;
const LOCK_TOLERANCE_S = 10;
// The 58503A's banner, as the display shows it.
const BANNER = "HP 58503A";
// The lamp that says the receiver has locked, as /state names it.
const LOCK_LAMP = "gps_lock";
// How far the receiver's displayed UTC may be from where the set-back
// and the board time it ran put it, seconds: the display's whole second,
// a second's update, and a frame.
const CLOCK_SLACK_S = 2;
// As the page's display frames come, 60 a second, milliseconds.
const DISPLAY_FRAME_MS = 1000 / 60;
// The most display frames the test waits for the display's UTC after
// the lock: ten seconds' at real time.
const SHOWN_FRAMES = 600;
// The most wall time the sequence is given, milliseconds.
const SEQUENCE_LIMIT_MS = 120_000;
const MILLISECONDS_PER_SECOND = 1000;

const files = () => new Map(FILES.map((path) => [path, new Uint8Array(readFileSync(join(ROOT, path)))]));

// The answer to `method` on `target`, which must be a 200: its body.
function ask(emulator, method, target, body) {
  const answer = emulator.respond(method, target, body);
  try {
    assert.equal(answer.status, 200, `${target}: ${answer.body}`);
    return answer.body;
  } finally {
    answer.free();
  }
}

const console_ = (emulator) => JSON.parse(ask(emulator, "GET", `/console?since=0&client=${CLIENT}`));

// Frames run, the clock `clock.wall` going FRAME_MS a frame, until the
// console has `text`.
function framesUntil(emulator, clock, text) {
  for (const end = clock.wall + LIMIT_MS; clock.wall < end; ) {
    clock.wall += FRAME_MS;
    const frame = emulator.frame(clock.wall);
    const running = frame.running;
    frame.free();
    assert.ok(running, "the run goes on");
    if (console_(emulator).text.includes(text)) return;
  }
  assert.fail(`no ${JSON.stringify(text)} on the console: ${console_(emulator).text}`);
}

test("the 58503A boots in Node and answers its identity through respond", () => {
  const emulator = new Emulator([IMAGE], files(), START);
  try {
    const clock = { wall: 0 };
    const started = performance.now();
    framesUntil(emulator, clock, "scpi > ");
    assert.equal(ask(emulator, "POST", `/console?client=${CLIENT}`, new TextEncoder().encode("*IDN?")), "queued\n");
    framesUntil(emulator, clock, "HEWLETT-PACKARD,58503A,3710A01056");
    const seconds = (performance.now() - started) / 1000;
    console.log(`board ${(clock.wall / 1000).toFixed(2)} s in ${seconds.toFixed(2)} s of Node's`);
    const kept = emulator.eeprom();
    try {
      assert.ok(kept.cells instanceof Uint8Array && kept.cells.length === EEPROM_BYTES, "the EEPROM's cells");
      assert.equal(kept.protected, false);
    } finally {
      kept.free();
    }
  } finally {
    emulator.free();
  }
});

test("the EEPROM kept starts the next run, its cells the image and its protection an argument", () => {
  const cells = new Uint8Array(16).fill(0x5a);
  const given = files();
  given.set(DUMP, cells);
  const emulator = new Emulator([IMAGE, "--eeprom-protected", "true"], given, START);
  try {
    const kept = emulator.eeprom();
    try {
      assert.deepEqual(kept.cells.subarray(0, cells.length), cells);
      assert.equal(kept.protected, true);
    } finally {
      kept.free();
    }
  } finally {
    emulator.free();
  }
});

test("what JavaScript passes is checked, and refused with a message", () => {
  assert.throws(() => new Emulator([IMAGE], 7, START), /neither a Map nor an object/);
  assert.throws(
    () => new Emulator([IMAGE], new Map([[IMAGE, [1, 2]]]), START),
    /is not a Uint8Array/,
  );
  assert.throws(() => new Emulator([IMAGE], new Map(), START), /not among the files given/);
  assert.throws(() => new Emulator(["--bogus"], files(), START), /--bogus/);
  assert.throws(() => new Emulator([IMAGE], files(), Number.NaN), /no UTC reading/);
  const emulator = new Emulator([IMAGE], files(), START);
  try {
    assert.throws(() => emulator.frame(-1), /no clock reading/);
    assert.throws(() => emulator.respond("POST", "/console", "a string"), /not a Uint8Array but a string/);
    const answer = emulator.respond("PUT", "/state");
    assert.equal(answer.status, 405);
    assert.equal(answer.allow, "GET, HEAD");
    answer.free();
  } finally {
    emulator.free();
  }
});

test("the speed the page sets is the run's, a frame's bound scaled with it and what it owes said", () => {
  const emulator = new Emulator([IMAGE], files(), START);
  try {
    assert.equal(emulator.speed, "1");
    assert.throws(() => emulator.setSpeed("fast"), /no speed "fast"/);
    assert.throws(() => emulator.setSpeed("0"), /above 0/);
    assert.throws(() => emulator.setSpeed("1000000"), /at most 59/);
    emulator.setSpeed("2");
    assert.equal(emulator.speed, "2");
    const frame = (wall) => {
      const frame = emulator.frame(wall);
      try {
        return { dropped: frame.dropped, owed: frame.behind, seconds: frame.seconds };
      } finally {
        frame.free();
      }
    };
    assert.deepEqual(frame(0), { dropped: 0, owed: 0, seconds: 0 }, "the first frame starts the pacing");
    // two intervals' worth at twice real time
    assert.deepEqual(frame(80), { dropped: 0, owed: 0, seconds: 0.16 });
    // two 100 ms intervals' worth, the rest owed
    assert.deepEqual(frame(1080), { dropped: 0, owed: 800, seconds: 0.56 });
    emulator.setSpeed("max");
    assert.equal(frame(1080).seconds, 0.58, "20 ms flat out, the clock standing still");
  } finally {
    emulator.free();
  }
});

test("the gauge measures the speed achieved and the time dropped, not a hidden page's", () => {
  const gauge = new speed.Gauge();
  assert.equal(gauge.achieved, null);
  for (let wall = 0; wall <= 1000; wall += 100) gauge.add(wall, wall / 100, 0);
  assert.equal(gauge.achieved, 10);
  assert.equal(gauge.dropping, false);
  gauge.add(1100, 11, 5);
  assert.equal(gauge.dropping, true);
  // back after a hidden while: what it dropped is not counted
  gauge.add(9000, 12, 7000);
  assert.equal(gauge.dropping, false);
  assert.equal(gauge.achieved, null);
});

test("the clock note moves to another whole second only past a quarter second beyond the half", () => {
  const note = new speed.ClockNote();
  assert.equal(note.text(-400), "the receiver's clock on this browser's");
  assert.equal(note.text(-600), "the receiver's clock on this browser's", "within the hysteresis");
  assert.equal(note.text(-700), "the receiver's clock on this browser's");
  assert.equal(note.text(-800), "the receiver's clock 1 s behind this browser's");
  assert.equal(note.text(-300), "the receiver's clock 1 s behind this browser's", "within it again");
  assert.equal(note.text(-200), "the receiver's clock on this browser's");
  assert.equal(note.text(2600), "the receiver's clock 3 s ahead of this browser's");
});

// The next display frame, as requestAnimationFrame gives it: on the
// display's beat from `origin`, the time a frame's work took counted.
function displayFrame(origin) {
  const time = performance.now() - origin;
  const next = Math.ceil(time / DISPLAY_FRAME_MS) * DISPLAY_FRAME_MS;
  return new Promise((resolve) => setTimeout(resolve, next - time));
}

// The run's /state.
function stateOf(emulator) {
  const answer = emulator.respond("GET", "/state");
  try {
    return JSON.parse(answer.body);
  } finally {
    answer.free();
  }
}

test("the default sequence boots at real time, fast-forwards to the lock, and goes back to real time", async () => {
  const started = Date.now();
  const emulator = new Emulator([IMAGE, "--fast-forward-after-boot"], files(), started);
  const start = emulator.gpsStart;
  // the board time each phase was first seen at, and the wall's
  const seen = {};
  const origin = performance.now();
  try {
    assert.equal(emulator.sequence, speed.BOOT);
    for (let seconds = 0; speed.active(emulator.sequence); ) {
      const time = performance.now() - origin;
      assert.ok(time < SEQUENCE_LIMIT_MS, `the sequence still ${emulator.sequence} at board time ${seconds} s`);
      const before = emulator.sequence;
      const frames = speed.runFrames(emulator, time, emulator.speed === speed.MAX, () => performance.now());
      assert.ok(frames.running, "the run goes on");
      seconds = frames.seconds;
      if (before === speed.BOOT && stateOf(emulator).display?.text === BANNER) seen.banner ??= seconds;
      if (emulator.sequence !== before) {
        seen[emulator.sequence] = { board: seconds, wall: time / MILLISECONDS_PER_SECOND };
      }
      await displayFrame(origin);
    }
    assert.equal(emulator.sequence, speed.LOCKED);
    // the lock came in the fast-forward, or at real time after the
    // receiver's clock had come to Node's
    const reached = seen[speed.CATCHING_UP] ? "reached" : "canceled";
    assert.equal(emulator.fastForwardState, reached);
    assert.equal(emulator.speed, "1", "real time after the lock");
    const lamps = stateOf(emulator).indicators.filter((indicator) => indicator.bank === "lamp" && indicator.lit);
    assert.ok(lamps.some((lamp) => lamp.name === LOCK_LAMP), JSON.stringify(lamps));
    // the receiver's display after the lock: UTC, hh:mm:ss, against Node's
    let shown;
    let shownAt;
    for (let frames = 0; !shown; frames += 1) {
      assert.ok(frames < SHOWN_FRAMES, "the display shows UTC");
      const frame = emulator.frame(performance.now() - origin);
      shownAt = frame.seconds;
      frame.free();
      shown = /^UTC (\d\d):(\d\d):(\d\d)$/.exec(stateOf(emulator).display?.text ?? "");
      if (!shown) await displayFrame(origin);
    }
    const now = new Date();
    const [hours, minutes, seconds] = shown.slice(1).map(Number);
    const displayed = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate(), hours, minutes, seconds);
    // within a half day of Node's, as UTC's day turns
    const halfDay = 12 * 60 * 60 * MILLISECONDS_PER_SECOND;
    const off = ((((displayed - now.getTime() + halfDay) % (2 * halfDay)) + 2 * halfDay) % (2 * halfDay)) - halfDay;
    const fast = seen[speed.FAST];
    const locked = seen[speed.CATCHING_UP] ?? seen[speed.LOCKED];
    const onTime = seen[speed.LOCKED];
    assert.ok(seen.banner < fast.board, "the banner shown before the fast-forward");
    const maxSpeed = (locked.board - fast.board) / (locked.wall - fast.wall);
    const ahead = speed.ahead(start, locked.board, started + locked.wall * MILLISECONDS_PER_SECOND) / MILLISECONDS_PER_SECOND;
    console.log(
      `scroll over at board ${fast.board.toFixed(1)} s, wall ${fast.wall.toFixed(1)} s; ` +
        `locked at board ${locked.board.toFixed(1)} s, wall ${locked.wall.toFixed(1)} s, ` +
        `max ${maxSpeed.toFixed(1)}x; the receiver's clock ${ahead.toFixed(1)} s ahead of Node's at the lock, ` +
        `on it at wall ${onTime.wall.toFixed(1)} s, its display ${(off / MILLISECONDS_PER_SECOND).toFixed(1)} s after`,
    );
    // the expectations the engine's start is put early by, to a run
    assert.ok(Math.abs(fast.board - EXPECTED_SCROLL_S) < SCROLL_TOLERANCE_S, `scroll over at ${fast.board}`);
    assert.ok(Math.abs(locked.board - EXPECTED_LOCK_S) < LOCK_TOLERANCE_S, `locked at ${locked.board}`);
    // the start put early by what a host of unbounded speed gains and
    // the margin, to the second
    const early = (started - start) / MILLISECONDS_PER_SECOND;
    const expectedEarly = EXPECTED_LOCK_S - EXPECTED_SCROLL_S + LOCK_MARGIN_S;
    assert.ok(Math.abs(early - expectedEarly) <= 1, `put early by ${early} s`);
    // the receiver's clock where the set-back and the board time it ran
    // in the wall time measured put it, whatever speed the host reached:
    // its displayed UTC against the engine's at the board time shown
    const predicted = speed.ahead(start, shownAt, now.getTime()) / MILLISECONDS_PER_SECOND;
    assert.ok(
      Math.abs(off / MILLISECONDS_PER_SECOND - predicted) < CLOCK_SLACK_S,
      `the display ${off} ms off, ${predicted} s predicted`,
    );
  } finally {
    emulator.free();
  }
});

// How close to Node's clock the receiver's must end, milliseconds: the
// sequence lands it on the browser's to the run's own rounding, the
// page's clock and the engine's start whole milliseconds each.
const ON_CLOCK_MS = 3;
// The display frames run at real time after the sequence ends, before
// the receiver's clock is read.
const SETTLE_FRAMES = 10;
// The most of the page's clock a driven sequence is given, seconds.
const DRIVEN_LIMIT_S = 1000;

// The default sequence run on a host that runs the board `host` times
// real time flat out, its page's clock driven by hand: a flat-out frame
// takes its board time over `host` of the clock, one at real time a
// display frame.  The clock's origin is `shift` milliseconds after the
// run's `now`, as a lock that much earlier than expected would leave it
// (positive) or later (negative); `during(emulator, phase)` is called
// after each frame.  The phases seen in order, the page's clock at the
// end, seconds, and the receiver's clock then ahead of the browser's,
// milliseconds.
function driven(host, shift = 0, during = () => {}) {
  const emulator = new Emulator([IMAGE, "--fast-forward-after-boot"], files(), START);
  try {
    emulator.setClockOrigin(START + shift);
    const phases = [emulator.sequence];
    let wall = 0;
    let seconds = 0;
    const step = () => {
      const max = emulator.speed === speed.MAX;
      const frame = emulator.frame(wall);
      const ran = frame.seconds - seconds;
      seconds = frame.seconds;
      assert.ok(frame.running, "the run goes on");
      frame.free();
      wall += max ? (ran * MILLISECONDS_PER_SECOND) / host : DISPLAY_FRAME_MS;
      if (phases.at(-1) !== emulator.sequence) phases.push(emulator.sequence);
      during(emulator, emulator.sequence);
    };
    while (speed.active(emulator.sequence)) {
      assert.ok(wall < DRIVEN_LIMIT_S * MILLISECONDS_PER_SECOND, `still ${emulator.sequence} at board ${seconds} s`);
      step();
    }
    for (let frame = 0; frame < SETTLE_FRAMES; frame += 1) step();
    return { phases, wall: wall / MILLISECONDS_PER_SECOND, ahead: emulator.clockAhead, emulator };
  } catch (error) {
    emulator.free();
    throw error;
  }
}

for (const host of [3, 6, 12, 30]) {
  test(`on a host of ${host}x the sequence locks, then runs flat out until the receiver's clock is the browser's`, () => {
    const { phases, wall, ahead, emulator } = driven(host);
    try {
      console.log(`${host}x: ${phases.join(", ")}; on the browser's clock at ${wall.toFixed(1)} s, ${ahead.toFixed(3)} ms ahead`);
      assert.deepEqual(phases, [speed.BOOT, speed.FAST, speed.CATCHING_UP, speed.LOCKED]);
      assert.ok(Math.abs(ahead) <= ON_CLOCK_MS, `${ahead} ms ahead`);
      assert.equal(emulator.speed, "1");
    } finally {
      emulator.free();
    }
  });
}

test("a lock earlier than the start was put early for only makes the catch-up longer", () => {
  const { phases, ahead, emulator } = driven(12, 30 * MILLISECONDS_PER_SECOND);
  try {
    assert.deepEqual(phases, [speed.BOOT, speed.FAST, speed.CATCHING_UP, speed.LOCKED]);
    assert.ok(Math.abs(ahead) <= ON_CLOCK_MS, `${ahead} ms ahead`);
  } finally {
    emulator.free();
  }
});

test("a lock later than the start was put early for comes at real time, the clock on the browser's first", () => {
  const { phases, ahead, emulator } = driven(30, -30 * MILLISECONDS_PER_SECOND);
  try {
    assert.deepEqual(phases, [speed.BOOT, speed.FAST, speed.WAITING, speed.LOCKED]);
    assert.ok(Math.abs(ahead) <= ON_CLOCK_MS, `${ahead} ms ahead`);
    assert.equal(emulator.fastForwardState, "canceled");
    const lamps = stateOf(emulator).indicators.filter((indicator) => indicator.bank === "lamp" && indicator.lit);
    assert.ok(lamps.some((lamp) => lamp.name === LOCK_LAMP), JSON.stringify(lamps));
  } finally {
    emulator.free();
  }
});

test("a host that cannot run faster than real time gives the catch-up up, behind", () => {
  const { phases, ahead, emulator } = driven(0.9);
  try {
    assert.deepEqual(phases, [speed.BOOT, speed.FAST, speed.CATCHING_UP, speed.BEHIND]);
    assert.ok(ahead < -MILLISECONDS_PER_SECOND, `${ahead} ms ahead`);
    assert.equal(emulator.speed, "1");
  } finally {
    emulator.free();
  }
});

test("a speed chosen during the catch-up takes over from it", () => {
  let posted = false;
  const { phases, emulator } = driven(12, 0, (emulator, phase) => {
    if (phase === speed.CATCHING_UP && !posted) {
      posted = true;
      assert.equal(ask(emulator, "POST", "/speed?value=2"), "queued\n");
    }
  });
  try {
    assert.deepEqual(phases, [speed.BOOT, speed.FAST, speed.CATCHING_UP, speed.CANCELED]);
    assert.equal(emulator.speed, "2");
  } finally {
    emulator.free();
  }
});

test("a speed the page posts takes over from the default sequence, the one it shows too", () => {
  const emulator = new Emulator([IMAGE, "--fast-forward-after-boot"], files(), START);
  try {
    assert.equal(emulator.sequence, speed.BOOT);
    emulator.frame(0).free();
    assert.equal(stateOf(emulator).run.automatic, true, "the speed shown as automatic");
    assert.equal(ask(emulator, "POST", "/speed?value=1"), "queued\n");
    assert.equal(emulator.sequence, speed.CANCELED);
    emulator.frame(FRAME_MS).free();
    assert.equal(emulator.speed, "1");
    assert.equal(emulator.fastForwardState, undefined, "no fast-forward started");
  } finally {
    emulator.free();
  }
});

test("a fast-forward asked by hand after a power cycle runs until a speed is set", () => {
  const emulator = new Emulator([IMAGE], files(), START);
  try {
    assert.equal(emulator.sequence, undefined, "no default sequence without the option");
    let wall = 0;
    const frame = () => {
      wall += FRAME_MS;
      emulator.frame(wall).free();
    };
    frame();
    assert.equal(ask(emulator, "POST", "/event?name=power-cycle"), "queued\n");
    frame();
    assert.equal(ask(emulator, "POST", "/fast-forward?to=lock"), "queued\n");
    frame();
    assert.equal(emulator.fastForwardState, "running");
    assert.equal(emulator.speed, speed.MAX);
    frame();
    assert.equal(stateOf(emulator).run.fast_forward.state, "running");
    emulator.setSpeed("2");
    assert.equal(emulator.fastForwardState, "canceled");
    assert.equal(emulator.speed, "2");
    assert.throws(() => emulator.fastForward("soon"), /no fast-forward to "soon"/);
  } finally {
    emulator.free();
  }
});
