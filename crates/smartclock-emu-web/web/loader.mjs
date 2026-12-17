// The browser's build's loader (docs/emulator.md, "In a browser"): it
// fetches the run's files from the static build, starts the 58503A's
// run in the page (pkg/, wasm-bindgen's bindings of
// crates/smartclock-emu-web), steps it a frame at a time from
// requestAnimationFrame, and answers the panel page's requests from it
// (`ask`, which host.js hands panel.js).  The EEPROM's cells and its
// protection are kept in this browser's storage, and a later visit
// starts from them; the
// synthetic engine's place is the firmware's own unless the page is
// asked to use this browser's, and its start this browser's clock, put
// early by what the default sequence gains (speed.mjs): the power-up at
// real time, then flat out to the lock, then real time.  The strip's
// speed takes over from the sequence.  Nothing leaves the browser.

import init, { Emulator, onPanic } from "./pkg/smartclock_emu_web.js";
import {
  FastForward,
  Gauge,
  MAX,
  REAL_TIME,
  SEQUENCE_EVERY_MS,
  SPEEDS,
  ahead,
  clockNote,
  gpsStart,
  runFrames,
} from "./speed.mjs";

// The run's files, by their paths in the static build, which keeps the
// repository's: the board file, the image, and the EEPROM's image, the
// bench unit's dump, the board file names.  The
// EEPROM's image is the cells this browser kept, when it kept them.
const BOARD = "boards/58503a.toml";
const IMAGE = "third_party/firmware/images/58503a-3704.bin";
const DUMP = "third_party/firmware/images/eeprom/58503a-3710A01056-eeprom.bin";

// Where this browser keeps the EEPROM, its cells and its protection as
// JSON, and the place it was asked to use, in localStorage.
const SAVED_EEPROM = "smartclock-emu-web/58503a/eeprom";
const SAVED_PLACE = "smartclock-emu-web/58503a/place";
// How often the EEPROM is kept, milliseconds, beside when
// the page is hidden or left.
const SAVE_EVERY_MS = 10_000;
// The decimal places a place is kept to: a tenth of a meter, past what
// a browser's position is good to.
const PLACE_DIGITS = 6;
// How long the browser may take to say where it is, milliseconds.
const PLACE_TIMEOUT_MS = 30_000;
// The controls a visitor's click on which ends the default sequence: all
// but the warm-up's skip, which the sequence takes itself.
const TAKING_OVER = ["antenna-off", "antenna-on", "power-cycle", "reset"];

// The speed selector's entry for the default sequence, which it shows
// while the sequence sets the speed: any speed chosen then is a change,
// and ends it, the one already running included.
const SEQUENCE_ENTRY = "auto";

const encoder = new TextEncoder();

// What the loader reports, for a test, or a curious console: the
// frames run, why the run stopped, if it has, the speed set, the speed
// achieved, and the default sequence's phase.
const stats = { frames: 0, stopped: null, speed: REAL_TIME, achieved: null, phase: null };
globalThis.smartclockWeb = stats;

// The browser's strip, below the simulation's: where the run's state
// and its storage are said, the buttons for the place and the EEPROM
// kept, and the speed with what the default sequence is doing; and, on
// the status line, the speed achieved and, when the page cannot keep
// up, that.
function strip() {
  const group = document.createElement("div");
  group.className = "controls";
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", "This browser's");
  const speeds = SPEEDS.map((speed) => `<option value="${speed}">${speed === MAX ? speed : `${speed}×`}</option>`);
  group.innerHTML =
    '<span class="heading">browser</span>' +
    '<button type="button" id="web-place">use my location</button>' +
    '<button type="button" id="web-forget">forget the saved EEPROM</button>' +
    `<label>speed <select id="web-speed"><option value="${SEQUENCE_ENTRY}">${SEQUENCE_ENTRY}</option>${speeds.join("")}</select></label>` +
    '<span id="web-sequence"></span>' +
    '<span id="web-status">starting</span>';
  document.querySelector(".controls").after(group);
  const status = document.querySelector(".status");
  status.insertAdjacentHTML(
    "beforeend",
    '<span>speed <b id="web-achieved">-</b></span><span id="web-behind" class="down" hidden></span>',
  );
}

function say(text) {
  const status = document.getElementById("web-status");
  if (status) status.textContent = text;
}

// localStorage's `key`, or null where storage is blocked or empty.
function load(key) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function store(key, value) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
    return true;
  } catch {
    return false;
  }
}

function base64(bytes) {
  let text = "";
  for (const byte of bytes) text += String.fromCharCode(byte);
  return btoa(text);
}

function unbase64(text) {
  return Uint8Array.from(atob(text), (character) => character.charCodeAt(0));
}

// `path`'s bytes from the static build, beside this module.
async function fetched(path) {
  const response = await fetch(new URL(path, import.meta.url));
  if (!response.ok) throw new Error(`${path}: ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}

// The place this browser was asked to use, if any: { latitude,
// longitude }, degrees.
function savedPlace() {
  try {
    const place = JSON.parse(load(SAVED_PLACE));
    return Number.isFinite(place?.latitude) && Number.isFinite(place?.longitude) ? place : null;
  } catch {
    return null;
  }
}

// The EEPROM this browser kept, if any: { cells, a Uint8Array,
// protected }; none where what is kept is not one.
function savedEeprom() {
  try {
    const kept = JSON.parse(load(SAVED_EEPROM));
    return typeof kept?.cells === "string" && typeof kept?.protected === "boolean"
      ? { cells: unbase64(kept.cells), protected: kept.protected }
      : null;
  } catch {
    return null;
  }
}

// The run's arguments, as the command line's: the image, the EEPROM's
// protection `kept` has, if it is kept, the place, if one was asked
// for, and the synthetic engine's start, `start`.
function args(place, kept, start) {
  const protection = kept ? ["--eeprom-protected", String(kept.protected)] : [];
  const placed = place
    ? ["--gps-latitude", String(place.latitude), "--gps-longitude", String(place.longitude)]
    : [];
  return [IMAGE, ...protection, ...placed, "--gps-start", start];
}

const [, board, image, dump] = await Promise.all([
  init(),
  fetched(BOARD),
  fetched(IMAGE),
  fetched(DUMP),
]);

// The run's files, the EEPROM's image the cells `kept` has, if it is
// kept, or else the dump.
function files(kept) {
  return new Map([
    [BOARD, board],
    [IMAGE, image],
    [DUMP, kept ? kept.cells : dump],
  ]);
}

// The run's EEPROM as it stands: { cells, protected }, or null once the
// run has failed.
function eeprom() {
  const kept = emulator.eeprom();
  if (!kept) return null;
  try {
    return { cells: kept.cells, protected: kept.protected };
  } finally {
    kept.free();
  }
}

strip();
onPanic((message) => stop(`panicked: ${message}`));

// The run, from the EEPROM this browser kept, or the bench unit's dump
// should the kept one not start (cells the part refuses).  What is kept
// but is not an EEPROM's is dropped.  Its synthetic engine's start, the
// default sequence's, and how its speed is going.
let emulator;
let start;
let sequence;
let gauge;
let place = savedPlace();

// A run the page has started, `started`, its engine's start `from`:
// the default sequence from its power-up.
function begin(started, from) {
  emulator = started;
  start = from;
  sequence = new FastForward({ setSpeed: (speed) => setSpeed(speed), post: (name) => post(name) });
  stats.phase = sequence.phase;
  setSpeed(REAL_TIME);
}

// A run started from `kept`, at `place`, the synthetic engine started
// early for the default sequence.
function started(kept) {
  const from = gpsStart(Date.now());
  return [new Emulator(args(place, kept, from), files(kept), Date.now()), from];
}

{
  const kept = savedEeprom();
  if (!kept) store(SAVED_EEPROM, null);
  try {
    begin(...started(kept));
    say(kept ? "started from the EEPROM this browser kept" : "started from the bench unit's EEPROM");
  } catch (error) {
    if (!kept) throw error;
    console.warn(`the kept EEPROM did not start: ${error.message}`);
    store(SAVED_EEPROM, null);
    begin(...started(null));
    say("started from the bench unit's EEPROM: the kept one did not start");
  }
}

// The run at `speed`, as the strip shows it, its gauge started again.
function setSpeed(speed) {
  emulator.setSpeed(speed);
  stats.speed = speed;
  gauge = new Gauge();
  showSelector();
}

// The speed selector: the sequence's entry while it sets the speed, and
// only then, else the speed set.
function showSelector() {
  const select = document.getElementById("web-speed");
  const active = Boolean(sequence?.active);
  const entry = select.querySelector(`option[value="${SEQUENCE_ENTRY}"]`);
  entry.disabled = !active;
  entry.hidden = !active;
  select.value = active ? SEQUENCE_ENTRY : stats.speed;
}

// The control `name` given the run, as the simulation's strip posts it.
function post(name) {
  emulator.respond("POST", `/event?name=${name}`).free();
}

// The visitor took over from the default sequence.
function takeOver() {
  sequence.cancel();
  stats.phase = sequence.phase;
  showSelector();
}

// What the default sequence is doing at the board's `seconds`, or how
// it ended; once it has, where the receiver's clock stands against this
// browser's.
function showSequence(seconds) {
  const note = sequence.note(seconds);
  const clock = sequence.active ? "" : clockNote(ahead(start, seconds, Date.now()));
  document.getElementById("web-sequence").textContent = [note, clock].filter(Boolean).join(", ");
}

// The speed achieved, and whether the page keeps up with the speed set.
function showSpeed() {
  const achieved = gauge.achieved;
  stats.achieved = achieved;
  document.getElementById("web-achieved").textContent = achieved === null ? "-" : `${achieved.toFixed(1)}×`;
  const behind = document.getElementById("web-behind");
  behind.hidden = !(gauge.dropping && stats.speed !== MAX);
  behind.textContent = `this tab cannot keep up at ${stats.speed}×: board time dropped`;
}

// The run stopped, `why`: no more frames, and every request refused.
function stop(why) {
  if (stats.stopped) return;
  stats.stopped = why;
  say(`the run stopped: ${why}`);
}

// Whether the EEPROM is kept: not once it has been forgotten, until the
// next visit.
let keeping = true;

// The EEPROM kept in this browser.
function save() {
  if (stats.stopped || !keeping) return;
  try {
    const kept = eeprom();
    const text = kept && JSON.stringify({ cells: base64(kept.cells), protected: kept.protected });
    if (text && store(SAVED_EEPROM, text)) {
      say(`EEPROM kept in this browser at ${new Date().toLocaleTimeString()}`);
    }
  } catch (error) {
    stop(error.message);
  }
}

// The run started again from its EEPROM as it stands, the place
// `next`: what a power cycle with the antenna moved does, the default
// sequence with it.  The run before goes on if the new one cannot
// start.
function restart(next) {
  const kept = eeprom();
  const from = gpsStart(Date.now());
  const again = new Emulator(args(next, kept, from), files(kept), Date.now());
  emulator.free();
  place = next;
  begin(again, from);
}

document.getElementById("web-speed").addEventListener("change", (event) => {
  // Read first: takeOver sets the selector to the speed running.
  const chosen = event.target.value;
  if (chosen === SEQUENCE_ENTRY) return;
  takeOver();
  setSpeed(chosen);
});

document.getElementById("web-forget").addEventListener("click", () => {
  keeping = false;
  store(SAVED_EEPROM, null);
  store(SAVED_PLACE, null);
  say("the saved EEPROM and place forgotten: the next visit starts from the bench unit's");
});

document.getElementById("web-place").addEventListener("click", () => {
  if (!navigator.geolocation) {
    say("this browser gives no location");
    return;
  }
  say("asking this browser where it is");
  navigator.geolocation.getCurrentPosition(
    (position) => {
      const next = {
        latitude: Number(position.coords.latitude.toFixed(PLACE_DIGITS)),
        longitude: Number(position.coords.longitude.toFixed(PLACE_DIGITS)),
      };
      try {
        restart(next);
        store(SAVED_PLACE, JSON.stringify(next));
        say(`antenna at ${next.latitude}, ${next.longitude}: the run started again there`);
      } catch (error) {
        say(`not started there: ${error.message}`);
      }
    },
    (error) => say(`no location: ${error.message}`),
    { timeout: PLACE_TIMEOUT_MS },
  );
});

setInterval(save, SAVE_EVERY_MS);
addEventListener("pagehide", save);
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "hidden") save();
});

// When the default sequence last looked at the run, the page's clock.
let looked = -Infinity;

// The default sequence's look at the run, every SEQUENCE_EVERY_MS of
// the page's clock while it sets the speed, and what it says, the
// board at `seconds`.
function look(time, seconds) {
  if (time - looked < SEQUENCE_EVERY_MS) return;
  looked = time;
  if (sequence.active) {
    const answer = emulator.respond("GET", "/state");
    try {
      sequence.look(JSON.parse(answer.body));
    } finally {
      answer.free();
    }
    stats.phase = sequence.phase;
    showSelector();
  }
  showSequence(seconds);
}

function tick(time) {
  if (stats.stopped) return;
  try {
    const frames = runFrames(emulator, time, stats.speed === MAX, () => performance.now());
    stats.frames += 1;
    if (!frames.running) {
      stop("its time is up");
      return;
    }
    gauge.add(time, frames.seconds, frames.dropped);
    showSpeed();
    look(time, frames.seconds);
  } catch (error) {
    stop(error.message);
    return;
  }
  requestAnimationFrame(tick);
}
requestAnimationFrame(tick);

// The panel page's request for `path`, as `fetch` answers it: a
// `Response`, from the run.
export function ask(path, options = {}) {
  if (stats.stopped) return Promise.reject(new Error(stats.stopped));
  const method = (options.method ?? "GET").toUpperCase();
  const control = method === "POST" && new URL(path, "http://page/").searchParams.get("name");
  if (sequence.active && control && path.startsWith("/event") && TAKING_OVER.includes(control)) {
    takeOver();
    setSpeed(REAL_TIME);
  }
  const body = options.body === undefined ? undefined : encoder.encode(String(options.body));
  const answer = emulator.respond(method, path, body);
  try {
    const headers = { "Content-Type": answer.kind };
    if (answer.allow !== undefined) headers.Allow = answer.allow;
    return Promise.resolve(new Response(answer.body, { status: answer.status, headers }));
  } finally {
    answer.free();
  }
}
