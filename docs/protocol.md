# The protocol

SCPI over RS-232, but not a VISA-style instrument.  The receiver
behaves as an interactive terminal:

- The 58503A echoes received characters, one at a time as they
  arrive.  The bench Z3801A (3543-A) does not echo.
- It prompts with `scpi > ` while its error queue is empty, and with
  `E-nnn> ` while it holds anything, whatever the last command did
  ("The error prompt", below).  The manuals render the prompt `scpi>`,
  but the wire carries `scpi > `, with a space before the angle
  bracket.  The error prompt has none.
- The prompt's trailing space often arrives late, at the head of the
  next reply.
- A reply abandoned part-read leaves the receiver still sending.  The
  next prompt seen belongs to the abandoned reply, and every exchange
  after it reads one reply behind, so a session must drain before
  resynchronizing.
- `:SYSTem:STATus?` returns a multi-line formatted ASCII status screen
  rather than a SCPI response.  `:SYSTem:STATus:LENGth?` gives that
  screen's line count.
- Per-satellite elevation, azimuth and C/N appear only in that status
  screen.  No SCPI query returns them, and the command tree extracted
  from the firmware has no per-satellite node.  The counts are the
  exception: `:GPS:SATellite:TRACking:COUNt?` is the screen's
  `Tracking`, and `:GPS:SATellite:VISible:PREDicted:COUNt?` less that
  is its `Not Tracking`.
- The health monitor line is a coarse rendering of the hardware
  condition register and adds nothing to it.
- The hardware condition register's supply bits differ by model, so
  the library reads them with the `*IDN?` model.  Bits 0, 3, 4 and 6
  to 12 are the 58503A's everywhere (097-59551-02, Figure 5-1).  Bits 1
  and 2 are the +15 V and -15 V supplies, but the 12C and -12C supplies
  on a Z3815A and Z3816A.  Bit 5 is unused on a 58503A, 58503B, Z3816A
  and Z3817A; it is the secondary oven voltage on a Z3801A and Z3805A
  (097-z3801-01, page 4-17) and the -12E supply on a Z3815A.  The
  Z3809A prototype's bits 1 and 2 are the Z3801A's; its health monitor
  never sets bit 5, which it leaves unnamed.  Bits 13
  and 14 are the 12A and -12A supplies on a Z3815A and 12B and -12B on
  a Z3816A and Z3817A.  The images' health monitor channel and status
  condition tables, which `HardwareCondition` in
  `crates/smartclock/src/types.rs` cites, give the Z38xx bits;
  `docs/firmware/health-monitor.md` sets them side by side.  The 59551A is read as
  a 58503A.  The 58540A, though the library speaks the 58503A's
  dialect to it, is read as a model the library does not know: there
  is no manual, image or unit of one here.  A model the library does
  not know has only the bits every model shares named.  A set bit the model does not
  name -- any bit of an unknown model's but those -- is still a fault,
  reported as "bit N set", and the receiver reads as not healthy.
  `smartclock-cli diagnose` decodes the register itself with the
  receiver's model, through a daemon too, rather than trusting the
  daemon's fault list, and lists each fault under the register either
  way.

Error reporting and the status registers do follow the standards:
`:SYSTem:ERRor?` returns the conventional `<code>,"<description>"`, and
the status register structure is IEEE 488.2.

## The error prompt

The prompt reflects the error queue, not the last command
(097-59551-02, 5-41: `*CLS` clears "the error queue (and corresponding
serial port prompt)").  On 2026-10-04 the bench Z3805A (3625A01487,
3543B-A), with its queue empty, was sent:

| Sent | Reply | Prompt after |
| ---- | ----- | ------------ |
| `:NO:SUCH?` | (none) | `E-113> ` |
| `*IDN? 1` | (none) | `E-108> ` |
| `*IDN?` | its identity | `E-108> ` |
| `:SYSTem:ERRor?` | `-113,"Undefined header"` | `E-108> ` |
| `:SYSTem:ERRor?` | `-108,"Parameter not allowed"` | `scpi > ` |

The prompt carries the newest queued error while `:SYSTem:ERRor?`
returns the oldest first, and a command that succeeds while errors are
queued answers in full under an error prompt, so an error prompt alone
does not mean the last command failed.  A query that fails returns no
response, only the prompt (097-59551-02, A-6).

So when the last prompt showed queued errors, the session reads the
queue before sending anything but `:SYSTem:ERRor?` or `*CLS`, keeping
what it read as strays; the daemon logs them, and `smartclock-cli`
prints them on stderr.  An answer to `:SYSTem:ERRor?` leaves the rest
of the queue for the next read rather than setting it aside.

One known gap: the short sessions `smartclock-cli read-memory`,
`read-flash` and `read-eeprom` open to return the receiver to SCPI send
only `:SYSTem:LANGuage?` and `*IDN?` and then give up the port, so
errors those sessions read off the queue are dropped, not printed.

