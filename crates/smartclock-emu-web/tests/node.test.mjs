// The browser's module in Node (`make test-emulator-web`): the static
// build's bindings, through their Node entry, which instantiates the
// module a browser runs, boot the 58503A from the build's files to its
// prompt, and its console, asked through `respond` as the panel page
// asks, answers `*IDN?`.  The page's clock is the test's, going a frame's
// most at a time, so the board runs as fast as Node runs it.  The speed
// the page sets is honored, and the page's default sequence (speed.mjs),
// on the wall's clock as a page runs it, boots at real time through the
// banner, fast-forwards to the lock, and goes back to real time, the
// receiver's clock near Node's.  EMULATOR_WEB names the static build.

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
// How far from the expectations speed.mjs puts the engine's start early
// by a run may lock, board seconds: the scroll's end, a look's worth at
// real time; the lock, the looks' worth flat out and the sky's.
const SCROLL_TOLERANCE_S = 2;
const LOCK_TOLERANCE_S = 10;
// How far past its bounds the receiver's clock may end, seconds: the
// start's second and the last look's.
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

test("the speed the page sets is the run's, a frame's bound scaled with it and what it dropped said", () => {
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
        return { dropped: frame.dropped, seconds: frame.seconds };
      } finally {
        frame.free();
      }
    };
    assert.deepEqual(frame(0), { dropped: 0, seconds: 0 }, "the first frame starts the pacing");
    // 50 ms of the clock's worth at twice real time, the rest dropped
    assert.deepEqual(frame(80), { dropped: 60, seconds: 0.1 });
    emulator.setSpeed("max");
    assert.equal(frame(80).seconds, 0.12, "20 ms flat out, the clock standing still");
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

// The next display frame, as requestAnimationFrame gives it: on the
// display's beat from `origin`, the time a frame's work took counted.
function displayFrame(origin) {
  const time = performance.now() - origin;
  const next = Math.ceil(time / DISPLAY_FRAME_MS) * DISPLAY_FRAME_MS;
  return new Promise((resolve) => setTimeout(resolve, next - time));
}

test("the default sequence boots at real time, fast-forwards to the lock, and goes back to real time", async () => {
  const started = Date.now();
  const start = speed.gpsStart(started);
  const emulator = new Emulator([IMAGE, "--gps-start", start], files(), started);
  const state = () => {
    const answer = emulator.respond("GET", "/state");
    try {
      return JSON.parse(answer.body);
    } finally {
      answer.free();
    }
  };
  // the board time each phase was first seen at, and the wall's
  const seen = {};
  const sequence = new speed.FastForward({
    setSpeed: (to) => emulator.setSpeed(to),
    post: (name) => emulator.respond("POST", `/event?name=${name}`).free(),
  });
  const origin = performance.now();
  try {
    let looked = -Infinity;
    for (let seconds = 0; sequence.active; ) {
      const time = performance.now() - origin;
      assert.ok(time < SEQUENCE_LIMIT_MS, `the sequence still ${sequence.phase} at board time ${seconds} s`);
      const frames = speed.runFrames(emulator, time, emulator.speed === speed.MAX, () => performance.now());
      assert.ok(frames.running, "the run goes on");
      seconds = frames.seconds;
      if (time - looked >= speed.SEQUENCE_EVERY_MS) {
        looked = time;
        const before = sequence.phase;
        const now = state();
        if (before === speed.BOOT && now.display?.text === speed.BANNER) seen.banner ??= now.seconds;
        sequence.look(now);
        if (sequence.phase !== before) {
          seen[sequence.phase] = { board: now.seconds, wall: time / MILLISECONDS_PER_SECOND };
        }
      }
      await displayFrame(origin);
    }
    assert.equal(sequence.phase, speed.LOCKED);
    assert.equal(emulator.speed, speed.REAL_TIME, "real time after the lock");
    const lamps = state().indicators.filter((indicator) => indicator.bank === "lamp" && indicator.lit);
    assert.ok(lamps.some((lamp) => lamp.name === speed.LOCK_LAMP), JSON.stringify(lamps));
    // the receiver's display after the lock: UTC, hh:mm:ss, against Node's
    let shown;
    for (let frames = 0; !shown; frames += 1) {
      assert.ok(frames < SHOWN_FRAMES, "the display shows UTC");
      const frame = emulator.frame(performance.now() - origin);
      frame.free();
      shown = /^UTC (\d\d):(\d\d):(\d\d)$/.exec(state().display?.text ?? "");
      if (!shown) await displayFrame(origin);
    }
    const now = new Date();
    const [hours, minutes, seconds] = shown.slice(1).map(Number);
    const displayed = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate(), hours, minutes, seconds);
    // within a half day of Node's, as UTC's day turns
    const halfDay = 12 * 60 * 60 * MILLISECONDS_PER_SECOND;
    const off = ((((displayed - now.getTime() + halfDay) % (2 * halfDay)) + 2 * halfDay) % (2 * halfDay)) - halfDay;
    const fast = seen[speed.FAST];
    const locked = seen[speed.LOCKED];
    assert.ok(seen.banner < fast.board, "the banner shown before the fast-forward");
    const maxSpeed = (locked.board - fast.board) / (locked.wall - fast.wall);
    const ahead = speed.ahead(start, locked.board, started + locked.wall * MILLISECONDS_PER_SECOND) / MILLISECONDS_PER_SECOND;
    console.log(
      `scroll over at board ${fast.board.toFixed(1)} s, wall ${fast.wall.toFixed(1)} s; ` +
        `locked at board ${locked.board.toFixed(1)} s, wall ${locked.wall.toFixed(1)} s, ` +
        `max ${maxSpeed.toFixed(1)}x; the receiver's clock ${ahead.toFixed(1)} s ahead of Node's at the lock, ` +
        `its display ${(off / MILLISECONDS_PER_SECOND).toFixed(1)} s after`,
    );
    // the expectations the engine's start is put early by, to a run
    assert.ok(Math.abs(fast.board - speed.EXPECTED_SCROLL_S) < SCROLL_TOLERANCE_S, `scroll over at ${fast.board}`);
    assert.ok(Math.abs(locked.board - speed.EXPECTED_LOCK_S) < LOCK_TOLERANCE_S, `locked at ${locked.board}`);
    // ahead by no more than the sequence's expected flat-out wall time,
    // behind by no more than half the expected speed would leave
    const flatOut = (speed.EXPECTED_LOCK_S - speed.EXPECTED_SCROLL_S) / speed.EXPECTED_MAX_SPEED;
    assert.ok(Math.abs(ahead) < flatOut + CLOCK_SLACK_S, `${ahead} s`);
    assert.ok(Math.abs(off / MILLISECONDS_PER_SECOND) < flatOut + CLOCK_SLACK_S, `the display ${off} ms off`);
  } finally {
    emulator.free();
  }
});
