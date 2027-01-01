"""Portable stdlib checks (Python 3.13+). No ambient home, cwd or FS access."""
import ntpath
import posixpath
from pathlib import PureWindowsPath

assert posixpath.normpath(posixpath.join("/src/lib", "../文")) == "/src/文"
assert posixpath.commonpath(["/a/b", "/a/beta"]) == "/a"
assert posixpath.commonpath(["/é", "/e"]) == "/"
assert posixpath.commonpath(["x", "y"]) == ""  # Render uses "." in Legacy.
assert ntpath.normpath(ntpath.join("D:/dir", "/x")) == r"D:\x"
assert ntpath.normpath(ntpath.join("//h/s/a", "/x")) == r"\\h\s\x"
assert ntpath.normpath(ntpath.join("C:/dir", "c:../x")) == r"c:\x"  # cwd case in Legacy
assert ntpath.join("C:/dir", "D:a") == "D:a"  # Legacy requires a matching drive.
assert ntpath.isreserved("LPT².txt") and ntpath.isreserved("aux .txt")
assert ntpath.isreserved("NUL") and ntpath.isreserved("x.")
assert not ntpath.isreserved("COM10") and not ntpath.isreserved(".git")
assert PureWindowsPath("C:/a/b") == PureWindowsPath("c:/a/B")  # Drive only in Legacy.
assert posixpath.normpath("/a/../..") == "/"  # Legacy reports AboveRoot.
raw = b"/\xff/\x80"
assert raw.decode("utf8", "surrogateescape").encode("utf8", "surrogateescape") == raw
wide = b"C\x00:\x00\\\x00\x00\xd8.\x00\x00\xdc"
assert wide.decode("utf-16le", "surrogatepass").encode("utf-16le", "surrogatepass") == wide
print("15 lexical context and lossless round-trip checks passed")
