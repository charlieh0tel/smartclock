"""Tests of common_check.py's rule for common/types/ headers some images
leave out, on headers and clang's JSON written here.

    python3 tools/firmware/test_common_check.py
"""

import unittest

from common_check import Export, defines_enumerator, defines_type, type_header

HEADER = '''typedef enum __attribute__((packed)) poll_state {
  POLL_IDLE = 0,
  POLL_WAITING = 1,
} poll_state;
'''
RELATIVE = 'common/types/poll_state.h'


def constant(name: str, value: int) -> dict:
    return {'kind': 'EnumConstantDecl', 'name': name, 'inner': [{'kind': 'ConstantExpr', 'value': str(value)}]}


def poll_state(*members: tuple[str, int]) -> dict:
    return {'kind': 'EnumDecl', 'name': 'poll_state', 'inner': [{'kind': 'PackedAttr'},
                                                                 *(constant(*member) for member in members)]}


POLL_STATE = poll_state(('POLL_IDLE', 0), ('POLL_WAITING', 1))
TYPEDEF = {'kind': 'TypedefDecl', 'name': 'poll_state', 'type': {'qualType': 'enum poll_state'}}


def record(name: str, *fields: tuple[str, str]) -> dict:
    return {'kind': 'RecordDecl', 'name': name, 'tagUsed': 'struct', 'completeDefinition': True,
            'inner': [{'kind': 'FieldDecl', 'name': field, 'type': {'qualType': kind}} for field, kind in fields]}


def function(name: str, kind: str, *body: dict) -> dict:
    return {'kind': 'FunctionDecl', 'name': name, 'type': {'qualType': kind}, 'inner': list(body)}


def reference(name: str) -> dict:
    return {'kind': 'DeclRefExpr', 'referencedDecl': {'kind': 'EnumConstantDecl', 'name': name, 'id': name}}


def export(*top: dict, image: str = 'image') -> Export:
    """An image's Export of the declarations, as clang's JSON gives them,
    without running clang."""
    made = Export.__new__(Export)
    made.image = image
    made.top = list(top)
    made.by_id, made.records, made.typedefs, made.enums, made.enum_of = {}, {}, {}, {}, {}
    for node in made.top:
        made.index(node)
    return made


def uses(made: Export) -> bool:
    return made.uses(*made.header_names(HEADER))


class Defines(unittest.TestCase):
    def test_type(self):
        self.assertTrue(defines_type('poll_state', HEADER))
        self.assertFalse(defines_type('poll', HEADER))
        self.assertTrue(defines_type('validate', 'typedef long validate(void *value, int index);'))

    def test_enumerator(self):
        self.assertTrue(defines_enumerator('POLL_IDLE', HEADER))
        self.assertFalse(defines_enumerator('POLL', HEADER))


class Uses(unittest.TestCase):
    def test_names(self):
        self.assertEqual(export(POLL_STATE, TYPEDEF).header_names(HEADER),
                         ({'poll_state'}, {'POLL_IDLE', 'POLL_WAITING'}))

    def test_unused(self):
        self.assertFalse(uses(export(POLL_STATE, TYPEDEF, record('gps_state', ('count', 'int')))))

    def test_field(self):
        self.assertTrue(uses(export(POLL_STATE, TYPEDEF, record('gps_state', ('state', 'poll_state')))))

    def test_field_through_typedef(self):
        alias = {'kind': 'TypedefDecl', 'name': 'alias', 'type': {'qualType': 'poll_state'}}
        self.assertTrue(uses(export(POLL_STATE, TYPEDEF, alias, record('gps_state', ('state', 'alias')))))

    def test_global(self):
        self.assertTrue(uses(export(POLL_STATE, TYPEDEF, {'kind': 'VarDecl', 'name': 'state',
                                                          'type': {'qualType': 'enum poll_state'}})))

    def test_parameter_and_return(self):
        self.assertTrue(uses(export(POLL_STATE, TYPEDEF, function('poll_set', 'void (poll_state)'))))
        self.assertTrue(uses(export(POLL_STATE, TYPEDEF, function('poll_get', 'poll_state (void)'))))

    def test_enumerator(self):
        self.assertTrue(uses(export(POLL_STATE, TYPEDEF, function('poll', 'void (void)', reference('POLL_IDLE')))))

    def test_split_head(self):
        """A header of an enum's head of members is used through the
        image's enum holding them."""
        head = '  POLL_IDLE = 0,\n  POLL_WAITING = 1,\n'
        made = export(POLL_STATE, TYPEDEF, record('gps_state', ('state', 'poll_state')))
        self.assertTrue(made.uses(*made.header_names(head)))


class Definition(unittest.TestCase):
    def test_same(self):
        self.assertEqual(export(POLL_STATE).definition('poll_state'), export(POLL_STATE).definition('poll_state'))

    def test_other_members(self):
        self.assertNotEqual(export(POLL_STATE).definition('poll_state'),
                            export(poll_state(('POLL_IDLE', 0), ('POLL_POSTED', 2))).definition('poll_state'))

    def test_none(self):
        self.assertIsNone(export().definition('poll_state'))


USING = (POLL_STATE, TYPEDEF, record('gps_state', ('state', 'poll_state')))
UNUSED = (record('gps_state', ('count', 'int')),)


class TypeHeader(unittest.TestCase):
    def findings(self, including: list[Export], left_out: list[Export]) -> list[str]:
        failures = []
        type_header(RELATIVE, HEADER, including, left_out, failures)
        return failures

    def test_every_image(self):
        """One every image includes need not be used by each."""
        self.assertEqual(self.findings([export(*USING, image='a'), export(*UNUSED, image='b')], []), [])

    def test_subset(self):
        self.assertEqual(self.findings([export(*USING, image='a'), export(*USING, image='b')],
                                       [export(*UNUSED, image='c')]), [])

    def test_alone(self):
        self.assertEqual(self.findings([export(*USING, image='a')], [export(*UNUSED, image='b')]),
                         [f'{RELATIVE}: included by a alone'])

    def test_no_image(self):
        self.assertEqual(self.findings([], [export(*UNUSED, image='a'), export(*UNUSED, image='b')]),
                         [f'{RELATIVE}: included by no image alone'])

    def test_unused(self):
        self.assertEqual(self.findings([export(*USING, image='a'), export(*UNUSED, image='b')],
                                       [export(*UNUSED, image='c')]),
                         [f'{RELATIVE}: b includes it and uses none of its types or enumerators'])

    def test_copy(self):
        """A copy is found though the first image including the header
        declares none of its types."""
        self.assertEqual(self.findings([export(*UNUSED, image='a'), export(*USING, image='b'),
                                        export(*USING, image='c')], [export(*USING, image='d')]),
                         [f'{RELATIVE}: a includes it and uses none of its types or enumerators',
                          f'{RELATIVE}: d\'s smartclock.h defines poll_state as it does, and does not include it'])

    def test_other_type_of_the_name(self):
        """A type of the name laid out otherwise is the image's own."""
        other = (poll_state(('POLL_IDLE', 0), ('POLL_POSTED', 2)), TYPEDEF)
        self.assertEqual(self.findings([export(*USING, image='a'), export(*USING, image='b')],
                                       [export(*other, image='c')]), [])


if __name__ == '__main__':
    unittest.main()
