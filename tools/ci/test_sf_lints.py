"""sf-lint-cli の取得（tools/ci/sf_lints.py）のテスト。"""

import hashlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools.ci import sf_lints


class SfLintsTests(unittest.TestCase):
    def test_release_assets_are_pinned_by_version_and_digest(self):
        self.assertRegex(sf_lints.VERSION, r"^v\d+\.\d+\.\d+$")
        self.assertTrue(sf_lints.ASSETS)
        for _, digest in sf_lints.ASSETS.values():
            self.assertRegex(digest, r"^[0-9a-f]{64}$")

    def test_download_keeps_only_a_matching_binary(self):
        content = b"binary"
        digest = hashlib.sha256(content).hexdigest()
        with tempfile.TemporaryDirectory() as directory:
            destination = Path(directory) / "bin" / "tool"
            with patch.object(sf_lints.urllib.request, "urlopen", return_value=io.BytesIO(content)):
                with self.assertRaises(RuntimeError):
                    sf_lints.download("tool", "0" * 64, destination)
            self.assertFalse(destination.exists())
            with patch.object(sf_lints.urllib.request, "urlopen", return_value=io.BytesIO(content)):
                sf_lints.download("tool", digest, destination)
            self.assertTrue(sf_lints.matches(destination, digest))

    def test_failed_write_leaves_no_temporary_file(self):
        content = b"binary"
        digest = hashlib.sha256(content).hexdigest()
        with tempfile.TemporaryDirectory() as directory:
            destination = Path(directory) / "tool"
            with patch.object(sf_lints.urllib.request, "urlopen", return_value=io.BytesIO(content)):
                with patch.object(sf_lints.os, "chmod", side_effect=OSError("disk full")):
                    with self.assertRaises(OSError):
                        sf_lints.download("tool", digest, destination)
            self.assertEqual(list(Path(directory).iterdir()), [])

    def test_source_install_returns_the_platform_executable(self):
        for system, name in (("Windows", "sf-lint-cli.exe"), ("Darwin", "sf-lint-cli")):
            with patch.object(sf_lints.subprocess, "run"):
                with patch.object(sf_lints.platform, "system", return_value=system):
                    self.assertEqual(sf_lints.install_from_source().name, name, system)


if __name__ == "__main__":
    unittest.main()
