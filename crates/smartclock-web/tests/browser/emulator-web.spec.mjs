// The emulator's browser build (docs/emulator.md, "In a browser"): the
// 58503A's panel page from the static build, its run in the page, boots
// to "HP 58503A" and answers *IDN? on its console, with no server but
// the files'; its default sequence fast-forwards to the lock and goes
// back to real time, a speed chosen, the one it runs at too, takes over
// from it, and the panel's button fast-forwards to the lock by hand;
// nothing on the page moves as its state changes.

import { expect, test } from "@playwright/test";

import { KEYS } from "./panel-fake.mjs";

// An exception the page does not catch fails the test it happened in.
const thrown = new WeakMap();
test.beforeEach(({ page }) => {
  thrown.set(page, []);
  page.on("pageerror", (e) => thrown.get(page).push(e.message));
});
test.afterEach(({ page }) => {
  expect(thrown.get(page), "uncaught exceptions in the page").toEqual([]);
});

// What the loader reports (loader.mjs, `stats`).
const stats = (page) => page.evaluate(() => ({ ...globalThis.smartclockWeb }));

// The display's text as the run gives the page.
const display = (page) =>
  page.evaluate(async () => (await (await globalThis.smartclockAsk("/state")).json()).display?.text ?? "");

test("the 58503A boots in the page, drawn, to its banner, and its run goes on", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("#link")).toHaveText("running", { timeout: 30000 });
  await expect(page.locator("#panel g.key")).toHaveCount(KEYS.length);
  await expect.poll(() => display(page), { timeout: 30000 }).toContain("HP 58503A");
  const cycle = async () => Number((await page.locator("#cycle").textContent()).replaceAll(",", ""));
  const first = await cycle();
  await expect.poll(cycle).toBeGreaterThan(first);
  // what it started from, until its EEPROM is first kept
  await expect(page.locator("#web-status")).toHaveText(/started from|EEPROM kept/);
});

test("a line typed on the console is answered", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("#console-who")).toHaveText("SCPI port: yours", { timeout: 30000 });
  // the run starts with the page, and a line typed before the firmware
  // reads its port is lost, as on the receiver
  await expect(page.locator("#console-output")).toContainText("scpi > ", { timeout: 30000 });
  await page.locator("#console-input").fill("*IDN?");
  await page.locator("#console-input").press("Enter");
  await expect(page.locator("#console-output")).toContainText("HEWLETT-PACKARD,58503A", { timeout: 30000 });
});

test("the EEPROM is kept in the browser, and the next visit starts from it", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("#web-status")).toHaveText("started from the bench unit's EEPROM", { timeout: 30000 });
  // as when the page is left
  await page.evaluate(() => dispatchEvent(new Event("pagehide")));
  await expect(page.locator("#web-status")).toContainText("EEPROM kept in this browser");
  await page.reload();
  await expect(page.locator("#web-status")).toHaveText("started from the EEPROM this browser kept", {
    timeout: 30000,
  });
  await page.locator("#web-forget").click();
  await page.reload();
  await expect(page.locator("#web-status")).toHaveText("started from the bench unit's EEPROM", { timeout: 30000 });
});

test.describe("given this browser's location", () => {
  test.use({ geolocation: { latitude: 37.4219, longitude: -122.0841 }, permissions: ["geolocation"] });

  test("the antenna is moved there only when asked, the run started again", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#link")).toHaveText("running", { timeout: 30000 });
    await page.locator("#web-place").click();
    await expect(page.locator("#web-status")).toHaveText(
      "antenna at 37.4219, -122.0841: the run started again there",
    );
    await expect(page.locator("#console-output")).toContainText("[the emulator started again]", { timeout: 30000 });
  });
});

test("the power-up shows at real time, then the run fast-forwards to the lock and goes back to real time", async ({
  page,
}) => {
  test.setTimeout(120000);
  await page.goto("/");
  await expect(page.locator("#link")).toHaveText("running", { timeout: 30000 });
  // the banner at real time, the speed the sequence's
  await expect.poll(() => display(page), { timeout: 30000 }).toContain("HP 58503A");
  expect(await stats(page)).toMatchObject({ phase: "boot", speed: "1" });
  await expect(page.locator("#speed")).toHaveValue("auto");
  await expect(page.locator("#web-sequence")).toHaveText("power-up at real time, then fast-forward to lock");
  await expect.poll(async () => (await stats(page)).phase, { timeout: 30000 }).toBe("fast");
  await expect(page.locator("#speed")).toHaveValue("auto");
  await expect(page.locator("#fast-forward-state")).toContainText("fast-forwarding to lock");
  await expect(page.locator("#fast-forward")).toHaveText("stop fast-forward");
  await expect.poll(async () => (await stats(page)).phase, { timeout: 90000 }).toBe("locked");
  expect((await stats(page)).speed).toBe("1");
  await expect(page.locator("#speed")).toHaveValue("1");
  await expect(page.locator("#fast-forward-state")).toContainText(/to the lock at board time/);
  await expect(page.locator("#web-sequence")).toContainText("the receiver's clock");
  const lamps = await page.evaluate(async () =>
    (await (await globalThis.smartclockAsk("/state")).json()).indicators
      .filter((indicator) => indicator.bank === "lamp" && indicator.lit)
      .map((indicator) => indicator.name),
  );
  expect(lamps).toContain("gps_lock");
});

test("a speed chosen takes over from the default sequence, and the achieved speed is shown", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("#link")).toHaveText("running", { timeout: 30000 });
  await page.locator("#speed").selectOption("2");
  await expect.poll(async () => (await stats(page)).phase).toBe("canceled");
  await expect.poll(async () => (await stats(page)).speed).toBe("2");
  await expect(page.locator("#speed")).toHaveValue("2");
  await expect(page.locator("#web-achieved")).toHaveText(/^[0-9.]+×$/, { timeout: 10000 });
  // a power cycle keeps the speed chosen
  await page.locator("#power-cycle").click();
  await expect.poll(async () => (await stats(page)).speed).toBe("2");
});

test("choosing the speed the sequence runs at takes over from it too", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("#link")).toHaveText("running", { timeout: 30000 });
  await expect(page.locator("#speed")).toHaveValue("auto");
  await page.locator("#speed").selectOption("1");
  await expect.poll(async () => (await stats(page)).phase).toBe("canceled");
  await expect(page.locator("#speed")).toHaveValue("1");
});

test("after a power cycle the run fast-forwards to the lock again by hand", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("#link")).toHaveText("running", { timeout: 30000 });
  await page.locator("#power-cycle").click();
  await expect.poll(async () => (await stats(page)).phase).toBe("canceled");
  await page.locator("#fast-forward").click();
  await expect(page.locator("#fast-forward-state")).toContainText("fast-forwarding to lock");
  await expect.poll(async () => (await stats(page)).speed).toBe("max");
  await page.locator("#fast-forward").click();
  await expect(page.locator("#fast-forward-state")).toHaveText("fast-forward stopped");
  await expect.poll(async () => (await stats(page)).speed).toBe("1");
});

test("each speed chosen during the fast-forward is the run's, the selector showing it", async ({ page }) => {
  test.setTimeout(120000);
  for (const value of ["2", "1", "max"]) {
    await page.goto("/");
    await expect.poll(async () => (await stats(page)).phase, { timeout: 40000 }).toBe("fast");
    await expect(page.locator("#speed")).toHaveValue("auto");
    await expect(page.locator('#speed option[value="auto"]')).toHaveJSProperty("disabled", true);
    await page.locator("#speed").selectOption(value);
    await expect.poll(async () => (await stats(page)).phase).toBe("canceled");
    await expect.poll(async () => (await stats(page)).speed).toBe(value);
    await expect(page.locator("#speed")).toHaveValue(value);
  }
});

// Where the page's parts are, each `x,y,width,height` by its id, or its
// class and place: the panel, the status line's items, the control
// strips' and the console.
const boxes = (page) =>
  page.evaluate(() => {
    const at = {};
    document
      .querySelectorAll("#panel, .status, .status > *, .controls, .controls > *, .console")
      .forEach((element, index) => {
        const box = element.getBoundingClientRect();
        at[`${element.id || element.className}:${index}`] = [box.x, box.y, box.width, box.height].join(",");
      });
    return at;
  });

// How often the parts are looked at, and for how long after the lock,
// milliseconds.
const LOOK_EVERY_MS = 100;
const AFTER_LOCK_MS = 3000;

for (const width of [400, 1280]) {
  test(`nothing on the page moves through the default sequence or as the warning comes and goes, ${width} px wide`, async ({
    page,
  }) => {
    test.setTimeout(150000);
    await page.setViewportSize({ width, height: 1000 });
    await page.goto("/");
    await expect(page.locator("#link")).toHaveText("running", { timeout: 30000 });
    const first = await boxes(page);
    const seen = new Set();
    let locked;
    while (!locked || Date.now() - locked < AFTER_LOCK_MS) {
      const { phase } = await stats(page);
      seen.add(phase);
      if (phase === "locked") locked ??= Date.now();
      expect(await boxes(page), `in phase ${phase}`).toEqual(first);
      await page.waitForTimeout(LOOK_EVERY_MS);
    }
    expect([...seen]).toEqual(expect.arrayContaining(["boot", "fast", "locked"]));
    // the warning shown and put away between two frames
    const warned = await page.evaluate(() => {
      const warning = document.getElementById("web-behind");
      const where = () =>
        [...document.querySelectorAll(".status > *, .controls, .console")].map((element) =>
          JSON.stringify(element.getBoundingClientRect()),
        );
      const before = where();
      warning.classList.remove("unseen");
      const shown = where();
      warning.classList.add("unseen");
      return { before, shown };
    });
    expect(warned.shown).toEqual(warned.before);
  });
}
