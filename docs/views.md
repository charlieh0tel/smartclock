# The views

What the browser pages and the exporter show, and why.
`running.md` covers installing and configuring them.

## Dates

Firmware predating the 2019 GPS week rollover reports a date 1024
weeks behind, as nearly every receiver of this vintage does.  The
clients show the corrected date with a note, not a warning, which
would stay lit on a healthy instrument.  The receiver's own date stays
visible beside it, because the correction is arithmetic done here
against the host clock.

## The receiver's clock

The strip and the kiosk show the receiver's time of day,
`:PTIMe:TIME?`, labeled by the scale its status screen prints for it:
UTC, GPS time, local time (`LOCAL`) or local GPS time (`LOCL GPS`).
A nonzero `:PTIMe:TZONe` offsets every time the receiver reports
(097-59551-02, "Applying Local Time Zone Offset") and the time query
does not say so, but the screen does.  The daemon keeps the scale
from each screen it reads, its own every few minutes or a client's,
and sends it as `time_scale`; no poll asks for it.  Until a screen
has been read, and from a daemon older than the field, the clock is
labeled UTC.  The date beside it is on the same scale.
`smartclock-cli diagnose` labels its clock line in the same words,
through a daemon by the reading's `time_scale` and directly by a
status screen it reads for it.

## A Z3817A's reference

A Z3817A is asked `:DIAGnostic:REFerence:STATus?` on the medium
tier, which no other model is asked: the reference input it has
selected and the pulse it expects there (`TIMEREF2, 1 PPS`), and
whether the pulse, the VALID record and the GPS record are arriving.
The daemon logs the answer in the `reference_*` columns.  No view
shows it: the terminal monitor did until it was dropped (`PLAN.md`,
"No terminal monitor"), and the browser views and the exporter do not
yet.

## The status screen

The status page, `/status` in the browser, shows the receiver's
`:SYSTem:STATus?` screen as sent, beside the satellites scraped from
it, drawn as a sky plot.  The screen is read, through the socket op
`status`, while the page is open, and by the daemon every `--sky`
seconds (300 by default) to keep the satellite table in the log: a
read costs about 1.5 s of a 19200 link (a 58503A, measured
2026-09-23), four times a whole one-second
poll, and no tier polls it.  The satellite counts are queried
directly, on the medium tier.
A Z3815A's screen opens with its card state, `Active`, `Standby`,
`Unlocked`, `Blocked` or `ALARM`; the scraper serves it as the
screen's `card_state`, null for every other model, and the status
page adds it to the pills above the screen.

## Stability

Stability is its own page, `/adev` in the browser: the modified
Allan deviation, the time deviation, the maximum time interval error
and the overlapping Allan deviation of the interval
between the 1 PPS from the GPS receiver and a 1 PPS divided down from
the OCXO, on log axes.  The modified form leads because the receiver's
reading is already a ten-second mean, the innermost block of that
form's own averaging, so it is exact here, where the plain form sits a
factor √10 low wherever the receiver's white phase noise dominates --
on the bench, the whole measured range.  The plain form stays because
data sheets quote it.  How the curves are computed and checked is in
`docs/stability.md`.
Each curve is shaded to its one-sigma interval, from chi-squared
statistics with Greenhall's degrees of freedom for the noise type the
lag 1 autocorrelation method finds at each tau (NIST SP 1065 sections
5.3 to 5.5), checked against allantools point by point.  The GPS
receiver's 1 PPS is quantized to its own crystal, and while locked
the OCXO is steered to follow it, so the curve is of the pair and of
the loop between them rather than of the OCXO alone; the page says
so.  Gaps stay unfilled: the run is cut where a relock, a holdover
or an absence makes the phase either side incomparable, only the
second differences that exist are counted, the loop's start-up after
each power-up or long holdover is left out, and the curve carries the
number of readings, holes and unbroken runs behind it and the hours of
start-up excluded.  `PLAN.md` has the decisions behind it.

## The browser

The browser view is read-only.  Its journal is what the receiver has
recorded about itself -- its diagnostic log, its reset-cause log, its
error queue and its alarm changes -- and the notes written about it (`docs/running.md`,
"Notes and facts"), a tab each.  It opens on the first tab with
anything in it; a tab clicked is written into the address
(`journal=`) and stays chosen, empty or not.

Any number of series can be stacked: by default the TI, EFC,
satellites, internal temperature, TFOM, FFOM and the predicted
holdover uncertainty, less any the receiver does not log.  They share
a time axis by construction: one request buckets them all in the same
pass, so their x values are identical; separate requests would each
compute bucket boundaries from their own end time.  The other series
the receiver logs, such as the oven current, the EFC in raw counts and
the oven current coefficient (`records/efc-regression.md`, "The
reported tempco"), are offered but not drawn until chosen.  The cursor
moves across the stack together and a drag on any plot zooms all of
them.  EFC against internal temperature is the most useful pairing;
`records/efc-regression.md` has what that comparison showed.

The time range works as in Grafana's dashboards.  It is "the last N
units" up to now -- presets from an hour to thirty days and `all` fill
the box in, and any other length can be typed -- or a fixed pair, which
a drag on a chart zooms to.  ‹ and › move it by half its length, −
and a double click on a chart double it about its center, and `now`
returns a fixed range to a moving one, as does typing a length over a
fixed range's own; with `all` there is nothing to move or zoom.  Grafana's keys work: `t ←` and `t →` move, `t -` (or
Ctrl+Z) zooms out, `t +` zooms in, `t a` fixes a moving range where it
is.  Each change of range is a step the browser's Back button undoes.
A refresh picker sets how often the range is read again: Auto by
default, about one pixel's worth of time across the window rounded up
to the next of the fixed intervals, or one of those intervals, never
faster than the page can afford (5 s for history, a minute where each
read measures stability).  The correlation page has no picker: it is
read when its range or measures change.  ⟳ reads at once.  Reading pauses while the
tab is hidden, while a read is still running, while the pointer is on
a chart, and while text is selected.

A read updates the page in place, so a slow display does not flash:
each chart keeps its place and takes the new readings, y axis and
width, and text is written only where it changed.  A chart is drawn
afresh only when what it draws changes -- the columns, the sensors,
the receivers ticked, the measures, the receiver chosen.  The
stability page keeps its last figures up while it measures the same
range again, and says it is measuring a new one.

Two things differ from Grafana.  A range moved or zoomed out to end
within half its length of now becomes the moving range of that length,
where Grafana would slide on into the future.  And a fixed range is
read again only until a read has started after its end; past that its
readings cannot change.

The choice rides in the address (`?last=172800`, `?last=all`, or
`?from=…&to=…`, plus `refresh=`) beside the receiver and the columns, so a reload or a shared link shows the same window,
and links between pages carry the receiver, the range and the refresh.
A page that cannot afford the refresh asked for reads as often as it
can and its picker shows that, but its address and links keep the
refresh as asked, so 5 s chosen on the live page is 5 s again after a
visit to the stability page; the status and correlation pages pass it
on unread.  A refresh the picker does not offer on any page, a typo
or an old link, is the one exception to a page leaving its address
alone: every page but the kiosk, whose address is fixed, takes it out of
the address, and so off the links.  Grafana's
forms are read too: `from=now-6h&to=now` (units s, m, h, d and w; not
months, years or rounding such as `now/d`), epoch milliseconds, ISO
times, with `to=now` keeping the range moving; so is the older
`range=SECONDS`.  The page turns all of these into bounds before it
asks the API, whose `from=` and `to=` (`/api/history`, `/api/adev`,
`/api/sensors/history`) take only unix seconds or an RFC 3339
timestamp (`2026-09-27T00:00:00Z`; write a `+` offset as `%2B`).  Left out,
a bound defaults; given but neither form, the request fails with an error
naming it.  The stability page uses the
same control; there the range is the record the estimator runs on, so
changing it recomputes.

What each page shows of its own rides in the address too: the live
page's columns, sensors and journal tab (`columns=`, `sensors=off`,
`journal=`), the stability
page's curves (`series=`), the compare page's receivers
(`receivers=`) and the correlation page's measures (`x=`, `y=`,
`locked=0`).  Three rules keep them across moves between pages.  A
page shows exactly what its address says, its own settings and the
shared ones, and nothing is put into the page or its address because
it was arrived at, but for an unknown refresh (above).  The browser tab remembers, per page, the settings
its address last named, in session storage, as the page loads, as it
is shown again from the browser's page cache, and on every change the
page makes to its address; so a bare address shows the defaults and
makes them that page's.  And every link between pages carries the
shared settings plus the settings remembered for the page it leads
to.  So a trip from the live page to another and back keeps the
columns chosen, Back shows a page's own earlier address, and a link
opened in a new tab shows what it carries.  Settings are per page,
not per receiver, and per tab: a new tab starts from the defaults,
and a browser refusing storage keeps only the shared settings on its
links.  No two pages use one name for different things; each page
declares its own to `settings` in `common.js`, and ignores names and
values it does not know, but for the refresh.

The host's sensors, from `smartclock-sensord`, are charted a quantity
apiece and a line per sensor, right below the receiver's internal
temperature, on the same time axis.  A chart of one sensor is titled
with its name ("Room temperature, C"), one of several with the
quantity's ("Ambient temperature, C") and each name in its line's
color.  A sensor's y axis spans at least 0.5 C, 2 %RH or 0.2 kPa, so
a steady room's noise is not drawn as a swing.  Every chart of a
stack, the bottom one with the time axis too, has a plot as tall as
the rest, with no more y labels than fit.  A sensors box in the column menu
leaves them out (`sensors=off`).  Their current readings end the live
strip on every page.  A host without the service shows neither, and
with no receiver logged the sensors are charted alone.

The 1 PPS TI chart, here and on `/kiosk`, always carries a band, said
in its title's hover text, behind its trace and its min and max, in
the satellites-not-tracked line's amber: a line at the mean of the
range's readings taken while locked, the same readings `locked=1`
keeps, shaded one standard deviation of those readings either side,
with the mean and standard deviation in the chart's title.  The
figures are the whole range's, but the band is drawn only where there
are locked readings: like the trace, it runs from bucket to bucket and
breaks at a gap or a stretch not locked, and a lone locked bucket
draws none, as the trace draws no point for a lone bucket.
`/api/history` gives each bucket's count and standard deviation beside
its mean, min and max, so the figures are pooled from every reading
rather than from the plotted means, and are read again with the range
and with new readings.  Another chart takes it by adding its column to
`BAND_COLUMNS` in `charts.js`.

The chart library comes from a CDN, pinned with an integrity hash, so
the page needs internet though the daemon does not.  If the library
cannot be fetched, the page says so instead of showing an empty
frame.

`/compare` overlays every receiver the logs hold over one range: 1 PPS
TI, EFC, temperature, TFOM, FFOM and the predicted holdover uncertainty
a chart each with a line per receiver, the host's sensors below them a chart per quantity, and the
receivers' MDEV (solid) and ADEV (dashed) curves on one plot.
Its tab is hidden while the logs hold fewer than two receivers, and
comes back when a second appears.
A checkbox per receiver chooses which are drawn, and each receiver
keeps one color.  Until one is ticked or unticked by hand the choice
is automatic, read again with every read: every receiver with readings
in the range, or that could not be read, so one that appears later is
taken in, and the address names none.  A tick by hand writes the exact
list into the address (`receivers=`), which an address may name too;
ticks that match the automatic set drop it again, back to automatic.  Each 1 PPS TI is against that receiver's own GPS solution, so
the lines compare errors, not one unit against another.  Notes show as
on the live page, in their receiver's color.  Every receiver is asked
for the same window, so their points share one time grid; a receiver
that cannot be read is named as such, and a stability curve from a
range longer than one measurement reads says it covers the newest
part.

`/correlation` sets two measures against each other over one range:
the chosen receiver's EFC, internal temperature, oven current or 1
PPS TI, any of the host's sensors, or another receiver's EFC.  Each is
charted against time, then Y against X with its least-squares line, then r as
Y is moved against X, a bucket at a time, two hours either way, so a
peak, marked with its r and r², says which leads and by how much.  The figures are r,
r², both also in the scatter's title, r of the bucket-to-bucket
changes, which is near 0 when the two share only a slow drift, the
slope of an ordinary least-squares fit of Y on X, the best lag, and how many buckets of what
width went in.  The range is a day unless the address says otherwise,
which holds one turn of the room's temperature; zoom in for a finer
lag, or to leave out a stretch such as a crystal trim.  "Locked only", on by default
(`locked=0` turns it off), leaves out readings taken in holdover, in
recovery and at power-up, when the EFC is frozen or being slewed;
`/api/history` takes it as `locked=1`.

`/kiosk`: one screen for an unattended landscape display; no
controls, no pointer, no scrolling.  Full size from 1440x1080 CSS
pixels inside the inset, scaled down to fit a smaller page (a player's
display zoom can make one).  Left, the snapshot in large type
(mode, on one line, the receiver's time and date, TI, EFC, TFOM, FFOM, satellites,
temperature, holdover, alarms) over the journal, cut to fit; right,
the live page's TI (with its band), EFC, satellites and temperature
stack, with the host's temperature sensors on one chart below it, and the MDEV/ADEV
chart.  The stack's charts share its height evenly; a host without
temperature sensors has no sensor chart, and the rest take its room.

| Parameter | |
| --- | --- |
| `receiver` | serial; default the first listed |
| `last` | range in seconds, default 86400 (`from`/`to` as on the other pages) |
| `inset` | overscan margin: `N` percent (of width at the sides, of height top and bottom, at most 25), `Npx` pixels; one value for every edge or `X,Y` for sides, then top and bottom (`3`, `2,4`, `40px`, `24px,32px`); anything else is ignored |
| `debug` | the foot leads with how many times this browser has loaded the page with `debug`, whether this load was a navigation or a reload, its uptime, the Chrome version, the viewport, device pixel ratio and scale, and the last uncaught error |

| What | Every |
| --- | --- |
| snapshot (large type) | 1 s |
| clock | 1 s, counted on from the receiver's time at the last fast poll, by the display's own clock from when it saw that poll; stops, dims and shows its age once no new poll has come for 3 s or the link is not live |
| stack, journal | Auto: 60 s, longer once `last` over the window's width in pixels exceeds 60 s |
| MDEV/ADEV | 10 min |

Never reads `/api/status`, so no status screen and no sky plot.  Never
changes its address or history.  Each
update writes only what changed: tiles, clock and charts are kept and
updated in place, a y axis refits without redrawing its chart, and a
lost link dims the last values rather than blanking them.

A reload paints dark at once and with the last state: the page comes
with style.css, common.js and charts.js inlined, uPlot's stylesheet
does not hold the first paint, and the last snapshot and journal are
kept in localStorage.  A signage player must still not re-open the
page on a timer: set AbleSign's item duration to 0, for one.

The live, status, stability and correlation pages show one
receiver at a time, chosen by a selector that appears once there is
more than one and follows receivers and daemons as they come and go.
It lists them by model and then serial, so a unit moves in it only when
another comes or goes, not when its daemon stops answering or starts
again; with none asked for, the first live one is chosen.  A selector
the reader has open or focused is not rewritten until it is left.
The address carries the choice as `?receiver=<id>`, so it survives a
reload and moving between pages.  The pages share one lifecycle, in
`crates/smartclock-web/src/common.js`: a change of receiver clears
what was shown before the new one is read, an answer that arrives for
the last receiver is dropped, and when a daemon goes, what was read
from it is cleared and read again once it is back.  Playwright tests
check that in a browser against a faked API: `make test-web`, after
`make web-deps` once, and in CI (`.github/workflows/web.yml`), which
uploads a screenshot of each failed test as the `playwright-screenshots`
artifact, kept seven days.

Pages show only the columns the chosen unit measures: a reading it
cannot take -- a Z3801A or Z3805A has no internal temperature -- is
left out of the strip and the chart menu, not shown as a permanent
`--` or an empty chart.  What a unit measures comes from its model's
command table, in `/api/receivers`, so this holds for units only in
the logs too.

The strip on every page, and the kiosk's mode panel, are edged in the
color of the worst problem they show, and plain when nothing is
wrong; one function in `common.js`, `problemsOf`, reads the snapshot
for both:

| Tone | Problem |
| --- | --- |
| red | holdover |
| red | a lost link, or no daemon |
| red | a hardware fault, by the hardware condition register |
| red | a time reset |
| red | held in holdover for good, by the daemon's `warnings` ("Held for good" below) |
| red | FFOM 3, unlocked |
| red | no satellites tracked |
| red | the clock not set since a cold start |
| amber | recovery, waiting, power-up, or a mode the page does not know |
| amber | a stale link |
| amber | a receiver alarm |
| amber | TFOM 5 or more, or FFOM 2, holdover |
| amber | the oven not warm since a cold start |
| amber | not in position hold since a cold start: a survey, or the GPS engine still being set up |

The three "since a cold start" are clear flags of the operation and
power-up condition registers (097-59551-02 5-38, 5-39), which a warm
start leaves clear for good
([`firmware/restart.md`](firmware/restart.md), "The status registers
after a warm start").  They count only where the daemon's `last_start`
is `Cold`: after a warm start, or with no start in the receiver's log,
they say nothing.  Nor does a Z3817A's clear position hold, ever
([`firmware/z3817a-3752.md`](firmware/z3817a-3752.md), "Position
hold").  A reading the snapshot lacks is never a problem.

The strip's edge is thickened by a
shadow, so nothing in it moves, and each problem is in words in its
color too: the mode, figures of merit or satellite reading, or its
pill.  The kiosk's edge is three of its pixels, with a line per
problem under the mode word, worst first; the mode word says its own.
What to do about a warning follows the reds there, and its pill in the
strip.
A Z3815A's card state, on the status page alone, does not edge it.

### Held for good

A receiver restarted at a bad moment can stay in holdover until
somebody ends it, and its mode then reads as an ordinary amber
"waiting".  Its own answers contradict each other, and after ten
minutes of that, unchanged, the daemon warns of it, in red:

| Kind | The mode is waiting to recover, and | The warning |
| --- | --- | --- |
| `held_no_reason` | `:SYNChronization:HOLDover:WAITing?` answers `NONE`, not waiting | held in holdover, but the receiver gives no reason |
| `held_hardware` | it answers `HARD` with the hardware register 0 | held in holdover for a hardware reason the receiver does not name |
| `held_offset` | it answers `LIM`, the 1 PPS past its limit | the 1 PPS output is 62.0 ms from GPS and is not being corrected |

(097-59551-02 5-22, 5-27, 5-28.)  Beside it is since when, and what
ends it: the commands, spelled as that receiver has them, and a power
cycle, which costs the holdover's accuracy and the warm-up.  Nothing
here sends one.  A lost antenna, a manual holdover and a power-up are
none of these, and a setting's own hold, as a new antenna delay's, is
over within two minutes.  An EFC mode somebody set does warn, since it
holds the receiver without its saying so; the advice says that too.  So
does a 1 PPS that drifted past the limit in an ordinary outage, until
the receiver corrects it.

The daemon works it out from what it polls anyway
(`crates/smartclock/src/warning.rs`), by the host's clock, and it is
held through a failed poll; a daemon restart or a reconnection starts
the ten minutes again.  The strip and the kiosk only show it.  It
reaches the exporter as `smartclock_warning` and `diagnose` as a line
under the lock ([`running.md`](running.md#a-receiver-held-for-good)).
It rests on runs of HP's images in the emulator: no real receiver has
been seen held so for ten minutes.

## The exporter

The exporter answers a scrape from whatever each daemon last polled,
so scraping costs the receivers nothing and cannot compete with the
poll schedule.  Every sample is labeled with the daemon instance and
the receiver's serial and model.  It exports `smartclock_up`, and the
age of each tier as `smartclock_tier_age_seconds`, since a daemon that
has stopped polling otherwise leaves every value where it was.  A
reading the receiver declined is left out rather than exported as
zero, and so is every value whose tier is failing, has not read for
three of its intervals, or whose link is down, so a panel does not go
on drawing the last number read.  So are `position_hold`, `oven_warm`
and `date_time_valid` while clear after a warm restart, when the
firmware does not raise them again and clear says nothing
([`firmware/restart.md`](firmware/restart.md), "The status registers
after a warm start"), and a Z3817A's `position_hold` whenever it is
clear.

`smartclock_warning{kind="..."}` is 1 while the daemon warns that the
receiver is held for good, `kind` as under "Held for good" above, and
absent otherwise.  It stays through a failed poll, unlike the readings,
and goes with the link or once the fast tier has not read for three of
its intervals.

The daemons are asked all at once, each given five seconds, so a
wedged one costs a scrape five seconds rather than pushing it past
Prometheus' timeout and losing every receiver's series.  A daemon that
stops, and whose directory systemd removes with it, goes on reporting
`smartclock_up 0` under its instance name until the exporter restarts,
so an alert on `up == 0` fires instead of the series ending.
Restarting the exporter forgets a unit retired on purpose.  The
receiver's identity is asked before and after its reading, and a
scrape in which it changed is skipped, so a swap never labels one
unit's reading with the other's serial.

The host's sensors, from `smartclock-sensord`'s socket, are
`smartclock_sensor_temperature_celsius`,
`smartclock_sensor_humidity_percent` and
`smartclock_sensor_pressure_pascals`, labeled `sensor`, beside
`smartclock_sensord_up`.  A reading is left out once its latest read
failed or is older than three read periods.  A host without the service exports
none of these; once it has answered, a service that stops is
`smartclock_sensord_up 0`.
