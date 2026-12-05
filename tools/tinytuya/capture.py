"""Take one private, status-only TinyTuya sample from an exact target."""

from __future__ import annotations

import argparse
import getpass
import ipaddress
import json
import math
import os
import secrets
import stat
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Callable, Protocol


class StatusBackend(Protocol):
    def status(self, device_id: str, address: str, key: str,
               version: float, timeout: float) -> dict: ...


class TinyTuyaBackend:
    """Minimal adapter; deliberately exposes only Device.status()."""

    def status(self, device_id: str, address: str, key: str,
               version: float, timeout: float) -> dict:
        try:
            import tinytuya
        except ImportError as exc:
            raise RuntimeError("backend unavailable") from exc
        device = tinytuya.Device(device_id, address, key, version=version)
        device.set_socketTimeout(timeout)
        device.connection_retry_limit = 1
        try:
            return device.status()
        finally:
            device.close()


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Capture one read-only TinyTuya status sample")
    parser.add_argument("--snapshot", required=True, type=Path,
                        help="private TinyTuya snapshot JSON path")
    parser.add_argument("--device-id-file", required=True, type=Path,
                        help="private file containing the exact target identifier")
    parser.add_argument("--protocol", required=True, choices=("3.5",),
                        help="protocol version; only 3.5 is supported")
    parser.add_argument("--timeout", type=float, default=5.0)
    keys = parser.add_mutually_exclusive_group()
    keys.add_argument("--keychain-service", help="exact macOS login Keychain service name")
    keys.add_argument("--prompt-key", action="store_true",
                      help="prompt for the local key without echo (default)")
    return parser


def _resolve_record(snapshot: Path, target_id: str, protocol: float) -> tuple[str, str]:
    mode = stat.S_IMODE(snapshot.stat().st_mode)
    if mode & 0o077:
        raise ValueError("snapshot permissions are not private")
    payload = json.loads(snapshot.read_text(encoding="utf-8"))
    records = payload if isinstance(payload, list) else payload.get("devices") if isinstance(payload, dict) else None
    if not isinstance(records, list):
        raise ValueError("snapshot format invalid")
    matches = [row for row in records if isinstance(row, dict) and row.get("id") == target_id]
    if len(matches) != 1:
        raise ValueError("target must match exactly one snapshot record")
    record = matches[0]
    try:
        record_version = float(record.get("ver", record.get("version")))
    except (TypeError, ValueError):
        raise ValueError("target protocol unavailable") from None
    if record_version != protocol:
        raise ValueError("target protocol mismatch")
    address = record.get("ip") or record.get("address")
    try:
        parsed_address = ipaddress.ip_address(address)
    except (TypeError, ValueError):
        raise ValueError("target address unavailable") from None
    if parsed_address.version != 4:
        raise ValueError("target address must be IPv4")
    return target_id, address


def _hidden_key(_: argparse.Namespace) -> str:
    if not sys.stdin.isatty():
        raise RuntimeError("key prompt requires a terminal")
    key = getpass.getpass("Local device key: ")
    if not key:
        raise RuntimeError("empty key")
    if len(key.encode("utf-8")) != 16:
        raise RuntimeError("invalid local key length")
    return key


def _keychain_key(service: str) -> str:
    if not service.strip():
        raise RuntimeError("empty Keychain service")
    result = subprocess.run(
        ["/usr/bin/security", "find-generic-password", "-s", service,
         "-w", str(Path.home() / "Library/Keychains/login.keychain-db")],
        check=True, capture_output=True, text=True, timeout=45,
    )
    key = result.stdout.rstrip("\r\n")
    if not key:
        raise RuntimeError("empty Keychain item")
    if len(key.encode("utf-8")) != 16:
        raise RuntimeError("invalid local key length")
    return key


def _typed_dps(response: object) -> dict[str, str | int | float | bool | None]:
    if not isinstance(response, dict) or not isinstance(response.get("dps"), dict):
        raise ValueError("status response has no DPS map")
    dps = response["dps"]
    clean: dict[str, str | int | float | bool | None] = {}
    if not dps:
        raise ValueError("DPS map is empty")
    for key, value in dps.items():
        if not isinstance(key, str) or not key.isdecimal() or not isinstance(value, (str, int, float, bool, type(None))):
            raise ValueError("DPS contains unsupported value")
        if isinstance(value, float) and not math.isfinite(value):
            raise ValueError("DPS contains non-finite number")
        clean[key] = value
    return clean


def _save(directory: Path, dps: dict) -> Path:
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    if stat.S_IMODE(directory.stat().st_mode) & 0o077:
        raise ValueError("output directory permissions are not private")
    stamp = datetime.now(timezone.utc)
    filename = f"sample-{stamp.strftime('%Y%m%dT%H%M%S')}-{secrets.token_hex(6)}.json"
    path = directory / filename
    record = {"timestamp_utc": stamp.isoformat(timespec="milliseconds").replace("+00:00", "Z"),
              "dps": dps}
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as stream:
            json.dump(record, stream, ensure_ascii=False, separators=(",", ":"))
            stream.write("\n")
    except Exception:
        path.unlink(missing_ok=True)
        raise
    return path


def run(argv: list[str] | None = None, *, backend: StatusBackend | None = None,
        key_provider: Callable[[argparse.Namespace], str] | None = None,
        emit: Callable[[str], None] = print, output_dir: Path | None = None) -> int:
    try:
        args = _parser().parse_args(argv)
        if not (0 < args.timeout <= 10):
            raise ValueError("timeout out of bounds")
        if stat.S_IMODE(args.device_id_file.stat().st_mode) & 0o077:
            raise ValueError("target file permissions are not private")
        target_id = args.device_id_file.read_text(encoding="utf-8").strip()
        if not target_id or "\n" in target_id:
            raise ValueError("target file invalid")
        target_id, address = _resolve_record(args.snapshot, target_id, 3.5)
        if args.keychain_service:
            key = _keychain_key(args.keychain_service)
        else:
            key = (key_provider or _hidden_key)(args)
        response = (backend or TinyTuyaBackend()).status(
            target_id, address, key, 3.5, args.timeout)
        dps = _typed_dps(response)
        private_dir = output_dir or Path(__file__).resolve().parents[2] / "private" / "tinytuya"
        _save(private_dir, dps)
        emit(f"Read-only capture saved ({len(dps)} data points).")
        return 0
    except SystemExit as exc:
        return int(exc.code or 0)
    except Exception:
        emit("Capture failed; no sample was saved.")
        return 1


if __name__ == "__main__":
    raise SystemExit(run())
