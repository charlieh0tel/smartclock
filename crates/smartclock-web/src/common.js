// What every page shares: the status strip, the receiver picker, the
// range control, and the lifecycle that decides when a page reads and
// what it does when the receiver changes or its daemon goes away.
//
// The strip is on every page because the state of the receiver is the
// context for whatever else a page shows: a sky plot or a stability
// curve read without knowing the unit is in holdover is read wrongly.
// The lifecycle is shared so that the pages cannot drift apart in how
// they behave at the edges, which is where they had: one cleared on a
// change of receiver and the others kept the last unit's charts up
// until the new ones arrived, one noticed the daemon going and the
// others did not.  Loaded as a classic script before each page's own,
// so these are ordinary globals, and each page ends by calling
// `content` once.

const $ = (id) => document.getElementById(id);
const pad = (n) => String(n).padStart(2, "0");
// Everything interpolated into innerHTML goes through this.  The values
// are numbers and enums today, but they come from a string scraper over
// a serial line, and one field becoming an Option<String> upstream
// would otherwise make this page execute whatever the receiver said.
const esc = (v) =>
  String(v).replace(/[&<>"']/g, (c) =>
    ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const fmt = (v, digits = 3) =>
  v === null || v === undefined ? "--" : Number(v).toFixed(digits);
// A state pill: `bad` for an error or a lost link, plain otherwise.
const pill = (text, bad) => `<span class="pill${bad ? " down" : ""}">${esc(text)}</span>`;

// The HTML each element was last given by `showHtml`.  A page that
// paints every second writes only what changed: a write replaces an
// element's children, which a slow display's browser repaints, and
// can be seen to, even when they are the same.
const shownHtml = new WeakMap();

// Give `el` this HTML, unless it was the last it was given.  An
// element painted this way is written only through this and `update`.
function showHtml(el, html) {
  if (shownHtml.get(el) === html) return;
  shownHtml.set(el, html);
  el.innerHTML = html;
}

// Set one of `el`'s properties -- its text, class, title -- unless it
// already has that value.
function update(el, property, value) {
  if (el[property] === value) return;
  // Its children may be changed, and with them what `showHtml` gave it.
  shownHtml.delete(el);
  el[property] = value;
}

// How long the strip and the picker wait for the server.
const QUICK_TIMEOUT = 5000;
// How long a read of the logs waits: a history over days is a scan of
// a large table, which on a slow host takes several seconds -- 6 for
// 48 hours on a GX-412TC -- where the strip's 5 would give up on it.
const HISTORY_TIMEOUT = 60000;
// How often the strip polls, and how often the list of receivers is
// read again so a unit that appears or a daemon that comes or goes
// shows in the picker without a reload.
const STRIP_EVERY = 1000;
const RECEIVERS_EVERY = 10000;
// How often the host's sensors are asked for their latest readings:
// they are read every ten seconds by default, so oftener shows nothing
// new.
const SENSORS_EVERY = 5000;

// ------------------------------------------------------------- fetching

// Total: never rejects, never hangs.  A rejected fetch anywhere in the
// boot sequence used to abort it before the polling timer was
// installed, leaving the page stuck on "connecting..." until someone
// reloaded it -- the one failure that needed a human.  For the strip
// and the picker, which report failure in place.
async function getJson(url) {
  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(QUICK_TIMEOUT) });
    return await response.json();
  } catch (e) {
    return { error: String(e) };
  }
}

// An answer that arrived for a receiver or a range nobody is looking at
// any more.  The lifecycle drops it without a word.
class Superseded extends Error {}

// Read JSON for a page's content, or throw.  `signal` is the one the
// lifecycle hands the page, aborted when the page moves on; anything
// arriving after that throws Superseded rather than being drawn.  A
// failure the server could describe comes back as 200 with `error` in
// it, and throws with that message.
async function ask(url, signal, timeout = QUICK_TIMEOUT) {
  let body;
  try {
    const r = await fetch(url, {
      signal: AbortSignal.any([signal, AbortSignal.timeout(timeout)]),
    });
    if (!r.ok) throw new Error(`the server answered ${r.status}`);
    body = await r.json();
  } catch (e) {
    if (signal.aborted) throw new Superseded();
    if (e.name === "TimeoutError") throw new Error(`no answer within ${timeout / 1000} s`);
    throw e;
  }
  if (signal.aborted) throw new Superseded();
  if (body?.error) throw new Error(body.error);
  return body;
}

// ------------------------------------------------------------- receiver

// The receiver every page is about.  Null until the list has been read,
// and then always set: pinning the choice keeps a later request from
// disagreeing with an earlier one about the server's default, the unit
// seen most recently.
let unit = null;
// The receivers the server last listed, by model and then serial.
let receivers = [];

// Where a receiver goes in the picker, as the server orders them too.
// Nothing that changes between reads, so the list moves only when a
// unit comes or goes, whatever order the server's answer is in.
const pickerKey = (r) => `${r.model ?? ""}\0${r.serial}`;
const byPickerKey = (a, b) => (pickerKey(a) < pickerKey(b) ? -1 : pickerKey(a) > pickerKey(b) ? 1 : 0);

function withUnit(q) {
  if (unit !== null) q.set("receiver", unit);
  return q;
}

// The daemon attached to the chosen receiver, or whatever the address
// names before the list has been read.
function liveQuery() {
  const serial = unit ?? new URLSearchParams(location.search).get("receiver");
  return serial === null ? "" : `?receiver=${encodeURIComponent(serial)}`;
}

// Merge `params` into the address without touching the rest of it: a
// null value removes the key.  Every control that is worth keeping on
// a reload or a shared link -- the receiver, the range, the columns --
// goes through here, so none of them wipes another's setting.  `push`
// makes the change a step the browser's Back button undoes; only a
// change of range is one.  Nothing is written while `addressFixed`.
// The tab's copy of the page's own settings, and the links between
// pages, follow every change.
function remember(params, push = false) {
  if (addressFixed) return;
  const q = new URLSearchParams(location.search);
  for (const [k, v] of Object.entries(params)) {
    if (v === null || v === undefined) q.delete(k);
    else q.set(k, String(v));
  }
  const s = q.toString();
  const url = location.pathname + (s ? `?${s}` : "");
  if (push && url !== location.pathname + location.search) history.pushState(null, "", url);
  else history.replaceState(null, "", url);
  remembered = location.search;
  keepSettings();
}
// Whether the page leaves its address as it was loaded.  The kiosk
// does: a signage player may take a changed address as a cue to load
// its own again.
let addressFixed = false;
// The address as this page last wrote it.  Back restores an older
// address whole, and only its range is wanted from it.
let remembered = location.search;

// The address's settings that mean the same on every page: the
// receiver, the range (with the older `range=`), and how often it is
// read again.  Every other name is one page's own, declared to
// `settings`; no two pages use one name for different things.
const SHARED_SETTINGS = ["receiver", "last", "from", "to", "range", "refresh"];
// This page's own settings' names, as `settings` was given them: the
// live page's columns, the stability page's series.
let ownSettings = [];
// Where the tab keeps a page's own settings, by its path, as
// { name: value } of those its address last named.
const settingsKept = (path) => `view:${path}`;

// A page shows what its address names and nothing else: its own
// settings, the receiver, the range and the refresh.  Nothing is put
// into the page or its address from anywhere else, so an address wins
// by construction.  The one exception: a page takes a refresh it does
// not know out of its address (`forgetUnknownRefresh`).
// What makes a trip to another page and back keep a choice is the
// links: the tab keeps each page's own settings as its address last
// named them, and each link between pages carries the shared settings
// and the settings its page was kept with.  A bare
// address shows the defaults, and is kept as that page's settings.

// The settings a page at `path` was kept with, or none.  A name this
// build no longer knows is carried all the same: a page ignores what
// it does not know.
function keptSettings(path) {
  try {
    const kept = JSON.parse(sessionStorage.getItem(settingsKept(path))) ?? {};
    return Object.fromEntries(Object.entries(kept).filter(([, v]) => typeof v === "string"));
  } catch (e) {
    // No storage, or nothing readable in it: the links carry only the
    // shared settings.
    return {};
  }
}

// Declare the names of this page's own settings, and answer them as the
// address has them.  Every page calls this once, before anything else
// reads or writes its address, and so before a link can be clicked.
function settings(names) {
  ownSettings = names;
  keepSettings();
  const q = new URLSearchParams(location.search);
  return new URLSearchParams(names.filter((k) => q.has(k)).map((k) => [k, q.get(k)]));
}

// Keep the page's own settings as its address now has them, for the
// tab, and point the links between pages at them.  Not for a page whose
// address is fixed: it has nothing to keep and no links.
function keepSettings() {
  if (addressFixed) return;
  const here = new URLSearchParams(location.search);
  try {
    sessionStorage.setItem(settingsKept(location.pathname), JSON.stringify(
      Object.fromEntries(ownSettings.filter((k) => here.has(k)).map((k) => [k, here.get(k)]))));
  } catch (e) {
    // A browser refusing storage costs the links their pages' settings,
    // nothing else.
  }
  carry();
}

// Point each link between pages at the shared settings this address
// names, and at the settings its own page was kept with.
function carry() {
  const here = new URLSearchParams(location.search);
  for (const a of document.querySelectorAll("nav a")) {
    const q = new URLSearchParams(Object.entries(keptSettings(a.pathname)));
    for (const k of SHARED_SETTINGS) {
      if (here.has(k)) q.set(k, here.get(k));
    }
    a.search = q.toString();
  }
}

// Shown again from the browser's page cache: the tab may have kept other
// settings for this page, or for another, since.
addEventListener("pageshow", (e) => {
  if (e.persisted) keepSettings();
});

// Keep the chosen receiver in the address, so a reload or a shared
// link does, and on the links between pages.
function carryUnit() {
  remember({ receiver: unit });
}

// Whether the chosen receiver measures `column`, by the server's word.
// Taken to until the list has been read, so nothing is hidden early on
// a guess.
function measures(column) {
  const r = receivers.find((x) => x.serial === unit);
  return !r?.columns || r.columns.includes(column);
}

const unitName = (serial) => {
  const r = receivers.find((x) => x.serial === serial);
  return r ? [r.model, r.serial].filter(Boolean).join(" ") : serial ?? "the receiver";
};

// Read the list of receivers and redraw the picker from it.  The unit
// comes from the address when it names one the server lists, and is
// otherwise the first live one listed, or failing that the first.  A
// failed read keeps the list it had.  The bar is hidden for one unit or
// none: a control whose only option is the one already chosen is noise.
async function listReceivers() {
  const list = await getJson("/api/receivers");
  if (list.error || !Array.isArray(list)) return;
  receivers = [...list].sort(byPickerKey);
  // Compare sets receivers against each other; with one or none it only
  // repeats the live and stability pages.  Read again with the list, so
  // the tab comes back when a second receiver's log appears.
  for (const link of document.querySelectorAll('nav a[href*="/compare"]')) {
    update(link, "hidden", list.length < 2);
  }
  if (unit === null && list.length) {
    const asked = new URLSearchParams(location.search).get("receiver");
    unit = (receivers.find((r) => r.serial === asked)
      ?? receivers.find((r) => r.instance !== null) ?? receivers[0]).serial;
    carryUnit();
  }
  const bar = $("unit-bar");
  // A page without the picker, the kiosk, is shown that unit.
  if (!bar) return;
  if (list.length < 2) {
    update(bar, "hidden", true);
    return;
  }
  drawPicker();
  const r = list.find((x) => x.serial === unit);
  update($("unit-seen"), "textContent", !r ? "no longer listed"
    : r.instance !== null ? `live on smartclockd@${r.instance}`
    : r.last_seen ? `last seen ${r.last_seen.slice(0, 19)}Z`
    : "");
  update(bar, "hidden", false);
}

// The picker's options, from the receivers last listed, with the unit
// chosen.  Not while the reader has the picker open or focused, where
// a rewrite moves or closes the list under them: once it blurs.
function drawPicker() {
  if (document.activeElement === $("unit")) return;
  // A unit chosen earlier that the server no longer lists stays chosen,
  // and says so, rather than being swapped for another under the
  // reader's feet.
  const options = receivers.some((r) => r.serial === unit) ? receivers : [...receivers, { serial: unit }];
  // The port too, for a live unit: it is how the bench names them.
  const label = (r) => unitName(r.serial) + (r.instance ? ` on ${r.instance}` : "");
  // Written only on a change.
  showHtml($("unit"), options
    .map((r) => `<option value="${esc(r.serial)}">${esc(label(r))}</option>`)
    .join(""));
  $("unit").value = unit;
}

// ------------------------------------------------------------- journal
//
// The rows of `/api/journal`'s streams, as [when, what] in HTML, for
// the live page's journal and the kiosk's.

// The receiver's calendar can be behind by whole GPS epochs, so its own
// stamps are shown as written and never silently corrected -- the
// correction belongs where the rollover is known, not here.
const journalRows = {
  events: (r) => [local(r.at), `${esc(r.decoded)} <span class="muted">(${esc(r.register)} ${r.bits})</span>`],
  entries: (r) => [stamped(r), `<span class="muted">#${r.entry}</span> ${esc(r.message)}`],
  resets: (r) => journalRows.entries(r),
  errors: (r) => [local(r.at), `<span class="muted">${r.code}</span> ${esc(r.message)}`],
  notes: (r) => [
    local(r.at),
    `<span class="note-link" data-at="${Date.parse(r.at) / 1000}" ` +
      `title="Show an hour either side on the charts">${esc(r.text)}</span>`,
  ],
};

// The receiver's own stamp as it wrote it, or when the daemon read the
// entry if it wrote none.  The Z3801A's hex stamp is seconds of GPS
// time since 1980-01-06 (097-z3801-01 4-13), shown as a date with the
// hex in the tooltip; like the calendar stamps, it is on the receiver's
// clock and carries whatever week rollover that clock has.
const GPS_EPOCH_MS = Date.UTC(1980, 0, 6);
function stamped(r) {
  if (!r.stamp) return local(r.at);
  const hex = /^H([0-9A-F]{8})$/i.exec(r.stamp);
  if (!hex) return esc(r.stamp);
  const at = new Date(GPS_EPOCH_MS + parseInt(hex[1], 16) * 1000);
  return `<span title="${esc(r.stamp)}">${esc(at.toISOString().slice(0, 19).replace("T", " "))} GPS</span>`;
}

const local = (iso) => {
  const at = new Date(iso);
  return isNaN(at) ? esc(iso) : esc(at.toLocaleString());
};

// ---------------------------------------------------------------- strip

// Whether the last poll found a daemon with its receiver attached.
// Null until the first poll for the current receiver has answered.
let linkUp = null;
let ticking = false;
let tickAgain = false;

async function tick() {
  if (ticking) {
    tickAgain = true;
    return;
  }
  ticking = true;
  const asked = unit;
  try {
    const s = await getJson("/api/snapshot" + liveQuery());
    // Another receiver was chosen while this one was being read: its
    // numbers must not be painted under the new one's name.
    if (asked !== unit) return;
    if (s.error) {
      paintLost("no daemon", s.error);
      linkIs(false);
      return;
    }
    // Kept for the next page in this tab, so moving between pages does
    // not blank the strip while the first poll is in flight.  Per tab,
    // per receiver, and not shared: it is a paint, not a record.
    try {
      snapshots().setItem(`snapshot:${unit}`, JSON.stringify(s));
      snapshots().setItem(SNAPSHOT_UNIT, unit);
    } catch (e) {
      // A browser refusing storage costs the flash, nothing else.
    }
    paint(s, false);
    linkIs(s.freshness !== "Disconnected");
  } finally {
    ticking = false;
    if (tickAgain) {
      tickAgain = false;
      tick();
    }
  }
}

// The link's state as a pill's class and text.  `cached` says the
// snapshot came from the last page rather than from the daemon just
// now: the values are still the last ones seen, and the age beside
// them still counts up honestly, but the receiver may have stopped in
// between -- so the state pill says where the numbers came from rather
// than asserting a link nobody has checked since the page loaded.
function linkState(s, cached) {
  return cached ? ["seen", "LAST SEEN"]
    : s.freshness === "Live" ? ["live", "LIVE"]
    : s.freshness === "Stale" ? ["stale", "STALE"]
    : ["down", "DISCONNECTED"];
}

// Age of the slowest group of fields, in seconds, or null: the honest
// headline, since the rest of the strip is only as current as its
// least current part.
function oldestAge(s) {
  const ages = ["fast", "medium", "slow"]
    .map((t) => s.polled?.[t]?.at)
    .filter(Boolean)
    .map((at) => (Date.now() - Date.parse(at)) / 1000);
  return ages.length ? Math.max(0, ...ages) : null;
}

// The scale the receiver's clock and date are on, by the word its
// status screen printed for it (`time_scale`).  A nonzero time zone
// moves both to local time and :PTIMe:TIME? does not say so; the
// screen does.  The screen's `LOCL GPS` arrives as its first word.
// Until the daemon has read a screen, or from one older than the
// field, the clock is labeled UTC, the receiver's scale unless it has
// been given a time zone.
const TIME_SCALES = { UTC: "UTC", GPS: "GPS time", LOCAL: "local time", LOCL: "local GPS time" };
const timeScale = (s) => (s.time_scale ? TIME_SCALES[s.time_scale] ?? s.time_scale : TIME_SCALES.UTC);

// The snapshot's readings, as the strip shows them: each
//   id    which reading it is, for a page that lays them out itself
//   k, v  its name and its value as text
//   hint  hover text, or undefined
//   tone  "bad", "warn", or "" or undefined
// What the unit does not measure is left out rather than shown as a
// permanent "--".
function readings(s) {
  // The receiver's own clock, not the browser's.  Shown as of the last
  // fast poll rather than ticking: a clock animated between polls
  // would be the page's arithmetic presented as the receiver's time.
  const clock = s.time
    ? `${pad(s.time.hour)}:${pad(s.time.minute)}:${pad(s.time.second)}`
    : "--";
  // The date beside the time of day, corrected.  Almost every receiver
  // of this vintage is behind by whole GPS epochs, so that is the
  // normal condition rather than a fault; it used to raise a pill in
  // the strip, which meant an amber warning permanently lit on a
  // healthy instrument.  The correction is noted under the value, and
  // the raw date is in the tooltip, because the arithmetic is ours and
  // done against the host clock rather than anything the receiver said.
  //
  // Only claimed when the corrected date is actually to hand.  A
  // daemon older than this page does not send one, and labeling its
  // raw date as corrected would be the one thing worse than showing
  // the raw date: saying it has been fixed when it has not.
  const epochs = s.date_corrected ? (s.date?.rollover?.epochs ?? 0) : 0;
  const dateKey = epochs
    ? `date, +${epochs} GPS epoch${epochs === 1 ? "" : "s"}`
    : s.date?.rollover
      ? "date, as the receiver reports it"
      : "date";
  const hinted = (raw) => (raw ? `the receiver reports ${raw}` : undefined);
  // Each reading with the column it is, so what the unit does not
  // measure can be left out.
  return [
    { id: "time", k: `receiver ${timeScale(s)}`, v: clock },
    { id: "date", k: dateKey, v: s.date_corrected ?? s.date?.raw ?? "--", hint: hinted(s.date?.raw) },
    // Lost, the link's pill says so, and the mode shown is the last one
    // read.
    { id: "mode", k: "mode", v: s.mode ?? "--", tone: s.freshness === "Disconnected" ? "" : modeOf(s)[1] },
    {
      id: "fom", k: "TFOM / FFOM", v: `${s.tfom ?? "--"} / ${s.ffom ?? "--"}`, column: "tfom",
      tone: worstTone([tfomTone(s), ffomTone(s)]),
    },
    { id: "efc", k: "EFC", v: s.efc == null ? "--" : fmt(s.efc, 3) + "%", column: "efc_percent" },
    { id: "efc_raw", k: "EFC raw", v: s.efc_raw ?? "--", column: "efc_dac" },
    {
      id: "temperature", k: "internal temp",
      v: s.temperature_c == null ? "--" : fmt(s.temperature_c, 2) + " C", column: "temperature_c",
    },
    {
      id: "ti", k: "1 PPS TI",
      v: s.time_interval_ns == null ? "--" : fmt(s.time_interval_ns, 1) + " ns", column: "time_interval_s",
    },
    // Both numbers, each said in full.  "6 of 7 up" under the word
    // "tracking" left the second number to be guessed at, and the one
    // that matters when a receiver is struggling is the difference.
    {
      id: "satellites", k: "satellites", column: "tracking", tone: trackingTone(s),
      v: s.tracking == null ? "--"
        : s.visible == null ? `${s.tracking} tracked`
        : `${s.tracking} tracked / ${s.visible} visible`,
    },
  ].filter((r) => !r.column || measures(r.column));
}

// ---------------------------------------------------------------- tones
//
// How the snapshot is read: a condition's tone is "bad" (red), "warn"
// (amber) or "" (nothing wrong), the same on every page.

// The pill class of each tone.
const TONE_PILLS = { bad: "down", warn: "stale" };

// The frequency figure of merit's meanings (097-59551-02 5-23).
const FFOM_MEANS = ["stable", "stabilizing", "holdover", "unlocked"];
// The least TFOM that is a warning.
const TFOM_WARN = 5;

const tfomTone = (s) => (s.tfom >= TFOM_WARN ? "warn" : "");
const ffomTone = (s) =>
  s.ffom >= FFOM_MEANS.indexOf("unlocked") ? "bad" : s.ffom >= FFOM_MEANS.indexOf("holdover") ? "warn" : "";
const trackingTone = (s) => (s.tracking === 0 ? "bad" : "");

// The mode, as the kiosk's mode word, and its tone.
function modeOf(s) {
  if (s.freshness === "Disconnected") return ["no link", "bad"];
  switch (s.mode) {
    case "Locked": return ["locked", ""];
    case "Holdover": return ["holdover", "bad"];
    case "Recovery": return ["recovering", "warn"];
    case "Waiting": return ["waiting", "warn"];
    case "PowerUp": return ["power-up", "warn"];
    default: return [s.mode ?? "--", "warn"];
  }
}

// The receiver's faults and alarms, each { words, tone }.
function alarmList(s) {
  return [
    s.hardware_faults?.length && { words: s.hardware_faults.join(", "), tone: "bad" },
    // The receiver's own alarm, which is latched and stays latched
    // until *CLS, a read of the event register or power-up.  Named
    // separately where it may be a clock step, since that invalidates
    // the measurements either side of it and is not just another
    // fault; the summary bit also covers the user-reported bit.
    s.time_reset && { words: "time reset (questionable)", tone: "bad" },
    s.alarming && !s.time_reset &&
      { words: `receiver alarm: ${(s.alarm_summary ?? []).join(", ")}`, tone: "warn" },
  ].filter(Boolean);
}

// What the daemon warns of, each { words, tone, advice }, `advice` being
// since when and what to do about it.  The daemon has judged and timed
// it; nothing here does.
const warningList = (s) =>
  (s.warnings ?? []).map((w) => ({
    words: w.words, tone: "bad",
    advice: `${w.since ? `Since ${sinceWords(new Date(w.since))}.  ` : ""}${w.advice}`,
  }));

// `at` to the minute, without the date while it is today's.
const sinceWords = (at) => {
  const time = at.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  return at.toDateString() === new Date().toDateString() ? time : `${at.toLocaleDateString()} ${time}`;
};

// Problems, each { words, tone }, as pills, one's advice after it; ""
// with none.
const problemPills = (list) =>
  list.map((p) => `<span class="pill ${TONE_PILLS[p.tone]}">${esc(p.words)}</span>` +
    (p.advice ? `<span class="advice">${esc(p.advice)}</span>` : "")).join("");

// What the receiver has not yet done since it was powered up, each
// { words, tone }.  A clear flag is believed only when its last start
// on record was cold: after a warm one the firmware leaves the flags
// clear for good (docs/firmware/restart.md, "The status registers after
// a warm start"), and with none on record there is no telling.
function pendingList(s) {
  if (s.last_start !== "Cold") return [];
  return [
    s.date_time_valid === false && { words: "clock not set", tone: "bad" },
    s.oven_warm === false && { words: "oven warming up", tone: "warn" },
    s.position_hold === false && { words: "not in position hold", tone: "warn" },
  ].filter(Boolean);
}

// The tones, worst first.
const TONES = ["bad", "warn"];
// The worst of `tones`, or "" for none.
const worstTone = (tones) => TONES.find((t) => tones.includes(t)) ?? "";

// The link's tone, by its state from `linkState`.  A lost link is not
// here: it is the mode's own word, "no link".
const LINK_TONES = { stale: "warn" };

// What the snapshot shows is wrong, worst first, each
//   words  what it is, as the pages name it
//   tone   "bad" or "warn"
//   mode   true for the mode, which the kiosk's mode word says
//   advice what to do about it, where the daemon says
// `cached` as for `linkState`.
function problemsOf(s, cached) {
  const [link, linkWords] = linkState(s, cached);
  const [mode, modeTone] = modeOf(s);
  return [
    { words: mode, tone: modeTone, mode: true },
    { words: linkWords, tone: LINK_TONES[link] ?? "" },
    ...warningList(s),
    ...alarmList(s),
    ...pendingList(s),
    { words: `TFOM ${s.tfom}`, tone: tfomTone(s) },
    { words: `FFOM ${s.ffom} ${FFOM_MEANS[s.ffom] ?? ""}`.trim(), tone: ffomTone(s) },
    { words: "0 satellites tracked", tone: trackingTone(s) },
  ].filter((p) => p.tone).sort((a, b) => TONES.indexOf(a.tone) - TONES.indexOf(b.tone));
}

// Edge a panel in a tone's color, or in none.
const edge = (el, tone) => update(el, "className", `panel ${tone}`.trim());

// One reading as a tile: its value over its name, in its tone's color.
const statTile = (r) =>
  `<span class="stat${r.tone ? ` ${r.tone}` : ""}"${r.hint ? ` title="${esc(r.hint)}"` : ""}>` +
  `<span class="v">${esc(r.v)}</span><span class="k">${esc(r.k)}</span></span>`;

// Paint the strip, edged in the worst problem's color.  `cached` as
// for `linkState`.
function render(s, cached) {
  const state = linkState(s, cached);
  const oldest = oldestAge(s);
  edge($("status"), worstTone(problemsOf(s, cached).map((p) => p.tone)));
  showHtml($("status"),
    `<span class="pill ${state[0]}">${state[1]}</span>` +
    (oldest === null
      ? ""
      : `<span class="muted" id="age">oldest field ${oldest.toFixed(0)}s</span>`) +
    readings(s).map(statTile).join("") +
    problemPills([...alarmList(s), ...pendingList(s), ...warningList(s)]) +
    sensorStrip());
}

// Paint the strip, or what the page shows in its place.
const paint = (s, cached) => (page?.render ?? render)(s, cached);
const paintLost = (what, why) => (page?.lost ?? lost)(what, why);

// Nothing is known any more.
function lost(what, why) {
  edge($("status"), "bad");
  showHtml($("status"),
    `<span class="pill down">${esc(what)}</span>` +
    (why ? ` <span class="muted">${esc(why)}</span>` : "") +
    sensorStrip());
}

// ---------------------------------------------------------- sensors
//
// The host's sensors, from the sensor service, at the end of the strip
// on every page.  They are the host's, not the receiver's, so they stay
// whichever receiver is chosen and whether or not its daemon answers.

// The latest answer: { every_s, readings }, or null with no service.
let sensorsLatest = null;

// Each quantity's word in the strip and its decimals.
const SENSOR_SHOWN = {
  temperature: ["temp", 1],
  humidity: ["humidity", 0],
  pressure: ["pressure", 2],
};

async function pollSensors() {
  const latest = await getJson("/api/sensors/latest");
  sensorsLatest = latest.error ? null : latest;
}

// A reading's value if the server says it is current, by the rule the
// exporter and the command line use.  Otherwise "--", rather than a
// stopped sensor's last value shown as though it still read.
function sensorValue(r) {
  const [, digits] = SENSOR_SHOWN[r.quantity] ?? ["", 1];
  return r.current ? `${fmt(r.value, digits)} ${r.unit}` : "--";
}

function sensorStrip() {
  if (!sensorsLatest) return "";
  return sensorsLatest.readings
    .map((r) => {
      const [word] = SENSOR_SHOWN[r.quantity] ?? [r.quantity];
      return (
        `<span class="stat sensor" title="${esc(r.error ?? r.source)}">` +
        `<span class="v">${esc(sensorValue(r))}</span>` +
        `<span class="k">${esc(r.name)} ${esc(word)}</span></span>`
      );
    })
    .join("");
}

// Where the last snapshot is kept: the tab's session, or for a page
// that is `lasting` the browser's storage, which a reload of a page
// in a player that starts a new session each time also finds.
const snapshots = () => (page?.lasting ? localStorage : sessionStorage);
// The key under which the receiver last polled is kept.
const SNAPSHOT_UNIT = "snapshot-unit";

// Paint the strip for the cached snapshot of the receiver the address
// names, if this tab has one.  A `lasting` page whose address names
// none takes the receiver it last polled.
function paintCached() {
  try {
    const asked = new URLSearchParams(location.search).get("receiver") ??
      (page?.lasting ? snapshots().getItem(SNAPSHOT_UNIT) : null);
    const last = snapshots().getItem(`snapshot:${asked}`);
    if (last) paint(JSON.parse(last), true);
  } catch (e) {
    // No cache, or unreadable: the strip just starts empty.
  }
}

// ------------------------------------------------------------ lifecycle
//
// Each page's content -- charts, a stability curve, a status screen --
// is described once, to `content`, and read by this, so that every page
// does the same thing at the same moments:
//
//   - at load, and then on a timer: for a page with a range, as its
//     refresh picker says (below); for one without, every `every` ms
//     while its `auto()` says so;
//   - on a change of receiver: cleared at once, then read;
//   - on a change the page makes itself, like a new range: read, with
//     any read in flight abandoned;
//   - when the link goes: content read from the daemon is cleared,
//     since it describes a state that has ended; content read from the
//     logs is read again, since what it says still stands;
//   - when the link comes back: read.
//
// A read is never started behind another for the same receiver: one
// asked for while one is in flight runs when that one ends.  Anything
// abandoned is dropped when it arrives, however late.

// The page's description:
//   clear(why, bad)  blank what the page shows and say why, in its own
//                    place; `bad` for an error or a lost link
//   load(signal)     read the chosen receiver's content with `ask` and
//                    draw it; throws on failure
//   daemon           the content comes from the daemon, not the logs
//   every, auto()    the refresh period, and whether it applies now,
//                    for a page without a range
//   floor            for a page with one, the shortest period its
//                    refresh picker offers, in seconds
//   render(s, cached), lost(what, why)
//                    optional: paint the snapshot, or its absence, in
//                    place of the strip, as `render` and `lost` do
//   chosen()         optional: set up anything that depends on which
//                    receiver it is, such as what it measures; called
//                    once the receiver is known and on every change
//   lasting          optional: the last snapshot is kept in the
//                    browser's storage, not the tab's, so a reload
//                    paints it at once whatever the session
let page = null;
let running = null;
let again = false;

// `asked` is set for a read the reader asked for by hand, which is
// tried even while the link is down: they may know better.
function refresh(asked = false) {
  if (running) {
    again = true;
    return;
  }
  // Cleared when the link went; read again when it comes back.
  if (page.daemon && linkUp === false && !asked) return;
  const control = new AbortController();
  running = control;
  readStarted();
  page
    .load(control.signal)
    .catch((e) => {
      if (!(e instanceof Superseded)) page.clear(e.message, true);
    })
    .finally(() => {
      if (running !== control) return;
      running = null;
      if (again) {
        again = false;
        refresh();
      }
    });
}

// Abandon whatever is in flight and read again.
function renew(asked = false) {
  running?.abort();
  running = null;
  again = false;
  refresh(asked);
}

// How long after the last change the reader made -- a resize, a drag,
// the columns, the range -- a page reads again, in milliseconds.  A
// resize fires dozens a second, and a drag fires on every synced chart.
const COALESCE = 120;
let settling = null;

// Read again once changes stop coming, abandoning any read in flight.
function soon() {
  clearTimeout(settling);
  settling = setTimeout(() => renew(), COALESCE);
}

// Clear first, then read: what is shown is about to be wrong.
function restart(why, bad = false) {
  running?.abort();
  running = null;
  again = false;
  page.clear(why, bad);
  refresh();
}

function linkIs(up) {
  if (up === linkUp) return;
  const was = linkUp;
  linkUp = up;
  // The first answer for a receiver is not a change.
  if (was === null) return;
  listReceivers();
  if (up) {
    if (page.daemon) restart(`reading ${unitName(unit)}...`);
    else refresh();
  } else if (page.daemon) {
    running?.abort();
    running = null;
    again = false;
    page.clear("the link is down", true);
  } else {
    refresh();
  }
}

function switchTo(serial) {
  unit = serial;
  carryUnit();
  linkUp = null;
  // The strip too: the last unit's numbers are not this one's.
  edge($("status"), "");
  showHtml($("status"), `<span class="muted">reading ${esc(unitName(unit))}...</span>`);
  paintCached();
  listReceivers();
  tick();
  page.chosen?.();
  restart(`reading ${unitName(unit)}...`);
}

// Register the page's content and start it.  Every page calls this
// once, last.
async function content(spec) {
  page = spec;
  forgetUnknownRefresh();
  // The refresh picker's choices depend on the page's floor.
  drawRangeControl();
  colophon();
  paintCached();
  await listReceivers();
  carryUnit();
  if ($("unit")) {
    $("unit").onchange = () => switchTo($("unit").value);
    $("unit").onblur = () => receivers.length > 1 && drawPicker();
  }
  page.chosen?.();
  tick();
  setInterval(tick, STRIP_EVERY);
  setInterval(listReceivers, RECEIVERS_EVERY);
  pollSensors();
  setInterval(pollSensors, SENSORS_EVERY);
  if (page.every) {
    setInterval(() => {
      if (page.auto()) refresh();
    }, page.every);
  }
  refresh();
  schedule();
}

// ------------------------------------------------------------ colophon

// Whose this is, under what license, and where its source and issue
// tracker are, from the server's own package metadata.  Left empty if
// the server cannot say.
async function colophon() {
  const about = await getJson("/api/about");
  if (about.error || !$("colophon")) return;
  const link = (href, text) => `<a href="${esc(href)}">${esc(text)}</a>`;
  $("colophon").innerHTML = [
    `© ${esc(about.copyright)}`,
    esc(about.license),
    `smartclock-web ${esc(about.version)}`,
    link(about.repository, "github"),
    link(`${about.repository}/issues`, "issues"),
  ].join(" · ");
}

// ---------------------------------------------------------- time range
//
// The range control works as Grafana's dashboards do:
//
//   - a range is "the last N units" up to now, moving with the clock,
//     or a fixed pair; a drag on a chart zooms to a fixed pair;
//   - the back and forward buttons move it by half its length; zoom
//     out doubles it about its center, as a double click on a chart
//     does; the keys are `t Left`, `t Right`, `t -`, `t +` (halve it)
//     and `t a` (fix it where it is), and Ctrl+Z zooms out too;
//   - each change of range is a step the browser's Back button undoes;
//   - a refresh picker, Auto unless chosen otherwise, says how often
//     the range is read again.
//
// Two departures.  A range moved or zoomed out to end within half its
// length of now becomes the moving range of its length, where Grafana's
// dashboards slide on into a future with no readings.  And a fixed
// range is read again only until a read has started after its end;
// past that its readings cannot change.
//
// The range rides in the address (`last=SECONDS`, `last=all`, or
// `from=..&to=..` in unix seconds) so a reload or a shared link shows
// the same window.  Grafana's forms are read too -- `from=now-6h&to=now`,
// epoch milliseconds, ISO times -- and rewritten as these, as is the
// older `range=SECONDS`.

const RANGE_UNITS = [["min", 60], ["h", 3600], ["d", 86400]];
const RANGE_PRESETS = [
  ["1h", 3600], ["6h", 21600], ["24h", 86400], ["48h", 172800],
  ["7d", 604800], ["30d", 2592000],
];
// The address keys that hold the range.
const RANGE_KEYS = ["last", "from", "to", "range"];
// The shortest window a zoom makes, in seconds.
const SHORTEST_WINDOW = 60;
// What a zoom out multiplies the window by, and a zoom in divides it by.
const ZOOM = 2;
// The fraction of the window a step moves it by, and how near now a
// window must end to become the moving one.
const STEP = 0.5;

// `last`: seconds, or "all"; `from`/`to`: unix seconds when absolute.
let range = { last: 3600, from: null, to: null };
// The page's default length, in seconds.
let rangeFallback = 3600;

// Grafana's relative instants: "now", or "now-" a count and a unit.
// Its calendar units (months, years) and rounding (`now/d`) are not
// read.
const RELATIVE = /^now(?:-(\d+)([smhdw]))?$/;
const RELATIVE_UNITS = { s: 1, m: 60, h: 3600, d: 86400, w: 604800 };
// A bare number above this is epoch milliseconds, as Grafana writes,
// and below it unix seconds, as this page does: 1e11 seconds is the
// year 5138, 1e11 milliseconds 1973.
const MILLISECONDS_ABOVE = 1e11;

// An instant from the address: `{ ago }` in seconds before now, or
// `{ at }` in unix seconds; null if it is neither.
function instant(text) {
  if (text === null) return null;
  const relative = RELATIVE.exec(text);
  if (relative) {
    return { ago: relative[1] ? Number(relative[1]) * RELATIVE_UNITS[relative[2]] : 0 };
  }
  if (/^\d+(\.\d+)?$/.test(text)) {
    const n = Number(text);
    return { at: n > MILLISECONDS_ABOVE ? n / 1000 : n };
  }
  const parsed = Date.parse(text);
  return Number.isFinite(parsed) ? { at: parsed / 1000 } : null;
}

// Read the range from the address, and write it back in this page's
// own form.
function readRange(fallback) {
  rangeFallback = fallback ?? rangeFallback;
  range = rangeFrom(new URLSearchParams(location.search));
  rememberRange();
}

function rangeFrom(v) {
  const from = instant(v.get("from")), to = instant(v.get("to"));
  if (from && to) {
    const now = Date.now() / 1000;
    // Up to now is a moving range, however its start is written.
    const length = from.ago ?? now - from.at;
    if (to.ago === 0 && length > 0) return { last: Math.round(length), from: null, to: null };
    const start = from.at ?? now - from.ago, end = to.at ?? now - to.ago;
    if (end > start) return { last: null, from: start, to: end };
  }
  const last = v.get("last") ?? v.get("range");
  if (last === "all" || last === "null") return { last: "all", from: null, to: null };
  if (last && Number(last) > 0) return { last: Number(last), from: null, to: null };
  return { last: rangeFallback, from: null, to: null };
}

// The bounds to ask the server for, in unix seconds; null is open.
function rangeBounds() {
  if (range.last === "all") return { from: 0, to: null, seconds: null };
  if (range.last !== null) {
    const to = Date.now() / 1000;
    return { from: to - range.last, to, seconds: range.last };
  }
  return { from: range.from, to: range.to, seconds: range.to - range.from };
}

// Whether the range moves with the clock.
const moving = () => range.last !== null;
// Whether reading the range again can show anything new: it moves, or
// a fixed one, such as a note's, ends after the last read started.
const growing = () => moving() || range.to > readAt / 1000;

function rememberRange(push = false) {
  const fixed = !moving();
  remember({
    last: fixed ? null : range.last,
    from: fixed ? Math.round(range.from) : null,
    to: fixed ? Math.round(range.to) : null,
    range: null,
  }, push);
}

// A length in seconds as the biggest whole unit that divides it.
function splitLength(secs) {
  for (const [name, size] of [...RANGE_UNITS].reverse()) {
    if (secs >= size && Number.isInteger(secs / size)) return [secs / size, size];
  }
  return [Math.max(1, Math.round(secs / 60)), 60];
}

function shortTime(t) {
  const d = new Date(t * 1000);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ` +
    `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

// The control's element and what the page does on a change, kept so
// that a change from anywhere -- the control, a drag, a key, Back --
// is drawn and read the same way.
let rangeEl = null;
let rangeChanged = null;

// Build the control into `el`; `changed` is called after every change.
function rangeControl(el, changed) {
  rangeEl = el;
  rangeChanged = changed;
  refreshChoice = refreshFrom(new URLSearchParams(location.search));
  drawRangeControl();
}

// Make `next` the range: into the address as a step Back undoes, onto
// the control, and read.  Charts synced by cursor each report the same
// drag, so a range that is already the one shown is not a change.
function setRange(next) {
  if (next.last === range.last && next.from === range.from && next.to === range.to) return;
  range = next;
  rememberRange(true);
  rangeShown();
}

// Draw the control for the range now set, and read it.
function rangeShown() {
  drawRangeControl();
  schedule();
  rangeChanged?.();
}

// A fixed window, from a drag, a note or a step.
function fixRange(from, to) {
  if (to > from) setRange({ last: null, from, to });
}

// The moving window of `length` seconds.
function moveWith(length) {
  setRange({ last: Math.max(SHORTEST_WINDOW, Math.round(length)), from: null, to: null });
}

// Back to a window moving with the clock, of the length shown.
function liveAgain() {
  moveWith(rangeBounds().seconds || rangeFallback);
}

// A window that would end within a step of now, or later, is the moving
// window of its length; an earlier one stays fixed.
function settle(from, to) {
  const length = to - from;
  if (to >= Date.now() / 1000 - length * STEP) moveWith(length);
  else fixRange(from, to);
}

// Move by a step, earlier (-1) or later (1).
function step(direction) {
  if (range.last === "all") return;
  const { from, to, seconds } = rangeBounds();
  const by = direction * seconds * STEP;
  if (direction > 0) settle(from + by, to + by);
  else fixRange(from + by, to + by);
}

// Scale the window about its center: ZOOM zooms out, 1 / ZOOM in.
function zoom(factor) {
  if (range.last === "all") return;
  const { from, to, seconds } = rangeBounds();
  const half = Math.max(SHORTEST_WINDOW, seconds * factor) / 2;
  const center = (from + to) / 2;
  if (factor > 1) settle(center - half, center + half);
  else fixRange(center - half, center + half);
}

const zoomOut = () => zoom(ZOOM);
const zoomIn = () => zoom(1 / ZOOM);

// Fix a moving window where it is now.
function fixWhereItIs() {
  if (!moving() || range.last === "all") return;
  const { from, to } = rangeBounds();
  fixRange(from, to);
}

// The window shown, as times, for a span that is always present, so the
// right-aligned buttons after it stay where they are.
function shownSpan() {
  if (range.last === "all") return "all";
  const { from, to } = rangeBounds();
  return `${shortTime(from)} – ${shortTime(to)}`;
}

function drawRangeControl() {
  const el = rangeEl;
  if (!el) return;
  const relative = moving();
  const all = range.last === "all";
  // A fixed range shows its own length, so typing over it starts from
  // what is on screen; typing makes it the moving range of that length.
  const [n, size] = all ? [1, 3600]
    : relative ? splitLength(range.last)
    : splitLength(Math.round(range.to - range.from));
  const disabled = (off) => (off ? " disabled" : "");
  el.innerHTML =
    RANGE_PRESETS.map(([label, secs]) =>
      `<button data-last="${secs}" aria-pressed="${range.last === secs}">${label}</button>`).join(" ") +
    ` <button data-last="all" aria-pressed="${all}">all</button>` +
    ` <label>last <input id="range-n" type="number" min="1" step="1" value="${n}" ` +
    `style="width:5em"> ` +
    `<select id="range-unit">` +
    RANGE_UNITS.map(([name, s]) =>
      `<option value="${s}"${s === size ? " selected" : ""}>${name}</option>`).join("") +
    `</select></label>` +
    ` <span id="range-shown" class="muted">${esc(shownSpan())}</span>` +
    ` <span class="range-group">` +
    `<button id="range-back" class="glyph" title="earlier by half the window (t ←)"${disabled(all)}>&lsaquo;</button>` +
    `<button id="range-out" class="glyph" title="zoom out (t -, Ctrl+Z, double click)"${disabled(all)}>−</button>` +
    `<button id="range-forward" class="glyph" title="later by half the window (t →)"${disabled(all || relative)}>&rsaquo;</button>` +
    `<button id="range-now" title="the same length, up to now"${disabled(relative)}>now</button>` +
    `</span> <span class="range-group">` +
    `<button id="range-reload" class="glyph" title="read again now">⟳</button>` +
    // A page with no floor is read only when asked, so it offers no
    // interval to read at.
    (refreshFloor() === null ? "" :
      `<select id="range-refresh" title="${esc(refreshTitle())}"${disabled(!growing())}>` +
      refreshOptions().map(([value, label]) =>
        `<option value="${value}"${value === floored(refreshChoice) ? " selected" : ""}>${label}</option>`).join("") +
      `</select>`) +
    `</span>`;
  for (const b of el.querySelectorAll("button[data-last]")) {
    b.onclick = () =>
      setRange({ last: b.dataset.last === "all" ? "all" : Number(b.dataset.last), from: null, to: null });
  }
  const setLast = () => {
    const count = Number($("range-n").value), unitSize = Number($("range-unit").value);
    if (count > 0) setRange({ last: count * unitSize, from: null, to: null });
  };
  $("range-n").onchange = setLast;
  $("range-unit").onchange = setLast;
  $("range-back").onclick = () => step(-1);
  $("range-out").onclick = () => zoomOut();
  $("range-forward").onclick = () => step(1);
  $("range-now").onclick = liveAgain;
  $("range-reload").onclick = () => renew(true);
  if ($("range-refresh")) $("range-refresh").onchange = () => {
    refreshChoice = $("range-refresh").value;
    rememberRefresh();
    drawRangeControl();
    schedule();
  };
}

// Grafana's time keys: `t`, then the second key within this many ms.
const CHORD = 1000;
// The second key, by its `key`, and what it does.
const TIME_KEYS = {
  ArrowLeft: () => step(-1),
  ArrowRight: () => step(1),
  "-": zoomOut,
  "+": zoomIn,
  // The + key unshifted, as Grafana takes it.
  "=": zoomIn,
  a: fixWhereItIs,
};
// Keys that only modify the next, and so neither start nor end a chord.
const MODIFIERS = new Set(["Shift", "Control", "Alt", "Meta"]);
// When `t` was pressed, as the event's timeStamp; -Infinity when no
// chord is open.
let chordAt = -Infinity;
addEventListener("keydown", (e) => {
  if (!rangeEl || e.defaultPrevented || MODIFIERS.has(e.key)) return;
  // Keys typed into a control are the control's: arrows move a select
  // and `t` is text.
  if (e.target.closest?.("input, select, textarea, [contenteditable]")) return;
  if (e.ctrlKey && !e.altKey && !e.metaKey && e.key === "z") {
    e.preventDefault();
    zoomOut();
    return;
  }
  if (e.ctrlKey || e.altKey || e.metaKey) return;
  const action = TIME_KEYS[e.key];
  if (action && e.timeStamp - chordAt <= CHORD) {
    e.preventDefault();
    chordAt = -Infinity;
    action();
    return;
  }
  chordAt = e.key === "t" ? e.timeStamp : -Infinity;
});

// Back and Forward: the range from the address returned to, and
// everything else -- the receiver, the columns -- as it is now, since
// only a change of range is a step.
addEventListener("popstate", () => {
  if (!rangeEl) return;
  const returned = new URLSearchParams(location.search);
  const q = new URLSearchParams(remembered);
  for (const k of RANGE_KEYS) {
    if (returned.has(k)) q.set(k, returned.get(k));
    else q.delete(k);
  }
  range = rangeFrom(q);
  const s = q.toString();
  history.replaceState(null, "", location.pathname + (s ? `?${s}` : ""));
  remembered = location.search;
  rememberRange();
  rangeShown();
});

// ------------------------------------------------------------- refresh
//
// How often the range is read again.  Auto, as Grafana's does, reads
// about once per pixel's worth of time across the window, here rounded
// up to the next of Grafana's intervals; never more often than the
// page's floor, which is what one read of it costs.  Paused while the
// tab is hidden, and put off while a read is still running or the
// pointer is on a chart or text is selected, since each read redraws
// the page and would take the cursor readout, a drag in progress or the
// selection with it.

const REFRESH_INTERVALS = [
  ["5s", 5], ["10s", 10], ["30s", 30], ["1m", 60], ["5m", 300], ["15m", 900],
  ["30m", 1800], ["1h", 3600], ["2h", 7200], ["1d", 86400],
];
const REFRESH_OFF = "off";
const REFRESH_AUTO = "auto";
const REFRESH_DEFAULT = REFRESH_AUTO;
// The window Auto assumes for `all`, whose length the page does not
// know: the longest preset.
const ALL_SPAN = RANGE_PRESETS[RANGE_PRESETS.length - 1][1];
// How long a refresh put off waits to try again, in ms.
const PUT_OFF_WAIT = 1000;

// "off", "auto", or one of REFRESH_INTERVALS' names: as asked, which may
// be faster than this page's floor.  The address and the links keep it
// so, for a page with a lower floor; this page reads no faster than its
// floor, and its picker shows it `floored`.
let refreshChoice = REFRESH_DEFAULT;
// The pending timer for the next read, if any.
let refreshTimer = null;
// When the last read started, in ms since the epoch.
let readAt = Date.now();

// The page's floor in seconds, or null on a page without a range.
const refreshFloor = () => page?.floor ?? null;

// An interval's length in seconds, by its name; undefined for Off and Auto.
const refreshSeconds = (name) => REFRESH_INTERVALS.find(([n]) => n === name)?.[1];

// Every refresh the picker knows, on a page of any floor.
const REFRESH_KNOWN = [REFRESH_OFF, REFRESH_AUTO, ...REFRESH_INTERVALS.map(([name]) => name)];

function refreshFrom(v) {
  const asked = v.get("refresh");
  return REFRESH_KNOWN.includes(asked) ? asked : REFRESH_DEFAULT;
}

// Take a refresh the picker does not know, a typo or an old link, out
// of the address, and so off the links, on every page that writes its
// address.  One merely faster than this page's floor is known, and
// stays.
function forgetUnknownRefresh() {
  const asked = new URLSearchParams(location.search).get("refresh");
  if (asked !== null && !REFRESH_KNOWN.includes(asked)) remember({ refresh: null });
}

function rememberRefresh() {
  remember({ refresh: refreshChoice === REFRESH_DEFAULT ? null : refreshChoice });
}

// A choice faster than the page's floor, from an address made on
// another page, as the fastest the picker does offer: it cannot show
// what it does not offer.
function floored(choice) {
  const floor = refreshFloor() ?? 0;
  const secs = refreshSeconds(choice);
  if (secs === undefined || secs >= floor) return choice;
  return REFRESH_INTERVALS.find(([, s]) => s >= floor)[0];
}

// The choices the picker offers: none faster than the page's floor.
function refreshOptions() {
  const floor = refreshFloor() ?? 0;
  return [
    [REFRESH_OFF, "Off"],
    [REFRESH_AUTO, "Auto"],
    ...REFRESH_INTERVALS.filter(([, secs]) => secs >= floor).map(([name]) => [name, name]),
  ];
}

// The period in seconds the range is read again at, or null for never.
function refreshEvery() {
  const floor = refreshFloor();
  if (floor === null || !growing() || refreshChoice === REFRESH_OFF) return null;
  if (refreshChoice !== REFRESH_AUTO) return Math.max(floor, refreshSeconds(refreshChoice));
  const span = rangeBounds().seconds ?? ALL_SPAN;
  const wanted = Math.max(floor, span / Math.max(1, innerWidth));
  return (REFRESH_INTERVALS.find(([, secs]) => secs >= wanted) ?? REFRESH_INTERVALS.at(-1))[1];
}

function refreshTitle() {
  if (!growing()) return "a range now past is not read again";
  const every = refreshEvery();
  return every === null ? "not read again" : `read again every ${every} s`;
}

// Set the timer for the next read, replacing any set before.
function schedule() {
  clearTimeout(refreshTimer);
  const every = refreshEvery();
  if (every === null) return;
  refreshTimer = setTimeout(due, every * 1000);
}

function due() {
  if (document.hidden) return;
  if (running || document.querySelector(".u-over:hover") || String(getSelection() ?? "")) {
    refreshTimer = setTimeout(due, PUT_OFF_WAIT);
    return;
  }
  refresh();
}

// A read has started, whatever started it: the next is timed from it,
// and the control's times and picker follow.
function readStarted() {
  readAt = Date.now();
  schedule();
  const shownEl = $("range-shown");
  if (shownEl) update(shownEl, "textContent", shownSpan());
  const picker = $("range-refresh");
  if (picker) {
    update(picker, "disabled", !growing());
    update(picker, "title", refreshTitle());
  }
}

// A hidden tab is not read; on its return it is, once a read is due.
document.addEventListener("visibilitychange", () => {
  const every = refreshEvery();
  if (document.hidden || every === null) return;
  clearTimeout(refreshTimer);
  refreshTimer = setTimeout(due, Math.max(0, readAt + every * 1000 - Date.now()));
});
