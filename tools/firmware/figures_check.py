"""What the prototypes' figure checks share (tools/firmware/figures_58501a.py,
tools/firmware/figures_z3809a.py): the faults they collect, a document's
sentences, the hashes third_party/NOTICE quotes, and the tools they read
an image and its FPGA's bitstream with.
"""

import hashlib
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
IMAGES = ROOT / 'third_party/firmware/images'
NOTICE = ROOT / 'third_party/NOTICE'
NETDUMP = ROOT / 'tools/fpga/netdump.sh'

sys.path.insert(0, str(ROOT / 'tools/fpga'))
import iobdump  # noqa: E402

# The faults found so far, each a line of text.
faults = []


def fault(text):
    faults.append(text)


def u16(data, offset):
    return int.from_bytes(data[offset:offset + 2], 'big')


def u32(data, offset):
    return int.from_bytes(data[offset:offset + 4], 'big')


def short_hash(path):
    """A file's SHA-256 as third_party/NOTICE quotes one: first and last eight."""
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    return f'{digest[:8]}...{digest[-8:]}'


class Document:
    """A document's text, its whitespace folded, and what it must say."""

    def __init__(self, path):
        self.path = path
        self.raw = path.read_text()
        self.text = ' '.join(self.raw.split())

    def need(self, sentence):
        count = self.text.count(' '.join(sentence.split()))
        if count != 1:
            fault(f'{self.path.relative_to(ROOT)}: {count} times, not once: {sentence}')

    def need_block(self, name, block):
        """A generated block, between its marker comments, exactly once."""
        text = f'<!-- {name} -->\n{block}\n<!-- end {name} -->'
        if self.raw.count(text) != 1:
            fault(f'{self.path.relative_to(ROOT)}: the block {name} is not as generated:\n{text}')


def check_notice(paths):
    notice = Document(NOTICE)
    for path in paths:
        notice.need(f'SHA-256 {short_hash(path)}')


def dump_pforth(cli, path):
    """smartclock-cli dump-pforth's words for an image: each table's names."""
    run = subprocess.run([str(cli), 'dump-pforth', str(path)], capture_output=True, text=True)
    if run.returncode != 0:
        fault(f'dump-pforth {path.name} failed: {run.stderr.strip()}')
        return None
    tables = {}
    for line in run.stdout.splitlines():
        table, name, code = line.split(' ')
        tables.setdefault(table, {})[name] = int(code, 16)
    return tables


def image_name(path):
    """A production image's name as the documents give it: 58503a-3633 is 58503A 3633."""
    model, revision = path.stem.split('-', 1)
    return f'{model.upper()} {revision.upper()}'


def words(names):
    return ', '.join(f'`{name}`' for name in sorted(names))


def listing(items):
    return ', '.join(items[:-1]) + ' and ' + items[-1]


def decode(viewer, bitstream, folder):
    """The file in folder with a bitstream's decode, as JSON, or None and a fault."""
    run = subprocess.run([str(NETDUMP), str(viewer), str(bitstream)], capture_output=True, text=True)
    if run.returncode != 0:
        fault(f'the decode of {bitstream.name} failed: {run.stderr.strip()}')
        return None
    decoded = folder / f'{bitstream.stem}.json'
    decoded.write_text(run.stdout)
    return decoded


def iob_blocks(decoded):
    """tools/fpga/iobdump.py's configuration of each bonded pad, by pin."""
    design = json.loads(decoded.read_text())
    return {pin: words for pad, words in iobdump.iob_blocks(design).items()
            if (pin := design['padPins'][pad]).startswith('P')}
