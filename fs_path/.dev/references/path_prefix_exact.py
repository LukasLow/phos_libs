"""Generate the shared prefix vectors using pathlib without filesystem access.

Run from this directory and compare stdout to path_prefix_exact.txt.
The corpus uses only the overlapping contract. No raw '.' or Windows case
differences beyond drive letters. The Legacy tests cover divergences separately.
"""
from pathlib import PurePosixPath, PureWindowsPath


def emit(kind, value, prefix):
    path = kind(value)
    try:
        parts = path.relative_to(kind(prefix)).parts
    except ValueError:
        suffix = "<mismatch>"
    else:
        suffix = "/".join(parts) or "<empty>"
        if parts and value.endswith(("/", "\\") if kind is PureWindowsPath else "/"):
            suffix += "/"
    print("Windows" if kind is PureWindowsPath else "Posix", value, prefix, suffix, sep="|")


for kind, root, other in [
    (PurePosixPath, "", ""),
    (PurePosixPath, "/", "///"),
    (PureWindowsPath, "C:", "c:"),
    (PureWindowsPath, "D:/", "d:\\\\"),
    (PureWindowsPath, "\\", "/"),
    (PureWindowsPath, "//主机/共享/", "\\\\主机\\共享\\"),
]:
    stem = "é/文😀"
    mixed = "é\\文😀" if kind is PureWindowsPath else "é//文😀"
    for tail, prefix in [
        ("", ""), ("/", ""), ("", "/"), ("///leaf/", ""),
        ("/子/leaf", "/"), ("//子", "//"), ("x/leaf", ""),
        ("再", ""), ("/a", "/ab"), ("/../end", ""),
    ]:
        emit(kind, root + stem + tail, other + stem + prefix)
    emit(kind, root + stem + "/leaf/", other + mixed)
    emit(kind, root + stem + "/leaf", other)
    emit(kind, root + stem, other + "é/文")
    emit(kind, root + stem, other + "e\u0301/文😀")

for value, prefix in [
    ("C:/文", "C:"), ("C:文", "C:/"), ("C:/文", "D:/文"),
    ("//host/share/dir", "//host/share"), ("//host/share2", "//host/share"),
    ("//host/share/dir", "//other/share"), ("//host/share/dir", "/host/share"),
]:
    emit(PureWindowsPath, value, prefix)
