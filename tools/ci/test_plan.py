"""plan / verification / profiles の整合を検査する。

検証スイートは「何を保証するか」、実行プロファイルは「どう実行するか」。
workflow は matrix を展開して run.py に委譲するだけであることを保証する。
"""

import json
import re
import sys
import unittest
from dataclasses import replace
from pathlib import Path
from unittest.mock import patch

from tools.ci import plan
from tools.ci.model import ROOT, RUNNERS, RUST_TOOLCHAIN
from tools.ci.paths import ALL_JOBS, OVERRIDE_RULES, suites_for_path
from tools.ci.profiles import PROFILES, profile_for, profile_oses, validate_profiles
from tools.ci.routes import ORDER, ROUTES, route_for
from tools.ci.verification import SCOPE_PACKAGES
from tools.ci.workspace import WORKSPACE

WORKFLOW = ROOT / ".github/workflows/ci.yml"


def entry_summary(entry):
    return (entry["job"], entry["os"], tuple(entry["checks"]))


class PlanTests(unittest.TestCase):
    def test_route_keys_follow_order(self):
        self.assertEqual(plan.route_keys(None), list(ORDER))
        keys = plan.route_keys(["crates/sf-app-desktop/src/main.rs"])
        self.assertEqual(
            keys, [key for key in ORDER if key in {"desktop", "format", "lint", "dylint"}]
        )
        self.assertEqual(keys, sorted(keys, key=ORDER.index))

    def test_ui_only_change_does_not_select_rust_core(self):
        keys = plan.route_keys(["crates/sf-ui-kit/src/lib.rs"])
        self.assertNotIn("rust_core", keys)
        self.assertIn("desktop", keys)
        self.assertIn("web", keys)

    def test_unknown_path_selects_every_route(self):
        self.assertEqual(plan.route_keys(["unknown-file.txt"]), list(ORDER))

    def test_matrix_groups_checks_by_execution_profile(self):
        entries = plan.matrix(list(ORDER))
        self.assertEqual(
            [entry_summary(entry) for entry in entries],
            [
                ("repository", "linux", ("repository",)),
                ("repository", "windows", ("repository", "dev_commands")),
                ("format", "linux", ("format",)),
                ("lint", "linux", ("lint",)),
                ("lint", "windows", ("lint",)),
                ("dylint", "windows", ("dylint",)),
                ("core", "linux", ("rust_core",)),
                ("core", "windows", ("rust_core",)),
                ("host", "windows", ("host",)),
                ("extensions", "windows", ("extensions",)),
                ("desktop", "windows", ("desktop",)),
                ("web", "linux", ("web",)),
                ("web", "windows", ("web",)),
            ],
        )

    def test_matrix_entries_only_reference_known_checks_and_profiles(self):
        entries = plan.matrix(list(ORDER))
        for entry in entries:
            profile = next(item for item in PROFILES if item.key == entry["job"])
            self.assertEqual(entry["name"], f"{profile.name} / { {'linux': 'Linux', 'windows': 'Windows'}[entry['os']] }")
            self.assertEqual(entry["timeout"], profile.timeout_minutes)
            self.assertEqual(entry["runner"], RUNNERS[entry["os"]])
            self.assertIs(entry["cache"], profile.cache)
            self.assertEqual(entry["cache_key"], profile.cache_key)
            self.assertIs(entry["cache_save"], entry["os"] in profile.cache_save_os)
            self.assertIs(entry["cache_workspace_crates"], profile.cache_workspace_crates)
            for check in entry["checks"]:
                self.assertEqual(profile_for(check).key, profile.key)
                self.assertIn(entry["os"], route_for(check).runs_on)
            self.assertNotIn("runs_on", entry)
            self.assertNotIn("cache_paths", entry)
            self.assertNotIn("workdir", entry)
            self.assertNotIn("requires", entry)
            json.dumps(entry)

    def test_matrix_expands_every_os_a_profile_supports(self):
        for entry in plan.matrix(list(ORDER)):
            profile = next(item for item in PROFILES if item.key == entry["job"])
            self.assertIn(entry["os"], profile_oses(profile))

    def test_matrix_can_be_filtered_by_os(self):
        entries = plan.matrix(list(ORDER), only_os="linux")
        self.assertTrue(entries)
        self.assertEqual({entry["os"] for entry in entries}, {"linux"})
        self.assertEqual(
            {entry["job"] for entry in entries},
            {"repository", "format", "lint", "core", "web"},
        )
        windows = plan.matrix(list(ORDER), only_os="windows")
        self.assertEqual({entry["os"] for entry in windows}, {"windows"})
        self.assertEqual(
            {entry["job"] for entry in windows},
            {"repository", "lint", "dylint", "core", "host", "extensions", "desktop", "web"},
        )
        self.assertEqual(plan.matrix([], only_os="linux"), [])

    def test_prefer_os_keeps_one_job_per_profile_except_always_all_os(self):
        entries = plan.matrix(list(ORDER), prefer_os="windows")
        by_job = {}
        for entry in entries:
            by_job.setdefault(entry["job"], []).append(entry["os"])
        self.assertEqual(by_job["repository"], ["windows"])
        self.assertEqual(by_job["format"], ["linux"])
        self.assertEqual(by_job["lint"], ["windows"])
        self.assertEqual(by_job["dylint"], ["windows"])
        self.assertEqual(by_job["core"], ["windows"])
        self.assertEqual(by_job["host"], ["windows"])
        self.assertEqual(by_job["extensions"], ["windows"])
        self.assertEqual(by_job["desktop"], ["windows"])
        self.assertEqual(by_job["web"], ["windows"])

    def test_develop_plan_prefers_windows_but_keeps_linux_only_routes(self):
        entries = plan.matrix(list(ORDER), prefer_os="windows")
        repository = next(entry for entry in entries if entry["job"] == "repository")
        self.assertEqual(repository["checks"], ["repository", "dev_commands"])
        self.assertEqual(
            next(entry for entry in entries if entry["job"] == "core")["checks"],
            ["rust_core"],
        )
        for key in ("host", "extensions", "desktop"):
            self.assertEqual(
                next(entry for entry in entries if entry["job"] == key)["checks"],
                [key],
            )

    def test_full_plan_keeps_every_os(self):
        entries = plan.matrix(list(ORDER))
        for key in ("repository", "lint", "core", "web"):
            self.assertEqual(
                sorted(entry["os"] for entry in entries if entry["job"] == key),
                ["linux", "windows"],
                key,
            )

    def test_job_name_appends_the_runner_os(self):
        host = plan.matrix(["host"])[0]
        self.assertEqual(host["name"], "Host / Windows")
        self.assertEqual(host["checks"], ["host"])
        repository = plan.matrix(["repository"])[0]
        self.assertEqual(repository["name"], "Repository / Linux")

    def test_routes_declare_only_known_os(self):
        from tools.ci.routes import validate

        route = route_for("web")
        validate({"ok": route})
        with self.assertRaises(ValueError) as raised:
            validate({"bad": replace(route, runs_on=("solaris",))})
        self.assertIn("solaris", str(raised.exception))
        with self.assertRaises(ValueError):
            validate({"empty": replace(route, runs_on=())})

    def test_profile_validation_rejects_two_writers_of_one_cache_key(self):
        core = next(profile for profile in PROFILES if profile.key == "core")
        copy = replace(core, key="copy", checks=("host",), timeout_minutes=10)
        profiles = tuple(
            profile for profile in PROFILES if profile.key != "host"
        ) + (copy,)
        with self.assertRaises(ValueError) as raised:
            validate_profiles(profiles)
        self.assertIn("core", str(raised.exception))

    def test_profile_validation_rejects_a_cache_key_without_saver(self):
        with self.assertRaises(ValueError) as raised:
            validate_profiles((
                *[replace(p, cache=False, cache_save_os=()) if p.key == "core" else p for p in PROFILES],
            ))
        self.assertIn("-core", str(raised.exception))

    def test_verification_scopes_cover_workspace_crates(self):
        covered = {name for packages in SCOPE_PACKAGES.values() for name in packages}
        self.assertEqual(covered, set(WORKSPACE))

    def test_matrix_carries_working_directory_indirectly(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertNotIn("matrix.route.workdir", workflow)
        self.assertNotIn("matrix.route.requires", workflow)

    def test_matrix_entries_avoid_shell_injection(self):
        for entry in plan.matrix(list(ORDER)):
            self.assertNotIn("shell", entry)

    def test_matrix_carries_the_profile_toolchain(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("toolchain: ${{ matrix.route.toolchain }}", workflow)
        for entry in plan.matrix(list(ORDER)):
            self.assertEqual(entry["toolchain"], route_for(entry["checks"][0]).toolchain)
        self.assertEqual(route_for("lint").toolchain, RUST_TOOLCHAIN)
        self.assertNotEqual(route_for("dylint").toolchain, RUST_TOOLCHAIN)

    def test_workflow_installs_dylint_from_the_matrix_version(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("if: matrix.route.dylint", workflow)
        self.assertIn("cargo-dylint@${{ matrix.route.dylint }}", workflow)

    def test_lint_collects_clippy_diagnostics_instead_of_failing_early(self):
        steps = [step for step in route_for("lint").steps if "clippy" in step.command]
        self.assertTrue(steps, "lint route に clippy の step が無い")
        for step in steps:
            self.assertTrue(step.json_diagnostics, step.name)
            self.assertIn("--message-format=json", step.command)
            self.assertIn("--keep-going", step.command)
            self.assertNotIn("-D", step.command)
        self.assertTrue(route_for("lint").continue_on_failure)

    def test_lint_runs_sf_lint_cli(self):
        first = route_for("lint").steps[0]
        self.assertEqual(first.name, "Run sf-lint-cli")
        self.assertEqual(list(first.command), [sys.executable, "-m", "tools.ci.sf_lints"])

    def test_matrix_is_json_serializable_with_empty_selection(self):
        self.assertEqual(plan.matrix([]), [])

    def test_workflow_defines_only_plan_ci_policy_gate(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        jobs = re.findall(r"(?m)^  ([a-z_]+):\s*$", workflow.split("\njobs:\n", 1)[1])
        self.assertEqual(jobs, ["plan", "ci", "policy", "gate"])

    def test_policy_runs_only_on_pull_requests(self):
        """保護パスは PR のときだけ通知する。マージには CI の Gate が必須。"""
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("if: github.event_name == 'pull_request'", workflow)
        self.assertIn("needs: [plan, ci]", workflow)
        self.assertIn("python -m tools.ci.policy", workflow)

    def test_workflow_delegates_every_job_to_run_py(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("python -m tools.ci.run --job ${{ matrix.route.job }}", workflow)
        self.assertIn("--checks \"${{ join(matrix.route.checks, ',') }}\"", workflow)
        self.assertIn("--changed-paths-file .ci/plan/changed-paths.json", workflow)
        self.assertNotIn("CI_CHANGED_PATHS_FILE", workflow)
        for step in ("python tools/check.py", "cargo test", "npm run build"):
            self.assertNotIn(step, workflow)

    def test_workflow_passes_the_matrix_os_to_run_py(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("--os ${{ matrix.route.os }}", workflow)

    def test_workflow_uses_the_matrix_runner_and_rust_cache(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("runs-on: ${{ matrix.route.runner }}", workflow)
        self.assertIn("Swatinem/rust-cache@v2", workflow)
        self.assertIn("shared-key: rust-${{ matrix.route.os }}${{ matrix.route.cache_key }}", workflow)
        self.assertIn("add-rust-environment-hash-key: false", workflow)
        self.assertIn("cache-workspace-crates: ${{ matrix.route.cache_workspace_crates }}", workflow)
        self.assertIn("save-if: ${{ github.event_name == 'push' && matrix.route.cache_save }}", workflow)
        self.assertIn("name: Report restored cache", workflow)
        self.assertIn("shell: bash", workflow)
        self.assertNotIn("matrix.route.runs_on", workflow)
        self.assertNotIn("actions/cache@", workflow)

    def test_workflow_uploads_and_downloads_changed_paths(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("actions/upload-artifact@v4", workflow)
        self.assertIn("actions/download-artifact@v4", workflow)
        self.assertIn("--write-paths .ci/plan/changed-paths.json", workflow)
        self.assertIn("name: ci-paths", workflow)

    def test_workflow_has_a_manual_full_run_input(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("inputs.full", workflow)
        self.assertIn('"${{ inputs.full }}" = "true"', workflow)

    def test_workflow_scopes_main_and_develop_differently(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn('if [ "${BASE_REF}" = "main" ]', workflow)
        self.assertIn("scope=(--full)", workflow)
        self.assertIn("scope=(--prefer-os windows)", workflow)

    def test_workflow_matrix_comes_from_plan(self):
        workflow = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("matrix:\n        route: ${{ fromJSON(needs.plan.outputs.matrix) }}", workflow)

    def test_every_route_key_is_reachable_from_paths_or_auto_added(self):
        reachable = set()
        for _, routes in OVERRIDE_RULES:
            reachable.update(routes)
        for name in WORKSPACE:
            reachable.update(suites_for_path(f"crates/{name}/src/lib.rs") or ())
        reachable.update({"format", "lint", "dylint"})
        self.assertEqual(reachable, set(ROUTES))

    def test_cli_outputs_match_the_library(self):
        import io
        from contextlib import redirect_stdout

        buffer = io.StringIO()
        with patch("sys.argv", ["plan", "--selected", "--no-diff"]), redirect_stdout(buffer):
            self.assertEqual(plan.main(), 0)
        self.assertEqual(json.loads(buffer.getvalue()), list(ORDER))
        self.assertEqual(plan.matrix(["desktop"])[0]["job"], "desktop")

    def test_full_mode_selects_every_route_without_touching_git(self):
        import io
        from contextlib import redirect_stdout

        buffer = io.StringIO()
        with patch.object(plan, "changed_paths") as diff, patch.object(plan, "worktree_paths") as worktree, \
             patch("sys.argv", ["plan", "--selected", "--full"]), redirect_stdout(buffer):
            self.assertEqual(plan.main(), 0)
        diff.assert_not_called()
        worktree.assert_not_called()
        self.assertEqual(json.loads(buffer.getvalue()), list(ORDER))

    def test_worktree_mode_ignores_committed_changes(self):
        import io
        from contextlib import redirect_stdout

        buffer = io.StringIO()
        with patch.object(plan, "worktree_paths", return_value=["docs/ci.md"]), \
             patch("sys.argv", ["plan", "--selected", "--worktree"]), redirect_stdout(buffer):
            self.assertEqual(plan.main(), 0)
        self.assertEqual(json.loads(buffer.getvalue()), ["repository"])

    def test_default_mode_combines_pull_request_and_worktree(self):
        with patch.object(plan, "changed_paths", return_value=["web/package.json"]) as changed:
            scope, paths = plan.select_paths(
                type("Args", (), {"full": False, "worktree": False, "base": "origin/develop"})()
            )
        changed.assert_called_once_with("origin/develop")
        self.assertEqual(paths, ["web/package.json"])
        self.assertIn("origin/develop", scope)

    def test_unknown_base_falls_back_to_every_route(self):
        import io
        from contextlib import redirect_stdout

        buffer = io.StringIO()
        with patch.object(plan, "changed_paths", return_value=None), \
             patch("sys.argv", ["plan", "--selected"]), redirect_stdout(buffer):
            self.assertEqual(plan.main(), 0)
        self.assertEqual(json.loads(buffer.getvalue()), list(ORDER))

    def test_plan_writes_changed_paths_json(self):
        import io
        import tempfile
        from contextlib import redirect_stdout

        with tempfile.TemporaryDirectory() as directory:
            target = Path(directory) / "paths.json"
            buffer = io.StringIO()
            with patch.object(plan, "changed_paths", return_value=["web/package.json"]), \
                 patch("sys.argv", ["plan", "--selected", "--base", "origin/develop", "--write-paths", str(target)]), \
                 redirect_stdout(buffer):
                self.assertEqual(plan.main(), 0)
            self.assertEqual(json.loads(target.read_text(encoding="utf-8")), ["web/package.json"])
            with patch.object(plan, "changed_paths", return_value=None), \
                 patch("sys.argv", ["plan", "--selected", "--write-paths", str(target)]), \
                 redirect_stdout(io.StringIO()):
                self.assertEqual(plan.main(), 0)
            self.assertIsNone(json.loads(target.read_text(encoding="utf-8")))


if __name__ == "__main__":
    unittest.main()
