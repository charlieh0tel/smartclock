"""Checks the documents' figures from an image's function check against
its saved report, the output of make report-decompiled, or with --write
rewrites them in place: how many of the functions agree, are known, are
skipped and fail, the primary's and the installer's; how many run in
user mode alone and in both modes; how many of the pForth console
sessions agree; how many of the agreeing functions' cases are
compared; how many functions touch the status register, and how
many of them agree, are known and fail; and how many have their status
register's paths traced, and how many of them reach every event and
arm, agree, are known, fail and are not run.  With them, the figures of the export the report ran,
third_party/firmware/decompiled/IMAGE/IMAGE.c, and its sidecar: how
many functions there are, the primary's and the installer's; how many
of each are written by hand and how many run as the decompiler's
reading; and how many are assembly routines and thunks.  And the
figures of the image's link check, link_check.py's summary line: how
many functions it requires, and how many the hand-written C, the
assembly and another routine's name define.  CHECKS lists, for each
image, the sentences that quote them, each found where it lives in the
documents (tools/documents.py).

    python3 -I tools/firmware/report_figures.py --image IMAGE --link SUMMARY REPORT [--write]
    python3 -I tools/firmware/report_figures.py --image IMAGE --unfinished REPORT [--write]
    python3 -I tools/firmware/report_figures.py --anchors

With --anchors it reads no report: it checks that every image's
sentences are each found once, where CHECKS looks for them, and that
every scope the documents open is one a figure check reads, so that a
change to the documents alone is checked without a function check
(make check-figure-anchors).

An unfinished image, one whose C is not yet all hand-written, so that
it does not link from it alone (the Makefile's UNFINISHED_IMAGES), has
no link check yet: with --unfinished, its sentences, which quote no
link figure, are checked against its report, any failed functions
and all.  Its function check may fail none, as the Z3815A 4010's did
from its rest wave; it is finished once its link check passes, as the
Z3815A 4010's is since its fifth link run.

make report-decompiled saves an image's report in
target/firmware/IMAGE/report-decompiled.txt, and make check-link its
summary in link-check.txt beside it.  Exits nonzero on drift, if the
report or the summary lacks the figures, if the summary is not the
export's, if a sentence is not found exactly once, or if any
function failed, which no finished image's figures may say.
"""

import argparse
import collections
import importlib.util
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('documents', ROOT / 'tools/documents.py')
documents = importlib.util.module_from_spec(spec)
spec.loader.exec_module(documents)
spec = importlib.util.spec_from_file_location('module_figures', ROOT / 'tools/firmware/module_figures.py')
module_figures = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module_figures)
DECOMPILED = ROOT / 'third_party/firmware/decompiled'
# a sentence's scope where the documents give it once in all, as
# docs/firmware/README.md, rewrite.md and the top README.md do theirs;
# an image's own document gives sentences in the words the others' do,
# found in its scope, the image's name
ANYWHERE = None

# function_check.py's line of a profile's counts, the installer's
# labeled with its overlay
COUNTS = re.compile(
    r'^(installer )?functions agreeing: (\d+), skipped: (\d+), '
    r'known: (\d+), failed: (\d+);', re.M)
# its line of a profile's functions run in user mode alone and in both
FIGURES = re.compile(
    r'^(installer )?functions run in user mode alone: (\d+), '
    r'both modes: (\d+)', re.M)
# its line of a profile's functions touching the status register, and
# of them those agreeing, known and failed
STATUS = re.compile(
    r'^(installer )?functions touching the status register: (\d+), '
    r'agreeing: (\d+), known: (\d+), failed: (\d+)$', re.M)
# its line of a profile's functions whose status register's paths are
# traced, and of them those reaching every event and arm, agreeing,
# known, failed and not run
PATHS = re.compile(
    r"^(installer )?functions whose status register's paths are traced: (\d+), "
    r'every event and arm reached: (\d+), agreeing: (\d+), known: (\d+), '
    r'failed: (\d+), not run: (\d+)$', re.M)
# its line of the primary's console sessions, those agreeing and those run
SESSIONS = re.compile(r'^console sessions agreeing: (\d+) of (\d+)$', re.M)
# its line of an agreeing function's cases, those run and all
CASES = re.compile(r'^ok \S+: (\d+) of (\d+) cases run$', re.M)
# link_check.py's summary line: the image, the functions required, and
# those the hand-written C, the assembly and another's name define
LINK = re.compile(
    r"^(\S+): functions required: (\d+), all defined: (\d+) hand-written C, "
    r"(\d+) assembly, (\d+) another routine's name$", re.M)
# the export's line before each function: its address, the installer's
# prefixed
FUNCTION_START = re.compile(r'^/\* ((installer::)?[0-9a-f]{8}) \*/$', re.M)
# the export's line in place of a function written by hand
HAND_WRITTEN = re.compile(r'^/\* \w+: rewritten in \S+ \*/$', re.M)
# the line opening an assembly routine's reading, kept beside it
ASSEMBLY = "#if 0 /* the decompiler's reading; the routine is the assembly after it */"
# a thunk's line, naming its target
THUNK = '/* a thunk to '
# the forms of an export's function: written by hand, an assembly
# routine, a thunk, or the decompiler's reading, compiled as it stands
FORMS = ('hand', 'assembly', 'thunk', 'reading')
# the profiles a report has figures for
PROFILES = ('primary', 'installer')
# a profile's figures from COUNTS, FIGURES, STATUS and PATHS, in each
# line's order
COUNTS_KEYS = ('agree', 'skipped', 'known', 'failed')
MODES_KEYS = ('user', 'both')
STATUS_KEYS = ('touch', 'agree', 'known', 'failed')
PATHS_KEYS = ('traced', 'reached', 'agree', 'known', 'failed', 'unrun')
# the numbers a sentence spells out
WORDS = ('none', 'one', 'two', 'three', 'four', 'five', 'six', 'seven',
         'eight', 'nine', 'ten', 'eleven', 'twelve')


def word(count):
    """A count as a sentence spells it, digits past WORDS."""
    return WORDS[count] if count < len(WORDS) else str(count)


def sentence(text):
    """A sentence as a regular expression: its figures, written {}, are
    groups of digits, thousands' commas or a word; its spaces any run
    of white space, as the documents wrap."""
    pieces = [''.join(r'\s+' if part.isspace() else re.escape(part)
                      for part in re.split(r'(\s+)', piece) if part)
              for piece in text.split('{}')]
    return re.compile(r'([\w,]+)'.join(pieces))


def counts_row(profile):
    """rewrite.md's table row of a profile's counts."""
    return sentence(f'| function check, {profile} | {{}} agree, {{}} known, '
                    '{} skipped, {} failed |')


def status_row(profile):
    """rewrite.md's table row of a profile's functions touching the
    status register."""
    return sentence(f'| status register, {profile} | {{}} functions touch it: {{}} agree, '
                    '{} known, {} failed |')


def status_figures(profile):
    """A profile's figures of the status register, in status_row's
    order."""
    return lambda f: tuple(f[f'{profile}_status_{key}'] for key in STATUS_KEYS)


def paths_row(profile):
    """rewrite.md's table row of a profile's functions whose status
    register's paths are traced."""
    return sentence(f"| status register's paths, {profile} | {{}} functions traced: {{}} reach "
                    'every event and arm; {} agree, {} known, {} failed, {} not run |')


def paths_figures(profile):
    """A profile's figures of its paths, in paths_row's order."""
    return lambda f: tuple(f[f'{profile}_paths_{key}'] for key in PATHS_KEYS)


# rewrite.md's row of the agreeing functions' cases
CASES_ROW = sentence('| cases, in the agreeing functions | {} of {} compared')


def link_sentence(image):
    """rewrite.md's sentence of an image's link check."""
    return (ANYWHERE, sentence(f"The {image}'s link requires all {{}} of its functions and finds "
                              "each defined: {} by hand-written C, {} by assembly and {} as another "
                              "routine's name"),
            lambda f: (f['link_required'], f['link_hand'], f['link_assembly'], f['link_named']))


def summary_row(image):
    """README.md's table row of an image's functions written by hand,
    the primary's and the installer's, and its assembly routines."""
    return (ANYWHERE, sentence(f'| {image} | {{}} and {{}} | {{}} |'),
            lambda f: (f['primary_hand'], f['installer_hand'], f['assembly']))


def status_sentence(scope):
    """An image's document's sentence of its functions touching the
    status register and those of them agreeing, each profile's, and of
    those whose paths are traced, those reaching every event and arm
    and those agreeing, each profile's."""
    return (scope, sentence(
        "The status register: {} of the primary's functions touch it and {} agree, {} of the "
        "installer's and {} agree; the paths of {} and {} are traced, of which {} and {} reach "
        "every event and arm and {} and {} agree"),
            lambda f: (f['primary_status_touch'], f['primary_status_agree'],
                       f['installer_status_touch'], f['installer_status_agree'],
                       f['primary_paths_traced'], f['installer_paths_traced'],
                       f['primary_paths_reached'], f['installer_paths_reached'],
                       f['primary_paths_agree'], f['installer_paths_agree']))


def profile_checks(scope):
    """A seeded image's document's sentences of its function check: its
    profiles' table, its console sessions and its status register."""
    return (
        (scope, sentence('| primary | {} | {} | {} | {} |'),
         lambda f: (f['primary_agree'], f['primary_known'], f['primary_skipped'],
                    f['primary_failed'])),
        (scope, sentence('| installer | {} | {} | {} | {} |'),
         lambda f: (f['installer_agree'], f['installer_known'],
                    f['installer_skipped'], f['installer_failed'])),
        (scope, sentence('Console sessions: {} of {} agree.'),
         lambda f: (f['sessions_agree'], f['sessions_run'])),
        status_sentence(scope),
    )


def unfinished_checks(scope):
    """An unfinished image's document's sentences: its profiles' table,
    its console sessions and its functions written by hand."""
    return (
        *profile_checks(scope),
        (scope, sentence(
            "Of its C functions the primary's {} and the installer's {} are written by hand, "
            "{} left as the decompiler's reading"),
         lambda f: (f['primary_hand'], f['installer_hand'],
                    f['primary_reading'] + f['installer_reading'])),
    )


def joined_checks(scope, image):
    """The sentences of an image that left the unfinished ones as it
    joined common/: its document's profiles' table, console sessions and
    functions, all written by hand, README.md's row and rewrite.md's
    sentence of its link check."""
    return (
        *profile_checks(scope),
        (scope, sentence(
            "Every C function of the image is written by hand: the primary's {} and the "
            "installer's {}, {} left as the decompiler's reading"),
         lambda f: (f['primary_hand'], f['installer_hand'],
                    word(f['primary_reading'] + f['installer_reading']))),
        summary_row(image),
        link_sentence(image),
    )


# Each image's sentences: the scope, the sentence, and its figures
# from the report's, in the sentence's order.  A report's figures are
# keyed primary_ and installer_ agree, skipped, known, failed, user and
# both, status_ touch, agree, known and failed, and paths_ traced,
# reached, agree, known, failed and unrun; sessions_agree and
# sessions_run; cases_run and cases_all, which sum the agreeing
# functions' of both profiles.  The export's are keyed
# primary_ and installer_ functions and each of FORMS but assembly and
# thunk, which are both regions'; functions, both regions', and
# decompiled, those not thunks.  The link check's are keyed link_
# required, hand, assembly and named.
CHECKS = {
    'z3805a-3543b': (
        (ANYWHERE, sentence("Of the functions run, {} of the primary's and {} of "
                          "the installer's run in user mode alone, and {} and {} in both"),
         lambda f: (f['primary_user'], f['installer_user'], f['primary_both'],
                    f['installer_both'])),
        (ANYWHERE, sentence('of the {} console sessions, {} agree'),
         lambda f: (f['sessions_run'], f['sessions_agree'])),
        (ANYWHERE, counts_row('primary'),
         lambda f: (f['primary_agree'], f['primary_known'], f['primary_skipped'],
                    f['primary_failed'])),
        (ANYWHERE, counts_row('installer'),
         lambda f: (f['installer_agree'], f['installer_known'],
                    f['installer_skipped'], f['installer_failed'])),
        (ANYWHERE, sentence("{} of the primary's functions agree, {} differ for known "
                           "reasons, none fail; the installer's {} agree"),
         lambda f: (f['primary_agree'], f['primary_known'], f['installer_agree'])),
        (ANYWHERE, CASES_ROW, lambda f: (f['cases_run'], f['cases_all'])),
        (ANYWHERE, status_row('primary'), status_figures('primary')),
        (ANYWHERE, status_row('installer'), status_figures('installer')),
        (ANYWHERE, paths_row('primary'), paths_figures('primary')),
        (ANYWHERE, paths_row('installer'), paths_figures('installer')),
        (ANYWHERE, sentence("all agree but {} whose difference is the firmware's own "
                           "or one C cannot express, and {} the harness cannot run"),
         lambda f: (word(f['primary_known'] + f['installer_known']),
                    word(f['primary_skipped'] + f['installer_skipped']))),
        (ANYWHERE, sentence("Hand-written: {} of the primary's functions and {} of the installer's"),
         lambda f: (f['primary_hand'], f['installer_hand'])),
        (ANYWHERE, sentence("byte for byte: {} routines -- the pSOS kernel's"),
         lambda f: (f['assembly'],)),
        (ANYWHERE, sentence("Left as the decompiler's: {} thunks, each a"),
         lambda f: (f['thunk'],)),
        (ANYWHERE, sentence('| assembly (`check-decompiled`) | {} routines in'),
         lambda f: (f['assembly'],)),
        summary_row('Z3805A 3543B'),
        link_sentence('Z3805A 3543B'),
        (ANYWHERE, sentence('all {} routines, in'), lambda f: (f['assembly'],)),
        (ANYWHERE, sentence("this gives {} functions, {} the primary's and {} the installer's, "
                          "and every one but the {} thunks decompiles"),
         lambda f: (f['functions'], f['primary_functions'], f['installer_functions'],
                    f['thunk'])),
    ),
    '58503a-3704': (
        ('58503a-3704', sentence('| primary | {} | {} | {} | {} |'),
         lambda f: (f['primary_agree'], f['primary_known'], f['primary_skipped'],
                    f['primary_failed'])),
        ('58503a-3704', sentence('| installer | {} | {} | {} | {} |'),
         lambda f: (f['installer_agree'], f['installer_known'],
                    f['installer_skipped'], f['installer_failed'])),
        ('58503a-3704', sentence(
            "Console sessions {} of {}; of the functions run, {} of the primary's and "
            "{} of the installer's run in user mode alone, and {} and {} in both; {} "
            "of the agreeing functions' {} cases compared"),
         lambda f: (f['sessions_agree'], f['sessions_run'], f['primary_user'],
                    f['installer_user'], f['primary_both'], f['installer_both'],
                    f['cases_run'], f['cases_all'])),
        status_sentence('58503a-3704'),
        ('58503a-3704', sentence("*Known.* The {} are `IMAGE_KNOWN`'s"),
         lambda f: (word(f['primary_known'] + f['installer_known']),)),
        (ANYWHERE, sentence(
            "of the primary's functions {} agree and {} differ for the firmware's own "
            "reasons, and the installer's {} agree, {} the harness cannot run; its "
            "console sessions agree, {} of {}"),
         lambda f: (f['primary_agree'], f['primary_known'], f['installer_agree'],
                    word(f['installer_skipped']), f['sessions_agree'],
                    f['sessions_run'])),
        (ANYWHERE, sentence(
            "the primary's {} agree, {} are known and {} skipped or failed, and the "
            "installer's {} agree, {} skipped; its console sessions agree, {} of {}"),
         lambda f: (f['primary_agree'], f['primary_known'],
                    word(f['primary_skipped'] + f['primary_failed']),
                    f['installer_agree'], f['installer_skipped'], f['sessions_agree'],
                    f['sessions_run'])),
        ('58503a-3704', sentence('It decompiles {} functions, none failing'),
         lambda f: (f['decompiled'],)),
        ('58503a-3704', sentence(
            "In all, {} of the primary's C functions and {} of the installer's are written "
            "by hand, and {} of either is the decompiler's reading"),
         lambda f: (f['primary_hand'], f['installer_hand'],
                    word(f['primary_reading'] + f['installer_reading']))),
        summary_row('58503A 3704'),
        link_sentence('58503A 3704'),
        (ANYWHERE, sentence(
            "(its \"The hand-written C\"), {} of the primary's and {} of the installer's, {} "
            "left as the decompiler's reading"),
         lambda f: (f['primary_hand'], f['installer_hand'],
                    word(f['primary_reading'] + f['installer_reading']))),
    ),
    'z3801a-3543': (
        ('z3801a-3543', sentence('| primary | {} | {} | {} | {} |'),
         lambda f: (f['primary_agree'], f['primary_known'], f['primary_skipped'],
                    f['primary_failed'])),
        ('z3801a-3543', sentence('| installer | {} | {} | {} | {} |'),
         lambda f: (f['installer_agree'], f['installer_known'],
                    f['installer_skipped'], f['installer_failed'])),
        ('z3801a-3543', sentence('Console sessions {} of {}.'),
         lambda f: (f['sessions_agree'], f['sessions_run'])),
        status_sentence('z3801a-3543'),
        (ANYWHERE, sentence(
            "the primary's {} agree, {} are known and {} skipped, none failed, and the "
            "installer's {} agree, {} skipped; its console sessions agree, {} of {}"),
         lambda f: (f['primary_agree'], f['primary_known'], f['primary_skipped'],
                    f['installer_agree'], f['installer_skipped'], f['sessions_agree'],
                    f['sessions_run'])),
        ('z3801a-3543', sentence(
            "Every C function of the image is written by hand: the primary's {} and the "
            "installer's {}, {} left as the decompiler's reading"),
         lambda f: (f['primary_hand'], f['installer_hand'],
                    word(f['primary_reading'] + f['installer_reading']))),
        ('z3801a-3543', sentence('| `check-decompiled` | {} routines in'),
         lambda f: (f['assembly'],)),
        ('z3801a-3543', sentence(
            "Of its {} thunks, the Z3805A's {} are the exporter's `.set` aliases"),
         lambda f: (f['thunk'], f['link_named'])),
        ('z3801a-3543', sentence(
            "so the link counts {} routines of assembly against the export's {}."),
         lambda f: (f['link_assembly'], f['assembly'])),
        summary_row('Z3801A 3543'),
        link_sentence('Z3801A 3543'),
        (ANYWHERE, sentence(
            "has its C functions written by hand too, the primary's {} and the installer's {}, "
            "{} left as the decompiler's reading"),
         lambda f: (f['primary_hand'], f['installer_hand'],
                    word(f['primary_reading'] + f['installer_reading']))),
    ),
    'z3815a-4010': (
        ('z3815a-4010', sentence('| primary | {} | {} | {} | {} |'),
         lambda f: (f['primary_agree'], f['primary_known'], f['primary_skipped'],
                    f['primary_failed'])),
        ('z3815a-4010', sentence('| installer | {} | {} | {} | {} |'),
         lambda f: (f['installer_agree'], f['installer_known'],
                    f['installer_skipped'], f['installer_failed'])),
        ('z3815a-4010', sentence('Console sessions: {} of {} agree.'),
         lambda f: (f['sessions_agree'], f['sessions_run'])),
        status_sentence('z3815a-4010'),
        ('z3815a-4010', sentence('| `check-decompiled` | {} routines in'),
         lambda f: (f['assembly'],)),
        ('z3815a-4010', sentence(
            "Every C function of the image is written by hand: the primary's {} and the "
            "installer's {}, {} left as the decompiler's reading"),
         lambda f: (f['primary_hand'], f['installer_hand'],
                    word(f['primary_reading'] + f['installer_reading']))),
        summary_row('Z3815A 4010'),
        link_sentence('Z3815A 4010'),
    ),
    'z3817a-3752': joined_checks('z3817a-3752', 'Z3817A 3752'),
    'z3816a-4001': joined_checks('z3816a-4001', 'Z3816A 4001'),
    '58503b-1.01.04': joined_checks('58503b-1.01.04', '58503B 1.01.04'),
    'z3805a-1.01.03': joined_checks('z3805a-1.01.03', 'Z3805A 1.01.03'),
}


def report_figures(path, unfinished):
    """The report's figures, keyed as CHECKS has them; exits if it lacks
    any, or if a function failed and the image is not unfinished."""
    report = path.read_text()
    figures = {}
    lines = ((COUNTS, '', COUNTS_KEYS), (FIGURES, '', MODES_KEYS), (STATUS, 'status_', STATUS_KEYS),
             (PATHS, 'paths_', PATHS_KEYS))
    for line, prefix, keys in lines:
        for label, *values in line.findall(report):
            profile = 'installer' if label else 'primary'
            for key, value in zip(keys, values):
                figures[f'{profile}_{prefix}{key}'] = int(value)
    sessions = SESSIONS.search(report)
    wanted = len(PROFILES) * sum(len(keys) for _, _, keys in lines)
    if len(figures) != wanted or sessions is None:
        sys.exit(f'{path}: no figures for both profiles; run make report-decompiled')
    figures['sessions_agree'], figures['sessions_run'] = map(int, sessions.groups())
    cases = [tuple(map(int, c)) for c in CASES.findall(report)]
    figures['cases_run'], figures['cases_all'] = (
        f'{sum(c[i] for c in cases):,}' for i in (0, 1))
    failed = [f'{p} {figures[p + "_failed"]}' for p in PROFILES if figures[p + '_failed']]
    failed += [f"{p}'s status register {figures[p + '_status_failed']}" for p in PROFILES
               if figures[p + '_status_failed']]
    failed += [f"{p}'s status register's paths {figures[p + '_paths_failed']}" for p in PROFILES
               if figures[p + '_paths_failed']]
    if failed and not unfinished:
        sys.exit(f'{path}: functions failed: ' + ', '.join(failed))
    return figures


def export_functions(image):
    """The image's export's functions by address: each one's region,
    primary or installer, and its form, one of FORMS."""
    text = (DECOMPILED / image / f'{image}.c').read_text()
    starts = list(FUNCTION_START.finditer(text))
    functions = {}
    for start, end in zip(starts, starts[1:] + [None]):
        piece = text[start.end():end.start() if end else len(text)]
        if HAND_WRITTEN.search(piece):
            form = 'hand'
        elif ASSEMBLY in piece:
            form = 'assembly'
        elif THUNK in piece:
            form = 'thunk'
        else:
            form = 'reading'
        address = start.group(1)
        functions[address] = ('installer' if start.group(2) else 'primary', form)
    return functions


def export_figures(image):
    """The export's figures, keyed as CHECKS has them; exits if the
    export and its sidecar list other functions."""
    functions = export_functions(image)
    sidecar = DECOMPILED / image / f'{image}.conventions.jsonl'
    listed = {json.loads(line)['address'] for line in open(sidecar) if line.strip()}
    if listed != set(functions):
        sys.exit(f'{sidecar}: not the functions of its export')
    count = collections.Counter(functions.values())
    figures = {f'{region}_{form}': count[region, form]
               for region in ('primary', 'installer') for form in FORMS}
    for region in ('primary', 'installer'):
        figures[f'{region}_functions'] = sum(count[region, form] for form in FORMS)
    for form in ('assembly', 'thunk'):
        figures[form] = figures[f'primary_{form}'] + figures[f'installer_{form}']
    figures['functions'] = len(functions)
    figures['decompiled'] = len(functions) - figures['thunk']
    return figures


def link_figures(path, image, export):
    """The link check's figures, keyed as CHECKS has them; exits if the
    summary lacks them or is not of the image's export: another image's,
    other functions required, or other functions hand-written."""
    found = LINK.search(path.read_text()) if path.exists() else None
    if found is None:
        sys.exit(f'{path}: no link check summary; run make check-link')
    if found.group(1) != image:
        sys.exit(f'{path}: the summary of {found.group(1)}, not {image}')
    figures = dict(zip(('link_required', 'link_hand', 'link_assembly', 'link_named'),
                       map(int, found.groups()[1:])))
    if figures['link_required'] != export['functions']:
        sys.exit(f"{path}: {figures['link_required']} functions required, "
                 f"the export's {export['functions']}")
    if figures['link_hand'] != export['primary_hand'] + export['installer_hand']:
        sys.exit(f"{path}: {figures['link_hand']} functions of hand-written C, the export "
                 f"marks {export['primary_hand'] + export['installer_hand']}")
    return figures


def anchors():
    """Whether every image's sentences are found once where CHECKS looks,
    and every scope the documents open is read: an image's, which its
    checks read, or modules.md's (module_figures.py)."""
    texts = documents.Documents()
    failures = []
    for checks in CHECKS.values():
        for scope, pattern, _ in checks:
            found = texts.search(pattern, scope)
            if len(found) != 1:
                failures.append(texts.not_once(pattern, found, scope))
    for failure in failures:
        print(failure)
    texts.unread(documents.SCOPE_OPENING, set(CHECKS) | {module_figures.SCOPE})
    return 1 if failures else 0


def main():
    if sys.argv[1:] == ['--anchors']:
        return anchors()
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--image', required=True, choices=sorted(CHECKS))
    finish = parser.add_mutually_exclusive_group(required=True)
    finish.add_argument('--link', type=pathlib.Path)
    finish.add_argument('--unfinished', action='store_true')
    parser.add_argument('report', type=pathlib.Path)
    parser.add_argument('--write', action='store_true')
    args = parser.parse_args()
    export = export_figures(args.image)
    figures = report_figures(args.report, args.unfinished) | export
    if not args.unfinished:
        figures |= link_figures(args.link, args.image, export)
    texts = documents.Documents()
    drifted = False
    for scope, pattern, want in CHECKS[args.image]:
        found = texts.find(pattern, scope)
        want = tuple(map(str, want(figures)))
        have = found.match.groups()
        if have == want:
            continue
        drifted = True
        print(f'{found.place()}: {", ".join(have)}; the {args.image} report gives '
              f'{", ".join(want)}')
        texts.substitute(found, want)
    if args.write:
        texts.write()
        return 0
    return 1 if drifted else 0


if __name__ == '__main__':
    sys.exit(main())
