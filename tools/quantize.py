#!/usr/bin/env python3
"""Makes the light version (-int8) of a standalone voice in the catalog. Only for whoever maintains the app.

  pip install onnx==1.24.0 onnxruntime==1.32.0
  python3 tools/quantize.py es_ES-carlfm-medium light/ https://github.com/USER/REPO/releases/download/voices

It downloads the original, checks its hash and leaves in the folder the three files to publish at the given address: model, .json and MODEL_CARD with the attribution. At the end it writes the line to add to src/voices.tsv; the licence is that of the full voice, already in src/licenses.tsv.

It converts the encoder and the flow to 8 bits, which are almost all the weight, and leaves the decoder as it is, which is almost all the computing: it takes up a third and uses about 37 MB less RAM without using more CPU when speaking.
"""
import hashlib, sys, urllib.request
from pathlib import Path

import onnx
from onnxruntime.quantization import QuantType, quantize_dynamic

voice, folder, address = sys.argv[1], Path(sys.argv[2]), sys.argv[3].rstrip("/")
catalog = Path(__file__).parent.parent / "src" / "voices.tsv"
record = next((f for f in (l.split("\t") for l in catalog.read_text().splitlines()) if f[0] == voice and len(f) == 7), None)
if not record:
    sys.exit(f"«{voice}” is not a standalone voice from {catalog}")
_, _, hash, json_hash, url, espeak, speaker = record
folder.mkdir(parents=True, exist_ok=True)


def fetch(url, hash=None):
    data = urllib.request.urlopen(url).read()
    if hash and hashlib.sha256(data).hexdigest() != hash:
        sys.exit(f"{url} is not the expected file")
    return data


name = f"{voice}-int8"
original, model = folder / "original", folder / f"{name}.onnx"
original.write_bytes(fetch(f"{url}.onnx", hash))
(folder / f"{name}.onnx.json").write_bytes(fetch(f"{url}.onnx.json", json_hash))
changes = f"\n## Changes\n\nQuantized to 8 bits (encoder and flow) from {url}.onnx\n"
(folder / f"{name}.MODEL_CARD").write_bytes(fetch(url.rsplit("/", 1)[0] + "/MODEL_CARD") + changes.encode())

decoder = [n.name for n in onnx.load(original).graph.node if n.name.startswith("/dec/")]
if not decoder:
    sys.exit("The decoder was not found: did the way voices are exported change?")
quantize_dynamic(original, model, weight_type=QuantType.QUInt8, nodes_to_exclude=decoder)
original.unlink()

hash = hashlib.sha256(model.read_bytes()).hexdigest()
megabytes = max(1, round(model.stat().st_size / 1e6))
print("\nLine for src/voices.tsv:\n" + "\t".join([name, str(megabytes), hash, json_hash, f"{address}/{name}", espeak, speaker]))
