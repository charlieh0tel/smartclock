# /// script
# requires-python = ">=3.11"
# ///
"""Checks the figures docs/firmware/z3809a.md quotes against a fresh
reading of the Z3809A prototype's image and EEPROM, the production
images and the FPGA bitstreams held, and the SHA-256s third_party/NOTICE
gives them.

    uv run -q tools/firmware/figures_z3809a.py --decoder XC3000_DECODE \\
        --tools XC3000_TOOLS --cli SMARTCLOCK_CLI

Each figure is computed here, put into the sentence that quotes it, and
the sentence must be in the document exactly once, its whitespace
folded; the table of the pins the Z3809A's and the 58503A's FPGA designs
configure differently and the table of the time-stamp paths, each
between its marker comments, are generated and must match.  It also
holds the code the document reads to the bytes it cites, and the FPGA
logic it reads to the netlist XC3000_TOOLS writes from the
decode, whose counts are tools/fpga/netstats.py's; and it runs that
netlist in Icarus Verilog under tools/firmware/figures_z3809a_tb.v for
the figures the document marks simulated.  XC3000_DECODE
is the FPGA decoder and XC3000_TOOLS the xc3000-tools installed with it,
at their pinned commit (tools/fpga/decoder.mk);
SMARTCLOCK_CLI is the built smartclock-cli, whose dump-pforth and dump-scpi read the
images; tools/firmware/image_diff.py, which needs m68k-linux-gnu
binutils, matches the Z3801A 3543 to this image.  `make
check-z3809a-figures` builds all three.
Exits nonzero on any difference.
"""

import argparse
import collections
import hashlib
import pathlib
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from figures_check import (IMAGES, ROOT, Document, check_notice, decode, dump_pforth, fault, faults,  # noqa: E402
                           iob_blocks, u16, u32)
from lane_sums import lane_sums  # noqa: E402

IMAGE = IMAGES / 'z3809a-prototype/z3809a-ital_r_06.bin'
EEPROM = IMAGES / 'z3809a-prototype/z3809a-eeprom.bin'
IMAGE_Z3801A = IMAGES / 'z3801a-3543.bin'
IMAGE_Z3805A = IMAGES / 'z3805a-3543b.bin'
IMAGE_3704 = IMAGES / '58503a-3704.bin'
BITSTREAMS = IMAGES / 'fpga'
BITSTREAM_3704 = BITSTREAMS / '58503a-z3801a.bit'
DOCUMENT = ROOT / 'docs/firmware/z3809a.md'
IMAGE_DIFF = ROOT / 'tools/firmware/image_diff.py'
# the prototypes' frozen copy (third_party/firmware/prototype/freeze.py)
FROZEN = ROOT / 'third_party/firmware/prototype/frozen'
Z3801A_FUNCTIONS = FROZEN / 'decompiled/z3801a-3543/z3801a-3543.conventions.jsonl'
Z3801A_NAMES = FROZEN / 'analysis/z3801a-3543/names.tsv'
Z3801A_MODULES = FROZEN / 'analysis/z3801a-3543/modules.tsv'

IMAGE_SIZE = 0x80000
BOOT_SIZE = 0x10000
BANKS = ((BOOT_SIZE, 0x40000), (0x40000, IMAGE_SIZE))

REVISION = (0x12e88, b'ITAL_R_06\0Copyright Hewlett-Packard Co. 1993. All Rights Reserved.')
PFORTH = (0x18a6e, b'pForth $Revision: 1.2 $')
KERNEL_STAMPS = (b'psos.S,v 1.4 95/01/11', b'dev_tab.S,v 1.8 95/01/11', b'psos_indep.h,v 1.5 95/03/24')
# The default identity, its model and tag, and the code that reads it.
DEFAULT_MODEL = (0x31738, b'58503A\0CQ\0')
DEFAULT_MODEL_Z3801A = (0x31df2, b'Z3801A\0')
DEFAULT_READERS = (0x31590, 0x29d08)

# The XC3000 preamble and the length in bytes of an XC3042 bitstream
# (crates/smartclock-cli/tests/fpga_bitstreams.rs), the 58503A 3704's
# readback mask, and this image's table pointing to its bitstream.
FPGA_HEADER = bytes([0xff, 0x20, 0x07, 0x86])
FPGA_LENGTH = 3860
MASK_3704 = 0x20c34
FPGA_TABLE = 0x20c60
DESIGNS = {
    '58503a-z3801a.bit': "58503A and Z3801A's",
    'z3805a.bit': "Z3805A's",
    '58503b.bit': "58503B's",
    'z3815a.bit': "Z3815A's",
    'z3816a.bit': "Z3816A's",
    'z3817a.bit': "Z3817A's",
}
NUMBERS = {6: 'six', 9: 'nine', 10: 'ten', 12: 'twelve'}

# The decode, the netlist and its simulation: the counts' tool, the
# testbench and the module name it instantiates.
NETSTATS = ROOT / 'tools/fpga/netstats.py'
TESTBENCH = ROOT / 'tools/firmware/figures_z3809a_tb.v'
MODULE = 'z3809a_fpga'
# The logic blocks the document reads: each one's equations as
# the netlist's comment gives them, its whitespace folded, and the nets on
# the inputs the document names and the settings it relies on.  FL.X is register 2's write strobe (the
# select's strobe, EK.X, with ADDR1, PAD33, High and ADDR0 and ADDR2,
# PAD32 and PAD35, Low); PAD29, PAD34, PAD36, PAD38 and PAD40 are DATA
# bits 0, 2, 3, 4 and 5 (P71, P67, P65, P62, P60).
LOGIC = {
    'FL': ('mode FG, F = A * B * ~C * ~E G = A * ~B * ~C * E',
           {'A': 'EK_X', 'B': 'PAD33_I', 'C': 'PAD35_I', 'E': 'PAD32_I'}),
    'FC': ('mode F, F = A * B + ~B * QY', {'A': 'PAD29_I', 'B': 'FL_X'}),
    'GC': ('mode FG, F = B * D + QX * ~D G = A * D + QY * ~D',
           {'A': 'PAD36_I', 'B': 'PAD34_I', 'D': 'FL_X'}),
    'HC': ('mode F, F = ~A * QY + A * D', {'A': 'FL_X', 'D': 'PAD38_I'}),
    'JE': ('mode FG, F = A * E + QX * ~E G = B * QX + QX * D',
           {'A': 'PAD40_I', 'B': 'JD_X', 'D': 'HG_Y', 'E': 'FL_X'}),
    # KD.QX is HI.X a clock late, KD.Y the first clock of FC.QY.
    'KD': ('mode FG, F = B G = B * ~QY', {'B': 'FC_Y', 'DI': 'HI_X', 'X_DATA': '"DI"', 'Y_DATA': '"F"'}),
    'LC': ('mode FG, F = QX * ~QY + ~QX * QY G = ~QY', {'EC': 'LE_Y', 'RD': 'KD_Y', 'USE_EC': '1', 'USE_RD': '1'}),
    'LD': ('mode F, F = ~B * ~C', {'B': 'LC_X', 'C': 'LC_Y'}),
    'LE': ('mode F, F = A * ~B', {'A': 'HI_X', 'B': 'KD_X'}),
    'KF': ('mode F, F = A * B + A * ~C * D * E',
           {'A': 'JE_X', 'B': 'KE_X', 'C': 'KD_X', 'D': 'LD_Y', 'E': 'HI_X'}),
    'KB': ('mode FG, F = ~QX G = QX * ~QY + ~QX * QY', {'EC': 'HG_Y', 'RD': 'KE_X', 'USE_EC': '1', 'USE_RD': '1'}),
    'KC': ('mode FG, F = ~A * QX + QX * ~E + A * ~QX * E '
           'G = ~A * QY + ~QX * QY + QY * ~E + A * QX * ~QY * E',
           {'A': 'KB_X', 'E': 'KB_Y', 'EC': 'HG_Y', 'RD': 'KE_X', 'USE_EC': '1', 'USE_RD': '1'}),
    'JC': ('mode F, F = A * C + B * C + C * D + C * E',
           {'A': 'KB_X', 'B': 'KB_Y', 'D': 'KC_Y', 'E': 'KC_X'}),
    'JD': ('mode F, F = ~QX * E + ~A * ~B * QX + ~B * QX * ~D', {'B': 'JC_X', 'E': 'HG_Y'}),
}
# Register 2's write strobe, and the nets no logic block may read with it:
# DATA bit 1 (P70), the image's flag 6.
STROBE_2 = 'FL_X'
UNLOADED_WITH_STROBE = 'PAD30_I'
# The output pins the document reads: each one's source net, whether its
# I/O block registers it and whether it inverts it.
OUTPUTS = {
    'P35': ('PAD91_I', 0, 1), 'P37': ('GC_X', 0, 0), 'P38': ('GC_Y', 0, 0), 'P39': ('HC_Y', 0, 0),
    'P41': ('JE_Y', 1, 0), 'P45': ('KF_X', 1, 0), 'P72': ('HJ_Y', 0, 0),
    'P78': ('HI_X', 1, 0), 'P83': ('HI_X', 1, 0),
}
# What the testbench prints: an edge, its time in ns, the pin and level;
# a read, its time, the register and the byte.
EDGE = re.compile(r'^([0-9.]+) (P41|P72) ([01])$')
READ = re.compile(r'^([0-9.]+) read ([0-9a-f]{2}) ([0-9a-f]{2})$')
# Registers 0x11 to 0x13: the units, tens and hundreds of the number
# 0x47a12 makes, each in a high nibble.
DIGITS = {0x11: 1, 0x12: 10, 0x13: 100}
MILLISECOND = 1e6
# P41's long pulse: one in this many.
FRAMES = 16

# fpga_bit_table in each image: four bytes an entry, the register and
# its mask first (docs/firmware/counter.md).
BIT_TABLE = 0x4137c
BIT_TABLE_Z3801A = 0x41322
SYNC_ENTRY = (3, 0x03)
REGISTER_2 = 2

# Code the document reads, at the addresses it cites: each address and
# the bytes there.
CODE = [
    (0x10148, '000458de'),                  # vector 82: input capture 2's handler
    (0x458e2, '0279fdff00fff922'),          # the handler clears its flag,
    (0x458ea, '4eb900047a12'),              # then calls 0x47a12
    (0x458f6, '0279fdff00fff9220079020000fff920'),  # IC2I set in TMSK1
    (0x47230, '4eb9000458f6'),              # pllp_task enables it
    (0x479b4, '247c0004076a1f3c0011'),      # fpga_read of 0x11,
    (0x479cc, '1f3c0012'),                  # 0x12
    (0x479e8, '1f3c0013'),                  # and 0x13
    (0x479c6, 'e883'),                      # each one's high nibble
    (0x47a12, '4ebaff9c3f004eb900047b7c'),  # the number to 0x47b7c
    (0x47a54, '13fc000100102c3013fc000200102c31'),  # armed from counter_init
    (0x47b3c, '70044c4018005780672a'),      # seconds modulo 4 equal to 3
    (0x47b92, '4eb9000136de'),              # get_gps_datetime
    (0x47bc0, '0cb9000003e800102c1e'),      # while the count is under 1000,
    (0x47bd6, '31ae00080bb000102444'),      # the number into the buffer
    (0x47bf8, '0c6e01f40008'),              # 500 or more
    (0x47c00, '1f3c00011f3c00054eb9000409ec42271f3c00054eb9000409ec'),  # flag 5 set, cleared
    (0x409f4, '227c0004137c'),              # fpga_set_bit's table
    (0x47b16, '2f024eb90002e062'),          # status_hardware_condition
    (0x4aa46, '1f3c0047'),                  # happening 0x47, the GPS failure cleared
    (0x4ad1e, '1f3c0046'),                  # 0x46, set
    (0x4ad30, '1f3c0047'),
    (0x3158e, '487900031738'),              # idn_model_default's string
]
# Each new routine that sets one flag: its address and the entry.
FLAG_SETTERS = {0x47a66: 6, 0x47a78: 7, 0x47a8a: 8, 0x47a9c: 9, 0x47aae: 10}
FLAG_PUSH = '1f3c00'
# Calls the document names: where a jsr's target is, and the target.
CALLS = [
    (0x458ec, 0x47a12), (0x47232, 0x458f6), (0x40836, 0x47ac0), (0x40d76, 0x47b16),
    (0x40ff6, 0x47a54), (0x4aa54, 0x47b00), (0x4ad40, 0x47b00), (0x28ab6, 0x407fa),
]

# image_diff's findings the document names: the Z3801A 3543's function
# and its status in the Z3809A.
STATUSES = {
    'robin_point_list': 'identical', 'robin_timestamp_values': 'identical',
    'robin_point_count': 'identical', 'robin_clear': 'identical',
    'pulse_program': 'identical', 'output_state_program': 'identical',
    'gpt_input_capture_2_interrupt': 'changed', 'counter_arm': 'changed',
    'counter_init': 'changed', 'status_update_rqs': 'changed',
    'scpi_query_ROBin': 'changed', 'scpi_query_ROBin_TSTamp': 'changed',
    'scpi_query_DIAGnostic_GPSystem_POSition_MSEConds': 'relocated',
}
NEW_CODE = (0x479b0, 0x47c2e)

# The paths the table sets side by side, as dump-scpi lists them.
PATHS = [
    ':SENSe:DATA', ':SENSe:DATA:CLEar', ':SENSe:DATA:POINts', ':SENSe:DATA:TSTamp',
    ':SENSe:DATA:MEMory:OVERflow:COUNt', ':SENSe:DATA:MEMory:SAVE', ':FORMat:DATA',
    ':SENSe:TSTAMP1:EDGE', ':SOURce:PTIMe:PPS:EDGE', ':SOURce:PULSe:REFerence:EDGE',
    ':SOURce:PULSe:CONTinuous:PERiod', ':SOURce:PULSe:CONTinuous:STATe',
    ':SOURce:PULSe:STARt:DATE', ':SOURce:PULSe:STARt:TIME', ':OUTPut:STATe',
    ':OUTPut:PIN1:DELay', ':OUTPut:PIN1:DELay:ALIGnment', ':OUTPut:PIN1:FREQuency',
    ':DIAGnostic:GPSystem:POSition:MSEConds',
]
PINS = (':OUTPut:PIN1', ':OUTPut:PIN2', ':OUTPut:PIN3', ':OUTPut:PIN6', ':OUTPut:PIN7',
        ':OUTPut:PIN8', ':OUTPut:PINS')
# The 3543's paths the Z3809A lacks, by the document's list.
LACKED = [
    r':SENSe:TST(AMP)?[1-4]?(:EDGE)?',
    r':DIAGnostic:GPSystem:POSition:(SURVey|HOLD)(:RAIM(:STATe|:THReshold)?)?',
    r':SOURce:PTIMe:PPS(:EDGE)?', r':SOURce:PULSe:REFerence(:EDGE)?',
    r':DIAGnostic:IDENtification:GPSystem', r':SOURce:(PTIMe:)?GPSystem:POSition:ACTual',
    r':SOURce:PTIMe:LEAPsecond:ACCumulated:CALCulate',
    r':SOURce:(ROSCillator|SYNChronization):HOLDover:DURation:(STATus|MEASurement)(:.*)?',
]
# The Z3809A's paths the 3543 lacks.
ADDED = r'(:DIAGnostic:GPSystem:POSition:ACTual|:SOURce:(ROSCillator|SYNChronization):HOLDover:DURation:THReshold(:.*)?)'

# The EEPROM's records (storage.md, "The EEPROM's map"): offsets,
# lengths and fields.
EEPROM_SIZE = 0x2000
IDENTIFICATION = (0x10, 48)
IDENTIFICATION_FIELDS = ((0x2, b'Z3809A'), (0x14, b'PROTO#3'), (0x26, b'ACQ'))
LIFETIME = (0x60, 32)
LIFETIME_DATE = 0x2
SLOTS = (0xc0, 0x140)
SLOT_REVISION = 0x8
RESET_RECORDS = 0x1c0
RESET_RECORD_LENGTH = 0x5c
RESET_RECORD_COUNT = 32
RESET_RECORD_DATE = 0x8
RESET_RECORD_TEXT = 0xc
LOG = 0xd40


def sum_and_complement(data):
    """record_checksum: the byte sum and its complement."""
    total = sum(data) & 0xff
    return total << 8 | (0xff - total)


def iso_date(data, offset):
    return f'{u16(data, offset):04d}-{data[offset + 2]:02d}-{data[offset + 3]:02d}'


def check_rom(image, document):
    if len(image) != IMAGE_SIZE:
        fault(f'{IMAGE.name}: {len(image)} bytes')
    document.need(f'**Read**: {IMAGE_SIZE // 1024} KiB; the first {BOOT_SIZE // 1024} KiB')
    for other in (IMAGE_Z3801A, IMAGE_Z3805A):
        theirs = other.read_bytes()
        if theirs[:BOOT_SIZE] != image[:BOOT_SIZE] or theirs[BOOT_SIZE:] == image[BOOT_SIZE:]:
            fault(f'the first 64 KiB are not {other.name}\'s alone')
    sums = []
    for start, end in BANKS:
        computed, stored = lane_sums(image, start, end)
        if computed != stored:
            fault(f'bank from {start:#x}: sums {computed} but stores {stored}')
        sums.append(computed)
    (even1, odd1), (even2, odd2) = sums
    document.need(f"Bank 1's sums from `{BOOT_SIZE:#x}` are `{even1:#06x}` and `{odd1:#06x}`, bank 2's "
                  f"`{even2:#06x}` and `{odd2:#06x}`, and both banks' hold")
    for address, text in (REVISION, PFORTH):
        if image[address:address + len(text)] != text:
            fault(f'{IMAGE.name}: {text!r} not at {address:#x}')
    document.need(f'The revision string `ITAL_R_06` is at `{REVISION[0]:#x}`')
    document.need(f'"pForth $Revision: 1.2 $" is at `{PFORTH[0]:#x}`')
    z3801a = IMAGE_Z3801A.read_bytes()
    for stamp in KERNEL_STAMPS:
        if stamp not in image or stamp not in z3801a:
            fault(f'{stamp!r} is not in both images')
    address, text = DEFAULT_MODEL
    if image[address:address + len(text)] != text or any(
            u32(image, reader) != address for reader in DEFAULT_READERS):
        fault('the default model is not as the document says')
    if z3801a[DEFAULT_MODEL_Z3801A[0]:][:len(DEFAULT_MODEL_Z3801A[1])] != DEFAULT_MODEL_Z3801A[1]:
        fault('the Z3801A 3543\'s default model is not Z3801A')
    if b'Z3809' in image:
        fault('the image names a Z3809')
    document.need(f'is `58503A`, tag `CQ` (`{address:#x}`, read at `{DEFAULT_READERS[0] - 2:#x}` and '
                  f'`{DEFAULT_READERS[1] - 2:#x}`)')


def check_code(image):
    for address, text in CODE:
        expected = bytes.fromhex(text)
        if image[address:address + len(expected)] != expected:
            fault(f'{IMAGE.name}: not {text} at {address:#x}')
    for address, entry in FLAG_SETTERS.items():
        if image[address + 4:address + 8].hex() != f'{FLAG_PUSH}{entry:02x}':
            fault(f'{address:#x} does not set flag {entry}')
    for operand, target in CALLS:
        if u32(image, operand) != target:
            fault(f'no call of {target:#x} at {operand - 2:#x}')


def bit_table(image, start):
    """fpga_bit_table's entries, (register, mask), to the sync field's."""
    entries = []
    while not entries or entries[-1] != SYNC_ENTRY:
        entries.append((image[start + 4 * len(entries)], image[start + 4 * len(entries) + 1]))
    return entries


def check_bit_table(image, document):
    ours, theirs = bit_table(image, BIT_TABLE), bit_table(IMAGE_Z3801A.read_bytes(), BIT_TABLE_Z3801A)
    first = min(FLAG_SETTERS.values()) - 1
    ours_2 = [entry for entry in ours if entry[0] == REGISTER_2]
    theirs_2 = [entry for entry in theirs if entry[0] == REGISTER_2]
    if ([index for index, entry in enumerate(ours) if entry[0] == REGISTER_2]
            != list(range(first, first + len(ours_2)))
            or ours_2 != [(REGISTER_2, 1 << bit) for bit in range(len(ours_2))]
            or theirs_2 != [(REGISTER_2, 1 << bit) for bit in range(len(theirs_2))]):
        fault('the flag tables\' register 2 entries are not as the document says')
    document.need(f'The FPGA\'s flag table, `fpga_bit_table` (`{BIT_TABLE:#x}`), has '
                  f'{NUMBERS[len(ours)]} entries, where the Z3801A 3543\'s has {NUMBERS[len(theirs)]}: '
                  f'entries {first} to {first + len(ours_2) - 1} are register 2\'s bits 0 to '
                  f'{len(ours_2) - 1}, and {len(ours) - 1} the sync field.  In the 3543, entries '
                  f'{first} to {first + len(theirs_2) - 1} are register 2\'s bits 0 to {len(theirs_2) - 1}')


def handlers(cli, path):
    """dump-scpi --handlers: each path's query and setter, None for '-'."""
    run = subprocess.run([str(cli), 'dump-scpi', '--handlers', str(path)], capture_output=True, text=True)
    if run.returncode != 0:
        fault(f'dump-scpi {path.name} failed: {run.stderr.strip()}')
        return {}, ''
    listing = {}
    for line in run.stdout.splitlines():
        name, query, setter = line.split()
        listing[name] = tuple(None if value == '-' else int(value, 16) for value in (query, setter))
    return listing, run.stdout


def run_image_diff(z3801a_listing, ours_listing):
    """image_diff.py's rows, the Z3801A 3543 against this image."""
    with tempfile.TemporaryDirectory() as folder:
        listings = []
        for name, text in (('z3801a', z3801a_listing), ('z3809a', ours_listing)):
            listing = pathlib.Path(folder) / f'{name}.txt'
            listing.write_text(text)
            listings.append(str(listing))
        run = subprocess.run(['python3', '-I', str(IMAGE_DIFF), '--functions', str(Z3801A_FUNCTIONS),
                              '--names', str(Z3801A_NAMES), '--modules', str(Z3801A_MODULES),
                              '--handlers', *listings, str(IMAGE_Z3801A), str(IMAGE)],
                             capture_output=True, text=True)
    if run.returncode != 0:
        fault(f'image_diff.py failed: {run.stderr.strip()}')
        return []
    lines = [line for line in run.stdout.splitlines() if not line.startswith('#')]
    header = lines[0].split('\t')
    return [dict(zip(header, line.split('\t'))) for line in lines[1:]]


def check_scpi(document, ours, theirs):
    lacked = set(theirs) - set(ours)
    added = set(ours) - set(theirs)
    if any(not any(re.fullmatch(pattern, path) for pattern in LACKED) for path in lacked):
        fault(f'the 3543 has paths the document does not list: {sorted(lacked)}')
    if any(not any(re.fullmatch(pattern, path) for path in lacked) for pattern in LACKED):
        fault('a path the document lists as lacked is not')
    if any(not re.fullmatch(ADDED, path) for path in added):
        fault(f'the Z3809A has paths the document does not name: {sorted(added)}')
    if any((ours[path][0] is None) != (theirs[path][0] is None)
           or (ours[path][1] is None) != (theirs[path][1] is None) for path in set(ours) & set(theirs)):
        fault('a shared path has a handler in one image and not the other')
    if len({ours.get(f'{pin}:FREQuency') for pin in PINS}) != 1:
        fault('the :OUTPut:PINn paths do not share one set of handlers')


def status_of(rows, address):
    for row in rows:
        if row['kind'] == 'function' and row['base_address'] == f'{address:#x}':
            return row['status']
    return None


def cell(handler_pair):
    if handler_pair is None:
        return ''
    return ', '.join('-' if value is None else f'`{value:#x}`' for value in handler_pair)


def check_paths_table(document, ours, theirs, rows):
    lines = ['| Path | Z3809A query, setter | Z3801A 3543 query, setter | image_diff, query, setter |',
             '| ---- | -------------------- | ------------------------ | ------------------------- |']
    for path in PATHS:
        statuses = ', '.join('-' if value is None else status_of(rows, value) or '?'
                             for value in theirs.get(path, ()))
        lines.append(f'| `{path}` | {cell(ours.get(path))} | {cell(theirs.get(path))} | {statuses} |')
    document.need_block('figures_z3809a.py paths', '\n'.join(lines))


def check_image_diff(document, rows):
    counts = collections.Counter(row['status'] for row in rows
                                 if row['kind'] == 'function' and row['region'] == 'primary')
    document.need(f'of the 3543\'s functions {counts["identical"]} are identical in the Z3809A, '
                  f'{counts["relocated"]} relocated, {counts["changed"]} changed and {counts["missing"]} '
                  f'missing, and {counts["new"]} of the Z3809A\'s are new.')
    by_name = {row['name']: row['status'] for row in rows if row['kind'] == 'function'}
    for name, status in STATUSES.items():
        if by_name.get(name) != status:
            fault(f'image_diff finds {name} {by_name.get(name)}, not {status}')
    new = sorted(int(row['other_address'], 16) for row in rows
                 if row['status'] == 'new' and NEW_CODE[0] <= int(row['other_address'], 16) < NEW_CODE[1])
    if not new or new[0] != NEW_CODE[0]:
        fault(f'image_diff does not find new code from {NEW_CODE[0]:#x}')


def check_pforth(document, cli):
    ours, z3801a, z3704 = (dump_pforth(cli, path) for path in (IMAGE, IMAGE_Z3801A, IMAGE_3704))
    if None in (ours, z3801a, z3704):
        return
    if list(ours['kernel']) != list(z3801a['kernel']) or list(ours['kernel']) != list(z3704['kernel']):
        fault('the kernel\'s words are not the Z3801A 3543\'s and the 3704\'s')
    if list(ours['diagnostic']) != [name for name in z3801a['diagnostic'] if name != 'pr_time_raim']:
        fault('the diagnostic words are not the Z3801A 3543\'s less pr_time_raim')
    document.need(f'lists {len(ours["kernel"])} kernel words and {len(ours["diagnostic"])} diagnostic '
                  f'words, where the Z3801A 3543 has {len(z3801a["kernel"])} and '
                  f'{len(z3801a["diagnostic"])}.')


def differing(first, second):
    return sum(a != b for a, b in zip(first, second))


def check_fpga(image, document, decoder, tools):
    starts = [match.start() for match in re.finditer(re.escape(FPGA_HEADER), image)]
    if len(starts) != 2:
        fault(f'{len(starts)} XC3000 headers, not a bitstream and its readback mask')
        return
    start, mask = starts
    bitstream = image[start:start + FPGA_LENGTH]
    mask_hash = hashlib.sha256(image[mask:mask + FPGA_LENGTH]).hexdigest()[:8]
    image_3704 = IMAGE_3704.read_bytes()
    if mask_hash != hashlib.sha256(image_3704[MASK_3704:MASK_3704 + FPGA_LENGTH]).hexdigest()[:8]:
        fault('the readback mask differs from the 3704\'s')
    if u32(image, FPGA_TABLE) != start:
        fault(f'the table at {FPGA_TABLE:#x} does not point to the bitstream')
    document.need(f'the image loads one XC3042 bitstream, at `{start:#x}`, {FPGA_LENGTH} bytes, SHA-256 '
                  f'`{hashlib.sha256(bitstream).hexdigest()[:8]}`, its readback mask at `{mask:#x}`, '
                  f'SHA-256 `{mask_hash}`, the same as every other image\'s.  A table points to the '
                  f'bitstream (`{FPGA_TABLE:#x}`).')
    counts = {path.name: differing(bitstream, path.read_bytes()) for path in sorted(BITSTREAMS.glob('*.bit'))}
    nearest = min(counts, key=counts.get)
    document.need(f'It differs from the {DESIGNS[BITSTREAM_3704.name]} design '
                  f'(`third_party/firmware/images/fpga/{BITSTREAM_3704.name}`) in '
                  f'{counts[BITSTREAM_3704.name]} of its {FPGA_LENGTH} bytes, and from the nearest, '
                  f'the {DESIGNS[nearest]}, in {counts[nearest]}.')

    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        bitstream_file = folder / 'z3809a.bit'
        bitstream_file.write_bytes(bitstream)
        decodes = [decode(decoder, path, folder) for path in (bitstream_file, BITSTREAM_3704)]
        if None in decodes:
            return
        ours, theirs = map(iob_blocks, decodes)
        check_netlist(document, decodes[0], tools)
    differ = sorted((pin for pin in theirs if ours.get(pin) != theirs[pin]), key=lambda pin: int(pin[1:]))
    document.need(f'of the {len(theirs)} bonded pins of its PC84 package, {len(theirs) - len(differ)} '
                  'are configured as in the 58503A\'s design.  The '
                  f'{NUMBERS[len(differ)]} that differ:')
    rows = ['| Pin | Z3809A | 58503A 3704 |', '| --- | ------ | ----------- |']
    rows += [f'| {pin} | {ours[pin]} | {theirs[pin]} |' for pin in differ]
    document.need_block('figures_z3809a.py pins', '\n'.join(rows))
    driven = [pin for pin in differ if theirs[pin] == 'PULLUP' and 'OUT' in ours[pin]]
    undriven = [pin for pin in differ if ours[pin] == 'PULLUP' and 'OUT' in theirs[pin]]
    document.need(f'the design drives {NUMBERS[len(driven)]} pins the 58503A\'s leaves unused, '
                  f'{", ".join(driven[:-1])} and {driven[-1]}, and leaves undriven '
                  f'{" and ".join(undriven)}, which the 58503A\'s drives')


def run(command, what):
    """A tool's standard output, or None and a fault."""
    result = subprocess.run([str(part) for part in command], capture_output=True, text=True)
    if result.returncode != 0:
        fault(f'{what} failed: {result.stderr.strip()}')
        return None
    return result.stdout


def netlist_blocks(verilog):
    """Each logic block's equations, folded, and its settings and the net
    on each input."""
    blocks = {}
    for match in re.finditer(r'^ {4}// ([A-L]{2}): (mode .*?)\n {4}xc3000_clb #\((.*?)\) \1 \((.*?)\);',
                             verilog, re.S | re.M):
        name, equations, settings, ports = match.groups()
        blocks[name] = (' '.join(equations.replace('//', ' ').split()),
                        dict(re.findall(r'\.(\w+)\(([^)]*)\)', settings + ports)))
    return blocks


def netlist_outputs(verilog):
    """Each output pin's source net and its I/O block's register and inversion."""
    outputs = {}
    for match in re.finditer(r'// PAD\d+: pin (P\d+).*?\n(.*?)\);', verilog, re.S):
        pin, body = match.groups()
        settings = dict(re.findall(r'\.(\w+)\(([^)]*)\)', body))
        if settings.get('OUT_ENABLE') == '1':
            outputs[pin] = (settings['O'], int(settings['OUT_REGISTERED']), int(settings['OUT_INVERT']))
    return outputs


def check_logic(verilog):
    blocks = netlist_blocks(verilog)
    for name, (equations, inputs) in LOGIC.items():
        if name not in blocks:
            fault(f'the netlist has no logic block {name}')
            continue
        theirs, ports = blocks[name]
        if theirs != equations or any(ports.get(pin) != net for pin, net in inputs.items()):
            fault(f'{name} is not as the document reads it: {theirs}, {ports}')
    if any(UNLOADED_WITH_STROBE in ports.values() for _, ports in blocks.values()
           if STROBE_2 in ports.values()):
        fault(f'a block reads {UNLOADED_WITH_STROBE} with register 2\'s strobe')
    outputs = netlist_outputs(verilog)
    for pin, source in OUTPUTS.items():
        if outputs.get(pin) != source:
            fault(f'{pin} is driven by {outputs.get(pin)}, not {source}')


def edges(lines, pin):
    """A pin's rising edges and each pulse's length, in ns."""
    rises, lengths = [], []
    for time, name, level in lines:
        if name != pin:
            continue
        if level == '1':
            rises.append(time)
        elif rises:
            lengths.append(time - rises[-1])
    return rises, lengths


def one_period(rises, pin):
    periods = {round(later - earlier) for earlier, later in zip(rises, rises[1:])}
    if len(periods) != 1:
        fault(f'{pin}\'s periods vary: {sorted(periods)}')
        return 0
    return periods.pop()


def check_simulation(document, models_file, verilog_file):
    with tempfile.TemporaryDirectory() as folder:
        bench = pathlib.Path(folder) / 'bench'
        if run(['iverilog', '-g2005', '-Wall', '-o', bench, models_file, verilog_file, TESTBENCH],
               'iverilog') is None:
            return
        output = run(['vvp', '-n', bench], 'the simulation')
    if output is None:
        return
    lines = [(float(time), pin, level) for time, pin, level in
             (match.groups() for match in map(EDGE.match, output.splitlines()) if match)]
    rises, lengths = edges(lines, 'P41')
    period = one_period(rises, 'P41')
    if len(lengths) < FRAMES or len({round(length) for length in lengths}) != 2:
        fault(f'P41\'s pulses are not of two lengths over {FRAMES}: {lengths}')
        return
    short, long = round(lengths[0]), round(lengths[FRAMES - 1])
    if [index for index, length in enumerate(lengths) if round(length) == long] != [FRAMES - 1]:
        fault(f'P41\'s long pulse is not the {FRAMES}th alone')
    document.need(f'P41 rises every {period:,} ns, its pulses {short:,} ns long, but the sixteenth\'s, '
                  f'at {round(rises[FRAMES - 1] / MILLISECOND)} ms, {long:,} ns')
    p72 = one_period(edges(lines, 'P72')[0], 'P72')
    document.need(f'P72 rises every {p72:,} ns')
    # The millisecond count's phase: P72 rises as it steps.
    phase = edges(lines, 'P72')[0][0] % p72
    # Each pass of the three reads: when each took its byte, and the number.
    passes = []
    for match in map(READ.match, output.splitlines()):
        if match:
            time, register, value = match.groups()
            if int(register, 16) == min(DIGITS):
                passes.append(([], 0))
            times, number = passes[-1]
            times.append(float(time))
            passes[-1] = (times, number + (int(value, 16) >> 4) * DIGITS[int(register, 16)])
    if not passes or any(int((time - phase) // MILLISECOND) != number
                         for times, number in passes for time in times):
        fault(f'registers 0x11 to 0x13 do not read the milliseconds: {passes}')
    document.need('in their high nibbles, the units, tens and hundreds of the milliseconds the divider '
                  'has counted')


def check_netlist(document, decode_file, tools):
    """The decode's counts, the logic the document reads, and its simulation."""
    stats = run(['python3', '-I', NETSTATS, decode_file], 'netstats.py')
    verilog = run([tools, 'verilog', decode_file, '--module', MODULE], 'xc3000-tools verilog')
    models = run([tools, 'models'], 'xc3000-tools models')
    if None in (stats, verilog, models):
        return
    counts = dict(line.split(' ', 1) for line in stats.splitlines())
    document.need(f'the design uses {counts["clb_used"]} of the XC3042\'s {counts["clb_total"]} logic '
                  f'blocks, with {counts["flipflops"]} flip-flops, and {counts["iob_used"]} I/O blocks')
    check_logic(verilog)
    verilog_file = decode_file.with_suffix('.v')
    verilog_file.write_text(verilog)
    models_file = decode_file.with_name('xc3000.v')
    models_file.write_text(models)
    check_simulation(document, models_file, verilog_file)


def check_eeprom(eeprom, document):
    if len(eeprom) != EEPROM_SIZE:
        fault(f'{EEPROM.name}: {len(eeprom)} bytes')
    for (start, length) in (IDENTIFICATION, LIFETIME):
        record = eeprom[start:start + length]
        if sum_and_complement(record[2:]) != u16(record, 0):
            fault(f'the record at {start:#x}\'s checksum does not hold')
    start = IDENTIFICATION[0]
    for offset, text in IDENTIFICATION_FIELDS:
        if eeprom[start + offset:start + offset + len(text) + 1].rstrip(b'\0') != text:
            fault(f'not {text!r} at {start + offset:#x}')
    document.need(f'| `{LIFETIME[0]:#05x}` | the lifetime record, its checksum good, dated '
                  f'{iso_date(eeprom, LIFETIME[0] + LIFETIME_DATE)} |')
    revisions = {eeprom[slot + SLOT_REVISION:slot + SLOT_REVISION + 8] for slot in SLOTS}
    if revisions != {b'ITAL_R_0'}:
        fault(f'the slots\' revisions are {revisions}')
    records = [eeprom[RESET_RECORDS + RESET_RECORD_LENGTH * i:][:RESET_RECORD_LENGTH]
               for i in range(RESET_RECORD_COUNT)]
    first, second = records[:2]
    if (sum_and_complement(first[4:]) != u16(first, 2) or any(second[:4])
            or any(record != b'\xff' * RESET_RECORD_LENGTH for record in records[2:])):
        fault('the reset records are not as the document says')

    def text(record):
        return record[RESET_RECORD_TEXT:].split(b'\0')[0].decode('ascii')
    document.need(f'the first good, `{text(first)}`, dated {iso_date(first, RESET_RECORD_DATE)}; the '
                  f'second with a zero sequence and checksum, `{text(second)}`, dated '
                  f'{iso_date(second, RESET_RECORD_DATE)}; the rest erased')
    if RESET_RECORDS + RESET_RECORD_LENGTH * RESET_RECORD_COUNT != LOG:
        fault('the reset records do not end where the log starts')


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--decoder', type=pathlib.Path, required=True,
                        help='the xc3000-decode binary, at the pinned commit')
    parser.add_argument('--tools', type=pathlib.Path, required=True,
                        help='the xc3000-tools binary, of the same commit')
    parser.add_argument('--cli', type=pathlib.Path, required=True,
                        help='the smartclock-cli binary, for dump-pforth and dump-scpi')
    arguments = parser.parse_args()
    image, eeprom = IMAGE.read_bytes(), EEPROM.read_bytes()
    document = Document(DOCUMENT)
    check_rom(image, document)
    check_code(image)
    check_bit_table(image, document)
    check_pforth(document, arguments.cli)
    ours, ours_text = handlers(arguments.cli, IMAGE)
    theirs, theirs_text = handlers(arguments.cli, IMAGE_Z3801A)
    check_scpi(document, ours, theirs)
    rows = run_image_diff(theirs_text, ours_text)
    check_image_diff(document, rows)
    check_paths_table(document, ours, theirs, rows)
    check_fpga(image, document, arguments.decoder, arguments.tools)
    check_eeprom(eeprom, document)
    check_notice((IMAGE, EEPROM))
    for text in faults:
        print(f'{sys.argv[0]}: {text}', file=sys.stderr)
    return 1 if faults else 0


if __name__ == '__main__':
    sys.exit(main())
