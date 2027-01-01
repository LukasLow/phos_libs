#!/usr/bin/env python3
"""Independent platform-neutral pathlib reference; not a Legacy dependency."""
import json
from pathlib import PurePosixPath, PureWindowsPath
import ntpath
import posixpath

CASES = {
    "Posix": ["", "/", "//", "///a//b/", "a/./..", ".", "../..", "/../root/.",
              "a/.env", "archive.tar.gz", "file.", "..hidden", "dir/ä😀.é",
              "C:\\rel\\file.txt"],
    "Windows": ["", "a/./b\\", "C:", "C:rel\\file.", "c:/", "C:/rel\\file.",
                "\\root", "/root/", "\\", "//host/share", "\\\\host/share\\dir/",
                "//主机/共享/ä😀.é", "C:/../a/..", ".env.local"],
}
for flavor, cases in CASES.items():
    for value in cases:
        klass = PureWindowsPath if flavor == "Windows" else PurePosixPath
        reference = klass(value)
        low = ntpath if flavor == "Windows" else posixpath
        if flavor == "Windows":
            full = value.replace("/", "\\")
            expected = full.startswith("\\\\") or (len(full) > 2 and full[1:3] == ":\\")
        else:
            expected = value.startswith("/")
        assert reference.is_absolute() == expected, (flavor, value, reference)
        print(json.dumps({
            "flavor": flavor, "input": value, "drive": reference.drive,
            "root": reference.root, "parts": reference.parts,
            "is_absolute": reference.is_absolute(), "basename": reference.name,
            "stem": reference.stem, "suffix": reference.suffix,
            "parent": str(reference.parent), "splitdrive": low.splitdrive(value),
        }, ensure_ascii=False))
