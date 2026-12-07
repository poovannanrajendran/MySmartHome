"""Stage explicitly reviewed offline samples for the collect command.

This module does not interpret DPS values or access devices or databases.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import sys
import uuid
from datetime import datetime, timezone
from pathlib import Path
from typing import TextIO

_TIMESTAMP = re.compile(r'[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,6})?Z\Z')
_SAMPLE = re.compile(r'sample-[A-Za-z0-9_-]+\.json\Z')
_POWER = re.compile(r'[0-9]+\Z')
_COUNTER = re.compile(r'[0-9]+\Z')


def _timestamp(path: Path) -> str:
    with path.open(encoding='utf-8') as stream:
        data = json.load(stream)
    if not isinstance(data, dict) or not isinstance(data.get('timestamp_utc'), str):
        raise ValueError('invalid sample metadata')
    value = data['timestamp_utc']
    if not _TIMESTAMP.fullmatch(value):
        raise ValueError('invalid sample timestamp')
    parsed = datetime.fromisoformat(value[:-1] + '+00:00').astimezone(timezone.utc)
    return parsed.isoformat(timespec='microseconds').replace('+00:00', 'Z')


def _stage(samples: Path, review: Path, device: str) -> str:
    if not re.fullmatch(r'[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}', device):
        raise ValueError('invalid device UUID')
    device = str(uuid.UUID(device))
    root = samples.resolve(strict=True)
    if not root.is_dir():
        raise ValueError('invalid sample directory')
    observations: dict[str, tuple[str, ...]] = {}
    with review.open(encoding='utf-8', newline='') as stream:
        reader = csv.DictReader(stream, strict=True)
        legacy_header = ['sample', 'state', 'power_w']
        counter_header = legacy_header + ['counter_mwh', 'reset_verified']
        if reader.fieldnames not in (legacy_header, counter_header):
            raise ValueError('invalid review header')
        has_counter = reader.fieldnames == counter_header
        for row in reader:
            if None in row or any(value is None for value in row.values()):
                raise ValueError('invalid review row')
            name, state, power = row['sample'], row['state'], row['power_w']
            if not _SAMPLE.fullmatch(name) or state not in ('waiting', 'charging', 'offline', 'completed'):
                raise ValueError('invalid review row')
            if power:
                if not _POWER.fullmatch(power) or int(power) > 2_147_483_647 or state == 'offline':
                    raise ValueError('invalid power')
                power = str(int(power))
            else:
                power = 'missing'
            if state == 'completed' and power != '0':
                raise ValueError('completed requires zero power')
            counter_fields: tuple[str, ...] = ()
            if has_counter:
                counter, reset = row['counter_mwh'], row['reset_verified']
                if reset not in ('true', 'false'):
                    raise ValueError('invalid reset verification')
                if counter:
                    if not _COUNTER.fullmatch(counter) or int(counter) > 9_223_372_036_854_775_807:
                        raise ValueError('invalid counter')
                    counter = str(int(counter))
                else:
                    counter = 'missing'
                if reset == 'true' and counter == 'missing':
                    raise ValueError('verified reset requires a counter')
                counter_fields = (counter, reset)
            path = (root / name).resolve(strict=True)
            if path.parent != root or not path.is_file():
                raise ValueError('sample path escapes directory')
            timestamp = _timestamp(path)
            value = (state, power) + counter_fields
            if timestamp in observations and observations[timestamp] != value:
                raise ValueError('conflicting timestamp')
            observations[timestamp] = value
    if not observations:
        raise ValueError('no reviewed observations')
    lines = []
    for timestamp, value in sorted(observations.items()):
        digest = hashlib.sha256(f'{device}\0tuya_local\0{timestamp}'.encode()).hexdigest()
        lines.append('\t'.join((device, 'tuya_local', 'reviewed-' + digest, timestamp) + value))
    return '\n'.join(lines) + '\n'


def run(argv: list[str] | None = None, *, stdout: TextIO | None = None,
        stderr: TextIO | None = None) -> int:
    parser = argparse.ArgumentParser(description='Stage reviewed samples offline for collect')
    parser.add_argument('--samples-dir', required=True, type=Path)
    parser.add_argument('--reviewed-csv', required=True, type=Path)
    parser.add_argument('--device-id', required=True)
    args = parser.parse_args(argv)
    try:
        output = _stage(args.samples_dir, args.reviewed_csv, args.device_id)
    except (ValueError, OSError, json.JSONDecodeError, csv.Error, OverflowError):
        print('Staging failed: invalid input or inaccessible file; no records emitted.', file=stderr or sys.stderr)
        return 1
    (stdout or sys.stdout).write(output)
    return 0


if __name__ == '__main__':
    raise SystemExit(run())
