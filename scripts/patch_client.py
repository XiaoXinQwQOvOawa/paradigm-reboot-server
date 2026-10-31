#!/usr/bin/env python3
"""
Repoint a Paradigm: Reboot 4.12.1 Android client at a private server.

The client keeps its endpoints as IL2CPP string literals in
global-metadata.dat and derives its request key with an OTP step in
NetworkUtils.SendTgServerEncrypted.  This script:

  * rewrites the API/battle endpoint literals (any length; the string
    literal table is rebuilt and the metadata section offsets updated),
  * replaces the 16-byte NetworkUtils.key with an ASCII key the server
    can hold in AES_KEY,
  * NOPs the two OTP.Get calls in the encrypted request/response paths
    so that fixed key is used directly.

Run the signing step afterwards (zipalign + apksigner / uber-apk-signer).
"""

import argparse
import os
import re
import shutil
import struct
import sys
import zipfile

META_ENTRY = "assets/bin/Data/Managed/Metadata/global-metadata.dat"
LIB_ENTRY = "lib/arm64-v8a/libil2cpp.so"

# Il2CppGlobalMetadataHeader is a flat array of int32 fields.
HEADER_FIELDS = [
    ("sanity", "u32"),
    ("version", "u32"),
    ("stringLiteralOffset", "u32"), ("stringLiteralCount", "u32"),
    ("stringLiteralDataOffset", "u32"), ("stringLiteralDataCount", "u32"),
    ("stringOffset", "u32"), ("stringCount", "u32"),
    ("eventsOffset", "u32"), ("eventsCount", "u32"),
    ("propertiesOffset", "u32"), ("propertiesCount", "u32"),
    ("methodsOffset", "u32"), ("methodsCount", "u32"),
    ("parameterDefaultValuesOffset", "u32"), ("parameterDefaultValuesCount", "u32"),
    ("fieldDefaultValuesOffset", "u32"), ("fieldDefaultValuesCount", "u32"),
    ("fieldAndParameterDefaultValueDataOffset", "u32"),
    ("fieldAndParameterDefaultValueDataCount", "u32"),
    ("fieldMarshaledSizesOffset", "u32"), ("fieldMarshaledSizesCount", "u32"),
    ("parametersOffset", "u32"), ("parametersCount", "u32"),
    ("fieldsOffset", "u32"), ("fieldsCount", "u32"),
    ("genericParametersOffset", "u32"), ("genericParametersCount", "u32"),
    ("genericParameterConstraintsOffset", "u32"), ("genericParameterConstraintsCount", "u32"),
    ("genericContainersOffset", "u32"), ("genericContainersCount", "u32"),
    ("nestedTypesOffset", "u32"), ("nestedTypesCount", "u32"),
    ("interfacesOffset", "u32"), ("interfacesCount", "u32"),
    ("vtableMethodsOffset", "u32"), ("vtableMethodsCount", "u32"),
    ("interfaceOffsetsOffset", "u32"), ("interfaceOffsetsCount", "u32"),
    ("typeDefinitionsOffset", "u32"), ("typeDefinitionsCount", "u32"),
    ("imagesOffset", "u32"), ("imagesCount", "u32"),
    ("assembliesOffset", "u32"), ("assembliesCount", "u32"),
    ("fieldRefsOffset", "u32"), ("fieldRefsCount", "u32"),
    ("referencedAssembliesOffset", "u32"), ("referencedAssembliesCount", "u32"),
    ("attributeDataOffset", "u32"), ("attributeDataCount", "u32"),
    ("attributeDataRangeOffset", "u32"), ("attributeDataRangeCount", "u32"),
    ("unresolvedVirtualCallParameterTypesOffset", "u32"),
    ("unresolvedVirtualCallParameterTypesCount", "u32"),
    ("unresolvedVirtualCallParameterRangesOffset", "u32"),
    ("unresolvedVirtualCallParameterRangesCount", "u32"),
    ("windowsRuntimeTypeNamesOffset", "u32"), ("windowsRuntimeTypeNamesCount", "u32"),
    ("windowsRuntimeStringsOffset", "u32"), ("windowsRuntimeStringsCount", "u32"),
    ("exportedTypeDefinitionsOffset", "u32"), ("exportedTypeDefinitionsCount", "u32"),
]

META_MAGIC = 0xFAB11BAF
META_VERSION = 31

# 16-byte NetworkUtils.key in this build.  It is stored as RVA field data
# referenced by <PrivateImplementationDetails>.2CA0B7...
OLD_API_KEY = bytes.fromhex("a12e56dfad9effe06b75bee216107758")
OLD_OTP = bytes.fromhex("f14f24bec9f7988d52408dd575211139")

BATTLE_PREFIXES = (
    b"https://global.battle.tunergames.com",
    b"https://test.battle.tunergames.com",
)

WS_LITERALS = (
    b"wss://global.battle.tunergames.com/battle_ws",
    b"wss://test.battle.tunergames.com/battle_ws",
)

OTP_GET_VA = 0x1CB897C
OTP_CALL_VAS = (0x2D738A4, 0x2D743F8)  # NetworkUtils.SendTgServerEncrypted<object>.MoveNext
NOP = struct.pack("<I", 0xD503201F)

SIGNATURE_SUFFIXES = (".SF", ".RSA", ".DSA", ".EC")


def parse_base(value, label):
    value = value.rstrip("/")
    if not re.match(r"^https?://[^/]+", value):
        raise SystemExit(f"{label} must start with http:// or https://: {value!r}")
    return value


def patch_metadata(blob, api_base, battle_base, api_key):
    magic, version = struct.unpack_from("<II", blob, 0)
    if magic != META_MAGIC or version != META_VERSION:
        raise SystemExit(
            f"unexpected metadata magic/version: {magic:#x}/{version} "
            f"(expected {META_MAGIC:#x}/{META_VERSION})"
        )

    header = {}
    for index, (name, _) in enumerate(HEADER_FIELDS):
        header[name] = struct.unpack_from("<I", blob, index * 4)[0]

    literal_offset = header["stringLiteralOffset"]
    literal_count = header["stringLiteralCount"]
    data_offset = header["stringLiteralDataOffset"]
    data_count = header["stringLiteralDataCount"]
    if literal_count % 8:
        raise SystemExit("string literal table is not a multiple of 8 bytes")
    entries = literal_count // 8
    data_end = data_offset + data_count
    if data_end > len(blob):
        raise SystemExit("metadata string literal data runs past end of file")

    replacements = {
        b"https://api.paradigm.tunergames.com": api_base.encode(),
        b"https://api.paradigm.tunergames.com/server": api_base.encode() + b"/server",
        b"https://api.paradigmchina.tunergames.com": api_base.encode(),
        b"https://tuner-api.paradigmchina.tunergames.com": api_base.encode(),
        b"https://assets.paradigm.tunergames.com/global.json": api_base.encode() + b"/global.json",
    }
    ws_base = re.sub(r"^http", "ws", battle_base)
    for value in WS_LITERALS:
        replacements[value] = ws_base.encode() + b"/battle_ws"

    new_data = bytearray()
    new_table = bytearray()
    replaced = {key: 0 for key in replacements}
    prefixed = {prefix: 0 for prefix in BATTLE_PREFIXES}

    for index in range(entries):
        length, data_index = struct.unpack_from(
            "<II", blob, literal_offset + index * 8
        )
        if data_offset + data_index + length > data_end:
            raise SystemExit(f"string literal {index} points outside the data blob")
        value = blob[data_offset + data_index:data_offset + data_index + length]

        new_value = replacements.get(value)
        if new_value is not None:
            replaced[value] += 1
        else:
            new_value = value
            for prefix in BATTLE_PREFIXES:
                if value.startswith(prefix + b"/"):
                    new_value = battle_base.encode() + value[len(prefix):]
                    prefixed[prefix] += 1
                    break

        new_table += struct.pack("<II", len(new_value), len(new_data))
        new_data += new_value

    # The original blob is padded to a 4-byte boundary; keep that property.
    new_data += b"\x00" * ((-len(new_data)) % 4)
    delta = len(new_data) - data_count

    new_header = bytearray(blob[:literal_offset])
    for index, (name, _) in enumerate(HEADER_FIELDS):
        value = header[name]
        if name == "stringLiteralDataCount":
            value = len(new_data)
        elif name.endswith("Offset") and value >= data_end:
            value += delta
        struct.pack_into("<I", new_header, index * 4, value)

    gap = blob[literal_offset + literal_count:data_offset]
    patched = bytes(new_header) + bytes(new_table) + gap + bytes(new_data) + blob[data_end:]

    if api_key is not None:
        key = api_key.encode("ascii")
        occurrences = patched.count(OLD_API_KEY)
        if occurrences != 1:
            raise SystemExit(
                f"expected exactly one built-in API key, found {occurrences}; "
                "is this the same client build?"
            )
        patched = patched.replace(OLD_API_KEY, key)

    print("[metadata] string literals rebuilt")
    for value, count in replaced.items():
        print(f"  {count:>2}x {value.decode(errors='replace')}")
    for prefix, count in prefixed.items():
        print(f"  {count:>2}x {prefix.decode(errors='replace')}/...")
    print(f"[metadata] data blob {data_count} -> {len(new_data)} bytes")
    if api_key is not None:
        print(f"[metadata] API key -> {api_key!r}")
    else:
        print("[metadata] API key left untouched")
    return patched


def va_to_offset(segments, va):
    for vaddr, offset, filesz in segments:
        if vaddr <= va < vaddr + filesz:
            return offset + (va - vaddr)
    raise SystemExit(f"VA {va:#x} is not inside a loadable segment")


def patch_library(blob, patch_otp=True):
    if blob[:4] != b"\x7fELF" or blob[4] != 2 or blob[5] != 1:
        raise SystemExit("libil2cpp.so is not a little-endian ELF64")
    phoff = struct.unpack_from("<Q", blob, 0x20)[0]
    phentsize = struct.unpack_from("<H", blob, 0x36)[0]
    phnum = struct.unpack_from("<H", blob, 0x38)[0]
    segments = []
    for index in range(phnum):
        off = phoff + index * phentsize
        p_type = struct.unpack_from("<I", blob, off)[0]
        if p_type != 1:  # PT_LOAD
            continue
        p_offset = struct.unpack_from("<Q", blob, off + 8)[0]
        p_vaddr = struct.unpack_from("<Q", blob, off + 16)[0]
        p_filesz = struct.unpack_from("<Q", blob, off + 32)[0]
        segments.append((p_vaddr, p_offset, p_filesz))

    patched = bytearray(blob)
    for call_va in OTP_CALL_VAS:
        file_offset = va_to_offset(segments, call_va)
        word = struct.unpack_from("<I", patched, file_offset)[0]
        if (word & 0xFC000000) != 0x94000000:
            raise SystemExit(f"{call_va:#x} is not a BL instruction")
        immediate = word & 0x03FFFFFF
        if immediate & 0x02000000:
            immediate -= 0x04000000
        target = call_va + immediate * 4
        if target != OTP_GET_VA:
            raise SystemExit(
                f"{call_va:#x} calls {target:#x}, expected OTP.Get {OTP_GET_VA:#x}"
            )
        if patch_otp:
            struct.pack_into("<I", patched, file_offset, struct.unpack("<I", NOP)[0])
            print(f"[library] NOP OTP.Get call at {call_va:#x} (offset {file_offset:#x})")
        else:
            print(f"[library] kept OTP.Get call at {call_va:#x}")
    return bytes(patched)


def is_signature_entry(name):
    upper = name.upper()
    return upper == "META-INF/MANIFEST.MF" or (
        upper.startswith("META-INF/") and upper.endswith(SIGNATURE_SUFFIXES)
    )


def rebuild_apk(source, destination, replacements):
    with zipfile.ZipFile(source, "r") as zin, zipfile.ZipFile(
        destination, "w", allowZip64=True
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

            patched = replacements.get(info.filename)
            if patched is not None:
                zout.writestr(out_info, patched)
            else:
                with zin.open(info, "r") as src, zout.open(out_info, "w") as dst:
                    shutil.copyfileobj(src, dst, length=1024 * 1024)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, help="original APK")
    parser.add_argument("--output", required=True, help="patched APK")
    parser.add_argument(
        "--api-base",
        required=True,
        help="game API base, e.g. http://192.168.1.10:3000",
    )
    parser.add_argument(
        "--battle-base",
        required=True,
        help="battle HTTP base, e.g. http://192.168.1.10:3002",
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
        for entry in (META_ENTRY, LIB_ENTRY):
            if entry not in names:
                raise SystemExit(f"{entry} not found in {source}")
        metadata = zin.read(META_ENTRY)
        library = zin.read(LIB_ENTRY)

    if args.keep_otp:
        patched_metadata = patch_metadata(metadata, api_base, battle_base, None)
        patched_library = patch_library(library, patch_otp=False)
        effective = bytes(a ^ b for a, b in zip(OLD_API_KEY, OLD_OTP))
        print(f"[crypto] OTP kept; server AES_KEY must be {effective.decode('ascii')!r}")
    else:
        patched_metadata = patch_metadata(metadata, api_base, battle_base, args.api_key)
        patched_library = patch_library(library, patch_otp=True)

    replacements = {META_ENTRY: patched_metadata, LIB_ENTRY: patched_library}
    print(f"[apk] rebuilding {source} -> {destination}")
    rebuild_apk(source, destination, replacements)
    print(f"[apk] wrote {destination} ({os.path.getsize(destination)} bytes)")
    print("[apk] next: zipalign + sign, then uninstall the original app before installing")


if __name__ == "__main__":
    main()
