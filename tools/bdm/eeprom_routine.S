/* The EEPROM writer: CPU32 code that a BDM host loads into the board's
 * RAM and calls with the CPU held from a reset entry, so that a page's
 * bytes load within the part's byte load time and its completion is
 * polled at bus speed rather than one BDM command each
 * (tools/bdm/README.md, "The EEPROM tool").
 *
 * It writes as the firmware's eeprom_write_page does
 * (third_party/firmware/rewritten/common/eeprom.c; storage.md,
 * "Checksums and writes"): a page's bytes loaded one after another,
 * then the last byte polled until it reads back, then the page
 * compared, and all of that tried again on a mismatch, EEPROM_TRIES
 * tries in all.  Unlike the firmware it skips a page whose bytes
 * already hold the data, and it bounds the poll by the host's limit in
 * D3 rather than a count of its own.  It sends no software data
 * protection sequence: a protected part takes nothing, and the
 * compare fails.
 *
 * Position independent, as flash_routine.S: every reference to its own
 * code is PC relative; build_routine.py refuses an object with a
 * relocation.  The only absolute addresses are the EEPROM's.  It uses
 * no firmware, library or RAM of its own but its stack, which the host
 * sets.
 *
 * Interface (the host sets SR, SSP, VBR and the chip selects first):
 *
 *   in   A0.L  EEPROM address of the first byte to write
 *        A1.L  RAM buffer: the bytes
 *        D1.L  bytes to write, at least 1, all within the part
 *        D3.L  the poll limit, at least 1: reads of a page's last byte
 *              on each try before the routine compares the page anyway
 *
 *   out  D0.L  status, STATUS_*
 *        A0.L  the first byte that failed to compare on the last try;
 *              on success the address after the last byte
 *        D1.L  the byte last read there (low byte); 0 on success
 *        D2.L  the byte expected there (low byte); 0 on success
 *        D3.L  pages written, those already holding their data not
 *              counted
 *        D4.L  tries beyond the first, over all pages
 *              (STATUS_BAD_ARGUMENT names no byte: A0, D1 and D2 are
 *              then as given)
 *
 *   An exception instead: D0 STATUS_EXCEPTION, A0 the stacked PC, D1
 *   the frame's format and vector word, D2 the fault address if the
 *   frame is a bus error's (format $C), else 0.
 *
 * Every path ends at halt's BGND. */

/* Statuses. */
        .equ STATUS_OK, 0
        .equ STATUS_BAD_ARGUMENT, 1
        /* a page did not compare after EEPROM_TRIES tries, the part
         * idle */
        .equ STATUS_MISMATCH, 2
        /* as STATUS_MISMATCH, but the part still programming: its
         * reads poll, the toggle bit changing */
        .equ STATUS_TIMEOUT, 3
        .equ STATUS_EXCEPTION, 4

/* The EEPROM: chip select 9's 8 KiB from 0x400000
 * (docs/firmware/chip-selects.md; storage.md, "The EEPROM's map"), an
 * AT28C64B whose page is the 64 bytes A6 to A12 select (AT28C64B, 6.3). */
        .equ EEPROM_BASE, 0x400000
        .equ EEPROM_END, 0x402000
        .equ PAGE_SIZE, 64
        .equ PAGE_MASK, PAGE_SIZE - 1
/* The firmware's tries at a page (common/records.h, EEPROM_TRIES). */
        .equ EEPROM_TRIES, 5
/* I/O6, which toggles on every read while the part programs (AT28C64B,
 * 6.5). */
        .equ TOGGLE_BIT, 0x40

/* An exception's stack frame (CPU32RM 6.4; MC68331UM 5.9.3), as
 * flash_routine.S reads it. */
        .equ FRAME_PC, 2
        .equ FRAME_FORMAT_VECTOR, 6
        .equ FRAME_FAULT_ADDRESS, 8
        .equ FORMAT_MASK, 0xF000
        .equ FORMAT_BUS_ERROR, 0xC000

        .text
/* The two places the host enters: entry by its PC, exception by every
 * vector of the table it builds. */
entry:
        bra     main
exception:
        bra     trapped

/* D6 counts the pages written, D4 the retries; A0 and A1 walk the part
 * and the buffer, D1 the bytes left. */
main:
        moveq   #0,%d6
        moveq   #0,%d4
        move.l  %a0,%d0
        cmp.l   #EEPROM_BASE,%d0
        bcs     bad_argument
        cmp.l   #EEPROM_END,%d0
        bcc     bad_argument
        tst.l   %d1
        beq     bad_argument
        add.l   %d1,%d0
        bcs     bad_argument
        cmp.l   #EEPROM_END,%d0
        bhi     bad_argument
        tst.l   %d3
        beq     bad_argument

/* D5 the bytes of this page to write: to the page's end, or fewer. */
page:
        move.l  %a0,%d5
        and.l   #PAGE_MASK,%d5
        neg.l   %d5
        add.l   #PAGE_SIZE,%d5
        cmp.l   %d1,%d5
        bls     1f
        move.l  %d1,%d5
1:      bsr     compare
        beq     next_page
        moveq   #EEPROM_TRIES,%d7

/* One try: load the bytes, poll the last until it reads back or the
 * limit is spent, compare. */
try:
        movea.l %a0,%a2
        movea.l %a1,%a3
        move.l  %d5,%d0
        subq.l  #1,%d0
1:      move.b  (%a3)+,(%a2)+
        dbra    %d0,1b
        move.b  -(%a3),%d2
        subq.l  #1,%a2
        move.l  %d3,%d0
2:      cmp.b   (%a2),%d2
        beq     3f
        subq.l  #1,%d0
        bne     2b
3:      bsr     compare
        beq     written
        subq.l  #1,%d7
        beq     failed
        addq.l  #1,%d4
        bra     try

written:
        addq.l  #1,%d6
next_page:
        adda.l  %d5,%a0
        adda.l  %d5,%a1
        sub.l   %d5,%d1
        bne     page
        moveq   #STATUS_OK,%d0
        moveq   #0,%d1
        moveq   #0,%d2
        bra     finish

/* The last try's compare failed at A2, against A3.  Two reads whose
 * toggle bits differ say the part is still programming. */
failed:
        movea.l %a2,%a0
        moveq   #0,%d1
        move.b  (%a2),%d1
        moveq   #0,%d2
        move.b  (%a3),%d2
        move.b  (%a2),%d7
        eor.b   %d1,%d7
        and.b   #TOGGLE_BIT,%d7
        bne     1f
        moveq   #STATUS_MISMATCH,%d0
        bra     finish
1:      moveq   #STATUS_TIMEOUT,%d0
        bra     finish

/* D5 bytes from A0 against the buffer's from A1: Z set if all equal,
 * else clear with A2 and A3 at the first that differ. */
compare:
        movea.l %a0,%a2
        movea.l %a1,%a3
        move.l  %d5,%d2
        subq.l  #1,%d2
1:      cmpm.b  (%a3)+,(%a2)+
        dbne    %d2,1b
        bne     2f
        rts
/* address registers' arithmetic leaves the flags cmpm set */
2:      subq.l  #1,%a2
        subq.l  #1,%a3
        rts

bad_argument:
        moveq   #STATUS_BAD_ARGUMENT,%d0

finish:
        move.l  %d6,%d3
halt:
        bgnd
        bra     halt

/* Every vector's: the frame's PC and format and vector word, and a bus
 * error's fault address. */
trapped:
        movea.l FRAME_PC(%sp),%a0
        moveq   #0,%d1
        move.w  FRAME_FORMAT_VECTOR(%sp),%d1
        moveq   #0,%d2
        move.w  %d1,%d7
        and.w   #FORMAT_MASK,%d7
        cmp.w   #FORMAT_BUS_ERROR,%d7
        bne     1f
        move.l  FRAME_FAULT_ADDRESS(%sp),%d2
1:      moveq   #STATUS_EXCEPTION,%d0
        bra     finish
routine_end:
