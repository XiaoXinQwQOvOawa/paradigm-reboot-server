#!/usr/bin/env python3
"""
Patch a loose global-metadata.dat / libil2cpp.so pair (already extracted
from an APK) with the same rewrites patch_client.py applies inside an APK:

  * API/battle endpoint string literals -> the new bases,
  * 16-byte NetworkUtils.key -> --api-key,
  * NOP the two OTP.Get calls so the fixed key is used directly.

Use this when only the extracted files are available; put the patched
copies back into the APK afterwards and re-sign it.
"""

import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from patch_client import OLD_API_KEY, OLD_OTP, parse_base, patch_library, patch_metadata


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--metadata", required=True, help="original global-metadata.dat")
    parser.add_argument("--library", required=True, help="original libil2cpp.so")
    parser.add_argument("--api-base", required=True, help="game API base, e.g. https://apiparadigm.arcaxa.xin")
    parser.add_argument("--battle-base", required=True, help="battle HTTP base, e.g. https://battleparadigm.arcaxa.xin")
    parser.add_argument(
        "--api-key",
        default="paradigmapikey00",
        help="16-character ASCII AES key (must match server AES_KEY)",
    )
    parser.add_argument(
        "--keep-otp",
        action="store_true",
        help="keep the original OTP-derived key; server AES_KEY must then be "
             "Paradigm9537c1fa instead of --api-key",
    )
    parser.add_argument("--out-dir", default="patched", help="output directory for patched files")
    args = parser.parse_args()

    api_base = parse_base(args.api_base, "--api-base")
    battle_base = parse_base(args.battle_base, "--battle-base")
    if len(args.api_key) != 16 or not args.api_key.isascii():
        raise SystemExit("--api-key must be exactly 16 ASCII characters")

    metadata = open(args.metadata, "rb").read()
    library = open(args.library, "rb").read()

    if args.keep_otp:
        patched_metadata = patch_metadata(metadata, api_base, battle_base, None)
        patched_library = patch_library(library, patch_otp=False)
        effective = bytes(a ^ b for a, b in zip(OLD_API_KEY, OLD_OTP))
        print(f"[crypto] OTP kept; server AES_KEY must be {effective.decode('ascii')!r}")
    else:
        patched_metadata = patch_metadata(metadata, api_base, battle_base, args.api_key)
        patched_library = patch_library(library, patch_otp=True)

    os.makedirs(args.out_dir, exist_ok=True)
    meta_out = os.path.join(args.out_dir, "global-metadata.dat")
    lib_out = os.path.join(args.out_dir, "libil2cpp.so")
    with open(meta_out, "wb") as f:
        f.write(patched_metadata)
    with open(lib_out, "wb") as f:
        f.write(patched_library)
    print(f"[out] {meta_out} ({len(patched_metadata)} bytes)")
    print(f"[out] {lib_out} ({len(patched_library)} bytes)")
    print("[out] put these back into the APK and re-sign; battle key needs no patch "
          "(client literal is already paradigmbattle00)")


if __name__ == "__main__":
    sys.exit(main())
