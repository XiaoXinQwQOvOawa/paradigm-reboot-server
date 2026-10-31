#!/usr/bin/env python3
"""
Turn the Android app-data folder (the contents of
/storage/emulated/0/Android/data/com.tunergames.paradigm/) into the layout
served by HOTASSETS_ORIGIN:

  <out>/catalog/android/catalog.json
  <out>/catalog/android/catalog_checksum.json
  <out>/assets/android/postdownloadpack_.../*.bundle

The same data is mirrored for ios so proxy requests do not 404.  Bundles are
hard-linked by default (no extra disk usage on the same volume); use --copy if
the output is on another volume or filesystem.

Usage:
  python scripts/prepare_hotassets.py \
    --source "C:/Users/Rico_/Desktop/范式起源/com.tunergames.paradigm/files/assetpacks" \
    --out "C:/Users/Rico_/Desktop/范式起源/hotassets"
"""

import argparse
import json
import os
import re
import shutil
import time
import zlib
from pathlib import Path

RUNTIME_PREFIX = "{PostDownloadSecureAddressables.RuntimePath}/"


def latest_catalog(source: Path) -> Path:
    catalogs = sorted(source.glob("catalog_D*.json"), key=lambda p: p.stat().st_mtime)
    if not catalogs:
        raise SystemExit(f"no catalog_D*.json found in {source}")
    return catalogs[-1]


def crc32_file(path: Path) -> int:
    crc = 0
    with path.open("rb") as fh:
        while True:
            chunk = fh.read(4 * 1024 * 1024)
            if not chunk:
                break
            crc = zlib.crc32(chunk, crc)
    return crc & 0xFFFFFFFF


def place(source: Path, destination: Path, copy: bool) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    if destination.exists():
        destination.unlink()
    if not copy:
        try:
            os.link(source, destination)
            return
        except OSError:
            pass
    shutil.copy2(source, destination)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--source",
        default="C:/Users/Rico_/Desktop/范式起源/com.tunergames.paradigm/files/assetpacks",
        help="directory containing catalog_D*.json and postdownloadpack_* bundles",
    )
    parser.add_argument(
        "--out",
        default="C:/Users/Rico_/Desktop/范式起源/hotassets",
        help="output root; this becomes HOTASSETS_ORIGIN",
    )
    parser.add_argument("--catalog", help="explicit catalog_D*.json path")
    parser.add_argument("--copy", action="store_true", help="copy bundles instead of hard-linking")
    parser.add_argument("--skip-checksum", action="store_true", help="skip CRC32 generation")
    args = parser.parse_args()

    source = Path(args.source)
    out = Path(args.out)
    if not source.is_dir():
        raise SystemExit(f"source is not a directory: {source}")

    catalog_path = Path(args.catalog) if args.catalog else latest_catalog(source)
    if not catalog_path.is_file():
        raise SystemExit(f"catalog not found: {catalog_path}")

    match = re.search(r"catalog_D(\d+)\.json$", catalog_path.name)
    version = int(match.group(1)) if match else 0

    platforms = ("android", "ios")
    for platform in platforms:
        (out / "catalog" / platform).mkdir(parents=True, exist_ok=True)
        (out / "assets" / platform).mkdir(parents=True, exist_ok=True)

    catalog_bytes = catalog_path.read_bytes()
    catalog = json.loads(catalog_bytes.decode("utf-8"))
    for platform in platforms:
        (out / "catalog" / platform / "catalog.json").write_bytes(catalog_bytes)

    internal_ids = [item for item in catalog.get("m_InternalIds", []) if isinstance(item, str)]
    bundles: list[Path] = []
    for path in source.rglob("*.bundle"):
        if path.is_file():
            bundles.append(path)

    print(f"catalog: {catalog_path} (version {version})")
    print(f"bundles: {len(bundles)}")
    total_bytes = 0
    for index, path in enumerate(bundles, 1):
        rel = path.relative_to(source).as_posix()
        total_bytes += path.stat().st_size
        for platform in platforms:
            place(path, out / "assets" / platform / rel, args.copy)
        if index % 500 == 0:
            print(f"  linked/copied {index}/{len(bundles)}")

    checksum: dict[str, int] = {}
    if not args.skip_checksum:
        seen: set[str] = set()
        for internal_id in internal_ids:
            if not internal_id.startswith(RUNTIME_PREFIX):
                continue
            rel = internal_id[len(RUNTIME_PREFIX):]
            path = source / rel
            if not path.is_file() or rel in seen:
                continue
            seen.add(rel)
            value = crc32_file(path)
            checksum[internal_id] = value
            checksum[rel] = value
            checksum["/" + rel] = value

        for path in bundles:
            rel = path.relative_to(source).as_posix()
            if rel in seen:
                continue
            seen.add(rel)
            value = crc32_file(path)
            checksum[rel] = value
            checksum["/" + rel] = value
            checksum[path.name] = value

        checksum_text = json.dumps(checksum, indent=2, sort_keys=True)
        for platform in platforms:
            (out / "catalog" / platform / "catalog_checksum.json").write_text(
                checksum_text, encoding="utf-8"
            )
        print(f"checksum entries: {len(checksum)}")
    else:
        print("checksum generation skipped")

    manifest = {
        "createdAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "catalogVersion": version,
        "catalogFile": catalog_path.name,
        "bundleCount": len(bundles),
        "bundleBytes": total_bytes,
        "layout": {
            "catalog": "/catalog/<platform>/catalog.json",
            "checksum": "/catalog/<platform>/catalog_checksum.json",
            "assets": "/assets/<platform>/<bundle path>",
        },
    }
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    print(f"output: {out}")
    print("set HOTASSETS_ORIGIN to the public root of this folder")


if __name__ == "__main__":
    main()
