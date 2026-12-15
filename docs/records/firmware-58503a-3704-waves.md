# How the 58503A 3704's C was checked

The 58503A 3704's C, wrong after it had agreed, as the function check
found it ([`PLAN.md`](../../PLAN.md), "The firmware in C").
[`firmware/58503a-3704.md`](../firmware/58503a-3704.md) says what holds
now ("The function check").

Its names are as of 2026-12-15, when it moved here, and are not renamed
after.

## The function check's fixes

The function check's comparison of the text pointers a function's
calls pass, and its poisoned case ([`rewrite.md`](rewrite.md), "The
verification"), found C that had agreed while wrong, each fixed from
the image's code: `oncore_visibility_message` without the count's
clamp to the list's 12 entries (`0x5073e`); `gps_print_instrument_state`
printing `gps.pps_cable_delay`, less the calibration's offset, where
the image prints `pps_cable_delay_given` (`0x492a4`), and its fix
algorithm's line in another format than the image's (`0x4e666`); and
the four Time RAIM handlers asking `gps_message_supported` of
`GPS_REQUEST_TRAIM` where the image asks of their descriptors'
request, `GPS_SCRIPT_TRAIM`, which it knows nothing of, so that they
always find the receiver's support unknown (`0x2a7aa`, `0x2a884`).
Poisoning every case, not the first alone, found one more: `fine`
failing its fit for a TI past holdover's limit with
`pll.ti_limit_override` set, which the image tests beside the limit's
state, so that an override lets the fit stand (`0x4596c`).
