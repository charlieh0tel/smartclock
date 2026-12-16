# The GPS receiver link

How the Z3801A 3543, the Z3805A 3543B and the 58503A 3633 and 3704
talk to their Motorola VP Oncore engine, and so what an engine in
their place must do.  The source is the hand-written C of each image,
`third_party/firmware/rewritten/IMAGE/` (`gps_oncore.c`,
`gps_requests.c`, `gps_task.c`, `gps_receiver.c`,
`pll_gps_control.c`, `types/smartclock.h`), and the ROMs.  Addresses
are the 58503A 3704's unless an image is named.  3633 has no C: its
facts here were read from its ROM and are marked so.  Message
layouts are `third_party/motorola/VPCommands.pdf`, cited by page.  The
Z3816A, the 58503B, the Z3815A and the Z3817A come in where named, in
"Which engines each image accepts" and in "In every image".

Routines and labels are named as in each image's `names.tsv`; the
tables give each image's address for them (`make
check-address-tables`).

`crates/smartclock-gps` holds this link's framing as code, for a tool
that talks to an engine or stands in for one: the Oncore IDs and
lengths of "Framing" and "The message table" with an encoder and a
deframer, and the same for the Z3815A's NMEA sentences ("In every
image").  Its tables hold only what an image sends or decodes, and its
tests check them against the images' own.  Beside the framing it has a
record of what an engine knows in one second -- time, leap second, fix,
satellites, almanac, antenna -- holding only what the messages below
carry, in their units, and sources that give one each second: a fixed
sky, a scripted one, a recording.  A crate beside it,
`crates/smartclock-gps-ublox`, makes those records of a u-blox
receiver's UBX output, as `crates/smartclock-ubx` decodes it (that
crate encodes the receiver's configuration messages too), which
is no receiver's link and is not described here.  Its `engine` module is a model that
stands in for an Oncore, a VP of six or eight channels or a UT Plus:
it answers the commands of "The message table" and sends the
continuous messages from each second's record, to the rules listed
below for what an engine in a receiver must do.  One made six-channel
can be set to become an eight-channel Oncore at its first `@@Ea`
(`Options::eight_on_ea`, which holds the identity it becomes): from
then on it answers `@@Cj` as that one, through a `@@Cf` too, until it
is made again, as at a power-up; it turns with that one's defaults for
the settings no command has set, and fixing if that one is a UT Plus,
which is never idle ("Six or eight channels" has when a
58503A sends that `@@Ea`).  One can be made configured, as an engine
that keeps its output rates and setup through a power cycle
(VPCommands pp. 70, 124 and 138) comes up sending unasked
(`Options::saved`, a `SavedConfiguration`).  Tests of a real VP showed
how much it keeps: configured (its settings, a held position, `@@Ea`
and `@@En` each second with Time RAIM on, `@@Bb` at each change,
`@@Cg` 1) and power-cycled with no backup power, it came back up
exactly as left, fixing, its outputs running unasked, Time RAIM on at
a limit of 10, the pulse mode as set and all 20 `@@A` settings queried
as saved; only its clock was lost.  Told `@@Cf` and power-cycled the
same way, it came up idle and silent, its position status's time at
1997-01-01 12:00:00 and standing, its almanac dropped and its settings
at `@@Cf`'s values.  A caller makes a configuration from
`SavedConfiguration::starting`, how the model powers up with nothing
saved, changed by its `with_` methods, and checks it as
`Engine::new` does (`SavedConfiguration::check`).  One configuration is
built in, `CONFIGURATION_58503A`: how the 58503A's power-up script
`0x53` and its Time RAIM request leave an eight-channel engine
("Time RAIM"), fixing, with `@@Ea` and `@@En` each second and `@@Bb` at
each change.  It is for a receiver that cannot command its engine,
as the Z3817A, whose 3752 refuses every engine request internally and
so sends nothing ("Which engines each image accepts" and "The Z3817A
takes an `@@Ea` stream").  `@@Cf` puts such
an engine back to the defaults, not to the configuration (p. 116), and
a VP idle (p. 118).  What the commands set
it to -- mask angle, position and altitude hold, time base, the 1 PPS's
cable delay, offset and mode, application type, initial position -- it
gives as types (`Engine::settings`), and `Engine::receive` returns
whether a command reset it (`@@Cf`) and which settings changed, for a
tool that has something else to set the same way.  Its `engine::furuno`
module stands in for the Z3815A's GT-74 the same way ("In every
image").  How these crates and `smartclock-gps-feed` fit together,
and where each part lives, is drawn in
[the GPS support architecture](https://charlieh0tel.github.io/smartclock/gps-architecture.html).

## The serial link

The Oncore is on channel A of a 68681 DUART at `0x200000`, whose
sixteen registers sit on odd byte addresses (`0x200001` + 2*n).
`rewritten/common/duarta.c` is the driver, in each image with a DUART: `duarta_isr` puts each
received byte in a ring, `drta_get_byte` takes one, each image's own
in its `duarta.c`, its overrun message the image's text, and
`drta_send_message` sends a command by interrupt.  In the Z3816A 4001:

| Function | Role |
| -------- | ---- |
| `FUN_0002dbdc` | DUART interrupt handler; reads the interrupt status at `0x20000b` and dispatches |
| `duarta_isr` | channel A receive; copies bytes from `0x200007` into a 256-byte ring at `0x103595` (write index `0x103593`, read index `0x103594`) and posts event `0x4000` |
| `drta_get_byte` | takes one byte from the ring |
| `gps_receive` | the message framer |

Channel B's receive routine (`duartb_isr`) records error bits and
buffers no data; `duartb_loopback_check` is a channel B loopback
self-test that sends `DUART` and checks the echo.

<!-- address_tables.py duarta_isr drta_get_byte gps_receive duartb_isr duartb_loopback_check -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `duarta_isr` | `0x1e5cc` | -- | `0x1e46e` | `0x1e936` | `0x1e766` | `0x2ee92` | `0x2dab2` | `0x2d866` |
| `drta_get_byte` | `0x1e086` | -- | `0x1df40` | `0x1e320` | `0x1e238` | `0x2e95a` | `0x2d6dc` | `0x2d258` |
| `gps_receive` | `0x4c124` | `0x52652` | `0x4b804` | `0x4d502` | `0x4b846` | `0x57510` | `0x50314` | `0x521f8` |
| `duartb_isr` | `0x1e65c` | -- | `0x1e4fe` | `0x1e9c6` | `0x1e7f6` | `0x2ef22` | `0x2db42` | -- |
| `duartb_loopback_check` | `0x1ea58` | -- | `0x1e8ec` | `0x1edda` | `0x1ebe4` | `0x2f332` | `0x2dc9a` | `0x2db28` |
<!-- end address_tables.py -->

## Framing

`gps_receive` (state `gps_receive_state`) frames one message at a
time into `gps_response_buffer`, 294 bytes:

| State | Takes |
| ----- | ----- |
| 0, 1 | `@` |
| 2 | first ID character, an upper-case letter |
| 3 | second ID character, a letter; then looks the ID up in the message table for its length (`gps_response_lookup`, `0x4c090`) |
| 4 | the body, to the table's length; the last byte is the checksum, the XOR of every byte from the ID on (`oncore_checksum`) |
| 5, 6 | CR, then LF |

A wrong byte counts a frame error and starts again, from that byte if
it is an `@`; a bad checksum counts and starts again.  So:

- The engine must send each message at exactly the table's length
  (below).
- An ID not in the table is counted and not framed: the framer stays
  in state 3 and tests each further letter with the one before as an
  ID.
- Never send `@@Ao`, `@@Bh` or `@@Ci`.  Their table length is 0, so
  the body count starts at -6 in a 16-bit counter
  (`gps_response_remaining`) and runs 65530 bytes, past the buffer
  and into `gps_response_cursor` behind it.

Each of the three, given to the 58503A 3704's framer amid the engine's
once-a-second `@@Ea` and `@@En`, was run against the ROM's code and
against the hand-written C, with the same outcome; the times are the
ROM's.  Nothing more is framed.  The buffer's 294 bytes fill; the
295th and 296th bytes from the message's first `@` land on the top
half of `gps_response_cursor` (`0x101520`), which the framer steps in
memory before each store (`0x4c234`), so the stores go on from
`0x1522` plus the 296th byte times `0x10000`, the 295th lying above
the 24-bit bus, wherever the traffic puts them:

- `@@Ao`: the byte was `0x00`, so the stores went to the flash's
  write select, CS6, from `0x1522` (restart.md, "The chip selects");
  the Am29F010s ignore a write outside a command sequence (Am29F010B
  data sheet, "Command Definitions"), and ascending stores never form
  one.  The count ran out and framing resumed.  Meanwhile the unit
  went to holdover (`Holdover started, not tracking GPS`) with its
  alarm, and locked again once messages were framed.
- `@@Bh` and `@@Ci`: the byte was `0x23`.  `0x231522` has no chip
  select, so the bus monitor ended the store with a bus error in
  `gpsm`, which no handler takes, and the watchdog restarted the unit
  7 s later: `Re-boot`, and `Exception: gpsm, vector C008, PC =
  0004C23A, SR = 0000, addr = 00231522` in the second log
  (restart.md).

The outcome is the line's, not the message's.  A 296th byte of `0x10`
would send the stores through RAM from `0x101522`, the cursor's own
low half, `gps_counts` and the framer's state first; that was not
seen.

A complete message is decoded at once, whatever the task is waiting
for (`gps_response_decode`, `0x50d3e`): its decoders unpack it into
the task's records.  So the firmware's view of the engine, its fix
mode (`@@Cg`) and position hold (`@@At`) among it, is what the engine
last sent, not what the firmware commanded.

<!-- address_tables.py gps_receive_state -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_receive_state` | `0x1015fc` | `0x101a0b` | `0x101392` | `0x101b81` | `0x101394` | `0x10170a` | `0x1016e7` | `0x101632` |
<!-- end address_tables.py -->

## The message table

Each image's GPS task holds one table of the messages it sends and
takes, `oncore_messages` (3633 `0x50f82`).  `oncore/README.md` gives
an entry's layout, `oncore/models.md` the tables' sizes, and
`oncore/IMAGE.txt` each table, from `smartclock-cli dump-oncore`.

An entry's timeout and match kind say how long the task waits for an
answer and what answers.  The messages, with each one's length, `@@`
to LF, and timeout, the same in each of the four images that has the
message:

| Message | Length | Timeout, s | Answered by | Images |
| ------- | ------ | ---------- | ----------- | ------ |
| `Aa`, `Ac` | 10, 11 | 10 | any `Aa`, `Ac` | all |
| `Ab` | 10 | 10 | an echo, fixed up (below) | all |
| `Ad`, `Ae` | 11 | 10 | an echo | all |
| `Af` | 15 | 10 | the height (below) | all |
| `Ag`, `Ah`, `Aj`, `An`, `Aq`, `Ar`, `At`, `Av`, `Aw`, `AB` | 8 | 10 | an echo | all |
| `Ai` | 9 | 20 | an echo | all |
| `Ak`, `Al`, `Ax`, `AC`, `AD` | 9 | 10 | an echo | all |
| `Am`, `Au` | 12 | 10 | an echo | all; `Au` 58503A only |
| `Ay`, `Az` | 11 | 10 | an echo | all |
| `Ao` | 0 | 10 | `@@Ap`, 25 bytes | all |
| `As` | 20 | 10 | the position (below) | all |
| `Ba` | 68 | 10 | any `Ba` | all |
| `Bb`, `Bc`, `Bd` | 92, 82, 23 | 10 | any of the same ID | all |
| `Bh` | 0 | 10 | `@@Ce`, 52 bytes | all |
| `Bj` | 8 | 10 | any `Bj` | all |
| `Bk` | 69 | 10 | any `Bk` | all |
| `Bn` | 59 | 10 | any `Bn` | all |
| `Ca` | 9 | 20 | any `Ca` | all |
| `Cf` | 7 | 10 | an echo | all |
| `Cg` | 8 | 20 | an echo; mode 2, any `Cg` | all |
| `Ci` | 0 | -- | nothing; not waited for | all |
| `Cj` | 294 | 10 | any `Cj` | all |
| `Ea` | 76 | 10 | any `Ea` | 58503A |
| `Ek`, `En` | 71, 69 | 10 | any of the same ID | 58503A |
| `Fa` | 9 | 20 | any `Fa` | 58503A |
| second `Ea`, entry `0x36` | 76 | 4 (3633: 5) | any `Ea` | 58503A |
| second `Ar`, entry `0x37` | 8 | 10 | an echo; see below | 58503A |

Tables, lengths, timeouts and kinds were read from the ROMs; 3633's
differ from 3704's only in the second `Ea`'s timeout and the filters'
addresses.

<!-- address_tables.py oncore_messages -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_messages` | `0x51178` | `0x58ae0` | `0x4fe8c` | -- | `0x4fece` | -- | `0x56732` | `0x575d8` |
<!-- end address_tables.py -->

## Answer matching

After sending a message the task waits for its answer
(`gps_task_wait`, 3704 `0x4cdda`, Z3805A `0x4c31a`).
`gps_response_match` (jump table `0x50e54`; 3633 `0x50c1a`, read
from the ROM) and the Z380x's `gps_response_match` judge each
complete message by the sent message's kind (`oncore_match_kind`).
The 58503A adds kinds 4 and 11, so the Z380x's 4 to 9 are its 5 to 10:

| 58503A | Z380x | Kind | Answered by |
| ------ | ----- | ---- | ----------- |
| 0 | 0 | any | nothing; the task goes on at once (`@@Ci`) |
| 1 | 1 | echo | the same ID, every byte after it the same, checksum included |
| 2 | 2 | GMT offset | an echo, but a negative offset under an hour, sign `0xff`, hours 0, minutes *m*, is compared as sign 0, hours 0, minutes -*m* (VPCommands p. 10) |
| 3 | 3 | height | the 4-byte height alone, in the response's GPS height for type 0 and its MSL height, 4 bytes on, for type 1 (p. 26) |
| 4 | -- | second `Ar` | an echo, taken as entry `0x37`'s |
| 5 | 4 | hold position | an echo; latitude and longitude alone when the type is the same, the height sent is -100000 to 1800000 cm and the response's is within 2 cm of it (p. 55) |
| 6 | 5 | fix mode | an echo; mode 2, the query, by any `@@Cg` (p. 119) |
| 7 | 6 | same | any message of the same ID, its bytes not compared |
| 8 | 7 | user datum | `@@Ap` |
| 9 | 8 | never | no message has it |
| 10 | 9 | corrections | `@@Ce` |
| 11 | -- | `Ea` | `@@Ea`, decoded as entry `0x32` |

A query (argument mode 1) of kinds 1 to 6 is answered by any message
of the same ID.  The verdict is 2, answered; 1, the answer but its
bytes differ; or 0, not the answer.  The task then:

- On 2, goes to the script's next step.
- On 1, sends again, unless the response is the one that differed
  last (its first 25 bytes kept), which is a REJECT and ends the
  request.
- On 0, keeps waiting.
- When uptime seconds since the send exceed the timeout, sends again;
  after 3 sends, TIMEOUT, ending the request.  The second `@@Ea` is the
  exception: after 3 sends the script passes it over (3704 `0x4ce02`;
  3633 `0x4cc82`, read from the ROM).

Kind 4 sets the response's index to `0x37` before comparing whatever
it is (`0x50e6c`).  So while it waits on the second `@@Ar`, any other
message, a continuous `@@Ba` say, is compared as its echo, differs in
length and makes the task send `@@Ar` again.

`@@Ao` (p. 46) is answered by `@@Ap` in every image, where the
reference gives `@@Ao` itself, 25 bytes.  With `@@Ao`'s table length
0, a 25-byte `@@Ao` overruns the framer (above), so these engines
presumably answer with `@@Ap`.  `@@Ap` has no decoder; only its ID,
length and checksum matter.

<!-- address_tables.py gps_response_match -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_response_match` | `0x50e16` | `0x5873a` | `0x4fb44` | `0x5466e` | `0x4fb86` | `0x5dc04` | `0x5638c` | `0x57280` |
<!-- end address_tables.py -->

## Decoding

Decoders unpack a message through a byte program rather than code, so
no instruction reads a field of the raw message directly.  In the
Z3816A, through `FUN_00054ec8`; the opcodes:

| Byte | Meaning |
| ---- | ------- |
| 1..127 | copy that many bytes |
| `0x00` | skip one destination byte |
| `0x80` | end |
| `0x81` | end of a repeat group |
| `0x82` | skip one source byte |
| `0x83` | skip one source byte, write zero |
| `0x84` | write a zero byte |
| `0x85` | write a sign-extension byte from the next source byte |
| other negative | start a repeat group of that count |

The Z3816A's `En` program, `oncore_raim_8_field_codes`:

    02 84 84 03 00 84 03 04 00 0a 00 f8 01 00 04 81 80

Against the layout in VPCommands pp. 141-142 (message byte 0 being
the first `@`), its fifth copy moves message bytes 16 to 25 -- hours,
minutes, seconds, pulse status, 1 PPS sync, Time RAIM solution status,
Time RAIM status, the two-byte one-sigma estimate, and the negative
sawtooth -- to record offsets 17 to 26.  Its `Bn` program,
`oncore_raim_field_codes`, differs only in its channel count.  The
sawtooth is at offset 26 of the decoded record.

The Z380x and 58503A programs put it one byte earlier, at record + 25
(`oncore_raim_fields`):

| Image | `Bn` | `En` |
| ----- | ---- | ---- |
| Z3805A | `02 00 03 00 85 03 04 00 0a 00 fa 01 00 04 81 80` | -- |
| 3704 | `02 00 03 00 84 03 04 00 0a 00 fa 01 00 04 81 f4 84 81 80` | `02 00 03 00 84 03 04 00 0a 00 f8 01 00 04 81 80` |

The 58503A writes zero for the top byte of the 1PPS rate where the
Z380x sign-extends it, and its `Bn` zero-fills channels 7 and 8, so
one record serves both messages.  The `Bn` programs are
`oncore_raim_field_codes`, the `En` `oncore_raim_8_field_codes`.

<!-- address_tables.py oncore_raim_field_codes oncore_raim_8_field_codes -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_raim_field_codes` | `0x525ef` | `0x5a1d3` | `0x50fa4` | -- | `0x50fe6` | -- | `0x57e25` | `0x58a6f` |
| `oncore_raim_8_field_codes` | `0x52602` | `0x5a1e7` | -- | -- | -- | -- | `0x57e39` | `0x58a83` |
<!-- end address_tables.py -->

**The extension messages.**  `@@Bk` and `@@Ek` (VPCommands pp. 95-98,
134-137) carry 62 and 64 bytes between ID and checksum: the DOPs, the
velocities, the ECEF position, a URA for each of six or eight channels,
the ten A⁻¹ matrix elements, then the receiver clock bias (signed, 0.1
m) and oscillator offset (unsigned, 0.1 m/s), the last four bytes.
Their decoders fill one record, `gps.extension`
(`oncore_extension_fields`), which `print_ext_msg` (console code 0x12)
prints, through the programs `oncore_extension_field_codes` (`Bk`)
and `oncore_extension_8_field_codes` (`Ek`):

| Image | `Bk` | `Ek` |
| ----- | ---- | ---- |
| Z3805A | `3e 80` | -- |
| 3704 | `26 84 84 0e 80` | `40 80` |

<!-- address_tables.py oncore_extension_field_codes oncore_extension_8_field_codes -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_extension_field_codes` | `0x525e8` | `0x5a1cc` | `0x50fa2` | -- | `0x50fe4` | -- | `0x57e1e` | `0x58a68` |
| `oncore_extension_8_field_codes` | `0x525ed` | `0x5a1d1` | -- | -- | -- | -- | `0x57e23` | `0x58a6d` |
<!-- end address_tables.py -->

The Z3805A copies all 62 bytes, and the 3704's `Ek` all 64.  The
3704's `Bk` copies 38 bytes, through the six URAs, writes two zeros
for URAs 7 and 8, copies 14 more, matrix elements 1 to 7, to where
`Ek` puts them, and ends: its last 10 bytes, matrix elements 8 to 10,
the clock bias and the oscillator offset, are never stored.  Only `Ek`
stores them.  Yet the 3704's `ext_msg_rate` (console code 0x11)
requests `@@Bk` (`GPS_REQUEST_POSITION_EXTENSION`, `0x27`, which has
no send filter, below), and its power-up script `0x53` polls both
(`oncore/58503a-3704.txt`).  Read from the ROM, not run.  The reading
that with a six-channel engine, which sends no `@@Ek`, those fields
stay as `gps` was cleared is inference.

**The DOP type.**  `@@Ba` and `@@Ea` carry the DOP at bytes 35 and 36
and its type at byte 37, bit 0 set for HDOP (VPCommands p. 72; a UT
Plus adds its antenna sense bits, TRM0003 p. 6.20).  Each Oncore
image's status program, `oncore_status_field_codes`, copies the DOP
to `oncore_status_fields` +0x20, skips +0x22 and copies the type to
+0x23: `04 00 1d 00 1b` in the 58503A 3704, the 58503B 1.01.04, the
Z3816A 4001 and the Z3817A 3752, `04 00 1d 00 1c` in the Z3801A 3543
and the Z3805A 3543B.  No
instruction writes +0x22 (`record_access.py`), which `gps_init`'s
clear of `gps` leaves zero.  Yet `gps_print_status`, the console's
`print_stat`, chooses its label by +0x22 in the 58503A 3704
(`0x49572`), the Z3801A (`0x49112`), the Z3805A 3543B (`0x49154`) and
the Z3817A (`0x4f4dc`), so these four print the DOP as PDOP whatever
its type.  The 58503B (`0x4f376`), the Z3816A (`0x4d050`) and the
Z3805A 1.01.03 (`0x4a3aa`) test bit 0 of +0x23, where the 1.01.03's
GSA commit writes the type (`0x53802`, `0x5381a`); the Z3815A 4010
keeps the test of +0x22 (`0x54590`), and its GSA commit writes the
type there (`0x5cfd8`, `0x5cff0`).  Read from the ROM, not run.

<!-- address_tables.py oncore_status_field_codes -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_status_field_codes` | `0x525cc` | `0x5a1b0` | `0x50f90` | -- | `0x50fd2` | -- | `0x57e02` | `0x58a4c` |
<!-- end address_tables.py -->

## Six or eight channels

Which engines each image can take, by the two message pairs the VP
Oncore reference gives in six- and eight-channel forms: position/status
`@@Ba` / `@@Ea` (pp. 70, 124) and Time RAIM `@@Bn` / `@@En` (pp. 102,
138).  A message counts as handled when the image holds a pointer to
its ID:

| Image | `Ba` | `Ea` | `Bn` | `En` |
| ----- | ---- | ---- | ---- | ---- |
| Z3801A 3543 | yes | no | yes | no |
| Z3805A 3543B | yes | no | yes | no |
| 58503A 3633 | yes | yes | yes | yes |
| 58503A 3704 | yes | yes | yes | yes |
| Z3816A 4001 | yes | yes | yes | yes |
| 58503B 1.01.04 | yes | yes | yes | yes |
| Z3817A 3752 | yes | yes | yes | yes |
| Z3815A 4010 | no | no | no | no |
| Z3805A 1.01.03 | no | no | no | no |

The 58503B's and the Z3817A's are from their message tables
(`oncore/models.md`); what each image does with them is in "Which
engines each image accepts".  The Z3815A 4010 and the Z3805A 1.01.03
take no Oncore at all: their engines are Furunos, spoken to in NMEA
and Furuno's `$PFEC` sentences ("In every image"), and the images hold
no Oncore message table and frame no `@@` message.  The Z3805A
1.01.03 names its engine a GT-80, a GT-77 or a GT-74 by the software
part number the engine reports
([`z3805a-1.01.03.md`](z3805a-1.01.03.md), "The GPS engine").

The Z380x send every message to any engine but `@@Bn`, which
`gps_message_supported` (Z3805A `0x4f8fc`) refuses before `@@Cj` has
come and after one without an `I` in its `OPTIONS LIST`
(`gps_parse_options`, `0x4f8b6`).

The 58503A decides at run time, from three bits of `gps.engine`
(`0x1013e2`, `gps_engine_bit`) and the channel count
`gps.channel_count` (`0x1013e0`):

- **Bit 5**, an `@@Ea` seen, is set only by the `@@Ea` decoders,
  `oncore_position_status_8_message` (`0x506e2`) and
  `oncore_eight_channels_seen` (`0x5098a`), and cleared only when `gps`
  is.  `gps_channel_count_update` (`0x509fe`) makes the count 8 with
  it and 6 without.
- **Bit 6**, the Time RAIM option, and **bit 7**, software 8.4, come
  from `@@Cj` in `gps_receiver_abilities_update` (`0x50a16`), step
  `0x4d` of the scripts: bit 6 when the line starting `OPTIONS LIST `
  contains an `I`, bit 7 when the `SOFTWARE VER #` value × 10 plus the
  `SOFTWARE REV #` value is 84.  Before a `@@Cj` it clears both.  The
  labels are matched from the table at `0x5262c`; a line without its
  label gives `strchr` and `atoi` a null pointer.
- `gps` is cleared at start (`main`) and by the master reset script
  `0x52` (`gps_script_lookup` calls `gps_init`).  The count is
  then 0, which refuses `Ba`, `Bn`, `Ea`, `Ek` and `En`, until step
  `0x4d` after `@@Cj` makes it 6.

`gps_request_build` (`0x50bc8`) sends nothing when an entry's send
filter, at `+0x38`, returns 0:

| Entry | Filter | Passes |
| ----- | ------ | ------ |
| `Ba` `0x1e` | `oncore_filter_channels` | count 6; count 8 at rate 0, its first argument |
| `Bn` `0x29` | `oncore_filter_traim` | bit 6, then as `Ba` |
| `Ca` `0x2a` | `oncore_filter_six_channels` | bit 5 clear |
| `Ea` `0x32`, `Ek` `0x33` | `oncore_filter_channels` | count 8 |
| `En` `0x34` | `oncore_filter_traim` | bit 6 and count 8 |
| `Fa` `0x35` | `oncore_filter_eight_channels` | bit 5 set |
| second `Ar` `0x37` | `oncore_filter_software_8_4` | bit 7 |

<!-- address_tables.py oncore_filter_channels oncore_filter_traim oncore_filter_six_channels oncore_filter_eight_channels oncore_filter_software_8_4 -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_filter_channels` | `0x50ad8` | `0x58316` | -- | -- | -- | -- | `0x55f68` | `0x56f28` |
| `oncore_filter_traim` | `0x50b48` | `0x58408` | -- | -- | -- | -- | `0x5605a` | `0x56f98` |
| `oncore_filter_six_channels` | `0x50ab8` | `0x582f6` | -- | -- | -- | -- | `0x55f48` | `0x56f08` |
| `oncore_filter_eight_channels` | `0x50ac8` | `0x58306` | -- | -- | -- | -- | `0x55f58` | `0x56f18` |
| `oncore_filter_software_8_4` | `0x50b6c` | `0x5843c` | -- | `0x527fc` | -- | `0x5c0a0` | `0x5608e` | `0x56fbc` |
<!-- end address_tables.py -->

`@@Bk` (`0x27`) has no filter, so goes to every engine:
`oncore_filter_channels` tests for it, but no entry gives it that
filter.  Neither has the second `@@Ea` (`0x36`).  So an eight-channel
engine is polled with `Ba` and `Bn` (rate 0) and given continuous
output only in `Ea` and `En`; `Bk` is polled whatever the count.  A
refused message is skipped and the script goes on.

**The second `@@Ea`** opens script `0x55`, the engine self-test:
`Ea`(`0x36`)/0(0), step `0x49`, `Ca`, `Fa`, `Cg`(1), step `0x49`,
`Ea`(`0x32`)/0(1).  With no filter it goes to every engine, at rate
0, a poll.  An `@@Ea` answers it (kind 11); the framer looks the ID up
as entry `0x32`, whose decoder sets bit 5, so the count becomes 8, and
entry `0x36`'s own decoder never runs.  After 3 unanswered sends the
script goes on, so a six-channel engine costs it about 3 × (timeout +
1) seconds.  The script then runs whichever self-test the count
passes and, with eight channels, turns `Ea` on.  It runs at every
power-up: `pllp_task` (`0x47716`), in the power-up stage, calls the
power-up self-test `selftest_print_failure` (`0x18764`), whose `GPS`
check, `selftest_gps_with_lamp` (`0x18ed6`), calls `gps_selftest_run`
(`0x4687e`).  A requested self-test runs it too (`gps_diag_sequence`,
`0x473c6`; the console's).  So an eight-channel engine is found at
power-up, and a six-channel one costs the boot the three unanswered
sends before the init script, and its `@@Bk`, can run.  That this script is how the firmware means to find an
eight-channel engine is inference.

**The second `@@Ar`**, argument 65 (`0x41`), follows `Ar`(1) in 3704's
scripts `0x52` and `0x53` and 3633's `0x53`; 3633's `0x52` sends
`Ar`(65) alone (read from the ROM).  It goes only to software 8.4.
VPCommands p. 53 defines 0, Best-4, and 1, N-in-View; what 65 does is
not known.  The Z380x send only `Ar`(1); the Z3816A and the 58503B
also send 65.  The engine of `crates/smartclock-gps` answers 65, on an
identity whose `SOFTWARE VER #` and `SOFTWARE REV #` are 8 and 4, by
echoing it and changing nothing, the fix algorithm held among the
rest: the echo is what the images need to finish the script, and that
a real 8.4 answers so is inferred.  On any other identity 65 is out
of range and answered with the algorithm held, as before.

3633 has the same selector at `0x50802`, the same two `bset` sites at
`0x5051c` and `0x5078e`, the same identity tests at `0x50834` and
`0x5088e`, and filters at `0x508dc`, `0x508bc`, `0x508cc` and
`0x5094c` (read from the ROM).  The three bench engines all report
options `IB`; the two Z380x engines report software 8.4 and the
58503A's 8.8.  None of this has been run with an engine other than
the one each unit came with.

## The cable delay

`@@Az` sets the 1PPS cable delay, `tttt`, a 32-bit count of ns, 0 to
999999 with no sign (p. 69; UT p. 6.82; M12+ pp. 102 and 103): it only ever
puts the pulse earlier.  The images hold the delay as a signed long,
but `:GPS:REFerence:ADELay`'s range is 0 to 999999 ns too
(`097-59551-02`, p. 5-17).  The engine of `crates/smartclock-gps`
takes no delay past that range, a negative one included, and answers
with the delay it holds, as it does any setting out of range; that a
real Oncore refuses one so is inferred from the range.  The Z380x send
the `:GPS:ADELay` setting as given.  The 58503A adds `pps_cable_delay_offset` (`0x10201c`) in
`oncore_cable_delay_encode` (3633 `0x4fd64`, the same
code, read from the ROM), with no clamp.

- The offset is `:GPS:REFerence:BIAS`, 0 to 999 ns: the descriptor at
  `0x33c8e` holds its value there, and its done hook,
  `calibration_block_save_reported` (`0x30c0a`), writes it to the
  EEPROM calibration block (`save_calibration_block`,
  `0x30b24`).  3633 has a pointer to the same address at `0x3395a`
  (read from the ROM).  The Z3805A has no such command
  (`58503a-3704.md`, "The SCPI trees").
- `calibration_block_read` (`0x30ba8`) loads it from the block's word
  at `0x40008a`, unsigned, so 0 to 65534; `0xffff` or a bad checksum
  gives 0.
- The decoder, `oncore_cable_delay_decode` (`0x5003e`), keeps the
  engine's value in `gps.pps_cable_delay_given` and, less the offset,
  in `gps.pps_cable_delay`, which the status screen shows as
  `ANT DLY`.  The instrument state print, `gps_print_instrument_state`,
  shows the engine's value as `CABLE DLY` (`0x492a4`).
- `@@Az` is an echo: the engine must return `tttt` exactly.  Start-up
  sends it from `gps_init_sequence` (`0x46a00`), which on any failure
  logs `ant delay ack failure` and sends it again, without end.  So a
  setting and offset whose sum is past 999999 ns, which nothing
  clamps, would hold start-up there with an engine that refuses it.

<!-- address_tables.py oncore_cable_delay_encode -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_cable_delay_encode` | `0x4feec` | `0x56e80` | -- | `0x51adc` | -- | `0x5b5ce` | `0x54b24` | `0x56034` |
<!-- end address_tables.py -->

## Time RAIM

`@@Bn` (pp. 102-106) and `@@En` (pp. 138-142) carry Time RAIM's
settings and status.  The decoders, `oncore_traim_message` and
`oncore_traim_8_message` (3633 `0x50728`, `0x5074a`, read from the
ROM), fill `gps.raim` and set
`gps_raim_fresh`.  By message byte, `@` being 0:

| Byte | Field | Used by |
| ---- | ----- | ------- |
| 4 | output rate | the status monitor (below) |
| 5 | Time RAIM on | `raim_monitor`: must be 1 |
| 6-7 | alarm limit, 100 ns | display |
| 8 | 1PPS control mode | display |
| 9-18 | 1PPS rate, time of next pulse | nothing |
| 19, 20 | pulse status, pulse sync | display |
| 21 | solution status: 0 OK, 1 ALARM, 2 UNKNOWN | `raim_monitor` |
| 22 | Time RAIM status: 2, neither detection nor isolation | `raim_monitor` |
| 23-24 | one-sigma estimate, ns | display |
| 25 | negative sawtooth, ns | display ("Where the sawtooth is read") |
| 26 on | per channel: satellite, time estimate | display |

`raim_monitor` (3633 `0x4b5e0` read from the ROM) is the same in
the 3704, the 3633, the Z3805A and the Z3801A:

- Inactive unless Time RAIM is on (1), a `Bn` or `En` has been
  received (`gps.raim_received`, which the status monitor sets), the
  Time RAIM status is not 2 and the solution status not 2.
- From inactive, OK on an OK solution, else alarm detected.  From OK,
  alarm detected on solution 1.  Alarm detected becomes an alarm
  after 4 s not OK.  An OK solution clears either.
- An alarm makes the GPS reference invalid, state
  `GPS_SYNC_RAIM_ERROR`, "Invalid: Time RAIM error", when the unit
  holds position or surveys; the loop then enters holdover, logged as
  the RAIM alarm (`pll_stages_gps_holdover_event`).  In the 58503A
  (`gps_receiver_status_update`, `0x4b8a2`) it goes there
  directly, not through questionable.

What the firmware sends: `raim_request_arguments` (`0x4cfbc`), step
`0x4a`, gives rate 1, Time RAIM on or off from
`nv_settings.raim_state` and the alarm limit from
`nv_settings.raim_threshold`, each the in-hold setting `[0]` or the
other `[1]`, and 1PPS mode 1; `gps_request_build` adds 1PPS rate and
time `0 0 1 0 0 0 0 0 0 0`.  The 58503A's init scripts also poll
`Bn`/0(0, 0, 10, 1).  1PPS mode is always 1, on all the time, so the
engine's pulse gating is never used, and no code outside the display
and `raim_monitor` reads the record.  For an engine, only the rate
and on bytes, the two statuses and the steady arrival of `Bn` or `En`
change the firmware's behavior.

**Time RAIM at power-up.**  The 58503A 3704, 58503B 1.01.04, Z3816A
4001 and Z3817A 3752 each send `@@Bn` in both of their set-up scripts,
the one that begins with `@@Cf` and the one without, with literal
arguments, `Bn/0(0, 0, 10, 1)`: output rate 0 (polled, once), Time
RAIM algorithm 0 (off), alarm limit 10 (units of 100 ns, so 1 us) and
1PPS control mode 1 ("1PPS on all the time"; VPCommands p. 104),
shortly before the closing `@@Cg`.  The Z3801A 3543 and Z3805A 3543B
send it in the script with `@@Cf` (`0x47`), with arguments computed at run time (`Bn/2`), but not
in the one without (`0x48`), which "Which engines each image
accepts" gives as their power-up script.  There `@@Bn` first goes out
in the survey and position-hold scripts (`0x4f`, `0x51` to `0x55`).
So until one of those runs, these two images leave the engine on whatever Time
RAIM set-up it remembered or defaulted to.  Not established: whether
the two images read or act on a `@@Bn` in that interval, and what a
real engine's Time RAIM state is at power-up; neither has been
measured.  This is documented, not acted on: no engine or tool
behavior depends on it.  `smartclock-cli dump-oncore IMAGE` lists the
scripts (`oncore/IMAGE.txt`).

The SCPI Time RAIM commands (`:DIAG:GPS:POS:HOLD:RAIM:STATe` and
`THReshold`) ask `gps_message_supported` too: before `@@Cj` they fail
with an execution error, or for a query data stale; without the
option, with -241, hardware missing.  The 58503A's ask of their
descriptors' request, `GPS_SCRIPT_TRAIM` (`0x62`), not `@@Bn`
(`0x2a7aa`, `0x2a884`), which its `gps_message_supported` (`0x50b7c`)
knows nothing of, so that they always fail as before `@@Cj`.

<!-- address_tables.py oncore_traim_message oncore_traim_8_message raim_monitor -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_traim_message` | `0x50924` | `0x57f5e` | `0x4f81a` | -- | `0x4f85c` | -- | `0x55bb0` | `0x56c04` |
| `oncore_traim_8_message` | `0x50946` | `0x57fee` | -- | -- | -- | -- | `0x55c40` | `0x56c76` |
| `raim_monitor` | `0x4b734` | `0x51ae2` | `0x4afdc` | `0x4ca30` | `0x4b01e` | `0x56b64` | `0x4f7a6` | `0x517d0` |
<!-- end address_tables.py -->

## The monitors

Both run on each pass of the GPS task (`command_monitor`, 3704
`0x4bce6`); while either has failed, the receiver's health is failed.

**The status monitor** (3704 `0x4be5c` to `0x4c02a`) watches while
script step `0x4e` has enabled it and the last `Ba` or `Ea` sent asked
a nonzero rate (`gps.status_rate`); in the Z380x also only in
position-fix mode.  Each `Ba` or `Ea` decoded is fresh.  With *r* the
rate:

| | 58503A | Z380x |
| - | ------ | ----- |
| stale after, s | 3*r* | -- |
| missing after, s | 36*r* | 15*r* |
| new `Ba` times without a `Bn` or `En`, while the last `Bn`'s rate is nonzero | 20 | 7 |
| `Ba`s with the same time | 46 | 45 |

The 58503A's figures were read from the C and checked against both
ROMs' compares.  On any of the last three it posts script `0x56`
(Z380x `0x4b`), outputs on, and watches again; a second miss in a row
fails the monitor, and the reference becomes "Invalid: GPS rcvr
failed".  So the engine's `Ba` or `Ea` time must advance, and with
Time RAIM output on, `Bn` or `En` must keep coming.

**The command monitor** (3704 `0x4bd16` to `0x4be4a`), after a
command times out or is rejected, fails and every 20 s posts the
next query of `command_monitor_queries` (3704 list `0x523d0`: `Cj`,
step `0x4d`, then the queries of `Aa` to `Cg`) until one is answered.

## Channel mode and signal strength

`@@Ba` and `@@Ea` give each channel a satellite ID, a tracking mode, a
signal strength and a status byte (VPCommands p. 72, p. 126), kept as
`gps.status.channels` (`oncore_channel_status`).  The modes:

| Mode | VPCommands |
| ---- | ---------- |
| 0 | Code Search |
| 1 | Code Acquire |
| 2 | AGC Set |
| 3 | Freq Acquire |
| 4 | Bit Sync Detect |
| 5 | Message Sync Detect |
| 6 | Satellite Time Available |
| 7 | Ephemeris Acquire |
| 8 | Avail for Position |

`channels_reset` sets every mode to 0: in the Z380x when a `@@Ba`
comes outside position-fix mode, in the 58503A from `command_monitor` while the fix
mode is idle, `@@Ba` is not fresh or the 1PPS check is off.

**Position.**  A channel counts only at mode 8.
`channel_position_satellite` gives a channel's satellite when its
mode is 8, its ID a valid GPS or pseudolite ID, and `@@Ba` received: in the 58503A,
fresh (`GPS_STATUS_FRESH`, not stale); in the Z380x,
`gps.status_received` set, which the status monitor clears only when
it fails.  Else 0.  VPCommands p. 70 lets a satellite be used for
position in modes 5 to 8 once its ephemeris is in; the firmware takes 8
alone.  Its users:

- `satellites_in_use`: the used sets and counts, so
  `:GPS:SATellite:TRACking?` and `:COUNt?` (`common/scpi_source_gpsystem.c`), the screen's
  tracked list, the first-satellite event (`pll_stages.c`) and the
  58503A front panel's `N TRACKED` (`front_panel_satellites`,
  `0x528be`).
- `satellite_used_for_position`: the `@@Ce` corrections' mean
  (`oncore_corrections_message`) and the
  `*` by a used satellite on the Time RAIM page
  (`gps_print_time_raim`).
- Reference qualification: at least one channel at mode 8, in
  position-fix mode, or the GPS reference is not tracking
  (`gps_receiver_status_update`).

**The status screen.**  `satellite_sets_build` (3704 `0x498a2`) puts
each tracked satellite in a band by its channel's mode,
`screen_band_add` (3704 `0x4991e` to `0x4994a`, Z3805A `0x494f0` to
`0x4951a`, Z3801A `0x494ae` to `0x494d8`), in each image's
`screen.c`; the mode is compared signed, as an `int8_t`.  The bands
are kept only for satellites tracked and not used for position, and
`satellite_status` (`common/screen.c`) marks those cells by them, in
`format_satellite_cell` (3704 `0x49eb8`):

| Mode | Cell |
| ---- | ---- |
| 0, or negative (128 to 255) | no band: elevation and azimuth, as for a used one |
| 1 to 4 | `Acq   ` |
| 5, 6 | `Acq . ` |
| 7, 8 | `Acq ..` |

A mode of 9 to 127 would show `Acq ..`.  A used satellite, at mode 8,
shows its elevation and azimuth.

**The 58503A's tracking log.**  With `:DIAGnostic:GPSystem:TRACking:LOG`
on, the 58503A logs each track lost or resumed to the event log
(`gps_log_track_change`, `0x4dc5c`) as `Track lost    [SY] %08X %08X`
and the like, the bracket the reference state left, the two longs
packed channel words, from `gps_receiver_status_update`
(`0x4bb5c` to `0x4bc16`).  The Z380x have no such log.  Three fields
of `gps`, all in `gps_receiver.c`:

- `gps.track_words[3]` (`gps + 0x596`, `0x1013e6`), packed by
  `gps_track_words_pack` (`0x4da70`) at each update that leaves the
  reference valid, assessing or clearing.  10 bits a channel from the
  top of `[0]`, run on across the longs, 80 bits for eight channels:
  - 5 bits of satellite, 32 packed as 10 (below);
  - 3 bits of mode: 0 stays 0, 1 and 2 become 1, 3 to 8 become 2 to 7;
  - 2 bits of signal strength (below).
- `gps.channel_word` (`gps + 0x5a2`), packed by
  `gps_channel_word_pack` (`0x4db52`) when a track is lost: per
  channel from the top, 2 bits of mode (`gps_receiver_mode_bits`: 0
  is 0, 1 to 4 is 1, 5 is 2, 6 to 8 is 3), then 2 of strength.
- `gps.channel_word_lowest` (`gps + 0x5a6`, 16 bits): each channel's
  lowest 2-bit mode since the loss, 2 bits a channel from the top, set
  to `0xffff` at the loss and lowered at each update while the track is
  out (`gps_channel_word_lowest`, `0x4dbe8`).

`Track lost` logs `track_words[0]` and `[1]`, as the last good update
packed them: channels 1 to 6 and the top 4 bits of channel 7's
satellite.  `Track resumed` ORs `channel_word_lowest` into the low half
of `track_words[2]`, just packed, so channels 7 and 8 now (less those
4 bits) over the lowest modes, and logs it with `channel_word`, the
channels at the loss.  Nothing else reads the three fields: a scan of
the ROM for their displacements from `gps` and their absolute
addresses finds only these routines and `0x4bbb2` to `0x4bc0a`, with
the usual caveat for a stepped pointer.  So they reach no SCPI query,
console word or screen but through the event log, where
`:DIAGnostic:LOG:READ?` prints them in hex.

**PRN 32 in 5 bits.**  Five bits hold 0 to 31, and 0 is an empty
channel, so the packer stores PRN 32 as another PRN.  The later images
carry the same tracking log and packer with a different alias:

| Image | Packer's alias load | PRN 32 stored as |
| --- | --- | --- |
| 58503A 3704 | `0x4da9c` | 10 |
| Z3815A 4010 | `0x59204` | 12 |
| 58503B 1.01.04 | `0x53fba` | 12 |
| Z3816A 4001 | `0x51c7c` | 12 |

The 3704's is from its hand-written C; the Z3815A's from its decompiled
packer.  The 58503B's and Z3816A's are from the ROMs alone: each has a
`cmpi.b #32` then `moveq #12` inside code with the same strength cuts
(30, 60, 120), the same mode squeeze and the same word breaks at
channels 4 and 7.  The Z3805A and Z3801A have no tracking log (no
`Track lost` text) and no alias.

Why 10, then 12, is inference from the constellation's history: each
alias is a PRN no satellite broadcast when the code was written.  The
images say "Copyright Hewlett-Packard Co. 1993".  SVN 32 broadcast
PRN 32 from its launch in November 1992 until 1993-01-28, when it was
changed to 01, and no satellite broadcast PRN 10 until SVN 40 in July
1996 ([R. Langley's constellation list, 1995-08-04](https://abnormal.com/~thogard/gps/toadd/gps-sat-stats)).
The later images moved the alias to 12 once PRN 10 was in use.
Today each alias collides: PRN 10 and 32 in the 3704, PRN 12 and 32 in
the others, so a decoder cannot tell them apart.

**Signal strength.**  VPCommands gives it as 0 to 255, "number
proportional to SNR", with no scale (p. 72, and p. 126 for `@@Ea`); it
is meaningless at mode 0 (p. 70).  The firmware prints it raw, without
units: the screen's `SS` column for used satellites (`format_level`,
`common/screen.c`; 3704 `0x49e86`), the console's `CHN SVID MODE SS
STATUS` table (`gps_print_status`)
and `abr_stat`'s `gs:` line (`gps_debug_status`, 3704 `0x49636`).  The only arithmetic
is the 58503A's 2-bit bucket for the tracking log,
`gps_receiver_strength_bits` (inline in each packer): 0 up to 30, 1 up
to 60, 2 up to 120, else 3, each cut point double the last.  The C
calls the cut points `WEAK`, `FAIR` and `GOOD`; the names are ours, not
HP's.

<!-- address_tables.py channels_reset channel_position_satellite satellites_in_use satellite_used_for_position gps_receiver_status_update gps_print_status -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `channels_reset` | `0x501fc` | `0x5749c` | `0x4f14a` | `0x51fa0` | `0x4f18c` | `0x5b8e8` | `0x55140` | `0x563fa` |
| `channel_position_satellite` | `0x50182` | `0x57422` | `0x4f0d6` | `0x51f26` | `0x4f118` | `0x5b86e` | `0x550c6` | `0x56380` |
| `satellites_in_use` | `0x50302` | `0x575a8` | `0x4f24c` | `0x520ac` | `0x4f28e` | `0x5b9ee` | `0x5524c` | `0x56500` |
| `satellite_used_for_position` | `0x501ce` | `0x5746e` | `0x4f120` | `0x51f72` | `0x4f162` | `0x5b8ba` | `0x55112` | `0x563cc` |
| `gps_receiver_status_update` | `0x4b8a2` | `0x51c7a` | `0x4b126` | `0x4cbbc` | `0x4b168` | `0x56cd4` | `0x4f93e` | `0x51946` |
| `gps_print_status` | `0x49472` | `0x4f276` | `0x49012` | `0x4a2b2` | `0x49054` | `0x54498` | `0x4cf50` | `0x4f3dc` |
<!-- end address_tables.py -->

### The scale against C/N0

For a healthy VP engine of either model, the B4121 in the 58503A or
the B1121 in the Z3805A:

    C/N0 ≈ 20·log10(SS) + 3 dB-Hz, ±2 dB

The reasoning is inference:

1. SS is the engine's own SNR estimate, taken after its front end.  A
   deaf front end lowers SS for the same sky but does not change what
   an SS value means.
2. The engine drops a channel at a fixed SS, a constant of its
   tracking loop.
3. Motorola's tracking threshold is −143 dBm (Synergy, VP Oncore
   Engineering Notes Archive, SSLLC, 14 JUL 02, §3,
   <https://synergy-gps.com/wp-content/uploads/2018/11/vponcoreengnotesarchive.pdf>),
   about 29 ± 1 dB-Hz against −174 dBm/Hz with an assumed noise figure
   of 1.5 to 2.5 dB.
4. Both bench units stop tracking near SS 20 (58503A 12 to 22, Z3805A
   18 to 20), so K ≈ 29 − 26 ≈ 3.
5. The full scale agrees: SS 255 is about 51 dB-Hz, about the
   strongest signal a good antenna gives.

The two models share the scale: paired, the slope is 1.05 in log-log,
and both stop at about the same SS; a different scale would put the
Z3805A's cutoff near SS 6.  The successor UT Plus Oncore's note (§5,
Testing, <https://synergy-gps.com/wp-content/uploads/2018/11/ut-engg-notes.pdf>)
calls the Position/Status/Data message's signal strength "C/No" and
takes a 2 dB difference between receivers as significant.  Trimble's
AMU has the same form, C/N0 ≈ 20·log10(AMU) + 23.5 to 27
(<https://www.febo.com/pipermail/time-nuts/2010-February/044972.html>).

So a healthy unit on a good antenna reads SS about 20 at its tracking
cutoff and 100 to 200 overhead, about 43 to 49 dB-Hz, and the
firmware's cut points, SS 30, 60 and 120, are about 32.5, 38.6 and
44.6 dB-Hz: 6 dB a doubling.

**The measurement**, the 2026-10-03 run on the bench, not a tool's
output.  The 58503A and a u-blox NEO-M8T shared one antenna through a
splitter for 24 h
([`bench-sky-2026-10-03.html`](https://charlieh0tel.github.io/smartclock/bench-sky-2026-10-03.html)),
with C/N0 in dB-Hz as the NEO-M8T reports it.  A quantile match, not a
paired fit: the u-blox's per-satellite data was lost, so its per-band
counts and the 58503A's tracked shares give the C/N0 distribution of
the satellites the 58503A tracked, and its logged SS was matched to it
quantile by quantile at the band edges, 30 to 45 dB-Hz, taking SS to
rise monotonically with C/N0.

- The exponent: SS is proportional to amplitude.  Fitted free, n =
  2.09 (amplitude 2, power 1; 1.9 to 2.3 realistic); the Z3805A,
  fitted the same way, 1.98.  A power model (RMS 2.7 dB, residuals
  trending) and one linear in dB (residuals curved) were rejected.
- The bench 58503A: K = 3.5, ±0.5 dB systematic and about ±1 dB per
  satellite-minute, within error of healthy.  It peaked at SS 148 of
  255, so no clipping.
- The bench Z3805A, against the 58503A on the same antenna, same
  minute and satellite, 4105 pairs: about 11 dB (10.5 to 10.9) lower
  despite its 20 dB LNA, K = 14.4, about 11 dB short of healthy.  That
  unit has lost sensitivity.
- The NEO-M8T's own C/N0 calibration and integer rounding add ±1 to
  2 dB to any comparison against it.

## Which engines each image accepts

Which GPS engine each image can run with, read from the images.
"Inferred" marks what follows from the code but has not been run with
that engine; "Not known" below lists what is open.  The flag bits are
of `0x1017e8` in the 58503B and `0x1014c4` in the Z3816A, and the
second byte's of the byte after (`0x1017e9`, `0x1014c5`); scripts,
filters and table entries are in `oncore/IMAGE.txt`.

| Image | Family | Accepts | Tells them apart by | Version gates | Channels | Time RAIM from | A feeder must answer |
| ----- | ------ | ------- | ------------------- | ------------- | -------- | -------------- | -------------------- |
| Z3801A 3543 | Oncore | VP, six-channel | nothing: no model check | none | 6: `Ba`, `Bn` | `I` in `OPTIONS LIST` | init script `0x48`, `Cg` and `Ak` among it, and the queries and polls ("Emulating the engine") |
| Z3805A 3543B | Oncore | VP, six-channel | nothing: no model check; of `@@Cj` reads only the `OPTIONS LIST` `I` (`gps_parse_options`, `0x4f8b6`) | none | 6: `Ba`, `Bn` | `I` in `OPTIONS LIST` | as the Z3801A |
| 58503A 3633 | Oncore | VP, six- or eight-channel | nothing: no model check | software 8.4: the second `Ar`(65) | 6, or 8 once an `@@Ea` is seen | `I` in `OPTIONS LIST` | init script `0x53`, `Cg` unfiltered; `Ar`(65) at 8.4 |
| 58503A 3704 | Oncore | VP, six- or eight-channel | nothing: of `@@Cj` reads `OPTIONS LIST` and the version (`gps_receiver_abilities_update`, `0x50a16`) | software 8.4: the second `Ar`(65) | 6, or 8 once an `@@Ea` is seen | `I` in `OPTIONS LIST` | as the 3633 |
| 58503B 1.01.04 | Oncore | VP or UT Plus | the 12th character of the `MODEL #` line: `B` a VP, `R` a UT Plus (`oncore_receiver_id_message`) | VP: 8.4, second `Ar`(65); 10.0, bit 0.  UT Plus: 3.0, `Am` and `Gj` | VP: 6 or 8; UT Plus: 8 | VP: `I` in `OPTIONS LIST`; UT Plus: always | VP: as the 58503A; UT Plus: "The UT Plus" |
| Z3816A 4001 | Oncore | VP or UT Plus | as the 58503B | as the 58503B | as the 58503B | as the 58503B | as the 58503B |
| Z3815A 4010 | Furuno | GT-74, its own protocol: NMEA framing with Furuno's `$PFEC` sentences | no Oncore code; its identification template reads `MODEL # FURUNO GT-74` (`0x5eae5`) | -- | -- | its engine's sentences ("In every image") | its sentences ("In every image") |
| Z3805A 1.01.03 | Furuno | GT-74, GT-77 or GT-80, on the Z3815A's protocol | the software part number of its `tst` answer: 4850266 a GT-80, 4850207 a GT-77, any other a GT-74 (`0x53c12`; `z3805a-1.01.03.md`, "The GPS engine") | -- | 6, 8 or 12 by the model (`gps_channel_count_from_model`, `0x5279a`) | its engine's sentences | its sentences, the Z3815A's with `acc`, `set,X` and `int,acc` |
| Z3817A 3752 | Oncore | an engine sending eight-channel `@@Ea` | nothing that works: `0x56e74` compares `gps+0x49d` with `R`, which can never match (below) | none | 8: `Ea` | not read | nothing: it sends nothing; it needs only an unsolicited `@@Ea` stream |

**The Z380x and 58503A take a VP alone.**  They have no model check:
of `@@Cj` the Z380x read only the `I` of `OPTIONS LIST`
(`gps_parse_options`, Z3805A `0x4f8b6`), and the 58503A that and the
version, which brings the second `Ar`(65) at exactly 8.4
(`gps_receiver_abilities_update`, 3704 `0x50a16`; "Six or eight
channels").  Their init scripts send `@@Cg`(0) before `@@Cj` and then
`@@Ak`; neither is in the UT Plus's commands
(`third_party/motorola/ut-engg-notes.pdf` p. 11), and `@@Cg` is a VP's
alone (VPCommands p. 118).  In the 58503A `Cg` and the rest of the VP
set-up have no send filter.  So a UT Plus in their place would fail
start-up at `@@Cg`, the first message it does not answer, three
unanswered sends failing a request ("Emulating the engine"):
inferred.  The Z380x need `@@Ba` and `@@Bn` too, which the UT Plus
lacks (ut-engg-notes.pdf p. 11).

**The 58503B and the Z3816A take either.**  Their `@@Cj` decoder,
`oncore_receiver_id_message`, reads the version as
`SOFTWARE VER #` × 10 + `SOFTWARE REV #`, and then the model line,
which it requires to be at least 12 characters and to start
`MODEL #    ` (`strncmp`, Z3816A `0x55d68`).  Its 12th character, the
model number's first, chooses the path:

| Character | Path | Sets |
| --------- | ---- | ---- |
| `B`, a VP (the bench engines' `B4121P1115` and `B1121P1114`, "The engines on the bench") | `gps_engine_vp_set` | bit 1, a VP; bit 6; the UTC offset known; bit 0 at 10.0 or later; bit 5 with an `I` in `OPTIONS LIST`; the second byte's bit 7 at 8.4 |
| `R`, a UT Plus (`R5122U115x`, ut-engg-notes.pdf p. 3) | `gps_engine_ut_plus_set` | bit 2, a UT Plus; bit 7, eight channels; bits 0 and 5, Time RAIM, whatever the options; the UTC offset not known until `@@Bo`; bit 6 and the second byte's bit 6 at 3.0 or later |
| anything else | `gps_engine_unknown_set` | clears bits 1 and 2, and so neither path's messages go |

<!-- address_tables.py oncore_receiver_id_message gps_engine_vp_set gps_engine_ut_plus_set gps_engine_unknown_set -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_receiver_id_message` | `0x50968` | `0x58098` | `0x4f83c` | -- | `0x4f87e` | -- | `0x55cea` | `0x56cf6` |
| `gps_engine_vp_set` | -- | `0x56f80` | -- | `0x51be2` | -- | -- | `0x54c24` | -- |
| `gps_engine_ut_plus_set` | -- | `0x56f46` | -- | `0x51ba2` | -- | -- | `0x54bea` | -- |
| `gps_engine_unknown_set` | -- | `0x56fb0` | -- | `0x51c12` | -- | -- | `0x54c54` | -- |
<!-- end address_tables.py -->

Nothing else of the identity is checked: not the part number's
prefix (`R5122`, `B4121`), its `U11xx` suffix, the software date or
the hardware line.

**The Z3817A takes an `@@Ea` stream.**  It is an eight-channel VP
image: its table has `@@Ea`, `@@Ek`, `@@En` and `@@Fa`, and of the UT
Plus's own messages only `@@Sz` (entry `0x36`), no `@@Bo` or `@@Gj`.
The compare at `0x56e74` of `gps+0x49d` with `R` chooses which bits
of `gps+0x5aa` to set, but the `@@Cj` field table at
`0x58aae` puts the start of the model line, its label included, at
`gps+0x49d`, so the byte there is `M` and never matches: a wrong
offset, inferred.  The image never sends to its engine:
`gps_request_admitted` (`0x52abc`) admits a request from senders 1 to
3 only when its code is one of the nine steps in its list at
`0x53e84`, and none of those sends a message.  So it needs only an
unsolicited `@@Ea` stream, which on the bench on 2026-11-11, fed at
5 V TTL, was enough.

### The UT Plus

What the 58503B and the Z3816A do with a UT Plus, after `@@Cj` has
chosen its path.  Addresses are the Z3816A's, with the 58503B's after
a slash where given.

A shipped 58503B reports its engine as model R5122U1152, software
98-P36848P, version 2, revision 2, of 1998: a UT Plus Oncore, eight
channels (`third_party/motorola/ut-engg-notes.pdf` p. 2), of the
straight-OSX R5122U115x models (p. 3).  Synergy's replacement chart
lists the 58503B against both the eight-channel VP and the UT Plus:
"Original HP 58503B units were delivered with 8 channel Motorola VP
Oncore receivers.  Later units used an 8 channel UT+ Oncore"
(`SSR-VP-UT-and-GT-Drop-In-ReplacementsTN484-D-031925.pdf` p. 6).

The UT Plus supports 29 binary commands, and only those (p. 11):
`Ab`, `Aw`, `Ac`, `Aa`, `Ad`, `Ae`, `Af`, `Ag`, `Ea`, `Bb`, `Bj`, `Aq`,
`Ap`, `Ao`, `Cb`, `Be`, `Sz`, `Cj`, `Fa`, `Cf`, `Bo`, `Az`, `Ay`, `AP`,
`As`, `At`, `En`, `Am`, `Gj`.  So no six-channel message, no `@@Ek`, no
`@@Cg`: "The VP was the ONLY Oncore ever supplied with a Position
Fix/Idle command", and a GT or UT starts again after `@@Cf` or its
self-test without one (VPCommands.pdf p. 118).  `@@Bo` (UTC offset
status), `@@Sz` and `@@Gj` are not in VPCommands.pdf.  Motorola's
Oncore User's Guide, TRM0003 revision 3.2, June 1998
(`third_party/motorola/oncore-ut-users-guide/`), gives `@@Bo`
(`ch6.pdf` pp. 6.80-6.81) and `@@Sz` (p. 6.38); `@@Gj` is in neither.

**Its `@@Cj`.**  A shipped 58503B's GPS ID reply, as
`:DIAGnostic:IDENtification:GPSystem?` gives it, reads, line by line:

    COPYRIGHT 1991-1997 MOTOROLA INC.
    SFTW P/N #     98-P36848P
    SOFTWARE VER # 2
    SOFTWARE REV # 2
    SOFTWARE DATE  APR 24 1998
    MODEL #    R5122U1152
    HWDR P/N # ...
    SERIAL #   ...
    MANUFACTUR DATE ...
    (26 blanks)

Each line after the copyright is 26 characters, left-justified and
padded with spaces, in TRM0003's 294-byte grid (`ch6.pdf` pp.
6.40-6.41).  The hardware line's label is `HWDR P/N #`, where TRM0003
has `HDWR`, and the options line is blank: no `OPTIONS LIST` label and
no value.  The hardware part number, serial number and manufacture
date are the unit's own and are not given here; the emulator's are
those of the shared engine's `UT_PLUS_2_2`, a unit's published in an
`ntpd` clock log.

**Telling them apart.**  The 58503B 1.01.04's `@@Cj` decoder
(`0x58098`) finds each line's value by its label (the table at
`0x5a21e`), then reads the model's: when it starts `MODEL #    `
(`0x5a353`), its next character, the model number's first, chooses
the engine's path; and the version × 10 plus the revision (`atoi` of
`SOFTWARE VER #` and `SOFTWARE REV #`) its abilities.  Bits of
`0x1017e8` and `0x1017e9`:

| Model | Path | Sets | By software |
| ----- | ---- | ---- | ----------- |
| `B...`, a VP | `gps_engine_vp_set` | `0x1017e8` bit 1; bit 6; `0x1017b6` = 1 | bit 0 at 10.0 or later; bit 5 with an `I` in `OPTIONS LIST`; `0x1017e9` bit 7 at 8.4 |
| `R...`, a UT Plus | `gps_engine_ut_plus_set` | `0x1017e8` bit 2; bit 7, so 8 channels (`0x58294`, `0x1017e6`); bits 0 and 5; `0x1017b6` = 0 | `0x1017e8` bit 6 and `0x1017e9` bit 6 at 3.0 or later |
| anything else | `gps_engine_unknown_set` | neither, both cleared | -- |

The send filters (`docs/firmware/oncore/58503b-1.01.04.txt`) then pass:

| Filter | Passes | Messages |
| ------ | ------ | -------- |
| `oncore_filter_vp` | a VP | `Ah`, `Ai`, `Aj`, `Ak`, `Al`, `An`, `Ar`, `Au`, `Av`, `Ax`, `AB`, `AC`, `AD`, `Bc`, `Bd`, `Bh`, `Bk`, `Ce`, `Cg`, `Ci`, `Ta` |
| `oncore_filter_utc_offset` | not a VP | `Bo` |
| `oncore_filter_channels` | `Ba` (`0x1e`): a VP, at 6 channels, or 8 at rate 0; `Ea` (`0x33`), `En`: 8 channels; `Ek`: a VP at 8 | `Ba`, `Ea`, `Ek` |
| `oncore_filter_traim` | bit 5, then `oncore_filter_channels` | `Bn`, `En` |
| `oncore_filter_ignored_satellites` | bit 6: a VP, or a UT Plus of 3.0 on | `Am` |
| `oncore_filter_leap_status` | `0x1017e9` bit 6: a UT Plus of 3.0 on | `Gj` |
| `oncore_filter_software_8_4` | `0x1017e9` bit 7: a VP of 8.4 | the second `Ar` (`0x3e`) |
| `oncore_filter_six_channels`, `oncore_filter_eight_channels` | bit 7 clear, set | `Ca` (`0x2b`), `Fa` (`0x36`) |
| `oncore_filter_ut_plus` | a UT Plus | `Fa` (`0x3d`) |

<!-- address_tables.py oncore_filter_vp oncore_filter_utc_offset oncore_filter_channels oncore_filter_traim oncore_filter_ignored_satellites oncore_filter_leap_status oncore_filter_software_8_4 oncore_filter_six_channels oncore_filter_eight_channels oncore_filter_ut_plus -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_filter_vp` | -- | `0x582bc` | -- | -- | -- | -- | `0x55f0e` | -- |
| `oncore_filter_utc_offset` | -- | `0x582cc` | -- | -- | -- | -- | `0x55f1e` | -- |
| `oncore_filter_channels` | `0x50ad8` | `0x58316` | -- | -- | -- | -- | `0x55f68` | `0x56f28` |
| `oncore_filter_traim` | `0x50b48` | `0x58408` | -- | -- | -- | -- | `0x5605a` | `0x56f98` |
| `oncore_filter_ignored_satellites` | -- | `0x5842c` | -- | `0x527ec` | -- | -- | `0x5607e` | -- |
| `oncore_filter_leap_status` | -- | `0x58450` | -- | `0x52810` | -- | -- | `0x560a2` | -- |
| `oncore_filter_software_8_4` | `0x50b6c` | `0x5843c` | -- | `0x527fc` | -- | `0x5c0a0` | `0x5608e` | `0x56fbc` |
| `oncore_filter_six_channels` | `0x50ab8` | `0x582f6` | -- | -- | -- | -- | `0x55f48` | `0x56f08` |
| `oncore_filter_eight_channels` | `0x50ac8` | `0x58306` | -- | -- | -- | -- | `0x55f58` | `0x56f18` |
| `oncore_filter_ut_plus` | -- | `0x582ac` | -- | -- | -- | -- | `0x55efe` | -- |
<!-- end address_tables.py -->

So to a UT Plus of software 2.2 the image sends `Aa`, `Ab`, `Ac`, `Ad`,
`Ae`, `Af`, `Ag`, `Ao`, `Aq`, `As`, `At`, `Aw`, `Ay`, `Az`, `Bb`,
`Bj`, `Bo`, `Cf`, `Cj`, `Ea`, `En` and `Fa`, every one in the UT Plus's
list; `@@Ao` it matches by `@@Ap`, which the list has too.  Before
`@@Cj` neither path's bit is set, so only the unfiltered messages and
`Bo` go.  Read from the ROM, not run but in the emulator.

**The blank options line and Time RAIM.**  The decoder reads
`OPTIONS LIST` only on the VP path: its `I` sets bit 5 there
(`0x58164` to `0x5818c`, `strchr` of the line's value), while the UT
Plus path sets bit 5 whatever the line holds (`0x56f66`).  The
decoder's only label lookup is `0x58248`, which returns null for a
line without its label; the UT path asks it for the model, the version
and the revision alone, so the blank options line and the `HWDR`
label are never looked up.  `gps_message_supported` (`0x58464`)
passes Time RAIM, script `0x6b`, `Bn` and `En`, after `@@Cj` on a UT
Plus or with bit 5 (`0x58486` to `0x58494`).  So the reply's blank
options do not stop `@@En`: in the emulator the 58503B sends the UT
Plus the same bytes, `@@En` with them, with the blank line as with
`OPTIONS LIST    XX`, and the SCPI identity query prints the lines as
they came (`0x3a4b0`, pointers into the record).

**Scripts.**  The same as a VP's: the power-up scripts `0x5b` and
`0x5c` serve both engines, and the send filters choose the messages.
Filter `oncore_filter_vp` passes a VP alone and drops `Ah`, `Ai`,
`Aj`, `Ak`, `Al`, `An`, `Ar`, `Au`, `Av`, `Ax`, `AB`, `AC`, `AD`,
`Bc`, `Bd`, `Bh`, `Bk`, `Ce`, `Cg`, `Ci` and `Ta`.  So a UT Plus never
sees `@@Cg` or idle mode, which only a VP has (VPCommands p. 118).

**What it is sent.**  `Aa`, `Ab`, `Ac`, `Ad`, `Ae`, `Af`, `Ag`, `Ao`,
`Aq`, `As`, `At`, `Aw`, `Ay`, `Az`, `Bb`, `Bj`, `Cf`, `Cj`, which have
no filter; `Ea` and `En` at eight channels (filters
`oncore_filter_channels` and `oncore_filter_traim`); `Fa`, never `Ca`,
the self-test script `0x5d` sending entry `0x3d`, whose filter
`oncore_filter_ut_plus` passes a UT Plus alone; and `@@Bo`, entry
`0x2a`, sent with 1 in scripts `0x5b`, `0x5c` and `0x5f` and polled
from the list `poll_monitor_queries`, under filter
`oncore_filter_utc_offset`, which passes any engine not a VP.  At
software 3.0 or later also `@@Am` (filter
`oncore_filter_ignored_satellites`, bit 6) and `@@Gj` (filter
`oncore_filter_leap_status`, the second byte's bit 6), both queried in
script `0x61`.
Every one of these is among the UT Plus's commands
(ut-engg-notes.pdf p. 11, which lists 29).

**What it sends.**  Its replies, by the same matching as a VP's
("Answer matching"), and three messages the table holds for a UT Plus
alone:

| Message | Entry | Decoder | Kept |
| ------- | ----- | ------- | ---- |
| `@@Bo`, UTC offset | `0x2a` | `oncore_utc_offset_message` | the offset at `0x10147f` / `0x1017a3`, and whether it is nonzero, the UTC offset known |
| `@@Gj` | `0x37` | `oncore_leap_second_message` | a record at `0x101480` / `0x1017a4` |
| `@@Sz` | `0x38` | `oncore_power_on_failure_message` | a byte no reader of which was found |

<!-- address_tables.py poll_monitor_queries oncore_utc_offset_message oncore_leap_second_message oncore_power_on_failure_message -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `poll_monitor_queries` | -- | `0x59ff4` | -- | `0x554ec` | -- | -- | `0x57c46` | -- |
| `oncore_utc_offset_message` | -- | `0x571f4` | -- | `0x51da4` | -- | -- | `0x54e98` | -- |
| `oncore_leap_second_message` | -- | `0x5820a` | -- | -- | -- | -- | `0x55e5c` | -- |
| `oncore_power_on_failure_message` | -- | `0x58224` | -- | `0x5272a` | -- | -- | `0x55e76` | `0x56ce8` |
<!-- end address_tables.py -->

**`@@Bo`.**  TRM0003, Motorola's Oncore User's Guide revision 3.2
(`third_party/motorola/oncore-ut-users-guide/ch6.pdf`), defines it for
the UT alone, ch. 6 pp. 6.80-6.81:
`@@BomC` asks for the offset once (m 0) or on each update (1), and
`@@BouC` gives the integer seconds between UTC and GPS time.  Until
one comes the UTC offset is not known on the UT Plus path, which the
VP path sets known itself.  UTC time mode needs it known:
`gps_receiver_status_update` takes the GPS reference as good in UTC
mode only with it (Z3816A `0x4f9f8`, 58503B `0x51d36`), and
`oncore_position_message` keeps the time's status UTC only with it
(Z3816A `0x5578a`, 58503B `0x57b38`; `gps_receiver.c`,
`gps_oncore.c`).  So a UT Plus must answer `@@Bo`, with a nonzero
offset.
The emulator's engine, the shared one, answers either mode with GPS
time less UTC from its record, 18 by default, and in mode 1 sends it
again at each change of the offset, which the emulator's fixed sky
never makes.

**`@@Gj`.**  ut-engg-notes.pdf p. 11 names it Leap Second Pending
Status Message; its layout is in neither TRM0003 revision 3.2 nor
VPCommands, but in the M12+ User's Guide revision 6.X
(`third_party/motorola/m12plus-users-guide.pdf` pp. 152-153, by
printed page).  It is polled only: `@@GjC`, 7 bytes, asks, and the
answer is `@@GjpfyymdIffffhmsC`, 21 bytes, which is the length the
images' tables give it: the present and future leap second values, a
byte each; the year, in two bytes, month and day the future one
applies; the current UTC offset, a byte of integer seconds and four
of nanoseconds; and the hour, minute and second it applies.  A UT Plus
of 3.0 or later must answer it and `@@Am`.  The
Z3816A's console page at `0x4c5d8` prints, for a UT Plus of 3.0 or
later, the `@@Bo` byte as `UTC OFFS`, the record's bytes 0 and 1 as
`Tls/Tlsf` (`0x4cd10` to `0x4cd44`), and its byte 6 and long 8 as
seconds and nanoseconds (`0x4cca0` to `0x4ccd0`): from those names,
the leap second's count before and after, and when; inferred.

## Emulating the engine

What an engine in a Z380x or 58503A must do, from the above:

- **Frame exactly.**  Send each message at its table length with a
  correct checksum.  Send nothing outside the table, and never
  `@@Ao`, `@@Bh` or `@@Ci`.
- **Answer in time.**  Within the timeout, 10 s for most; 20 s for
  `Ai`, `Ca`, `Fa`, `Cg`; 4 s for the 58503A's second `Ea` (3633: 5 s).
  Three unanswered sends fail the request.
- **Echo settings byte for byte**, checksum included: every kind-1
  message, `Az` and `Cf` among them.  Special cases:
  - `Ab`: a negative offset under an hour comes back as sign 0, hours
    0, minutes negated (two's complement).
  - `Af`: the commanded height in the GPS height field for type 0 and
    the MSL field for type 1.
  - `As`: latitude, longitude and type as sent; the height within
    2 cm.  While position hold is on, a real Oncore does not take
    `As` (VP p. 53, UT p. 6.87) and answers with the position held,
    and so does the engine; so it does to one out of p. 54's ranges,
    and a UT Plus engine to height type 1, as the UT guide gives the
    ellipsoid alone (UT p. 6.88).  `Ad`, `Ae` and `Af` out of their
    ranges (VP pp. 17, 21 and 25; UT pp. 6.12, 6.14 and 6.16) are not
    taken and are answered as their queries are; a UT Plus engine
    takes `Af` above the ellipsoid alone.
  - `Cg` query (mode 2): any `@@Cg`.
- **Answer queries** (mode 1, the query forms) with the message of the
  same ID, and polls and output requests (kind 7) with one message of
  the same ID: `Aa`, `Ac`, `Ba`, `Bb`, `Bc`, `Bd`, `Bj`, `Bk`, `Bn`,
  `Ca`, `Cj`, `Ea`, `Ek`, `En`, `Fa`.  A request for continuous output
  is answered by the first output.
- **Answer `@@Ao` with a 25-byte `@@Ap`**, `@@Bh` with a 52-byte
  `@@Ce`, and nothing to `@@Ci`.  The Z380x send `Ci`(0) first in their
  start-up scripts; VPCommands p. 121 defines only 1 and 2, so stay in
  binary.
- **Answer `@@Cj`** with the 294-byte identity (pp. 122-123); start-up
  fails without it.  Each line must start with its label.  `OPTIONS
  LIST` must contain `I`, or no Time RAIM is sent.  In the 58503A,
  software 8.4 brings the second `Ar`(65), which must be echoed
  ("Six or eight channels"); any other version avoids it.
- **Six or eight channels**, in the 58503A:
  - Six: answer `Ba`, `Bk`, `Bn`, `Ca`; ignore `Ea` (the power-up
    self-test waits about 15 s for it).
  - Eight: answer the second `Ea` (rate 0) with one 76-byte `@@Ea`, or
    send `@@Ea` unasked; from then on, `Ea`, `Ek`, `En` and `Fa`, but
    still `Ba` and `Bn` polls at rate 0 and `Bk` polls, 69 bytes.
  - The Z380x are six-channel only.
- **A UT Plus**, in the 58503B: answer its list alone ("The UT Plus"),
  `@@Cj`'s model starting `R`, its options line anything, blank as a
  shipped one's, and `@@Bo` with one byte, nonzero; no idle mode.
- **Keep state.**  The firmware takes fix mode from `@@Cg` and position
  hold from `@@At` as the engine reports them.  Keep `@@Ba`/`@@Ea`
  time advancing, and at least one channel with a satellite in mode 8,
  available for position (p. 72), for the reference to qualify
  ("Channel mode and signal strength").
- **Report position hold by the source.**  The `@@At` answer is always
  the firmware's command.  The receiver status (p. 73: the 3D fix bit,
  which the survey averages by, `oncore_position_message`, and the
  acquiring or position hold bit, which only the console shows), its
  DOP and Time RAIM's ability to isolate (p. 106) go, from a source
  whose receiver is not commanded (one listened to, a recording, the
  fake receiver), by `@@At` as set, at `@@As`'s position.  From a
  source whose receiver is commanded, its owner passing the image's
  commands on to it, they go by the receiver's own mode
  (`Record::receiver_mode`), one not known navigating, at the
  receiver's position: a hold commanded is shown once the receiver
  holds, and `@@At` 0 or `@@Cf`, which puts position hold off, once it
  navigates (`ReceiverControl`, set when the engine is made).  A
  time-only fix the status does not hold for is a 3D one.  The GT-74
  model goes by the same rule with `set,Z` and `clr` 1 for its `tps`
  mode, fix, 1 PPS and Time RAIM.  From a commanded source its `GGA`
  gives the receiver's position, and the Z3815A and the Z3805A 1.01.03
  check a `GLL` by `GGA`'s latitude and longitude, each within 12 mas,
  while `tps` says the position is held (`gps_nmea_match_gll`); a
  receiver holding further from it than that fails the `GLL` after
  three tries and sets the command monitor's failure
  (`gps_task_wait`, `rewritten/z3815a-4010/gps_task.c`).
- **List `@@Bb`'s satellites in the order of their IDs**, lowest
  first.  The manual gives no order (pp. 74-75), but the firmware
  finds a satellite in the `@@Bb` it keeps by bisecting on the ID
  (`satellite_find`, `rewritten/z3805a-3543b/screen.c`, and the same
  routine in every image), so one out of order may not be found.
- **Time RAIM.**  Send `Bn` or `En` at the rate asked, with the on byte
  and the solution and Time RAIM statuses as wanted; the rest is shown
  and not used.

The start-up the engine sees: the init script (Z380x `0x48`, 58503A
`0x53`, in `oncore/IMAGE.txt`), then from `gps_init_sequence` `@@Aw`
(UTC or GPS time), `@@Ag` (`:GPS:EMANgle`), `@@Az`, `@@Am`
(ignored satellites), then a hold or survey script.  The console can
send any message in the table.

**Why the script must finish.**  The 58503A's init script opens with
step `0x49` 1 (`0x5227c`'s first record), `gps.pps_check_disabled`,
and turns the check on again only at its next to last step; while it
is off, `gps_receiver_status_update` counts the engine as not fixing,
so no channel counts as tracking and the reference cannot qualify.
An engine that stops answering partway, at `@@Cj` say, leaves it off
until a later script runs to its end.  The hold scripts (`0x5a`,
`0x60`) do the same around their `@@Cg` 0 and 1.  Read from the ROM
and the C, not run.

**The Z3817A.**  Its GPS task is the 58503A's, script `0x54` opening
and closing with its step `0x4b`, the same flag, but the task refuses
the script and every message the loop, the console or SCPI posts, keeping nine
console steps that print or set and never transmit
(`gps_request_admitted`, `0x52abc`, whose list the 58503A's and the
Z3815A's builds leave empty), and answers each refusal as done, so it
sends nothing, its posters never retry, and the gate never closes: an
`@@Ea` stream no request asked for qualifies the GPS record
(read; emulated, [`z3817a-3752.md`](z3817a-3752.md), "What it sends";
[`records/firmware-z3817a-3752-waves.md`](../records/firmware-z3817a-3752-waves.md),
"Emulated").  It differs where
an engine's answers matter less: fix mode, position hold and a 1 s
status rate are preset at start, the command monitor never runs, the
status monitor never re-requests the outputs and wants `@@Ea` or
`@@Ba` within 4 s, and the channel count follows the last status
message.  It also takes a second reference, a VALID line on PE5, that
makes the reference good with the pulse alone, with no stream; the
bench unit locked that way.  Its table adds `@@Sz`, the UT Plus Oncore's "Power-on Failure Message"
(`third_party/motorola/ut-engg-notes.pdf`, p. 11), 7 bytes with no
data, whose decoder sets a byte nothing reads: an engine's failed
power-on is not acted on.

**`@@Sz`.**  The Z3816A 4001's and the 58503B 1.01.04's tables have it
too, entry `0x38`, kind 2, 7 bytes (`oncore/z3816a-4001.txt`,
`oncore/58503b-1.01.04.txt`), and each decoder,
`oncore_power_on_failure_message`, is the Z3817A's three
instructions: it stores 1 through its entry's record pointer and
returns.  The byte is at the same offset in each image's GPS record,
`+0x3da` of `gps` (Z3816A `0x101296`, 58503B `0x1015ba`; `gps` is
`0x61e` bytes in each, which the GPS task's start clears whole, at
Z3816A `0x50b20` and 58503B `0x52e5e`).  In each image the table's
entry is the only copy of the address and of the decoder's, and `record_access.py` over the record
finds no access to the byte through a register or an index and no
pushed address in reach of it.  So no image decodes `@@Sz` into
anything: the three that know it record its arrival and never look.
The two scans ran with a stand-in function list, every call target
(neither image has a conventions file), which can add a spurious
access but not hide one.

<!-- address_tables.py oncore_power_on_failure_message gps -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_power_on_failure_message` | -- | `0x58224` | -- | `0x5272a` | -- | -- | `0x55e76` | `0x56ce8` |
| `gps` | `0x100e50` | `0x1011e0` | `0x100c68` | `0x1012e8` | `0x100c6a` | `0x100f2c` | `0x100ebc` | `0x100e66` |
<!-- end address_tables.py -->

## The engines on the bench

`:DIAGnostic:IDENtification:GPSystem?` returns the engine's identity,
a list of quoted `LABEL value` strings.  Read on 2026-09-26:

| | 58503A 3710A01056 | Z3801A 3542A01548 | Z3805A 3625A01487 |
| - | ----------------- | ----------------- | ----------------- |
| Copyright | Motorola 1991-1996 | Motorola 1991-1995 | Motorola 1991-1995 |
| Model | B4121P1115 | B1121P1114 | B1121P1114 |
| Software P/N | 98-P36830P | 98-P39972M | 98-P39972M |
| Version, revision | 8, 8 | 8, 4 | 8, 4 |
| Software date | 06 Aug 1996 | 13 Jul 1995 | 13 Jul 1995 |
| Serial | SSG0220999 | SSG0178541 | SSG0163878 |
| Manufactured | 7D01 | 6J25 | 6G09 |
| Options | IB | IB | IB |

The daemon recorded the Z3805A's on 2026-09-26 when it reattached.
The two Z380x engines are the same model with the same software; the
58503A's is a different model with later software.  From schema 9 the
daemon reads it once per connection, keeps it as answered in the
receiver table of each unit's log, and notes in the journal when it
is first seen or changes.

The Z3801A's engine answered while tracking no satellites on an
antenna the 58503A tracks on.

The engine's own board, its MC68331's test points and how a BDM
header wires to them, is
[oncore-vp's `docs/board.md`](https://github.com/charlieh0tel/oncore-vp/blob/main/docs/board.md).

## Where the sawtooth is read

In the Z3816A, the one reader of offset 26 found is
`gps_print_time_raim`, at `0x4c2b4`, which sign-extends it and prints it on a Time RAIM status page whose
format strings are:

    ALARM LIM  %-24s   TIME REF  %s
    SIGMA EST  %-24s   SAWT ERR  %+d ns

`SIGMA EST` is read from record offset 24 and `SAWT ERR` from offset
26, matching the layout above.  The page is reached through a pointer
table; the command that shows it has not been identified.  In the
Z380x and 58503A the page is `gps_print_time_raim` too, the task's
step `GPS_STEP_PRINT_TIME_RAIM` (58503A `0x40`, Z380x `0x39`), which
the console asks for.

<!-- address_tables.py gps_print_time_raim -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_print_time_raim` | `0x4888c` | `0x4e388` | `0x4849c` | `0x499a0` | `0x484de` | `0x53bbc` | `0x4c062` | `0x4e7ee` |
<!-- end address_tables.py -->

## The 58503B's height datum

The `@@Ba` and `@@Ea` descriptors (`0x591e8`, `0x596d4`) unpack into
`0x1012b4` through the byte programs at `0x5a1b0` and `0x5a1ba`
(`04 00 1d 00 ...`): month, day and year, a skipped byte, then 29
message bytes from the hour on.  Against the layout in
`VPCommands.pdf`, the GPS-ellipsoid height `hhhh` lands at `0x1012c8`
and the MSL height `mmmm` at `0x1012cc`.

Bit 4 of `0x1017e8` (`0x608` off `0x1011e0`) chooses between them:

| Clear | Set | Where |
| ----- | --- | ----- |
| averages `0x1012c8` into `0x101762` and copies it to `0x10176a` | averages `0x1012cc` into `0x10176a` | survey, `FUN_00057942` |
| zeroes the last byte, the height type (0 = GPS ellipsoid), of `@@Af`, `@@As` and `@@Au` (commands 5, 18 and 20) | leaves it as encoded | sender, `FUN_000584c0` |
| `%+9.2f m  (GPS)` | `%+9.2f m  (MSL)` | status screen, `0x51160` and `FUN_0005011a` |
| `GPS` | `MSL` | `Position hold started.  [%s Hgt = %+8d cm]`, `0x41bc8` |

The held position comes from the survey average, `0x101762`
(`FUN_0004ba9e`, `0x4bea2`), into `0x1028c0` and `0x1028fc`, which
`:GPS:POSition?` (`FUN_0003cbae`) returns.  Two diagnostic reports
print both heights regardless: `GPS HGT` and `MSL HGT` (`0x4e8fe`),
`HGT (msl)` and `HGT (gps)` (`0x4f276`).

No code found sets the bit.  The only writes to it are clears
(`0x56f5a`, `0x56f86`, `0x56fb6`), one on each engine-type path of
`FUN_00058098`.  A scan of every disassembled store whose operand can
reach `0x1017e8` and a byte search for set, OR and move encodings by
absolute address or displacement from `0x1011e0` found no other, and
cold start zeroes the byte.  So 1.01.04 surveys, holds, reports and
commands the ellipsoid height, as 097-58503-13 (3-17, 4-5) says.  A
write through a computed pointer would escape this search.

## Requests

`oncore/` holds each Oncore image's message table, request scripts and
polling lists, read by `smartclock-cli dump-oncore`, and `oncore/models.md`
sets the messages side by side.  The GPS task reads requests from a
queue, `gpsx_exchange` (3633 `0x1039be`), and three places post to it
in each image.

A helper, `gpsx_send`, copies four argument longs and posts an index
and a mode.  Its calls:

| Z3801A | Z3816A | Index | Names |
| ------ | ------ | ----- | ----- |
| `0x466d4`, `0x47248` | `0x4a210`, `0x4adc0` | `0x45`, `0x59` | a step |
| `0x4677a`, `0x472d8` | `0x4a2b8`, `0x4ae54` | `0x4a`, `0x5e` | the script holding `Ca` (and in the Z3816A `Fa`) |
| `0x46dac` | `0x4a8f4` | `0x26` | `@@Bj`, mode 0 |
| `0x471ae` | `0x4ad26` | from a switch | in the Z3801A, the console's `gps_` words |

In the Z3801A the console words leave a code at `0x102562` and
arguments at `0x102564` -- `gps_php` (`0x1b352`) code 5 and four
longs -- which `FUN_00047074` maps to an index: code 5 to `0x12`,
`@@As`.  In the Z3816A, step `0x59` goes through the step jump table
at `0x512b0` to `0x513dc`, which clears `0x1016ee` and calls
`FUN_00050274`, which points `0x101602` back at `0x1014dc` and clears
`0x1016e7`, and `FUN_0005059e`, which empties the task's ring of
pending requests: six 26-byte messages at `0x1016f0`, filled from the
queue by `FUN_00050710` and emptied by `0x505f6`.  So the `diag`
stage's request discards whatever requests were waiting.

The third poster, `pll_scpi_send_to_loop`, maps an index read from a
request record (the Z3801A's through `0x10200a`) and copies arguments
out of the record.  For `@@As`
and the scripts that set it (Z3801A `0x12`, `0x4f`, `0x56`) it copies
the record's `+0x1e`, `+0x22` and `+0x26` as the first three
arguments and a constant as the fourth, the height type.

<!-- address_tables.py gpsx_exchange gpsx_send pll_scpi_send_to_loop -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gpsx_exchange` | `0x1039d0` | `0x10448a` | `0x103678` | `0x1047ea` | `0x1037fc` | `0x10437a` | `0x103d62` | `0x103ec6` |
| `gpsx_send` | `0x467ea` | `0x4b890` | `0x46600` | `0x471d2` | `0x46636` | `0x4ff2c` | `0x4a13c` | `0x4bb50` |
| `pll_scpi_send_to_loop` | `0x42dfc` | `0x47c8c` | `0x42df0` | `0x435b4` | `0x42dc4` | `0x4c108` | `0x46714` | `0x47f4e` |
<!-- end address_tables.py -->

**The `@@As` height type.**  `@@As` sets the position-hold position;
its last byte is the height type, 0 for GPS-ellipsoid height and 1 for
MSL (`VPCommands.pdf`, Position-Hold Position).  An encoder sends the
low byte of its argument long (`oncore/README.md`).

| Image | `master_reset`'s `@@As` | Third poster's type | Sender |
| ----- | ----------------------- | ------------------- | ------ |
| Z3801A 3543 | 37.3255833° N, 121.9978333° W, 55 m, type 1 (script `0x47`, record `0x50a20`) | 1 (`0x42f60`) | as given |
| Z3805A 3543B | the same (record `0x50a62`) | 1 (`0x42f34`) | as given |
| 58503A 3633 | the same (script `0x52`, record `0x51d92`) | 1 (`0x42f88`) | as given |
| 58503A 3704 | none | 1 (`0x42f90`) | as given |
| Z3816A 4001 | none | 1 (`0x468a0`) | 0 unless bit 4 of `+0x608` in its state block is set (`0x56228`) |
| 58503B 1.01.04 | none | 0 (`0x47e40`) | 0 unless bit 4 of `0x1017e8` is set (`0x585d6`) |

The position is `@@Ad` 134372100 mas, `@@Ae` −439192200 mas and
`@@Af`/`@@As` 5500 cm, height type 1, MSL (`oncore/IMAGE.txt`).  The
script that sends it, `GPS_SCRIPT_INIT_DEFAULTS` (Z380x `0x47`, 3633
`0x52`), is run by the console word `master_reset` alone (console code
0x19; `console.md`, "Resetting the GPS engine from the console"), not
at power-up: the power-up scripts (Z380x `0x48`, 58503A `0x53`) set no
position.  The 3704, Z3815A, Z3816A and 58503B images hold no such
constant.  So the Z380x and 58503A images send MSL heights, as their
manuals give them, and the 58503B ellipsoid heights, as its manual gives them
(above).  The Z3816A's VP path sets its bit (`bset` at `0x54c2a`),
where the 58503B's VP path clears it (`0x56f86`); both clear it on the
UT Plus path (Z3816A `0x54bfe`, 58503B `0x56f5a`; "Which engines each
image accepts").  So with a VP the Z3816A sends MSL heights (sender
`0x56228`) and reports them, its other readers of the bit being at
`0x4ce14`, `0x4d1ca`, `0x553aa` and `0x556be`.  Read from the ROM.

**On the bench, against a u-blox.**  On 2026-10-10 the 58503A, the
Z3805A and the Z3801A held one position, surveyed by the 58503A and
copied to the others, and a u-blox through gpsd had a 3D fix from an
antenna at the same site.  Horizontally they agreed to 0.3 m.  The
receivers' height was 5.0 m above the u-blox's MSL height and 35 m
above its ellipsoid height: MSL, as above.  The u-blox's antenna is
mounted lower than the one surveyed, so the heights agree no closer
than that.  The Z3801A's decoded
`@@Ba` record (`0x100d36`, read from RAM with `smartclock-cli
read-memory`, through the pForth debug console) held the two
heights of the held position, 28.41 m apart -- the Oncore's geoid
separation there, −28.41 m -- where the u-blox's two heights give
−30.0 m and gpsd's own model −32.3 m.  So an MSL height is the device's
own: the models differ by up to 4 m at this site.  No Z380x query
returns the engine's ellipsoid height: in the Z3801A and Z3805A its
one reader is the survey's averaging (Z3801A `0x4f5e6`), whose
ellipsoid average nothing reads, and `:DIAGnostic:GPSystem:POSition:DEGRees?`
and `:MSEConds?` post requests rather than read the record.  The
separation is read from RAM with `read-memory`, as here; in the 58503A images
a search for readers of the field found none, which leaves them
unsettled.  Every image selects
datum 49, WGS-84, with `@@Ao` in its init scripts, so latitude and
longitude agree by datum.

**`@@Ci`.**  The Z3801A's and Z3805A's `master_reset` and power-up
scripts (`0x47`, `0x48`)
open with `@@Ci`, switch I/O format, with an argument long of 0
(Z3801A record `0x50ae8`), so format 0.  `VPCommands.pdf` defines 1,
NMEA, and 2, Loran emulation, and no other.  No other image's scripts
send `@@Ci`.

## Every path to a setting

Every way an image sends its GPS engine a command, to set a value or
to ask one, measured from the ROM by `tools/firmware/gps_paths.py`
(its docstring is the specification) and held to this table by
`make check-gps-fields`, which `make gps-fields` rewrites.  The
images are the six with an Oncore message table and the two whose
engine is a Furuno, the Z3815A 4010 and the Z3805A 1.01.03; the
58503A 3633 has no names to read it by.  A path is:

- a **script** of the GPS task, each step a request, or the command
  monitor's **list** of queries;
- a **sequence** of the loop task that posts a request through
  `gpsx_send` with a constant code and mode: start-up, the leap
  second check, the self-test and the diagnostic stage;
- a **monitor** of the GPS task that posts one through
  `gps_request_post`;
- a **SCPI** descriptor whose flags send its request to the GPS,
  which `pll_scpi_send_to_loop` posts in mode 0, found as a ROM
  address an instruction names, or names.tsv labels, that has a
  descriptor's shape; one named only by a ROM table would be missed;
- a **console** word that leaves a code in `gps_command`, which
  `gps_command_send`, run on each code, maps to the request
  it posts.  `gps_change` and `gps_query` post whatever request they
  are given.

What it sends is the message at that code of the Oncore's table, or on
a Furuno image the sentence its translation names, `set`'s and `int`'s
by parameter; else a script, whose steps are its own rows, or a step
the GPS task does itself.  Fields and Settings are those of the
message's command rows (`gps-fields.tsv`), who acts on each in
parentheses.  "Refused" is a request the GPS task does not take: the
Z3817A's takes from its sequences, its settings and its console only
the codes `gps_admitted_requests` lists, and so its scripts, which its
sequences alone post, send nothing.  A path that sets a message's
value and is not refused puts the settings of its rows in the crate's
`IMAGE_SETS`, and those a holder acts on in `IMAGE_HOLDS`; a message
with no row is one the engine does not speak.

<!-- gps_fields.py paths -->
| Path | Name | Sends | Fields | Settings | Does | Images |
|---|---|---|---|---|---|---|
| script | `0x4f` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets | z3805a-3543b, z3801a-3543 |
| script | `0x4f` | `@@At` | position hold | `position_hold` (holder) | sets | z3805a-3543b, z3801a-3543 |
| script | `0x4f` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3805a-3543b, z3801a-3543 |
| script | `0x4f` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543 |
| script | `0x5a` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets | 58503a-3704 |
| script | `0x5a` | `@@At` | position hold | `position_hold` (holder) | sets | 58503a-3704 |
| script | `0x5a` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | 58503a-3704 |
| script | `0x5a` | `@@Cg` | mode | - | sets | 58503a-3704 |
| script | `0x5a` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | 58503a-3704 |
| script | `0x5b` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets, refused | z3817a-3752 |
| script | `0x5b` | `@@At` | position hold | `position_hold` (holder) | sets, refused | z3817a-3752 |
| script | `0x5b` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `0x5b` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `0x5b` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `0x63` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets | z3816a-4001, 58503b-1.01.04 |
| script | `0x63` | `@@At` | position hold | `position_hold` (holder) | sets | z3816a-4001, 58503b-1.01.04 |
| script | `0x63` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3816a-4001, 58503b-1.01.04 |
| script | `0x63` | `@@Cg` | mode | - | sets | z3816a-4001, 58503b-1.01.04 |
| script | `0x63` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_DATE_SET` | `$GPZDA` | time, day, month, year, zone hours, zone minutes | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_DATE_SET` | `@@Ac` | month, day, year | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_DATE_SET` | `@@Ac` | month, day, year | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_DATE_SET` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_DATE_SET` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_DATE_SET` | step `GPS_STEP_DATE_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_DEFAULTS` | `$PFEC,GPclr` | clear mode | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_DEFAULTS` | step `GPS_STEP_PPS_CHECK` | - | - | posts | z3805a-1.01.03 |
| script | `GPS_SCRIPT_DEFAULTS` | step `GPS_STEP_SURVEYING_CLEAR` | - | - | posts | z3805a-1.01.03 |
| script | `GPS_SCRIPT_ENGINE_SELFTEST` | `@@Ca` | no command row | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_ENGINE_SELFTEST` | `@@Ca` | no command row | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_ENGINE_SELFTEST` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_ENGINE_SELFTEST` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_ENGINE_SELFTEST` | `@@Cj` | no command row | - | asks | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_ENGINE_SELFTEST` | `@@Ea` | rate | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_ENGINE_SELFTEST` | `@@Ea` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_ENGINE_SELFTEST` | `@@Fa` | no command row | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_ENGINE_SELFTEST` | `@@Fa` | no command row | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_FIX_RESTART` | `$PFEC,GPclr` | clear mode | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_FIX_RESTART` | `$PFEC,GPrrs` | TRAIM switch, alarm limit, 1PPS control mode | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_FIX_RESTART` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_FIX_RESTART` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_FIX_RESTART` | `@@Fa` | no command row | - | sets | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_FIX_RESTART` | step `GPS_STEP_PPS_CHECK` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_FIX_RESTART` | step `GPS_STEP_RAIM_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_FIX_RESTART` | step `GPS_STEP_SURVEYING_CLEAR` | - | - | posts | z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_AT` | `$GPGLL` | latitude, north or south, longitude, east or west, null | `held_position` (holder), `initial_position` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_AT` | `$PFEC,GPrrs` | TRAIM switch, alarm limit, 1PPS control mode | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_AT` | `$PFEC,GPset,H` | H altitude | `held_position` (holder), `initial_position` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_AT` | `$PFEC,GPset,Z` | Z observation point mode | `position_hold` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_AT` | step `GPS_STEP_RAIM_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `$GPGLL` | latitude, north or south, longitude, east or west, null | `held_position` (holder), `initial_position` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `$PFEC,GPrrs` | TRAIM switch, alarm limit, 1PPS control mode | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `$PFEC,GPset,H` | H altitude | `held_position` (holder), `initial_position` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `$PFEC,GPset,Z` | Z observation point mode | `position_hold` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `@@At` | position hold | `position_hold` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `@@At` | position hold | `position_hold` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_AT_QUIET` | step `GPS_STEP_RAIM_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_OFF` | `$PFEC,GPset,Z` | Z observation point mode | `position_hold` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_OFF` | `@@At` | position hold | `position_hold` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_OFF` | `@@At` | position hold | `position_hold` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_OFF` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_OFF` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_OFF` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_OFF` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_OFF` | step `GPS_STEP_AVERAGE_RESET` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_POSITION` | `$GPGLL` | latitude, north or south, longitude, east or west, null | `held_position` (holder), `initial_position` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_POSITION` | `$PFEC,GPrrs` | TRAIM switch, alarm limit, 1PPS control mode | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_POSITION` | `$PFEC,GPset,H` | H altitude | `held_position` (holder), `initial_position` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_POSITION` | `$PFEC,GPset,Z` | Z observation point mode | `position_hold` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_POSITION` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_POSITION` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_POSITION` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_POSITION` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_POSITION` | step `GPS_STEP_RAIM_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | `$PFEC,GPset,Z` | Z observation point mode | `position_hold` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | `@@At` | position hold | `position_hold` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | `@@At` | position hold | `position_hold` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | step `GPS_STEP_AVERAGE_RESET` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_RELEASE` | step `GPS_STEP_SURVEY_STOP` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_SELECT` | `$PFEC,GPrrs` | TRAIM switch, alarm limit, 1PPS control mode | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_SELECT` | `@@At` | position hold | `position_hold` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_SELECT` | `@@At` | position hold | `position_hold` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_SELECT` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_SELECT` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_SELECT` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_SELECT` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_SELECT` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_HOLD_SELECT` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_HOLD_SELECT` | step `GPS_REQUEST_POSITION_HOLD` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_HOLD_SELECT` | step `GPS_STEP_RAIM_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPint,GGA` | GGA interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPint,GSA` | GSA interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPint,GSV` | GSV interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPint,VTG` | VTG interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPint,ZDA` | ZDA interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPint,acc` | acc interval | - | sets | z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPint,anc` | anc interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPint,rrm` | rrm interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPint,tps` | tps interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPint,tst` | tst interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `$PFEC,GPrrs` | TRAIM switch, alarm limit, 1PPS control mode | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | `@@AB` | application type | `application` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@AB` | application type | `application` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@AC` | HDOP threshold | `hdop_threshold` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@AC` | HDOP threshold | `hdop_threshold` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@AD` | fix threshold, output threshold | `correction_thresholds` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@AD` | fix threshold, output threshold | `correction_thresholds` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ab` | sign, hours, minutes | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Ab` | sign, hours, minutes | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ah` | select option | `satellite_select` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Ah` | select option | `satellite_select` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Aj` | xDOP type | `dop_kind` (engine) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Aj` | xDOP type | `dop_kind` (engine) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ak` | xDOP hysteresis | `xdop_hysteresis` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Ak` | xDOP hysteresis | `xdop_hysteresis` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Al` | xDOP threshold | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Al` | xDOP threshold | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@An` | almanac update | `almanac_update` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@An` | almanac update | `almanac_update` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ao` | datum | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Ao` | datum | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Aq` | ionospheric correction | `atmospheric_correction` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Aq` | ionospheric correction | `atmospheric_correction` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ar` | fix algorithm | `fix_algorithm` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Ar` | fix algorithm | `fix_algorithm` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Av` | altitude hold | `altitude_hold` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Av` | altitude hold | `altitude_hold` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Aw` | time mode | `time_base` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Aw` | time mode | `time_base` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ax` | epoch offset | `epoch_offset` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Ax` | epoch offset | `epoch_offset` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ay` | pulse offset | `pulse_offset` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Ay` | pulse offset | `pulse_offset` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ba` | rate | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Ba` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Bb` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Bb` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Bc` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Bc` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Bk` | rate | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Bk` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Bo` | mode | - | sets | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ci` | format | `output_format` (holder) | sets | z3805a-3543b, z3801a-3543 |
| script | `GPS_SCRIPT_INIT` | `@@Cj` | no command row | - | asks | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Cj` | no command row | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704 |
| script | `GPS_SCRIPT_INIT` | `@@Cj` | no command row | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ea` | rate | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Ea` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ek` | rate | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | `@@Ek` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT` | `@@Ta` | drift reference, setting, Hz per step | - | asks | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT` | step `GPS_STEP_RAIM_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT` | step `GPS_STEP_STATUS_MONITOR` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPclr` | clear mode | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPint,GGA` | GGA interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPint,GSA` | GSA interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPint,GSV` | GSV interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPint,VTG` | VTG interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPint,ZDA` | ZDA interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPint,acc` | acc interval | - | sets | z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPint,anc` | anc interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPint,rrm` | rrm interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPint,tps` | tps interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPint,tst` | tst interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `$PFEC,GPrrs` | TRAIM switch, alarm limit, 1PPS control mode | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@AB` | application type | `application` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@AB` | application type | `application` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@AC` | HDOP threshold | `hdop_threshold` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@AC` | HDOP threshold | `hdop_threshold` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@AD` | fix threshold, output threshold | `correction_thresholds` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@AD` | fix threshold, output threshold | `correction_thresholds` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ab` | sign, hours, minutes | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ab` | sign, hours, minutes | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ad` | latitude | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ae` | longitude | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Af` | height, height type | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ah` | select option | `satellite_select` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ah` | select option | `satellite_select` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Aj` | xDOP type | `dop_kind` (engine) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Aj` | xDOP type | `dop_kind` (engine) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ak` | xDOP hysteresis | `xdop_hysteresis` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ak` | xDOP hysteresis | `xdop_hysteresis` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Al` | xDOP threshold | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Al` | xDOP threshold | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@An` | almanac update | `almanac_update` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@An` | almanac update | `almanac_update` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ao` | datum | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ao` | datum | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Aq` | ionospheric correction | `atmospheric_correction` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Aq` | ionospheric correction | `atmospheric_correction` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ar` | fix algorithm | `fix_algorithm` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ar` | fix algorithm | `fix_algorithm` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets | z3805a-3543b, z3801a-3543 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@At` | position hold | `position_hold` (holder) | sets | z3805a-3543b, z3801a-3543 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Av` | altitude hold | `altitude_hold` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Av` | altitude hold | `altitude_hold` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Aw` | time mode | `time_base` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Aw` | time mode | `time_base` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ax` | epoch offset | `epoch_offset` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ax` | epoch offset | `epoch_offset` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ay` | pulse offset | `pulse_offset` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ay` | pulse offset | `pulse_offset` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ba` | rate | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ba` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Bb` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Bb` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Bc` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Bc` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Bk` | rate | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Bk` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Bo` | mode | - | sets | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Cf` | no command row | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Cf` | no command row | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ci` | format | `output_format` (holder) | sets | z3805a-3543b, z3801a-3543 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Cj` | no command row | - | asks | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Cj` | no command row | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Cj` | no command row | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ea` | rate | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ea` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ek` | rate | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ek` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | `@@Ta` | drift reference, setting, Hz per step | - | asks | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | step `GPS_STEP_PPS_CHECK` | - | - | posts | z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | step `GPS_STEP_RAIM_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | step `GPS_STEP_STATUS_MONITOR` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_INIT_DEFAULTS` | step `GPS_STEP_SURVEYING_CLEAR` | - | - | posts | z3805a-1.01.03 |
| script | `GPS_SCRIPT_LATITUDE_SET` | `$GPGLL` | latitude, north or south, longitude, east or west, null | `held_position` (holder), `initial_position` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_LATITUDE_SET` | step `GPS_STEP_LATITUDE_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_LONGITUDE_SET` | `$GPGLL` | latitude, north or south, longitude, east or west, null | `held_position` (holder), `initial_position` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_LONGITUDE_SET` | step `GPS_STEP_LONGITUDE_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_OUTPUTS_OFF` | `@@Ba` | rate | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_OUTPUTS_OFF` | `@@Ba` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_OUTPUTS_OFF` | `@@Bb` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_OUTPUTS_OFF` | `@@Bb` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_OUTPUTS_OFF` | `@@Bc` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_OUTPUTS_OFF` | `@@Bc` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_OUTPUTS_OFF` | `@@Bk` | rate | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_OUTPUTS_OFF` | `@@Bk` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_OUTPUTS_OFF` | `@@Ea` | rate | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_OUTPUTS_OFF` | `@@Ea` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `$PFEC,GPint,GGA` | GGA interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `$PFEC,GPint,GSA` | GSA interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `$PFEC,GPint,GSV` | GSV interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `$PFEC,GPint,acc` | acc interval | - | sets | z3805a-1.01.03 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `$PFEC,GPint,anc` | anc interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `$PFEC,GPint,rrm` | rrm interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `$PFEC,GPint,tps` | tps interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `@@Ba` | rate | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `@@Ba` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `@@Bb` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `@@Bb` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `@@Bo` | mode | - | sets | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `@@Ea` | rate | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | `@@Ea` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_OUTPUTS_ON` | step `GPS_STEP_STATUS_MONITOR` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_POSITION_SET` | `@@Ad` | latitude | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_POSITION_SET` | `@@Ad` | latitude | `initial_position` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_POSITION_SET` | `@@Ae` | longitude | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_POSITION_SET` | `@@Ae` | longitude | `initial_position` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_POSITION_SET` | `@@Af` | height, height type | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_POSITION_SET` | `@@Af` | height, height type | `initial_position` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_POSITION_SET` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_POSITION_SET` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@AB` | application type | `application` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@AB` | application type | `application` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@AD` | fix threshold, output threshold | `correction_thresholds` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@AD` | fix threshold, output threshold | `correction_thresholds` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Aa` | hours, minutes, seconds | - | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Aa` | hours, minutes, seconds | - | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ab` | sign, hours, minutes | - | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ab` | sign, hours, minutes | - | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ac` | month, day, year | - | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ac` | month, day, year | - | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ad` | latitude | `initial_position` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ad` | latitude | `initial_position` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ae` | longitude | `initial_position` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ae` | longitude | `initial_position` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Af` | height, height type | `initial_position` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Af` | height, height type | `initial_position` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ag` | mask angle | `mask_angle` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ag` | mask angle | `mask_angle` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ah` | select option | `satellite_select` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ah` | select option | `satellite_select` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Aj` | xDOP type | `dop_kind` (engine) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Aj` | xDOP type | `dop_kind` (engine) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ak` | xDOP hysteresis | `xdop_hysteresis` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ak` | xDOP hysteresis | `xdop_hysteresis` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Al` | xDOP threshold | - | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Al` | xDOP threshold | - | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Am` | constant, ignore list | `ignore_list` (engine) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Am` | constant, ignore list | `ignore_list` (engine) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ao` | datum | - | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ao` | datum | - | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Aq` | ionospheric correction | `atmospheric_correction` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Aq` | ionospheric correction | `atmospheric_correction` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ar` | fix algorithm | `fix_algorithm` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ar` | fix algorithm | `fix_algorithm` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@At` | position hold | `position_hold` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@At` | position hold | `position_hold` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Aw` | time mode | `time_base` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Aw` | time mode | `time_base` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ay` | pulse offset | `pulse_offset` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ay` | pulse offset | `pulse_offset` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Az` | cable delay | `cable_delay` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Az` | cable delay | `cable_delay` (holder) | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Bj` | mode | - | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Bj` | mode | - | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Cg` | mode | - | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Cg` | mode | - | asks, refused | z3817a-3752 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Cj` | no command row | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Gj` | no command row | - | asks | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_QUERY_SETTINGS` | `@@Ta` | drift reference, setting, Hz per step | - | asks | z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SATELLITE_SELECT` | `@@Ah` | select option | `satellite_select` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SATELLITE_SELECT` | `@@Ah` | select option | `satellite_select` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_SATELLITE_SELECT` | `@@Ai` | channel, satellite | `manual_satellites` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SATELLITE_SELECT` | `@@Ai` | channel, satellite | `manual_satellites` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_SATELLITE_SELECT` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SATELLITE_SELECT` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@Ad` | latitude | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@Ad` | latitude | `initial_position` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@Ae` | longitude | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@Ae` | longitude | `initial_position` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@Af` | height, height type | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@Af` | height, height type | `initial_position` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@At` | position hold | `position_hold` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@At` | position hold | `position_hold` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_SURVEY_FROM` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_TIME_SET` | `$GPZDA` | time, day, month, year, zone hours, zone minutes | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_TIME_SET` | `@@Aa` | hours, minutes, seconds | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_TIME_SET` | `@@Aa` | hours, minutes, seconds | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_TIME_SET` | `@@Cg` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_TIME_SET` | `@@Cg` | mode | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_TIME_SET` | step `GPS_STEP_TIME_ARGUMENTS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_TRAIM` | `$PFEC,GPint,rrm` | rrm interval | - | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_TRAIM` | `$PFEC,GPrrs` | TRAIM switch, alarm limit, 1PPS control mode | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| script | `GPS_SCRIPT_TRAIM` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_TRAIM` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_TRAIM` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_TRAIM` | `@@En` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_UTC_SET` | `@@Aw` | time mode | `time_base` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_UTC_SET` | `@@Aw` | time mode | `time_base` (holder) | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_UTC_SET` | `@@Ba` | rate | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_UTC_SET` | `@@Ba` | rate | - | sets, refused | z3817a-3752 |
| script | `GPS_SCRIPT_UTC_SET` | `@@Ea` | rate | - | sets | 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| script | `GPS_SCRIPT_UTC_SET` | `@@Ea` | rate | - | sets, refused | z3817a-3752 |
| list | `0x523d0` | `@@AB` | application type | `application` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@AD` | fix threshold, output threshold | `correction_thresholds` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Aa` | hours, minutes, seconds | - | asks | 58503a-3704 |
| list | `0x523d0` | `@@Ab` | sign, hours, minutes | - | asks | 58503a-3704 |
| list | `0x523d0` | `@@Ac` | month, day, year | - | asks | 58503a-3704 |
| list | `0x523d0` | `@@Ad` | latitude | `initial_position` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Ae` | longitude | `initial_position` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Af` | height, height type | `initial_position` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Ag` | mask angle | `mask_angle` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Ah` | select option | `satellite_select` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Aj` | xDOP type | `dop_kind` (engine) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Ak` | xDOP hysteresis | `xdop_hysteresis` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Al` | xDOP threshold | - | asks | 58503a-3704 |
| list | `0x523d0` | `@@Am` | constant, ignore list | `ignore_list` (engine) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Ao` | datum | - | asks | 58503a-3704 |
| list | `0x523d0` | `@@Aq` | ionospheric correction | `atmospheric_correction` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Ar` | fix algorithm | `fix_algorithm` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@At` | position hold | `position_hold` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Aw` | time mode | `time_base` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Ay` | pulse offset | `pulse_offset` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Az` | cable delay | `cable_delay` (holder) | asks | 58503a-3704 |
| list | `0x523d0` | `@@Bj` | mode | - | asks | 58503a-3704 |
| list | `0x523d0` | `@@Cg` | mode | - | asks | 58503a-3704 |
| list | `0x523d0` | `@@Cj` | no command row | - | sets | 58503a-3704 |
| list | `0x57be2` | `@@AB` | application type | `application` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@AD` | fix threshold, output threshold | `correction_thresholds` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Aa` | hours, minutes, seconds | - | asks | z3816a-4001 |
| list | `0x57be2` | `@@Ab` | sign, hours, minutes | - | asks | z3816a-4001 |
| list | `0x57be2` | `@@Ac` | month, day, year | - | asks | z3816a-4001 |
| list | `0x57be2` | `@@Ad` | latitude | `initial_position` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Ae` | longitude | `initial_position` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Af` | height, height type | `initial_position` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Ag` | mask angle | `mask_angle` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Ah` | select option | `satellite_select` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Aj` | xDOP type | `dop_kind` (engine) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Ak` | xDOP hysteresis | `xdop_hysteresis` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Al` | xDOP threshold | - | asks | z3816a-4001 |
| list | `0x57be2` | `@@Am` | constant, ignore list | `ignore_list` (engine) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Ao` | datum | - | asks | z3816a-4001 |
| list | `0x57be2` | `@@Aq` | ionospheric correction | `atmospheric_correction` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Ar` | fix algorithm | `fix_algorithm` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@At` | position hold | `position_hold` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Aw` | time mode | `time_base` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Ay` | pulse offset | `pulse_offset` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Az` | cable delay | `cable_delay` (holder) | asks | z3816a-4001 |
| list | `0x57be2` | `@@Bj` | mode | - | asks | z3816a-4001 |
| list | `0x57be2` | `@@Cg` | mode | - | asks | z3816a-4001 |
| list | `0x57c46` | `@@Bo` | mode | - | sets | z3816a-4001 |
| list | `0x57c46` | `@@Ta` | drift reference, setting, Hz per step | - | asks | z3816a-4001 |
| list | `0x58858` | `@@AB` | application type | `application` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@AD` | fix threshold, output threshold | `correction_thresholds` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Aa` | hours, minutes, seconds | - | asks | z3817a-3752 |
| list | `0x58858` | `@@Ab` | sign, hours, minutes | - | asks | z3817a-3752 |
| list | `0x58858` | `@@Ac` | month, day, year | - | asks | z3817a-3752 |
| list | `0x58858` | `@@Ad` | latitude | `initial_position` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Ae` | longitude | `initial_position` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Af` | height, height type | `initial_position` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Ag` | mask angle | `mask_angle` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Ah` | select option | `satellite_select` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Aj` | xDOP type | `dop_kind` (engine) | asks | z3817a-3752 |
| list | `0x58858` | `@@Ak` | xDOP hysteresis | `xdop_hysteresis` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Al` | xDOP threshold | - | asks | z3817a-3752 |
| list | `0x58858` | `@@Am` | constant, ignore list | `ignore_list` (engine) | asks | z3817a-3752 |
| list | `0x58858` | `@@Ao` | datum | - | asks | z3817a-3752 |
| list | `0x58858` | `@@Aq` | ionospheric correction | `atmospheric_correction` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Ar` | fix algorithm | `fix_algorithm` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@At` | position hold | `position_hold` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Aw` | time mode | `time_base` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Ay` | pulse offset | `pulse_offset` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Az` | cable delay | `cable_delay` (holder) | asks | z3817a-3752 |
| list | `0x58858` | `@@Bj` | mode | - | asks | z3817a-3752 |
| list | `0x58858` | `@@Cg` | mode | - | asks | z3817a-3752 |
| list | `0x59f90` | `@@AB` | application type | `application` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@AD` | fix threshold, output threshold | `correction_thresholds` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Aa` | hours, minutes, seconds | - | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Ab` | sign, hours, minutes | - | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Ac` | month, day, year | - | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Ad` | latitude | `initial_position` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Ae` | longitude | `initial_position` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Af` | height, height type | `initial_position` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Ag` | mask angle | `mask_angle` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Ah` | select option | `satellite_select` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Aj` | xDOP type | `dop_kind` (engine) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Ak` | xDOP hysteresis | `xdop_hysteresis` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Al` | xDOP threshold | - | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Am` | constant, ignore list | `ignore_list` (engine) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Ao` | datum | - | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Aq` | ionospheric correction | `atmospheric_correction` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Ar` | fix algorithm | `fix_algorithm` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@At` | position hold | `position_hold` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Aw` | time mode | `time_base` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Ay` | pulse offset | `pulse_offset` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Az` | cable delay | `cable_delay` (holder) | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Bj` | mode | - | asks | 58503b-1.01.04 |
| list | `0x59f90` | `@@Cg` | mode | - | asks | 58503b-1.01.04 |
| list | `0x59ff4` | `@@Bo` | mode | - | sets | 58503b-1.01.04 |
| list | `0x59ff4` | `@@Ta` | drift reference, setting, Hz per step | - | asks | 58503b-1.01.04 |
| list | `command_monitor_queries` | `$PFEC,GPzzz` | not spoken | - | sets | z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_diag_sequence` | script `GPS_SCRIPT_ENGINE_SELFTEST` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_diag_sequence` | script `GPS_SCRIPT_ENGINE_SELFTEST` | - | - | posts, refused | z3817a-3752 |
| sequence | `gps_diag_sequence` | step `GPS_STEP_LINK_RESET` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3817a-3752, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_init_sequence` | `$PFEC,GPset,M` | M elevation mask | `mask_angle` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_init_sequence` | `$PFEC,GPset,U` | U deleted satellites | `ignore_list` (engine) | sets | z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_init_sequence` | `$PFEC,GPset,t` | t 1PPS correction | `cable_delay` (holder), `pulse_offset` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_init_sequence` | `@@Ag` | mask angle | `mask_angle` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| sequence | `gps_init_sequence` | `@@Ag` | mask angle | `mask_angle` (holder) | sets, refused | z3817a-3752 |
| sequence | `gps_init_sequence` | `@@Am` | constant, ignore list | `ignore_list` (engine) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| sequence | `gps_init_sequence` | `@@Am` | constant, ignore list | `ignore_list` (engine) | sets, refused | z3817a-3752 |
| sequence | `gps_init_sequence` | `@@Aw` | time mode | `time_base` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| sequence | `gps_init_sequence` | `@@Aw` | time mode | `time_base` (holder) | sets, refused | z3817a-3752 |
| sequence | `gps_init_sequence` | `@@Az` | cable delay | `cable_delay` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| sequence | `gps_init_sequence` | `@@Az` | cable delay | `cable_delay` (holder) | sets, refused | z3817a-3752 |
| sequence | `gps_init_sequence` | script `0x4f` | - | - | posts | z3805a-3543b, z3801a-3543 |
| sequence | `gps_init_sequence` | script `0x5a` | - | - | posts | 58503a-3704 |
| sequence | `gps_init_sequence` | script `0x5b` | - | - | posts, refused | z3817a-3752 |
| sequence | `gps_init_sequence` | script `0x63` | - | - | posts | z3816a-4001, 58503b-1.01.04 |
| sequence | `gps_init_sequence` | script `GPS_SCRIPT_HOLD_AT_QUIET` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_init_sequence` | script `GPS_SCRIPT_HOLD_AT_QUIET` | - | - | posts, refused | z3817a-3752 |
| sequence | `gps_init_sequence` | script `GPS_SCRIPT_HOLD_AT` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_init_sequence` | script `GPS_SCRIPT_HOLD_SELECT` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_init_sequence` | script `GPS_SCRIPT_HOLD_SELECT` | - | - | posts, refused | z3817a-3752 |
| sequence | `gps_init_sequence` | script `GPS_SCRIPT_INIT` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_init_sequence` | script `GPS_SCRIPT_INIT` | - | - | posts, refused | z3817a-3752 |
| sequence | `gps_init_sequence` | step `GPS_STEP_STATUS_MONITOR` | - | - | posts | z3817a-3752 |
| sequence | `gps_init_sequence` | step `GPS_STEP_UTC_SELECT` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_leap_ack` | `@@Aw` | time mode | `time_base` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| sequence | `gps_leap_ack` | `@@Aw` | time mode | `time_base` (holder) | sets, refused | z3817a-3752 |
| sequence | `gps_leap_ack` | script `GPS_SCRIPT_UTC_SET` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| sequence | `gps_leap_ack` | script `GPS_SCRIPT_UTC_SET` | - | - | posts, refused | z3817a-3752 |
| sequence | `gps_leap_sequence` | `@@Bj` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| sequence | `gps_leap_sequence` | `@@Bj` | mode | - | sets, refused | z3817a-3752 |
| sequence | `gps_leap_sequence` | step `GPS_REQUEST_LEAP_SECOND_PENDING` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_selftest_run` | script `GPS_SCRIPT_ENGINE_SELFTEST` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| sequence | `gps_selftest_run` | script `GPS_SCRIPT_ENGINE_SELFTEST` | - | - | posts, refused | z3817a-3752 |
| sequence | `gps_selftest_run` | step `GPS_STEP_LINK_RESET` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3817a-3752, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| monitor | `command_monitor` | script `GPS_SCRIPT_OUTPUTS_ON` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| SCPI | `: (field 577 set)` | step `GPS_STEP_FIELD_577_SET` | - | - | posts, refused | z3817a-3752 |
| SCPI | `:DIAGnostic:GPSystem:DCXO` | `@@Ta` | drift reference, setting, Hz per step | - | sets | 58503b-1.01.04 |
| SCPI | `:DIAGnostic:GPSystem:DCXO` | step `GPS_REQUEST_DCXO` | - | - | posts | z3805a-1.01.03 |
| SCPI | `:DIAGnostic:GPSystem:POSition:HOLD:RAIM:STATe` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3805a-3543b, z3801a-3543 |
| SCPI | `:DIAGnostic:GPSystem:POSition:HOLD:RAIM:STATe` | script `GPS_SCRIPT_TRAIM` | - | - | posts | 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| SCPI | `:DIAGnostic:GPSystem:POSition:HOLD:RAIM:STATe` | script `GPS_SCRIPT_TRAIM` | - | - | posts, refused | z3817a-3752 |
| SCPI | `:DIAGnostic:GPSystem:POSition:HOLD:RAIM:THReshold` | `@@Bn` | rate, algorithm, alarm limit, pulse mode, not used | `raim_algorithm` (holder), `raim_alarm_limit` (holder), `pulse_mode` (holder) | sets | z3805a-3543b, z3801a-3543 |
| SCPI | `:DIAGnostic:GPSystem:POSition:HOLD:RAIM:THReshold` | script `GPS_SCRIPT_TRAIM` | - | - | posts | 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| SCPI | `:DIAGnostic:GPSystem:POSition:HOLD:RAIM:THReshold` | script `GPS_SCRIPT_TRAIM` | - | - | posts, refused | z3817a-3752 |
| SCPI | `:DIAGnostic:GPSystem:TRACking:LOG` | step `GPS_STEP_TRACKING_LOG` | - | - | posts | 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| SCPI | `:DIAGnostic:GPSystem:TRACking:LOG` | step `GPS_STEP_TRACKING_LOG` | - | - | posts, refused | z3817a-3752 |
| SCPI | `:DIAGnostic:REFerence:EXTernal:QUEStionable:HYSTeresis` | step `GPS_STEP_EXTERNAL_HYSTERESIS` | - | - | posts | z3815a-4010 |
| SCPI | `:DIAGnostic:REFerence:GPSystem:QUEStionable:HYSTeresis` | step `0x44` | - | - | posts | 58503a-3704 |
| SCPI | `:DIAGnostic:REFerence:GPSystem:QUEStionable:HYSTeresis` | step `GPS_STEP_GPS_HYSTERESIS` | - | - | posts | z3817a-3752, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| SCPI | `:DOUGlas:STATe` | script `GPS_SCRIPT_HOLD_RELEASE` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| SCPI | `:DOUGlas:STATe` | script `GPS_SCRIPT_HOLD_RELEASE` | - | - | posts, refused | z3817a-3752 |
| SCPI | `:DOUGlas:STATe (request)` | script `GPS_SCRIPT_HOLD_OFF` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| SCPI | `:DOUGlas:STATe (request)` | script `GPS_SCRIPT_HOLD_OFF` | - | - | posts, refused | z3817a-3752 |
| SCPI | `:SOURce:GPSystem:ADELay` | `$PFEC,GPset,t` | t 1PPS correction | `cable_delay` (holder), `pulse_offset` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| SCPI | `:SOURce:GPSystem:ADELay` | `@@Az` | cable delay | `cable_delay` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| SCPI | `:SOURce:GPSystem:ADELay` | `@@Az` | cable delay | `cable_delay` (holder) | sets, refused | z3817a-3752 |
| SCPI | `:SOURce:GPSystem:EMANgle` | `$PFEC,GPset,M` | M elevation mask | `mask_angle` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| SCPI | `:SOURce:GPSystem:EMANgle` | `@@Ag` | mask angle | `mask_angle` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| SCPI | `:SOURce:GPSystem:EMANgle` | `@@Ag` | mask angle | `mask_angle` (holder) | sets, refused | z3817a-3752 |
| SCPI | `:SOURce:GPSystem:INITial:DATE` | `@@Ac` | month, day, year | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| SCPI | `:SOURce:GPSystem:INITial:DATE` | `@@Ac` | month, day, year | - | sets, refused | z3817a-3752 |
| SCPI | `:SOURce:GPSystem:INITial:DATE` | script `GPS_SCRIPT_DATE_SET` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (height)` | `$PFEC,GPset,H` | H altitude | `held_position` (holder), `initial_position` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (height)` | `@@Af` | height, height type | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (height)` | `@@Af` | height, height type | `initial_position` (holder) | sets, refused | z3817a-3752 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (latitude)` | `@@Ad` | latitude | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (latitude)` | `@@Ad` | latitude | `initial_position` (holder) | sets, refused | z3817a-3752 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (latitude)` | script `GPS_SCRIPT_LATITUDE_SET` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (longitude)` | `@@Ae` | longitude | `initial_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (longitude)` | `@@Ae` | longitude | `initial_position` (holder) | sets, refused | z3817a-3752 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (longitude)` | script `GPS_SCRIPT_LONGITUDE_SET` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (request)` | step `GPS_STEP_67` | - | - | posts | z3805a-1.01.03 |
| SCPI | `:SOURce:GPSystem:INITial:POSition (step)` | step `GPS_STEP_FIELD_5C0_SET` | - | - | posts | 58503b-1.01.04 |
| SCPI | `:SOURce:GPSystem:INITial:TIME` | `@@Aa` | hours, minutes, seconds | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| SCPI | `:SOURce:GPSystem:INITial:TIME` | `@@Aa` | hours, minutes, seconds | - | sets, refused | z3817a-3752 |
| SCPI | `:SOURce:GPSystem:INITial:TIME` | script `GPS_SCRIPT_TIME_SET` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| SCPI | `:SOURce:GPSystem:POSition` | script `0x4f` | - | - | posts | z3805a-3543b, z3801a-3543 |
| SCPI | `:SOURce:GPSystem:POSition` | script `0x5a` | - | - | posts | 58503a-3704 |
| SCPI | `:SOURce:GPSystem:POSition` | script `0x5b` | - | - | posts, refused | z3817a-3752 |
| SCPI | `:SOURce:GPSystem:POSition` | script `0x63` | - | - | posts | z3816a-4001, 58503b-1.01.04 |
| SCPI | `:SOURce:GPSystem:POSition` | script `GPS_SCRIPT_HOLD_AT` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| SCPI | `:SOURce:GPSystem:SATellite:TRACking:IGNore` | `$PFEC,GPset,U` | U deleted satellites | `ignore_list` (engine) | sets | z3815a-4010, z3805a-1.01.03 |
| SCPI | `:SOURce:GPSystem:SATellite:TRACking:IGNore` | `@@Am` | constant, ignore list | `ignore_list` (engine) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| SCPI | `:SOURce:GPSystem:SATellite:TRACking:IGNore` | `@@Am` | constant, ignore list | `ignore_list` (engine) | sets, refused | z3817a-3752 |
| SCPI | `:SYSTem:PRINt` | step `GPS_STEP_STATUS_SNAPSHOT` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3817a-3752, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `avg` | step `GPS_STEP_AVERAGE` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `avg` | step `GPS_STEP_AVERAGE` | - | - | posts, refused | z3817a-3752 |
| console | `clr_avg` | step `GPS_STEP_AVERAGE_RESET` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `clr_avg` | step `GPS_STEP_AVERAGE_RESET` | - | - | posts, refused | z3817a-3752 |
| console | `eman` | `$PFEC,GPset,M` | M elevation mask | `mask_angle` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| console | `eman` | `@@Ag` | mask angle | `mask_angle` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `eman` | `@@Ag` | mask angle | `mask_angle` (holder) | sets, refused | z3817a-3752 |
| console | `ext_msg_rate` | `@@Bk` | rate | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `ext_msg_rate` | `@@Bk` | rate | - | sets, refused | z3817a-3752 |
| console | `ext_msg_rate` | step `GPS_REQUEST_POSITION_EXTENSION` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| console | `gps_cable_dly` | `$PFEC,GPset,t` | t 1PPS correction | `cable_delay` (holder), `pulse_offset` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| console | `gps_cable_dly` | `@@Az` | cable delay | `cable_delay` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `gps_cable_dly` | `@@Az` | cable delay | `cable_delay` (holder) | sets, refused | z3817a-3752 |
| console | `gps_change` | any request | - | - | any request, as set | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `gps_change` | any request | - | - | any request, as set, refused | z3817a-3752 |
| console | `gps_date` | `@@Ac` | month, day, year | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `gps_date` | `@@Ac` | month, day, year | - | sets, refused | z3817a-3752 |
| console | `gps_date` | script `GPS_SCRIPT_DATE_SET` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| console | `gps_ph` | `$PFEC,GPset,Z` | Z observation point mode | `position_hold` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| console | `gps_ph` | `@@At` | position hold | `position_hold` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `gps_ph` | `@@At` | position hold | `position_hold` (holder) | sets, refused | z3817a-3752 |
| console | `gps_php` | `$GPGLL` | latitude, north or south, longitude, east or west, null | `held_position` (holder), `initial_position` (holder) | sets | z3815a-4010, z3805a-1.01.03 |
| console | `gps_php` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `gps_php` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | sets, refused | z3817a-3752 |
| console | `gps_query` | any request | - | - | any request, as a query | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `gps_query` | any request | - | - | any request, as a query, refused | z3817a-3752 |
| console | `gps_query_all` | script `GPS_SCRIPT_QUERY_SETTINGS` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `gps_query_all` | script `GPS_SCRIPT_QUERY_SETTINGS` | - | - | posts, refused | z3817a-3752 |
| console | `gps_time` | `@@Aa` | hours, minutes, seconds | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `gps_time` | `@@Aa` | hours, minutes, seconds | - | sets, refused | z3817a-3752 |
| console | `gps_time` | script `GPS_SCRIPT_TIME_SET` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| console | `init_gps` | script `GPS_SCRIPT_INIT` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `init_gps` | script `GPS_SCRIPT_INIT` | - | - | posts, refused | z3817a-3752 |
| console | `master_reset` | script `GPS_SCRIPT_INIT_DEFAULTS` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `master_reset` | script `GPS_SCRIPT_INIT_DEFAULTS` | - | - | posts, refused | z3817a-3752 |
| console | `pr_1pps` | step `GPS_STEP_PRINT_PPS` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3815a-4010 |
| console | `pr_1pps` | step `GPS_STEP_PRINT_PPS` | - | - | posts, refused | z3817a-3752 |
| console | `pr_avg` | step `GPS_STEP_PRINT_AVERAGE` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `pr_avg` | step `GPS_STEP_PRINT_AVERAGE` | - | - | posts, refused | z3817a-3752 |
| console | `pr_gps_id` | step `GPS_STEP_PRINT_ID` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `pr_gps_id` | step `GPS_STEP_PRINT_ID` | - | - | posts, refused | z3817a-3752 |
| console | `pr_gps_istate` | step `GPS_STEP_PRINT_INSTRUMENT_STATE` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `pr_gps_istate` | step `GPS_STEP_PRINT_INSTRUMENT_STATE` | - | - | posts, refused | z3817a-3752 |
| console | `pr_satview` | step `GPS_STEP_PRINT_PPS` | - | - | posts | 58503b-1.01.04 |
| console | `pr_satview` | step `GPS_STEP_PRINT_SATELLITE_VIEW` | - | - | posts | z3816a-4001, z3805a-1.01.03 |
| console | `pr_time_raim` | step `GPS_STEP_PRINT_TIME_RAIM` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3817a-3752, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `print_bc` | step `GPS_STEP_PRINT_BEST_COMBINATIONS` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3817a-3752, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `print_ext_msg` | step `GPS_STEP_PRINT_EXTENSION` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `print_ext_msg` | step `GPS_STEP_PRINT_EXTENSION` | - | - | posts, refused | z3817a-3752 |
| console | `print_stat` | step `GPS_STEP_PRINT_STATUS` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3817a-3752, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `print_vis` | step `GPS_STEP_PRINT_VISIBILITY` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3817a-3752, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `q_eman` | `@@Ag` | mask angle | `mask_angle` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `q_eman` | `@@Ag` | mask angle | `mask_angle` (holder) | asks, refused | z3817a-3752 |
| console | `q_eman` | step `GPS_REQUEST_MASK_ANGLE` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| console | `q_gps_cable_dly` | `@@Az` | cable delay | `cable_delay` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `q_gps_cable_dly` | `@@Az` | cable delay | `cable_delay` (holder) | asks, refused | z3817a-3752 |
| console | `q_gps_cable_dly` | step `GPS_REQUEST_CABLE_DELAY` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| console | `q_gps_php` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | asks | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `q_gps_php` | `@@As` | latitude, longitude, height, height type | `held_position` (holder) | asks, refused | z3817a-3752 |
| console | `q_gps_php` | step `GPS_REQUEST_POSITION_HOLD_POSITION` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| console | `quiet_status` | script `GPS_SCRIPT_OUTPUTS_OFF` | - | - | posts | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04, z3815a-4010, z3805a-1.01.03 |
| console | `quiet_status` | script `GPS_SCRIPT_OUTPUTS_OFF` | - | - | posts, refused | z3817a-3752 |
| console | `stat_rate` | `@@Ba` | rate | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `stat_rate` | `@@Ba` | rate | - | sets, refused | z3817a-3752 |
| console | `stat_rate` | step `GPS_REQUEST_POSITION_STATUS` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| console | `vis_stat_rate` | `@@Bb` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `vis_stat_rate` | `@@Bb` | mode | - | sets, refused | z3817a-3752 |
| console | `vis_stat_rate` | step `GPS_REQUEST_VISIBILITY` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
| console | `xdop_stat_rate` | `@@Bc` | mode | - | sets | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 |
| console | `xdop_stat_rate` | `@@Bc` | mode | - | sets, refused | z3817a-3752 |
| console | `xdop_stat_rate` | step `GPS_REQUEST_DOP_TABLE` | - | - | posts | z3815a-4010, z3805a-1.01.03 |
<!-- end gps_fields.py -->

## The fields

`gps-fields.tsv` has a row for every field of every message the engine
model of `crates/smartclock-gps` speaks, command and response: its
offset from the frame's first `@`, its length, and for a field
repeated by channel or satellite the count and the stride; for a
field that is part of a byte, its bits; the manual
and page that give it; the images that read it, or for a command
field set it; the images that compare it with the command sent; what
the images that read it use it for; where the model gets it; the
value the manual gives the field for not known, where it gives one;
and the fields of a record behind it.  The
rows cover a message's
data alone.  The `@@` and ID before it and the checksum, CR and LF
after it are every message's and have no row, and a message with no
data has none.

One byte is split by bit: the receiver status of `@@Ba` and `@@Ea`,
which the manual lays out as eight flags (VP pp. 73 and 126) and of
which the images use one.  Each flag has a row at the byte's offset,
its bits column naming the bit, 7 the most significant; a run of bits
would be written highest to lowest, `6-4`.  Every other row is whole
bytes, its bits `-`, the channel status flags among them: those the
images use whole or not at all.

`tools/firmware/gps_fields.py` holds the table to the images
(`make check-gps-fields`; `make gps-fields` rewrites the images,
compared, use and fields columns, the tables below and the crate's
`IMAGE_USES`).  Its docstring is the
specification; in short:

- **Read by is measured.**  Each decoder of an image's message table
  runs in the image's own ROM on a message of the table's length, and
  the bytes of the message it reads are noted.  A read is a read
  whatever becomes of the byte: this is what a decoder copies out, not
  what the receiver then uses, which is the use.  The 58503A 3704,
  the Z3817A, the Z3816A 4001 and the 58503B 1.01.04 decode `@@Ai`
  and the URA of the extension messages by their channel count, so each message is
  decoded with the count the image's own code sets, six or eight
  ("Six or eight channels").
- **Use is what becomes of a field read**, the strongest of what its
  readers do with it:
  - *control*: it reaches the loop, a holdover or lock decision, the
    time or 1PPS handling, an alarm or a status register;
  - *reported*: it reaches a SCPI reply, the status screen of
    `:SYSTem:PRINt?`, the diagnostic log or the 58503A's front panel;
  - *console*: only a console word's report shows it;
  - *stored*: nothing is found to read where it is stored.
- **Where a field is stored is measured**: its bytes are flipped, of a
  row of bits those bits alone, the decoders run, and the bytes of RAM
  that change are its stores.
- **Who reads a store is a scan of the image's instructions**, from
  each decoder's record and every absolute address among the stores.
  Where an address leaves the scan's sight, indexed, stepped, passed
  on or held in a ROM table, the function is taken to reach every
  field stored from there to the end of the record.  The decoders' run
  checks the scan: a function that reads a store while they run, and
  that the scan has not, is a reader too.
- **What a reader does with a field is by hand**:
  `gps-field-uses.tsv` gives each function a class, or none where it
  does nothing with the field, for all the fields it reads or for
  those a row names, and the reading of the rewritten C behind it,
  with the functions it rests on.  The tool fails on a reader no row
  covers, a row that covers nothing and a function cited that an image
  lacks.  It cannot check the reading.
- **What the use can miss.**  A store read only through a pointer kept
  in RAM has no reader, and its field comes out stored.  The scan
  finds the functions that read a store, not the bits of it they
  test, so a function is classed whole for a field unless the hand
  table says otherwise.  It does for the receiver status, whose rows
  all have the one store and the same readers: the survey averages by
  the 3D fix bit, the status screen tests that bit of its copy, and
  the other seven, the position propagate bit among them, only the
  console's reports print.  It does too for a
  store that takes bits from several fields, as the Z3817A's
  `gps.engine` does.  A use more than one call from the reader is the reading's to
  follow.  The run covers the decoders alone, no other task.
- **Compared is measured**: an image's `gps_response_match` runs on
  each response with a command of the same bytes, and the bytes of the
  response it reads are noted.  It compares the data and the trailer
  of the responses the table marks and nothing of `@@Aa`, `@@Ac` or
  a `@@B` or `@@E` message.
- **Set by is every path** ("Every path to a setting"): an image's
  script and list steps, its sequences', monitors', SCPI descriptors'
  and console words' requests, of mode 0 or 2, that the GPS task
  takes.  The start-up sequence sends the mask angle, the cable delay
  and the satellites to ignore through `gpsx_send`, `@@Ag`, `@@Az` and
  `@@Am` on an Oncore, `set,M`, `set,t` and `set,U` on a Furuno, as
  `:GPS:EMANgle`, `:GPS:ADELay` and `:GPS:SATellite:TRACking:IGNore`
  do.  The console's `gps_change`, which sends whatever it is given,
  sets nothing here.  A query sends no field.  The table's images are
  the eight whose reads it measures; the crate's `IMAGE_SETS` and
  `IMAGE_HOLDS` are of every image's paths.
- **A message's rows tile its data**, every byte once, and end where
  the images' tables frame the message.  Rows share a byte only as
  bits of it: they must have the same offset, length, count and
  stride and between them give each of the eight bits once, and then
  stand as one field in the tiling.  The crate's tests hold the same
  rows, bits and all, to its own table of lengths.
- **A record's fields are named.**  `RecordField` of
  `crates/smartclock-gps/src/record/field.rs` has a member for each
  thing a provider of records supplies or does not, with its path in a
  record; a `record.` term of the engine column names the member whose
  path it is or goes on from, and the fields column lists a row's.  The
  members behind the rows some image uses as control or reported are
  the crate's `IMAGE_USES`, written there by the tool and held by the
  check.
- **A provider declares what it fills.**  Its `Declaration` gives its
  name, the fields it fills and the engine's settings it acts on, and its tests
  hold it: what `IMAGE_USES` has that it does not fill must be excused
  it by a row of `gps-field-exceptions.tsv`, which is the owner's alone
  to add to; a fill from data made to give every field a
  value must change every field declared and no other, seen against
  the crate's `UNFILLED`, an empty record whose self-test fails, so
  that a fill of a pass shows.  The vectors' fake receiver, the
  crate's `source::fake_receiver`, and the u-blox crate declare
  theirs, and both fill all the images use but one field, the u-blox
  crate's almanac from
  `RXM-SFRBX` among them, and the u-blox crate the Time RAIM solution
  as well.  The one is the satellites Time RAIM isolated, which the
  Z3815A's status screen shows from `rrm`: the owner granted both a
  row for it (2026-11-16), the fake receiver's sky having no bad
  satellite to isolate and `TIM-TP` not saying which a receiver removed.
  The part of a second, which the 58503B 1.01.04 gives in
  `:DIAGnostic:GPSystem:TIME?`, is where in its second the epoch lies:
  tests of a real VP (eight channels, software 8.8) had `@@Ea`'s
  nonzero while it ran, in position hold and not tracking alike,
  climbing about 13 us each second, and zero while it was idle.  The
  u-blox crate gives how far the epoch, `NAV-TIMEGPS`'s `iTOW` plus
  `fTOW`, lies after the second its time is rounded to, the nearest,
  and zero where it lies before it, so that the second is the same as
  without it: measurements of a NEO-M8T at one epoch a second put
  `fTOW` between -464 and +294 us, negative in about three epochs of
  five, so the part given understates the epoch's place by at most
  about 0.5 ms and is never negative, as a VP's is not.  The fake
  receiver's is its holder's, on the second unless the holder puts it
  elsewhere.  The
  u-blox crate writes the solution as unknown, the manual's value for
  not known, `TIM-TP` giving no RAIM result or alarm, and the owner
  granted it a row for that too (2026-11-16).  A solution of unknown
  is taken as none when a fill is seen, so writing it is not filling
  it.  Both exceptions tables, this and the settings' below,
  are for the providers this repository carries: a provider kept
  elsewhere keeps tables of its own and gives their text to
  `Declaration::shortfall`, `Declaration::unacted` and
  `Declaration::needless`, and
  shows its fills against the same `UNFILLED`.  Both fill the self-test as a pass, neither having a
  part to fail.  The fake receiver's Time RAIM result is its sky's:
  eight satellites, the solution good and a bad one isolable, and with the
  antenna off unknown and neither.  The u-blox crate's is `TIM-TP`'s
  `raim` (UBX-13003221 R28, p. 433), which says only whether the
  receiver's (T)RAIM is active; what a record makes of that is the
  crate's reading, in its documentation: whether a bad satellite can
  be detected, with the solution always unknown, the message giving
  no RAIM result or alarm.
- **A record's Time RAIM result goes no further than the model's
  own.**  With Time RAIM off, the alarm limit too low for the
  satellites tracked or none tracked, the solution is unknown and
  nothing can be detected (VP pp. 105 and 106), whatever the record
  has: a record knows neither the limit nor the mask, the ignore
  list and the idle mode that say which satellites the model tracks.
  Else the solution is the record's, and what can be done the less of
  the record's and the model's.  The model checks no time solution
  itself: a record with no result gives the solution unknown and
  neither detection nor isolation possible, in `@@Bn` and `@@En` as
  in `rrm`, the model's count of the satellites tracked being a bound
  on a record's result and not a result.  An image's `raim_monitor`
  is then inactive ("Time RAIM").  The 1PPS control mode 3, the pulse
  on only while Time RAIM confirms the time solution (VP p. 102),
  which no image sets, has no pulse on a solution unknown:
  `Engine::pulsing` and the pulse status of `@@Bn` and `@@En` are off.
  The manual gives no Time RAIM status for the algorithm off; tests of
  a real VP (eight channels, software 8.8) with it off read 2 for both
  statuses in `@@En`, in position hold and out of it.  In position
  hold with Time RAIM on, the same VP with its antenna disconnected
  read the solution status 2, not an alarm, within a second, for as
  long as it was off, its 1 PPS on throughout, and 0 again seven
  seconds after it was reconnected; the model, tracking none, sends 2
  while none is heard and the record's result again as soon as
  enough are, without the delay.  That test did not capture the pulse
  status or the count of satellites tracked.
- **A self-test tells the record's faults.**  A record names the parts
  a self-test would fail and the channels whose correlation would, and
  the model sets the bits the message has for them: `@@Ca`'s (VP
  p. 108), a VP's `@@Fa` (VP p. 143) or a UT Plus's (UT p. 6.43).  A
  part the manual gives two tests, a VP's RAM and ROM, fails both: a
  record has one fault for the RAM and one for the ROM, not one for
  each of a VP's bits, and that stays.  A part an engine has no test
  of sets nothing.
- **A self-test answers six seconds after its command.**  The manual
  gives it "up to ten seconds" (VP p. 107); two captures of a real VP
  had `@@Ca` answered 5.2 and 7.1 seconds after it was sent, and the
  model takes a time between them.
- **`@@Ta` is a VP's DCXO record.**  It is in no manual; the VP's
  firmware gives it
  ([oncore-vp's `docs/memory-map.md`](https://github.com/charlieh0tel/oncore-vp/blob/main/docs/memory-map.md),
  "Learned oscillator offset" and "QSPI devices").  Command and
  response carry the same five bytes: the drift reference, a word in Hz
  at L1; the setting of the DCXO that tunes the engine's reference, a
  byte; and Hz at L1 per step of it, a word.  The engine takes all
  three only if each word is below `0x8000` and the byte below `0xd8`,
  else none, so all five `0xff` asks, and answers with its record
  either way.  It saves a set at once, its EEPROM's default being
  20625, `0x67` and 350, and once a power-up, after more than ten
  steady fixes, updates the record from the drift it measures and
  saves it.  The 58503B 1.01.04 sets the three by
  `:DIAGnostic:GPSystem:DCXO`, clamped to 32767, 215 and 65535
  (`scpi_param_DIAGnostic_GPSystem_DCXO`, `0x446cc`), so a step above
  32767 is sent and the whole set ignored.  It and the Z3816A 4001 ask
  for the record and decode it to `gps.dcxo_drift_reference`,
  `dcxo_setting` and `dcxo_hz_per_step` (`0x101746` / `0x101422` on),
  which the instrument state page prints as `Offs`, `Warp` and `Step`
  and the 58503B's `:DIAGnostic:GPSystem:DCXO?` returns, -230 while
  all three are 0; both send it to a VP alone.  The model takes and
  answers it so, from the defaults at power-up and after `@@Cf`, so
  that query answers 20625, 103 and 350 until something sets them.
  It has no DCXO to tune and does not trim, and keeps the record
  through a power cycle no more than it keeps the other settings
  (`saved.rs`); a VP keeps it in EEPROM.
- **Every field of a message the model speaks is the record's, the
  model's own state or the manual's value for not known.**  A record
  has all nine tracking modes (VP p. 72), each satellite's momentum
  alert, anti-spoof, inaccurate and parity error flags (VP p. 73) and
  its URA, and for an extension the magnetic variation, the velocity
  along each axis, the age of the differential data and the solution's
  matrix, clock bias and oscillator offset (VP pp. 97 and 98).  Each
  is typed as the manual has it: the variation, the velocities and
  the clock bias signed and sent within the manual's ranges, the age
  and the oscillator offset unsigned, a URA an index of 0 to 15 or
  none.  The matrix's elements are signed by our reading alone:
  the manual gives them two bytes and a resolution, and no range or
  sign (VP p. 98).  The manual has the oscillator offset as "0 to 65535 (in
  m/s)" (VP p. 98), and a record has it unsigned too.  The
  ECEF position is sent in position hold as out of it, the manual
  making no exception.  What a record lacks goes out as zero, the
  manual giving no other value, but for a channel's URA: with none
  decoded, or no satellite on the channel, it is 63 (VP p. 98), and
  those are the two rows the lists below keep.  A Time RAIM status's
  pulse rate is one a second, the model's own: the manual has no
  command that sets it (VP pp. 104 and 105).
- **A command is the engine's to act on, or its holder's.**  The acts
  column, made by the tool from the engine column's terms, gives each
  command field one of three classes.  *engine*: what the field
  changes is in the bytes the model builds, and the model does it
  (`honored`).  *holder*: it changes how a receiver tracks, fixes or
  puts out its pulse, which a record shows and the model cannot; the
  model keeps the value in the field of `Engine::settings()` the term
  names (`held:`), answers with it, and returns a change event for
  whatever holds the model to apply.  *gap*: neither, a term `stored`,
  `echoed` or `ignored`.  A field can be both the first two: position
  hold changes the position the model reports and is the receiver's
  fix mode besides.  So with all Time RAIM's setup (`@@Bn` and
  `@@En`, VP pp. 104 and 140), `raim_algorithm` and
  `raim_alarm_limit` beside `pulse_mode`: the model reports the
  solution unknown and neither detection nor isolation possible with
  the algorithm off, and with it on what can be done, of what a
  record's result says can be, by the limit and the satellites
  tracked (VP pp. 103, 105 and 106), and
  whether a receiver checks its time solution, and against what
  limit, is its holder's to set.  Two engine fields are in the `Settings` all the
  same (`given:`).  One is the kind of DOP `@@Aj` asks for,
  `dop_kind`: the model acts on it, sending a record's xDOP table of
  another kind as none (VP pp. 34 and 77), and whatever makes that
  table has to know which kind to make.  The other is the satellites
  `@@Am` says to ignore, `ignore_list`: the model acts on it, putting
  none of them on a channel and marking each removed in `@@Bb` (VP
  pp. 41, 42 and 75), and whatever chooses the satellites a record is
  made from may leave them out.  Each has its change event as the
  rest have.  Every field of the `Settings` is named by some row, the
  check holds.  The settings the rows of what some image's path sets
  hold or give are the crate's `IMAGE_SETS`, written by the tool as
  `IMAGE_USES` is, and those they hold its `IMAGE_HOLDS`; `dop_kind`
  and `ignore_list`, given and not held, are of the first and not the
  second, and no provider is held to either.  A provider's
  `Declaration` gives the settings it acts on, and its test
  holds that each of `IMAGE_HOLDS` is one of those or has a row of
  `gps-setting-exceptions.tsv`, one for each setting it is excused
  with the reason, and that no row is for nothing:
  `Declaration::unacted` and `Declaration::needless` are empty, so a
  row goes when its setting is
  acted on or no image's holder is to act on it any longer.  A
  provider may act on more
  than the images set; that needs no row and fails nothing.  A row
  names a setting by its field of the `Settings`, and is the owner's
  to grant.  The
  vectors' fake receiver acts on position hold and the position to
  hold: held, its record is at that position with a fix of time alone
  and its receiver holding (VP pp. 56 and 73).  A record carries the
  receiver's mode, navigating, holding or unknown, apart from its fix
  (`Record::receiver_mode`): the fake receiver's is the one the
  engine's settings give, and the u-blox crate's is `NAV-PVT`'s, kept
  through a loss of the fix.  An engine reports position hold by it
  only from a source whose receiver is commanded ("Report position
  hold by the source").  It and the u-blox crate act on the mask angle
  and the satellites to ignore: their records mark not used the satellites
  below the mask, at or above it being within it as the model takes
  it, and those ignored (`Settings::leave_out`; VP pp. 28 and 42),
  their fix and DOPs left as their source has them.  Whoever makes the
  pulse acts on the pulse settings, the crate's `PULSE_SETTINGS`:
  `@@Az`'s cable delay and `@@Ay`'s offset, which move the 1 PPS alone
  (VP pp. 66 and 68), and `@@Bn`'s 1PPS control mode, which only turns
  it on or off (VP p. 102).  The models say whether the pulse is on
  this second by the mode (`Engine::pulsing`, and the Furuno model's
  by GT p. 47), as their Time RAIM message or `tps` reports it, and
  `Engine::tracking` whether the Oncore tracks a satellite, the
  mode's own condition, so whoever makes the pulse gates it by the
  model's rule and does not copy it.  A `Declaration` says whether its provider
  makes the pulse; one that does is held to them, one that does not
  to none of them, and a row excusing it one is needless.  Neither the
  fake receiver nor the u-blox crate makes a pulse, a record carrying
  none: where the holder puts out a receiver's pulse, the receiver makes it
  and the holder shifts it, and where a pulse is timed from records,
  what times it acts.  The fake receiver is excused the rest, having
  no search, choice of satellites or 2D fix for them to change, and for
  Time RAIM one result, the same every second, with no time solution
  checked.  The u-blox crate is excused the rest: each would be a
  configuration sent to the receiver, and the crate only reads one,
  Time RAIM's setup with the rest, the receiver's own being what it
  reports.
- **What the model does of its own for a command.**  `@@Aa` and
  `@@Ac` set its clocks unless the record tells the time: an Oncore
  tracking a satellite ignores them (VP pp. 5 and 13), and a record
  that tells the time is the model's satellite.  So a record's time
  always stands, and the commands count only from power-up to the
  first record with a time, and through a record that loses it.  A
  value out of the manual's range sets nothing (VP pp. 6 and 14).  A
  VP model has two clocks, as two tests of a real VP (software 8.8,
  no antenna) showed.  One, which `@@Aa` and `@@Ac` answer with and
  set, always counts a second each second, or is the record's time
  when it has one.  The other is the position status's date and time
  (`@@Ea`/`@@Ba`, VP p. 71), and Time RAIM's next pulse a second after
  it.  Fixing, it is the first: with no satellites the VP's `@@Ea`
  counted in step with its `@@Aa`.  Idle, it stands at the time the
  VP went idle, by `@@Cf` (VP p. 118), `@@Cg` 0 or a self-test, its
  date kept, while the first counts on; `@@Ac` sets both to 12:00:00
  on the date (VP p. 13) and `@@Aa` the time of both (VP p. 5), and
  it stands at what they set.  That `@@Cg` 0 and a self-test leave
  it standing as `@@Cf` does is untested.  It stands through a
  record's time too: an idle model given a timed record is its
  holder's doing, a real idle VP tracking nothing, and the label the
  record's offset of GPS time from UTC then puts on the standing time
  is not measured.  An idle position status is otherwise
  the last kept while fixing.  A VP cleared with no backup power
  comes up idle at 1997-01-01 12:00:00 and stands there; VP p. 5
  gives the 12:00:00 and p. 13 leaves the date to the firmware.  The
  counting clock's value before `@@Aa` or `@@Ac` sets it was out of
  range on the VP tested (hour 64, year 2054); the model starts it at
  the power-up time instead.  With that clock out of range, `@@Cf`
  took the status time from 2026-01-01 12:00:44 to 12:00:00 of the
  same day: a VP may fall back to 12:00:00 on January 1 of the year
  it has when its clock is not valid, which the model, its clock
  always valid, does not do.  Both clocks are read with GPS less UTC
  as zero until a record gives the offset, so `@@Aw`'s GPS time and
  UTC read alike.  A UT Plus model is always fixing, so has in effect
  the one clock, at 12:00:00 on the day GPS time starts, running,
  until a capture of one says otherwise; its `@@Ac` sets the date
  alone.  Its `@@Ag` mask angle is 0 at power-up and after `@@Cf`
  (UT p. 6.21), where a VP's is 10 (VP p. 27).  The position `@@Ad`, `@@Ae` and `@@Af` give to
  start from is the one reported while the record has none (VP
  pp. 17, 21 and 25).  `@@Bc` and `@@Bd` in mode 1 are sent again in
  each second their data differs from what was last sent (VP pp. 77
  and 79).  `@@Bj` is polled only (VP p. 94), so its mode asks
  nothing more.  `@@Ci` 1 and 2 switch the port to NMEA and to Loran
  (VP pp. 120 and 121), neither of which the model speaks: it keeps
  the value in `output_format`, returns the change event and goes on
  in binary, sending and taking as before.  Another format is the
  holder's to speak or to pass over.  The images send `@@Ci` 0, which
  the manual does not define and the model keeps nothing for.
- **A satellite `@@Am` ignores is `@@Bb`'s removed** (VP p. 75), and
  **a fix a record gives as propagated** sets the receiver status's
  position propagate bit with a DOP of zero (VP pp. 70, 72 and 73; UT
  p. 6.20).
- **The Furuno images' sentences have rows by field.**  The engine of
  the Z3815A 4010 and of the Z3805A 1.01.03 speaks NMEA with Furuno's
  sentences, which the Furuno model (`engine::furuno`) speaks, and
  their rows, manual `GT` (the GT-8031's specification), count fields,
  not bytes: a row's offset is the field's index as the images number
  it, the address's fields first, and its length one field.  They tile
  each sentence's fields after the address, a response's to the end
  each image's table counts (`0x5e32a`, `0x54dee`); `set`'s and
  `int`'s are by parameter, each at field 2, where the images send it,
  the parameters coming in any order.  Each image's tables and records
  are where its exported C's globals and its `check-layout.c` place
  them.  What each reads of each is measured the same way: each
  field's decoder of the image's table is called with the field and its
  place, the commit last, as `nmea_sentence_decode` calls them, on a
  second of the model's sentences, and a field read is one whose
  characters or ending NUL a decoder reads.  Where a field is stored is
  where RAM differs after the second is decoded again with the field
  changed, each digit's lowest bit, each hemisphere, sign or status
  letter, `anc`'s healths and `acc`'s accuracies, each across the 6
  above which the 1.01.03 marks a satellite, in turn, the framer's
  record left out.
  That is done on a second of the model's sentences and again on the
  same second with `tps`'s leap second due, at the end of the month,
  which in the first is a year off and is due in none of its changes
  (`nmea_leap_second_due`): only then does a change to the leap
  second, or to what decides whether it is due, change what the image
  keeps of a leap second pending.  The commits copy the fields into
  the 58503A's records, and their
  readers are the scan's, the walks running to the end of a field of
  the `gps` record as `check-layout.c` places it.  The decoding and
  committing functions of `gps_nmea.c` are not readers, but
  `nmea_position_message`, the 58503A's `oncore_position_message`,
  which the 1.01.03 keeps under that name.  A measure is blind to what
  a commit does itself: the 1.01.03's `tst` commit takes the engine's
  model from its software (`0x53c12`), which none of the field's
  changes makes another, so its program and version come out as only
  the console shows them.
  `gps_periodic_send`, which `tps`'s commit calls to send the engine a
  sentence, and `psos_mode` return at once.  The run's state is the
  record as `gps_init` clears it, the receiver on GPS time, so that
  `tps`'s date, the engine on UTC, is stored as its time ("In every
  image") and read only to decide whether the leap second is due.
  What the image compares is `gps_response_match` asked about each
  parameter of `set`, `GLL` and `rrs`, with the position held, and a
  field compared is one it reads whole.  What it sets is the sentences
  of mode 0 or 2 its paths send ("Every path to a setting"), the
  Oncore's requests translated first, a parameter of `set` or `int` by
  its letter or name.

What the decoders skip: `@@Am`'s first byte; each line's CR LF in
`@@Cj`, of which they read the text alone; and in `@@Bk`, on the 58503A
3704, the Z3817A, the Z3816A 4001 and the 58503B 1.01.04, everything
after the seventh matrix element ("The extension messages").  Of the
public images only the Z3816A and the 58503B decode `@@Ap`, `@@Bo`,
`@@Gj` and `@@Ta`, and the `@@Sz` decoders of the Z3817A, the Z3816A
and the 58503B read nothing.

The gaps are the work list: a response field some image uses, as
control or reported, or compares, that the model sends as zero, a
constant of its own or the manual's value for unknown, and a command
field some image sets whose class is gap.  The first table
is those response fields, with the functions whose use puts them
there.  The second and third are such fields that the images only
show on the console and only store, kept in sight and off the work
list.  The fourth is the command fields.  The last is no gap list:
every command field, with who acts on it.

<!-- gps_fields.py gaps -->
| Message | Field | Bytes | Use | By | The engine sends |
|---|---|---|---|---|---|

| Message | Field | Bytes | Console only | The engine sends |
|---|---|---|---|---|
| `@@Bk` | channel URA | 36-41, 6 x 1 | console: every Oncore image | unknown: no URA decoded, or no satellite on the channel |
| `@@Ek` | channel URA | 36-43, 8 x 1 | console: 58503a-3704, z3817a-3752, z3816a-4001, 58503b-1.01.04 | unknown: no URA decoded, or no satellite on the channel |
| `@@Gj` | UTC offset fraction | 11-14 | console: z3816a-4001, 58503b-1.01.04 | zero |
| `$PFEC,GPacc` | accuracies | field 2 | console: z3805a-1.01.03 | unknown: no URA decoded, or no satellite in the record |

| Message | Field | Bytes | Stored only | The engine sends |
|---|---|---|---|---|
| `@@Ap` | semi-major axis integer | 5-7 | stored: z3816a-4001, 58503b-1.01.04 | constant: WGS-84, whatever the datum |
| `@@Ap` | semi-major axis fraction | 8-9 | stored: z3816a-4001, 58503b-1.01.04 | constant: WGS-84, whatever the datum |
| `@@Ap` | inverse flattening integer | 10-11 | stored: z3816a-4001, 58503b-1.01.04 | constant: WGS-84, whatever the datum |
| `@@Ap` | inverse flattening fraction | 12-15 | stored: z3816a-4001, 58503b-1.01.04 | constant: WGS-84, whatever the datum |
| `@@Ap` | delta X | 16-17 | stored: z3816a-4001, 58503b-1.01.04 | zero |
| `@@Ap` | delta Y | 18-19 | stored: z3816a-4001, 58503b-1.01.04 | zero |
| `@@Ap` | delta Z | 20-21 | stored: z3816a-4001, 58503b-1.01.04 | zero |
| `$PFEC,GPssd` | E not known | field 4 | stored: z3805a-1.01.03 | constant: made up, the GT-8031 has none |

| Command | Field | Set by | The engine has it |
|---|---|---|---|

| Command | Field | Set by | Who acts | How |
|---|---|---|---|---|
| `@@Aa` | hours | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored: while the record tells no time |
| `@@Aa` | minutes | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored: while the record tells no time |
| `@@Aa` | seconds | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored: while the record tells no time |
| `@@Ab` | sign | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Ab` | hours | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Ab` | minutes | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@AB` | application type | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `application` |
| `@@Ac` | month | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored: while the record tells no time |
| `@@Ac` | day | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored: while the record tells no time |
| `@@Ac` | year | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored: while the record tells no time |
| `@@AC` | HDOP threshold | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `hdop_threshold` |
| `@@Ad` | latitude | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored: reported while the record has no position; `initial_position` |
| `@@AD` | fix threshold | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `correction_thresholds` |
| `@@AD` | output threshold | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `correction_thresholds` |
| `@@Ae` | longitude | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored: reported while the record has no position; `initial_position` |
| `@@Af` | height | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored: reported while the record has no position; `initial_position` |
| `@@Af` | height type | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored: reported while the record has no position; `initial_position` |
| `@@Ag` | mask angle | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `mask_angle` |
| `@@Ah` | select option | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored: 2, highest in sky; `satellite_select` |
| `@@Ai` | channel | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `manual_satellites` |
| `@@Ai` | satellite | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `manual_satellites` |
| `@@Aj` | xDOP type | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored; given: dop_kind |
| `@@Ak` | xDOP hysteresis | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `xdop_hysteresis` |
| `@@Al` | xDOP threshold | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Am` | constant | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Am` | ignore list | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored; given: ignore_list |
| `@@An` | almanac update | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `almanac_update` |
| `@@Ao` | datum | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Aq` | ionospheric correction | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `atmospheric_correction` |
| `@@Ar` | fix algorithm | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `fix_algorithm` |
| `@@As` | latitude | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `held_position` |
| `@@As` | longitude | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `held_position` |
| `@@As` | height | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `held_position` |
| `@@As` | height type | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `held_position` |
| `@@At` | position hold | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `position_hold` |
| `@@Au` | height | none | holder | `altitude_hold_height` |
| `@@Au` | height type | none | holder | `altitude_hold_height` |
| `@@Av` | altitude hold | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `altitude_hold` |
| `@@Aw` | time mode | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `time_base` |
| `@@Ax` | epoch offset | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `epoch_offset` |
| `@@Ay` | pulse offset | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `pulse_offset` |
| `@@Az` | cable delay | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | holder | `cable_delay` |
| `@@Ba` | rate | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Bb` | mode | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Bc` | mode | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored: 1 sends it again at each change |
| `@@Bd` | mode | none | engine | honored: 1 sends it again at each change |
| `@@Bh` | rate | none | engine | honored |
| `@@Bj` | mode | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored: polled only, nothing to do |
| `@@Bk` | rate | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Bn` | rate | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Bn` | algorithm | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `raim_algorithm` |
| `@@Bn` | alarm limit | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `raim_alarm_limit` |
| `@@Bn` | pulse mode | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `pulse_mode` |
| `@@Bn` | not used | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored: not used, nothing to do |
| `@@Bo` | mode | z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Cg` | mode | z3805a-3543b, z3801a-3543, 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Ci` | format | z3805a-3543b, z3801a-3543 | holder | `output_format` |
| `@@Ea` | rate | 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@Ek` | rate | 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@En` | rate | 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored |
| `@@En` | algorithm | 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `raim_algorithm` |
| `@@En` | alarm limit | 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `raim_alarm_limit` |
| `@@En` | pulse mode | 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine, holder | honored; `pulse_mode` |
| `@@En` | not used | 58503a-3704, z3816a-4001, 58503b-1.01.04 | engine | honored: not used, nothing to do |
| `@@Ta` | drift reference | 58503b-1.01.04 | engine | honored: the record alone, no DCXO to tune |
| `@@Ta` | setting | 58503b-1.01.04 | engine | honored: the record alone, no DCXO to tune |
| `@@Ta` | Hz per step | 58503b-1.01.04 | engine | honored: the record alone, no DCXO to tune |
| `$PFEC,GPset` | A almanac validity | none | gap | stored |
| `$PFEC,GPset` | D PDOP threshold | none | engine | honored: a 2D fix above it, none 3D at 0 |
| `$PFEC,GPset` | G geodetic ID | none | gap | stored |
| `$PFEC,GPset` | H altitude | z3815a-4010, z3805a-1.01.03 | engine, holder | honored: reported with no position, or in fixed mode from a source whose receiver is not commanded; `held_position`; `initial_position` |
| `$PFEC,GPset` | M elevation mask | z3815a-4010, z3805a-1.01.03 | engine, holder | honored: satellites below it left out of the fix; `mask_angle` |
| `$PFEC,GPset` | S signal mask | none | gap | stored |
| `$PFEC,GPset` | T 1PPS correction | none | holder | `cable_delay`; `pulse_offset` |
| `$PFEC,GPset` | U deleted satellites | z3815a-4010, z3805a-1.01.03 | engine | honored: left out of the fix; given: ignore_list |
| `$PFEC,GPset` | W smoothing index | none | gap | stored |
| `$PFEC,GPset` | X dynamic index | none | gap | stored |
| `$PFEC,GPset` | Z observation point mode | z3815a-4010, z3805a-1.01.03 | engine, holder | honored: tps mode and the position reported; `position_hold` |
| `$PFEC,GPset` | Z3 averaging time | none | gap | stored |
| `$PFEC,GPset` | t 1PPS correction | z3815a-4010, z3805a-1.01.03 | holder | `cable_delay`; `pulse_offset` |
| `$PFEC,GPint` | GGA interval | z3815a-4010, z3805a-1.01.03 | engine | honored |
| `$PFEC,GPint` | ZDA interval | z3815a-4010, z3805a-1.01.03 | engine | honored: kept, ZDA not sent |
| `$PFEC,GPint` | GSA interval | z3815a-4010, z3805a-1.01.03 | engine | honored |
| `$PFEC,GPint` | GSV interval | z3815a-4010, z3805a-1.01.03 | engine | honored |
| `$PFEC,GPint` | VTG interval | z3815a-4010, z3805a-1.01.03 | engine | honored: kept, VTG not sent |
| `$PFEC,GPint` | RMC interval | none | engine | honored |
| `$PFEC,GPint` | anc interval | z3815a-4010, z3805a-1.01.03 | engine | honored |
| `$PFEC,GPint` | acc interval | z3805a-1.01.03 | engine | honored |
| `$PFEC,GPint` | tst interval | z3815a-4010, z3805a-1.01.03 | engine | honored |
| `$PFEC,GPint` | tps interval | z3815a-4010, z3805a-1.01.03 | engine | honored |
| `$PFEC,GPint` | rrm interval | z3815a-4010, z3805a-1.01.03 | engine | honored |
| `$PFEC,GPrrs` | TRAIM switch | z3815a-4010, z3805a-1.01.03 | engine, holder | honored; `raim_algorithm` |
| `$PFEC,GPrrs` | alarm limit | z3815a-4010, z3805a-1.01.03 | engine, holder | honored; `raim_alarm_limit` |
| `$PFEC,GPrrs` | 1PPS control mode | z3815a-4010, z3805a-1.01.03 | engine, holder | honored; `pulse_mode` |
| `$PFEC,GPclr` | clear mode | z3815a-4010, z3805a-1.01.03 | engine | honored: a restart |
| `$GPZDA` | time | z3815a-4010, z3805a-1.01.03 | engine | honored: while the record tells no time |
| `$GPZDA` | day | z3815a-4010, z3805a-1.01.03 | engine | honored: while the record tells no time |
| `$GPZDA` | month | z3815a-4010, z3805a-1.01.03 | engine | honored: while the record tells no time |
| `$GPZDA` | year | z3815a-4010, z3805a-1.01.03 | engine | honored: while the record tells no time |
| `$GPZDA` | zone hours | z3815a-4010, z3805a-1.01.03 | engine | honored: anc in local time |
| `$GPZDA` | zone minutes | z3815a-4010, z3805a-1.01.03 | engine | honored: anc in local time |
| `$GPGLL` | latitude | z3815a-4010, z3805a-1.01.03 | engine, holder | honored: reported with no position, or in fixed mode from a source whose receiver is not commanded; `held_position`; `initial_position` |
| `$GPGLL` | north or south | z3815a-4010, z3805a-1.01.03 | engine, holder | honored: reported with no position, or in fixed mode from a source whose receiver is not commanded; `held_position`; `initial_position` |
| `$GPGLL` | longitude | z3815a-4010, z3805a-1.01.03 | engine, holder | honored: reported with no position, or in fixed mode from a source whose receiver is not commanded; `held_position`; `initial_position` |
| `$GPGLL` | east or west | z3815a-4010, z3805a-1.01.03 | engine, holder | honored: reported with no position, or in fixed mode from a source whose receiver is not commanded; `held_position`; `initial_position` |
| `$GPGLL` | null | z3815a-4010, z3805a-1.01.03 | engine | honored: null, any entry ignored |
<!-- end gps_fields.py -->

## In every image

The Z3801A, Z3805A 3543B, both 58503As, the Z3816A, the 58503B and the
Z3817A talk to an Oncore in its binary `@@` messages, the Z3817A only
listening ("The Z3817A takes an `@@Ea` stream"); the 58503B names the
engine `Oncore`, as the Z3816A does, and takes a VP or a UT Plus ("The
UT Plus").  The Z3805A 1.01.03's engine is a Furuno on the Z3815A's
protocol ("Which engines each image accepts").
The Z3815A's engine is a Furuno GT-74
(its identification template reads `MODEL # FURUNO GT-74`), on NMEA
sentences: it takes `GGA`, `GSA`, `GSV`, `RMC` and Furuno's own `anc`,
`ssd`, `tst`, `tps`, `rrm` and `rsd` (`0x5e398`), and sends Furuno's
`$PFEC,GP` commands -- `set`, `srq`, `rrs`, `rrq`, `clr`, and `int,`
with a sentence name to set its interval -- and two sentences without
`PFEC`, `$GPZDA` and `$GPGLL` (the names at `0x5e64c` to `0x5e6ca`;
`gps_request_build`,
`third_party/firmware/rewritten/z3815a-4010/gps_nmea.c`, puts `PFEC,`
before a lower-case name alone).  It keeps a `GT-74 Command Log` and a
`GT-74 Messages` screen.  Read on 2026-10-10.  The GT-74's own protocol
specification was not found; the GT-8031's
(`third_party/furuno/Furuno_GT8031_Protocol_Specification_Rev1.pdf`)
documents every one of those `$PFEC` sentences, cited by printed
page: `clr` p. 10, `set` p. 11, `srq` p. 12, `int` p. 13, `rrs` and
`rrq` p. 15, `anc` p. 27, `tst` p. 31, `ssd` p. 32, `tps` p. 36,
`rrm` and `rsd` p. 40.  It gives the other two as input sentences of
any talker, `$XXGLL` to set the initial position (p. 6) and `$XXZDA`
the date and time (p. 8).  The GT-74's internal week rollover was
2013/08/11 (`third_party/furuno/
GNSS_Receiver_WeekNumberRollover_SE18-100-034-00_en.pdf` p. 5).

**What the Z3815A sends its engine.**  Its requests are the Oncore's,
translated (`gps_request_translate`, `0x5d7a8`, its table `0x5e6d4`):
`@@Ag` to `set,M`, `@@Am` to `set,U`, `@@Af` to `set,H`, `@@As` to
`GLL`, `@@At` to `set,Z`, `@@Az` to `set,t`, and `@@Aw` to a step of
its own, the engine having no time mode to set.  Its start-up script
`0x6b` (`0x5e82c`) sends `clr,1`, `int,tst00` and waits for `tst`, then
`int,VTG00`, `int,ZDA00`, `int,GSV00`, `int,anc00`, `int,GGA01`,
`int,GSA01`, `int,tps01`, `int,rrm01` and `rrs` with the Time RAIM
arguments; `0x6c` is the same without the `clr`, `0x6d` sends `clr,2`,
and the hold scripts `0x74`, `0x79` and `0x7b` send `set,Z2`, `GLL` and
`set,H`.  At each `tps` it sends one sentence more
(`gps_periodic_send`, `0x57cd8`): the query of the setting it last sent,
up to four times, else `int,GSV00`, and `int,anc00` after 59, so that
`GSV` and `anc` come once each time they are asked for.  Its command
monitor's steps (`0x5e824`, `0x5e828`) send `$PFEC,GPzzz` in mode 0,
then query `srq` and `rrq` the same way.  A set is answered by the
query that follows it: `ssd` must hold the field of the set's letter
as sent, a height within 10 cm while the position is held; `rsd` the
three fields of `rrs`; `GLL` by a `GGA` within 12 mas while the position
is held (`gps_response_match`, `gps_nmea.c`).

**The model.**  `crates/smartclock-gps`'s `engine::furuno` stands in
for the GT-74, from the GT-8031's specification and the image's
tables, the image deciding where they part (its documentation lists
each such assumption): it sends `GGA`, `GSA`, `GSV`, `RMC`, `anc`,
`acc`, `tst`, `tps` and `rrm` at the intervals `int` sets, once at an
interval of 0, and `ssd` and `rsd` in answer, and gives what `set`,
`GLL` and `rrs` set as the Oncore model's `Settings`.  A test holds each
sentence it sends to the table of each image that decodes it, the
Z3815A's at `0x5e32a` and the 1.01.03's at `0x54dee`: its length, its
count of fields and each decoded field's length, which the images take
exactly.  The 1.01.03 decodes one sentence more than the Z3815A, `acc`
(GT p. 28), each satellite's accuracy as a hex digit or `X`, and asks
for it with `int,acc`; the model gives each satellite's URA index, `X`
where the record has none.
Its holder calls it `SENTENCES_AFTER_PULSE`, 500 ms, after a pulse,
with the record of the second the next pulse marks: a GT-8031 starts a
second's sentences 500 ms after a pulse, give or take 2 ms, and they
are of the second the next pulse marks
(`third_party/furuno/Furuno_GT8031_Hardware_Specification_2005.04.28.pdf`
p. 9, Fig. 2.2.2.4; `tps`'s 1 PPS flag, GT p. 36).
Its recorded exchanges are `tests/vectors/furuno/`.
`smartclock-gps-feed --engine gt-74` (or `gt-74-without-time-raim`,
`gt-74-pulse-early`) runs it on a host in front of a Z3815A's engine
port, as it runs the Oncore model in front of the others', at the
line the image sets its engine's DUART channel A to, 9600 8N1:
`duart_init` (`0x2e00c`) writes CSRA `0xbb`, MR1A `0x13` and MR2A
`0x07`, the Oncore's own line (TRM0003 table 3.7).

**Time RAIM.**  The 58503B carries the Z3816A's `@@En` program, byte
for byte, at `0x5a1e7`.  The Z3815A, with no `@@` messages, fills a
record of the same layout from its engine's sentences: its Time RAIM
page reads the sawtooth as `move.b (0x1a,A3)` at `0x53df0`, offset 26
as in the others, and prints it on the same `SAWT ERR  %+d ns` line;
it has no `SIGMA EST` line.

**Where the sawtooth goes.**  A search of each image for byte reads at
offset `0x1a` from an address register finds, in the Z3816A, the
58503B and the Z3815A, one read of the decoded record each -- the Time
RAIM page (`0x4c2b4`, `0x4e5da`, `0x53df0`) -- and no other: the rest
read offset `0x1a` of a message-table descriptor (`0x504ae`,
`0x527ec`, `0x575c6`), or, in the Z3815A, the loop's state byte, in the
console's state printer at `0x2c3bc`, whose names include a state the
others lack, `n3 lock pll`.  So in those three, as in the Z3816A, the
sawtooth is displayed and not applied to the interval.  In the
Z3816A a wider sweep -- every byte, word and long read whose
displacement reaches offset 26, through any address register, indexed
or not -- finds no other: nothing points into the record but its two
descriptors (`0x570f0`, `0x573c0`), and the other reads in the GPS
code at those displacements are of other blocks (`0x4cff0`,
`0x4d1d2`, `0x4f0c2`, `0x5191c`).

The same sweep over the Z3801A, Z3805A and both 58503A images finds
the same.  Their programs ("Decoding") put the sawtooth one byte earlier, at
record + 25, which the display reaches
as offset `0x1a` from the T-RAIM-present flag just below the record:
Z3801A `0x486ec`, Z3805A `0x4872e`, 3633 `0x489c0`, 3704 `0x48ae6`.
The only other code that points into the record is the Time RAIM alarm
machine (Z3801A `0x4affc`, Z3805A `0x4b03e`, 3633 `0x4b600`, 3704
`0x4b754`), which reads the flag, T-RAIM on or off, the solution
status and the T-RAIM status, never the sawtooth; no other long in
any of the four images points into the record.  So in every image the
sawtooth is displayed and not applied.  A sweep of displacements cannot
see a reader that steps a pointer; the rewritten C can: in every
image's, the field's one reader is the Time RAIM page's printer
(`gps_reports.c`), and nothing copies the record whole but a warm
restart's save and restore of it (`pllp.c`, `main.c`).

## Not known

- What `@@Ar` 65 does on a software 8.4 engine.
- Whether these engines answer `@@Ao` with `@@Ap`, as the tables
  imply.
- Whether a six-channel engine stays silent on `@@Ea`, and whether an
  eight-channel one answers `@@Bk`.
- Whether a UT Plus's `@@Gj` is the M12+'s field for field: no UT Plus
  manual here gives its layout, and only the length is checked ("The
  UT Plus").
- Whether a UT Plus's `@@Ea` would pass the Z3817A, which needs no
  more than that stream.
- Whether the bench 58503A's B4121 ever runs at a count of 8.
  `gps.channel_count`, `0x1013e0`, read with `read-memory`, would say.
