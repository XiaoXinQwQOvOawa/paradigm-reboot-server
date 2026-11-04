#!/usr/bin/env python3
"""
Repoint a Paradigm: Reboot 4.12.1 iOS client (decrypted IPA) at a private server.

This is the iOS counterpart of patch_client.py.  The IPA keeps its endpoints
as IL2CPP string literals in
Payload/<App>.app/Data/Managed/Metadata/global-metadata.dat, and its request
key is combined with an OTP byte-array step in
NetworkUtils.<SendTgServerEncrypted>d__14<object>.MoveNext, which is compiled
into Payload/<App>.app/Frameworks/UnityFramework.framework/UnityFramework.

The script:

  * rewrites the API/battle endpoint literals in global-metadata.dat
    (any length; the string literal table is rebuilt and the metadata
    section offsets updated),
  * replaces the 16-byte NetworkUtils.key with an ASCII key the server can
    hold in AES_KEY,
  * NOPs the two OTP.Get(byte[], byte[]) calls in UnityFramework so that
    fixed key is used directly,
  * drops the now-invalid _CodeSignature entries and, when a plain http://
    base is used, adds an ATS exception to the app's Info.plist.

The output IPA is unsigned: sign it with Sideloadly / AltStore / TrollStore /
eSign (or ldid on a jailbroken device) before installing.
"""

import argparse
import os
import plistlib
import shutil
import struct
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from patch_client import OLD_API_KEY, OLD_OTP, parse_base, patch_metadata

META_SUFFIX = "/Data/Managed/Metadata/global-metadata.dat"
LIB_SUFFIX = "/Frameworks/UnityFramework.framework/UnityFramework"

MACHO_MAGIC_64 = 0xFEEDFACF
FAT_MAGIC = 0xCAFEBABE
FAT_MAGIC_64 = 0xCAFEBABF
LC_SEGMENT_64 = 0x19

# 4.12.1 arm64 UnityFramework.  OTP_GET_OFFSET is OTP.Get(byte[], byte[]);
# OTP_CALL_OFFSETS are the two BL sites in
# NetworkUtils.<SendTgServerEncrypted>d__14<object>.MoveNext, the same pair
# patch_client.py NOPs in libil2cpp.so.
OTP_GET_OFFSET = 0x10A1FB4
OTP_CALL_OFFSETS = (0x23DD334, 0x23DDD44)
NOP = struct.pack("<I", 0xD503201F)


def discover_app(names):
    apps = sorted({
        name[: -len(META_SUFFIX)]
        for name in names
        if name.startswith("Payload/") and name.endswith(META_SUFFIX)
    })
    if len(apps) != 1:
        raise SystemExit(
            "expected exactly one Payload/<App>.app with a global-metadata.dat "
            f"entry, found {len(apps)}"
        )

    app = apps[0]
    meta_name = app + META_SUFFIX
    lib_name = app + LIB_SUFFIX
    info_name = app + "/Info.plist"
    for entry in (lib_name, info_name):
        if entry not in names:
            raise SystemExit(f"{entry} not found in IPA")
    return app, meta_name, lib_name, info_name


def macho_segments(blob):
    if len(blob) < 32:
        raise SystemExit("UnityFramework is too small to be a Mach-O file")
    magic = struct.unpack_from("<I", blob, 0)[0]
    if magic in (FAT_MAGIC, FAT_MAGIC_64):
        raise SystemExit(
            "UnityFramework is a FAT Mach-O; patch the arm64 slice instead"
        )
    if magic != MACHO_MAGIC_64:
        raise SystemExit(f"unexpected UnityFramework magic: {magic:#x}")

    ncmds, sizeofcmds = struct.unpack_from("<II", blob, 16)
    if sizeofcmds > len(blob) - 32:
        raise SystemExit("Mach-O load commands run past the end of the file")

    offset = 32
    segments = []
    for _ in range(ncmds):
        if offset + 8 > len(blob):
            raise SystemExit("truncated Mach-O load command")
        cmd, cmdsize = struct.unpack_from("<II", blob, offset)
        if cmdsize < 8 or offset + cmdsize > len(blob):
            raise SystemExit(f"invalid Mach-O load command size {cmdsize}")
        if cmd == LC_SEGMENT_64:
            if cmdsize < 72:
                raise SystemExit("truncated LC_SEGMENT_64")
            name = blob[offset + 8:offset + 24].rstrip(b"\0").decode(
                "ascii", "replace"
            )
            vmaddr, vmsize, fileoff, filesize = struct.unpack_from(
                "<QQQQ", blob, offset + 24
            )
            segments.append((name, vmaddr, vmsize, fileoff, filesize))
        offset += cmdsize
    return segments


def va_for_offset(segments, file_offset, label):
    for name, vmaddr, vmsize, fileoff, filesize in segments:
        if fileoff <= file_offset < fileoff + filesize:
            return vmaddr + (file_offset - fileoff)
    raise SystemExit(f"{label} offset {file_offset:#x} is not inside a segment")


def patch_framework(blob, patch_otp=True):
    segments = macho_segments(blob)
    expected_target = va_for_offset(segments, OTP_GET_OFFSET, "OTP.Get")
    patched = bytearray(blob)

    for call_offset in OTP_CALL_OFFSETS:
        call_va = va_for_offset(segments, call_offset, "OTP call")
        word = struct.unpack_from("<I", patched, call_offset)[0]
        if (word & 0xFC000000) != 0x94000000:
            raise SystemExit(
                f"{call_offset:#x} is not a BL instruction (word {word:#010x}); "
                "is this the same client build?"
            )
        immediate = word & 0x03FFFFFF
        if immediate & 0x02000000:
            immediate -= 0x04000000
        target = call_va + immediate * 4
        if target != expected_target:
            raise SystemExit(
                f"{call_offset:#x} calls {target:#x}, expected OTP.Get "
                f"{expected_target:#x}"
            )
        if patch_otp:
            struct.pack_into("<I", patched, call_offset, struct.unpack("<I", NOP)[0])
            print(f"[framework] NOP OTP.Get call at {call_offset:#x} (VA {call_va:#x})")
        else:
            print(f"[framework] kept OTP.Get call at {call_offset:#x}")
    return bytes(patched)


def patch_info_plist(blob):
    info = plistlib.loads(blob)
    fmt = plistlib.FMT_BINARY if blob[:8] == b"bplist00" else plistlib.FMT_XML

    transport = info.get("NSAppTransportSecurity")
    if not isinstance(transport, dict):
        transport = {}
        info["NSAppTransportSecurity"] = transport
    transport["NSAllowsArbitraryLoads"] = True
    transport["NSAllowsLocalNetworking"] = True
    info.setdefault(
        "NSLocalNetworkUsageDescription",
        "Connects to the custom Paradigm: Reboot API and battle server.",
    )
    return plistlib.dumps(info, fmt=fmt, sort_keys=False)


def is_signature_entry(name):
    return (
        "/_CodeSignature/" in name
        or "/SC_Info/" in name
        or name.endswith("/embedded.mobileprovision")
    )


def main():
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--input", required=True, help="original (decrypted) IPA")
    parser.add_argument("--output", required=True, help="patched IPA to write")
    parser.add_argument(
        "--api-base",
        required=True,
        help="game API base, e.g. https://apiparadigm.arcaxa.xin",
    )
    parser.add_argument(
        "--battle-base",
        required=True,
        help="battle HTTP base, e.g. https://battleparadigm.arcaxa.xin",
    )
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
    args = parser.parse_args()

    api_base = parse_base(args.api_base, "--api-base")
    battle_base = parse_base(args.battle_base, "--battle-base")
    if len(args.api_key) != 16 or not args.api_key.isascii():
        raise SystemExit("--api-key must be exactly 16 ASCII characters")

    source = os.path.abspath(args.input)
    destination = os.path.abspath(args.output)
    if source == destination:
        raise SystemExit("--input and --output must differ")

    with zipfile.ZipFile(source, "r") as zin:
        names = set(zin.namelist())
        app, meta_name, lib_name, info_name = discover_app(names)
        metadata = zin.read(meta_name)
        framework = zin.read(lib_name)
        plist_bytes = zin.read(info_name)

    print(f"[ipa] app bundle: {app}")
    if args.keep_otp:
        patched_metadata = patch_metadata(metadata, api_base, battle_base, None)
        patched_framework = patch_framework(framework, patch_otp=False)
        effective = bytes(a ^ b for a, b in zip(OLD_API_KEY, OLD_OTP))
        print(f"[crypto] OTP kept; server AES_KEY must be {effective.decode('ascii')!r}")
    else:
        patched_metadata = patch_metadata(metadata, api_base, battle_base, args.api_key)
        patched_framework = patch_framework(framework, patch_otp=True)

    if api_base.startswith("http://") or battle_base.startswith("http://"):
        patched_plist = patch_info_plist(plist_bytes)
        print("[plist] added ATS exception for plain HTTP bases")
    else:
        patched_plist = plist_bytes
        print("[plist] HTTPS bases; Info.plist unchanged")

    # Stream everything but the patched entries, then write the new IPA through
    # a temporary file so a failure does not leave a half-written archive.
    temp = destination + ".tmp"
    print(f"[ipa] rebuilding {source} -> {destination}")
    with zipfile.ZipFile(source, "r") as zin, zipfile.ZipFile(
        temp, "w", allowZip64=True
    ) as zout:
        for info in zin.infolist():
            if is_signature_entry(info.filename):
                continue

            out_info = zipfile.ZipInfo(info.filename, info.date_time)
            out_info.compress_type = info.compress_type
            out_info.external_attr = info.external_attr
            out_info.internal_attr = info.internal_attr
            out_info.create_system = info.create_system

            if info.is_dir():
                zout.writestr(out_info, b"")
                continue

            replacement = None
            if info.filename == meta_name:
                replacement = patched_metadata
            elif info.filename == lib_name:
                replacement = patched_framework
            elif info.filename == info_name:
                replacement = patched_plist

            if replacement is not None:
                zout.writestr(out_info, replacement)
            else:
                with zin.open(info, "r") as src, zout.open(out_info, "w") as dst:
                    shutil.copyfileobj(src, dst, length=1024 * 1024)

    os.replace(temp, destination)
    print(f"[ipa] wrote {destination} ({os.path.getsize(destination)} bytes)")
    print("[ipa] unsigned: re-sign (Sideloadly/AltStore/TrollStore/eSign) before installing")


if __name__ == "__main__":
    main()
