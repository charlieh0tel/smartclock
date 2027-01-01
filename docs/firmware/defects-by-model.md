# Which model has which defect

Which of the 58503A 3704's defects
([`58503a-3704-defects.md`](58503a-3704-defects.md)) each other
production image has, and the serious ones an image has of its own.
Each entry's cause and how to show it are on that page, with each
routine's address in every image.  Faults of the code that a user does
not meet are in [`quirks.md`](quirks.md).

An image's own defects are *seen*, on the image in the emulator
([`../emulator.md`](../emulator.md)), or *read* in its code; so is each
note.  A cell of the table says what the image's code does, and does not
say that it was run.

## Endless restarts of an image's own

Each starts from a state the receiver can reach by itself.  A warm
restart is any but a power-on: the watchdog's, so also the end of each
crash in the table.

### Z3815A 4010: any warm restart

The receiver restarts again and again for as long as its GPS engine
sends.  `gps_periodic_send` (`0x57cd8`) sends the engine the query named
by `gps_periodic`'s `query_code`, which only `gps_init` (`0x57c04`) sets
to none.  A warm restart restores the GPS record and skips `gps_init`,
so the code is 0, which is no request; `gps_request_build` (`0x5d92e`)
takes its descriptor from outside the table and calls what it finds
there.  The log has "Exception: gpsm" and a "Re-boot" each time.
*Show:* `event reset` once locked.  *Seen.*

*Clears it:* a power cycle.  *Seen.*

### Z3817A 3752: a saved EFC at either end

The receiver restarts every few seconds and never answers, from the next
start on, power-on included.  `pll_init` (`0x4c9a0`) gives the saved EFC
to `efc_clamp` (`0x338b8`), which logs "EFC at limit" for a value at or
past 0 or 1048560, before the kernel and the log's lock exist.  The EFC
is saved each three hours while locked, so an oscillator that has run
out of range is enough.
*Show:* an EEPROM whose lifetime record has the EFC 0 or 1048560.
*Seen;* the cause and how it comes to be saved, *read.*

*Clears it:* not a power cycle, nor any command, since it never reaches
a prompt (*seen*); only the lifetime record at `0x400060` written some
other way.  One with a bad checksum gives the middle of the range
(*read*).

### 58503B 1.01.04 and Z3805A 1.01.03: a warm restart with the saved EFC at either end

The same call, but `efc_clamp` (58503B `0x32d34`, Z3805A `0x24820`) logs
only once the receiver has been up for ten minutes.  A power-on starts
that count from 0 and is safe; a warm restart keeps it until after
`pll_init` (`0x4c6de`, `0x47e54`), so one after ten minutes restarts for
good.
*Show:* the same EEPROM, and `event reset` at 700 s.  *Seen* in both.

*Clears it:* a power cycle, until the next warm restart.  *Seen* in
both.

## The table

*yes*: it has the entry as 3704 does; *differs*: it has it otherwise, as
a note below says; *no*: it does not; *n/a*: it has no such command,
engine message, check or display.  An entry marked † goes by a manual,
3704's being 097-59551-02.  The 58503B's is 097-58503-13 and the Z3801A's
097-z3801-01; no manual we have covers either Z3805A, the Z3815A, the
Z3816A or the Z3817A, so there a *yes* says only that it does the same.

<!-- the table -->
| Entry | 58503B 1.01.04 | Z3801A 3543 | Z3805A 3543B | Z3805A 1.01.03 | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ----- | --- | --- | --- | --- | --- | --- | --- |
| [A restart during the GPS set-up leaves it in power-up for good](58503a-3704-defects.md#a-restart-during-the-gps-set-up-leaves-it-in-power-up-for-good): the set-up | no | yes | yes | no | differs | yes | yes |
| [A restart during the GPS set-up leaves it in power-up for good](58503a-3704-defects.md#a-restart-during-the-gps-set-up-leaves-it-in-power-up-for-good): the leap second's step | no | yes | yes | no | no | differs | yes |
| [A long time-tag name restarts the receiver](58503a-3704-defects.md#a-long-time-tag-name-restarts-the-receiver) | yes | yes | yes | yes | yes | yes | yes |
| [A byte 0xe2 at the start of a command hangs the port](58503a-3704-defects.md#a-byte-0xe2-at-the-start-of-a-command-hangs-the-port) | yes | differs | yes | yes | yes | yes | yes |
| [A number too large for a long restarts the receiver](58503a-3704-defects.md#a-number-too-large-for-a-long-restarts-the-receiver): a survey's duration | yes | yes | yes | yes | yes | yes | yes |
| [A number too large for a long restarts the receiver](58503a-3704-defects.md#a-number-too-large-for-a-long-restarts-the-receiver): an angle's seconds | yes | yes | yes | yes | yes | yes | yes |
| [XOFF with debug output on stops the loop](58503a-3704-defects.md#xoff-with-debug-output-on-stops-the-loop) | yes | yes | yes | yes | differs | yes | yes |
| [Settings or calibration that are not usable numbers cause endless restarts](58503a-3704-defects.md#settings-or-calibration-that-are-not-usable-numbers-cause-endless-restarts): the saved EFC | yes | yes | yes | yes | yes | yes | yes |
| [Settings or calibration that are not usable numbers cause endless restarts](58503a-3704-defects.md#settings-or-calibration-that-are-not-usable-numbers-cause-endless-restarts): the calibration block | differs | yes | yes | differs | differs | yes | differs |
| [Settings or calibration that are not usable numbers cause endless restarts](58503a-3704-defects.md#settings-or-calibration-that-are-not-usable-numbers-cause-endless-restarts): the limits | yes | yes | yes | yes | yes | yes | yes |
| [An event log entry spoiled by a power cut can crash its reader](58503a-3704-defects.md#an-event-log-entry-spoiled-by-a-power-cut-can-crash-its-reader) | differs | yes | yes | differs | yes | yes | yes |
| [GPS messages can overrun the receive buffer](58503a-3704-defects.md#gps-messages-can-overrun-the-receive-buffer): an unknown ID | yes | yes | yes | differs | differs | yes | yes |
| [GPS messages can overrun the receive buffer](58503a-3704-defects.md#gps-messages-can-overrun-the-receive-buffer): a length of 0 | yes | differs | differs | n/a | n/a | yes | yes |
| [An FPGA that will not load causes restarts, not a failure](58503a-3704-defects.md#an-fpga-that-will-not-load-causes-restarts-not-a-failure) | yes | yes | yes | yes | yes | yes | yes |
| [A GPS set-up step the engine refuses is sent for ever](58503a-3704-defects.md#a-gps-set-up-step-the-engine-refuses-is-sent-for-ever) | yes | yes | yes | yes | yes | yes | no |
| [The aging fit's search has no limit](58503a-3704-defects.md#the-aging-fits-search-has-no-limit) | yes | yes | yes | yes | yes | yes | yes |
| [Dates 1024 weeks in the past](58503a-3704-defects.md#dates-1024-weeks-in-the-past) † | yes | yes | yes | yes | yes | yes | yes |
| [A refused GPS setting is stored and saved all the same](58503a-3704-defects.md#a-refused-gps-setting-is-stored-and-saved-all-the-same): any setting | yes | yes | yes | yes | yes | yes | no |
| [A refused GPS setting is stored and saved all the same](58503a-3704-defects.md#a-refused-gps-setting-is-stored-and-saved-all-the-same): a position while holding | yes | yes | yes | no | no | yes | differs |
| [Setting the position already held drops the lock](58503a-3704-defects.md#setting-the-position-already-held-drops-the-lock) | yes | yes | yes | no | no | yes | no |
| [A survey asked for during the GPS set-up never runs](58503a-3704-defects.md#a-survey-asked-for-during-the-gps-set-up-never-runs) | yes | yes | yes | differs | yes | yes | differs |
| [A survey asked for as another ends never runs](58503a-3704-defects.md#a-survey-asked-for-as-another-ends-never-runs) | yes | yes | yes | differs | yes | yes | differs |
| [`:ALARm?` answers "No Alarm" with the Alarm lamp lit](58503a-3704-defects.md#alarm-answers-no-alarm-with-the-alarm-lamp-lit) | yes | n/a | n/a | yes | differs | n/a | yes |
| [A long line sent without pacing is lost](58503a-3704-defects.md#a-long-line-sent-without-pacing-is-lost): the echo | differs | differs | yes | yes | yes | yes | yes |
| [A long line sent without pacing is lost](58503a-3704-defects.md#a-long-line-sent-without-pacing-is-lost): the emptied rings | yes | yes | yes | yes | yes | yes | yes |
| [A failed self-test queues no error](58503a-3704-defects.md#a-failed-self-test-queues-no-error) † | yes | yes | yes | yes | yes | yes | yes |
| [The self-test has no EPROM test](58503a-3704-defects.md#the-self-test-has-no-eprom-test) † | yes | yes | yes | yes | yes | yes | yes |
| [Lost settings queue no error](58503a-3704-defects.md#lost-settings-queue-no-error) † | yes | yes | yes | yes | yes | yes | yes |
| [A failed save of the calibration queues no error](58503a-3704-defects.md#a-failed-save-of-the-calibration-queues-no-error) | no | differs | differs | no | differs | no | no |
| [Leap seconds are applied at the wrong time, or lost](58503a-3704-defects.md#leap-seconds-are-applied-at-the-wrong-time-or-lost): announced early | yes | differs | differs | no | no | differs | differs |
| [Leap seconds are applied at the wrong time, or lost](58503a-3704-defects.md#leap-seconds-are-applied-at-the-wrong-time-or-lost): another month's end | yes | differs | differs | yes | differs | differs | differs |
| [Leap seconds are applied at the wrong time, or lost](58503a-3704-defects.md#leap-seconds-are-applied-at-the-wrong-time-or-lost): clock set across it | yes | differs | differs | yes | differs | differs | differs |
| [Leap seconds are applied at the wrong time, or lost](58503a-3704-defects.md#leap-seconds-are-applied-at-the-wrong-time-or-lost): still announced | yes | differs | differs | yes | yes | yes | differs |
| [Leap seconds are applied at the wrong time, or lost](58503a-3704-defects.md#leap-seconds-are-applied-at-the-wrong-time-or-lost): clock first set just before | yes | differs | differs | yes | differs | differs | differs |
| [Leap seconds are applied at the wrong time, or lost](58503a-3704-defects.md#leap-seconds-are-applied-at-the-wrong-time-or-lost): GPS mode, time zone | yes | differs | differs | yes | differs | differs | differs |
| [Leap seconds are applied at the wrong time, or lost](58503a-3704-defects.md#leap-seconds-are-applied-at-the-wrong-time-or-lost): T2 code, time zone | yes | differs | differs | yes | differs | differs | differs |
| [A late answer about leap seconds puts the clock 18 s ahead](58503a-3704-defects.md#a-late-answer-about-leap-seconds-puts-the-clock-18-s-ahead) | differs | yes | yes | no | no | differs | no |
| [The clock loses a second over a warm restart](58503a-3704-defects.md#the-clock-loses-a-second-over-a-warm-restart) | no | yes | yes | no | yes | yes | yes |
| [`*TST?` makes the clock and uptime lose ticks](58503a-3704-defects.md#tst-makes-the-clock-and-uptime-lose-ticks) | yes | yes | yes | yes | yes | yes | differs |
| [Time Reset is raised though the clock was not set](58503a-3704-defects.md#time-reset-is-raised-though-the-clock-was-not-set) | yes | differs | differs | yes | differs | differs | yes |
| [The T1 time code counts UTC, not GPS time](58503a-3704-defects.md#the-t1-time-code-counts-utc-not-gps-time) † | yes | differs | differs | yes | differs | differs | differs |
| [Dates past 2100 are a day out](58503a-3704-defects.md#dates-past-2100-are-a-day-out) | yes | yes | yes | yes | yes | yes | yes |
| [An EFC mode's holdover outlasts a restart](58503a-3704-defects.md#an-efc-modes-holdover-outlasts-a-restart) | no | n/a | n/a | no | yes | n/a | yes |
| [A restart during `:GPS:REF:ADEL` or `:DIAG:TOFF` holds the loop over](58503a-3704-defects.md#a-restart-during-gpsrefadel-or-diagtoff-holds-the-loop-over) | no | yes | yes | no | yes | yes | yes |
| [A restart just after a GPS setting can stop the lock](58503a-3704-defects.md#a-restart-just-after-a-gps-setting-can-stop-the-lock) | no | yes | yes | no | no | yes | no |
| [A restart without the GPS 1 PPS shifts the 1 PPS output](58503a-3704-defects.md#a-restart-without-the-gps-1-pps-shifts-the-1-pps-output) | differs | differs | yes | differs | yes | yes | yes |
| [Conditions that outlast a restart are not raised again](58503a-3704-defects.md#conditions-that-outlast-a-restart-are-not-raised-again): GPS | no | no | no | no | yes | yes | yes |
| [Conditions that outlast a restart are not raised again](58503a-3704-defects.md#conditions-that-outlast-a-restart-are-not-raised-again): EFC | differs | yes | yes | differs | yes | yes | differs |
| [Conditions that outlast a restart are not raised again](58503a-3704-defects.md#conditions-that-outlast-a-restart-are-not-raised-again): supplies | no | no | no | no | yes | yes | yes |
| [Conditions that outlast a restart are not raised again](58503a-3704-defects.md#conditions-that-outlast-a-restart-are-not-raised-again): the holdover threshold | no | yes | yes | no | yes | yes | yes |
| [Conditions that outlast a restart are not raised again](58503a-3704-defects.md#conditions-that-outlast-a-restart-are-not-raised-again): position hold and power-up | no | yes | yes | no | yes | yes | yes |
| [Conditions that outlast a restart are not raised again](58503a-3704-defects.md#conditions-that-outlast-a-restart-are-not-raised-again): the self-test's failure | no | yes | yes | no | yes | yes | yes |
| [Conditions that outlast a restart are not raised again](58503a-3704-defects.md#conditions-that-outlast-a-restart-are-not-raised-again): the user's bit | yes | yes | yes | yes | yes | yes | yes |
| [Holdover's drift carries a rounding error](58503a-3704-defects.md#holdovers-drift-carries-a-rounding-error) | no | yes | yes | no | no | yes | no |
| [The aging fit can use two values that were never set](58503a-3704-defects.md#the-aging-fit-can-use-two-values-that-were-never-set) | yes | yes | yes | yes | yes | yes | yes |
| [The antenna delay stops at 999 us](58503a-3704-defects.md#the-antenna-delay-stops-at-999-us) † | yes | no | no | yes | yes | yes | yes |
| [`:GPS:INITial:POSition` takes heights far out of range](58503a-3704-defects.md#gpsinitialposition-takes-heights-far-out-of-range) † | yes | yes | yes | differs | differs | yes | differs |
| [A new survey first answers with the last one's position](58503a-3704-defects.md#a-new-survey-first-answers-with-the-last-ones-position) † | yes | yes | yes | differs | yes | yes | n/a |
| [A GPS engine silent partway through a setting can stop the lock](58503a-3704-defects.md#a-gps-engine-silent-partway-through-a-setting-can-stop-the-lock) | differs | yes | yes | no | no | yes | no |
| [The leap second queries answer before the first lock](58503a-3704-defects.md#the-leap-second-queries-answer-before-the-first-lock): `STATe?` † | yes | yes | yes | yes | yes | yes | yes |
| [The leap second queries answer before the first lock](58503a-3704-defects.md#the-leap-second-queries-answer-before-the-first-lock): a saved leap second † | yes | yes | yes | yes | yes | yes | differs |
| [`:DIAGnostic:LOG:READ:ALL?` is not an answer the manual describes](58503a-3704-defects.md#diagnosticlogreadall-is-not-an-answer-the-manual-describes) † | yes | yes | yes | yes | yes | yes | yes |
| [`:SER1:PARity ONE` is accepted](58503a-3704-defects.md#ser1parity-one-is-accepted) † | yes | no | no | yes | yes | yes | yes |
| [`:SYSTem:LANGuage "PRIMARY"` is refused](58503a-3704-defects.md#systemlanguage-primary-is-refused) † | yes | no | no | yes | differs | yes | yes |
| [The installer's self-test query says everything failed](58503a-3704-defects.md#the-installers-self-test-query-says-everything-failed) | differs | no | no | no | differs | no | no |
| [Commands that do nothing](58503a-3704-defects.md#commands-that-do-nothing): `:PTIM:TCOD:CONT ON` | yes | n/a | n/a | no | no | no | yes |
| [Commands that do nothing](58503a-3704-defects.md#commands-that-do-nothing): `:DIAG:ROSC:EFC:DATA` | no | n/a | n/a | no | yes | n/a | no |
| [Commands that do nothing](58503a-3704-defects.md#commands-that-do-nothing): `:DIAG:GPS:ACUR:ALAR` | differs | n/a | n/a | differs | no | no | differs |
| [Commands that do nothing](58503a-3704-defects.md#commands-that-do-nothing): `:SYNC:HOLD:TUNC:PRED:DUR` | yes | yes | yes | yes | yes | yes | yes |
| [Commands that do nothing](58503a-3704-defects.md#commands-that-do-nothing): `:SYST:COMM:SER1:CONT:HPAC` | no | n/a | n/a | yes | yes | no | no |
| [Commands that do nothing](58503a-3704-defects.md#commands-that-do-nothing): `:SENS:DATA:MEM:SAVE` | yes | yes | yes | yes | yes | yes | yes |
| [Serial settings queries can answer junk](58503a-3704-defects.md#serial-settings-queries-can-answer-junk) | differs | yes | yes | yes | yes | differs | differs |
| [A negative number for an unsigned setting loses its sign](58503a-3704-defects.md#a-negative-number-for-an-unsigned-setting-loses-its-sign) | no | n/a | n/a | no | no | n/a | no |
| [`:DIAG:GPS:POS:MSEConds?` answers a wrong number for too many degrees or minutes](58503a-3704-defects.md#diaggpsposmseconds-answers-a-wrong-number-for-too-many-degrees-or-minutes) † | yes | yes | yes | yes | yes | yes | yes |
| [One time tag in 256 is refused](58503a-3704-defects.md#one-time-tag-in-256-is-refused) | yes | yes | yes | yes | yes | yes | yes |
| [`*IDN?` runs a full-length model or serial into the next field](58503a-3704-defects.md#idn-runs-a-full-length-model-or-serial-into-the-next-field) | yes | yes | yes | yes | yes | yes | yes |
| [A power cut while saving can lose or mix the settings](58503a-3704-defects.md#a-power-cut-while-saving-can-lose-or-mix-the-settings) | yes | yes | yes | yes | yes | yes | yes |
| [After a power cut the event log can lose or miscount entries](58503a-3704-defects.md#after-a-power-cut-the-event-log-can-lose-or-miscount-entries): an entry cut short | yes | yes | yes | yes | yes | yes | yes |
| [After a power cut the event log can lose or miscount entries](58503a-3704-defects.md#after-a-power-cut-the-event-log-can-lose-or-miscount-entries): an erase cut short | differs | yes | yes | differs | differs | yes | yes |
| [After a power cut the event log can lose or miscount entries](58503a-3704-defects.md#after-a-power-cut-the-event-log-can-lose-or-miscount-entries): a clear of the reset log cut short | yes | yes | yes | yes | yes | yes | yes |
| [The watchdog's log entry gives the wrong counts](58503a-3704-defects.md#the-watchdogs-log-entry-gives-the-wrong-counts) | yes | yes | yes | yes | yes | yes | yes |
| [The oven supply's fault tests one channel and logs another](58503a-3704-defects.md#the-oven-supplys-fault-tests-one-channel-and-logs-another): the channel | n/a | n/a | n/a | n/a | no | no | n/a |
| [The oven supply's fault tests one channel and logs another](58503a-3704-defects.md#the-oven-supplys-fault-tests-one-channel-and-logs-another): stays raised | n/a | n/a | n/a | n/a | yes | yes | n/a |
| [The GPS self-test counts an answer on its last try as none](58503a-3704-defects.md#the-gps-self-test-counts-an-answer-on-its-last-try-as-none) | yes | yes | yes | differs | differs | yes | differs |
| [The interval's mean is a fiftieth low after the fine adjustment](58503a-3704-defects.md#the-intervals-mean-is-a-fiftieth-low-after-the-fine-adjustment) | differs | no | no | differs | differs | no | differs |
| [The fine adjustment does not give up as its limit says](58503a-3704-defects.md#the-fine-adjustment-does-not-give-up-as-its-limit-says) | yes | yes | yes | yes | differs | yes | yes |
| [Waiting out a leap second can take minutes longer](58503a-3704-defects.md#waiting-out-a-leap-second-can-take-minutes-longer) | yes | yes | yes | no | no | yes | yes |
| ["PWR CYCLD ?" from `:ALARm?`](58503a-3704-defects.md#pwr-cycld--from-alarm) | yes | n/a | n/a | yes | yes | n/a | yes |
| [The survey's progress is now and then a tenth low](58503a-3704-defects.md#the-surveys-progress-is-now-and-then-a-tenth-low) | yes | yes | yes | yes | yes | yes | n/a |
| [Misspelled and empty debug lines](58503a-3704-defects.md#misspelled-and-empty-debug-lines): "Peforming" | yes | yes | yes | yes | yes | yes | yes |
| [Misspelled and empty debug lines](58503a-3704-defects.md#misspelled-and-empty-debug-lines): "ocurred" | no | yes | yes | no | differs | differs | no |
| [Misspelled and empty debug lines](58503a-3704-defects.md#misspelled-and-empty-debug-lines): the empty "ROOT: " | yes | yes | yes | yes | yes | yes | yes |
| [Log entries carry leftover bytes in the EEPROM](58503a-3704-defects.md#log-entries-carry-leftover-bytes-in-the-eeprom) | yes | yes | yes | yes | yes | yes | yes |
| [Option 001's display](58503a-3704-defects.md#option-001s-display): junk after `*TST?` | yes | n/a | n/a | n/a | n/a | n/a | n/a |
| [Option 001's display](58503a-3704-defects.md#option-001s-display): holdover's hours † | yes | n/a | n/a | n/a | n/a | n/a | n/a |
| [Option 001's display](58503a-3704-defects.md#option-001s-display): a restart in holdover † | no | n/a | n/a | n/a | n/a | n/a | n/a |
| [Option 001's display](58503a-3704-defects.md#option-001s-display): Shift with an alarm | yes | n/a | n/a | n/a | n/a | n/a | n/a |
| [The Time RAIM commands always fail](quirks.md#the-58503a-3704) | no | no | no | differs | no | no | no |
| [The logged tolerance value a hundredth low](quirks.md#reads-of-what-nothing-set) | yes | no | no | yes | yes | yes | yes |
<!-- end of the table -->

## Where they differ

### Crashes and hangs

- **A restart during the GPS set-up.**  Z3815A: the same state is kept,
  but its own endless restarts come first (*seen*).  Z3816A: with a UT
  Plus engine the leap second's step waits for no acknowledgment
  (*read*).
- **A byte 0xe2.**  Z3801A: only with the port set to 8 data bits
  (*read*); at the default 7 it arrives as `b` and gives -113 (*seen*).
- **XOFF with debug output on.**  Z3815A: debug output goes to port 2, so
  it takes `:SER2:PACE XON` and an XOFF there (*read*).
- **The calibration block.**  58503B, Z3805A 1.01.03, Z3815A, Z3817A: the
  EFC's calibration (`:DIAG:ROSC:EFC:ASLOPe`, `:BSLOPe`, `:DADC`) is
  taken as unchecked as the TC (*seen* in the Z3817A, *read* in the
  others).
- **A spoiled log entry.**  58503B, Z3805A 1.01.03: an entry whose text
  address is `0x7fffc` or more counts as free and is written over
  (*read*).
- **GPS messages.**  Z3801A, Z3805A 3543B: `@@Bh` overruns into the
  buffer's own cursor, which lies next to it: no restart, but no lock
  and little or no answer for minutes (*seen*).  Z3805A 1.01.03, Z3815A:
  the text is bounded, but a sentence of more than 19 commas spoils the
  GPS message counts (*read*).

### Settings, survey and position

- **A position while holding.**  Z3805A 1.01.03, Z3815A: the emulated
  GT-74 takes it (*seen*).  Z3817A: no error and nothing sent; see its
  own section.
- **A survey asked for.**  Z3805A 1.01.03, Z3817A: it is lost at other
  times; see their own sections.
- **"No Alarm".**  Z3815A: `:LED:ALAR?` does not show it, being always 0
  (*seen*); nothing sets `led_alarm` (*read*).
- **A long line.**  58503B: the reader falls behind more slowly, so it
  takes a longer line (*seen*).  Z3801A: only with `:FDUPlex ON`, which
  is off by default (*seen*).
- **A failed save of the calibration.**  Z3801A, Z3805A 3543B: no
  `:GPS:REF:BIAS`; the other two queue nothing (*seen* in the 3543B).
  Z3815A: -311 always goes to port 2's queue, so port 1 does not see its
  own (*read*).
- **Heights out of range.**  Z3805A 1.01.03, Z3815A: no error at all
  (*seen*).  Z3817A: -221, since position hold is always on (*seen*).
- **The last survey's position.**  Z3805A 1.01.03: for good, when the new
  survey is one that never runs (*seen*).
- **An engine silent partway.**  58503B: with a UT Plus engine, only in a
  setting that sends it something, not in position hold's (*read*).
- **Serial settings queries.**  58503B, Z3816A, Z3817A: not
  `SBITs?`, which always answers 1 (*seen* in the Z3817A).
- **`:SYSTem:LANGuage "PRIMARY"`.**  Z3815A: port 1 refuses every
  language, `INSTALL` too (*read*).
- **The installer's self-test query.**  58503B, Z3815A: +9, two of the
  bits, not all (*seen*).
- **`:DIAG:GPS:ACUR:ALAR`.**  58503B, Z3805A 1.01.03: still no alarm, but
  `:DIAG:GPS:ACUR:STATe?` goes by it (*read*).  Z3817A: no antenna
  current to check (*read*).
- **`:PTIM:TCOD:CONT ON`,** a *no:* the Z3805A 1.01.03, Z3815A and Z3816A
  send their `ES` message by it, not a T1 or T2 code (*seen* in the
  Z3816A).
- **Time RAIM.**  Z3805A 1.01.03: another cause; see its own section.

### Time and leap seconds

- **GPS time by default.**  The Z3801A, Z3805A 3543B, Z3815A and Z3816A
  come with `:DIAG:GPS:UTC 0`, and their clock has no second 60.  There a
  leap second is only a step of the GPS-UTC offset, `:PTIM:LEAP:ACC?`:
  booked for the wrong date, it steps then; dropped, it does not.  A time
  zone alone brings on "GPS mode, time zone".  T1 is right as they come.
  The T2 code's wrong seconds, the clock set just before a leap second
  and the false Time Reset need `:DIAG:GPS:UTC 1`.  The default, the
  zone's step and T1 *seen;* the rest *read.*
- **Announced early.**  Z3805A 1.01.03, Z3815A, a *no:* the GT-74 gives
  the date, and one counts only in its own month (*seen* in the 1.01.03).
- **Still announced.**  Z3801A, Z3805A 3543B: until the next check, up to
  65,536 s on, whatever the day (*read*).
- **A late answer.**  58503B, Z3816A: only with a VP engine (*read*).
  Z3817A: it never sends `@@Aw` (*read*).
- **Set just before one.**  Z3801A, Z3805A 3543B: in GPS time the wait
  comes 18 s early, and `:PTIM:LEAP:ACC?` can stay one short (*seen* in
  the 3543B); see their own section.
- **Z3817A.**  All of these need `@@Bj` in the reference's stream, which
  it never asks for; without one no leap second is applied (*seen*), and
  none is saved for its queries to give (*read*).
  `:PTIM:UTC 0` changes neither the reference's time nor T1's count
  (*read*).
- **`*TST?`.**  Z3817A: the clock lost no second over three (*seen*);
  the masking is the same (*read*).

### The loop and the monitors

- **A restart without the GPS 1 PPS.**  58503B, Z3805A 1.01.03: every warm
  restart begins again at power-up and loads the FPGA, so the 1 PPS shifts
  whether or not GPS's is there, but power-up sets it right without a
  wait (its lock *seen,* the load *read*).
  Z3801A: neither `:ROSC:HOLD:REC:LIM:IGN` alone nor waiting clears it;
  see "Z3801A 3543 and Z3805A 3543B".
- **What a warm restart restores.**  58503B, Z3805A 1.01.03: nothing of
  the loop or the GPS record, hence each *no* for these entries (*seen*
  in part).  Z3815A: all of it, but its own endless restarts come first
  while the engine sends (*seen*).
- **EFC failure at start.**  58503B, Z3805A 1.01.03: raised after ten
  minutes (*seen*).  These and the Z3817A: see "Endless restarts of an
  image's own".
- **A log erase cut short.**  58503B, Z3805A 1.01.03, Z3815A: the log is
  a ring of laps, so old entries of the other lap make it a full log
  (*read*).
- **The oven supply's fault stays raised.**  Z3815A, Z3816A: the fault is
  the oscillator current's, tested and logged by one channel (*read*).
- **The GPS self-test.**  Z3805A 1.01.03: `*TST?` asks first by another
  routine, `gps_diag_sequence` (`0x47bfc`), which counts rightly.
  Z3815A, Z3817A: the firmware answers itself at once, so the last try is
  hardly reached.  All *read.*
- **The interval's mean.**  58503B, Z3805A 1.01.03, Z3815A: more than a
  fiftieth low, since the readings can stop before 50.  Z3817A: a
  twenty-sixth, with a PP2S reference.  All *read.*
- **The fine adjustment.**  Z3815A: nor does its new repeat of the sync,
  while the interval is 10 us or more, have a limit (*read*).
- **"ocurred".**  Z3815A, Z3816A: in "SCI receiver error ocurred" too
  (*read*).

### Where the Z3801A's manual says less

097-z3801-01 lists no parts tested by `*TST?` (p. 4-4), no -315, and
none of `:PTIM:DATE?`, `:PTIM:LEAP:DATE?`, `:PTIM:LEAP:DURation?`,
`:PTIM:LEAP:STATe?` and `:DIAG:LOG:READ:ALL?`.  It
gives the height no range (p. 4-6), and says that during a survey
`:GPS:POS?` gives the survey's estimate (p. 4-6), not -230.

## Other defects by image

The Z3815A 4010's smaller faults are in [`quirks.md`](quirks.md).

### Z3801A 3543 and Z3805A 3543B

- *The primary oven's failure is never raised.*  Hardware bit 4, which
  097-z3801-01 gives it (p. 4-17), stays clear, and the status screen
  says "Oven Pwr: OK": `hmon_check_supplies` (Z3801A `0x22c44`, Z3805A
  `0x23d80`) averages the oven's channel and compares it with nothing.
  *Read.*
- *A recovery told to ignore the holdover limit fails on it.*  With the
  1 PPS past the limit, `:ROSC:HOLD:REC:LIM:IGN` starts a recovery, which
  the manual gives as its use (097-z3801-01 p. 4-9), but the receiver
  falls back to waiting, its 1 PPS not moved, each time it is sent.
  `holdover` (`0x43abc`, `0x43a90`) clears the ignoring as it hands over,
  and `fine` (`0x453c4`, `0x4538c`) then tests the same limit; the other
  images' keep the ignoring for that test.  The Z3805A escapes when the
  1 PPS is more than `:ROSC:LIM:THR` off, 1 ms unless set: there
  `sync_perform` (`0x44f5e`) first puts it on GPS.  The Z3801A's
  (`0x44f8a`) does that only in power-up or when asked, so it fails
  however far off the 1 PPS is.
  *Show:* in the Z3801A, "A restart without the GPS 1 PPS shifts the
  1 PPS output" ([`58503a-3704-defects.md`](58503a-3704-defects.md)),
  then the command.  In either, `event pps-step 300000` once locked, then
  the command.  *Seen.*

  *Clears it:* `:PTIM:SYNC:IMM` while it recovers, after the command
  (*seen* in both), or a power cycle (*seen* in the Z3801A).  Once
  holdover has outlasted `:ROSC:HOLD:DUR:MEAS:THR`, the Z3801A recovers
  without a command and does not fall back (*seen*), but moves the 1 PPS
  only 100 ns at a time, one step every two seconds: weeks for a tenth of
  a second (*read*).
- *A leap second still announced on a quarter's first day is booked
  again,* for that quarter's end.  `leap_event_create` (`0x463fa`,
  `0x463c2`) has no test for the day, as the others' has.  *Read.*
- *UTC worked out from GPS time is wrong while the offset is known.*
  `gps_to_utc` (`0x11580`) takes the offset off only when it is not
  valid ([`quirks.md`](quirks.md), "Wrong results").  *Read;* its effect
  on the wait for a leap second *seen* in the 3543B.
- *A leap year's December 31 can come out as the next year's January 0,*
  from `days_to_date` (`0x10e72`; [`quirks.md`](quirks.md), "Wrong
  results").  The Z3815A 4010's (`0x20e98`) does the same.  *Read.*

### Z3801A 3543, both Z3805As and Z3816A 4001

*An oven supply out of tolerance leaves the Alarm lamp dark,* and
`:LED:ALARm?` 0, while the status screen says "Oven Pwr: Err" and, with
the alarm preset's enables, the status byte asks for service.
097-z3801-01 gives the lamp to every bit of the hardware register
(p. 4-17).  In the Z3805As and the Z3816A `status_summary_update`
(3543B `0x46470`, 1.01.03 `0x4703a`, Z3816A `0x49f76`) lights it for the
other supplies but passes over bits 4 and 5, the ovens'; the Z3816A's
takes bit 5, which that image never raises, and not bit 4, which it
does.  In the Z3801A no condition lights the lamp: only
`:LED:ALARm:USER` writes `led_alarm` (`scpi_set_LED_ALARm_USER`,
`0x2c85a`).
*Show:* a board file that gives the outer oven's ADC channel too high
a voltage.  *Seen* in the Z3801A and both Z3805As; the Z3816A *read.*

### 58503B 1.01.04, Z3805A 1.01.03, Z3815A 4010, and Z3817A 3752

*The measured holdover uncertainty can be tens of milliseconds out,* and
given as valid.  `:SYNC:HOLD:TUNC:MEAS?`, which no manual we have
describes, gives the time error that a holdover begun a day ago would
have made ([`loop.md`](loop.md), "In every image").  After a holdover it
can give 0.03 s or so, 0.1 s in the Z3817A, for 45 minutes a day later,
and the right figure after that.  If GPS is lost in the first 11 of those
minutes, it gives it for the whole holdover.

`measured_uncertainty_update` (58503B `0x45d56`, Z3805A `0x4160a`,
Z3815A `0x4a17c`, Z3817A `0x46016`) keeps each aging fit at the newest
entry of the EFC's history that the fit took.  An entry with the loop
locked for less than 675 s of its 2700 is a light one, which most fits
leave out (`aging_fit`, `0x4664c`, `0x41f00`, `0x4aa94`, `0x468f6`), so
nothing is kept there and its place has what was there before: zeros, if
it has not been used since the loop started.  32 entries later
`measured_uncertainty_compute` (`0x45b26`, `0x413da`, `0x49f24`,
`0x45dea`) tests only that the entry is there and a day old, sums from
that fit, and takes the whole EFC for an error.

- *What makes one:* GPS lost for more than about 34 minutes of an
  entry's 45, but not all of it.  After a longer outage the first entry is
  a light one a quarter of the time.  The 32 entries after it must then
  follow with none missing.
- *58503B and Z3805A:* any such entry among the first 64, two days, once
  six are not light, or four of the first ten; those of the first 3 h
  45 min of uptime all count as light.  Later the place has the fit of
  two days before, and the figure is wrong by less.
- *Z3817A:* only the 30th to 32nd entry, if it locks soon after power-on.
  *Z3815A:* then none.  In both, the 18th to 32nd if the loop starts
  after half a day of uptime, as a self-test restarts it.  Later the place
  has the fit of a day before.
- *What uses it:* not the loop, the TFOM, the FFOM, or any status bit or
  alarm.  A time uncertainty test of it (`:DIAG:ROSC:PTESt:TYPE MEAS`)
  counts it as a miss, and can fail for it.  The Z3815A also shows it as
  the status screen's "Predict" (`status_snapshot`, `0x55d1e`), and, as
  one of two cards, may take itself out of service for it, "switchover ACT unstable"
  (`switchover_check`, `0x3449a`).

*Show:* in the 58503B, `--skip-warm-up --ocxo-aging 1e-10` and the
antenna off from 30170 s to 32820 s: the query gives -0.037 s from
119090 s to 121780 s, and under a microsecond just before and after.
Take the antenna off again at 119180 s, and it gives the same two and a
half hours into the holdover.  *Seen* in the 58503B, on the 58503A's FPGA
model (`--fpga-design 58503a-z3801a`), which is faster, and the Z3805A;
in the Z3817A, its 30th entry made a light one with `:SYNC:HOLD:INIT` and
`:SYNC:HOLD:REC:INIT`.  In the Z3815A its routines, *called alone*; what
uses it, *read.*

### Z3805A 1.01.03 and Z3817A 3752

*A DUART whose counter or loopback fails passes the self-test.*
`:DIAG:TEST? UART` and `*TST?` answer 0, and the self-test failure bit of
`:STAT:OPER:HARD:COND?` stays clear.  `selftest_uart` (Z3805A `0x1804c`,
Z3817A `0x27c44`) keeps only the interrupt vector register's bit of the
result, after it has reported the rest; at power-on
`selftest_uart_with_lamp` (`0x19222`, `0x28bb4`) does the same, so "Self-test
failed" is not logged.  The failure does show in the log, as "DUART fail,
code = 0002", and on the port, as "UART: counter FAIL", with
`:DIAG:SYST:DOUT 1`.  The 58503A 3704 answers +2 and +16 to the same
fault.
*Show:* a board file whose DUART has `x1_hz = 2600000`.  *Seen* in both,
the loopback's failure in the Z3817A; the power-on routines *read.*

### 58503B 1.01.04, Z3805A 1.01.03, and Z3817A 3752

*A self-test in `USER` EFC mode leaves the loop steering nothing.*  With
`:DIAG:ROSC:EFC:MODE USER`, which no HP manual describes, the loop is
held and the EFC is what `:DIAG:ROSC:EFC:DATA` gives.  A self-test
restarts the loop, and `pll_init` (58503B `0x4c6de`, Z3805A `0x47e54`,
Z3817A `0x4c9a0`) clears the hold but not the mode, so
`efc_write_dithered` (`0x32cd0`, `0x247bc`, `0x33850`) goes on writing the
command's value while the loop steers its own.  If the value is far from
what the oscillator needs, the receiver stays in power-up.  If it is
near, `:SYNC:STAT?` gives `LOCK` and the GPS Lock lamp is lit while the
1 PPS drifts.  The 58503A 3704 and Z3815A 4010 keep the mode too, but
write the loop's value in any mode.
*Show:* `USER` once locked, a value for `:DIAG:ROSC:EFC:DATA`, then
`*TST?` or `:DIAG:TEST? ALL`.  *Seen* in the 58503B; the others *read.*

*Clears it:* `:DIAG:ROSC:EFC:MODE NORM`.  *Seen* in the 58503B.

### Z3805A 1.01.03

One cause, two effects.  A descriptor's request code of `0x80` or more is
kept in a byte, which is sign-extended, so no test for the code matches.

- *A survey asked for while holding never runs.*  `:DOUG:STAT ONCE` gives
  -300, then `ONCE` and "Hold", for good:
  `pll_scpi_send_to_loop` (`0x435b4`) does not know the code `0x81`, yet
  the state is stored.  Asked for in the first half minute after power-on
  it runs.  *Seen.*
- *The Time RAIM commands always fail,* with -230 or -200:
  `gps_message_supported` (`0x52824`) gets `0x87` so.  *Seen.*

### Z3817A 3752

- *A setting for the GPS engine is accepted and never sent.*  It gives no
  error, and its query gives the new value.  `gps_request_admitted`
  (`0x52abc`) lets few requests through to the reference's line, and the
  rest are answered as done.  *Seen* for the position, *read* for the
  others.
- *A survey never runs,* whenever it is asked for: `ONCE`, -221 and
  "Hold".  Its request is one of those.  *Seen.*
- *`:PTIM:LEAP:ACC?` gives 0.*  `gps_leap_ack` (`0x4c402`) takes the
  offset as the difference between the engine's time before and after a
  switch of its time mode, and the switch is not sent.  The 0 *seen;* the
  cause *read.*
