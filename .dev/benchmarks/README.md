# Experimental library workloads

This opt-in native harness checks a fixed workload matrix against the local
library modules. It does not install a standard library or add dependencies to
the compiler repository. Run with a trusted local Phos executable, its native
Rust toolchain, and this trusted library checkout:

    python3 -B .dev/benchmarks/library_workloads.py --compiler /path/to/phos --report /tmp/library-workloads.json

The report path must be new. Use `--group bytes`, `--group text`,
`--group numeric`, or `--group iteration` to isolate a group. Unit checks:

    python3 -B -m unittest discover -s .dev/benchmarks -p 'test_*.py'

The four groups contain 18 workload labels and 14 correctness witnesses.
They cover byte comparison/search/count, Unicode scalar and literal string
operations, byte-weighted replacement checksums, CRC-32/ISO-HDLC, a positive
finite F64 sqrt/FMA recurrence, and iteration/append controls. Two text count
labels intentionally invoke the same literal count API, and iterator controls
are not claims of distinct algorithms. Exact replacement equality, Unicode
combining/astral examples, successful result variants, optional absence and
presence, and recurrence boundary values are checked separately.

For each group, Dev and Prod each build and execute three times: a fresh Phos
home, a second build with that retained home, and a different fresh home.
The report records elapsed whole build command and whole executable times,
not inner-loop throughput or a guaranteed cache hit. Shared library manifest, root export and library-tree source hashes, compiler binary hash/version, local PATH-selected Rust
compiler version/executable hash, harness hash, platform, fixture hash,
generated consumer hashes and exact validated outcomes are recorded. The
compiler, Rust identity, harness and package hashes are rechecked before
publishing a report. No system cache is
cleared. The isolated temporary consumer uses only the explicitly selected local
shared dependency-free local library path (or no dependency for the iteration
control) and an empty standard-library override. Shared library dependency
declarations or symlinks are rejected; neither source checkout
nor the user's existing Phos home is modified. Only trusted local code should
be run. Source identity checks before/after are not an atomic filesystem
snapshot or authentication of the compiler.

A nonzero exit, timeout, malformed output, unexpected program stderr,
wrong value or changed recorded source invalidates the run and no report
is written. Command output is checked against a 64 KiB per-stream limit;
each command has a configurable timeout. Existing reports are never
overwritten. The harness is not a portable target, machine-independent
performance comparison, hosted CI gate, or proof of per-operation speed.
