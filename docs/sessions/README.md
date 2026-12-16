# Sessions

Records of talking to the bench receivers, kept as they were captured.
Each pForth session opens with the unit, its serial, firmware and GPS
engine, and when and how it was taken.  The bench position in these
files is a placeholder (commit `89db482`); the Z3809-68001's is the one
the unit held when it came to the bench.

| File | Unit | Firmware | What |
| ---- | ---- | -------- | ---- |
| `58503a-3704-pforth.txt` | 58503A 3710A01056 | 3704-C | pForth console session, 2026-09-26 (`firmware/console.md`) |
| `z3801a-3543-pforth.txt` | Z3801A 3542A01548 | 3543-A | pForth console sessions, from 2026-09-26 |
| `z3805a-3543b-pforth.txt` | Z3805A 3625A01487 | 3543B-A | pForth console sessions, from 2026-09-27 |
| `58503a-3704-idn.jsonl` | 58503A 3710A01056 | 3704-C | the first `*IDN?`, byte by byte |
| `58503a-3704-probe-01.jsonl`, `58503a-3704-probe-02.jsonl` | 58503A 3710A01056 | 3704-C | `smartclock-cli probe` runs, byte by byte |
| `58503a-3704-probe-03.txt` | 58503A 3710A01056 | 3704-C | a `probe` run's results, a line a command |
| `z3809-68001-ital-r-06-first.txt` | Z3809-68001 PROTO #3 | ITAL_R_06-A | the first session at its SCPI prompt, 2026-12-15: status screens, the hardware condition, the diagnostic log and the self-test (`bench.md`, "HP Z3809-68001, serial PROTO #3") |

The four 58503A captures were kept on 2026-09-26 (`e5c25bd`), from
before then.  A `.jsonl` transcript is one JSON object a line: `t`,
seconds from the start, `dir`, `tx` or `rx`, and `data`.
