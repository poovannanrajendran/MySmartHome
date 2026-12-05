import json
import stat
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools.tinytuya import capture


class FakeBackend:
    def __init__(self, result=None):
        self.result = {"dps": {"1": "42", "2": True}} if result is None else result
        self.calls = []

    def status(self, device_id, address, key, version, timeout):
        self.calls.append((device_id, address, key, version, timeout))
        return self.result


class CaptureTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.snapshot = self.root / "snapshot.json"
        self.snapshot.write_text(json.dumps([{
            "id": "secret-device-id", "ip": "192.0.2.10", "ver": "3.5"
        }]))
        self.snapshot.chmod(0o600)
        self.target_file = self.root / "target-id"
        self.target_file.write_text("secret-device-id\n")
        self.target_file.chmod(0o600)
        self.output = self.root / "private"
        self.output_text = []

    def tearDown(self):
        self.temp.cleanup()

    def args(self, *extra):
        return ["--snapshot", str(self.snapshot), "--device-id-file", str(self.target_file),
                "--protocol", "3.5", *extra]

    def test_one_status_read_writes_typed_dps_private_exclusive_file(self):
        backend = FakeBackend()
        result = capture.run(self.args(), backend=backend, key_provider=lambda _: "0123456789abcdef",
                             output_dir=self.output)
        self.assertEqual(result, 0)
        self.assertEqual(len(backend.calls), 1)
        self.assertEqual(backend.calls[0], (
            "secret-device-id", "192.0.2.10", "0123456789abcdef", 3.5, 5.0
        ))
        files = list(self.output.glob("*.json"))
        self.assertEqual(len(files), 1)
        self.assertEqual(stat.S_IMODE(files[0].stat().st_mode), 0o600)
        data = json.loads(files[0].read_text())
        self.assertEqual(data["dps"], {"1": "42", "2": True})
        self.assertTrue(data["timestamp_utc"].endswith("Z"))
        self.assertNotIn("secret-device-id", files[0].read_text())
        self.assertNotIn("0123456789abcdef", files[0].read_text())

    def test_output_is_sanitized(self):
        backend = FakeBackend()
        output = capture.run(self.args(), backend=backend,
                             key_provider=lambda _: "0123456789abcdef", emit=lambda s: self.output_text.append(s),
                             output_dir=self.output)
        self.assertEqual(output, 0)
        combined = " ".join(self.output_text)
        self.assertNotIn("secret-device-id", combined)
        self.assertNotIn("0123456789abcdef", combined)
        self.assertNotIn("192.0.2.10", combined)
        self.assertNotIn("42", combined)

    def test_wrong_target_and_wrong_protocol_fail_before_backend(self):
        backend = FakeBackend()
        other_target = self.root / "other-id"
        other_target.write_text("other")
        other_target.chmod(0o600)
        self.assertNotEqual(capture.run(["--snapshot", str(self.snapshot), "--device-id-file",
                                         str(other_target), "--protocol", "3.5"], backend=backend,
                                        key_provider=lambda _: "0123456789abcdef", emit=lambda _: None,
                                        output_dir=self.output), 0)
        self.assertEqual(backend.calls, [])
        self.assertNotEqual(capture.run(["--snapshot", str(self.snapshot), "--device-id-file",
                                         str(self.target_file), "--protocol", "3.4"],
                                        backend=backend, key_provider=lambda _: "0123456789abcdef",
                                        emit=lambda _: None, output_dir=self.output), 0)
        self.assertEqual(backend.calls, [])

    def test_non_private_snapshot_rejected(self):
        self.snapshot.chmod(0o644)
        backend = FakeBackend()
        self.assertNotEqual(capture.run(self.args(), backend=backend,
                                        key_provider=lambda _: "0123456789abcdef", emit=lambda _: None,
                                        output_dir=self.output), 0)
        self.assertEqual(backend.calls, [])

    def test_non_scalar_dps_rejected(self):
        backend = FakeBackend({"dps": {"1": {"nested": "value"}}})
        self.assertNotEqual(capture.run(self.args(), backend=backend,
                                        key_provider=lambda _: "0123456789abcdef", emit=lambda _: None,
                                        output_dir=self.output), 0)
        self.assertEqual(list(self.output.glob("*.json")), [])

    def test_key_provider_failure_is_closed_and_never_calls_backend(self):
        backend = FakeBackend()
        self.assertNotEqual(capture.run(self.args(), backend=backend,
                                        key_provider=lambda _: (_ for _ in ()).throw(RuntimeError()),
                                        emit=lambda _: None, output_dir=self.output), 0)
        self.assertEqual(backend.calls, [])

    def test_tinytuya_adapter_uses_status_once_and_closes_device(self):
        calls = []

        class FakeDevice:
            def __init__(self, *args, **kwargs):
                calls.append(("init", args, kwargs))

            def set_socketTimeout(self, timeout):
                calls.append(("timeout", timeout))

            def status(self):
                calls.append(("status",))
                return {"dps": {"1": 0}}

            def close(self):
                calls.append(("close",))

        with patch.dict("sys.modules", {"tinytuya": type("FakeTinyTuya", (), {"Device": FakeDevice})}):
            value = capture.TinyTuyaBackend().status("id", "192.0.2.1", "0123456789abcdef", 3.5, 2)
        self.assertEqual(value, {"dps": {"1": 0}})
        self.assertEqual([call[0] for call in calls], ["init", "timeout", "status", "close"])

    def test_non_decimal_and_non_finite_dps_are_rejected(self):
        for dps in ({"x": 1}, {"1": float("inf")}):
            with self.subTest(dps=dps), self.assertRaises(ValueError):
                capture._typed_dps({"dps": dps})


if __name__ == "__main__":
    unittest.main()
