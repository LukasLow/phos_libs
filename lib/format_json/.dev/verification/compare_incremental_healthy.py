#!/usr/bin/env python3
"""Independent semantic oracle for the three healthy incremental fixtures.

These explicit wire strings match the Rust acceptance test fixtures.
Python uses Decimal rather than ordinary binary float; original lexical
number text is separately checked by parse callbacks. This is not a
general canonical-JSON or streaming parser/writer comparison.
"""
import json
from decimal import Decimal


CASES = (
    (
        ' { "job" : [12.5e+02, "März", true, null] } \n',
        '{"job":[12.5e+02,"März",true,null]}',
        {"job": [Decimal("1250"), "März", True, None]},
        ["12.5e+02"],
    ),
    (
        r'["A\"B\\C","\uD83D\uDE00",false]',
        '["A\\"B\\\\C","😀",false]',
        ['A"B\\C', "😀", False],
        [],
    ),
    ("  -0.125e+009", "-0.125e+009", Decimal("-125000000"), ["-0.125e+009"]),
)


def decode(source):
    lexemes = []

    def number(token):
        lexemes.append(token)
        return Decimal(token)

    return json.loads(source, parse_int=number, parse_float=number), lexemes


for source, expected_output, expected_value, expected_numbers in CASES:
    assert decode(source) == (expected_value, expected_numbers)
    assert decode(expected_output) == (expected_value, expected_numbers)
    print(expected_output)
