// Every page must behave the same way at the edges: on a change of
// receiver, when an answer arrives late for a receiver no longer
// chosen, when the daemon goes and when it comes back, when a receiver
// appears, and in the strip across all of it.  So every test here runs
// against every page.

import { expect, test } from "@playwright/test";

import { Fake, receiver } from "./fake.mjs";

// An exception a page does not catch fails the test it happened in,
// whatever the test was checking: a chart that throws while drawing is
// left half built, which no assertion about its title notices.
const thrown = new WeakMap();
test.beforeEach(({ page }) => {
  thrown.set(page, []);
  page.on("pageerror", (e) => thrown.get(page).push(e.message));
});
test.afterEach(({ page }) => {
  expect(thrown.get(page), "uncaught exceptions in the page").toEqual([]);
});

const A = "1111A11111";
const B = "2222A22222";

// For each page: where it is, which endpoints its content comes from,
// and whose data it is showing -- the serial, or null when it shows
// none.
const PAGES = [
  {
    name: "live",
    path: "/",
    reads: ["history", "journal", "info"],
    daemon: false,
    whose: async (page) => {
      const about = await page.locator("#about").textContent();
      return [A, B].find((s) => about.includes(s)) ?? null;
    },
  },
  {
    name: "status",
    path: "/status",
    reads: ["status"],
    daemon: true,
    whose: async (page) => {
      const text = await page.locator("#screen").textContent();
      return text.match(/^screen of (\S+)/)?.[1] ?? null;
    },
  },
  {
    name: "stability",
    path: "/adev",
    reads: ["adev"],
    daemon: false,
    whose: async (page) => {
      const state = await page.locator("#state").textContent();
      return state.includes("111readings") ? A : state.includes("222readings") ? B : null;
    },
  },
];

// The strip names neither serial, so each unit's snapshot carries its
// own mode.
const MODE = { [A]: "Locked", [B]: "Holdover" };
const stripWhose = async (page) => {
  const text = await page.locator("#status").textContent();
  return Object.keys(MODE).find((s) => text.includes(MODE[s])) ?? null;
};

function twoUnits() {
  return new Fake([receiver(A, MODE[A], 111), receiver(B, MODE[B], 222)]);
}

async function open(page, fake, path, serial = A) {
  await fake.install(page);
  await page.goto(`${path}?receiver=${serial}`);
}

// Watch `probe` until `until` ms have passed, and return every value it
// took, so a test can say what never appeared as well as what did.
async function watch(page, probe, until) {
  const seen = new Set();
  const end = Date.now() + until;
  while (Date.now() < end) {
    seen.add(await probe(page));
    await page.waitForTimeout(100);
  }
  return seen;
}

test("a unit is shown only what it measures, and follows a switch", async ({ page }) => {
  const measured = (without) =>
    ["time_interval_s", "efc_percent", "tracking", "temperature_c", "tfom", "ffom", "not_tracking"]
      .filter((c) => c !== without);
  const fake = new Fake([
    receiver(A, MODE[A], 111, measured("temperature_c")),
    receiver(B, MODE[B], 222, measured(null)),
  ]);
  await open(page, fake, "/");
  await expect.poll(() => stripWhose(page)).toBe(A);
  await expect(page.locator("#status")).not.toContainText("internal temp");
  await expect(page.locator('#columns input[data-col="temperature_c"]')).toHaveCount(0);
  await page.locator("#unit").selectOption(B);
  await expect.poll(() => stripWhose(page)).toBe(B);
  await expect(page.locator("#status")).toContainText("internal temp");
  await expect(page.locator('#columns input[data-col="temperature_c"]')).toHaveCount(1);
});

test("a note is marked on the charts and named when the cursor is on it", async ({ page }) => {
  await open(page, twoUnits(), "/", B);
  await expect(page.locator("#journal-tabs")).toContainText("notes (1)");
  await page.waitForFunction(() => charts.length > 0 && notes.length > 0);
  const { x, y } = await page.evaluate(() => {
    const chart = charts[0];
    const box = chart.over.getBoundingClientRect();
    return { x: box.left + chart.valToPos(notes[0].at, "x"), y: box.top + box.height / 2 };
  });
  await page.mouse.move(x, y);
  await expect(page.locator("#readout")).toContainText(`note of ${B}`);
  await expect(page.locator("#note-tip")).toBeVisible();
  await expect(page.locator("#note-tip")).toHaveText(`note of ${B}`);
  await page.mouse.move(x + 40, y);
  await expect(page.locator("#readout")).not.toContainText("note of");
  await expect(page.locator("#note-tip")).toBeHidden();
});

test("a note near the right edge is shown inside the window", async ({ page }) => {
  await open(page, twoUnits(), "/", B);
  await page.waitForFunction(() => charts.length > 0);
  const edge = await page.evaluate(() => {
    const chart = charts[0];
    chart.cursor.left = chart.over.clientWidth - 2;
    chart.cursor.top = 10;
    noteTip(chart, "a note long enough to run well past the right edge of the window if it were placed to the right");
    const r = document.getElementById("note-tip").getBoundingClientRect();
    return { left: r.left, right: r.right, width: innerWidth };
  });
  expect(edge.left).toBeGreaterThanOrEqual(0);
  expect(edge.right).toBeLessThanOrEqual(edge.width);
});

for (const path of ["/", "/compare"]) {
  test(`every chart in the ${path} stack plots the same time at the same x`, async ({ page }) => {
    // Short enough that a scrollbar appears partway down the stack as
    // charts are added (the config shows scrollbars).
    await page.setViewportSize({ width: 1200, height: 700 });
    await open(page, twoUnits(), path, B);
    await page.waitForFunction(() => charts.length > 1);
    const edges = await page.evaluate(() =>
      charts.map((c) => {
        const box = c.over.getBoundingClientRect();
        return [Math.round(box.left), Math.round(box.width)];
      }),
    );
    expect(new Set(edges.map(String)).size, JSON.stringify(edges)).toBe(1);
  });
}

// Drag across the middle half of the first chart.
async function dragAcross(page) {
  const box = await page.evaluate(() => charts[0].over.getBoundingClientRect().toJSON());
  const y = box.y + box.height / 2;
  await page.mouse.move(box.x + box.width / 4, y);
  await page.mouse.down();
  await page.mouse.move(box.x + (box.width * 3) / 4, y, { steps: 5 });
  await page.mouse.up();
}

// The range in the address: `last`, or the fixed pair.
function shown(page) {
  const q = new URL(page.url()).searchParams;
  return { last: q.get("last"), from: Number(q.get("from")), to: Number(q.get("to")) };
}

// Open `path` with `query` in the address, once its control is drawn.
async function openAt(page, path, query) {
  await twoUnits().install(page);
  await page.goto(`${path}?receiver=${B}&${query}`);
  await expect(page.locator("#range-back")).toBeVisible();
  await page.waitForFunction("page !== null && unit !== null");
}

// A fixed hour, a day ago, which no step or zoom below brings near now.
const DAY_AGO = Math.round(Date.now() / 1000) - 86400;
const FIXED_HOUR = `from=${DAY_AGO}&to=${DAY_AGO + 3600}`;

for (const path of ["/", "/compare"]) {
  test(`a drag on the ${path} charts fixes the range, and a double click zooms out`, async ({ page }) => {
    await openAt(page, path, "last=21600");
    await page.waitForFunction(() => charts.length > 1);
    await dragAcross(page);
    await expect.poll(() => shown(page).last).toBeNull();
    const dragged = shown(page);
    expect(dragged.to - dragged.from).toBeGreaterThan(0);
    await page.waitForFunction(() => charts.length > 1);
    await page.evaluate(() => charts[0].over.dispatchEvent(new MouseEvent("dblclick")));
    // The recorded history is long past, so the zoomed window stays fixed.
    await expect.poll(() => shown(page).to - shown(page).from).toBeGreaterThan(dragged.to - dragged.from + 1);
    const out = shown(page);
    expect(Math.abs(out.to - out.from - 2 * (dragged.to - dragged.from))).toBeLessThanOrEqual(2);
    expect(Math.abs(out.from + out.to - dragged.from - dragged.to)).toBeLessThanOrEqual(2);
  });
}

test("‹ and › move a fixed range by half, − doubles it, and Back undoes each", async ({ page }) => {
  await openAt(page, "/", FIXED_HOUR);
  await page.locator("#range-back").click();
  await expect.poll(() => shown(page).from).toBe(DAY_AGO - 1800);
  await page.locator("#range-forward").click();
  await expect.poll(() => shown(page).from).toBe(DAY_AGO);
  await page.locator("#range-out").click();
  await expect.poll(() => shown(page)).toEqual({ last: null, from: DAY_AGO - 1800, to: DAY_AGO + 5400 });
  await page.goBack();
  await expect.poll(() => shown(page).from).toBe(DAY_AGO);
  await expect(page.locator(".u-over").first()).toBeVisible();
  await page.goBack();
  await expect.poll(() => shown(page).from).toBe(DAY_AGO - 1800);
  await page.goForward();
  await expect.poll(() => shown(page).from).toBe(DAY_AGO);
  // The control is drawn for the range returned to.
  await expect(page.locator("#ranges")).toContainText(
    await page.evaluate((t) => shortTime(t), DAY_AGO),
  );
});

test("a moving range steps back to a fixed one, and forward to moving again", async ({ page }) => {
  await openAt(page, "/", "last=3600");
  await expect(page.locator("#range-forward")).toBeDisabled();
  await page.locator("#range-back").click();
  await expect.poll(() => shown(page).last).toBeNull();
  const back = shown(page);
  expect(back.to - back.from).toBe(3600);
  expect(Math.abs(back.to - (Date.now() / 1000 - 1800))).toBeLessThan(60);
  await expect(page.locator("#range-refresh")).toBeDisabled();
  await page.locator("#range-forward").click();
  await expect.poll(() => shown(page).last).toBe("3600");
  await page.locator("#range-out").click();
  await expect.poll(() => shown(page).last).toBe("7200");
});

test("the range buttons stay where they are as the range changes", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await openAt(page, "/", "last=3600");
  const places = () =>
    page.locator("#ranges button").evaluateAll((bs) =>
      bs.map((b) => `${b.id || b.textContent}@${Math.round(b.getBoundingClientRect().x)}`));
  // Measured once the page is drawn, and again once each new range is:
  // the charts make the page taller than the window, and the scrollbar
  // that brings shifts the right-aligned buttons by its width.  Returns
  // when the read that drew it started, for the next wait to pass.
  const drawn = async (since) =>
    (await page.waitForFunction(
      (t) => readAt > t && running === null && charts.length > 0 && readAt,
      since,
    )).jsonValue();
  const first = await drawn(0);
  const live = await places();
  // One height and one top for every control, so their text lines up.
  const boxes = await page.locator("#ranges button, #ranges select, #ranges input").evaluateAll((es) =>
    es.map((e) => { const r = e.getBoundingClientRect(); return `${Math.round(r.top)}+${Math.round(r.height)}`; }));
  expect(new Set(boxes).size, boxes.join(" ")).toBe(1);
  await page.locator("#range-back").click();
  await expect.poll(() => shown(page).last).toBeNull();
  const back = await drawn(first);
  expect(await places()).toEqual(live);
  await page.locator("#range-forward").click();
  await expect.poll(() => shown(page).last).toBe("3600");
  await drawn(back);
  expect(await places()).toEqual(live);
});

test("Grafana's time keys move and zoom the range", async ({ page }) => {
  await openAt(page, "/", FIXED_HOUR);
  const chord = async (key) => {
    await page.keyboard.press("t");
    await page.keyboard.press(key);
  };
  await chord("ArrowLeft");
  await expect.poll(() => shown(page).from).toBe(DAY_AGO - 1800);
  await chord("ArrowRight");
  await expect.poll(() => shown(page).from).toBe(DAY_AGO);
  await chord("-");
  await expect.poll(() => shown(page).from).toBe(DAY_AGO - 1800);
  // As typed: Shift, then the key, which must not end the chord.
  await chord("Shift+Equal");
  await expect.poll(() => shown(page).from).toBe(DAY_AGO);
  await page.keyboard.press("Control+z");
  await expect.poll(() => shown(page).from).toBe(DAY_AGO - 1800);
  // An arrow without the `t` first, or typed into a control, is not a
  // step.
  await page.keyboard.press("ArrowLeft");
  await page.locator("#columns input").first().focus();
  await chord("ArrowLeft");
  await page.waitForTimeout(300);
  expect(shown(page).from).toBe(DAY_AGO - 1800);
  await page.locator("#columns input").first().blur();
  await page.locator('#ranges button[data-last="21600"]').click();
  await expect.poll(() => shown(page).last).toBe("21600");
  await chord("a");
  await expect.poll(() => shown(page).last).toBeNull();
  expect(shown(page).to - shown(page).from).toBe(21600);
});

test("Grafana's forms of the range are read and rewritten", async ({ page }) => {
  await openAt(page, "/", "from=now-6h&to=now");
  expect(shown(page)).toEqual({ last: "21600", from: 0, to: 0 });
  await page.goto(`/?receiver=${B}&from=${DAY_AGO * 1000}&to=${(DAY_AGO + 3600) * 1000}`);
  await expect.poll(() => shown(page)).toEqual({ last: null, from: DAY_AGO, to: DAY_AGO + 3600 });
  await page.goto(`/?receiver=${B}&from=${new Date(DAY_AGO * 1000).toISOString()}&to=now-1h`);
  await expect.poll(() => shown(page).from).toBe(DAY_AGO);  // A fixed start up to now still moves with the clock, as in Grafana.
  await page.goto(`/?receiver=${B}&from=${DAY_AGO * 1000}&to=now`);
  await expect.poll(() => shown(page).last).not.toBeNull();
  expect(Math.abs(Number(shown(page).last) - 86400)).toBeLessThan(60);
});

test("the satellite counts share a chart, each named in its own color", async ({ page }) => {
  const fake = twoUnits();
  fake.everyColumn = true;
  await fake.install(page);
  await page.goto(`/?receiver=${B}&last=3600`);
  await page.waitForFunction(() => charts.some((c) => c.smartclockLines.length === 2));
  const pair = await page.evaluate(() => {
    const chart = charts.find((c) => c.smartclockLines.length === 2);
    const heading = chart.root.querySelector(".u-title");
    return {
      columns: chart.smartclockLines.map((l) => l.column),
      colored: [...heading.querySelectorAll("span[style]")].map((s) => s.textContent),
    };
  });
  expect(pair.columns).toEqual(["tracking", "not_tracking"]);
  expect(pair.colored).toEqual(["tracked", "not tracked"]);
  // A cell apiece in the readout, colored as the lines are.
  const keys = await page.locator("#readout .k[style]").allTextContents();
  expect(keys).toEqual(["# sats tracked", "# sats not tracked"]);
});

// A fake with a room thermometer and hygrometer, and the receiver's
// temperature chart to sit them under.
function withSensors() {
  const fake = twoUnits();
  fake.everyColumn = true;
  fake.sensors = [
    { name: "room", quantity: "temperature", unit: "C", value: 21.5 },
    { name: "bench", quantity: "temperature", unit: "C", value: 23 },
    { name: "room", quantity: "humidity", unit: "%RH", value: 41 },
  ];
  return fake;
}

test("the host's sensors are charted below the receiver's temperature, on its time axis", async ({ page }) => {
  await withSensors().install(page);
  await page.goto(`/?receiver=${B}&last=3600`);
  await page.waitForFunction(() => charts.some((c) => c.smartclockLines[0].column.startsWith("sensor:")));
  const stack = await page.evaluate(() => charts.map((c) => c.smartclockLines[0].column));
  const at = stack.indexOf("temperature_c");
  expect(stack.slice(at, at + 3)).toEqual(["temperature_c", "sensor:temperature", "sensor:humidity"]);
  // One time axis for the whole stack.
  const axes = await page.evaluate(() => new Set(charts.map((c) => c.data[0].join(","))).size);
  expect(axes).toBe(1);
  const heading = await page.evaluate(() => {
    const chart = charts.find((c) => c.smartclockLines[0].column === "sensor:temperature");
    const title = chart.root.querySelector(".u-title");
    return { text: title.textContent, hover: title.title };
  });
  expect(heading.text).toBe("Ambient temperature, C: bench, room");
  expect(heading.hover).toContain("/sys/fake/room");
});

test("with sensors joined in, the readout has a value for every line wherever the cursor is", async ({ page }) => {
  await withSensors().install(page);
  await page.goto(`/?receiver=${B}&last=3600`);
  await page.waitForFunction(() => charts.some((c) => c.smartclockLines[0].column === "sensor:temperature"));
  const box = await page.evaluate(() => charts[0].over.getBoundingClientRect().toJSON());
  for (const at of [0.2, 0.3, 0.31, 0.32]) {
    await page.mouse.move(box.x + box.width * at, box.y + box.height / 2);
    const cells = await page.locator("#readout .v").allTextContents();
    // The time, then a value per line: none dashed.
    expect(cells.slice(1).filter((v) => v === "--"), cells.join(" ")).toEqual([]);
  }
});

test("a sensor keeps its color on every chart", async ({ page }) => {
  await withSensors().install(page);
  await page.goto(`/?receiver=${B}&last=3600`);
  await page.waitForFunction(() => charts.some((c) => c.smartclockLines[0].column === "sensor:humidity"));
  const colors = await page.evaluate(() =>
    charts
      .flatMap((c) => c.smartclockLines)
      .filter((l) => l.name === "room")
      .map((l) => l.color),
  );
  expect(colors.length).toBe(2);
  expect(colors[0]).toBe(colors[1]);
});

test("the readout names a sensor's quantity and unit", async ({ page }) => {
  await withSensors().install(page);
  await page.goto(`/?receiver=${B}&last=3600`);
  await page.waitForFunction(() => charts.some((c) => c.smartclockLines[0].column === "sensor:humidity"));
  const names = await page.locator("#readout .k").allTextContents();
  expect(names).toContain("room temperature, C");
  expect(names).toContain("room humidity, %RH");
});

test("the sensors can be left out, and stay out across a reload", async ({ page }) => {
  await withSensors().install(page);
  await page.goto(`/?receiver=${B}&last=3600`);
  await page.locator("#columns input[data-sensors]").uncheck();
  await expect.poll(() => new URL(page.url()).searchParams.get("sensors")).toBe("off");
  await page.waitForFunction(() => charts.length && !charts.some((c) => c.smartclockLines[0].column.startsWith("sensor:")));
  await page.reload();
  await expect(page.locator("#columns input[data-sensors]")).not.toBeChecked();
});

test("a range's mean and σ are those of every reading, pooled from its buckets", async ({ page }) => {
  await twoUnits().install(page);
  await page.goto(`/?receiver=${A}`);
  const got = await page.evaluate(() => ({
    // Readings 2, 4, 6 in one bucket and 5 in another, a gap between.
    whole: pooled([3, null, 1], [4, null, 5], [Math.sqrt(8 / 3), null, 0]),
    none: pooled([0, null], [null, null], [null, null]),
    // In the chart's units: the TI is stored in seconds, drawn in ns.
    band: bandOf({
      column: "time_interval_s",
      count: [2, null],
      mean: [3e-9, null],
      deviation: [1e-9, null],
    }),
    empty: bandOf({ column: "time_interval_s", count: [null], mean: [null], deviation: [null] }),
  }));
  expect(got.whole.count).toBe(4);
  expect(got.whole.mean).toBeCloseTo(4.25, 12);
  expect(got.whole.deviation).toBeCloseTo(Math.sqrt(2.1875), 12);
  expect(got.none).toBeNull();
  expect(got.band.stats.mean).toBeCloseTo(3, 9);
  expect(got.band.stats.deviation).toBeCloseTo(1, 9);
  expect(got.band.lower).toBeCloseTo(2, 9);
  expect(got.band.upper).toBeCloseTo(4, 9);
  expect(got.empty).toEqual({ stats: null, lower: null, upper: null });
});

test("the TI always has a band of its locked readings, in the not-tracked color, broken where not locked", async ({ page }) => {
  const fake = twoUnits();
  const locked = [];
  page.on("request", (r) => {
    const q = new URL(r.url()).searchParams;
    if (r.url().includes("/api/history") && q.get("locked") === "1") locked.push(q.get("columns"));
  });
  // The locked answer with its first half of buckets empty, as a
  // stretch the receiver was not locked through.
  const answer = fake.answer.bind(fake);
  fake.answer = (endpoint, u, query) => {
    const body = answer(endpoint, u, query);
    if (endpoint !== "history" || query.get("locked") !== "1") return body;
    const half = Math.floor(body.at.length / 2);
    const emptied = (values) => values.map((v, i) => (i < half ? null : v));
    return {
      ...body,
      plots: body.plots.map((plot) => Object.fromEntries(
        Object.entries(plot).map(([k, v]) => [k, Array.isArray(v) ? emptied(v) : v]))),
    };
  };
  await fake.install(page);
  // An old address's `cloud=off` is passed over.
  await page.goto(`/?receiver=${A}&last=3600&cloud=off`);
  await expect(page.locator("#columns input[data-band]")).toHaveCount(0);
  // The TI chart's series and title, its band, the band the locked
  // answer's buckets pool to, in ns, and the solid band-colored pixels
  // before and after the first locked reading: only its mean line is
  // drawn solid in it.
  const ti = () => page.evaluate(async () => {
    const chart = charts.find((c) => c.smartclockLines[0].column === "time_interval_s");
    if (!chart?.smartclockAxis.band) return null;
    const { band } = chart.smartclockAxis;
    const receiver = new URL(location.href).searchParams.get("receiver");
    const answer = await (await fetch(`/api/history?receiver=${receiver}&columns=time_interval_s&locked=1`)).json();
    const plot = answer.plots.find((p) => p.column === "time_interval_s");
    const { left, top, width, height } = chart.bbox;
    const pixels = chart.ctx.getImageData(left, top, width, height).data;
    const color = [1, 3, 5].map((i) => parseInt(MATE.slice(i, i + 2), 16));
    const firstCovered = band.covered.findIndex((c) => c === true);
    const edge = chart.valToPos(chart.data[0][firstCovered], "x", true) - left;
    const solid = [0, 0];
    for (let i = 0; i < pixels.length; i += 4) {
      const x = (i / 4) % width;
      if (Math.abs(x - edge) > 1 && color.every((c, k) => Math.abs(pixels[i + k] - c) < 8)) solid[x < edge ? 0 : 1]++;
    }
    return {
      series: chart.series.length,
      title: chart.root.querySelector(".u-title").textContent,
      hint: chart.root.querySelector(".u-title").title,
      band: { lower: band.lower, upper: band.upper, mean: band.stats.mean },
      pooled: pooled(plot.count, scaled(plot.mean, plot.column), scaled(plot.deviation, plot.column)),
      firstCovered,
      covered: band.covered.filter((c) => c === true).length,
      uncovered: band.covered.filter((c) => c === null).length,
      solid,
    };
  });
  await expect.poll(async () => Boolean(await ti())).toBe(true);
  const on = await ti();
  // The trace and its min and max still drawn, the figures in its
  // title, pooled from the locked buckets alone.
  expect(on.series).toBe(4);
  expect(on.band.mean).toBeCloseTo(on.pooled.mean, 9);
  expect(on.band.lower).toBeCloseTo(on.pooled.mean - on.pooled.deviation, 9);
  expect(on.band.upper).toBeCloseTo(on.pooled.mean + on.pooled.deviation, 9);
  expect(on.title).toMatch(/locked: mean -?[\d.,]+ ns, σ [\d.,]+ ns$/);
  expect(on.hint).toContain(await page.evaluate(() => BAND_HINT));
  expect(locked).toContain("time_interval_s");
  // Drawn over the locked half only.
  expect(on.covered).toBeGreaterThan(1);
  expect(on.uncovered).toBeGreaterThan(0);
  expect(on.firstCovered).toBeGreaterThan(0);
  expect(on.solid[0]).toBe(0);
  expect(on.solid[1]).toBeGreaterThan(0);
  // Only the TI opts in: the EFC has no band.
  expect(await page.evaluate(() =>
    charts.find((c) => c.smartclockLines[0].column === "efc_percent").smartclockAxis.band)).toBeUndefined();
});

test("the band runs over unbroken readings only, as a line does", async ({ page }) => {
  await openAt(page, "/", "last=3600");
  const runs = await page.evaluate(() =>
    runsOf([1, 2, 3, 4, 5, 6, 7], [true, true, null, true, undefined, true, null]).map((r) => r.map(([x]) => x)));
  expect(runs).toEqual([[1, 2], [4, 6]]);
});

for (const path of ["/", "/status"]) {
  test(`the strip on ${path} shows each sensor's current reading`, async ({ page }) => {
    await withSensors().install(page);
    await page.goto(`${path}?receiver=${B}`);
    await expect(page.locator("#status .sensor")).toHaveText([
      "21.5 Croom temp",
      "23.0 Cbench temp",
      "41 %RHroom humidity",
    ]);
  });
}

test("the compare page charts the sensors below the receivers, on their time axis", async ({ page }) => {
  await withSensors().install(page);
  await page.goto(`/compare?receiver=${B}&last=86400`);
  const sensorTitle = "Ambient temperature, C";
  await page.waitForFunction((t) => charts.some((c) => c.root.querySelector(".u-title").textContent === t), sensorTitle);
  const titles = await page.evaluate(() => charts.map((c) => c.root.querySelector(".u-title").textContent));
  // Two thermometers, under the quantity's name; one hygrometer, under
  // its own.
  const first = titles.indexOf(sensorTitle);
  expect(titles.slice(first)).toEqual([sensorTitle, "Room relative humidity, %"]);
  expect(await page.evaluate(() => new Set(charts.map((c) => c.data[0].join(","))).size)).toBe(1);
});

test("with no receiver logged, the sensors are charted alone", async ({ page }) => {
  const fake = new Fake([]);
  fake.sensors = [{ name: "room", quantity: "temperature", unit: "C", value: 21.5 }];
  await fake.install(page);
  await page.goto("/?last=3600");
  await page.waitForFunction(() => charts.length === 1);
  expect(await page.evaluate(() => charts[0].smartclockLines[0].column)).toBe("sensor:temperature");
});

for (const path of ["/adev", "/compare", "/correlation"]) {
  test(`the ${path} page fits a phone's width`, async ({ page }) => {
    await page.setViewportSize({ width: 360, height: 800 });
    const fake = twoUnits();
    // Correlation needs both of its measures, and its whole log, which
    // the recording's times are inside.
    fake.everyColumn = true;
    await fake.install(page);
    await page.goto(`${path}?receiver=${B}&last=` + (path === "/correlation" ? "all" : "86400"));
    await page.waitForFunction(() => document.querySelectorAll(".uplot").length > 0);
    await page.waitForTimeout(300);
    const [scroll, client] = await page.evaluate(() => [
      document.documentElement.scrollWidth,
      document.documentElement.clientWidth,
    ]);
    expect(scroll).toBeLessThanOrEqual(client);
  });
}

for (const path of ["/", "/compare"]) {
  test(`a redraw of ${path} keeps the page where it was scrolled to`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 600 });
    await withSensors().install(page);
    await page.goto(`${path}?receiver=${B}&last=3600`);
    await page.waitForFunction(() => charts.length >= 3);
    await page.waitForTimeout(1500);
    await page.mouse.move(5, 5);
    await page.evaluate(() => window.scrollTo(0, 600));
    // What the refresh timer and the reload button run.
    const done = await page.evaluate(() => new Promise((resolve) => {
      renew(true);
      setTimeout(() => resolve(Math.round(window.scrollY)), 1500);
    }));
    expect(done).toBe(600);
  });
}

// Each page that reads again on a timer: once drawn, the charts it
// keeps across a read, as an expression, and the parts whose text a
// read of a history with other values leaves as it was.
const IN_PLACE = [
  { path: "/", drawn: "charts.length > 1", kept: "[...charts]",
    same: ["journal", "journal-tabs", "about", "facts", "readout", "note", "columns"] },
  { path: "/compare", drawn: "charts.length > 1 && deviationChart", kept: "[...charts, deviationChart]",
    same: ["compared", "note", "deviation-note"] },
];

for (const p of IN_PLACE) {
  test(`${p.path} redraws in place: the same charts, new y axes, nothing written that did not change`, async ({ page }) => {
    const fake = twoUnits();
    await open(page, fake, p.path, B);
    await page.waitForFunction(p.drawn);
    await page.evaluate((kept) => {
      window.first = { charts: (0, eval)(kept), top: charts[0].scales.y.max };
      window.written = new Set();
      window.plotsGone = 0;
      new MutationObserver((list) => {
        for (const m of list) {
          for (const n of m.removedNodes) if (n.classList?.contains("uplot")) window.plotsGone++;
          written.add(m.target.closest?.("[id]")?.id ?? m.target.parentElement?.closest("[id]")?.id);
        }
      }).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
    }, p.kept);
    // A history ten times larger needs other y axes.
    for (const u of fake.units) u.gain = 10;
    await page.evaluate(() => renew(true));
    await page.waitForFunction(() => charts[0].scales.y.max !== first.top);
    const after = await page.evaluate((kept) => {
      const now = (0, eval)(kept);
      return {
        same: now.length === first.charts.length && now.every((c, n) => c === first.charts[n]),
        plotsGone,
        written: [...written],
      };
    }, p.kept);
    expect(after.same).toBe(true);
    expect(after.plotsGone).toBe(0);
    for (const id of p.same) expect(after.written, id).not.toContain(id);
  });
}

test("the compare page keeps its charts up while it reads them again", async ({ page }) => {
  const fake = withSensors();
  // A stability measurement takes time; the old curves stay meanwhile.
  for (const unit of fake.units) unit.delay = { adev: 1000, notes: 300 };
  await fake.install(page);
  await page.goto(`/compare?receiver=${B}&last=3600`);
  await page.waitForFunction(() => charts.length >= 3 && deviationChart);
  const empty = await page.evaluate(() => new Promise((resolve) => {
    let blank = 0;
    const until = performance.now() + 2500;
    const frame = () => {
      if (!$("charts").querySelector(".uplot") || !$("chart-deviation").querySelector(".uplot")) blank++;
      if (performance.now() < until) requestAnimationFrame(frame);
      else resolve(blank);
    };
    renew(true);
    requestAnimationFrame(frame);
  }));
  expect(empty).toBe(0);
});

test("a host without sensors offers none", async ({ page }) => {
  await openAt(page, "/", "last=3600");
  await page.waitForFunction(() => charts.length > 0);
  await expect(page.locator("#columns input[data-sensors]")).toHaveCount(0);
  await expect(page.locator("#status .stat").first()).toBeVisible();
  await expect(page.locator("#status .sensor")).toHaveCount(0);
});

test("the compare tab is hidden with one receiver", async ({ page }) => {
  await open(page, new Fake([receiver(A, MODE[A], 111)]), "/");
  await expect(page.locator("#about")).toContainText(A);
  // Present but hidden, not merely missing.
  await expect(page.locator('nav a[href*="/compare"]')).toHaveCount(1);
  await expect(page.locator('nav a[href*="/compare"]')).toBeHidden();
});

test("the compare tab shows with two receivers", async ({ page }) => {
  await open(page, twoUnits(), "/");
  await expect(page.locator("#about")).toContainText(A);
  await expect(page.locator('nav a[href*="/compare"]')).toBeVisible();
});

// The serials the picker offers, in its order.
const offered = (page) => page.locator("#unit option").evaluateAll((os) => os.map((o) => o.value));

test("the picker keeps its order whatever order the server lists in, and whichever are live", async ({ page }) => {
  // Listed live ones first, as a server once did, then the same units
  // with the other one live.
  const fake = new Fake([receiver(B, MODE[B], 222), receiver(A, MODE[A], 111)]);
  fake.unit(A).up = false;
  await fake.install(page);
  await page.goto("/");
  // With none asked for, the first live one.
  await expect(page.locator("#unit")).toHaveValue(B);
  expect(await offered(page)).toEqual([A, B]);
  fake.units.reverse();
  fake.unit(A).up = true;
  fake.unit(B).up = false;
  await page.evaluate(() => listReceivers());
  await expect(page.locator("#unit-seen")).toContainText("last seen");
  expect(await offered(page)).toEqual([A, B]);
  await expect(page.locator("#unit")).toHaveValue(B);
});

for (const how of ["focused", "open"]) {
  test(`a picker the reader has ${how} is not rewritten until it blurs`, async ({ page }) => {
    const C = "3333A33333";
    const fake = twoUnits();
    await open(page, fake, "/");
    await expect.poll(() => offered(page)).toEqual([A, B]);
    if (how === "open") await page.locator("#unit").click();
    else await page.locator("#unit").focus();
    fake.units.push(receiver(C, "Locked", 333));
    await page.evaluate(() => listReceivers());
    expect(await offered(page)).toEqual([A, B]);
    if (how === "open") await page.keyboard.press("Escape");
    expect(await offered(page)).toEqual([A, B]);
    await page.locator("#unit").blur();
    await expect.poll(() => offered(page)).toEqual([A, B, C]);
    await expect(page.locator("#unit")).toHaveValue(A);
  });
}

test("a history slower than the strip's timeout is still drawn", async ({ page }) => {
  // A slow host takes several seconds to read days of the log; the
  // page must wait for it rather than give up at the strip's 5 s.
  await twoUnits().install(page);
  await page.route("**/api/history*", async (route) => {
    await new Promise((done) => setTimeout(done, 8000));
    await route.fallback();
  });
  await page.goto(`/?receiver=${B}&last=172800`);
  await page.waitForFunction(() => charts.length > 0, null, { timeout: 30000 });
});

test("the footer gives each fact its own line", async ({ page }) => {
  const fake = twoUnits();
  const answer = fake.answer.bind(fake);
  fake.answer = (endpoint, u, query) =>
    endpoint === "facts"
      ? [
          { key: "ocxo.model", value: "10811-60159", since: "2026-09-21T12:00:00Z" },
          { key: "ocxo.serial", value: "3505A15217", since: "2026-09-21T12:00:00Z" },
        ]
      : answer(endpoint, u, query);
  await open(page, fake, "/");
  await expect(page.locator("#facts > div")).toHaveText([/^ocxo\.model 10811-60159 /, /^ocxo\.serial 3505A15217 /]);
});

test("the predicted holdover uncertainty is charted in microseconds, on decades, on both pages", async ({ page }) => {
  const fake = twoUnits();
  fake.everyColumn = true;
  // The fake answers a column it has no recording of with the first
  // recorded one, the interval, which is negative and has no log.
  // Positive values in its place, a few µs as a receiver reports.
  const answer = fake.answer.bind(fake);
  fake.answer = (endpoint, u, query) => {
    const body = answer(endpoint, u, query);
    for (const plot of endpoint === "history" ? body.plots ?? [] : []) {
      if (plot.column !== "holdover_predicted_s") continue;
      for (const [key, values] of Object.entries(plot)) {
        if (Array.isArray(values)) plot[key] = values.map((v) => (v == null ? v : Math.abs(v) * 1e3 + 2e-6));
      }
    }
    return body;
  };
  await fake.install(page);
  const title = "Predicted holdover uncertainty, µs";
  const logScale = () => page.evaluate(() =>
    charts.find((c) => c.root.querySelector(".u-title")?.textContent.startsWith("Predicted"))?.scales.y.distr);
  await page.goto(`/?receiver=${B}&last=3600&columns=holdover_predicted_s`);
  await expect(page.locator(".u-title", { hasText: title })).toBeVisible();
  await expect(page.locator('#columns input[data-col="holdover_predicted_s"]')).toBeChecked();
  await expect.poll(logScale).toBe(3);
  await page.goto(`/compare?receiver=${B}&last=3600`);
  await expect(page.locator("#charts .u-title", { hasText: title })).toBeVisible();
  await expect.poll(logScale).toBe(3);
});

test("the oven current coefficient is offered off by default, and an address selects it", async ({ page }) => {
  const fake = twoUnits();
  fake.everyColumn = true;
  await fake.install(page);
  const box = page.locator('#columns input[data-col="oven_tempco"]');
  await page.goto(`/?receiver=${B}&last=3600`);
  await page.waitForFunction(() => charts.length > 0);
  await expect(box).toHaveCount(1);
  await expect(box).not.toBeChecked();
  expect(await page.evaluate(() => charts.map((c) => c.smartclockLines[0].column))).not.toContain("oven_tempco");
  await page.goto(`/?receiver=${B}&last=3600&columns=oven_tempco,efc_percent`);
  await page.waitForFunction(() => charts.length > 1);
  await expect(box).toBeChecked();
  expect(await page.evaluate(() => charts.map((c) => c.smartclockLines[0].column))).toEqual(["oven_tempco", "efc_percent"]);
});

test("every series has hover text, on the history and the compare page", async ({ page }) => {
  await openAt(page, "/", "last=3600");
  const labels = await page.locator("#columns label").evaluateAll((ls) => ls.map((l) => [l.textContent, l.title]));
  expect(labels.filter(([, title]) => !title)).toEqual([]);
  await page.waitForFunction(() => charts.length > 1);
  const titles = await page.locator(".u-title").evaluateAll((ts) => ts.map((t) => [t.textContent, t.title]));
  expect(titles.filter(([, title]) => !title)).toEqual([]);
  await page.goto(`/compare?receiver=${B}&last=3600`);
  await page.waitForFunction(() => charts.length > 1);
  const compared = await page.locator("#charts .u-title").evaluateAll((ts) => ts.map((t) => [t.textContent, t.title]));
  expect(compared.filter(([, title]) => !title)).toEqual([]);
  // The hover area is the title's words, not the chart's width.
  const widths = await page.locator("#charts .u-title").evaluateAll((ts) =>
    ts.map((t) => [t.getBoundingClientRect().width, t.parentElement.getBoundingClientRect().width]),
  );
  expect(widths.filter(([title, chart]) => title > chart / 2)).toEqual([]);
});

test("the columns chosen ride in the address", async ({ page }) => {
  await openAt(page, "/", "last=3600");
  await page.locator('#columns input[data-col="efc_percent"]').uncheck();
  await expect.poll(() => new URL(page.url()).searchParams.get("columns")).not.toBeNull();
  expect(new URL(page.url()).searchParams.get("columns")).not.toContain("efc_percent");
});

test("Back keeps the receiver chosen since", async ({ page }) => {
  await openAt(page, "/", "last=3600");
  await page.locator('#ranges button[data-last="21600"]').click();
  await expect.poll(() => shown(page).last).toBe("21600");
  await page.locator("#unit").selectOption(A);
  await expect.poll(() => new URL(page.url()).searchParams.get("receiver")).toBe(A);
  await page.goBack();
  await expect.poll(() => shown(page).last).toBe("3600");
  await expect.poll(() => new URL(page.url()).searchParams.get("receiver")).toBe(A);
});

test("a moving range is read again on the refresh chosen, and not when off", async ({ page }) => {
  const fake = twoUnits();
  await fake.install(page);
  await page.goto(`/?receiver=${B}&last=3600&refresh=5s`);
  await expect.poll(() => fake.seen.history ?? 0).toBeGreaterThan(1);
  const before = fake.seen.history;
  await expect.poll(() => fake.seen.history, { timeout: 8000 }).toBeGreaterThan(before);
  await page.locator("#range-refresh").selectOption("off");
  expect(new URL(page.url()).searchParams.get("refresh")).toBe("off");
  const stopped = fake.seen.history;
  await page.waitForTimeout(6000);
  expect(fake.seen.history).toBe(stopped);
});

test("the stability page offers no refresh faster than a minute, and shows one asked for as a minute", async ({ page }) => {
  await openAt(page, "/adev", "last=3600&refresh=5s");
  const offered = await page.locator("#range-refresh option").evaluateAll((o) => o.map((x) => x.value));
  expect(offered.slice(0, 3)).toEqual(["off", "auto", "1m"]);
  await expect(page.locator("#range-refresh")).toHaveValue("1m");
  expect(await page.evaluate("refreshEvery()")).toBe(60);
  // The address keeps what was asked, for a page that offers it.
  expect(new URL(page.url()).searchParams.get("refresh")).toBe("5s");
});

test("the stability page says how much start-up it left out, and nothing when none or not told", async ({ page }) => {
  const fake = twoUnits();
  fake.unit(A).startup = 7200;
  await open(page, fake, "/adev", A);
  await expect(page.locator("#state")).toContainText("2.0 hstart-up excluded");
  await page.locator("#unit").selectOption(B);
  await expect(page.locator("#state")).toContainText("222readings");
  await expect(page.locator("#state")).not.toContainText("start-up");
});

test("a fixed range that reaches past now is read again; one wholly past is not", async ({ page }) => {
  const now = Math.round(Date.now() / 1000);
  await openAt(page, "/", `from=${now - 600}&to=${now + 3000}&refresh=5s`);
  await expect(page.locator("#range-refresh")).toBeEnabled();
  expect(await page.evaluate("refreshEvery()")).toBe(5);
  await page.goto(`/?receiver=${B}&${FIXED_HOUR}&refresh=5s`);
  await expect(page.locator("#range-refresh")).toBeDisabled();
  expect(await page.evaluate("refreshEvery()")).toBeNull();
});

test("a note clicked in the journal shows an hour either side of it", async ({ page }) => {
  await open(page, twoUnits(), "/", B);
  await page.locator('#journal-tabs button[data-stream="notes"]').click();
  const link = page.locator("#journal .note-link");
  await expect(link).toHaveText(`note of ${B}`);
  const at = Number(await link.getAttribute("data-at"));
  await link.click();
  await expect.poll(() => new URL(page.url()).searchParams.get("from")).toBe(String(Math.round(at - 3600)));
  expect(new URL(page.url()).searchParams.get("to")).toBe(String(Math.round(at + 3600)));
});

test("the compare page reads every receiver at one instant", async ({ page }) => {
  // Bucket times that differ between receivers left the legend blank
  // for every one but the receiver whose point was under the cursor.
  const fake = twoUnits();
  fake.unit(B).skew = 7;
  await open(page, fake, "/compare");
  await page.waitForFunction(() => charts.length === 2);
  // Hovered afresh on each look: the page may draw its charts again
  // after the first read, and a new chart sees the cursor only when it
  // moves.
  const legend = async () => {
    const box = await page.locator("#charts .u-over").first().boundingBox();
    await page.mouse.move(box.x + box.width / 2 + 1, box.y + box.height / 2);
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    const values = page.locator("#charts .uplot").first().locator(".u-legend .u-value");
    return [await values.nth(1).textContent(), await values.nth(2).textContent()];
  };
  await expect.poll(async () => (await legend()).every((v) => /\d/.test(v))).toBe(true);
});

test("the compare page offers a receiver that appears, and keeps its charts when a daemon goes", async ({ page }) => {
  const fake = new Fake([receiver(A, MODE[A], 111)]);
  await open(page, fake, "/compare");
  await page.waitForFunction(() => charts.length === 2);
  fake.units.push(receiver(B, MODE[B], 222));
  await expect(page.locator(`#compared input[data-serial="${B}"]`)).toBeVisible({ timeout: 12000 });
  await expect(page.locator(`#compared input[data-serial="${B}"]`)).not.toBeChecked();
  // Drawn from the logs, which a daemon going does not take away.
  fake.unit(A).up = false;
  await page.waitForTimeout(2500);
  expect(await page.evaluate(() => charts.length)).toBe(2);
});

test("the compare page marks each receiver's notes over its whole range", async ({ page }) => {
  await open(page, twoUnits(), "/compare");
  await page.waitForFunction(() => charts.length === 2 && marks.length === 2);
  const texts = await page.evaluate(() => marks.map((m) => m.text));
  expect(texts.map((t) => (t.includes(`note of ${A}`) ? A : t.includes(`note of ${B}`) ? B : t)).sort())
    .toEqual([A, B]);
});

test("the compare page overlays every receiver with readings, and drops one unticked", async ({ page }) => {
  await open(page, twoUnits(), "/compare");
  await page.waitForFunction(() => charts.length === 2 && deviationChart !== null);
  expect(await page.evaluate(() => charts[0].series.length)).toBe(3);
  await expect(page.locator(`#compared input[data-serial="${A}"]`)).toBeChecked();
  await expect(page.locator(`#compared input[data-serial="${B}"]`)).toBeChecked();
  await page.locator(`#compared input[data-serial="${B}"]`).uncheck();
  await expect.poll(() => new URL(page.url()).searchParams.get("receivers")).toBe(A);
  await page.waitForFunction(() => charts.length === 2 && charts[0].series.length === 2);
});

test("the compare page's choice is automatic until ticked by hand, and ticking back to it makes it automatic again", async ({ page }) => {
  const C = "3333A33333";
  const fake = twoUnits();
  await open(page, fake, "/compare");
  const box = (serial) => page.locator(`#compared input[data-serial="${serial}"]`);
  const named = () => new URL(page.url()).searchParams.get("receivers");
  await expect(box(A)).toBeChecked();
  await expect(box(B)).toBeChecked();
  await page.waitForFunction(() => charts.length === 2 && charts[0].series.length === 3);
  expect(named()).toBeNull();
  await box(B).uncheck();
  await expect.poll(named).toBe(A);
  await box(B).check();
  await expect.poll(named).toBeNull();
  // Automatic again, so a receiver that appears is ticked at the next
  // read once it has readings.
  fake.units.push(receiver(C, "Locked", 333));
  await expect(box(C)).toBeVisible({ timeout: 12000 });
  await page.evaluate(() => renew(true));
  await expect(box(C)).toBeChecked();
  expect(named()).toBeNull();
});

test("an address naming the compare page's receivers shows exactly those, until ticked back to the automatic set", async ({ page }) => {
  await twoUnits().install(page);
  await page.goto(`/compare?receiver=${A}&receivers=${A}`);
  const box = (serial) => page.locator(`#compared input[data-serial="${serial}"]`);
  await expect(box(A)).toBeChecked();
  await expect(box(B)).not.toBeChecked();
  await page.waitForFunction(() => charts.length === 2 && charts[0].series.length === 2);
  await box(B).check();
  await expect.poll(() => new URL(page.url()).searchParams.get("receivers")).toBeNull();
  await page.waitForFunction(() => charts[0].series.length === 3);
});

test("the range and the receiver go along to the next page", async ({ page }) => {
  const fake = twoUnits();
  await open(page, fake, "/", B);
  await page.locator('#ranges button[data-last="21600"]').click();
  await page.locator("nav a", { hasText: "Stability" }).click();
  await expect(page).toHaveURL(/\/adev\?/);
  const q = new URL(page.url()).searchParams;
  expect(q.get("receiver")).toBe(B);
  expect(q.get("last")).toBe("21600");
  await expect(page.locator('#ranges button[data-last="21600"]')).toHaveAttribute("aria-pressed", "true");
});

// Each page that has a view of its own: its tab in the menu, a choice
// away from its defaults, and whether that choice is shown.
const OWN_VIEWS = [
  {
    tab: "Live",
    path: "/",
    choose: async (page) => {
      await page.waitForFunction(() => charts.length > 0);
      await page.locator('#columns input[data-col="oven_tempco"]').check();
      await page.locator('#columns input[data-col="efc_percent"]').uncheck();
    },
    chosen: async (page) => {
      await expect(page.locator('#columns input[data-col="oven_tempco"]')).toBeChecked();
      await expect(page.locator('#columns input[data-col="efc_percent"]')).not.toBeChecked();
    },
  },
  {
    tab: "Stability",
    path: "/adev",
    choose: (page) => page.locator('#series input[data-series="MTIE"]').check(),
    chosen: (page) => expect(page.locator('#series input[data-series="MTIE"]')).toBeChecked(),
  },
  {
    tab: "Compare",
    path: "/compare",
    choose: async (page) => {
      // Ticked by the first read, which decides what is.
      await expect(page.locator(`#compared input[data-serial="${A}"]`)).toBeChecked();
      await page.locator(`#compared input[data-serial="${A}"]`).uncheck();
    },
    chosen: async (page) => {
      await expect(page.locator(`#compared input[data-serial="${B}"]`)).toBeChecked();
      await expect(page.locator(`#compared input[data-serial="${A}"]`)).not.toBeChecked();
    },
  },
  {
    tab: "Correlation",
    path: "/correlation",
    choose: (page) => page.locator("#locked").uncheck(),
    chosen: (page) => expect(page.locator("#locked")).not.toBeChecked(),
  },
];
const TABS = ["Live", "Status", "Stability", "Compare", "Correlation"];

// To the page under `tab` by the menu, once it knows its receiver.
async function follow(page, tab) {
  const before = new URL(page.url()).pathname;
  await page.locator("nav a", { hasText: tab }).click();
  await page.waitForURL((u) => u.pathname !== before);
  await page.waitForFunction("unit !== null");
}

// Back to another page, once that page runs: a second Back while the
// browser still swaps pages fails, "Not attached to an active page".
async function back(page) {
  await page.goBack();
  await page.waitForFunction("unit !== null");
}

async function openOwnView(page, path) {
  const fake = twoUnits();
  fake.everyColumn = true;
  await open(page, fake, path, B);
  await page.waitForFunction("unit !== null");
  return fake;
}

for (const v of OWN_VIEWS) {
  for (const other of TABS.filter((t) => t !== v.tab)) {
    test(`the ${v.tab} view chosen is kept across a trip to ${other}`, async ({ page }) => {
      await openOwnView(page, v.path);
      await v.choose(page);
      await follow(page, other);
      await follow(page, v.tab);
      await v.chosen(page);
    });
  }
}

// One setting in the address of `page`, or of a link's `href`.
const param = (page, name) => new URL(page.url()).searchParams.get(name);
const linked = async (page, tab) =>
  new URL(await page.locator("nav a", { hasText: tab }).evaluate((a) => a.href)).searchParams;

test("each link between pages names the settings its page was kept with", async ({ page }) => {
  await openOwnView(page, "/");
  await OWN_VIEWS[0].choose(page);
  await expect.poll(() => param(page, "columns")).toContain("oven_tempco");
  const columns = param(page, "columns");
  await follow(page, "Stability");
  await OWN_VIEWS[1].choose(page);
  await follow(page, "Correlation");
  const live = await linked(page, "Live");
  expect(live.get("columns")).toBe(columns);
  expect(live.get("series")).toBeNull();
  expect((await linked(page, "Stability")).get("series")).toContain("MTIE");
  // The shared settings go to every page.
  for (const tab of TABS) {
    expect((await linked(page, tab)).get("receiver"), tab).toBe(B);
    expect((await linked(page, tab)).get("last"), tab).toBe(param(page, "last"));
  }
});

test("a page arrived at writes none of its own settings into its address", async ({ page }) => {
  await openOwnView(page, "/");
  await OWN_VIEWS[0].choose(page);
  await follow(page, "Status");
  await page.goto(`/?receiver=${B}`);
  await page.waitForFunction("unit !== null && page !== null");
  for (const name of ["columns", "column", "sensors", "journal"]) expect(param(page, name), name).toBeNull();
  await expect(page.locator('#columns input[data-col="efc_percent"]')).toBeChecked();
  await expect(page.locator('#columns input[data-col="oven_tempco"]')).not.toBeChecked();
  // A bare address is the page's settings from then on.
  await follow(page, "Status");
  expect((await linked(page, "Live")).get("columns")).toBeNull();
});

test("an address that names a view wins over the one kept, and is kept in its place", async ({ page }) => {
  await openOwnView(page, "/");
  await OWN_VIEWS[0].choose(page);
  await page.goto(`/?receiver=${B}&columns=tfom`);
  await expect(page.locator('#columns input[data-col="tfom"]')).toBeChecked();
  await expect(page.locator('#columns input[data-col="oven_tempco"]')).not.toBeChecked();
  await expect(page.locator('#columns input[data-col="efc_percent"]')).not.toBeChecked();
  await follow(page, "Status");
  await follow(page, "Live");
  await expect(page.locator('#columns input[data-col="tfom"]')).toBeChecked();
  await expect(page.locator('#columns input[data-col="efc_percent"]')).not.toBeChecked();
});

test("Back to a page shows its own earlier address, not the settings kept since", async ({ page }) => {
  await openOwnView(page, "/");
  await OWN_VIEWS[0].choose(page);
  await expect.poll(() => param(page, "columns")).toContain("oven_tempco");
  const first = param(page, "columns");
  await follow(page, "Stability");
  await follow(page, "Live");
  await page.locator('#columns input[data-col="tfom"]').uncheck();
  await expect.poll(() => param(page, "columns")).not.toContain("tfom");
  await follow(page, "Stability");
  await back(page);
  await expect.poll(() => param(page, "columns")).not.toContain("tfom");
  await back(page);
  await back(page);
  expect(param(page, "columns")).toBe(first);
  await expect(page.locator('#columns input[data-col="tfom"]')).toBeChecked();
});

test("a link opened in a page of its own, with nothing kept, shows what it carries", async ({ page, browser }) => {
  const fake = await openOwnView(page, "/");
  await OWN_VIEWS[0].choose(page);
  await follow(page, "Stability");
  const href = await page.locator("nav a", { hasText: "Live" }).evaluate((a) => a.href);
  const context = await browser.newContext();
  const fresh = await context.newPage();
  await fake.install(fresh);
  await fresh.goto(href);
  await OWN_VIEWS[0].chosen(fresh);
  expect(new URL(fresh.url()).searchParams.get("receiver")).toBe(B);
  await context.close();
});

test("a page shown again from the browser's cache points its links at the settings kept since", async ({ page }) => {
  await openOwnView(page, "/adev");
  await page.evaluate(() => {
    sessionStorage.setItem("view:/", JSON.stringify({ columns: "tfom" }));
    dispatchEvent(new PageTransitionEvent("pageshow", { persisted: true }));
  });
  expect((await linked(page, "Live")).get("columns")).toBe("tfom");
});

test("a new tab starts from the defaults", async ({ page, context }) => {
  const fake = await openOwnView(page, "/");
  await OWN_VIEWS[0].choose(page);
  await follow(page, "Status");
  const fresh = await context.newPage();
  await fake.install(fresh);
  await fresh.goto(`/?receiver=${B}`);
  await expect(fresh.locator('#columns input[data-col="efc_percent"]')).toBeChecked();
  await expect(fresh.locator('#columns input[data-col="oven_tempco"]')).not.toBeChecked();
});

test("without storage a view still rides in the address, and the links carry only what is shared", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, "sessionStorage", {
      get() {
        throw new DOMException("refused", "SecurityError");
      },
    });
  });
  await openOwnView(page, "/");
  await OWN_VIEWS[0].choose(page);
  await expect.poll(() => param(page, "columns")).toContain("oven_tempco");
  const live = await linked(page, "Status");
  expect([...live.keys()].sort()).toEqual(["last", "receiver"]);
  await follow(page, "Status");
  await follow(page, "Live");
  await expect(page.locator('#columns input[data-col="efc_percent"]')).toBeChecked();
  await expect(page.locator('#columns input[data-col="oven_tempco"]')).not.toBeChecked();
});

test("a journal tab clicked is kept like the columns, and stays chosen with nothing in it", async ({ page }) => {
  await openOwnView(page, "/");
  const tab = (stream) => page.locator(`#journal-tabs button[data-stream="${stream}"]`);
  // Until one is clicked, the first with anything in it, not written.
  await expect(tab("events")).toHaveClass("on");
  expect(param(page, "journal")).toBeNull();
  await tab("errors").click();
  await expect.poll(() => param(page, "journal")).toBe("errors");
  await page.evaluate(() => renew(true));
  await expect(page.locator("#journal")).toHaveText("nothing recorded");
  await expect(tab("errors")).toHaveClass("on");
  await follow(page, "Status");
  await follow(page, "Live");
  await expect(page.locator("#journal")).toHaveText("nothing recorded");
  await expect(tab("errors")).toHaveClass("on");
});

test("the reset log tab lists the reset-cause log, and a journal without it shows nothing recorded", async ({ page }) => {
  const fake = await openOwnView(page, "/");
  const tab = page.locator('#journal-tabs button[data-stream="resets"]');
  await expect(tab).toContainText("reset log (2)");
  await tab.click();
  await expect(page.locator("#journal tr")).toHaveCount(2);
  await expect(page.locator("#journal tr").first()).toContainText("#2 Force crash from pforth, p4th");
  // A server older than the stream leaves it out of the answer.
  fake.unit(B).journal = { resets: null };
  await page.evaluate(() => renew(true));
  await expect(tab).toContainText("reset log (0)");
  await expect(page.locator("#journal")).toHaveText("nothing recorded");
});

test("a refresh chosen on the live page goes through a page with a longer floor and comes back", async ({ page }) => {
  await openOwnView(page, "/");
  await page.locator("#range-refresh").selectOption("5s");
  await follow(page, "Stability");
  await expect(page.locator("#range-refresh")).toHaveValue("1m");
  expect(await page.evaluate("refreshEvery()")).toBe(60);
  // A change the page writes leaves the choice as it was asked.
  await page.locator('#ranges button[data-last="21600"]').click();
  await expect.poll(() => param(page, "last")).toBe("21600");
  expect(param(page, "refresh")).toBe("5s");
  await follow(page, "Live");
  await expect(page.locator("#range-refresh")).toHaveValue("5s");
  expect(await page.evaluate("refreshEvery()")).toBe(5);
});

test("a refresh the picker does not know is taken out of the address, and not carried", async ({ page }) => {
  await openAt(page, "/", "last=3600&refresh=7s");
  await expect.poll(() => param(page, "refresh")).toBeNull();
  expect(param(page, "last")).toBe("3600");
  await expect(page.locator("#range-refresh")).toHaveValue("auto");
  for (const tab of ["Stability", "Status"]) {
    expect((await linked(page, tab)).has("refresh")).toBe(false);
  }
});

test("a known refresh faster than the page's floor stays in the address and is carried", async ({ page }) => {
  await openAt(page, "/adev", "last=3600&refresh=5s");
  await expect(page.locator("#range-refresh")).toHaveValue("1m");
  expect(param(page, "refresh")).toBe("5s");
  expect((await linked(page, "Live")).get("refresh")).toBe("5s");
});

test("the status page takes a refresh the picker does not know out of its address, and keeps a known one", async ({ page }) => {
  const fake = twoUnits();
  await fake.install(page);
  await page.goto(`/status?receiver=${B}&last=3600&refresh=7s`);
  await expect(page.locator("#state")).toContainText("read at");
  await expect.poll(() => param(page, "refresh")).toBeNull();
  expect(param(page, "last")).toBe("3600");
  expect((await linked(page, "Live")).has("refresh")).toBe(false);
  await page.goto(`/status?receiver=${B}&refresh=5s`);
  await expect(page.locator("#state")).toContainText("read at");
  expect(param(page, "refresh")).toBe("5s");
  expect((await linked(page, "Live")).get("refresh")).toBe("5s");
});

test("the status page's live box is not switched on by a refresh in the address, nor kept in it", async ({ page }) => {
  const fake = twoUnits();
  await fake.install(page);
  await page.goto(`/status?receiver=${B}&last=3600&refresh=5s`);
  await expect(page.locator("#state")).toContainText("read at");
  await expect(page.locator("#live")).not.toBeChecked();
  const reads = fake.seen.status;
  await page.waitForTimeout(6000);
  expect(fake.seen.status).toBe(reads);
  expect((await linked(page, "Live")).get("refresh")).toBe("5s");
  await page.locator("#live").check();
  await page.waitForTimeout(300);
  expect(param(page, "live")).toBeNull();
});

// Every page that reads settings from its address.
const VIEWS = ["/", "/status", "/adev", "/compare", "/correlation", "/kiosk"];

test("no two pages use one name in the address for different things", async ({ page }) => {
  await twoUnits().install(page);
  // Each page's own names, by the page that declared it.
  const owner = new Map();
  let shared = [];
  for (const path of VIEWS) {
    await page.goto(`${path}?receiver=${A}`);
    const declared = await page.evaluate(() => ({ own: ownSettings, shared: SHARED_SETTINGS }));
    shared = declared.shared;
    for (const name of declared.own) {
      expect(owner.get(name), `${name} on ${path}`).toBeUndefined();
      owner.set(name, path);
    }
  }
  for (const name of shared) expect(owner.get(name), name).toBeUndefined();
  // The older names an address may still hold are declared too.
  for (const name of ["column", "range", "receivers"]) {
    expect(owner.has(name) || shared.includes(name), name).toBe(true);
  }
});

for (const p of PAGES) {
  test.describe(p.name, () => {
    test("shows the chosen receiver, in the page and the strip", async ({ page }) => {
      const fake = twoUnits();
      await open(page, fake, p.path, B);
      await expect.poll(() => p.whose(page)).toBe(B);
      await expect.poll(() => stripWhose(page)).toBe(B);
      await expect(page.locator("#unit")).toHaveValue(B);
    });

    test("links to github and the issues, under the copyright", async ({ page }) => {
      await open(page, twoUnits(), p.path);
      const colophon = page.locator("#colophon");
      await expect(colophon).toContainText("© 2026 Christopher Hoover");
      await expect(colophon).toContainText("GPL-3.0-only");
      await expect(colophon.locator("a", { hasText: "github" }))
        .toHaveAttribute("href", "https://github.com/charlieh0tel/smartclock");
      await expect(colophon.locator("a", { hasText: "issues" }))
        .toHaveAttribute("href", "https://github.com/charlieh0tel/smartclock/issues");
    });

    test("a change of receiver clears at once, then shows the new one", async ({ page }) => {
      const fake = twoUnits();
      await open(page, fake, p.path);
      await expect.poll(() => p.whose(page)).toBe(A);
      await expect.poll(() => stripWhose(page)).toBe(A);
      for (const e of [...p.reads, "snapshot"]) fake.unit(B).delay[e] = 1500;
      await page.locator("#unit").selectOption(B);
      // Before B has answered, nothing of A's is left up.
      expect(await p.whose(page)).toBeNull();
      expect(await stripWhose(page)).not.toBe(A);
      await expect.poll(() => p.whose(page)).toBe(B);
      await expect.poll(() => stripWhose(page)).toBe(B);
      expect(page.url()).toContain(`receiver=${B}`);
    });

    test("a late answer for the last receiver is dropped", async ({ page }) => {
      const fake = twoUnits();
      for (const e of [...p.reads, "snapshot"]) fake.unit(A).delay[e] = 2000;
      await open(page, fake, p.path);
      await page.waitForTimeout(300);
      await page.locator("#unit").selectOption(B);
      const seen = await watch(page, p.whose, 3500);
      const strip = await watch(page, stripWhose, 500);
      expect(seen.has(A)).toBe(false);
      expect(await p.whose(page)).toBe(B);
      expect(strip.has(A)).toBe(false);
    });

    test("the daemon going and coming back", async ({ page }) => {
      const fake = twoUnits();
      await open(page, fake, p.path);
      await expect.poll(() => p.whose(page)).toBe(A);
      fake.unit(A).up = false;
      await expect(page.locator("#status")).toContainText("no daemon", { timeout: 3000 });
      if (p.daemon) {
        // Read from the daemon: what it said has ended with it.
        await expect.poll(() => p.whose(page)).toBeNull();
        await expect(page.locator("#state")).toContainText("the link is down");
      }
      // The picker says the unit is no longer live, once it next looks.
      await expect(page.locator("#unit-seen")).not.toContainText("live on", { timeout: 12000 });
      fake.unit(A).up = true;
      await expect.poll(() => stripWhose(page), { timeout: 5000 }).toBe(A);
      await expect.poll(() => p.whose(page), { timeout: 5000 }).toBe(A);
      await expect(page.locator("#unit-seen")).toContainText("live on", { timeout: 12000 });
    });

    test("a receiver that appears is offered without a reload", async ({ page }) => {
      const fake = new Fake([receiver(A, MODE[A], 111)]);
      await open(page, fake, p.path);
      await expect.poll(() => p.whose(page)).toBe(A);
      await expect(page.locator("#unit-bar")).toBeHidden();
      fake.units.push(receiver(B, MODE[B], 222));
      await expect(page.locator("#unit-bar")).toBeVisible({ timeout: 12000 });
      await expect(page.locator("#unit option")).toHaveCount(2);
      await expect(page.locator("#unit")).toHaveValue(A);
    });

    test("the strip polls once a second", async ({ page }) => {
      const fake = twoUnits();
      await open(page, fake, p.path);
      await expect.poll(() => stripWhose(page)).toBe(A);
      const before = fake.seen.snapshot;
      await page.waitForTimeout(5000);
      const polls = fake.seen.snapshot - before;
      expect(polls).toBeGreaterThanOrEqual(4);
      expect(polls).toBeLessThanOrEqual(6);
    });

    test("the strip kept for the next page is the receiver's own", async ({ page }) => {
      const fake = twoUnits();
      await open(page, fake, p.path, A);
      await expect.poll(() => stripWhose(page)).toBe(A);
      fake.unit(B).delay.snapshot = 2000;
      await page.goto(`${p.path}?receiver=${B}`);
      const strip = await watch(page, stripWhose, 1500);
      expect(strip.has(A)).toBe(false);
      await expect.poll(() => stripWhose(page)).toBe(B);
    });
  });
}

test("the correlation page sets two measures against each other, over locked readings unless told not to", async ({ page }) => {
  const fake = twoUnits();
  fake.everyColumn = true;
  const asked = [];
  page.on("request", (r) => {
    if (r.url().includes("/api/history") && r.url().includes("from=")) asked.push(new URL(r.url()).searchParams);
  });
  await fake.install(page);
  // The whole log, which the recording's times are inside.
  await page.goto(`/correlation?receiver=${A}&last=all`);
  await page.waitForFunction(() => scatterChart !== null && lagChart !== null);
  await expect(page.locator("#numbers")).toContainText("r of changes");
  expect(await page.locator("#pick-y").inputValue()).toBe("efc_percent");
  expect(await page.locator("#pick-x").inputValue()).toBe("temperature_c");
  expect(asked.length).toBeGreaterThan(0);
  expect(asked.every((q) => q.get("locked") === "1")).toBe(true);
  // The other receiver's EFC is offered too.
  await expect(page.locator(`#pick-x option[value="efc:${B}"]`)).toHaveCount(1);
  asked.length = 0;
  await page.locator("#locked").uncheck();
  await expect.poll(() => asked.length).toBeGreaterThan(0);
  expect(asked.some((q) => q.has("locked"))).toBe(false);
  expect(new URL(page.url()).searchParams.get("locked")).toBe("0");
});

test("a length typed over a fixed range makes it the moving range of that length", async ({ page }) => {
  await twoUnits().install(page);
  await page.goto(`/?receiver=${A}&from=1790539803&to=1790554203`);
  const box = page.locator("#range-n");
  await expect(box).toBeEnabled();
  await expect(box).toHaveValue("4");
  await box.fill("6");
  await box.press("Enter");
  await expect.poll(() => new URL(page.url()).searchParams.get("last")).toBe("21600");
  expect(new URL(page.url()).searchParams.has("from")).toBe(false);
});

test("a sensor read less often than the buckets are wide is still drawn as a line", async ({ page }) => {
  // The fake's sensors are read every fourth recorded time, so most
  // buckets are empty; the line must run across them, not vanish.
  await withSensors().install(page);
  await page.goto(`/correlation?receiver=${B}&last=all&x=sensor:temperature:room`);
  await page.waitForFunction(() => timeCharts.length === 2);
  const drawn = await page.evaluate(() => {
    const ys = timeCharts[1].data[1];
    return { points: ys.length, missing: ys.filter((v) => v == null).length };
  });
  expect(drawn.points).toBeGreaterThan(1);
  expect(drawn.missing).toBe(0);
});

test("the kiosk lays itself out inside the inset an overscanning display asks for", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1280 });
  await twoUnits().install(page);
  await page.goto(`/kiosk?receiver=${A}&inset=2,4`);
  const padding = await page.evaluate(() => {
    const style = getComputedStyle(document.body);
    return [style.paddingLeft, style.paddingTop].map(parseFloat);
  });
  // 12px of the page's own, and 2% of the width at the sides, 4% of the
  // height at the top and bottom.
  expect(padding[0]).toBeCloseTo(12 + 0.02 * 1920, 0);
  expect(padding[1]).toBeCloseTo(12 + 0.04 * 1280, 0);
  // Nothing scrolls: the page still fits the screen.
  const fits = await page.evaluate(() => document.documentElement.scrollHeight <= innerHeight);
  expect(fits).toBe(true);
});

test("every mode word the kiosk shows fits its panel on one line, at full size and scaled down", async ({ page }) => {
  await twoUnits().install(page);
  for (const [width, height] of [[1440, 1080], [1280, 720]]) {
    await page.setViewportSize({ width, height });
    await page.goto(`/kiosk?receiver=${A}`);
    // The page's own words, from its own `modeOf`, measured in the one
    // task so a poll cannot write over them.
    const words = await page.evaluate(() => {
      const snapshots = [{ freshness: "Disconnected" },
        ...["Locked", "Holdover", "Recovery", "Waiting", "PowerUp"].map((mode) => ({ freshness: "Live", mode }))];
      const word = $("kiosk-mode-word");
      return snapshots.map((s) => {
        const [mode, tone] = modeOf(s);
        showMode(mode, tone);
        // Edged as it is shown, which narrows the panel.
        showProblems(problemsOf(s, false));
        const range = document.createRange();
        range.selectNodeContents(word);
        return { mode, lines: new Set([...range.getClientRects()].map((r) => r.top)).size,
          ink: range.getBoundingClientRect().width, room: word.clientWidth };
      });
    });
    expect(words.map((w) => w.mode)).toContain("recovering");
    for (const w of words) {
      expect(w.lines, `${w.mode} at ${width}x${height}`).toBe(1);
      expect(w.ink, `${w.mode} at ${width}x${height}`).toBeLessThanOrEqual(w.room);
    }
  }
});

// The kiosk's stack at 1920x1080, once drawn: each chart's first
// column, its line count, its title, and its plot's height in CSS
// pixels.
async function kioskStack(page, fake, drawn) {
  await page.setViewportSize({ width: 1920, height: 1080 });
  await fake.install(page);
  await page.goto(`/kiosk?receiver=${B}`);
  await page.waitForFunction(drawn);
  return page.evaluate(() => charts.map((c) => ({
    column: c.smartclockLines[0].column,
    lines: c.smartclockLines.length,
    title: c.root.querySelector(".u-title").textContent,
    plot: c.bbox.height / devicePixelRatio,
  })));
}

// The least plot height a kiosk chart is drawn at, at 1920x1080 with a
// sensor chart: as tall as each of the receiver's four.
const KIOSK_LEAST_PLOT = 36;

test("the kiosk charts the host's thermometers together, as tall as every other chart", async ({ page }) => {
  const stack = await kioskStack(page, withSensors(), () => charts.some((c) => c.smartclockLines[0].column.startsWith("sensor:")));
  // Temperature only, both thermometers on the one chart, last.
  const sensors = stack.filter((c) => c.column.startsWith("sensor:"));
  expect(sensors.map((c) => [c.column, c.lines])).toEqual([["sensor:temperature", 2]]);
  expect(stack.at(-1).column).toBe("sensor:temperature");
  expect(sensors[0].title).toBe("Ambient temperature, C: bench, room");
  expect(sensors[0].plot).toBeGreaterThanOrEqual(KIOSK_LEAST_PLOT);
  // The bottom chart's time axis comes on top of its plot, not out of it.
  for (const c of stack) expect(c.plot, c.column).toBeCloseTo(stack[0].plot, 0);
});

test("the kiosk bands the TI as the live page does", async ({ page }) => {
  await kioskStack(page, twoUnits(), () => charts.some((c) => c.smartclockAxis.band));
  const ti = await page.evaluate(() => {
    const chart = charts.find((c) => c.smartclockLines[0].column === "time_interval_s");
    const heading = chart.root.querySelector(".u-title");
    return { stats: Boolean(chart.smartclockAxis.band.stats), title: heading.textContent, hint: heading.title };
  });
  expect(ti.stats).toBe(true);
  expect(ti.title).toMatch(/locked: mean/);
  expect(ti.hint).toContain(await page.evaluate(() => BAND_HINT));
});

test("the kiosk titles one thermometer by its name", async ({ page }) => {
  const fake = twoUnits();
  fake.everyColumn = true;
  fake.sensors = [{ name: "room", quantity: "temperature", unit: "C", value: 21.5 }];
  const stack = await kioskStack(page, fake, () => charts.some((c) => c.smartclockLines[0].column.startsWith("sensor:")));
  expect(stack.at(-1).title).toBe("Room temperature, C");
  expect(stack.at(-1).plot).toBeGreaterThanOrEqual(KIOSK_LEAST_PLOT);
});

test("a kiosk without sensors has no sensor chart, and its charts take the room", async ({ page }) => {
  const fake = twoUnits();
  fake.everyColumn = true;
  const stack = await kioskStack(page, fake, () => charts.length > 0);
  expect(stack.filter((c) => c.column.startsWith("sensor:"))).toEqual([]);
  expect(stack.at(-1).column).toBe("temperature_c");
  for (const c of stack) expect(c.plot, c.column).toBeCloseTo(stack[0].plot, 0);
  expect(stack[0].plot).toBeGreaterThan(KIOSK_LEAST_PLOT);
});

test("the kiosk redraws in place: the same tiles and charts, new y axes, nothing written that did not change", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1280 });
  const fake = twoUnits();
  await fake.install(page);
  await page.goto(`/kiosk?receiver=${A}`);
  await page.waitForFunction(() => charts.length > 0 && deviation && $("kiosk-tiles").children.length);
  await page.evaluate(() => {
    window.first = { charts: [...charts], deviation, tiles: [...$("kiosk-tiles").children], top: charts[0].scales.y.max };
    window.written = new Set();
    window.plotsGone = 0;
    new MutationObserver((list) => {
      for (const m of list) {
        for (const n of m.removedNodes) if (n.classList?.contains("uplot")) window.plotsGone++;
        written.add(m.target.closest?.("[id]")?.id ?? m.target.parentElement?.closest("[id]")?.id);
      }
    }).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
  });
  // A history ten times larger needs other y axes.
  fake.unit(A).gain = 10;
  await page.evaluate(() => renew(true));
  await page.waitForFunction(() => charts[0].scales.y.max !== first.top);
  const after = await page.evaluate(() => ({
    sameCharts: charts.length === first.charts.length && charts.every((c, n) => c === first.charts[n]),
    sameDeviation: deviation === first.deviation,
    sameTiles: [...$("kiosk-tiles").children].every((t, n) => t === first.tiles[n]),
    plotsGone,
    written: [...written],
  }));
  expect(after.sameCharts).toBe(true);
  expect(after.sameDeviation).toBe(true);
  expect(after.sameTiles).toBe(true);
  expect(after.plotsGone).toBe(0);
  // The snapshot is the same each second: the head, the alarms and the
  // journal are not written again.
  for (const id of ["kiosk-head", "kiosk-alarms", "kiosk-journal-rows", "kiosk-mode-word"]) {
    expect(after.written).not.toContain(id);
  }
});

test("the kiosk never changes its address, and never runs past the screen", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1280 });
  await page.addInitScript(() => {
    window.addressWrites = 0;
    for (const name of ["pushState", "replaceState"]) {
      const original = history[name].bind(history);
      history[name] = (...args) => {
        window.addressWrites++;
        return original(...args);
      };
    }
  });
  await twoUnits().install(page);
  const address = `/kiosk?receiver=${A}`;
  await page.goto(address, { waitUntil: "domcontentloaded" });
  const fits = () => page.evaluate(() =>
    Math.max(document.documentElement.scrollHeight, document.body.scrollHeight) <= innerHeight);
  expect(await fits()).toBe(true);
  await page.waitForFunction(() => charts.length > 0 && deviation && $("kiosk-journal-rows").textContent);
  expect(await fits()).toBe(true);
  const length = await page.evaluate(() => history.length);
  for (let n = 0; n < 3; n++) {
    await page.evaluate(() => renew(true));
    await page.waitForTimeout(1500);
    expect(await fits()).toBe(true);
  }
  const after = await page.evaluate(() => ({
    href: location.href,
    length: history.length,
    writes: addressWrites,
    kept: Object.keys(sessionStorage),
  }));
  expect(new URL(after.href).pathname + new URL(after.href).search).toBe(address);
  expect(after.length).toBe(length);
  expect(after.writes).toBe(0);
  // Nor keeps settings for the tab: it has none it can change.
  expect(after.kept).toEqual([]);
});

test("a kiosk reloaded paints its last snapshot and journal before the first poll answers", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1280 });
  const fake = twoUnits();
  await fake.install(page);
  await page.goto("/kiosk");
  await page.waitForFunction(() => $("kiosk-tiles").children.length && $("kiosk-journal-rows").textContent);
  fake.unit(A).delay = { snapshot: 5000, journal: 5000 };
  await page.reload({ waitUntil: "domcontentloaded" });
  await page.waitForFunction(() => $("kiosk-tiles").children.length && $("kiosk-journal-rows").textContent,
    null, { timeout: 2000 });
  expect(await page.locator("#kiosk-head").textContent()).toContain("LAST SEEN");
});

// ------------------------------------------------------------ the clock

// Each scale a status screen names, as the daemon sends it, with what
// the strip and the kiosk call the receiver's clock on it.  None read
// yet, or a daemon older than the field, is UTC, as it always was.
const SCALES = [
  { time_scale: null, strip: "receiver UTC", kiosk: "UTC" },
  { time_scale: "UTC", strip: "receiver UTC", kiosk: "UTC" },
  { time_scale: "GPS", strip: "receiver GPS time", kiosk: "GPS time" },
  { time_scale: "LOCAL", strip: "receiver local time", kiosk: "local time" },
  { time_scale: "LOCL", strip: "receiver local GPS time", kiosk: "local GPS time" },
];

for (const path of ["/", "/kiosk"]) {
  test(`${path} labels the receiver's clock by the scale its screen names`, async ({ page }) => {
    const fake = new Fake([receiver(A, "Locked", 111)]);
    await open(page, fake, path);
    const label = path === "/kiosk"
      ? page.locator("#kiosk-scale")
      : page.locator("#status .stat").first().locator(".k");
    for (const { time_scale, strip, kiosk } of SCALES) {
      fake.unit(A).snapshot = { time_scale };
      await expect(label).toHaveText(path === "/kiosk" ? kiosk : strip);
    }
  });
}

// ------------------------------------------------------------- problems

// Each condition the pages give a tone, as fields of a snapshot, with
// that tone and the lines the kiosk puts under its mode word: none for
// the mode, which the mode word says.  The lost link last, since the
// status page clears its screen when it goes.
const PROBLEMS = [
  { name: "holdover", snapshot: { mode: "Holdover" }, tone: "bad", lines: [] },
  { name: "recovery", snapshot: { mode: "Recovery" }, tone: "warn", lines: [] },
  { name: "waiting", snapshot: { mode: "Waiting" }, tone: "warn", lines: [] },
  { name: "power-up", snapshot: { mode: "PowerUp" }, tone: "warn", lines: [] },
  { name: "a stale link", snapshot: { freshness: "Stale" }, tone: "warn", lines: ["STALE"] },
  { name: "a hardware fault", snapshot: { hardware_faults: ["oven", "EFC"] }, tone: "bad", lines: ["oven, EFC"] },
  { name: "a time reset", snapshot: { alarming: true, time_reset: true }, tone: "bad", lines: ["time reset (questionable)"] },
  { name: "a receiver alarm", snapshot: { alarming: true, alarm_summary: ["self test"] }, tone: "warn",
    lines: ["receiver alarm: self test"] },
  { name: "TFOM 5", snapshot: { tfom: 5 }, tone: "warn", lines: ["TFOM 5"] },
  { name: "FFOM 2", snapshot: { ffom: 2 }, tone: "warn", lines: ["FFOM 2 holdover"] },
  { name: "FFOM 3", snapshot: { ffom: 3 }, tone: "bad", lines: ["FFOM 3 unlocked"] },
  { name: "no satellites tracked", snapshot: { tracking: 0 }, tone: "bad", lines: ["0 satellites tracked"] },
  { name: "a clock not set", snapshot: { last_start: "Cold", date_time_valid: false }, tone: "bad", lines: ["clock not set"] },
  { name: "a cold oven", snapshot: { last_start: "Cold", oven_warm: false }, tone: "warn", lines: ["oven warming up"] },
  { name: "a survey", snapshot: { last_start: "Cold", position_hold: false }, tone: "warn", lines: ["not in position hold"] },
  { name: "a lost link", snapshot: { freshness: "Disconnected" }, tone: "bad", lines: [] },
];

// Each hold the daemon warns of, in its words, as `warnings` holds it.
const WARNINGS = [
  { kind: "held_no_reason", words: "held in holdover, but the receiver gives no reason",
    advice: "Send the last antenna delay again (:GPS:REFerence:ADELay <seconds>), or power-cycle it.  An EFC mode somebody set holds it too, until :DIAGnostic:ROSCillator:EFControl:MODE NORM, or once restarted until a power cycle.",
    since: "2026-09-27T21:01:43Z" },
  { kind: "held_hardware", words: "held in holdover for a hardware reason the receiver does not name",
    advice: "Send the last survey or position setting again (a survey is :GPS:POSition:SURVey:STATe ONCE), or power-cycle it.  If it comes back, check the GPS 1 PPS.",
    since: "2026-09-27T21:01:43Z" },
  { kind: "held_offset", words: "the 1 PPS output is 62.0 ms from GPS and is not being corrected",
    advice: "Send :SYNChronization:HOLDover:RECovery:LIMit:IGNore to let it recover; if it falls back, send it again, then :SYNChronization:IMMediate while it recovers.  Or wait 7 hours of holdover, unless set otherwise.",
    since: "2026-09-27T21:01:43Z" },
];

// Snapshots with nothing wrong in them, though a field is missing or
// says nothing.
const UNKNOWN = { position_hold: null, oven_warm: null, date_time_valid: null };
const CLEAR = { position_hold: false, oven_warm: false, date_time_valid: false };
const NOT_PROBLEMS = [
  { name: "the flags unknown after a warm start", snapshot: { ...UNKNOWN, last_start: "Warm" } },
  { name: "the flags clear with no start on record", snapshot: { ...CLEAR, last_start: null } },
  { name: "the flags clear from a daemon without last_start", snapshot: { ...CLEAR, last_start: undefined } },
  { name: "every reading null", snapshot: {
    ...UNKNOWN, last_start: "Cold", tfom: null, ffom: null, tracking: null, visible: null, alarm: null,
    alarming: null, time_reset: null, hardware: null, temperature_c: null, efc: null, holdover_active: null,
  } },
  // Left out of the answer altogether, as an older daemon's are.
  { name: "every reading absent", snapshot: Object.fromEntries(
    ["tfom", "ffom", "tracking", "visible", "alarm", "alarming", "alarm_summary", "time_reset", "hardware",
      "hardware_faults", "position_hold", "oven_warm", "date_time_valid"].map((k) => [k, undefined])) },
];

// The panel each page edges.
const EDGED = { "/status": "status", "/kiosk": "kiosk-mode" };

for (const path of Object.keys(EDGED)) {
  test(`${path} shows what the daemon warns of in red, and what to do`, async ({ page }) => {
    const fake = await healthy(page, path);
    const id = EDGED[path];
    const problem = path === "/kiosk" ? "#kiosk-problems .problem.bad" : "#status .pill.down";
    const advice = path === "/kiosk" ? "#kiosk-problems .advice" : "#status .advice";
    for (const w of WARNINGS) {
      fake.unit(A).snapshot = { mode: "Waiting", warnings: [w] };
      await expect(page.locator(problem), w.kind).toHaveText(w.words);
      expect((await edgeOf(page, id)).tone, w.kind).toBe("bad");
      const said = await page.locator(advice).textContent();
      expect(said, w.kind).toContain(w.advice);
      expect(said, w.kind).toContain("Since ");
      // Whole: neither cut nor wider than the page.
      const cut = await page.locator(`${problem}, ${advice}`).evaluateAll((all) => all.some((e) => {
        const box = e.getBoundingClientRect();
        const panel = e.parentElement.getBoundingClientRect();
        return e.scrollWidth > e.clientWidth + 1 || box.right > panel.right + 1 || box.bottom > panel.bottom + 1;
      }));
      expect(cut, w.kind).toBe(false);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), w.kind).toBe(true);
    }
    // The same state before the daemon has timed it, or from one older
    // than the field, is what it was: amber, and no more.
    fake.unit(A).snapshot = { mode: "Waiting", warnings: undefined };
    await expect.poll(async () => (await edgeOf(page, id)).tone).toBe("warn");
    await expect(page.locator(advice)).toHaveCount(0);
  });
}

// A panel's edge: its tone, by its class; whether its border is that
// tone's color, or the plain panel's with none; its border's width and
// its shadow; and where it is.
const edgeOf = (page, id) => page.evaluate((id) => {
  const el = $(id);
  const tone = ["bad", "warn"].find((t) => el.classList.contains(t)) ?? "";
  const probe = document.createElement("span");
  probe.style.color = `var(--${tone || "line"})`;
  el.append(probe);
  const want = getComputedStyle(probe).color;
  probe.remove();
  const style = getComputedStyle(el);
  const box = el.getBoundingClientRect();
  return {
    tone, colored: style.borderTopColor === want, width: style.borderTopWidth, shadow: style.boxShadow,
    box: [box.x, box.y, box.width, box.height],
  };
}, id);

const lines = (page) => page.locator("#kiosk-problems .problem").evaluateAll((all) =>
  all.map((l) => [l.textContent, l.className]));

async function healthy(page, path) {
  await page.setViewportSize({ width: 1440, height: 1080 });
  const fake = new Fake([receiver(A, "Locked", 111)]);
  await open(page, fake, path);
  await expect(page.locator(path === "/kiosk" ? "#kiosk-mode-word" : "#status .stat").first()).not.toBeEmpty();
  return fake;
}

for (const path of Object.keys(EDGED)) {
  test(`${path} is not edged while nothing is wrong`, async ({ page }) => {
    await healthy(page, path);
    await page.waitForTimeout(1500);
    const edge = await edgeOf(page, EDGED[path]);
    expect(edge).toMatchObject({ tone: "", colored: true, width: "1px", shadow: "none" });
    expect(await page.locator("#status .stat.warn, #status .stat.bad, .problem").count()).toBe(0);
    if (path === "/kiosk") await expect(page.locator("#kiosk-problems")).toBeHidden();
  });

  test(`${path} is edged in the tone of each problem the pages already name`, async ({ page }) => {
    test.setTimeout(120000);
    const fake = await healthy(page, path);
    const id = EDGED[path];
    const plain = await edgeOf(page, id);
    for (const p of PROBLEMS) {
      fake.unit(A).snapshot = p.snapshot;
      await expect.poll(async () => (await edgeOf(page, id)).tone, p.name).toBe(p.tone);
      const edge = await edgeOf(page, id);
      expect(edge.colored, p.name).toBe(true);
      if (path === "/kiosk") {
        expect(edge.width, p.name).toBe("3px");
        expect(await lines(page), p.name).toEqual(p.lines.map((l) => [l, `problem ${p.tone}`]));
      } else {
        // Thickened by a shadow, so nothing in the strip moves.
        expect(edge.shadow, p.name).toContain("2px");
        expect(edge.box, p.name).toEqual(plain.box);
        // And said in words, in the same color.
        const pill = { bad: "down", warn: "stale" }[p.tone];
        expect(await page.locator(`#status .stat.${p.tone}, #status .pill.${pill}`).count(), p.name)
          .toBeGreaterThan(0);
      }
      fake.unit(A).snapshot = {};
      await expect.poll(async () => (await edgeOf(page, id)).tone, `${p.name} gone`).toBe("");
    }
  });

  test(`${path} is not edged for what a snapshot does not say`, async ({ page }) => {
    const fake = await healthy(page, path);
    const id = EDGED[path];
    for (const p of NOT_PROBLEMS) {
      // An edge first, so its going shows the next snapshot was painted.
      fake.unit(A).snapshot = { hardware_faults: ["oven"] };
      await expect.poll(async () => (await edgeOf(page, id)).tone, p.name).toBe("bad");
      fake.unit(A).snapshot = p.snapshot;
      await expect.poll(async () => (await edgeOf(page, id)).tone, p.name).toBe("");
    }
  });

  test(`${path} is edged in the worst of two problems, and red with the daemon gone`, async ({ page }) => {
    const fake = await healthy(page, path);
    const id = EDGED[path];
    fake.unit(A).snapshot = { mode: "Recovery", tfom: 6, hardware_faults: ["oven"] };
    await expect.poll(async () => (await edgeOf(page, id)).tone).toBe("bad");
    if (path === "/kiosk") {
      // Worst first; the mode in its own word, not a line.
      expect(await lines(page)).toEqual([["oven", "problem bad"], ["TFOM 6", "problem warn"]]);
    }
    fake.unit(A).snapshot = { mode: "Recovery", tfom: 6 };
    await expect.poll(async () => (await edgeOf(page, id)).tone).toBe("warn");
    fake.unit(A).up = false;
    await expect.poll(async () => (await edgeOf(page, id)).tone).toBe("bad");
    if (path === "/kiosk") expect(await lines(page)).toEqual([]);
    fake.unit(A).up = true;
    fake.unit(A).snapshot = {};
    await expect.poll(async () => (await edgeOf(page, id)).tone).toBe("");
  });
}

test("every page with the strip edges it alike", async ({ page }) => {
  const fake = new Fake([receiver(A, "Holdover", 111)]);
  await fake.install(page);
  for (const path of ["/", "/adev", "/compare", "/correlation"]) {
    await page.goto(`${path}?receiver=${A}`);
    await expect.poll(async () => (await edgeOf(page, "status")).tone, path).toBe("bad");
  }
});

test("a kiosk with every problem at once still fits its screen", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1080 });
  const fake = new Fake([receiver(A, "Holdover", 111)]);
  fake.unit(A).snapshot = {
    freshness: "Stale", hardware_faults: ["oven"], alarming: true, time_reset: true, tfom: 9, ffom: 3, tracking: 0,
    last_start: "Cold", date_time_valid: false, oven_warm: false, position_hold: false,
    warnings: WARNINGS.slice(0, 1),
  };
  await open(page, fake, "/kiosk");
  await expect.poll(async () => (await lines(page)).length).toBe(10);
  const fits = await page.evaluate(() => {
    const column = $("kiosk-state");
    return Math.max(document.documentElement.scrollHeight, document.body.scrollHeight) <= innerHeight &&
      column.scrollHeight <= column.clientHeight;
  });
  expect(fits).toBe(true);
  // Each line shown whole or not at all, the worst first.
  const shown = await page.evaluate(() => {
    const list = $("kiosk-problems").getBoundingClientRect();
    return [...document.querySelectorAll(".problem")].map((l) => {
      const box = l.getBoundingClientRect();
      if (box.left >= list.right) return "none";
      return box.bottom <= list.bottom + 0.5 && l.scrollHeight <= l.clientHeight + 1 ? "whole" : "cut";
    });
  });
  expect(shown).not.toContain("cut");
  expect(shown.slice(0, 4)).toEqual(Array(4).fill("whole"));
});
