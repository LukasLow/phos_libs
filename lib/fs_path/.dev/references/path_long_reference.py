"""Independent pure lexical reference. No filesystem operation on path strings."""
import ntpath
import posixpath
from pathlib import PurePosixPath, PureWindowsPath

retained = "/".join(f"文{i}" for i in range(256))
cancels = "gone/.././" * 256
unresolved = "../" * 256
assert posixpath.normpath(f"{retained}/{cancels}end/") == f"{retained}/end"
assert posixpath.normpath(f"{unresolved}{cancels}end") == f"{unresolved}end"
assert ntpath.normpath(f"c:/{retained}/{cancels}end/") == f"c:\\{retained}\\end".replace("/", "\\")
assert ntpath.normpath(f"//srv/share/{cancels}end") == "\\\\srv\\share\\end"
assert posixpath.normpath(cancels) == "."
assert posixpath.relpath(f"/{retained}/{cancels}target", f"/{retained}/base") == "../target"
# Intentional divergence: Legacy rejects rooted overrun instead of clamping.
assert posixpath.normpath(f"/{cancels}../end") == "/end"
assert ntpath.normpath(f"C:/{cancels}../end") == "C:\\end"
assert ntpath.normpath(f"//srv/share/{cancels}../end") == "\\\\srv\\share\\end"
# PurePath erases dot components; Legacy raw prefix retains them.
prefix = PurePosixPath(f"/{retained}")
target = PurePosixPath(f"/{retained}/{cancels}target")
assert target.is_relative_to(prefix)
assert str(target.relative_to(prefix)) == ("gone/../" * 256) + "target"
assert PureWindowsPath("C:/A").is_relative_to(PureWindowsPath("c:/a"))
print("Python: 12 long-chain/shared-or-deliberate-difference assertions passed")
