# Status screen fixtures

Sample `:SYSTem:STATus?` screens, used as goldens for the scraper:
transcriptions from the vendor manuals, one capture from hardware, a
Z3815A screen, two from the Z3809A prototype and one constructed
(below).

- `58503a-*` from `097-59551-02` chapter 3.
- `58503b-*` from `097-58503-13` and `097-58503-12`.

Between them the manual samples cover:

- `1PPS TI --` and `Predict --`, where a value is unavailable.
- `UTC 12:00:00[?] 01 Jan 1996`, where the time is suspect.
- `LAT`, `AVG LAT` and `INIT LAT`, three spellings of the position block
  depending on survey state.
- `*2 71 316` and `*1 -- ---`, satellites being acquired, with and
  without elevation and azimuth.
- `Survey: 0% complete` alongside `Suspended:track <4 sats`.
- `Synchronized to UTC`, `Inaccurate: not tracking` and
  `Invalid: not tracking`.
- Health monitor line column spacing that varies between screens.

## From hardware

`58503a-live-01.txt` was captured from the development 58503A, firmware
3704-C.  It differs from every manual sample:

- The satellite table's fourth column is headed `SS`, not `C/N`, and
  ranges 28 to 114 here against 36 to 49 in the manuals.
- Section headings are padded with underscores (`Reference Outputs
  ______`) where the manuals show spaces.
- The screen is 79 columns wide; the manual samples are 75.
- An acquiring satellite is `* 1  24 204`, with a space after the star,
  against `*26` in the manuals, and `* 9  Acq ..` against `*26 Acq..`.
- Position reads `LAT` / `LON` / `HGT` with `(MSL)`, not `AVG LAT` with
  `(GPS)`, when the receiver is in position hold rather than surveying.
- Several lines carry trailing whitespace.

Both sets stay: the manual samples cover states the unit was not in,
such as survey and power-up, and the capture is what firmware 3704-C
sends.

## Z3815A

`z3815a-4010-01.txt` is a Z3815A U-4010.0-A status screen, locked and
surveying.  It differs from the others:

- The heading opens with the card state, `[ Active ]`, and names
  `GPSR 2` where the others say `Receiver Status`.
- The tracked group's signal column is headed `C/N`.
- The time is on the GPS scale, `GPS      16:35:21`.
- The prediction reads `Predict: --`, with a colon, while there is
  none.
- The screen carries no trailing newline.

## Z3809A prototype

`z3809a-ital-r-06-01.txt` and `-02.txt` are the Z3809A prototype's
screens, firmware ITAL_R_06-A, at power-up with no fix
(`docs/sessions/z3809a-ital-r-06-first.txt`).  They differ from the
others:

- The time is local, `LOCAL   03:53:13 [?] 04 Jan 1995`.
- The 1 PPS line reads `1PPS CLK Invalid: inacc position` or
  `1PPS CLK Invalid: not tracking`.
- The second tracks and predicts nothing, `Tracking: 0  Not Tracking:
  0`, so its table is empty.

## Constructed

`constructed-locl-gps.txt` is `z3809a-ital-r-06-01.txt` with its time
line as the Z3801A image prints it for GPS time with a time zone set,
`LOCL GPS 03:53:13 [?] 04 Jan 1995` (`status_screen_time` in
`third_party/firmware/rewritten/z3801a-3543/screen.c`; 097-z3801-01
chapter 3, "Time has four possible modes").  No capture of that line
is held.
