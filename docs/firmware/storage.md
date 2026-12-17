# Storage

What the receiver keeps across a power cycle, where, and how it is
laid out and protected: the EEPROM's records and the flash.  The RAM a
warm restart keeps is `structures.md`'s ("The preserved region"); what
start-up reads, and does when a check fails, as steps, is
[`restart.md`](restart.md)'s; the structures the records are read into
are [`structures.md`](structures.md)'s.

A bare address is the Z3805A 3543B's unless an image is named.  The
tables give each image's address for the routines and labels the page
names, as each image's `names.tsv` gives it (`make
check-address-tables`).  The rewritten C is each image's `records.c`,
`nv.c`, `log.c` and `records.h` beside `common/`'s and `eeprom.c`
(`third_party/firmware/rewritten/`).

## The EEPROM's map

The EEPROM is chip select 9's 8 KiB from `0x400000`
([`chip-selects.md`](chip-selects.md)).  Every image puts the same
records at the same offsets up to the NV register; the 58503A 3704's
slots are 32 bytes longer than the Z3805A 3543B's, so that everything
after them is `0x40` higher (`58503a-3704.md`, "What the 58503A adds"):

| Offset | Record | Bytes | Checksum over |
| ------ | ------ | ----- | ------------- |
| `+0x000` | the parameter record, `eeprom_parameter_record` | 16 | `+2` on |
| `+0x010` | the identification record, `eeprom_identification_record` | 48 | `+2` on |
| `+0x060` | the lifetime record, `eeprom_lifetime_record` | 32 | `+2` on |
| `+0x080` | the calibration block, `eeprom_calibration_block` | 64 | `+2` on |
| `+0x0c0` | the NV register's two slots, `nv_records` | `0x80` each, or `0xa0` | `+8` on |
| `+0x1c0`, or `+0x200` | the reset records, `eeprom_reset_records` | 32 of `0x5c` | `+4` on |
| `+0xd40`, or `+0xd80`, to the end | the event log's pages | 75 of 64, or 74 | `+4` on |

The first figure of each pair is the Z3801A 3543's and the Z3805A
3543B's; the second every other image's: the 58503A 3704, 58503B
1.01.04, Z3805A 1.01.03, Z3815A 4010, Z3816A 4001 and Z3817A 3752.
The emulator's synthetic EEPROMs for the images no dump exists of are
built to this (`../emulator.md`, "The EEPROM";
`tools/firmware/synthetic_eeprom.py`).
The 58501A prototype's EEPROM is laid out otherwise
(`58501a.md`, "The EEPROM").

<!-- address_tables.py eeprom_parameter_record eeprom_identification_record eeprom_lifetime_record eeprom_calibration_block nv_records eeprom_reset_records -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `eeprom_parameter_record` | `0x400000` | `0x400000` | `0x400000` | `0x400000` | `0x400000` | `0x400000` | `0x400000` | `0x400000` |
| `eeprom_identification_record` | `0x400010` | `0x400010` | `0x400010` | `0x400010` | `0x400010` | `0x400010` | `0x400010` | `0x400010` |
| `eeprom_lifetime_record` | `0x400060` | `0x400060` | `0x400060` | `0x400060` | `0x400060` | `0x400060` | `0x400060` | `0x400060` |
| `eeprom_calibration_block` | -- | -- | `0x400080` | -- | `0x400080` | -- | -- | -- |
| `nv_records` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` |
| `eeprom_reset_records` | `0x400200` | `0x400200` | `0x4001c0` | `0x400200` | `0x4001c0` | `0x400200` | `0x400200` | `0x400200` |
<!-- end address_tables.py -->

## Checksums and writes

`record_checksum` (`0x3082e`) sums a record's bytes after its first two
and returns the sum and its complement, which a record keeps in those
two bytes: the 8-bit sum in the high byte, its complement in the low
(`common/records.h`).  It is called on the parameter, identification
and lifetime records and the calibration block, labeled with their
writers' types, and on `0x94e` bytes of RAM from `0x100000`
(`structures.md`, "The preserved region").  Each writer builds its
record on its stack, erased to `0xff` and filled, then checksummed.
The NV register's slots, the reset records and the event log's pages
take the same sum and complement over their own spans (below).

A write goes through `eeprom_write`, which writes within the part's
pages of 64 bytes (`eeprom_write_page`), each with interrupts masked,
reads it back, and tries five times (`common/eeprom.c`); the lock it
takes is `structures.md`'s, "The EEPROM's lock".  A failed write of the
parameter record, the calibration block or the NV register reports a
memory error for the command that caused it.

<!-- address_tables.py record_checksum eeprom_write eeprom_write_page -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `record_checksum` | `0x3071c` | `0x4066c` | `0x2f728` | `0x3225c` | `0x3082e` | `0x44b62` | `0x40056` | `0x41314` |
| `eeprom_write` | `0x3113a` | `0x41308` | `0x300d2` | `0x32f82` | `0x3124a` | `0x4572a` | `0x40a20` | `0x41f0a` |
| `eeprom_write_page` | `0x3108e` | `0x4125c` | `0x30026` | `0x32ed6` | `0x3119e` | `0x4567e` | `0x40974` | `0x41e5e` |
<!-- end address_tables.py -->

## The parameter record

The parameter record at EEPROM `0x400000` is 16 bytes: the checksum at
`+0`, channel B's `+2` to `+8` at `+2` to `+8`, the SCI's `+2` to `+5`
at `+9` to `+0xc`, and `0xff` to the end (the settings' records:
`structures.md`, "The serial settings").  `save_parameter_record`
(`0x30dea`) builds and writes it.  `parameter_record_read` (`0x30d2e`)
loads only channel B's settings from it, or copies their defaults when
the checksum fails, and always copies the SCI's defaults: its saved
settings are never read back, though the manual has every setting
survive power-up (pp. 5-80 to 5-84).  The 58503B writes the defaults
back when the record is bad (`0x40f64`).  The record carries no
firmware revision, so a firmware change keeps it
([`../flasher.md`](../flasher.md), "Saving and restoring settings").
The installer reads it too (`restart.md`, "The installer").

<!-- address_tables.py save_parameter_record parameter_record_read -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `save_parameter_record` | `0x30c6c` | `0x40e5a` | `0x2fca6` | `0x32a4a` | `0x30dea` | `0x451e8` | `0x405fe` | `0x41a5e` |
| `parameter_record_read` | `0x30d12` | `0x40ef6` | `0x2fc24` | `0x32af0` | `0x30d2e` | `0x4528e` | `0x40594` | `0x41afa` |
<!-- end address_tables.py -->

## The identification record

`identification_record_write` (`0x32f00`, `identification_record`)
writes the model at `+2` and the serial number at `+0x14`, 18 bytes
each, the revision's suffix at `+0x26` and the image's tag, three
bytes, at `+0x27`.  `identification_record_read` gives `*IDN?` the
model, serial number and suffix from it when its checksum holds, the
model only when the tag is the image's, else the image's own model; a
bad record gives the model, serial number `0` and suffix `A`
(`z3805a-3543b/records.c`).  The tags, which the NV register's slots
carry too ("The NV register"):

| Image | Tag |
| ----- | --- |
| 58503A 3704 | `CQ` |
| 58503B 1.01.04 | `CQB` |
| Z3801A 3543 | `Q` |
| Z3805A 1.01.03, Z3805A 3543B | `S` |
| Z3815A 4010 | `S3` |
| Z3816A 4001 | `S2` |
| Z3817A 3752 | `M1` |

<!-- address_tables.py identification_record_read identification_record_write -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `identification_record_read` | `0x32e68` | `0x43194` | `0x31c60` | `0x34dd2` | `0x32e5c` | `0x475d2` | `0x4274e` | `0x43ce4` |
| `identification_record_write` | `0x32f0c` | `0x43238` | `0x31d04` | `0x34e76` | `0x32f00` | `0x47676` | `0x427f2` | `0x43d88` |
<!-- end address_tables.py -->

## The lifetime record

`lifetime_record_write` builds a `lifetime_record`: the date at `+2`,
the count at `+6` and the EFC at `+0xa`, a float.
`lifetime_record_read` (`0x30a3e`) loads its date, count and EFC into
`lifetime` when the checksum is good, the EFC as mid-scale, 524288,
when it has the bits `0xe8000000` set; else it sets 1994-01-01
(`0x7ca0101`), 0 and 524288.  `lifetime_record_write` (`0x30ab4`)
writes them back in that order when they differ from the EEPROM's.
What keeps them, and when they are written: `structures.md`, "The
lifetime record".

The 58503B's lifetime record and calibration block differ from the
58503A's.  `0x408b0` reads the lifetime record: the date at `+2` and
count at `+6` into `0x102702` and `0x102706`, and the EFC at `+0xa`, a
float, into `0x1026fe`, 524288.0 (`0x49000000`) when the bits
`0xe8000000` are all set or the checksum fails.  The Z3816A's bad
lifetime record gives the date 1994-01-01, count 0 and EFC
`0x49000000` (`0x402c2`).

<!-- address_tables.py lifetime_record_read lifetime_record_write -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `lifetime_record_read` | `0x30934` | `0x408b0` | `0x2f934` | `0x324a0` | `0x30a3e` | `0x44d9a` | `0x4026c` | `0x4154c` |
| `lifetime_record_write` | `0x309aa` | `0x40926` | `0x2f9aa` | `0x32516` | `0x30ab4` | `0x44e10` | `0x402e2` | `0x415c2` |
<!-- end address_tables.py -->

## The calibration block

`save_calibration_block` builds a `calibration_block`: the TC at `+2`,
the time offset at `+6`; it writes it when either differs from the
block, and `calibration_block_read` takes both, or zeros when the
checksum fails (`z3805a-3543b/records.c`).  The Z3815A 4010's block
holds its EFC calibration too, `:DIAG:ROSC:EFC:DADC`, `:ASLOPe` and
`:BSLOPe` at `+0x0c`, `+0x10` and `+0x14` (`save_calibration_block`,
`efc_calibration_read`).  The 58503A 3704's keeps the 1PPS cable delay
in a word at `+0xa` (`58503a-3704.md`, "The records").  The Z3816A's
bad calibration block gives zeros (`0x404a6`).

The 58503B's: `0x40cf0` reads the calibration block: `+2` into
`0x10270a`, `+6` into `0x102712`, `+0x18` into `0x10270e` (0 when
erased), the cable delay's word at `+0xa` into `0x102716`, and the
oscillator type at `+0x1c` into `0x102726` (`0x40c66`, 0 when erased);
then `efc_calibration_read` takes the three EFC calibration floats,
`+0xc` the DAC-to-ADC ratio (`0x10271a`), `+0x10` G (`0x10271e`) and
`+0x14` B (`0x102722`), when none is erased, G is not 0, and the
block's type is the one in force or erased, else the type's defaults
(`0x40b5e`: G from `0x40dfc`, B 0, the ratio 16.0; loop.md, "In every
image").  The Z3817A's block is the same layout (`58503b-1.01.04.md`,
"The calibration block").

<!-- address_tables.py save_calibration_block calibration_block_read efc_calibration_read oscillator_type_read -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `save_calibration_block` | `0x30b24` | `0x40aa0` | `0x2fb56` | `0x32690` | `0x30c60` | `0x44f8a` | `0x404be` | `0x4173c` |
| `calibration_block_read` | `0x30ba8` | `0x40cf0` | `0x2fb14` | `0x328e0` | `0x30c1e` | `0x450e6` | `0x4045c` | `0x41910` |
| `efc_calibration_read` | -- | `0x40baa` | -- | `0x3279a` | -- | `0x4506c` | -- | `0x41834` |
| `oscillator_type_read` | -- | `0x40c66` | -- | `0x32856` | -- | -- | -- | `0x418ec` |
<!-- end address_tables.py -->

## The NV register

The settings the SCPI setters keep, `nv_settings`
(`structures.md`, "The NV register"), are saved to the EEPROM as the
"NV register": two records, `nv_records` at `0x4000c0`, its slots.
Each record:

| Offset | Field | What it holds |
| ------ | ----- | ------------- |
| `+0x00` | `tag` | the first two bytes of the image's tag ("The identification record") |
| `+0x02` | `checksum` | the byte sum `s` of bytes 8 to the record's end, as `s << 8 \| ~s` (`nv_checksum`) |
| `+0x04` | `sequence` | one past that of the record in the slot written |
| `+0x08` | `revision` | the firmware revision, 8 bytes, NUL padded |
| `+0x10` | `packed` | the settings packed into longs, then `0xff` |

| Image | Slots at | Bytes | Revision | Descriptors |
| ----- | -------- | ----- | -------- | ----------- |
| 58503A 3704 | `0x4000c0`, `0x400160` | `0xa0` | `3704` | 23, 18 |
| 58503B 1.01.04 | `0x4000c0`, `0x400160` | `0xa0` | `1.01.04` | 23, 19 |
| Z3801A 3543 | `0x4000c0`, `0x400140` | `0x80` | `3543` | 21, 18 |
| Z3805A 1.01.03 | `0x4000c0`, `0x400160` | `0xa0` | `1.01.03` | 23, 19 |
| Z3805A 3543B | `0x4000c0`, `0x400140` | `0x80` | `3543B` | 21, 18 |
| Z3815A 4010 | `0x4000c0`, `0x400160` | `0xa0` | `U-4010.0` | 24, 19 |
| Z3816A 4001 | `0x4000c0`, `0x400160` | `0xa0` | `4001` | 23, 18 |
| Z3817A 3752 | `0x4000c0`, `0x400160` | `0xa0` | `3752` | 23, 19 |

Descriptors are the counts of `nv_save`'s two tables,
`nv_numeric_params` and `nv_setting_params`, each image's `nv.c`.  The
tags differ, so no image loads another's record.

*Packing.*  `nv_save` walks its first table, `nv_numeric_params`, then
its second, `nv_setting_params`, and puts each value in turn in the
bits its descriptor's `nv_widths` give, the magnitude of the width,
from a long's top bit down; a value that would not fit in what is left
of a long starts the next, the long's unused low bits 0; a 32-bit
value is copied whole.  The longs after the last are `0xff` ("Warning:
Entire nv register is being used" if none are left).  `nv_load_slot`
reverses it, sign-extending a value whose width is negative, and
leaves the packed bytes it read, counted from `+0x10`, in
`nv_numeric_bytes_loaded` (`0x101f64`) after the numeric values and in
`nv_bytes_loaded` (`0x101f66`) after all; nothing reads either.  Every
width is fixed, so each value has a fixed place; the Z3817A's are
`structures.md`'s, "The Z3817A 3752's record".  The 58503B's
`:PTIMe:GPSystem:POSition` three values (descriptor `0x4438a`) are
packed at a slot's `+0x20`, `+0x24` and `+0x28`: latitude and longitude in milliarcseconds, 32 bits each, and
the ellipsoid height in centimeters, 24 bits signed.

*Saving.*  `nv_save` builds a record and writes all of it to slot
`nv_slot` only when `nv_record_differs` finds the tag, the checksum or
a byte from `+0x08` on changed; the sequence is not compared.  Only
`nv_restore` sets `nv_slot`, so every save goes to the slot it loaded
or picked.  The loop task saves after each structure a handler posts
(the Z3816A's `0x46b06`, just after `finish_scpi_cmd`), so a setting is
written to the EEPROM when it is set.

*Selection.*  A record is good when its tag is the image's, its
checksum holds and its revision is the image's 8 bytes
(`nv_slot_valid`), so a record another revision wrote is not loaded;
what that does across a firmware change is
[`../flasher.md`](../flasher.md)'s, "Saving and restoring settings".
`nv_restore` loads slot 0; failing that, slot 1, and then erases slot 0
(`nv_slot_erase` writes `0xff` to the tag's first byte, unless it is
already).  Failing both, it copies `nv_settings_defaults` over
`nv_settings`, picks slot 0 when slot 0's sequence is `0xffffffff` or
no greater than slot 1's while slot 1's is not `0xffffffff`, else slot
1, erases the other, saves into the one picked and reports
"Configuration memory lost" (status 0x11).  In every image but the
Z3801A's and the Z3805A 3543B's it also sets `nv_settings_defaulted`,
and fails the EEPROM's self-test only when neither slot has the tag and
a good checksum whatever its revision (`nv_records_valid`); those two
fail it whenever neither slot loads.  The power-up self-test's EEPROM
test is whether the current slot is good (`selftest_nv_slot`).
`clear_nv` erases both slots.

The 58503B's slot erase writes `0xf0` with a setting's value, the byte
at `0x10299e`, `nv_settings.gps_utc` (`:DIAGnostic:GPSystem:UTC`'s
descriptor `0x43d40`, 0 to 3), in a slot's first byte, and its
`nv_restore`, finding both slots so marked alike with 2 or 3, keeps
that value over the defaults (`nv_slot_erase`; `0x42b18` to
`0x42b3e`; `58503b-1.01.04.md`, "The NV records").

[`nv-settings.tsv`](nv-settings.tsv) says, for each field of the
58503A 3704's, whether `smartclock-cli restore-settings` sets it back
([`../flasher.md`](../flasher.md), "Saving and restoring settings").

<!-- address_tables.py nv_records nv_save nv_checksum nv_slot nv_record_differs nv_restore nv_load_slot nv_slot_valid nv_records_valid nv_slot_erase clear_nv selftest_nv_slot -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `nv_records` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` |
| `nv_save` | `0x328bc` | `0x42be4` | `0x3173e` | `0x34822` | `0x3293a` | `0x4701e` | `0x421a2` | `0x43734` |
| `nv_checksum` | `0x32862` | `0x42b8a` | `0x316e4` | `0x347c8` | `0x328e0` | `0x46fc4` | `0x42148` | `0x436da` |
| `nv_slot` | `0x102277` | `0x1029b5` | `0x101f5c` | `0x102a17` | `0x101f62` | `0x102653` | `0x10262d` | `0x1024b1` |
| `nv_record_differs` | `0x32890` | `0x42bb8` | `0x31712` | `0x347f6` | `0x3290e` | `0x46ff2` | `0x42176` | `0x43708` |
| `nv_restore` | `0x32796` | `0x42a8c` | `0x31630` | `0x346fc` | `0x3282c` | `0x46ef8` | `0x4207c` | `0x4360e` |
| `nv_load_slot` | `0x32bc0` | `0x42ee8` | `0x319c6` | `0x34b26` | `0x32bc2` | `0x47322` | `0x424a6` | `0x43a38` |
| `nv_slot_valid` | `0x32af4` | `0x42e1c` | `0x31962` | `0x34a5a` | `0x32b5e` | `0x47256` | `0x423da` | `0x4396c` |
| `nv_records_valid` | `0x32b62` | `0x42e8a` | -- | `0x34ac8` | -- | `0x472c4` | `0x42448` | `0x439da` |
| `nv_slot_erase` | `0x32758` | `0x42a44` | `0x315f8` | `0x346be` | `0x327f4` | `0x46eba` | `0x4203e` | `0x435d0` |
| `clear_nv` | `0x32784` | `0x42a7a` | `0x3161e` | `0x346ea` | `0x3281a` | `0x46ee6` | `0x4206a` | `0x435fc` |
| `selftest_nv_slot` | `0x18dda` | `0x28eda` | `0x1897c` | `0x1914c` | `0x18c74` | `0x29414` | `0x28e52` | `0x28b08` |
<!-- end address_tables.py -->

## The reset records

`reset_record_write` (`0x33238`) writes a `reset_record` of `0x5c`
bytes: a sequence number, one past the record's it replaces, the
checksum over `+4` on (`reset_record_checksum`), the time and date,
and 80 bytes of text.  The reset records are a log of 32,
`eeprom_reset_records` (to `0x400d40`): `reset_record_count`
(`0x33114`) counts the valid ones from the first, at most `0x20`, into
`log_entry_count`, and `reset_record_write` writes the next, none once
the 32 are used.  `log_clear` zeroes each valid record's checksum
(`z3805a-3543b/log.c`).  What a restart writes there:
`restart.md`, "The watchdog".

<!-- address_tables.py reset_record_write reset_record_count reset_record_checksum reset_record_valid -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `reset_record_write` | `0x33244` | `0x43572` | `0x3203c` | `0x351ae` | `0x33238` | `0x479ae` | `0x42b2a` | `0x440c0` |
| `reset_record_count` | `0x33120` | `0x4344e` | `0x31f18` | `0x3508a` | `0x33114` | `0x4788a` | `0x42a06` | `0x43f9c` |
| `reset_record_checksum` | `0x33006` | `0x43334` | `0x31dfe` | `0x34f70` | `0x32ffa` | `0x47770` | `0x428ec` | `0x43e82` |
| `reset_record_valid` | `0x33034` | `0x43362` | `0x31e2c` | `0x34f9e` | `0x33028` | `0x4779e` | `0x4291a` | `0x43eb0` |
<!-- end address_tables.py -->

## The event log

A date is `year << 16 | month << 8 | day` and a time `hour << 16 |
minute << 8 | second`, and the event log keeps them so too.  Its pages
are 64 bytes: a write count at `+0`, one more at each
`log_page_write`, the checksum at `+2` over the three entries
(`log_page_checksum`), and three `log_entry`s of 20 bytes, each its
time, date, the address of its format and two arguments
(`common/types/log_entry.h`).  An entry keeps its format by address,
the image's own text (`z3805a-3543b/log.c`).  `log_read`
loads a page of three `log_entry`s into `log_page_buffer` (`0x101d94`,
page number at `0x101dd4`) and prints one as "Log
%03d:%04d%02d%02d.%02d:%02d:%02d" and its format with its two
arguments, "First satellite tracked at" among them.  The page being
filled is `log_write_page` (`0x101d4e`, a `log_page`), page
`log_write_page_number` (`0x101d8e`, 0 to `0x4a`), which `log_init`
finds as the first with a free entry: `log_append`
stores an entry at `log_cursor` and writes the page with
`log_flush` (`0x31bf6`), which copies it into `log_page_buffer` too
when that holds the same page; after the third entry it moves to the
next page and empties `log_write_page` with `log_page_clear`.
`log_entries` (`0x101dd8`) counts them, page times 3 plus the page's;
past 180 `log_append` and `log_init` report happening `' '`.
`log_full` (`0x101dd6`) is set when no page is free or `log_append`
passes page `0x4a`, and `log_append` then returns `0xfc`.
`log_write_page_open` (`0x101dd7`) is set when an entry leaves room
on its page; `log_read` flushes first while it is set and it reads
that page, and `log_flush` clears it.  `log_erase` resets
them all.

The Z3815A 4010's log is a ring of 222 entries, 74 pages of 3:
`log_newest` (`0x10249c`), the index of the newest entry, moves on
before `log_append` adds one, from 221 back to 0, and
`log_oldest` (`0x102498`) moves on when it reaches it over a used
entry; `log_read` numbers entries from `log_oldest`.
`log_append` writes `log_lap` (`0x1024a0`) as each entry's first byte
and flips it, 0 or 1, as it wraps from the last page to the first, and
by it `log_init` finds the ends after a restart: the
lap page 0's first entry has (`log_first_lap`, `0x461f8`), then the
first page with a free entry, or with one of the lap before, the oldest
(`log_page_previous_lap_entry`, `0x461ce`); with none, the log is full
and the next entry the first.  Full, `log_append` goes on over the
oldest only while `nv_settings.log_wrap` is set (`0x46296`).
`log_erase` sets `log_oldest` to 0, `log_newest` to 222,
so that the first entry is 0, and `log_lap` to 0.  The 58503B 1.01.04,
the Z3805A 1.01.03 and the Z3817A 3752 keep the ring too (their
`log.c`).

<!-- address_tables.py log_page_read log_page_write log_page_checksum log_read log_init log_append log_erase -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `log_page_read` | `0x3130a` | `0x414d8` | `0x302a2` | `0x33152` | `0x3141a` | `0x458fa` | `0x40bf0` | `0x420da` |
| `log_page_write` | `0x31294` | `0x41462` | `0x3022c` | `0x330dc` | `0x313a4` | `0x45884` | `0x40b7a` | `0x42064` |
| `log_page_checksum` | `0x3126a` | `0x41438` | `0x30202` | `0x330b2` | `0x3137a` | `0x4585a` | `0x40b50` | `0x4203a` |
| `log_read` | `0x31652` | `0x418d6` | `0x305ea` | `0x33550` | `0x31762` | `0x45cfc` | `0x40f38` | `0x424d8` |
| `log_init` | `0x3156c` | `0x41748` | `0x30504` | `0x333c2` | `0x3167c` | `0x45b72` | `0x40e52` | `0x4234a` |
| `log_append` | `0x31b64` | `0x41e8c` | `0x30a7a` | `0x33b06` | `0x31c42` | `0x46260` | `0x4144a` | `0x42a52` |
| `log_erase` | `0x31426` | `0x415f4` | `0x303be` | `0x3326e` | `0x31536` | `0x45a16` | `0x40d0c` | `0x421f6` |
<!-- end address_tables.py -->

## The flash

The flash is 512 KiB from address 0.  Below `0x10000`, or `0x20000`
in the Z3816A, Z3815A, 58503B and Z3817A, are the boot code and the
installer, in flash the installer never erases or writes; the
writable range, the primary's, runs from there to `0x7ffff`
([`../flasher.md`](../flasher.md), "The images it accepts").  The
parts, and the installer's erase and download, are `restart.md`'s,
"The installer".

For the AMD-flash models, four lane sums cover `0x10000`--`0x3fffb` and
`0x40000`--`0x7fffb`, even and odd bytes separately, modulo 65536.
Each pair's sums are stored interleaved in its last four bytes,
`rom_lane_sums_low` and `_high` (`0x3fffc`, `0x7fffc`): the even sum's
high byte, the odd sum's, the even sum's low byte, the odd sum's
(`tools/firmware/lane_sums.py`).  Lanes swapped within a pair keep the
lane sums, since the stored sums swap with the bytes they cover, but
byte-swap the reset vector; pairs swapped fail the sums.  Nor do the
lane sums notice bytes shifted by an even count within a bank, which
keeps each byte in its lane.  The Z3816A instead sums big-endian words
from `0x20000` through `0x7fffc`, modulo 65536, against the word at
`0x7fffe`; the 58503B 1.01.04 and the Z3815A 4010 carry the same
routine.  Every image passes its own sums.  The reset code checks them
before it starts the primary (`restart.md`, "The installer", "Boot
check").
