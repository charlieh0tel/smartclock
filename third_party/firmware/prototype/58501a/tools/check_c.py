# /// script
# requires-python = ">=3.12"
# dependencies = ["mc683xx==0.9.4"]
# ///
"""Runs each routine of the 58501A prototype's hand-written C beside the
image's own on mc683xx's CPU32, from the same states, and compares them.

    uv run third_party/firmware/prototype/58501a/tools/check_c.py [-v] [--jobs N] [NAME ...]

The C, rewritten/*.c, is compiled with m68k-linux-gnu-gcc and linked at
CODE, every global and routine it does not define at its address in the
image (analysis/names.tsv).  Each routine it does define that the names
file names is run CASES times, image and C alike:

- RAM is filled alike, small values favored, the loop's floats with
  floats; device registers answer reads alike, in turn.
- Every call to a routine of the image is stopped at its entry, but for
  those of NATIVE, which run: its arguments are recorded, read from the
  original compiler's slots or gcc's (the sidecar's "stack"), it returns
  a value drawn alike, and what it leaves through a pointer (OUTPUTS) is
  drawn alike too.  A call to a routine the C defines is recorded as the
  same call to the image's.
- The two must make the same calls with the same arguments, the RAM the
  same at each, and the same device reads and writes, all in the same
  order, leave RAM and the EEPROM the same, stop alike and return the
  same value.
- A pointer to text is compared as the text, and one into the stack as
  the record there: as many bytes as the type has, or READS says the
  routine reads.  A byte the image's copy leaves unset, padding or a
  field without a value, is not compared: where records differ the
  image's copy runs again with its stack filled otherwise, a returning
  routine's frame too, and such a byte is one that changes.  What a
  routine only writes through, OUTPUTS and ANSWERED, is not read first.
- A task, which never returns, is compared to its CALL_LIMIT'th call.

It is this prototype's own check: tools/firmware/function_check.py's
machine needs the whole export to compile and a profile of the image.
It proves less: callees are not run, so what they would do is not seen,
nor a global read before a call that the callee would have changed, but
for the loop's; and the C may set what the image's copy leaves unset.
Prints each routine's outcome and how many of its instructions the cases
reached; exits nonzero if any differs.  A routine's cases are drawn from its
name, so that --jobs N, N processes at once, prints the same.
"""

import argparse
import collections
import concurrent.futures
import json
import pathlib
import random
import re
import struct
import subprocess
import sys
import tempfile

import mc683xx

ROOT = pathlib.Path(__file__).resolve().parents[5]
sys.path.insert(0, str(ROOT / 'third_party/firmware/prototype'))
from records import Record, UNSET, UNSET_AGAIN, differing  # noqa: E402

PROTOTYPE = ROOT / 'third_party/firmware/prototype/58501a'
IMAGE = ROOT / 'third_party/firmware/images/58501a-prototype/58501a-fiji_ege.bin'
NAMES = PROTOTYPE / 'analysis/names.tsv'
SIDECAR = PROTOTYPE / 'decompiled/58501a-fiji_ege.conventions.jsonl'
GCC = ['m68k-linux-gnu-gcc', '-std=gnu17', '-mcpu=cpu32', '-O1', '-fwrapv', '-fno-builtin', '-ffunction-sections',
       '-fno-toplevel-reorder', '-fno-inline', '-ffp-contract=off', '-w']
CODE, CODE_SIZE = 0x800000, 0x40000
STACK, STACK_SIZE = 0x900000, 0x10000
RETURN = CODE + CODE_SIZE - 0x100
RAM, RAM_SIZE = 0x100000, 0x10000
DEVICES = ((0x200000, 0x800), (0x300000, 0x5000), (0xFFF800, 0x800))
EEPROM, EEPROM_SIZE = 0x400000, 0x2000
CASES = 120
CALL_LIMIT = 120
# a task whose slowest work is further off
CALL_LIMITS = {'fpga_program': 400, 'hmon_task': 900, 'pllp_task': 200, 'gpsm_task': 200}
INSTRUCTIONS = 400_000
# those that end in a loop of nothing: a run of one stops sooner
ENDLESS = {'root_task', 'print_exception', 'fatal_error'}
ENDLESS_INSTRUCTIONS = 20_000
TEXT_LIMIT = 400
RTS = 0x4E75

# libgcc's float routines, each as a call of the image's: the arguments
# the shim loads into registers, the routine, and what it does after
FLOAT = 'move.l 4(%sp),%d0; move.l 8(%sp),%d1;'
DOUBLE = 'move.l 4(%sp),%d0; move.l 8(%sp),%d1; move.l 12(%sp),%a0; move.l 16(%sp),%a1;'
# a - b as double_subtract_reversed takes it: b in D0:D1, a in A0:A1
MINUEND_LAST = 'move.l 12(%sp),%d0; move.l 16(%sp),%d1; move.l 4(%sp),%a0; move.l 8(%sp),%a1;'
ONE = 'move.l 4(%sp),%d0;'
WIDE = 'move.l 4(%sp),%d0; move.l 8(%sp),%d1;'
COMPARE_FLOAT = ('eq', 'ne', 'lt', 'le', 'gt', 'ge')
SHIMS = {
    '__addsf3': (FLOAT, 'float_add', ''), '__subsf3': (FLOAT, 'float_subtract', ''),
    '__mulsf3': (FLOAT, 'float_multiply', ''), '__divsf3': (FLOAT, 'float_divide', ''),
    '__adddf3': (DOUBLE, 'double_add', ''), '__muldf3': (DOUBLE, 'double_multiply', ''),
    '__subdf3': (MINUEND_LAST, 'double_subtract_reversed', ''), '__divdf3': (DOUBLE, 'double_divide', ''),
    '__extendsfdf2': (ONE, 'float_to_double', ''), '__truncdfsf2': (WIDE, 'double_to_float', ''),
    '__floatsisf': (ONE, 'integer_to_float', ''), '__floatunsisf': (ONE, 'unsigned_to_float', ''),
    '__floatsidf': (ONE, 'integer_to_double', ''), '__floatunsidf': (ONE, 'unsigned_to_double', ''),
    '__fixsfsi': (ONE, 'float_to_integer', ''), '__fixunssfsi': (ONE, 'float_to_unsigned', ''),
    '__fixdfsi': (WIDE, 'double_to_integer', ''), '__fixunsdfsi': (WIDE, 'double_to_unsigned', ''),
}
SHIMS |= {'__%ssf2' % c: (FLOAT, 'float_compare', '') for c in COMPARE_FLOAT}
# double_compare's sign is the other way round
SHIMS |= {'__%sdf2' % c: (DOUBLE, 'double_compare', 'neg.l %d0;') for c in COMPARE_FLOAT}

# routines that run in both: those of registers alone, and these, which
# take only longs and touch only what they are given
NATIVE_FAMILIES = ('softfloat',)
NATIVE = {'float_absolute_on_stack', 'labs', 'boot_memcpy', 'memset', 'strcat', 'strncpy', 'strncmp', 'fabs', 'abs',
          'long_at', 'ldiv', 'div',
          # boot_memcpy runs on into it
          'float_identity',
          'load_long', 'load_long_unit_step', 'nv_checksum', 'identification_checksum', 'lifetime_checksum'}
INTERPOLATOR = 10  # interpolator_calibration_58501a's bytes
# what a stopped routine leaves through its pointer arguments, by the
# argument's place: a count of bytes, 'f' a float, 't' text or 'p' a pointer to
# text or none
OUTPUTS = {
    'interval_next_reading': {1: 'f'}, 'debug_sprintf': {0: 't'}, 'sprintf': {0: 't'}, 'psos_get_time': {0: 4, 1: 4, 2: 2},
    'enabled_string': {1: 't'}, 'format_angle': {0: 't'}, 'format_dms_precise': {0: 't'},
    'psos_create_x': {3: 4}, 'psos_io_write': {2: 4}, 'psos_io_read': {2: 4}, 'vsprintf': {0: 't'}, 'gps_leap_sequence': {}, 'clamp_float': {1: 'f'}, 'clamp_double': {1: 8},
    'settings_serve': {0: 1}, 'psos_create': {6: 4}, 'error_queue_clear': {1: 4},
    'error_queue_read': {1: 4, 2: 'p'}, 'mas_to_dms': {1: 2, 2: 1, 3: 'f'}, 'dms_to_mas': {0: 4},
    'log_read': {1: 't', 2: 't'}, 'log_entry_total': {0: 1}, 'status_register_get_enable': {2: 2}, 'status_read_event': {2: 2},
    'psos_service_8': {4: 4}, 'psos_ident': {2: 1}, 'datetime_add': {1: 8}, 'datetime_subtract': {1: 8},
    'counter_configuration_reset': {0: INTERPOLATOR}, 'interpolator_calibrate': {0: INTERPOLATOR},
    'interpolator_sample': {0: INTERPOLATOR},
}
# those of them that read it first; the rest only write
READ_TOO = {'datetime_add', 'datetime_subtract', 'interpolator_calibrate', 'interpolator_sample'}
# the arguments only written through that called() has its own answers for
ANSWERED = {'psos_request_x': (1,), 'psos_ident': (1,), 'task_stack_info': range(1, 7)}
# routines whose answers steer a caller, and what they may be
ANSWERS = {
    'mutex_create': (0, 0, 0, 5), 'mutex_lock': (0, 0, 0, 5), 'log_page_read': (0, 0, 0, 0, 0xFF, 5),
    'log_page_free_entry': (0, 0, 0, 0x1011DA), 'drtb_getc': tuple(b'\x08\t\r\n\x0b\x18\x1b abc'),
    'psos_my_pid': (0x71, 0x77), 'psos_service_8': (0, 0, 3), 'psos_ident': (0, 0, 0, 3), 'interpolator_measure': (12, 13, 20, 212, 213, 220, 240, 0),
    'scpi_session_init': (0, 0x1506C, 0x1506C), 'return_zero_15192': (0, 0, 0, 7),
    'task_table_build': (0, 1, 2),
    # the status register it had, which root_task puts back
    'enter_supervisor': (0x2700,), 'status_create': (0, 0, 9),
}
# what a routine reads through a pointer into its caller's stack, by the
# argument's place, where the prototype does not say: a count of bytes, or
# the place of the argument that has it.  A char * is text, and any other
# type its size.
TEXT = 'text'
KERNEL_MESSAGE = 24  # the kernel's six longs
FORMAT_ARGUMENTS = 16
READS = {
    'eeprom_write': {1: (2,)}, 'gpsx_send': {2: 16}, 'fpga_fields_to_registers': {0: 8}, 'ram_block_test': {1: 48},
    'psos_send_x': {1: KERNEL_MESSAGE}, 'request_and_wait': {1: KERNEL_MESSAGE},
    'settings_action': {0: KERNEL_MESSAGE}, 'settings_choice': {0: KERNEL_MESSAGE}, 'settings_numeric': {0: KERNEL_MESSAGE},
    'vsprintf': {2: FORMAT_ARGUMENTS},
}
# routines whose answer is a pointer past one they are given, by its place:
# the messages' encoders and decoders
ADVANCES = dict.fromkeys(('long_array_get_byte', 'long_array_get_word', 'long_array_get_long', 'long_array_get_long_prefixed',
                          'oncore_sign_magnitude_encode'), 2) | dict.fromkeys(
    ('byte_copy_optional', 'word_copy_advance', 'bytes_to_long', 'oncore_sign_magnitude_decode', 'oncore_as_height_decode',
     'word_copy_14_bits', 'oncore_decode_fields', 'oncore_position_message', 'oncore_visibility_message',
     'oncore_dop_message', 'oncore_extension_message'), 0)
# the exchanges' cells, given ids of their own, and what a request on each
# finds: a message drawn alike for both copies
GPSX, PLLA, PLLC = 0x101FA4, 0x101FA8, 0x101FAC
EXCHANGES = {GPSX: 0x31, PLLA: 0x32, PLLC: 0x33}
GPS_CODES = (0, 6, 0x12, 0x13, 0x19, 0x25, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
             0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x80)
# the settings' descriptors: numbers, choices and actions
NUMBERS = (0x17E28, 0x17D6A, 0x17DA4, 0x17E9C, 0x17E62, 0x17EF6, 0x17DDE, 0x17D30)
CHOICES = (0x17C00, 0x17C18, 0x17CA8, 0x17CC0, 0x17CF0, 0x17D08)
ACTIONS = (0x40000, 0x40006, 0x4000C)
ARGUMENT_BUFFER = RAM + 0x9000


def message(draw, exchange):
    """A request or an answer, 24 bytes."""
    if exchange == EXCHANGES[PLLC]:
        return settings_request(draw)
    return struct.pack('>IIbbbbIII', 0, 0, struct.unpack('b', bytes([draw.choice(GPS_CODES)]))[0], draw.choice((0, 0, 1)),
                       draw.choice((0, 0, 1, 7)), draw.choice((1, 1, 2, 2, 2, 0, 3)), ARGUMENT_BUFFER, 0, 0)


def settings_request(draw):
    kind = draw.choice((NUMBERS, CHOICES, CHOICES, ACTIONS))
    return struct.pack('>IIIbbbbfI', 0, 0, draw.choice(kind), draw.choice((0, 0, 0, 0, 1, 3)), 0,
                       draw.choice((1, 1, 1, 0)), draw.choice((0, 1, 1, 2, 5, -1)), draw.choice(FLOATS), draw.choice(SMALL))


# the codes gps_reply_matches is given: the commands' own and those that
# come unasked
GIVEN_REPLIES = (0, 1, 6, 0x0F, 0x0F, 0x1E, 0x20, 0x21, 0x22, 0x24, 0x25, 0x26, 0x27, 0x2B)
MESSAGES_USED = (0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 14, 15, 16, 17, 18, 19, 22, 24, 25, 27, 29, 30, 31, 32, 37, 38, 39,
                 42, 43, 44)


def message_code(draw):
    return draw.randrange(45)


def used_message_code(draw):
    return draw.choice(MESSAGES_USED)


def some_float(draw):
    return struct.pack('>f', draw.choice(FLOATS))


def some_double(draw):
    return struct.pack('>d', draw.choice(FLOATS))


def some_integer(draw):
    return struct.pack('>i', draw.choice((0, 1, -1, 45, 127, 999999)))


def response_items(draw):
    """One to three items, each a formatter, a size and no choices."""
    return struct.pack('>IhI', 0x15192, 4, 0) * draw.randrange(1, 4) + b'\0' * 10


def interval_reading(draw):
    return struct.pack('>dBBHB', 1.5, 1, draw.choice((0, 0, 0, 1, 4, 0x1D)), 0, 1)


def counter_configuration(draw):
    return struct.pack('>4sd6Bii', bytes(draw.choice(SMALL) for _ in range(4)), draw.choice((0.0, 0.4000002)),
                       draw.choice((0, 1, 3, 3)), draw.choice((1, 2)), draw.choice((0, 2, 2)), draw.choice((1, 2)),
                       draw.choice((1, 2, 3)), 0, draw.choice((0, 1, 2)), draw.choice((0, 12, 25)))


# arguments that must be of a kind, by the routine: each a function of the
# draw giving what the pointer's buffer holds, or a pointer itself
GIVEN = {
    'counter_calibrate': (interval_reading, counter_configuration),
    'counter_arm': (interval_reading, counter_configuration),
    'counter_read': (interval_reading, counter_configuration),
    'leap_event_schedule_gps': (None, lambda draw: draw.choice((59, 60, 61))), 'diag_leapsec': (lambda draw: draw.choice((59, 61)),),
    'nv_slot_erase': (lambda draw: draw.randrange(2),), 'nv_checksum': (lambda draw: draw.choice((0x400080, 0x4000C0)),),
    'clamp_float': (some_float, None, some_float, some_float), 'clamp_double': (some_double, None, some_double, some_double),
    'clamp_float_between': (some_float,), 'clamp_float_above': (some_float,), 'clamp_float_below': (some_float,),
    'clamp_double_between': (some_double,), 'clamp_double_above': (some_double,), 'clamp_double_below': (some_double,),
    'clamp_to_limits': (some_integer, None, some_integer, some_integer,
                        lambda draw: struct.pack('>fI', draw.choice((1.0, 1.0, 10.0)), 0x1777C)),
    'scpi_format_response': (lambda draw: 0x1506C, response_items, lambda draw: struct.pack('>I', RAM + 0x9800) + b'\0' * 80),
    'gps_message_to_text': (lambda draw: draw.choice((b'@@Ag\x0a\x10\r\n', b'@@Ab\0\x05\xff\r\n', b'\0', b'@@Ag\1\2\3\4')),
                            lambda draw: draw.choice((8, 9, 9))),
    'log_read': (lambda draw: draw.choice((-1, 0, 1, 5, 100, 233, 234, 900)),),
    'log_entry_text': (lambda draw: draw.choice((-1, 0, 3, 31, 32)),),
    'log_page_write': (lambda draw: draw.randrange(78),),
    'eeprom_write': (lambda draw: draw.choice((0x400C80, 0x400CB0, 0x401F00)), None, lambda draw: draw.choice((0, 2, 64, 100, 200))),
    'eeprom_write_byte': (lambda draw: draw.choice((0x400C80, 0x1000)),),
    'selftest_run': (lambda draw: draw.randrange(16),), 'selftest_execute': (lambda draw: draw.randrange(14),),
    'mas_to_dms': (lambda draw: draw.choice((0, 134491157, -285028691, 3599999, -1)),),
    'scpi_numeric_set': (lambda draw: draw.choice(NUMBERS), lambda draw: 0, lambda draw: draw.choice((1, 2, 2)),
                         lambda draw: draw.choice((1, 2))),
    'pllc_request_c': (None, None, None, lambda draw: struct.pack('>f', 1.5)),
    'fpga_program': (lambda draw: draw.randrange(3),),
    'date_to_days': (lambda draw: draw.choice((0x07CA0101, 0x07CC031F, 0x07D0021D, 0x0834010A)),),
    'date_to_mjd': (lambda draw: draw.choice((0x010107CA, 0x031F07CC, 0x021D07D0)),),
    'status_enable_mask': (lambda draw: draw.randrange(6),),
    'print_exception': (None, None, lambda draw: draw.choice((8, 0x800C)), None),
    'drtb_gets': (None, lambda draw: draw.randrange(2, 9)),
    'gps_request_build': (message_code, lambda draw: draw.randrange(2)),
    'gps_response_decode': (used_message_code,),
    'gps_reply_matches': (used_message_code, lambda draw: b'@@Ag\x0a' + b'z' * 30,
                          lambda draw: draw.choice((8, 20, 21, 34)), lambda draw: draw.randrange(2),
                          lambda draw: draw.choice(GIVEN_REPLIES), lambda draw: b'@@Ag' + draw.choice((b'\x0a', b'\x0b')) + b'z' * 30,
                          lambda draw: draw.choice((8, 20, 21, 34))),
    'bytes_equal_n': (lambda draw: b'abc', lambda draw: draw.randrange(4), lambda draw: draw.choice((b'abc', b'abd')),
                      lambda draw: draw.randrange(4)),
    'gps_response_lookup': (lambda draw: draw.choice(b'ABC'), lambda draw: draw.choice(b'abgjnzBD')),
    'gps_receive_expect': (lambda draw: draw.choice(b'@\r\n'), lambda draw: draw.choice(b'@\r\n')),
    'oncore_decode_fields': (None, None, lambda draw: draw.choice((0x47DD4, 0x47DDA, 0x47DE4, 0x47DE6))),
    'gps_leap_sequence': (lambda draw: bytes([draw.randrange(5)]),),
    'gps_script': (lambda draw: draw.choice(GPS_CODES),),
    'gps_request_class': (lambda draw: draw.choice(GPS_CODES),),
    'output_frequency_write': (lambda draw: draw.randrange(4),),
    'diag_prog_freq_out': (lambda draw: draw.choice((100, 300, 600, 7)),),
    'settings_send_to_gps': (lambda draw: draw.choice((6, 0x12, 0x13, 0x19, 5)),),
    'scpi_set_SYSTem_LANGuage': (lambda draw: struct.pack('>hI', draw.choice((1, 1, 2)), draw.choice((89532, 0x1E80))),),
    'settings_action': (settings_request, lambda draw: draw.choice(ACTIONS)),
    'settings_choice': (settings_request, lambda draw: draw.choice(CHOICES)),
    'settings_numeric': (settings_request, lambda draw: draw.choice(NUMBERS)),
    'gps_message_answer': (lambda draw: draw.randrange(9), lambda draw: message(draw, 0)),
    'gps_console_request': (lambda draw: message(draw, 0),),
    'gps_queued_restore': (lambda draw: message(draw, 0),),
}
# routines whose calls the format string gives the rest of
VARIADIC = {'debug_sprintf': 1, 'debug_printf': 0, 'printf': 0, 'sprintf': 1, 'printf_polled': 0, 'console_printf': 0, 'log_write': 0}
# formats whose result is a few characters, made as they say
SHORT_FORMATS = {b'%hx': lambda value: b'%x' % (value & 0xFFFF), b'%2d, ': lambda value: b'%2d, ' % value}
# loop_holdover's format, whose last argument is an integer given to %.1f:
# only its four bytes are compared
INTEGER_AS_REAL = b'efc =  %.1f, ti = %.1f, hold = %.1f\r\n'
# loop_drift_update's, whose slope is unset where its half is 0
DRIFT_FORMAT = b'%d, %d, %d, drift = %.1e, acc = %.1f, delta_d = %.1e\r\n'
# requests made of the loop's task by others: the cell and its bytes
REQUESTS = ((0x1014E6, b'\1'), (0x1014E4, b'\1\x20'), (0x1014E4, b'\1\x90'), (0x1014E2, b'\x01\x2c'), (0x1014E7, b'\1'),
            (0x10167A, b'\0\0\0\3'), (0x10167A, b'\xff' * 4), (0x1014E8, b'\1'), (0x1014F2, b'\5'), (0x10150A, b'\0'),
            (0x10150A, b'\3'), (0x10137C, b'\0'), (0x10137C, b'\3'), (0x10137C, b'\4'), (0x10137C, b'\5'),
            (0x10137C, b'\6'), (0x10137C, b'\x08'), (0x10137C, b'\x09'), (0x10137C, b'\x0b'), (0x1012D8, b'\1'))
# presets, set up for each case after the fill: address, struct format
# and values to draw from
FLOATS = (0.0, 1.0, -1.0, 3e-8, -3e-8, 2e-7, 2.5e-7, -2.5e-7, 9e-7, -9e-7, 2e-6, 1e-9, 5e5, 1e3, 50.0, 150.0, 2120.0,
          2125.0, 1.04856e6, 2e6, -5.0, 127e-6, -200e-6)
LOOP = 0x10137C
FLOAT_CELLS = [LOOP + o for o in (0x1E, 0x2E, 0x134, 0x13A, 0x13E, 0x142, 0x146, 0x14A, 0x14E)] + \
              [LOOP + 0x34 + 4 * i for i in range(64)] + [0x1014EE, 0x1012D2]
# task_stack_info's: two stacks' tops, pointers and sizes, in RAM of their own
STACK_ANSWERS = ((RAM + 0xF080,), (RAM + 0xF070, RAM + 0xF040), (0, 0x40), (RAM + 0xF100,), (RAM + 0xF0F0,), (0, 0x40, 0x80))
# the tasks' ids, and one that is none of theirs
TASKS = tuple(range(0x71, 0x79))
# a warm start's copy's checksum, as record_checksum may answer it
WARM_CHECKSUM = 0x5A
# a lifetime record's date and count
LIFETIME = 0x07CA0615_00000008
PRESETS = {
    # the soft float's status and control, as the reset code sets them
    0x101FE8: ('>H', (0,)), 0x101FEA: ('>H', (0x7C80,)),
    0x101376: ('>I', (0, 5, 200, 2999, 3000, 9999, 10000, 70000)),
    LOOP + 0x138: ('>H', (0, 5, 268, 269, 270)),
    LOOP + 0x0A: ('>I', (0, 44, 45, 46)),
    LOOP + 0x24: ('>H', (0, 9, 10, 11)),
    LOOP + 0x32: ('B', (0, 1, 5, 6, 30, 62, 63)), LOOP + 0x33: ('B', (0, 1, 5, 6, 30, 62, 63)),
    # coarse's and fine's steps, fine's seconds and their readings failed
    LOOP + 0x18: ('B', (0, 1, 2, 3, 4, 5)), LOOP + 0x19: ('B', tuple(range(11))),
    LOOP + 0x1A: ('B', (0, 1, 2, 9, 98, 99, 100)), LOOP + 0x1C: ('>H', (0, 5, 9, 10)),
    # the counter: enabled, its last reading, its modes and states
    0x101340: ('B', (1, 1, 1, 0)), 0x10136A: ('>d', (0.0, 5e-8, -5e-8, 1.5e-7, 2e-6, -0.002, 0.5)),
    0x101372: ('B', (1, 1, 0)), 0x101373: ('B', (0, 0, 0, 5, 0x1D)), 0x101352: ('B', (1, 3, 3, 0)), 0x101353: ('B', (1, 2)),
    0x101354: ('B', (0, 2, 2)), 0x101355: ('B', (1, 2)), 0x101358: ('>i', (0, 1, 2)), 0x101361: ('B', (0, 1)),
    # the engine's setting up, its survey's count and its leap second
    LOOP + 0x2A: ('B', tuple(range(22))), LOOP + 0x28: ('>h', (0, 5, -1)), 0x100B84: ('>I', (0, 1200, 1201)),
    0x100B88: ('>d', (0.0, 1.5e8, -4.4e8)), 0x100B90: ('>d', (0.0, 1.5e8, -4.4e8)), 0x100B98: ('>d', (0.0, 27023.4)),
    0x1008BC: ('B', (0, 1)), LOOP + 0x26: ('B', (0, 1, 2, 3, 5)), 0x10167A: ('>i', (0, 10, 3, -1)),
    # channel B: its interrupts, its switch, its selection, its tasks, what it sends
    0x1017EA: ('B', (0x33, 0xFF, 0x20)), 0x1017E0: ('B', (0, 1)), 0x101A08: ('>H', (0, 0, 2)), 0x101A0A: ('B', (0, 0, 3)), 0x101A10: ('B', (0, 0, 1)),
    0x101A11: ('B', (0, 0, 1)), 0x101A22: ('>I', (0, 0x77)), 0x101A3A: ('>I', (0, 0x78)), 0x101A4B: ('B', (0, 0, 1)),
    0x101A4C: ('B', (0, 1)), 0x101A4E: ('>I', (0xB854,)), 0x101A52: ('B', (0, 10, 13)), 0x1018FA: ('>H', (0, 2)),
    0x1018F6: ('>I', (0x1E80,)), 0x101A00: ('>I', (0x1E80,)), 0x101A04: ('>I', (0x1E80,)),
    # a warm start's copy, what a reset leaves word of, and the ticks
    RAM: ('>H', (WARM_CHECKSUM << 8 | 0xFF - WARM_CHECKSUM, WARM_CHECKSUM << 8)), 0x10051E: ('B', (0, 1)), 0x100570: ('B', (0, 0, 1)), 0x10057C: ('>H', (0x0008, 0x800C)), 0x100582: ('>H', (0, 8)),
    0x101F8A: ('B', (0, 1, 9)), 0x100768: ('>H', (0, 1)), 0x101FE4: ('B', (0, 16)),
    0x101180: ('>Q', (LIFETIME, LIFETIME + 1)), 0x101786: ('>I', (0xBCAC, 0x1E80)), 0x10178A: ('>I', (0x1000, 0xBCAC)),
    0x101318: ('B', (0, 1)), 0x101F8C: ('B', (0, 1)), 0x10124E: ('B', (0, 1)),
    **{at: ('>I', (0x71 + i,)) for i, at in enumerate((0x101F90, 0x101F94, 0x101ED2, 0x101F98, 0x101F9C, 0x101FA0, 0x101AA8))},
    # the kernel's stack, and the fill a stack has where it was not used
    0x1015A2: ('>I', (RAM + 0xEE00,)), 0x1015CA: ('>I', (0, 0x40)),
    **{RAM + 0xEEC8 + 2 * i: ('>H', (0xABCD, 0xABCD, 0xABCD, 5)) for i in range(16)},
    **{RAM + 0xF000 + 2 * i: ('>H', (0xABCD, 0xABCD, 0xABCD, 5)) for i in range(128)},
    # the log, the monitors, the engine's settings as printed, the tasks
    0x101202: ('>H', (0, 5, 77)), 0x101248: ('>H', (0, 5, 0xFFFF)), 0x101204: ('>I', (0x1011C6, 0x1011DA, 0x1011EE)),
    0x10124A: ('B', (0, 0, 1)), 0x101214: ('>I', (0, 0x1E80)), 0x101228: ('>I', (0, 0x1E80)),
    0x10117C: ('B', tuple(range(9))), 0x10117F: ('B', (0, 5)), 0x100B5A: ('B', (0, 1)), 0x100824: ('B', tuple(range(6))),
    0x1008C9: ('B', tuple(range(6))), 0x100821: ('B', tuple(range(4))), 0x1008A5: ('B', (0, 1, 2)), 0x1008B2: ('B', (0, 1)),
    0x10082C: ('>I', (0, 1, 0x80000001, 0xFFFFFFFF)), 0x10098C: ('B', (0, 1, 3)), 0x101EDA: ('>I', (0, 0x101EDE)),
    0x101ED6: ('>I', (0, 0x101EDE)), 0x101F8D: ('B', (0, 1)), 0x101684: ('B', (0, 0x20, 0x60, 0x90)),
    0x101685: ('B', (0, 0x20, 0x40, 0x80)), 0x1012AC: ('B', tuple(range(7))),
    # @@Ba's: position hold, the average, the line printed
    0x1008B4: ('B', (0, 1)), 0x100B82: ('B', (0, 1)), 0x100E0E: ('>I', (0x100CE8, 0x100CF0)),
    0x100E54: ('B', tuple(range(10))), **{0x1008F7 + 4 * i: ('B', (0, 0x80, 0x80)) for i in range(5)},
    0x101509: ('B', (0, 1)), 0x101508: ('B', (0, 0, 7)), 0x100AA8: ('B', (0, 1, 2, 3)),
    0x10150C: ('B', (0, 0, 0, 1)), 0x10150D: ('B', (0, 0, 0, 1)),
    0x1014E2: ('>H', (0, 0, 7, 100, 300, 600)),
    LOOP + 0x152: ('B', (0, 3, 8, 9, 10)), LOOP + 0x153: ('B', (0, 0, 1, 9)),
}
# what SmartClockSetup.java gives every SCPI handler
HANDLERS = ('scpi_query_', 'scpi_set_')
HANDLER = 'int32_t handler(void *parameters, void *response, void *call)'
# those whose arguments neither the names file nor the sidecar gives, read
# from their code
PROTOTYPES = {'pforth_dictionary_init': 'void pforth_dictionary_init(uint32_t bytes)',
              'console_task_create': 'uint32_t console_task_create(uint32_t a, uint32_t b, uint32_t c, uint32_t priority)'}
# a type's size, by its first word
SIZES = {'void': 0, 'char': 1, 'uint8_t': 1, 'int8_t': 1, 'bool': 1, 'pll_stage_result': 1, 'gps_answer': 1, 'int16_t': 2,
         'uint16_t': 2, 'short': 2, 'int': 4, 'int32_t': 4, 'uint32_t': 4, 'float': 4, 'double': 8}
SMALL = (0, 0, 0, 1, 1, 1, 2, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 20, 0x7F, 0x80, 0xFF)


def names():
    """Every function's and label's address and every function's prototype."""
    addresses, prototypes = {}, {}
    for line in NAMES.read_text().splitlines():
        fields = (line.split('\t') + [''] * 7)[:7]
        if line.startswith('#') or fields[1] not in ('function', 'label'):
            continue
        addresses.setdefault(fields[2], int(fields[0], 16))
        if fields[1] == 'function':
            prototypes[fields[2]] = fields[5] or PROTOTYPES.get(fields[2], HANDLER if fields[2].startswith(HANDLERS) else '')
    for line in SIDECAR.read_text().splitlines():
        entry = json.loads(line)
        addresses.setdefault(entry['name'], int(entry['address'], 16))
        if entry['name'].startswith(HANDLERS):
            prototypes.setdefault(entry['name'], HANDLER)
    return addresses, prototypes


def sidecar():
    return {int(entry['address'], 16): entry for entry in map(json.loads, SIDECAR.read_text().splitlines())}


def build(work, addresses):
    """The C and the shims linked at CODE: its bytes and its functions'
    addresses."""
    shims = work / 'shims.s'
    lines = []
    for name, (load, routine, after) in SHIMS.items():
        lines.append('.globl %s\n%s: %s jsr 0x%x; %s rts\n' % (name, name, load, addresses[routine], after))
    shims.write_text(''.join(lines).replace(';', '\n'))
    objects = []
    for source in sorted((PROTOTYPE / 'rewritten').glob('*.c')):
        objects.append(work / (source.stem + '.o'))
        subprocess.run([*GCC, '-c', '-o', objects[-1], source], check=True)
    subprocess.run([GCC[0], '-mcpu=cpu32', '-c', '-o', work / 'shims.o', shims], check=True)
    objects.append(work / 'shims.o')
    undefined = set(re.findall(r' U (\S+)', subprocess.run(
        ['m68k-linux-gnu-nm', *objects], capture_output=True, text=True, check=True).stdout))
    defined = set(re.findall(r' [TDBRdbr] (\S+)', subprocess.run(
        ['m68k-linux-gnu-nm', *objects], capture_output=True, text=True, check=True).stdout))
    missing = sorted(undefined - defined - set(addresses))
    if missing:
        sys.exit('named nowhere: ' + ' '.join(missing))
    linked = work / 'c.elf'
    libgcc = subprocess.run([*GCC, '-print-libgcc-file-name'], capture_output=True, text=True, check=True).stdout.strip()
    subprocess.run(['m68k-linux-gnu-ld', '-Ttext=0x%x' % CODE, '-o', linked, *objects,
                    *('--defsym=%s=0x%x' % (n, addresses[n]) for n in sorted(undefined - defined)), libgcc,
                    '-e', '0', '-z', 'max-page-size=4'], check=True, capture_output=True)
    subprocess.run(['m68k-linux-gnu-objcopy', '-O', 'binary', linked, work / 'c.bin'], check=True)
    functions = {n: int(a, 16) for a, n in re.findall(r'^(\S+) T (\S+)$', subprocess.run(
        ['m68k-linux-gnu-nm', linked], capture_output=True, text=True, check=True).stdout, re.M)}
    return (work / 'c.bin').read_bytes(), functions


def pointees(prototypes):
    """The size of each type but char and void the prototypes point at, by
    gcc, from the headers the C includes."""
    types = sorted({t for prototype in prototypes.values() for t in map(pointee, parameters(prototype))
                    if t and t not in ('char', 'void')})
    source = '#include "%s"\n' % (PROTOTYPE / 'rewritten/firmware.h')
    first = source.count('\n') + 1
    source += ''.join('char size_%d[sizeof(%s)];\n' % item for item in enumerate(types))
    command = [*GCC, '-x', 'c', '-S', '-o', '-', '-']
    unknown = {int(line) - first for line in re.findall(r'^<stdin>:(\d+):\d+: error', subprocess.run(
        command, input=source, capture_output=True, text=True).stderr, re.M)}
    # one the headers do not have is of no routine called with a record
    source = '\n'.join(line for i, line in enumerate(source.splitlines(), 1) if i - first not in unknown) + '\n'
    listing = subprocess.run(command, input=source, capture_output=True, text=True, check=True).stdout
    return {types[int(i)]: int(size) for i, size in re.findall(r'\.comm\s+size_(\d+),(\d+)', listing)
            } | {types[int(i)]: int(size) for i, size in re.findall(r'size_(\d+):\s+\.zero\s+(\d+)', listing)}


def parameters(prototype):
    """A prototype's parameters, as written; none of one that takes a
    routine."""
    inside = prototype[prototype.find('(') + 1:prototype.rfind(')')].strip()
    return [] if inside in ('', 'void') or '(*' in inside else [p.strip() for p in inside.split(',')]


def pointee(parameter):
    """The type a parameter points at, or None."""
    match = re.fullmatch(r'(?:const )?([\w ]+?)\s*(?:const )?\*\s*\w*', parameter)
    return match and match.group(1)


class Ram:
    """The RAM when a routine is called."""

    def __init__(self, data):
        self.data = data

    def __eq__(self, other):
        return isinstance(other, Ram) and self.data == other.data

    def __repr__(self):
        return 'RAM'


def first_difference(image, again, ours):
    """Where two traces differ, the index, and what differs there, or
    None: again is the image's, the stack filled otherwise."""
    for i in range(max(len(image), len(ours))):
        x, y = (side[i] if i < len(side) else None for side in (image, ours))
        if x == y:
            continue
        if x is None or y is None or len(x) != len(y) or i >= len(again) or len(again[i]) != len(x):
            return i, 'image %s, C %s' % (x, y)
        for a, b, c in zip(x, again[i], y):
            if a == c:
                continue
            if isinstance(a, Record) and isinstance(b, Record) and isinstance(c, Record):
                at = differing(a, b, c)
                if at is None:
                    continue
                return i, '%s: +0x%x of the record: image %s, C %s' % (x[0], at, a, c)
            if isinstance(a, Ram) and isinstance(c, Ram):
                at = next(n for n in range(RAM_SIZE) if a.data[n] != c.data[n])
                return i, '%s: RAM at 0x%x by then: image %s, C %s' % (
                    x[0], RAM + at, a.data[at:at + 4].hex(), c.data[at:at + 4].hex())
            return i, 'image %s, C %s' % (x, y)
    return None


def result_size(prototype):
    """A prototype's result's size: 0 for none."""
    head = prototype.split('(')[0]
    if '*' in head:
        return 4
    return SIZES.get(head.split()[0] if head.split() else '', 4)


def slots(entry, prototype):
    """A routine's arguments, each its offset from the stack pointer at
    entry in the original's slots and its size: its prototype's, or the
    sidecar's where a type is not of a size known here."""
    inside = prototype[prototype.find('(') + 1:prototype.rfind(')')].strip()
    if prototype and '...' not in inside and '(*' not in inside:
        found, offset = [], 4
        for part in [] if inside in ('', 'void') else inside.split(','):
            size = 4 if '*' in part else SIZES.get(part.replace('const', '').split()[0])
            if size is None:
                break
            found.append((offset, size))
            offset += max(size, 2)
        else:
            return found
    return sorted((s['offset'], s['size']) for s in entry.get('stack', []))


Left = collections.namedtuple('Left', 'ram eeprom result stop')


class Side:
    """The image's copy or the C's, on a machine of its own: what one
    case's run does."""

    def __init__(self, image, code, functions, addresses, by_address, sizes, is_c):
        self.is_c, self.by_address, self.addresses, self.sizes = is_c, by_address, addresses, sizes
        m = self.m = mc683xx.Machine()
        m.map(0, 0x80000, contents=image)
        m.map(RAM, RAM_SIZE)
        m.map(CODE, CODE_SIZE, contents=code)
        m.map(STACK, STACK_SIZE)
        m.map(EEPROM, EEPROM_SIZE)
        for start, size in DEVICES:
            m.map(start, size)
            m.add_pre_read_hook(self.device_read, start, start + size - 1)
            m.add_write_hook(self.device_write, start, start + size - 1)
        m.set_stop_on_fault(True)
        m.set_stop_on_exception(None)
        self.entries = {}
        native = {a for a, e in by_address.items() if e.get('family') in NATIVE_FAMILIES or e['name'] in NATIVE}
        for address in by_address:
            if address not in native:
                self.entries[address] = address
        for name, at in functions.items():
            if name in addresses and name not in NATIVE:
                self.entries[at] = addresses[name]
        for at in self.entries:
            m.add_code_hook(self.called, at, at)
        m.add_code_hook(self.returning, 0, CODE + CODE_SIZE - 1, opcode=(0xFFFF, RTS))
        self.coverage = m.add_coverage(0, 0x7FFFF, 'execute')

    def device_read(self, pending, data):
        for i in range(len(data)):
            data[i] = self.random.choice(SMALL + (self.random.randrange(256),))
        self.trace.append(('read', pending.address, pending.size))

    def returning(self, instruction):
        """Leaves nothing of a routine's frame for the next to find."""
        self.m.poke_bytes(STACK, bytes([self.unset]) * (self.m.read_register('A7') - STACK))

    def device_write(self, access):
        self.trace.append(('write', access.address, access.size, access.value))

    def long(self, at):
        return int.from_bytes(self.m.peek_bytes(at, 4), 'big')

    def text(self, at):
        out = b''
        while len(out) < TEXT_LIMIT:
            try:
                byte = self.m.peek_bytes(at + len(out), 1)
            except mc683xx.BusError:
                # a random address, with no memory there
                return out
            if byte == b'\0':
                return out
            out += byte
        return out

    def meddle(self, draw):
        """What another task, the console's or the kernel's clock, may ask
        of the loop's while it waits."""
        if draw.random() < 0.15:
            address, data = draw.choice(REQUESTS)
            self.m.poke_bytes(address, data)

    def value(self, raw):
        """An argument as compared: a pointer to the stack or to text of
        the C's or the ROM's as what it is."""
        if len(raw) != 4:
            return raw
        at = int.from_bytes(raw, 'big')
        if STACK <= at < STACK + STACK_SIZE:
            return 'stack'
        if at in self.entries:
            return self.entries[at].to_bytes(4, 'big')
        if CODE <= at < CODE + CODE_SIZE or 0x400 <= at < 0x4D000:
            text = self.text(at)
            if len(text) > 1 and all(9 <= c < 127 for c in text):
                return text
        return raw

    def argument(self, name, place, raw, pointers):
        """An argument as compared: a pointer to text as the text, one into
        the stack as the record there, and another as value() has it."""
        inside = parameters(self.prototypes.get(name, ''))
        parameter = inside[place] if place < len(inside) else ''
        kind, at = pointee(parameter), int.from_bytes(raw, 'big')
        on_stack = STACK <= at < STACK + STACK_SIZE
        if len(raw) != 4 or on_stack and parameter and not kind:
            return raw
        if place in OUTPUTS.get(name, {}) and name not in READ_TOO or place in ANSWERED.get(name, ()):
            return self.value(raw)
        if kind == 'char' and (on_stack or CODE <= at < CODE + CODE_SIZE or 0x400 <= at < 0x4D000):
            return Record(self.text(at) + b'\0', {})
        if not on_stack:
            return self.value(raw)
        size = READS.get(name, {}).get(place, self.sizes.get(kind))
        if isinstance(size, tuple):
            size = pointers[size[0]]
        if size is None:
            sys.exit('%s: argument %d points into the stack, and READS does not say at what' % (name, place))
        data = self.m.peek_bytes(at, min(size, STACK + STACK_SIZE - at))
        longs = {i: self.value(data[i:i + 4]) for i in range(0, len(data) - 3, 2)}
        return Record(data, {i: v for i, v in longs.items() if v != 'stack'})

    def called(self, instruction):
        at = instruction.pc
        if at == self.start:
            self.start = None
            return
        m = self.m
        address = self.entries[at]
        entry = self.by_address.get(address, {'name': '0x%x' % address})
        name = entry['name']
        sp = m.read_register('A7')
        back = self.long(sp)
        from_c = CODE <= back < CODE + CODE_SIZE
        values, at_c, pointers, raws = [], 4, [], []
        fixed = VARIADIC.get(name)
        if fixed is not None:
            offset = 4
            raws = [m.peek_bytes(sp + offset + 4 * i, 4) for i in range(fixed + 1)]
            pointers = [int.from_bytes(r, 'big') for r in raws]
            values = [self.argument(name, place, r, pointers) for place, r in enumerate(raws)]
            offset += 4 * (fixed + 1)
            for kind in re.findall(rb'%[-+ #0-9.]*l?([a-zA-Z%])', self.text(pointers[fixed])):
                if kind == b'%':
                    continue
                size = 8 if kind in b'feEgG' else 4
                if self.text(pointers[fixed]) == INTEGER_AS_REAL and len(values) == fixed + 3:
                    size = 4
                raw = m.peek_bytes(sp + offset, size)
                at = int.from_bytes(raw, 'big')
                if kind == b's' and (STACK <= at < STACK + STACK_SIZE or CODE <= at < CODE + CODE_SIZE or 0x400 <= at < 0x4D000):
                    # what the text says, one made for the call too
                    values.append(self.text(at))
                else:
                    values.append(raw)
                offset += size
        else:
            for place, (offset, size) in enumerate(slots(entry, self.prototypes.get(name, ''))):
                where = sp + offset
                if from_c:
                    where = sp + at_c + (4 - size if size < 4 else 0)
                    at_c += max(size, 4)
                raw = m.peek_bytes(where, size)
                pointers.append(int.from_bytes(raw, 'big') if size == 4 else 0)
                raws.append(raw)
            values = [self.argument(name, place, raw, pointers) for place, raw in enumerate(raws)]
        text = self.text(pointers[fixed]) if fixed is not None else b''
        if text == DRIFT_FORMAT and values[4] == b'\0' * 4:
            # the slope, which the image leaves unset
            values[5] = 'unset'
        ram = m.peek_bytes(RAM, RAM_SIZE)
        if self.ram is None or self.ram.data != ram:
            self.ram = Ram(ram)
        self.trace.append((name, *values, self.ram))
        if self.running == 'pllp_task':
            self.meddle(random.Random('%s/%d/other' % (self.seed, self.calls)))
        self.calls += 1
        if self.calls >= self.limit:
            self.m.stop_request().request()
            return
        draw = random.Random('%s/%d' % (self.seed, self.calls))
        if name == 'psos_request_x':
            m.poke_bytes(pointers[1], message(draw, pointers[0]))
        if name == 'task_stack_info':
            for at, place in zip(pointers[1:], STACK_ANSWERS):
                m.poke_bytes(at, draw.choice(place).to_bytes(4, 'big'))
        if name == 'psos_ident':
            m.poke_bytes(pointers[1], draw.choice(TASKS).to_bytes(4, 'big'))
        for place, what in OUTPUTS.get(name, {}).items():
            pointer = pointers[place] if place < len(pointers) else 0
            if pointer == 0:
                continue
            data = (struct.pack('>f', draw.choice(FLOATS)) if what == 'f' else b'text%d\0' % (self.calls % 10) if what == 't'
                    else draw.choice((0, 0x1E80)).to_bytes(4, 'big') if what == 'p'
                    else bytes(draw.choice(SMALL) for _ in range(what)))
            if what == 't' and text in SHORT_FORMATS:
                # a piece of a text, which its buffer has room for
                data = SHORT_FORMATS[text](int.from_bytes(values[2], 'big')) + b'\0'
            m.poke_bytes(pointer, data)
        prototype = self.prototypes.get(name, '')
        answer = draw.choice(SMALL) if draw.random() < 0.9 else draw.getrandbits(32)
        if name in ('gps_receive', 'psos_request_x'):
            answer = draw.choice((0, 0, 7, 0x81))
        if name in ANSWERS:
            answer = draw.choice(ANSWERS[name])
        if name == 'record_checksum':
            answer = draw.choice((WARM_CHECKSUM, 7))
        if name == 'gps_script':
            answer = draw.choice((0x47CD8, 0x47C90, 0x47D5C, 0x47D70, 0x47D50))
        if name in ADVANCES:
            answer = pointers[ADVANCES[name]] + 1
        if prototype.split('(')[0].split()[:1] == ['float']:
            answer = struct.unpack('>I', struct.pack('>f', draw.choice(FLOATS)))[0]
        if from_c and result_size(prototype) in (1, 2):
            # the callee's upper bytes are not a caller's to read
            answer &= (1 << 8 * result_size(prototype)) - 1
        m.write_register('D0', answer)
        for register in ('D1', 'A0', 'A1'):
            m.write_register(register, draw.getrandbits(31) & ~1)
        if from_c and '*' in prototype.split('(')[0]:
            # gcc's callers take a pointer from A0
            m.write_register('A0', answer)
        m.write_register('A7', sp + 4)
        m.write_register('PC', back)

    def run(self, start, prototypes, seed, ram, eeprom, arguments, unset=UNSET):
        m = self.m
        self.unset, self.ram = unset, None
        self.prototypes, self.seed, self.trace, self.calls = prototypes, seed, [], 0
        self.random = random.Random(seed)
        self.running = seed.split('/')[0]
        self.limit = CALL_LIMITS.get(self.running, CALL_LIMIT)
        m.poke_bytes(RAM, ram)
        m.poke_bytes(EEPROM, eeprom)
        m.poke_bytes(STACK, bytes([unset]) * STACK_SIZE)
        for i in range(8):
            m.write_register('D%d' % i, 0x11111111 * i)
        for i in range(7):
            m.write_register('A%d' % i, STACK + 0x8000)
        sp = STACK + STACK_SIZE - 0x400
        m.poke_bytes(sp, RETURN.to_bytes(4, 'big') + arguments)
        # SR first: it says which stack pointer A7 is
        m.write_register('SR', 0x2700)
        m.write_register('A7', sp)
        self.start = start
        m.stop_request().withdraw()
        end = m.run_limited(begin=start, reach=RETURN, instructions=ENDLESS_INSTRUCTIONS if self.running in ENDLESS else INSTRUCTIONS).end
        kind = type(end).__name__
        limited = self.calls >= self.limit
        returned = m.read_register('PC') == RETURN
        # which address faulted, or which exception came
        self.stop = None if returned or limited else getattr(getattr(end, 'fault', None), 'address', None) or str(getattr(end, 'vector', ''))
        return 'returned' if returned else 'limit' if limited else kind + ' ' + str(end)

    def left(self):
        """What a run leaves: the RAM, the EEPROM, D0 and D1, and how it
        stopped short."""
        m = self.m
        return Left(m.peek_bytes(RAM, RAM_SIZE), m.peek_bytes(EEPROM, EEPROM_SIZE),
                    m.read_register('D0') << 32 | m.read_register('D1'), self.stop)


def fill(draw):
    ram = bytearray(draw.choice(SMALL) if draw.random() < 0.97 else draw.randrange(256) for _ in range(RAM_SIZE))
    for at in FLOAT_CELLS:
        ram[at - RAM:at - RAM + 4] = struct.pack('>f', draw.choice(FLOATS) * draw.choice((1, 1, 0.5, 0.999)))
    for at, (layout, values) in PRESETS.items():
        ram[at - RAM:at - RAM + struct.calcsize(layout)] = struct.pack(layout, draw.choice(values))
    ram[0x12FA:0x1318] = draw.choice((b'58501A\0' + b'y' * 8, b'other\0' + b'y' * 9)) + b'12\0' + b'y' * 12
    for at, number in EXCHANGES.items():
        ram[at - RAM:at - RAM + 4] = number.to_bytes(4, 'big')
    return bytes(ram)


def eeprom_fill(draw):
    """An EEPROM whose identification and lifetime records are good in
    half the cases, and its settings' slots in some."""
    eeprom = bytearray(draw.choice(SMALL) for _ in range(EEPROM_SIZE))
    eeprom[0x22:0x40] = draw.choice((b'58501A\0' + b'x' * 8, b'text1\0' + b'x' * 9)) + b'12\0' + b'x' * 12
    if draw.random() < 0.7:
        eeprom[0x42:0x4A] = LIFETIME.to_bytes(8, 'big')
    if draw.random() < 0.5:
        for start, end in ((0x20, 0x40), (0x40, 0x80)):
            total = sum(eeprom[start + 2:end]) & 0xFF
            eeprom[start:start + 2] = bytes((total, 0xFF - total))
    for start in (0x80, 0xC0):
        eeprom[start:start + 2] = draw.choice((b'\x53\x13', b'\x53\x13', b'\xff\x13'))
        eeprom[start + 4:start + 8] = draw.choice((0, 1, 2, 0xFFFFFFFF)).to_bytes(4, 'big')
        eeprom[start + 8:start + 16] = draw.choice((b'Fiji_EGE', b'Fiji_EGE', b'Fiji\0\0\0\0'))
        if draw.random() < 0.8:
            eeprom[start + 2:start + 4] = (sum(eeprom[start + 8:start + 0x40]) & 0xFFFF).to_bytes(2, 'big')
    return bytes(eeprom)


def arguments_for(draw, entry, prototype):
    """A routine's arguments, in the original's slots and in gcc's: a
    pointer to RAM of its own, a small number or a float."""
    kinds = [p.strip() for p in prototype[prototype.find('(') + 1:prototype.rfind(')')].split(',')] if prototype else []
    original, gcc, buffers = bytearray(), bytearray(), []
    given = GIVEN.get(entry.get('name'), ())
    for i, (offset, size) in enumerate(slots(entry, prototype)):
        kind = kinds[i] if i < len(kinds) else ''
        if '*' in kind:
            what = given[i](draw) if i < len(given) and given[i] else None
            at = what if isinstance(what, int) else RAM + 0x8000 + 0x400 * i
            if isinstance(what, bytes):
                buffers.append((at, what))
            raw = at.to_bytes(4, 'big')
        elif kind.startswith('float'):
            raw = struct.pack('>f', draw.choice(FLOATS))
        elif kind.startswith('double'):
            raw = struct.pack('>d', draw.choice(FLOATS))
        else:
            number = draw.choice(SMALL) if draw.random() < 0.8 else draw.getrandbits(8 * size)
            if i < len(given) and given[i]:
                number = given[i](draw)
            raw = (number & ((1 << 8 * size) - 1)).to_bytes(size, 'big')
        original[len(original):] = b'\0' * (offset - 4 - len(original))
        original += raw
        if size % 2:
            original += b'\xa5'
        signed = kind.startswith(('char', 'int8_t', 'int16_t', 'short')) and raw[0] & 0x80
        gcc += raw if size >= 4 else (b'\xff' if signed else b'\0') * (4 - size) + raw
    return bytes(original), bytes(gcc), buffers


class Checker:
    """What checks a routine: the image's copy and the C's, side by side."""

    def __init__(self, code, functions, addresses, prototypes, by_address, sizes):
        self.functions, self.addresses, self.prototypes, self.by_address = functions, addresses, prototypes, by_address
        self.starts = sorted(by_address)
        # a routine with no prototype has the C's own result
        source = ''.join(path.read_text() for path in sorted((PROTOTYPE / 'rewritten').glob('*.c')))
        self.results = {name: prototypes.get(name) or re.search(r'^(\w[\w *()]*?)\b%s\([^;{]*\)\s*\{' % name, source, re.M).group(1)
                        for name in functions if name in addresses}
        image = IMAGE.read_bytes()
        self.ours = Side(image, code, functions, addresses, by_address, sizes, True)
        self.theirs = Side(image, code, functions, addresses, by_address, sizes, False)

    def check(self, name):
        """Whether a routine's two copies agree over its cases, and the
        lines that say so: its outcome, and the instructions not reached."""
        ours, theirs, prototypes = self.ours, self.theirs, self.prototypes
        address = self.addresses[name]
        entry = self.by_address.get(address, {})
        theirs.m.clear_coverage(theirs.coverage)
        failure, runs = None, collections.Counter()
        for case in range(CASES):
            seed = '%s/%d' % (name, case)
            draw = random.Random(seed)
            ram = fill(draw)
            eeprom = eeprom_fill(draw)
            original, gcc, buffers = arguments_for(draw, entry, prototypes.get(name, ''))
            ram = bytearray(ram)
            for at, data in buffers:
                ram[at - RAM:at - RAM + len(data)] = data
            ram = bytes(ram)
            a = theirs.run(address, prototypes, seed, ram, eeprom, original)
            b = ours.run(self.functions[name], prototypes, seed, ram, eeprom, gcc)
            runs[a.split()[0]] += 1
            its, mine = theirs.left(), ours.left()
            found = None
            if theirs.trace != ours.trace:
                trace = theirs.trace
                theirs.run(address, prototypes, seed, ram, eeprom, original, UNSET_AGAIN)
                found = first_difference(trace, theirs.trace, ours.trace)
            size = result_size(self.results[name])
            if found:
                failure = 'case %d: call %d: %s' % (case, *found)
            elif a.split()[0] != b.split()[0] or its.stop != mine.stop:
                failure = 'case %d: image %s, C %s' % (case, a, b)
            elif its.ram != mine.ram:
                at = next(i for i in range(RAM_SIZE) if mine.ram[i] != its.ram[i])
                failure = 'case %d: RAM at 0x%x: image %s, C %s' % (case, RAM + at, its.ram[at:at + 4].hex(), mine.ram[at:at + 4].hex())
            elif its.eeprom != mine.eeprom:
                failure = 'case %d: the EEPROM differs' % case
            elif a == 'returned' and size:
                mask = (1 << 8 * size) - 1
                x, y = (left.result >> (0 if size == 8 else 32) & mask for left in (its, mine))
                if x != y:
                    failure = 'case %d: result: image 0x%x, C 0x%x' % (case, x, y)
            if failure:
                break
        end = next((at for at in self.starts if at > address), address) if address in self.by_address else address
        body = instructions(address, end)
        reached = theirs.m.coverage(theirs.coverage) & body
        lines = ['%-8s 0x%05x %-32s %4d of %4d instructions reached%s%s' % (
            'DIFFERS' if failure else 'agrees', address, name, len(reached), len(body),
            '' if set(runs) == {'returned'} else ' ' + str(dict(runs)), '\n    ' + failure if failure else '')]
        if left := sorted(body - reached):
            lines.append('    not reached: ' + ' '.join('%x' % a for a in left))
        return failure is None, lines


# a process's own Checker, whose machines cannot be passed between them
checker = None


def start_checker(*arguments):
    global checker
    checker = Checker(*arguments)


def check(name):
    return checker.check(name)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('-v', dest='verbose', action='store_true', help='print the instructions not reached')
    parser.add_argument('--jobs', type=int, default=1, help='how many processes check at once')
    parser.add_argument('names', nargs='*', metavar='NAME')
    arguments = parser.parse_args()
    wanted = arguments.names
    addresses, prototypes = names()
    by_address = sidecar()
    for name, address in addresses.items():
        if address in by_address and name in prototypes:
            by_address[address]['name'] = name
    for name in prototypes:
        # one hand.tsv names that the export does not have yet
        by_address.setdefault(addresses[name], {'name': name})
    with tempfile.TemporaryDirectory() as scratch:
        code, functions = build(pathlib.Path(scratch), addresses)
    routines = sorted((n for n in functions if n in addresses and (not wanted or n in wanted)), key=addresses.get)
    outcomes = collections.Counter()
    with concurrent.futures.ProcessPoolExecutor(
            arguments.jobs, initializer=start_checker,
            initargs=(code, functions, addresses, prototypes, by_address, pointees(prototypes))) as processes:
        for agrees, lines in processes.map(check, routines):
            outcomes['agree' if agrees else 'differ'] += 1
            print('\n'.join(lines if arguments.verbose else lines[:1]), flush=True)
    print('%d agree, %d differ' % (outcomes['agree'], outcomes['differ']))
    return 1 if outcomes['differ'] else 0


def instructions(start, end):
    """The addresses of the instructions from start to its last rts, by
    objdump; a switch's table reads as instructions, which no run
    reaches."""
    text = subprocess.run(['m68k-linux-gnu-objdump', '-D', '-b', 'binary', '-m', 'm68k:cpu32', '--start-address=%d' % start,
                           '--stop-address=%d' % end, str(IMAGE)], capture_output=True, text=True, check=True).stdout
    found = [(int(a, 16), op) for a, op in re.findall(r'^\s*([0-9a-f]+):\t[0-9a-f ]+\t(\S+)', text, re.M)]
    last = max((i for i, (_, op) in enumerate(found) if op in ('rts', 'bras', 'braw')), default=len(found) - 1)
    return {a for a, _ in found[:last + 1]}


if __name__ == '__main__':
    sys.exit(main())
