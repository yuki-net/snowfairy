"""検証スイート選択（crate メタデータ由来）と差分取得の検査。"""

import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools.ci.paths import (
    ALL_JOBS,
    OVERRIDE_RULES,
    RUST_SUITES,
    changed_paths,
    jobs_for_paths,
    suites_for_path,
    worktree_paths,
)
from tools.ci.routes import ORDER
from tools.ci.verification import SCOPE_PACKAGES
from tools.ci.workspace import WORKSPACE


class TestPathRouting(unittest.TestCase):
    """crate の依存関係と実行スコープから、影響する検証スイートを導く。"""

    def test_ui_crate_change_runs_only_ui_surfaces(self):
        for crate in ("sf-ui-kit", "sf-app-shell", "sf-editor", "sf-files"):
            self.assertEqual(
                jobs_for_paths([f"crates/{crate}/src/lib.rs"]),
                {"desktop", "web"},
                crate,
            )

    def test_ui_crate_change_does_not_select_rust_core(self):
        self.assertNotIn("rust_core", jobs_for_paths(["crates/sf-ui-kit/src/lib.rs"]))

    def test_shared_client_crate_reaches_the_surfaces_that_compile_it(self):
        self.assertEqual(
            jobs_for_paths(["crates/sf-app-core/src/state/mod.rs"]),
            {"rust_core", "desktop", "web"},
        )

    def test_contract_change_reaches_every_compiling_surface(self):
        self.assertEqual(
            jobs_for_paths(["crates/sf-protocol/src/lib.rs"]),
            {"rust_core", "host", "desktop", "web", "extensions"},
        )

    def test_terminal_change_reaches_host_desktop_and_web(self):
        for path in ("crates/sf-terminal/src/lib.rs", "crates/sf-terminal/Cargo.toml"):
            self.assertEqual(
                jobs_for_paths([path]), {"host", "desktop", "web"}, path
            )

    def test_host_public_boundary_runs_desktop(self):
        for path in (
            "crates/sf-host/src/lib.rs",
            "crates/sf-host/src/adapter/client/mod.rs",
            "crates/sf-host/src/adapter/profile/mod.rs",
        ):
            self.assertEqual(jobs_for_paths([path]), {"host", "desktop"}, path)

    def test_host_generic_paths_run_host(self):
        self.assertEqual(jobs_for_paths(["crates/sf-host/src/terminal.rs"]), {"host"})

    def test_host_domain_path_runs_rust_surfaces(self):
        self.assertEqual(
            jobs_for_paths(["crates/sf-host-runtime/src/model/document.rs"]),
            {"rust_core", "host", "desktop", "extensions", "web"},
        )

    def test_app_identity_inputs_add_the_identity_check(self):
        cases = {
            "crates/sf-app-desktop/Dioxus.toml": {"desktop", "rust_core"},
            "crates/sf-app-desktop/Cargo.toml": {"desktop", "rust_core"},
            "crates/sf-host/Cargo.toml": {"host", "desktop", "rust_core"},
            "web/index.html": {"web", "rust_core"},
            "web/src/main.ts": {"web", "rust_core"},
            "crates/sf-app-web-wasm/src/adapter/prototype/mod.rs": {"web", "desktop", "rust_core"},
        }
        for path, expected in cases.items():
            self.assertEqual(jobs_for_paths([path]), expected, path)

    def test_readme_only_changes_run_repository(self):
        for path in (
            "crates/sf-app-workbench/README.md",
            "crates/sf-host/README.md",
            "crates/sf-protocol/README.md",
            "crates/sf-extension-api/README.md",
        ):
            self.assertEqual(jobs_for_paths([path]), {"repository"}, path)

    def test_web_wasm_crate_generic_path_runs_desktop_and_web(self):
        self.assertEqual(
            jobs_for_paths(["crates/sf-app-web-wasm/src/wiring/entry.rs"]),
            {"desktop", "web"},
        )

    def test_environment_worktree_test_runs_only_desktop(self):
        self.assertEqual(
            jobs_for_paths(["crates/sf-app-desktop/tests/environment_worktrees.rs"]),
            {"desktop"},
        )

    def test_fixtures_run_repository_and_extensions(self):
        self.assertEqual(
            jobs_for_paths(["tests/fixtures/native-extension/src/lib.rs"]),
            {"repository", "extensions"},
        )

    def test_extension_packaging_scripts_run_extension_surfaces(self):
        self.assertEqual(
            jobs_for_paths(["tools/extensions/package.py"]),
            {"repository", "rust_core", "host", "extensions"},
        )

    def test_bundled_declaration_paths_run_all_extension_surfaces(self):
        self.assertEqual(
            jobs_for_paths(["crates/sf-host/bundled/terminal/contributions.json"]),
            {"repository", "rust_core", "host", "desktop", "web", "extensions"},
        )

    def test_ci_definitions_run_every_route(self):
        for path in ("tools/ci/run.py", "tools/ci/routes/host.py", ".github/workflows/ci.yml"):
            self.assertEqual(jobs_for_paths([path]), ALL_JOBS, path)

    def test_tools_and_docs_run_repository(self):
        self.assertEqual(jobs_for_paths(["tools/release/cli.py"]), {"repository"})
        self.assertEqual(jobs_for_paths(["docs/specs/architecture.md"]), {"repository"})
        self.assertEqual(jobs_for_paths([".agents/skills/run-ci/SKILL.md"]), {"repository"})

    def test_release_registry_runs_desktop_because_the_launcher_embeds_it(self):
        self.assertEqual(
            jobs_for_paths(["tools/release/trusted-keys.json"]),
            {"repository", "desktop"},
        )

    def test_cargo_config_runs_all_rust_surfaces(self):
        for path in ("Cargo.toml", "Cargo.lock"):
            self.assertEqual(jobs_for_paths([path]), RUST_SUITES | {"repository"}, path)
        self.assertEqual(
            jobs_for_paths([".cargo/config.toml"]),
            RUST_SUITES | {"repository", "dev_commands"},
        )

    def test_gpui_patch_runs_desktop(self):
        self.assertEqual(
            jobs_for_paths(["tools/patches/gpui-0.2.2-windows.patch"]), {"desktop"}
        )

    def test_locales_run_rust_core_and_desktop(self):
        self.assertEqual(
            jobs_for_paths(["assets/locales/ja-JP/messages/common.json"]),
            {"repository", "rust_core", "desktop"},
        )

    def test_windows_dev_commands_are_selected(self):
        for path in (
            "tools/stop_dev_host.ps1",
            "tools/test_dev_commands.py",
            "tools/test_dev_session.py",
            "tools/dev-session/src/main.rs",
            ".run/Run Desktop.run.xml",
            ".cargo/config.toml",
        ):
            self.assertIn("dev_commands", jobs_for_paths([path]), path)
        self.assertNotIn("dev_commands", jobs_for_paths(["tools/other.py"]))

    def test_unknown_path_runs_all(self):
        self.assertEqual(jobs_for_paths(["unknown-file.txt"]), ALL_JOBS)
        self.assertEqual(jobs_for_paths(["Cargo.toml.extra"]), ALL_JOBS)

    def test_empty_paths_runs_nothing(self):
        self.assertEqual(jobs_for_paths([]), set())

    def test_multiple_paths_combine(self):
        jobs = jobs_for_paths([
            "crates/sf-app-desktop/src/main.rs",
            "crates/sf-host/src/main.rs",
        ])
        self.assertEqual(jobs, {"desktop", "host"})

    def test_every_crate_is_covered_by_a_scope(self):
        covered = {name for packages in SCOPE_PACKAGES.values() for name in packages}
        self.assertEqual(covered, set(WORKSPACE))

    def test_every_crate_source_selects_at_least_one_route(self):
        for name in WORKSPACE:
            suites = suites_for_path(f"crates/{name}/src/lib.rs")
            self.assertTrue(suites, name)
            self.assertTrue(suites <= set(ORDER), name)

    def test_override_rules_are_exhaustive_and_unique(self):
        seen = set()
        for patterns, routes in OVERRIDE_RULES:
            self.assertTrue(routes, patterns)
            self.assertTrue(routes <= set(ORDER), patterns)
            for pattern in patterns:
                self.assertNotIn(pattern, seen, f"重複するpattern: {pattern}")
                seen.add(pattern)

    def test_scope_dependency_validation_runs(self):
        from tools.ci.verification import validate_scopes

        validate_scopes()


class TestGitDiff(unittest.TestCase):
    def test_diff_uses_given_parent_for_stacked_pr_and_push(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)

            def git(*args):
                return subprocess.check_output(
                    ["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                     "-c", "core.hooksPath=", *args], cwd=root
                ).decode().strip()

            git("init")
            (root / "parent.txt").write_text("a")
            git("add", ".")
            git("commit", "-m", "base")
            base = git("rev-parse", "HEAD")
            (root / "parent.txt").write_text("b")
            git("commit", "-am", "parent")
            parent = git("rev-parse", "HEAD")
            (root / "child.txt").write_text("c")
            git("add", ".")
            git("commit", "-m", "child")
            child = git("rev-parse", "HEAD")
            with patch("tools.ci.paths.ROOT", root):
                self.assertEqual(changed_paths(parent), ["child.txt"])
                self.assertEqual(set(changed_paths(base)), {"parent.txt", "child.txt"})
                git("mv", "child.txt", "renamed.txt")
                git("commit", "-m", "rename")
                self.assertEqual(set(changed_paths(child)), {"child.txt", "renamed.txt"})

    def test_diff_ignores_commits_that_only_the_base_has(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)

            def git(*args):
                return subprocess.check_output(
                    ["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                     "-c", "core.hooksPath=", *args],
                    cwd=root,
                ).decode().strip()

            git("init")
            (root / "shared.txt").write_text("a")
            git("add", ".")
            git("commit", "-m", "base")
            base = git("rev-parse", "HEAD")
            (root / "base-only.txt").write_text("x")
            git("add", ".")
            git("commit", "-m", "base only")
            moved_base = git("rev-parse", "HEAD")
            git("checkout", "-b", "feature", base)
            (root / "feature-only.txt").write_text("y")
            git("add", ".")
            git("commit", "-m", "feature")
            with patch("tools.ci.paths.ROOT", root):
                self.assertEqual(
                    changed_paths(moved_base, include_worktree=False), ["feature-only.txt"]
                )

    def test_changed_paths_includes_uncommitted_and_untracked(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)

            def git(*args):
                return subprocess.check_output(
                    ["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                     "-c", "core.hooksPath=", *args],
                    cwd=root,
                ).decode().strip()

            git("init")
            (root / "tracked.txt").write_text("a")
            git("add", ".")
            git("commit", "-m", "base")
            (root / "tracked.txt").write_text("b")
            (root / "untracked.txt").write_text("new")
            with patch("tools.ci.paths.ROOT", root):
                self.assertEqual(worktree_paths(), ["tracked.txt", "untracked.txt"])
                self.assertEqual(changed_paths("HEAD", include_worktree=False), [])
                self.assertEqual(changed_paths("HEAD"), ["tracked.txt", "untracked.txt"])


if __name__ == "__main__":
    unittest.main()
