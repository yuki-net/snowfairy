"""sf-lint-cli の取得（tools/ci/sf_lints.py）のテスト。"""

import hashlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools.ci import sf_lints


class Response(io.BytesIO):
    """`urlopen` の戻り値。解決後の URL を返す `geturl` だけを足す。"""

    def __init__(self, body, url):
        super().__init__(body)
        self._url = url

    def geturl(self):
        return self._url


SUMS = (
    "aaaa  sf-lint-cli-x86_64-unknown-linux-gnu\n"
    "bbbb  *sf-lint-cli-x86_64-pc-windows-msvc.exe\n"
    "cccc  unrelated\n"
)
TAG_PAGE = "https://github.com/yuki-net/sf-lints/releases/tag/v9.9.9"
RESOLVED = "https://github.com/yuki-net/sf-lints/releases/download/v9.9.9/SHA256SUMS"


class SfLintsTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.cache = Path(self.directory.name)
        patcher = patch.object(sf_lints, "CACHE", self.cache)
        patcher.start()
        self.addCleanup(patcher.stop)
        self.addCleanup(self.directory.cleanup)
        self.cached = patch.object(sf_lints, "CACHED_RELEASE", self.cache / "release")
        cached = self.cached.start()
        self.addCleanup(self.cached.stop)
        self.release_file = cached

    def responses(self, *extra):
        return [Response(b"", TAG_PAGE), Response(SUMS.encode(), RESOLVED), *extra]

    def test_latest_release_resolves_the_tag_and_digests(self):
        with patch.object(sf_lints.urllib.request, "urlopen", side_effect=self.responses()):
            release = sf_lints.fetch_release()
        self.assertEqual(release.tag, "v9.9.9")
        self.assertEqual(release.digests["sf-lint-cli-x86_64-unknown-linux-gnu"], "aaaa")
        # `sha256sum -b` の `*` は asset 名に含めない。
        self.assertEqual(release.digests["sf-lint-cli-x86_64-pc-windows-msvc.exe"], "bbbb")
        # 取得した内容は次回のオフライン用に残す。
        self.assertTrue(self.release_file.is_file())

    def test_tag_comes_from_the_latest_redirect(self):
        with patch.object(sf_lints.urllib.request, "urlopen", side_effect=self.responses()):
            release = sf_lints.fetch_release()
        self.assertNotIn("latest", release.tag)
        self.assertRegex(release.tag, r"^v\d+\.\d+\.\d+$")

    def test_cached_release_is_used_when_the_fetch_fails(self):
        with patch.object(sf_lints.urllib.request, "urlopen", side_effect=self.responses()):
            sf_lints.fetch_release()
        with patch.object(sf_lints.urllib.request, "urlopen", side_effect=OSError("offline")):
            release = sf_lints.fetch_release()
        self.assertEqual(release.tag, "v9.9.9")
        self.assertEqual(release.digests["sf-lint-cli-x86_64-unknown-linux-gnu"], "aaaa")

    def test_latest_tag_is_read_from_the_redirect_of_the_release_page(self):
        request = patch.object(sf_lints.urllib.request, "urlopen",
                               return_value=Response(b"", TAG_PAGE))
        with patch.object(sf_lints.urllib.request, "Request") as build, request:
            self.assertEqual(sf_lints.latest_tag(), "v9.9.9")
        self.assertEqual(build.call_args.args[0], f"{sf_lints.REPOSITORY}/releases/latest")

    def test_fetch_failure_without_a_cache_is_raised(self):
        with patch.object(sf_lints.urllib.request, "urlopen", side_effect=OSError("offline")):
            with self.assertRaises(OSError):
                sf_lints.fetch_release()

    def test_download_keeps_only_a_matching_binary(self):
        content = b"binary"
        digest = hashlib.sha256(content).hexdigest()
        destination = self.cache / "bin" / "tool"
        with patch.object(sf_lints.urllib.request, "urlopen", return_value=Response(content, RESOLVED)):
            with self.assertRaises(RuntimeError):
                sf_lints.download("v9.9.9", "tool", "0" * 64, destination)
        self.assertFalse(destination.exists())
        with patch.object(sf_lints.urllib.request, "urlopen", return_value=Response(content, RESOLVED)):
            sf_lints.download("v9.9.9", "tool", digest, destination)
        self.assertTrue(sf_lints.matches(destination, digest))

    def test_failed_write_leaves_no_temporary_file(self):
        content = b"binary"
        digest = hashlib.sha256(content).hexdigest()
        destination = self.cache / "tool"
        with patch.object(sf_lints.urllib.request, "urlopen", return_value=Response(content, RESOLVED)):
            with patch.object(sf_lints.os, "chmod", side_effect=OSError("disk full")):
                with self.assertRaises(OSError):
                    sf_lints.download("v9.9.9", "tool", digest, destination)
        self.assertEqual(sorted(path.name for path in self.cache.iterdir()), [])

    def test_binary_downloads_the_asset_of_the_latest_release(self):
        content = b"binary"
        digest = hashlib.sha256(content).hexdigest()
        sums = f"{digest}  sf-lint-cli-x86_64-pc-windows-msvc.exe\n"
        with patch.object(sf_lints.platform, "system", return_value="Windows"):
            with patch.object(sf_lints.platform, "machine", return_value="AMD64"):
                with patch.object(sf_lints.urllib.request, "urlopen", side_effect=[
                    Response(b"", TAG_PAGE),
                    Response(sums.encode(), RESOLVED),
                    Response(content, RESOLVED),
                ]):
                    path = sf_lints.binary()
        self.assertTrue(sf_lints.matches(path, digest))
        self.assertEqual(path.name, "sf-lint-cli-x86_64-pc-windows-msvc.exe")

    def test_source_install_uses_the_resolved_tag(self):
        for system, name in (("Windows", "sf-lint-cli.exe"), ("Darwin", "sf-lint-cli")):
            with patch.object(sf_lints.subprocess, "run") as run:
                with patch.object(sf_lints.platform, "system", return_value=system):
                    path = sf_lints.install_from_source("v9.9.9")
            command = run.call_args.args[0]
            self.assertEqual(command[command.index("--tag") + 1], "v9.9.9")
            self.assertIn("--force", command)
            self.assertEqual(path.name, name, system)


if __name__ == "__main__":
    unittest.main()
