# Original native Phos Pulsar illustration

Run this sample using a trusted local Phos executable, a fresh local project,
and an explicit local dependency on the shared `phos_libs` package:

```sh
work=$(mktemp -d)
cd "$work"
phos init consumer
cd consumer
phos mod get /absolute/path/to/phos_libs
cp /absolute/path/to/phos_libs/lib/media_image/.dev/references/pulsar.phos main.phos
phos run main.phos -p prod
```

This produces `pulsar.ppm`, a 960×640 binary RGB8 P6 raster. The sample uses
integer geometry for a stylized, original white neutron star, cyan and violet
beams, luminous loops and a seeded arithmetic star pattern. It is an artistic
illustration, not an astrophysics simulation. Only output file creation and
channel conversion use small native Rust operations. The output is explicitly
created without overwriting an existing file. No network, external asset or
external Rust crate is required. The image may be opened in an image viewer or
converted to PNG; this is native Phos rendering, not WebAssembly.
