"""What check_modules.py runs of rewritten/'s module files, and from what
states: the routines a module calls that are stubs, with what they return and
write, those that run on both sides, and the state each case draws, the
values the code compares with often."""

import pathlib
import struct
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / 'tools/firmware'))
import image_diff  # noqa: E402

SOURCES = ('loop.c', 'screen.c', 'receiver.c', 'settings_server.c')
FLAG = (0, 1)
MOSTLY = (0, 1, 1, 1)
NOTHING = (0,)
STAGE_RESULTS = (0, 1, 1, 2)
# times and frequencies the loop compares with, and values about them
SECONDS = (0.0, 5e-8, -5e-8, 1e-7, -1e-7, 1.4e-7, -1.6e-7, 2.5e-7, 3.1e-7, -4.9e-7, 5e-7, 6e-7, 1e-6, -1.5e-6, 2e-3)
SLOPES = (0.0, 1e-9, -1.9e-9, 2e-9, 3e-9, -4e-8, 1e-6)
COUNTS = (0.0, -200.0, 3.5, 1200.0, 523000.25, 524288.0, 1048560.0)
CURRENTS = (0.0, 0.151, 0.162, 0.21)
TIME_CONSTANTS = (150.0, 995.0, 996.0, 1000.0)


def floats(values):
    """A stub's result: one of these floats, by its bits."""
    return tuple(int.from_bytes(struct.pack('>f', v), 'big') for v in values)


def long_at(machine, at):
    return int.from_bytes(machine.peek_bytes(at, 4), 'big')


def reading(r, machine, pointers, _):
    if pointers[0]:
        machine.poke_bytes(pointers[0], struct.pack('>f', r.choice(SECONDS)))


# the last days of the quarters, in any year
QUARTER_ENDS = [1995 << 16 | day for day in (3 << 8 | 31, 6 << 8 | 30, 9 << 8 | 30, 12 << 8 | 31)]


def random_date(r):
    return r.randrange(1995, 1999) << 16 | r.randrange(1, 13) << 8 | r.randrange(1, 29)


def random_time(r):
    # second 14, at which the loops check the clock, often
    return r.randrange(24) << 16 | r.randrange(60) << 8 | r.choice([14, r.randrange(60)])


def date_time(r, machine, pointers, _):
    machine.poke_bytes(pointers[0], struct.pack('>I', random_date(r)))
    machine.poke_bytes(pointers[1], struct.pack('>I', random_time(r)))


def gps_date_time(r, machine, pointers, _):
    """gps.status's date and time, or another."""
    month, day, year = struct.unpack('>BBH', machine.peek_bytes(GPS + 0xce, 4))
    date = r.choice([year << 16 | month << 8 | day] * 8 + [random_date(r)] + QUARTER_ENDS)
    time = r.choice([long_at(machine, GPS + 0xd2)] * 4 + [random_time(r), 0x173b2d, 0x173b2e, 0x173b3b, 0x173b3b])
    machine.poke_bytes(pointers[0], struct.pack('>II', date, 0)[:4])
    machine.poke_bytes(pointers[1], struct.pack('>I', time))


def utc_offset(r, machine, pointers, _):
    if pointers[0]:
        machine.poke_bytes(pointers[0], struct.pack('>h', r.choice([10, 11, -3, 0])))


def satellites(r, machine, pointers, _):
    machine.poke_bytes(pointers[0], bytes([r.choice([0, 1, 4])]))
    machine.poke_bytes(pointers[1], b'\0')


def write_text(r, machine, pointers, values):
    machine.poke_bytes(pointers[0], values[0].encode('latin1') + b'\0')


def write_byte(name, choices):
    """An effect: a global of the state set as the routine sets it."""
    def effect(r, machine, _pointers, _values):
        machine.poke_bytes(ADDRESSES[name], bytes([r.choice(choices)]))
    return effect


def reply(r, machine, pointers, _):
    """A gps_request_entry of plla_exchange's, or none."""
    machine.poke_bytes(pointers[0] + 8, bytes([r.choice([1, 1, 1, 2, 3]), r.choice([0, 0, 1, 8])]))
    return r.choice([0, 0, 1])


def stir(r, machine, _pointers, _values):
    """What the other tasks and the console do to the loop's flags."""
    for name, choices in (('pll_restart_requested', (0, 0, 1)), ('selftest_requested', (0, 0, 0, 0, 1)),
                          ('clock_change_applied', FLAG), ('gps_ack_awaited', range(5)), ('gps_ack_ready', FLAG),
                          ('gps_ack_abandoned', FLAG), ('gps_command', FLAG), ('gps_pps_dead', (0, 0, 1)),
                          ('pll', range(11))):
        machine.poke_bytes(ADDRESSES[name], bytes([r.choice(choices)]))
    machine.poke_bytes(ADDRESSES['gps_ack_wait_count'], struct.pack('>H', r.choice([0, 9, 10, 1199, 1200])))
    machine.poke_bytes(GPS + 0x10e, bytes([r.choice(MOSTLY)]))
    machine.poke_bytes(PLL + 0x17, bytes([r.choice([2, 5, 5])]))


def command_sent(_r, machine, _pointers, _values):
    machine.poke_bytes(ADDRESSES['gps_command'], b'\0')


def text_of(*choices):
    """An effect: one of these texts through the last pointer."""
    def effect(r, machine, pointers, _values):
        machine.poke_bytes(pointers[-1], r.choice(choices).encode() + b'\0')
    return effect


def write_bytes(*sizes):
    """An effect: bytes of 0 to 2 through each pointer."""
    def effect(r, machine, pointers, _values):
        for at, size in zip(pointers, sizes):
            machine.poke_bytes(at, bytes(r.choices((0, 1, 2), k=size)))
    return effect


def a_float(count):
    """An effect: a float through the first pointer, bytes through the
    others."""
    def effect(r, machine, pointers, _values):
        machine.poke_bytes(pointers[0], struct.pack('>f', r.choice(SECONDS)))
        for at in pointers[1:count]:
            machine.poke_bytes(at, bytes([r.choice([0, 0xf9])]))
    return effect


def elapsed(r, machine, pointers, _):
    machine.poke_bytes(pointers[0], struct.pack('>I', r.choice([0, 7, 8, 14, 15, 16, 20, 21, 22, 23, 29, 30, 31])))


# a routine: its arguments' kinds, what it returns and what it writes.  Kinds:
# b, w and l a byte, a word and a long, p and f a pointer and a float by
# their bits, o a pointer it writes through, a one to the four longs of a
# request, m one to a GPS request, s a text and v what the text's conversions take
STUBS = {
    # the loop's
    'enter_holdover': ('', NOTHING, write_byte('pll', (3,))),
    'holdover': ('b', (0, 1), None),
    'clock_check_against_gps': ('', FLAG, write_byte('clock_gps_mismatch', FLAG)),
    'holdover_recovery': ('b', STAGE_RESULTS, None),
    'startup_pll': ('b', STAGE_RESULTS, None),
    'pll_normal': ('b', (0, 2), None),
    'sync_perform': ('f', FLAG, None),
    'fine': ('', STAGE_RESULTS, None),
    'aging_history_fill': ('', NOTHING, None),
    'powerup': ('b', STAGE_RESULTS, None),
    'pll_stage_status': ('', NOTHING, None),
    'gps_leap_ack': ('p', (0, 1), None),
    'pllp_task': ('', NOTHING, None),
    'coarse': ('', STAGE_RESULTS, None),
    'pll_reference_check': ('b', STAGE_RESULTS, None),
    'pll_restart': ('', NOTHING, write_byte('pll', (1,))),
    'fine_sync_adjust': ('f', (0, 1, 3, 4), None),
    'interval_next_reading': ('bo', MOSTLY, reading),
    'interval_wait_reading': ('', NOTHING, None),
    'interval_rearm': ('b', NOTHING, None),
    'sync_request': ('bl', NOTHING, None),
    'efc_clamp': ('f', floats(COUNTS), None),
    'efc_gain_set': ('f', NOTHING, None),
    'adc_average': ('b', floats(CURRENTS), None),
    'oven_warmed_up': ('', FLAG, None),
    'counter_init': ('', NOTHING, None),
    'counter_reset': ('', NOTHING, None),
    'fpga_read_seconds': ('', range(60), None),
    'selftest_print_failure': ('b', NOTHING, None),
    'pllp_start_nothing_a': ('', NOTHING, None),
    'pllp_start_nothing_b': ('', NOTHING, None),
    'pll_scpi_receive': ('', NOTHING, stir),
    'pll_scpi_complete': ('l', NOTHING, None),
    'gps_diag_sequence': ('b', FLAG, None),
    'gps_init_sequence': ('', NOTHING, None),
    'gps_leap_sequence': ('', NOTHING, None),
    'gps_command_send': ('', NOTHING, command_sent),
    'gps_ack_received': ('', MOSTLY, None),
    'gpsx_send': ('wbab', MOSTLY, None),
    'satellites_in_use': ('oooo', MOSTLY, satellites),
    # the clock
    'get_uptime': ('', (1, 1000, 2700, 2701, 27000, 5000000), None),
    'get_gps_time': ('', (0x0c0b0e, 0x0c0b0f, 0x0e0e0d), None),
    'get_date_time': ('oo', FLAG, date_time),
    'get_gps_datetime': ('oo', (0, 0, 0, 1), gps_date_time),
    'clock_set': ('ll', NOTHING, None),
    'leap_second_near': ('', (0, 0, 1), None),
    'get_gps_utc_offset': ('o', MOSTLY, utc_offset),
    'set_gps_utc_offset': ('w', NOTHING, None),
    # the screen's
    'status_snapshot': ('p', NOTHING, None),
    'status_screen_sync': ('po', NOTHING, text_of('LOCKED', '')),
    'status_screen_tfom': ('bpo', NOTHING, text_of('1PPS TI')),
    'status_screen': ('pbpp', NOTHING, None),
    'console_write': ('s', NOTHING, None),
    'printf': ('sv', NOTHING, None),
    'sprintf': ('osv', NOTHING, write_text),
    'tfom_code': ('l', range(10), None),
    'format_si': ('llbbso', NOTHING, text_of('+1 s', '+123.45 ns', '+1234.56 ns', '-1234.5678 us')),
    'format_duration_short': ('lo', NOTHING, text_of('  1m')),
    'format_satellite_number': ('bo', NOTHING, text_of('  ', ' 7', '31')),
    'format_level': ('wo', NOTHING, text_of('  ', ' 45')),
    'format_satellite_cell': ('lo', NOTHING, text_of('Acq . ', '12 200')),
    'mark_flag': ('bs', (*[0] * 11, 1), None),
    'status_screen_mode_suffix': ('bpo', NOTHING, text_of(': fine freq adj')),
    'status_screen_time': ('po', NOTHING, text_of('GPS      12:00:00')),
    'status_screen_position': ('bpo', NOTHING, text_of('LAT', 'LON', '')),
    'status_screen_height': ('po', NOTHING, text_of('HGT')),
    **{n: ('ww', FLAG, None) for n in ('bit_is_set', 'bits_1_to_3_any', 'bits_4_5_any', 'bits_6_7_any',
                                       'bits_8_9_any')},
    **{n: ('', range(6), None) for n in ('pll_mode', 'pll_powerup_suffix_index', 'recovery_suffix_index')},
    'get_ffom': ('o', FLAG, write_bytes(1)),
    'kenneth_present_get': ('oo', FLAG, a_float(2)),
    'kenneth_predicted_get': ('ooo', FLAG, a_float(3)),
    'holdover_waiting_reason': ('', (0, 1, 2, 8, 16), None),
    'status_hardware_condition': ('', (0, 0x1fff, 2), None),
    'utc_to_local': ('oo', NOTHING, date_time),
    'satellite_sets_build': ('po', NOTHING, None),
    'satellite_status_list': ('bbpppoo', NOTHING, None),
    # the receiver's
    'gps_receiver_status_reset': ('', NOTHING, None),
    'gps_receiver_status_update': ('bb', NOTHING, None),
    'command_monitor_init': ('', NOTHING, None),
    'command_monitor': ('', NOTHING, None),
    'oncore_position_message': ('pp', NOTHING, None),
    'channel_position_satellite': ('b', (0, 0, 0, 0, 7), None),
    'uptime_elapsed': ('po', MOSTLY, elapsed),
    'gps_status_alternate': ('', NOTHING, None),
    'gps_request_post': ('bwpb', NOTHING, None),
    'gps_fault_update': ('b', NOTHING, None),
    'oncore_decode_fields': ('ppp', (0x101234,), None),
    'running_average_update': ('lpl', NOTHING, None),
    'gps_debug_status': ('', NOTHING, None),
    # the settings server's
    'pll_scpi_send_to_loop': ('b', FLAG, None),
    'pll_scpi_command': ('pp', NOTHING, None),
    'status_enable_restore': ('ll', NOTHING, None),
    'status_ptr_restore': ('ll', NOTHING, None),
    'status_ntr_restore': ('ll', NOTHING, None),
    'status_preset_done': ('ll', NOTHING, None),
    'status_preset_register': ('bbww', NOTHING, None),
    'questionable_user_done': ('', NOTHING, None),
    'psos_send_x': ('lm', (0, 0, 5), None),
    'psos_signal_v': ('ll', NOTHING, None),
    'get_setup_vars': ('p', NOTHING, None),
    'validate_or_doaction': ('op', NOTHING, write_bytes(1)),
    'pll_scpi_needs_loop': ('', FLAG, None),
    'finish_scpi_cmd': ('', NOTHING, None),
    'utc_to_gps': ('oo', NOTHING, None),
    'gps_to_utc': ('oo', NOTHING, None),
    # events and the rest
    'status_happening': ('b', NOTHING, None),
    'log_event': ('b', NOTHING, None),
    'nv_save': ('b', NOTHING, None),
    'pwma_force_level': ('b', NOTHING, None),
    'leds_update': ('', NOTHING, None),
    'input_capture_2_enable': ('', NOTHING, None),
    'debug_sprintf': ('osv', NOTHING, write_text),
    'task_dmessage': ('s', NOTHING, None),
    'set_interrupt_mask': ('w', (0x2000, 0x2100), None),
    'psos_request_x': ('loll', FLAG, reply),
    'record_checksum': ('lw', (0, 0x1234), None),
    'psos_pause': ('l', NOTHING, None),
}
# run in the image on both sides
NATIVE = {'memcpy', 'memset', 'log', 'float_absolute_on_stack', 'oncore_date_pack', 'date_to_mjd', 'date_to_days',
          'hms_to_seconds', 'time_to_seconds', 'seconds_to_hms', 'datetime_add', 'datetime_subtract', 'strcat'}
# the image's tables the C names
TABLES = {'command_monitor_queries', 'oncore_status_field_codes'}
# the stubs a routine is given as arguments
CALLBACKS = ('console_write', 'printf')
# a routine that does not return runs to this call's count of calls
LAST_CALL, LAST_COUNT = 'leds_update', 5
# the bits of D0 a routine returns, if not a byte
RESULT_MASKS = {n: 0 for n in ('enter_holdover', 'aging_history_fill', 'pll_stage_status', 'pllp_task', 'status_snapshot',
                                 'status_screen_sync', 'status_screen_tfom', 'status_screen',
                                 'gps_receiver_status_reset', 'gps_receiver_status_update', 'command_monitor_init',
                                 'command_monitor', 'pll_scpi_command', 'pll_scpi_complete', 'status_enable_restore',
                                 'status_ptr_restore', 'status_ntr_restore', 'status_preset_done', 'leds_update',
                                 'utc_to_gps', 'gps_to_utc')} | {
                                     'oncore_position_message': 0xffffffff, 'pll_scpi_send_to_loop': 0xffffffff}
ENDS = {}
# instructions no case reaches
NOT_REACHED = {
    # fine: a loop over the readings that leaves after its first
    0x453bc,
    # gps_receiver_status_update: another receiver's, past a constant
    0x4a8d2, 0x4a8d6, 0x4a8f2, 0x4a8f6, 0x4a9ee, 0x4a9f2, 0x4a9f4, 0x4a9f8,
    # pll_scpi_send_to_loop: a code past 2 and below 5 that is neither 3 nor 4
    0x42e30,
    # status_screen: a mode line past the four
    0x4a3aa}
ADDRESSES = {}
GPS, PLL = 0x100bc8, 0x102008
# the RAM of a snapshot, a line of text, a date and a time, and a descriptor
SNAPSHOT, LINE, DATE, TIME, DESCRIPTOR = 0x102d00, 0x102e80, 0x102f00, 0x102f10, 0x102f20
ARGUMENTS = {'b': lambda r: r.choice(MOSTLY), 'f': lambda r: r.choice(floats(SECONDS)),
             'l': lambda r: r.choice([0, 1, 1, 4])}


def fixed(*values):
    return [lambda _, v=v: v for v in values]


# the arguments a routine is given, but those its kinds do for; a name is a
# callback's
GIVEN = {
    'gps_leap_ack': fixed(PLL + 0x2e),
    'status_snapshot': fixed(SNAPSHOT),
    'status_screen_sync': fixed(SNAPSHOT, LINE),
    'status_screen_tfom': [lambda r: r.randrange(6), *fixed(SNAPSHOT, LINE)],
    'status_screen': [*fixed(SNAPSHOT), lambda r: r.choice(FLAG), *fixed(*CALLBACKS)],
    'oncore_position_message': fixed(0x101100, GPS + 0xce),
    'pll_scpi_command': fixed(0x102e00, 0x1023ec),
    'pll_scpi_complete': fixed(0x10242c),
    'pll_scpi_send_to_loop': fixed(2),
    'utc_to_gps': fixed(DATE, TIME),
    'gps_to_utc': fixed(DATE, TIME),
}
# pointers to texts, compared by those, by the routine that leaves them
TEXT_POINTERS = {'status_snapshot': (SNAPSHOT + 0x112,)}
MEMORY = []


def code(base, start, end):
    """The addresses of the instructions control reaches from start."""
    if not MEMORY:
        MEMORY.append(image_diff.Memory(base.IMAGE.read_bytes(), 0))
    return {i.address for i in image_diff.reachable(MEMORY[0], start, end)}


class State:
    """The RAM a case starts from, written by name and offset."""

    def __init__(self, r):
        self.at = 0x100000
        self.data = bytearray(r.choices((0, 1, 2, 0xff, 0x30), (12, 5, 1, 1, 1), k=0x3200))

    def put(self, address, contents):
        self.data[address - self.at:address - self.at + len(contents)] = contents

    def bytes(self, address, *values):
        self.put(address, bytes(values))

    def longs(self, address, *values):
        self.put(address, struct.pack('>%dI' % len(values), *(v & 0xffffffff for v in values)))

    def floats(self, address, *values):
        self.put(address, struct.pack('>%df' % len(values), *values))


def draw(r, known):
    """A case's RAM and devices."""
    ADDRESSES.update(known)
    state = State(r)
    pick = r.choice
    draw_loop(r, pick, state, known)
    draw_gps(r, pick, state, known)
    draw_snapshot(r, pick, state)
    draw_settings(r, pick, state, known)
    return {state.at: bytes(state.data), 0xfff907: r.randbytes(1), 0x300000: b'\0',
            known['debug_enabled']: bytes([pick(FLAG)])}


def draw_loop(r, pick, state, known):
    state.bytes(PLL, pick(range(11)), pick(range(10)), pick([1, 2, 25]), pick([*range(9), 0x80]), pick([0, 0, 1]))
    state.bytes(PLL + 0xc, pick([1, 1, 2, 3, 3, 4, 0x80]), 0, pick([1, 1, 1, 2, 0]), 0, pick([1, 1, 1, 0, 2]),
                pick([0] * 9 + [1, 2, 4, 8, 0x10, 0x20, 0x40, 0x80, 0xc]), pick(MOSTLY), pick([0, 0, 1]), pick([0, 0, 0, 1]))
    state.bytes(PLL + 0x16, pick([1, 1, 2, 25]), pick([*range(7), 5, 5, 5, 0x80]), pick(range(6)), pick([*range(11), 0x80]),
                pick([0, 1, 2, 7, 50, 51]), 0, 0, pick([0, 8, 9, 10]))
    state.floats(PLL + 0x1e, pick(SECONDS))
    state.bytes(PLL + 0x22, pick(range(4)))
    state.bytes(PLL + 0x28, pick([0, 13, 14, 17, 17]))
    state.bytes(PLL + 0x2e, pick([*range(9), 0x80]))
    state.floats(PLL + 0x30, pick(COUNTS), pick([1e-6, 2e-6, 1e-3]), pick([4.32e-4, 1e-5]))
    ring = PLL + 0x44
    state.bytes(ring, pick([0, 0, 5]), pick([3, 3, 4, 63]), 0, 0, 0, 9, 0, pick([0, 1, 5, 70]), 0, 9)
    state.floats(ring + 0xa, *(pick(COUNTS) for _ in range(64)))
    state.floats(ring + 0x14a, *(pick(COUNTS) for _ in range(129)))
    state.floats(ring + 0x34e, pick(COUNTS), 0.0, 0.0, pick([0.0, -0.0, *COUNTS]), pick([0.0, 3.0, 2e4, -2e4]),
                 pick([0.0, -40.0]))
    state.floats(PLL + 0x3aa, pick(SECONDS), pick(COUNTS), pick(TIME_CONSTANTS))
    state.longs(PLL + 0x3c2, pick([0, 9, 100, 86399, 86400, 86401]))
    state.bytes(PLL + 0x3ce, pick([0, 0, 0, 1]))
    state.floats(known['efc_gains'], 6.25e-13, 1.6e12, 1.6e12, 1.6e12, 1000.0, 0.0925926)
    state.floats(known['max_loop_time'], 1000.0)
    state.floats(known['ti_setpoint'], pick([0.0, 1e-7]))
    state.floats(known['interval_mean'], pick(SECONDS))
    state.floats(known['scpi_value_DIAGnostic_ROSCillator_TCOefficient'], pick([0.0, 25000.0]))
    state.floats(known['holdover_steering'], pick(SECONDS))
    state.bytes(known['holdover_steering'] + 4, pick([0, 8, 9, 9]), pick([0, 5, 9, 9]), 1, 1)
    state.longs(known['holdover_steering'] + 8, pick([0, 1, 349, 350, 351, 90000]))
    state.floats(known['loop_steering'], pick(COUNTS), pick(SECONDS))
    state.longs(known['loop_steering'] + 8, pick([0, 1, 14, 15, 15]))
    state.bytes(known['loop_steering'] + 0xc, pick([0, 9, 9, 9]), pick([0, 0, 8, 9]), pick(FLAG))
    state.floats(known['loop_steering'] + 0x10, 1.6e9, 4e5, 0.02975)
    state.floats(known['fine_readings'], *(pick(SECONDS) for _ in range(50)), pick([0.0, 21.0]), pick([0.0, 91.0]),
                 pick(SECONDS), pick(SECONDS), pick(SLOPES), pick(SECONDS))
    state.put(known['interval_reading'], struct.pack('>dB', pick(SECONDS), pick(MOSTLY)))
    for name in ('gps_pps_dead', 'internal_pps_dead', 'pll_restart_requested', 'clock_change_applied'):
        state.bytes(known[name], pick([0, 0, 0, 1]))
    state.bytes(known['selftest_requested'], pick([0] * 9 + [1]))
    for name in ('gps_reference_good', 'pll_debug_enabled', 'clock_gps_mismatch',
                 'holdover_recovery_auto', 'first_satellite_logged', 'gps_ack_ready', 'gps_ack_abandoned'):
        state.bytes(known[name], pick(FLAG))
    state.bytes(known['gps_ack_awaited'], pick(range(5)))
    state.put(known['gps_ack_wait_count'], struct.pack('>H', pick([0, 9, 10, 1199, 1200])))
    state.bytes(known['gps_ack_code'], pick([0, 0, 1, 8]))
    state.bytes(known['gps_command'], pick([0, 0, 1]))
    settings = known['nv_settings']
    state.longs(settings + 0x10, pick([0, 100, 86400]))
    state.floats(settings + 0x14, pick([1e-6, 2.4e-7]), pick([1e-6, 2e-7]))
    state.bytes(settings + 0x1c, pick([0, 0, 1]))


def draw_gps(r, pick, state, known):
    state.put(GPS + 0xce, struct.pack('>BBH', r.randrange(1, 13), r.randrange(1, 29), r.randrange(1995, 1999)))
    state.longs(GPS + 0xd2, random_time(r))
    state.bytes(GPS + 0xbc, pick(FLAG))
    state.bytes(GPS + 0x10e, pick(MOSTLY))
    state.bytes(known['nv_settings'] + 0xb4, pick(FLAG))
    state.bytes(GPS + 0xb4, pick(FLAG))
    state.bytes(GPS + 0xcc, pick(MOSTLY), pick([0, 1, 1, 3]))
    state.bytes(GPS + 0x10c, pick([0, 0x20, 0x21, 0xff]))
    state.bytes(GPS + 0x35c, pick(FLAG))
    state.longs(GPS + 0x476, pick([0, 1, 599, 600]))
    state.put(GPS + 0x47a, struct.pack('>4d', *(pick([0.0, 1.5e8, -3.2e8, 12345.6]) for _ in range(4))))
    state.bytes(GPS + 0x49a, pick([*range(9), 0x80]), pick([0, 0, 0, 1, 0xff]))
    state.bytes(GPS + 0x4a2, pick(FLAG))
    state.bytes(GPS + 0x4a6, pick(MOSTLY), pick(range(5)))
    state.longs(GPS + 0x4a8, known['command_monitor_queries'])
    state.bytes(GPS + 0x4b0, pick(FLAG), pick(FLAG), pick(MOSTLY), pick(range(4)))
    state.longs(GPS + 0x4b8, pick([0xffffff, long_of(state, GPS + 0xd2)]))
    state.bytes(GPS + 0x4bc, pick([0, 0, 44, 45]), pick(FLAG), pick(FLAG))
    state.bytes(known['gps_status_fresh'], pick(FLAG))
    state.bytes(known['command_monitor_result'], pick([*range(10), 0x80]), pick([0, 5, 9]))
    state.bytes(known['gps_status_print_interval'], pick([0, 1, 3]), pick([0, 1, 2, 3]))
    state.longs(known['nv_settings'] + 0xa, pick([600, 7200]))
    state.bytes(known['nv_settings'] + 0xe, pick(FLAG))
    state.longs(DATE, pick([random_date(r), r.randrange(1995, 1999) << 16 | 0xc1f]), random_time(r))
    state.longs(TIME, pick([random_time(r), 0x173b3b, 5]))


def long_of(state, address):
    return struct.unpack_from('>I', state.data, address - state.at)[0]


def draw_snapshot(r, pick, state):
    at = SNAPSHOT
    state.put(at, bytes(r.choices((0, 1, 2, 5, 0xff), (4, 5, 1, 1, 1), k=0x12c)))
    state.bytes(at, pick(range(11)), pick(range(8)))
    state.floats(at + 4, pick([1e-6, 1e-3]))
    state.bytes(at + 8, pick(range(4)), pick(MOSTLY))
    state.floats(at + 0x16, pick(SECONDS))
    state.bytes(at + 0x1a, pick(MOSTLY))
    state.bytes(at + 0x1c, pick([0, 1, 2, 3, 4, 8, 16, 17, 32]), pick(FLAG))
    state.floats(at + 0x1e, 1e-6)
    state.floats(at + 0x26, 1.5e-6)
    state.bytes(at + 0x2a, pick(FLAG), 0xf9)
    state.floats(at + 0x2c, 4.32e-4)
    state.bytes(at + 0x30, pick(FLAG), 0xf9)
    state.bytes(at + 0xec, pick(FLAG), pick([0, 1, 6, 7, 12]), pick([0, 1, 6]), pick([0, 0, 1]), pick(FLAG),
                pick([0, 0, 1]), pick([*range(9), 0x80]))
    state.bytes(at + 0x107, pick(FLAG), pick([0, 1, 2, 3, 0x80]))


def draw_settings(r, pick, state, known):
    kind = pick([1, 1, 0, 2])
    state.longs(known['pll_scpi_param'], DESCRIPTOR)
    state.bytes(DESCRIPTOR, kind)
    codes = [*range(0x53), 0xff]
    state.bytes(DESCRIPTOR + 0x16, pick(codes))
    state.bytes(DESCRIPTOR + 0x20, pick(codes))
    state.bytes(known['pll_scpi_source'], pick([0, 0, 1, 4, 5]))
    state.bytes(known['pll_scpi_setting'], pick(FLAG))
    state.bytes(known['pll_scpi_reply_pending'], pick(FLAG))
    state.longs(known['pll_scpi_validated'], *(r.getrandbits(32) for _ in range(4)))
    state.bytes(known['nv_settings'] + 0x1d, pick(FLAG))
    for name in ('led_alarm',):
        state.bytes(known[name], pick(FLAG))
    state.bytes(PLL + 0x3be, pick(FLAG), pick(FLAG))
