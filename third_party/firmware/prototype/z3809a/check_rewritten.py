# /// script
# requires-python = ">=3.12"
# dependencies = ["mc683xx==0.9.4"]
# ///
"""Runs each routine of rewritten/, as m68k gcc compiles
it, beside the image's own on mc683xx's CPU32, from the same random states.

    uv run -q check_rewritten.py [--cases N]

The two must return the same result, leave the prototype's state and the
device registers the same, and call the routines outside those files with the
same arguments in the same order, the state and the registers the same at
each call; those routines are stubs, whose results are drawn too.  Each routine must reach every one of its instructions in
the image over its cases.  Prints a line a routine; exits nonzero if any
differs or is not wholly reached.  Needs m68k-linux-gnu gcc and binutils.
"""

import argparse
import collections
import itertools
import pathlib
import random
import struct
import subprocess
import sys
import tempfile

import mc683xx

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
IMAGE = ROOT / 'third_party/firmware/images/z3809a-prototype/z3809a-ital_r_06.bin'
SOURCES = [HERE / 'rewritten/synchronization.c', HERE / 'rewritten/differences.c',
           HERE / 'rewritten/gps_messages.c']
PREFIX = 'm68k-linux-gnu-'
CFLAGS = ['-std=gnu17', '-mcpu=cpu32', '-O1', '-ffreestanding', '-fno-builtin',
          '-fno-tree-loop-distribute-patterns', '-Wall', '-Wextra', '-Werror']
ROM_SIZE = 0x80000
RAM, RAM_SIZE = 0x100000, 0x10000
DEVICES, DEVICES_SIZE = 0xfff000, 0x1000
C_AT, C_SIZE = 0x200000, 0x10000
RETURN = 0x300000
STACK = RAM + RAM_SIZE - 0x100
STACK_LOW = STACK - 0x2000
LIMIT = 10000
STATE, LEAP = 0x102444, 0x101d7a
STATE_SIZE = 0x102c32 - STATE
PORTF, TMSK, TFLG = 0xfffa19, 0xfff920, 0xfff922
LAST_SECOND = 23 << 16 | 59 << 8 | 59
RTS = b'\x4e\x75'

# buffers for the arguments that point: a call's record, its parameters
# and response, two texts, and two ports' addresses, which nothing reads
CALL, PARAMETERS, RESPONSE, TEXT, HEADING = range(0x10a000, 0x10a500, 0x100)
# a request sent, its response, a field program and the record it fills
SENT, ANSWER, PROGRAM, RECORD = 0x10a500, 0x10a700, 0x10a900, 0x10aa00
PORTS = (0x10b000, 0x10b100)
STATUS_MODEL = 0x10b200
# the RAM differences.c names: address and size
STATUS_BYTES, REQUEST, LAMP, ENABLES = (0x10319e, 2), (0x105bc8, 1), (0x101d26, 1), (0x101d84, 8)
# the status registers' layouts, in ROM
STATUS_LAYOUTS = 0x2e1da
LOG_PAGE, LOG_WRITING, LOG_OPEN = (0x101c48, 0x42), (0x101c42, 2), (0x101c8b, 1)
GPS_STATUS, GPS_CHANNELS, GPS_VISIBILITY = (0x100c94, 1), (0x100cbc, 28), (0x100cd8, 0x7c)
ADC_MONITORS, SUPPLY_STEP, STATUS_RATE = (0x101a26, 0x180), (0x101ba6, 1), (0x100c95, 1)
# the Oncore message table: its entries, their size, and the offsets of an
# entry's encoders and match kind
MESSAGES, MESSAGE_COUNT, MESSAGE_SIZE, ENCODERS_AT, MATCH_AT = 0x4ec4e, 0x2f, 56, 6, 0x1e
# log formats in the image, of no argument, and the entries' unused one
FORMATS = (0, 0x30584)

# the routines outside the files: address and the sizes of their arguments,
# whose slots are of 2 bytes for a byte or a word in the image: o is a
# pointer the routine writes through, s text and v what its format takes
STUBS = {
    'fpga_read': (0x4076a, 'b'),
    'fpga_set_bit': (0x409ec, 'bb'),
    'get_gps_datetime': (0x136de, 'll'),
    'status_hardware_condition': (0x2e062, ''),
    'enter_supervisor_mode': (0x13306, ''),
    'set_interrupt_mask': (0x13316, 'w'),
    'scpi_input_source': (0x287b6, 'l'),
    'scpi_console_port': (0x2885e, ''),
    'scpi_check_range': (0x28478, 'lllb'),
    'pllc_request_b': (0x28be2, 'lbb'),
    'pllc_request_c': (0x28c10, 'lbllb'),
    'status_report_from': (0x2aa0e, 'wb'),
    'status_clear_events': (0x271f6, 'l'),
    'error_queue_clear': (0x27226, 'lo'),
    'status_register_set_enable': (0x27108, 'lll'),
    'status_register_get_enable': (0x27150, 'lll'),
    'status_read_event': (0x27192, 'lll'),
    'mutex_lock': (0x10502, 'l'),
    'mutex_unlock': (0x10518, 'l'),
    'log_page_read': (0x2fd64, 'bl'),
    'log_page_clear': (0x30414, 'l'),
    'log_flush': (0x30450, ''),
    'sprintf': (0x5ebb8, 'lsv'),
    'satellite_id_valid': (0x4e0fe, 'bb'),
    'satellite_add_to_set': (0x4e18c, 'bbo'),
    'count_bits': (0x4e1c0, 'l'),
    'log_write': (0x3024a, 'sv'),
    'debug_sprintf': (0x1ebbc, 'osv'),
    'task_debug_message': (0x1ec6c, 's'),
    'status_happening': (0x2df78, 'b'),
    'adc_average': (0x22e8e, 'b'),
    'monitor_average_add': (0x22a8c, 'll'),
    'monitor_filter_add': (0x22af6, 'll'),
    'monitor_out_of_range': (0x22b5a, 'lllb'),
    'read_adc_temp': (0x1ef7e, ''),
    'read_adc_doven': (0x1efcc, ''),
    'read_adc_p15v': (0x1f07c, ''),
    'read_adc_osc_curr': (0x1f0fc, ''),
    'read_adc_5v': (0x1efa4, ''),
    'read_adc_oven': (0x1f024, ''),
    'read_adc_m15v': (0x1f0a4, ''),
    'read_adc_ant_curr': (0x1f130, ''),
    'long_array_get_byte': (0x4df10, 'lbo'),
    'bytes_equal_n': (0x4e8e8, 'lwlw'),
}
# routines the C calls in the image, whose arguments lie alike either way
NATIVE = {'float_to_double': 0x5c246, 'oncore_checksum': 0x4e6ee, 'bytes_to_long': 0x4dfdc}
ENCODER = 'encoder'
STUBS_BYTES_WRITTEN = (ENCODER, 'long_array_get_byte')
# results drawn for a routine in place of any
RESULTS = {'mutex_lock': (0, 0, 0, 0, 7), 'log_page_read': (0, 0, 1), 'scpi_console_port': PORTS[:1],
           'scpi_input_source': (0, 0, 1, 2)}
# each routine: address, end, its arguments' sizes and its result's
ROUTINES = {
    'second_milliseconds_read': (0x479b0, 0x47a12, '', 'w'),
    'capture_handle': (0x47a12, 0x47a22, '', ''),
    'leap_second_begins': (0x47a22, 0x47a54, 'll', 'b'),
    'outputs_arm': (0x47a54, 0x47a66, '', ''),
    'alarm_flag_set': (0x47a66, 0x47a78, 'b', ''),
    'hardware_fault_flag_set': (0x47a78, 0x47a8a, 'b', ''),
    'gps_fault_flag_set': (0x47a8a, 0x47a9c, 'b', ''),
    'running_flag_set': (0x47a9c, 0x47aae, 'b', ''),
    'output_enable_flag_set': (0x47aae, 0x47ac0, 'b', ''),
    'alarm_flags_update': (0x47ac0, 0x47b00, 'b', ''),
    'gps_fault_update': (0x47b00, 0x47b16, 'b', ''),
    'hardware_fault_update': (0x47b16, 0x47b34, '', ''),
    'mark_is_due': (0x47b34, 0x47b7c, 'll', 'b'),
    'mark_update': (0x47b7c, 0x47c2e, 'w', ''),
    'alarm_output_set': (0x407fa, 0x40842, 'b', ''),
    'input_capture_2_enable': (0x458f6, 0x45908, '', ''),
    'status_update_rqs': (0x28a74, 0x28ac0, '', ''),
    'happening_buffer_clear': (0x2e086, 0x2e0a4, 'r', ''),
    'scpi_set_common_CLS': (0x28e78, 0x28eac, 'prc', 'l'),
    'scpi_set_common_ESE': (0x28ed0, 0x28f62, 'prc', 'l'),
    'scpi_query_common_ESE': (0x28f62, 0x28fb6, 'prc', 'l'),
    'scpi_query_common_ESR': (0x28fb6, 0x28fd4, 'prc', 'l'),
    'scpi_set_common_SRE': (0x29076, 0x29102, 'prc', 'l'),
    'scpi_query_common_SRE': (0x29102, 0x29154, 'prc', 'l'),
    'scpi_query_common_STB': (0x29154, 0x29170, 'prc', 'l'),
    'scpi_set_STATus_PRESet': (0x29970, 0x299ae, 'prc', 'l'),
    'scpi_set_STATus_PRESet_ALARm': (0x299ae, 0x299ee, 'prc', 'l'),
    'log_read': (0x300ac, 0x3024a, 'nth', 'l'),
    'channel_position_satellite': (0x4e140, 0x4e18c, 'k', 'b'),
    'visible_satellites': (0x4e1de, 0x4e27a, 'mq', 'b'),
    'log_event': (0x30292, 0x30414, 'e', 'l'),
    'hmon_check_supplies': (0x22bb2, 0x22e8e, '', ''),
    'oncore_decode_fields': (0x4e078, 0x4e0fe, 'sdg', 'a'),
    'gps_request_build': (0x4e704, 0x4e836, 'xysd', 'w'),
    'gps_response_match': (0x4e91a, 0x4eb4a, 'xszyiAj', 'b'),
}
# switches' tables among the code, which no instruction is in
TABLES = ((0x22bfa, 0x22c0a), (0x302b4, 0x302dc), (0x4e95e, 0x4e96e), (0x4ea1e, 0x4ea24))
# instructions no case reaches: a match of a kind past the last, which no
# entry of the message table has
NOT_REACHED = {0x4eb3e}
SIZES = {'b': 1, 'w': 2, 'l': 4, 'a': 4, '': 0}
# the values of the arguments that are not any byte, word or long
POINTERS = {'r': (RESPONSE,), 'p': (PARAMETERS,), 'c': (CALL,), 't': (0, TEXT), 'h': (0, HEADING),
            's': (SENT,), 'd': (RECORD,), 'g': (PROGRAM,), 'A': (ANSWER,),
            'n': (-1, 0, 1, 2, 3, 100, 224, 225, 226, 400), 'm': (RESPONSE,), 'q': (0, TEXT)}
# arguments drawn otherwise: a byte or a word each
SMALL = {'k': 'b', 'e': 'b', 'x': 'w', 'y': 'b', 'z': 'b', 'i': 'w', 'j': 'w'}


def compile_c(folder):
    """The C, linked at C_AT with each outside name at a stub of its own:
    its bytes, and its functions' and stubs' addresses."""
    stubs = {name: C_AT + C_SIZE - 0x100 + 4 * n for n, name in enumerate(STUBS)}
    data = {'status_byte': STATUS_BYTES[0], 'service_request_enable': STATUS_BYTES[0] + 1,
            'status_request_service': REQUEST[0], 'led_alarm': LAMP[0], 'status_enable': ENABLES[0],
            'status_register_layouts': STATUS_LAYOUTS,
            'log_page_buffer': LOG_PAGE[0], 'log_page_number': LOG_PAGE[0] + 0x40,
            'log_write_page_number': LOG_WRITING[0], 'log_write_page_open': LOG_OPEN[0], 'log_mutex': 0x101bea,
            'gps_status_received': GPS_STATUS[0], 'gps_channels': GPS_CHANNELS[0],
            'gps_visibility': GPS_VISIBILITY[0], 'scpi_param_STATus_ENABle': 0x32280,
            'scpi_action_STATus_PRESet': 0x413f0, 'adc_monitors': ADC_MONITORS[0],
            'hmon_supply_step': SUPPLY_STEP[0], 'oncore_messages': MESSAGES, 'gps_status_rate': STATUS_RATE[0], **NATIVE, 'synchronization': STATE, 'nv_leap_settings': LEAP, 'sim_portf0': PORTF, 'gpt_tmsk': TMSK, 'gpt_tflg': TFLG}
    elf, raw = folder / 'c.elf', folder / 'c.bin'
    symbols = ['-Wl,--defsym=%s=0x%x' % item for item in (stubs | data).items()]
    subprocess.run([PREFIX + 'gcc', *CFLAGS, '-nostdlib', '-static', '-Wl,-Ttext=0x%x' % C_AT, '-Wl,-e0',
                    '-Wl,--build-id=none', *symbols, *SOURCES, '-o', elf], check=True)
    subprocess.run([PREFIX + 'objcopy', '-O', 'binary', '-j', '.text', '-j', '.rodata*', elf, raw], check=True)
    names = subprocess.run([PREFIX + 'nm', elf], check=True, capture_output=True, text=True).stdout
    return raw.read_bytes(), {f[2]: int(f[0], 16) for f in map(str.split, names.splitlines()) if len(f) == 3}, stubs


class Side:
    """The image's copy or gcc's: where its routines and stubs are, and
    whether a byte or word argument has a 4-byte slot."""

    def __init__(self, machine, addresses, stubs, is_c):
        self.machine, self.addresses, self.is_c = machine, addresses, is_c
        self.calls, self.results, self.active = [], [], False
        encoder_addresses = encoders(machine)
        for name, address in stubs.items():
            if address in encoder_addresses:
                continue
            machine.poke_bytes(address, RTS)
            machine.add_code_hook(self.stub(name), begin=address, end=address + 2)
        for address in encoder_addresses:
            machine.poke_bytes(address, RTS)
            machine.add_code_hook(self.stub(ENCODER), begin=address, end=address + 2)

    def slot(self, size, value):
        if size in POINTERS:
            return struct.pack('>I', value & 0xffffffff)
        size = SMALL.get(size, size)
        if size == 'l' or self.is_c:
            return struct.pack('>I', value & 0xffffffff)
        return struct.pack('>H', value & 0xffff) if size == 'w' else bytes([value & 0xff, 0xa5])

    def text(self, at):
        return self.machine.peek_bytes(at, 80).split(b'\0', 1)[0].decode('latin1')

    def argument(self, at, size):
        if size in 'los':
            return struct.unpack('>I', self.machine.peek_bytes(at, 4))[0], 4
        if self.is_c:
            at += 4 - SIZES[size]
        value = int.from_bytes(self.machine.peek_bytes(at, SIZES[size]), 'big')
        return value, 4 if self.is_c else 2

    def written(self, at):
        """A pointer a stub writes through, as compared."""
        return 'stack' if at >= STACK_LOW else at

    def stub(self, name):
        arguments = 'lbo' if name == ENCODER else STUBS[name][1]

        # which is an encoder too, and called as one in the table
        label = ENCODER if name == 'long_array_get_byte' else name

        def called(_):
            if not self.active:
                return
            at = self.machine.read_register('A7') + 4
            values = []
            kinds = arguments
            while kinds:
                size, kinds = kinds[0], kinds[1:]
                if size == 'v':
                    kinds = 'l' * (values[-1].count('%') + values[-1].count('%.2f'))
                    continue
                value, step = self.argument(at, size)
                values.append(self.text(value) if size == 's' else value)
                at += step
            result = self.results[len(self.calls) % len(self.results)]
            if name == 'get_gps_datetime':
                date, time, unset = result[1]
                self.machine.poke_bytes(values[0], struct.pack('>I', date))
                self.machine.poke_bytes(values[1], struct.pack('>I', time))
                values, value = list(map(self.written, values)), unset
            else:
                choices = RESULTS.get(name)
                value = choices[result[0] % len(choices)] if choices else result[0]
            if name == 'error_queue_clear':
                at = values.pop()
                self.machine.poke_bytes(at, struct.pack('>I', value if len(self.calls) < 4 else 0))
                values.append(self.written(at))
            elif name == 'satellite_add_to_set':
                at = values.pop()
                held = struct.unpack('>I', self.machine.peek_bytes(at, 4))[0]
                self.machine.poke_bytes(at, struct.pack('>I', held | 1 << values[1] % 32))
                values += [self.written(at), held]
            elif name == 'debug_sprintf':
                at = values.pop(0)
                self.machine.poke_bytes(at, values[0].encode() + b'\0')
                values.append(self.written(at))
            elif name in STUBS_BYTES_WRITTEN:
                at = values.pop()
                self.machine.poke_bytes(at, bytes([value & 0xff]))
                values.append(self.written(at))
                value = at + 1
            elif name == 'bytes_equal_n':
                texts = [self.machine.peek_bytes(at, n) if n < 0x100 else b'' for at, n in (values[:2], values[2:])]
                values = [values[1], values[3], *texts]
                value = int(values[0] == values[1] and texts[0] == texts[1])
            self.calls.append((label, *values, self.memory()))
            self.machine.write_register('D0', value)
            for register in ('D1', 'A0', 'A1'):
                self.machine.write_register(register, 0xdeadbeef)
            if self.is_c:
                # where m68k gcc takes a pointer result
                self.machine.write_register('A0', value)
        return called

    def memory(self):
        """The case's state, as it is."""
        return {address: self.machine.peek_bytes(address, len(contents)) for address, contents in self.state.items()}

    def run(self, name, arguments, state, results, d1):
        kinds, kind = ROUTINES[name][2], ROUTINES[name][3]
        self.calls, self.results, self.active, self.state = [], results, True, state
        for address, contents in state.items():
            self.machine.poke_bytes(address, contents)
        frame = struct.pack('>I', RETURN) + b''.join(map(self.slot, kinds, arguments))
        sp = STACK - len(frame)
        self.machine.poke_bytes(sp, frame)
        self.machine.write_register('A7', sp)
        self.machine.write_register('D1', d1)
        end = self.machine.run_limited(begin=self.addresses[name], reach=RETURN, instructions=LIMIT)
        self.active = False
        if self.machine.read_register('PC') != RETURN:
            raise RuntimeError('%s: %s' % (name, end))
        result = self.machine.read_register('A0' if kind == 'a' and self.is_c else 'D0') & ((1 << 8 * SIZES[kind]) - 1)
        return result, self.calls, self.memory()


def encoders(machine):
    """The encoders the message table names."""
    found = set()
    for entry in range(MESSAGES, MESSAGES + MESSAGE_COUNT * MESSAGE_SIZE, MESSAGE_SIZE):
        found |= set(struct.unpack('>4I', machine.peek_bytes(entry + ENCODERS_AT, 16)))
    return found - {0}


def draw_message(r, machine):
    """A request sent, a response and the arguments that say which each is:
    each kind of match as often, and mostly a response that nearly answers."""
    by_kind = collections.defaultdict(list)
    for message in range(MESSAGE_COUNT):
        entry = machine.peek_bytes(MESSAGES + message * MESSAGE_SIZE, MESSAGE_SIZE)
        if any(entry[:4]):
            by_kind[entry[MATCH_AT]].append(message)
    message = r.choice(by_kind[r.choice(sorted(by_kind))])
    sent = bytearray(r.choice([0, 0, 1, 2, 255, r.randrange(256)]) for _ in range(64))
    answer = bytearray(sent)
    height = r.choice([-100001, -100000, 0, 1799999, 1800000, 1800001, 5500])
    struct.pack_into('>i', sent, 12, height)
    struct.pack_into('>i', answer, 12, height + r.choice([-3, -2, 0, 2, 3]))
    sent[8] = answer[8] = r.choice([0, 1])
    if r.random() < 0.3:
        answer[4:8], answer[8:12] = answer[8:12], sent[4:8]
    if r.random() < 0.3:
        answer[4:7] = 0, sent[5], -sent[6] & 0xff
    if r.random() < 0.3:
        answer[r.randrange(4, 20)] ^= 1
    length = r.choice([7, 8, 17, 20])
    index = message if r.random() < 0.85 else r.choice([15, r.randrange(MESSAGE_COUNT)])
    arguments = {'x': message, 'i': index, 'y': r.choice([0, 0, 0, 1, 2]), 'z': length,
                 'j': length + r.choice([0, 0, 0, 1, 4])}
    return {SENT: bytes(sent), ANSWER: bytes(answer)}, arguments


def draw_program(r):
    """A field program, its end a -128, any byte in it but few repeats."""
    codes = [-127, -126, -125, 0, 1, 2, 3, 4, -1, -2, -3, -63, -64, -100]
    weights = [3, 2, 2, 2, 3, 3, 2, 2, 1, 2, 2, 0.1, 1, 1]
    return bytes(code & 0xff for code in r.choices(codes, weights, k=r.randrange(14))) + b'\x80\x80'


def draw(random_state, machine):
    """A state, the stubs' results and the arguments' pool, the values the
    code compares with drawn often."""
    r = random_state
    dates = [r.randrange(1, 1 << 20) for _ in range(2)]
    times = [LAST_SECOND, *(r.randrange(24) << 16 | r.randrange(60) << 8 | r.randrange(61) for _ in range(2))]
    state = bytearray(r.randbytes(STATE_SIZE))
    count = r.choice([0, 1, 998, 999, 1000, 1001, r.randrange(1000)])
    struct.pack_into('>iIiIB', state, 0x102c1e - STATE, count, r.choice(dates), r.choice([59, 59, 60, 61]),
                     r.choice(times), r.choice([0, 1, 255]))
    state[0x102c30 - STATE] = r.choice([0, 1, 1, 2, 3])
    state[0x102c31 - STATE] = r.choice([0, 1, 1, 2, 2])
    leap = struct.pack('>IiB', r.choice(dates), r.choice([59, 61, 61]), r.choice([0, 1, 255]))
    memory = {STATE: bytes(state), LEAP: leap, PORTF: r.randbytes(1), TMSK: r.randbytes(2), TFLG: r.randbytes(2)}
    enables = r.choices([0, 0x20, 0xff, 0xa8], k=2)
    entry = lambda: r.randbytes(8) + struct.pack('>I', r.choice(FORMATS)) + r.randbytes(8)  # noqa: E731
    page = r.randrange(75)
    memory |= {
        CALL: r.randbytes(0x12) + struct.pack('>I', r.choice(PORTS)) + r.randbytes(4) + struct.pack('>I', STATUS_MODEL),
        PARAMETERS: r.randbytes(2) + struct.pack('>h', r.choice([-1, 0, 255, 256])),
        RESPONSE: struct.pack('>h', r.choice(enables)) + r.randbytes(8), TEXT: r.randbytes(80), HEADING: r.randbytes(80),
        STATUS_BYTES[0]: bytes(r.choice([0, 0x40, 0x80, 0xff, 1]) for _ in range(2)),
        REQUEST[0]: r.randbytes(1), LAMP[0]: r.randbytes(1), ENABLES[0]: struct.pack('>ii', *enables),
        LOG_PAGE[0]: r.randbytes(4) + entry() + entry() + entry() + struct.pack('>h', r.choice([page, 0, 33, 74])),
        LOG_WRITING[0]: struct.pack('>h', r.choice([page, 0, 33, 74])), LOG_OPEN[0]: r.choice([b'\0', b'\1']),
        GPS_STATUS[0]: r.choice([b'\0', b'\1', b'\1']), GPS_CHANNELS[0]: r.randbytes(GPS_CHANNELS[1]),
        GPS_VISIBILITY[0]: bytes([r.choice([0, 1, 1]), 0, r.choice([0, 3, 11, 12, 13, 255])]) + r.randbytes(0x79)}
    sent, words = draw_message(r, machine)
    memory |= sent
    memory |= {PROGRAM: draw_program(r), RECORD: r.randbytes(0x200), STATUS_RATE[0]: r.randbytes(1),
               ADC_MONITORS[0]: b''.join(r.randbytes(46) + r.choice([b'\0', b'\1']) + b'\0' for _ in range(8)),
               SUPPLY_STEP[0]: bytes([r.choice([0, 1, 2, 2, 3, 4, 4, 5, 6, 6, 7, 8, 255])])}
    results = [(r.choice([0, r.randrange(1 << 8), r.randrange(1 << 16)]),
                (r.choice(dates), r.choice(times), r.choice([0, 0, 0, 1]))) for _ in range(5)]
    pool = {kind: lambda _, values=values: r.choice(values) for kind, values in POINTERS.items()}
    pool |= {kind: lambda _, value=value: value for kind, value in words.items()}
    pool |= {'k': lambda _: r.randrange(1, 7), 'e': lambda _: r.randrange(-1, 22), 'l': lambda n: r.choice(times) if n else r.choice(dates), 'b': lambda _: r.choice([0, 1, 2, 255]),
            'w': lambda _: r.choice([0, 499, 500, 999, r.randrange(1 << 16)])}
    return memory, results, pool


def instructions(start, end):
    """The addresses of the image's instructions, its tables skipped."""
    found = set()
    for low, high in [t for t in TABLES if start <= t[0] < end] + [(end, end)]:
        listing = subprocess.run([PREFIX + 'objdump', '-D', '-b', 'binary', '-m', 'm68k:cpu32',
                                  '--start-address=0x%x' % start, '--stop-address=0x%x' % low, IMAGE],
                                 check=True, capture_output=True, text=True).stdout
        found |= {int(line.split(':')[0], 16) for line in listing.splitlines()
                  if line.startswith('   ') and len(line.split('\t')) > 2 and line.split('\t')[2].strip()}
        start = high
    return found


def difference(theirs, ours):
    """The first of a case's calls, result or state that differs."""
    for n, (call, other) in enumerate(itertools.zip_longest(theirs[1], ours[1])):
        if call != other:
            if not call or not other or call[:-1] != other[:-1]:
                return 'call %d: image %s, C %s' % (n, call and call[:-1], other and other[:-1])
            return 'call %d: %s: the state by then, %s' % (n, call[0], state_difference(call[-1], other[-1]))
    if theirs[0] != ours[0]:
        return 'returns 0x%x, the C 0x%x' % (theirs[0], ours[0])
    return state_difference(theirs[2], ours[2])


def state_difference(theirs, ours):
    return next('0x%x: image 0x%x, C 0x%x' % (address + n, a, b) for address, contents in theirs.items()
                for n, (a, b) in enumerate(zip(contents, ours[address])) if a != b)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--cases', type=int, default=400)
    cases = parser.parse_args().cases
    image = IMAGE.read_bytes()
    with tempfile.TemporaryDirectory() as folder:
        code, c_names, c_stubs = compile_c(pathlib.Path(folder))
    machine = mc683xx.Machine()
    machine.map(0, ROM_SIZE, contents=image)
    machine.map(RAM, RAM_SIZE)
    machine.map(DEVICES, DEVICES_SIZE)
    machine.map(C_AT, C_SIZE)
    machine.poke_bytes(C_AT, code)
    machine.map(RETURN, 0x1000)
    machine.set_stop_on_fault(True)
    theirs = Side(machine, {name: row[0] for name, row in ROUTINES.items()},
                  {name: address for name, (address, _) in STUBS.items()}, False)
    ours = Side(machine, c_names, c_stubs, True)
    failed = False
    for name, (start, end, kinds, _) in ROUTINES.items():
        wanted = instructions(start, end) - NOT_REACHED
        reached = set()
        hook = machine.add_code_hook(lambda i, seen=reached: seen.add(i.pc), begin=start, end=end)
        generator = random.Random('z3809a %s' % name)
        differs = None
        for case in range(cases):
            state, results, pool = draw(generator, machine)
            arguments = [pool[size](n) for n, size in enumerate(kinds)]
            d1 = generator.choice([0, 3, 4, 5, 6, generator.randrange(1 << 32)])
            image_side = theirs.run(name, arguments, state, results, d1)
            c_side = ours.run(name, arguments, state, results, d1)
            if image_side != c_side:
                differs = 'case %d, arguments %s: %s' % (case, arguments, difference(image_side, c_side))
                break
        machine.remove_hook(hook)
        missed = sorted(wanted - reached)
        failed |= bool(differs or missed)
        print('%s 0x%x %s' % (name, start, 'DIFFERS, ' + differs if differs else 'agrees, %d cases, %d of %d instructions'
                              % (cases, len(wanted) - len(missed), len(wanted))
                              + (', not reached: ' + ' '.join(map(hex, missed)) if missed else '')))
    sys.exit(failed)


if __name__ == '__main__':
    main()
