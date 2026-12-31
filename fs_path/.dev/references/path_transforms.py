#!/usr/bin/env python3
"""Independent pure-Python lexical comparisons; never accesses paths."""
import json
import ntpath
import posixpath
from pathlib import PurePosixPath, PureWindowsPath

CASES = (
    ("Posix", "normalize", [("",), ("/",), ("///a//b/./../c/",), ("a/./..",), ("a/../../b",),
        ("../../a/../..",), ("/a/../..",), ("/../root",), ("./.env/../ä😀",)]),
    ("Windows", "normalize", [("",), ("a/./b\\..\\c/",), ("C:",), ("C:../a/b/..",),
        ("C:a/..",), ("c:/a/..",), ("\\root/..",), ("\\root/../..",),
        ("C:/../a",), ("//host/share/a/../b",), ("//host/share/a/../..",)]),
    ("Posix", "join", [("/base","a/../b/"), ("/base/",""), ("",""), ("a","/b")]),
    ("Windows", "join", [("C:/base","./foo/../x/"), ("C:","foo"), ("//h/s/base","foo"),
        ("C:/base","D:relative"), ("C:/base","C:/other"), ("C:/base","\\other"), ("C:/base","//h/s")]),
    ("Posix", "extension", [("/a/archive.tar.gz",""), (".env",".local"), ("file.",""),
        ("file","."), ("a/..",".txt"), ("/","")]),
    ("Windows", "extension", [("C:/a/.env",".local"), ("C:/a/",".txt"), ("C:",".txt"), ("//h/s",".txt")]),
    ("Posix", "relative", [("/a/b/c","/a/b"),("/a/x","/a/b/c"),("/a/b/..","/a"),("a/b","a"),
        ("../a","b"),("/a","a"),("/../a","/")]),
    ("Windows", "relative", [("C:/base/target","c:/base/other"),("C:/base/Target","C:/base/target"),
        ("C:/base","D:/base"),("C:base/target","c:base"),("C:/base","C:base"),
        ("\\base/target","\\base"),("//host/share/base/target","\\\\host\\share\\base"),
        ("//HOST/share/base","//host/share/base"),("//host/share1/base","//host/share2/base")]),
    ("Posix", "split", [("",),("/",),("a//b/./",)]),
    ("Windows", "split", [("C:",),("C:foo",),("C:/foo",),("//host/share",),("//host/share/foo/",)]),
)
for flavor, operation, entries in CASES:
    low = posixpath if flavor == "Posix" else ntpath
    pure = PurePosixPath if flavor == "Posix" else PureWindowsPath
    for args in entries:
        try:
            if operation == "normalize":
                result = low.normpath(*args)
            elif operation == "join":
                result = low.join(*args)
            elif operation == "extension":
                result = str(pure(args[0]).with_suffix(args[1]))
            elif operation == "relative":
                # PurePath only, no current directory or filesystem calls.
                result = str(pure(low.normpath(args[0])).relative_to(pure(low.normpath(args[1])), walk_up=True))
            else:
                result = low.split(args[0])
        except ValueError as exc:
            result = {"error":type(exc).__name__}
        print(json.dumps({"flavor":flavor,"operation":operation,"input":args,"reference":result},ensure_ascii=False))
