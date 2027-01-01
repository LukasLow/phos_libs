import math
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch
import zlib

from library_workloads import A, digest, measure, package_identity, rustc_identity, validate_output, workloads


class WorkloadTests(unittest.TestCase):
    def test_exact_distinct_labels(self):
        cases = workloads()
        labels = [label for case in cases.values() for label, _ in case.expected]
        self.assertEqual(len(labels), 32)
        self.assertEqual(len(set(labels)), 32)
        self.assertEqual(sum(not label.endswith("_witness") for label in labels), 18)

    def test_byte_and_numeric_golden_values(self):
        cases = workloads()
        byte = dict(cases["bytes"].expected)
        numeric = dict(cases["numeric"].expected)
        data = bytes(A)
        self.assertEqual(digest(data), "223c41439b8b9917f95581256fed1dd1c995209bd634fa63c9b52ca9abb76127")
        self.assertEqual(int(byte["prefix_equal"]), len(data))
        self.assertEqual(int(byte["prefix_early"]), 0)
        self.assertEqual(int(byte["prefix_late"]), len(data[:-1]))
        self.assertEqual(int(byte["suffix_equal"]), len(data))
        self.assertEqual(int(byte["compare_late"]), int(data > data[:-1] + b"\x0c"))
        self.assertEqual(bytes(value if value != 255 else 254 for value in A).find(b"\xffabc"), -1)
        self.assertEqual(byte["count_byte"], f"Ok({data.count(b'a')})")
        self.assertEqual(byte["find_present_witness"], f"Some({data.find(b'aab')})")
        self.assertEqual(int(numeric["crc32_ieee"]), zlib.crc32(data))
        self.assertEqual(int(numeric["crc_standard_witness"]), zlib.crc32(b"123456789"))
        value = 0.125
        for _ in A:
            value = math.sqrt(value * 0.5 + 0.125)
        self.assertEqual(int(numeric["sqrt_fma_bits"]), struct.unpack(">Q", struct.pack(">d", value))[0])

    def test_text_and_iteration_golden_values(self):
        cases = workloads()
        text = dict(cases["text"].expected)
        source = "BäQ" * 16
        weighted = lambda value: sum(index * byte for index, byte in enumerate(value.encode("utf-8"), 1))
        self.assertEqual(int(text["utf8_scalars"]), len(source))
        self.assertEqual(text["utf8_matches"], f"Ok({source.count('ä')})")
        self.assertEqual(int(text["utf8_replace_expand"]), weighted(source.replace("ä", "abc")))
        self.assertEqual(int(text["utf8_replace_absent"]), weighted(source.replace("ö", "abc")))
        self.assertEqual(text["utf8_count_literal_dense"], f"Ok({source.count('ä')})")
        self.assertEqual(text["utf8_count_literal_absent"], f"Ok({source.count('ö')})")
        self.assertEqual(int(text["unicode_scalars_witness"]), len("Aä😀éö"))
        self.assertEqual(int(text["unicode_bytes_witness"]), len("Aä😀éö".encode("utf-8")))
        iteration = dict(cases["iteration"].expected)
        self.assertEqual(int(iteration["append_sum"]), sum(A))
        self.assertEqual(int(iteration["sum_iter"]), sum(A))
        self.assertEqual(int(iteration["threshold_iter"]), sum(value >= 128 for value in A))

    def test_strict_output(self):
        expected = (("present", "Some(10)"), ("absent", "None"), ("count", "Ok(3)"))
        self.assertEqual(validate_output(b"Some(10)\nNone\nOk(3)\n", expected),
                         {"present": "Some(10)", "absent": "None", "count": "Ok(3)"})
        for raw in (b"", b"None\nSome(10)\nOk(3)\n", b"Some(10)\nNone\nErr(3)\n",
                    b"Some(10)\nNone\nOk(3)\nextra\n", b"Some(10)\nNone\nOk(3)\n\n",
                    b"Some(10)\nNone\n\xff", b"Some(10)\vNone\vOk(3)\n",
                    b"Some(10)\nNone\nOk(3)", b"Some(10)\r\nNone\nOk(3)\n"):
            with self.subTest(raw=raw):
                with self.assertRaises((ValueError, UnicodeError)):
                    validate_output(raw, expected)

    def test_dependency_free_package_guard(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            folder = root / "lib" / "example"
            folder.mkdir(parents=True)
            (root / "__init__.phos").write_text("include .lib:example\n")
            (folder / "__init__.phos").write_text("def example():\n    pass\n")
            manifest = root / "phos.toml"
            base = '[package]\nname = "phos_libs"\n'
            manifest.write_text(base)
            self.assertEqual(set(package_identity("example", root)), {"phos.toml", "__init__.phos", "lib/example/__init__.phos"})
            for suffix in ('[deps]\nother = {path = "../other"}\n',
                           '["deps"]\nother = {path = "../other"}\n',
                           '[ deps ]\n',
                           '[deps.other]\npath = "../other"\n',
                           'description = """\n[deps]\nother = {path = "../other"}\n"""\n',
                           'description = """\n[deps.other]\npath = "../other"\n"""\n'):
                manifest.write_text(base + suffix)
                with self.subTest(suffix=suffix), self.assertRaisesRegex(ValueError, "dependency-free"):
                    package_identity("example", root)

    def test_rustc_identity_uses_path_and_rejects_missing_version(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            executable = root / "rustc"
            executable.write_bytes(b"fixture compiler identity")
            with patch("library_workloads.shutil.which", return_value=str(executable)) as which, \
                    patch("library_workloads.run", return_value=(0, b"rustc fixture\n", b"")) as run:
                self.assertEqual(rustc_identity(root, {"PATH": work}, 5),
                                 {"version": "rustc fixture", "path_executable_sha256": digest(executable.read_bytes())})
                which.assert_called_once_with("rustc", path=work)
                run.assert_called_once_with(["rustc", "-vV"], root, {"PATH": work}, 5)
            with patch("library_workloads.shutil.which", return_value=None):
                with self.assertRaisesRegex(ValueError, "rustc not available"):
                    rustc_identity(root, {"PATH": work}, 5)
            with patch("library_workloads.shutil.which", return_value=str(executable)), \
                    patch("library_workloads.run", return_value=(0, b"", b"")):
                with self.assertRaisesRegex(ValueError, "rustc identity unavailable"):
                    rustc_identity(root, {"PATH": work}, 5)

    def test_report_and_group_guard_before_compiler_execution(self):
        with tempfile.TemporaryDirectory() as work:
            report = Path(work) / "existing.json"
            report.write_bytes(b"keep")
            with self.assertRaises(FileExistsError):
                measure(Path("/does-not-exist"), ["bytes"], report, 10)
            self.assertEqual(report.read_bytes(), b"keep")
            new = Path(work) / "new.json"
            for names, timeout in (([], 10), (["bytes", "bytes"], 10),
                                   (["unknown"], 10), (["bytes"], 0)):
                with self.subTest(names=names, timeout=timeout):
                    with self.assertRaises(ValueError):
                        measure(Path("/does-not-exist"), names, new, timeout)
                self.assertFalse(new.exists())


if __name__ == "__main__":
    unittest.main()
