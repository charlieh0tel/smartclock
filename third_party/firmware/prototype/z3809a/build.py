# /// script
# requires-python = ">=3.11"
# ///
"""Builds the Z3809A prototype's analysis: its names seeded from the Z3801A
3543's, its map, and its decompiled C.

    uv run -q build.py --cli SMARTCLOCK_CLI --work WORK [--ghidra GHIDRA] [--relatives] [--check]

Every step reads the image in a tree of links under WORK laid out as the
repository's, less one console word's code (SKIPPED_WORD), so that the production images'
tools, imported and not changed, find it as they find a production image:
image_diff.py and seed_names.py match and name, ghidra_export.py gives the
command that exports.  Writes analysis/ beside this script and, with
--ghidra, decompiled/, and with --relatives analysis/relatives.tsv, the
counts of image_diff.py's matches with every production image; with --check writes neither, and fails if analysis/
is not what a fresh run gives.  WORK must be outside the repository or in a
directory git ignores.
"""

import argparse
import collections
import pathlib
import re
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / 'tools/firmware'))
import ghidra_export  # noqa: E402
import seed_names  # noqa: E402

FIRMWARE = ROOT / 'third_party/firmware'
IMAGE = FIRMWARE / 'images/z3809a-prototype/z3809a-ital_r_06.bin'
NAME = 'z3809a-ital_r_06'
BASE = 'z3801a-3543'
SECOND = 'z3805a-3543b'
# the installer's records and entry, the Z3801A 3543's: the first 64 KiB
# of the two images are the same bytes
RECORDS, ENTRY = '0xbbc', '0x10135c'
# a console word's code, which this project does not read: zero but for an
# rts in the image every step reads, its row kept in no list
SKIPPED_WORD = (0x1b20a, 0x1b214)
# the same word's routine in the base, whose row is not kept either
SKIPPED_BASE_ADDRESS = '0x1b26c'
RTS = b'\x4e\x75'
NAMES_HEADER = """\
# Names for the Z3809A prototype's image, ITAL_R_06, seeded from the
# Z3801A 3543's by the matches tools/firmware/image_diff.py finds between
# it and the image.  build.py writes it, by tools/firmware/seed_names.py's rules, which the head of
# third_party/firmware/analysis/z3801a-3543/names.tsv gives, with the
# columns.  A carried row's note ends in how it was matched: identical and
# relocated are the same code; changed is the nearest, each reviewed beside
# the Z3801A's.  build.py's CORRECTIONS and DROPPED_FUNCTIONS are the
# pairings that review put right.  A note's addresses are the Z3801A's unless it
# says otherwise.  A row whose note says "row added by hand for the Z3809A
# prototype ITAL_R_06" is kept as it is.
#
"""
# image_diff.py's findings: new is the prototype's own
STATUSES = ('identical', 'relocated', 'changed', 'missing', 'new')
# the login name in a source's stamp, which no file here gives
STAMP_LOGIN = re.compile(r'(\d\d:\d\d:\d\d) \w+ (Exp)')
PAGE = 'docs/firmware/z3809a.md'
# image_diff.py's pairings that reading them corrects, base function's
# (region, address) to this image's address and why
CORRECTIONS = {
    ('primary', 0x15082): (0x15020, '%s: after kernel_reclaim_segment and before kernel_create_x, as in the 3543; '
                                    "0x15082 is another routine's end" % PAGE),
    ('primary', 0x31c2a): (0x31570, '%s: the first of the two, as in the 3543, whose descriptors name it' % PAGE),
    ('primary', 0x31c32): (0x31578, '%s: the second of the two, as in the 3543, whose descriptors name it' % PAGE),
    # the loop's stages, each known by the messages it prints and by pllp_task's switch (0x472e4)
    ('primary', 0x439a6): (0x43730, "%s: pllp_task's call when a stage fails" % PAGE),
    ('primary', 0x442ca): (0x43f5a, '%s: prints "startup_pll"' % PAGE),
    ('primary', 0x44928): (0x44598, '%s: prints "pll_normal"' % PAGE),
    ('primary', 0x45ec6): (0x45a7a, "%s: pllp_task's call for the stage powerup" % PAGE),
    ('primary', 0x474f2): (0x4709c, "%s: root_task's psos_start of pllp" % PAGE),
    ('primary', 0x49d6e): (0x496bc, "%s: status_screen's call; has the synchronization line's texts" % PAGE),
    ('primary', 0x4b0d0): (0x4a864, "%s: gps_init's call" % PAGE),
    ('primary', 0x4b126): (0x4a872, "%s: oncore_position_message's call" % PAGE),
    ('primary', 0x4bdc2): (0x4b3ce, '%s: returns the scripts by their codes' % PAGE),
    ('primary', 0x4f800): (0x4e6ba, '%s: the decoder of @@Bk in the message table' % PAGE),
    ('primary', 0x4f83c): (0x4e6d4, '%s: the decoder of @@Cj in the message table' % PAGE),
    ('primary', 0x42b44): (0x4793e, "%s: output_state_done's call (0x479a8), as in the 3543" % PAGE),
    ('primary', 0x42b46): (0x47940, "%s: pulse_settings_done's call (0x47996), as in the 3543" % PAGE),
}
# matches of a routine this image has not
DROPPED_FUNCTIONS = {('primary', 0x4f81a): 0x4e6ba}  # oncore_traim_message: no decoder of @@Bn
# a record placed by a field past its start, and GPS script steps placed by
# 8 bytes that are not in the scripts, or whose first word, a message's or a
# step's number, is another's in this image
DROPPED_LABELS = {'holdover_steering': 0x101ee6, 'gps_step_Cj_set': 0x4c61c, 'gps_step_pps_check_0': 0x2f2b0,
                  'gps_step_Cf_set': 0x4f83c, 'gps_step_Cg_set_0': 0x4f8cc, 'gps_step_average_reset': 0x4f994}
# the base's labels image_diff.py does not place, by this image's address:
# RAM and tables that the same instructions of the two images' counterparts
# refer to, texts by their bytes, and what lies between two such
PLACED = {
    'revision_text': 0x12e88, 'duartb_settings_defaults': 0x2f3ec, 'identification_tag': 0x3173f,
    'log_text_re_boot': 0x305af, 'log_text_survey_mode_started': 0x305b7,
    'log_text_position_hold_mode_started': 0x305cb, 'log_text_holdover_started_manual': 0x305f7,
    'log_text_holdover_started_ti_error': 0x30641, 'log_text_holdover_started': 0x306bd,
    'log_text_hardware_failure': 0x306ed, 'log_text_eeprom_save_failed': 0x3070f,
    'log_text_system_preset': 0x3073f, 'status_screen_mode_lines': 0x4c500,
    'satellite_status_blank_entry': 0x4d0b2, 'oncore_messages': 0x4ec4e, 'gps_script_message': 0x4f9b4,
    'gps_script_none': 0x4fc6c, 'oncore_extension_field_codes': 0x4fc82, 'io_table_defaults': 0x5038e,
    'gps_command_message': 0x10108a, 'gps_response_index': 0x10125a, 'gps_response_length': 0x10125c,
    'gps_response_remaining': 0x10125e, 'status_screen_snapshot': 0x1012ee, 'gps_status_fresh': 0x101a08,
    'gps_request_step': 0x101a0a, 'gps_status_print_count': 0x101a1f,
    'scpi_value_SAMPle_FARR': 0x101cd0, 'scpi_value_SOURce_GPSystem_INITial_DATE': 0x101cfe,
    'scpi_value_SOURce_GPSystem_INITial_TIME': 0x101d0a,
    'scpi_value_SOURce_GPSystem_INITial_POSition_latitude': 0x101d16,
    'scpi_value_SOURce_GPSystem_INITial_POSition_longitude': 0x101d1a,
    'scpi_value_SOURce_GPSystem_INITial_POSition_height': 0x101d1e, 'scpi_group_cells': 0x101e32,
    'pll_scpi_gps_arguments': 0x101ea2, 'pll_scpi_index': 0x101eb6, 'pll_scpi_source': 0x101eb7,
    'pll_scpi_setting': 0x101ebc, 'pll_scpi_values': 0x101ec0, 'pll_scpi_validated': 0x101ed0,
    'holdover_steering': 0x101ee2, 'loop_steering': 0x101ef2, 'fine_readings': 0x101f10,
    'fine_sum_i': 0x101fd8, 'fine_sum_i_squared': 0x101fdc, 'fine_sum_ti': 0x101fe0,
    'fine_sum_i_ti': 0x101fe4, 'fine_y0': 0x101fe8, 'fine_x0': 0x101fec, 'first_satellite_logged': 0x101ff0,
    'pll_unread_flag_1': 0x1023de, 'pll_unread_flag_2': 0x1023df, 'clock_gps_mismatch': 0x1023f0,
    'gps_ack_wait_count': 0x10240a, 'gps_ack_abandoned': 0x10240f, 'restart_reference_seconds': 0x102414,
    'restart_reference_uptime': 0x10241c, 'gpsx_sent_count': 0x102420, 'plla_received_count': 0x102424,
    'plla_unknown_count': 0x102428, 'plla_unexpected_count': 0x10242c, 'plla_failed_count': 0x102430,
}
# types of theirs that differ
PLACED_TYPES = {'revision_text': 'char[10]', 'oncore_messages': 'oncore_message_entry[47]'}
# a structure's or an enum's definition, and where in the tree the header of them goes
RECORD = re.compile(r'^typedef (?:struct|enum __attribute__\(\(packed\)\)) (\w+) \{\n.*?^\} \1;', re.M | re.S)
INCLUDE = re.compile(r'^#include "(\.\./\.\./common/types/\w+\.h)"$', re.M)
TYPES = 'types/%s/types/smartclock.h' % NAME
TOOL_PYTHON = [sys.executable, '-I']


def link(target, path):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.unlink(missing_ok=True)
    path.symlink_to(target)


def run(words, output):
    with output.open('w') as out:
        subprocess.run([str(w) for w in words], stdout=out, check=True, cwd=ROOT)


def stage(tree, analysis):
    """The tree the production images' tools read, in place of the
    repository: links to its own files, and this image's."""
    for folder in ('tools', 'third_party/firmware/include', 'third_party/firmware/rewritten'):
        link(ROOT / folder, tree / folder)
    for image in (BASE, SECOND):
        link(FIRMWARE / 'images' / (image + '.bin'), tree / 'third_party/firmware/images' / (image + '.bin'))
        link(FIRMWARE / 'decompiled' / image, tree / 'third_party/firmware/decompiled' / image)
        link(FIRMWARE / 'analysis' / image, tree / 'third_party/firmware/analysis' / image)
    link(analysis, tree / 'third_party/firmware/analysis' / NAME)
    link(analysis / 'pforth.txt', tree / 'docs/firmware/pforth' / (NAME + '.txt'))


def types(tree):
    """The Z3801A 3543's smartclock.h with types/records.h's definitions in
    the place of its own, its layouts checked."""
    source = FIRMWARE / 'rewritten' / BASE / 'types/smartclock.h'
    # its includes put in, some of the definitions being in them
    header = INCLUDE.sub(lambda m: (source.parent / m.group(1)).read_text(), source.read_text())
    for record in RECORD.finditer((HERE / 'types/records.h').read_text()):
        old = [m for m in RECORD.finditer(header) if m.group(1) == record.group(1)]
        if len(old) != 1:
            sys.exit('build.py: %d definitions of %s in the base\'s header' % (len(old), record.group(1)))
        header = header[:old[0].start()] + record.group(0) + header[old[0].end():]
    path = tree / TYPES
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(header)
    subprocess.run(['m68k-linux-gnu-gcc', '-fsyntax-only', '-DSMARTCLOCK_H="%s"' % path,
                    HERE / 'types/check-layout.c'], check=True)


def tables(cli, analysis):
    """What the image's own tables give, by smartclock-cli."""
    run([cli, 'dump-scpi', '--handlers', IMAGE], analysis / 'handlers.txt')
    run([cli, 'dump-scpi', '--names', IMAGE], analysis / 'scpi-tree.tsv')
    run([cli, 'dump-scpi', '--names', '--installer', IMAGE], analysis / 'installer-scpi-tree.tsv')
    run([cli, 'dump-pforth', IMAGE], analysis / 'pforth.txt')


def mask(tree):
    """The image every step reads: the skipped word's code out of it."""
    image = bytearray(IMAGE.read_bytes())
    start, end = SKIPPED_WORD
    image[start:end] = RTS + bytes(end - start - len(RTS))
    path = tree / 'third_party/firmware/images' / (NAME + '.bin')
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(image)
    return path


def matches(analysis, image):
    """image_diff.py's matches with the base."""
    base = FIRMWARE / 'analysis' / BASE
    path = analysis / ('vs-%s.tsv' % BASE)
    run(diff_words(base, BASE, analysis, image), path)
    path.write_text(''.join(line for line in path.read_text().splitlines(True)
                            if line.split('\t')[4:5] != [SKIPPED_BASE_ADDRESS]
                            and line.split('\t')[8:9] != ['0x%x' % SKIPPED_WORD[0]]))


def diff_words(base, name, analysis, image):
    return [*TOOL_PYTHON, ROOT / 'tools/firmware/image_diff.py',
            '--functions', FIRMWARE / 'decompiled' / name / (name + '.conventions.jsonl'),
            '--names', base / 'names.tsv', '--modules', base / 'modules.tsv',
            '--handlers', base / 'handlers.txt', analysis / 'handlers.txt',
            FIRMWARE / 'images' / (name + '.bin'), image]


def relatives(analysis, image, work):
    """How many functions of each production image this one has, by how
    image_diff.py matches them."""
    rows = ['# base\t' + '\t'.join(STATUSES) + '\n']
    for folder in sorted((FIRMWARE / 'analysis').iterdir()):
        found = work / ('relative-%s.tsv' % folder.name)
        run(diff_words(folder, folder.name, analysis, image), found)
        counts = collections.Counter(
            cells[2] for cells in (line.split('\t') for line in found.read_text().splitlines())
            if cells[:2] == ['primary', 'function'])
        rows.append('\t'.join([folder.name, *(str(counts[status]) for status in STATUSES)]) + '\n')
    (analysis / 'relatives.tsv').write_text(''.join(rows))


def seed(tree, analysis):
    """names.tsv and modules.tsv, by seed_names.py's rules, from
    hand-names.tsv and the matches."""
    seed_names.FIRMWARE = tree / 'third_party/firmware'
    seed_names.IMAGE_NAMES[NAME] = ('Z3809A prototype', 'ITAL_R_06')
    port = seed_names.Port(folder=NAME, base_folder=BASE, corrections=CORRECTIONS,
                           confirmed=frozenset(CORRECTIONS), dropped_functions=DROPPED_FUNCTIONS,
                           dropped=DROPPED_LABELS)
    rows = [line for line in (HERE / 'hand-names.tsv').read_text().splitlines(True) if not line.startswith('#')]
    for line in (FIRMWARE / 'analysis' / BASE / 'names.tsv').read_text().splitlines():
        cells = line.split('\t')
        if not line.startswith('#') and cells[1] == 'label' and cells[2] in PLACED:
            kind = PLACED_TYPES.get(cells[2], cells[5])
            note = "%s, the Z3801A 3543's (%s)" % (cells[4], port.hand)
            rows.append('\t'.join(['0x%x' % PLACED[cells[2]], 'label', cells[2], cells[3], note, kind]) + '\n')
    (analysis / 'names.tsv').write_text(''.join(rows))
    seeding = seed_names.Seeding(str(seed_names.FIRMWARE / 'analysis' / BASE),
                                 str(seed_names.FIRMWARE / 'analysis' / NAME), port)
    names, carried = seeding.names()
    modules = seeding.modules(carried, names)
    text = NAMES_HEADER + ''.join(
        line for line in names[names.index('#\n# the Z3809A prototype') + 2:].splitlines(True)
        if line.split('\t')[0] != '0x%x' % SKIPPED_WORD[0])
    (analysis / 'names.tsv').write_text(STAMP_LOGIN.sub(r'\1 ... \2', text))
    (analysis / 'modules.tsv').write_text(modules)


def export(ghidra, tree, work):
    """The decompiled C, by the production images' command without its
    folders of hand-written C."""
    parameters = ghidra_export.Parameters(RECORDS, ENTRY, ())
    project = work / 'ghidra'
    shutil.rmtree(project, ignore_errors=True)
    (project / NAME).mkdir(parents=True)
    words = [w for w in ghidra_export.arguments(ghidra, project / NAME, NAME, parameters)
             if not w.startswith('rewritten=')]
    words = [w.replace('third_party/firmware/rewritten/%s/types/smartclock.h' % NAME, TYPES) for w in words]
    (tree / 'third_party/firmware/decompiled' / NAME).mkdir(parents=True, exist_ok=True)
    log = project / (NAME + '.log')
    with log.open('w') as out:
        status = subprocess.run(words, cwd=tree, stdin=subprocess.DEVNULL, stdout=out,
                                stderr=subprocess.STDOUT).returncode
    failures = ghidra_export.log_failures(log.read_text())
    if status or failures:
        sys.exit('\n'.join(['%s: analyzeHeadless exited %d' % (log, status), *failures]))
    shutil.copytree(tree / 'third_party/firmware/decompiled' / NAME, HERE / 'decompiled', dirs_exist_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--cli', type=pathlib.Path, required=True)
    parser.add_argument('--work', type=pathlib.Path, required=True)
    parser.add_argument('--ghidra', type=pathlib.Path)
    parser.add_argument('--relatives', action='store_true', help='compare with every production image too')
    parser.add_argument('--check', action='store_true')
    arguments = parser.parse_args()
    work = arguments.work.resolve()
    analysis = work / 'analysis' if arguments.check else HERE / 'analysis'
    analysis.mkdir(parents=True, exist_ok=True)
    if arguments.check:
        for kept in ('results.tsv', 'relatives.tsv', 'unwritten.tsv'):
            shutil.copy(HERE / 'analysis' / kept, analysis)
    else:
        shutil.copy(FIRMWARE / 'analysis' / BASE / 'results.tsv', analysis)
    tree = work / 'tree'
    stage(tree, analysis)
    types(tree)
    tables(arguments.cli.resolve(), analysis)
    words = [line for line in (analysis / 'pforth.txt').read_text().splitlines(True)
             if int(line.split()[2], 16) != SKIPPED_WORD[0]]
    (analysis / 'pforth.txt').write_text(''.join(words))
    image = mask(tree)
    matches(analysis, image)
    seed(tree, analysis)
    run([*TOOL_PYTHON, HERE / 'map.py', '--cli', arguments.cli.resolve(), '--names', analysis / 'names.tsv'],
        analysis / 'map.tsv')
    run([*TOOL_PYTHON, HERE / 'settings.py', '--names', analysis / 'names.tsv'], analysis / 'settings.tsv')
    if arguments.relatives:
        relatives(analysis, image, work)
    if arguments.check:
        stale = subprocess.run(['diff', '-r', '-q', str(HERE / 'analysis'), str(analysis)]).returncode
        sys.exit(stale)
    if arguments.ghidra:
        export(arguments.ghidra.resolve(), tree, work)


if __name__ == '__main__':
    main()
