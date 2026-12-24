"""What a routine finds through a pointer into its caller's stack, as the two
prototypes' checks of their hand-written C compare it between the image's
copy and the C's: 58501a/tools/check_c.py and z3809a/check_modules.py."""

# what the checks fill the stack with, and again for a second run of the
# image's copy that tells what it does not set
UNSET, UNSET_AGAIN = 0x5A, 0xC3


class Record:
    """What a pointer into the stack points at when a routine is called:
    its bytes, and its longs as values compared, by offset, but for one that
    points into the stack.
    Text ends with its 0."""

    def __init__(self, data, pointers):
        self.data, self.pointers = data, pointers

    def __eq__(self, other):
        return isinstance(other, Record) and self.data == other.data

    def __repr__(self):
        text = self.data[:-1]
        return repr(text) if len(text) > 1 and all(9 <= c < 127 for c in text) else self.data.hex()


def differing(image, again, ours):
    """The first byte of a record that the image's copy set and ours has
    otherwise, or None.  A byte the image's leaves unset, padding or a field
    it has no value for, is one that differs between two runs whose stacks
    were filled otherwise."""
    for i, byte in enumerate(image.data):
        if i < len(again.data) and byte != again.data[i] or i < len(ours.data) and byte == ours.data[i]:
            continue
        if not any(at in image.pointers and image.pointers[at] == ours.pointers.get(at) for at in range(max(i - 3, 0), i + 1)):
            return i
    return None
