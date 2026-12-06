"""Fetch the unmodified Ocrs models used by PdfCraft and verify their pinned hashes."""
import hashlib
import pathlib
import sys
import urllib.request

MODELS = {
    "text-detection.onnx": "a917b23dbd9524b465df7e922641b3ff2981623df4ded5a0234004ef2fee7cfe",
    "text-recognition.onnx": "86c145c2edb96c8caed5b1ebb8f44d706408922211451c309c625157dd6061c5",
}

directory = pathlib.Path(sys.argv[1])
directory.mkdir(parents=True, exist_ok=True)
for name, expected in MODELS.items():
    file = directory / name
    if file.is_file() and hashlib.sha256(file.read_bytes()).hexdigest() == expected:
        continue
    with urllib.request.urlopen(f"https://ocrs-models.s3-accelerate.amazonaws.com/{name}", timeout=60) as response:
        data = response.read(100 * 1024 * 1024 + 1)
    if hashlib.sha256(data).hexdigest() != expected:
        raise SystemExit(f"Checksum failed for {name}")
    temporary = file.with_suffix(".part")
    temporary.write_bytes(data)
    temporary.replace(file)
