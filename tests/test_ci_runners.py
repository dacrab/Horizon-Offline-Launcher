"""Which jobs may run on our own runners (docs/ci-runners.md).

- horizon-light (playhorizon's and other small runners, which refuse a fork's pull request): main's own scripts only.
- horizon-checks (isolated runners; an approved fork's pull request ending in 0 runs there too): no secret and
  no token that writes.
- Neither takes a job that holds a secret or whose token can push, publish or start workflows: playhorizon is a
  partner's server, and a checks runner keeps what a fork's job left behind.
"""
import hashlib
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github/workflows"
LIGHT = ("horizon-light", "playhorizon-light", "playhorizon-ci")
CHECKS = ("horizon-checks",)
FORK_GUARD = "github.event.pull_request.head.repo.full_name == github.repository"
# verify-scope decides on a small runner which of the launcher and Rust parts start; it goes where they go.
VERIFY_PARTS = ("verify-scope", "verify-tree", "verify-lint", "verify-server", "verify-launcher", "verify-test",
                "verify-mod-api")
WINDOWS_WASM_JOB = "verify-windows-wasm-cache"
# native-clippy runs on hosted Windows/macOS, so verify judges it alongside the pooled parts above.
VERIFY_NEEDS = (*VERIFY_PARTS, WINDOWS_WASM_JOB, "native-clippy")
# On Windows the bash on PATH is Git's; a bare "bash" there would be WSL's (tests/test_pr_ready.py).
BASH = shutil.which("bash")


def bash_at_least(major: int, minor: int) -> bool:
    """Whether the bash on PATH is this version or later. `set -u` treats an empty array as unbound before 4.4, and
    macOS ships 3.2; the plan step expands one."""
    if not BASH:
        return False
    result = subprocess.run([BASH, "-c", 'echo "${BASH_VERSINFO[0]}.${BASH_VERSINFO[1]}"'],
                            capture_output=True, text=True)
    try:
        return tuple(int(part) for part in result.stdout.strip().split(".")) >= (major, minor)
    except ValueError:
        return False


def gnu_date() -> bool:
    """Whether the spacing step's `date -u -d` reads its stamps: BSD's (macOS's) date takes no -d, and BusyBox's
    takes `@0` but not the `YYYY-MM-DDTHH:MM:SSZ` stamps the step reads. Probed in the bash the test runs it under,
    whose PATH is where the step's `date` comes from."""
    if not BASH:
        return False
    try:
        return subprocess.run([BASH, "-c", "date -u -d 2000-01-01T00:00:00Z +%s"],
                              capture_output=True).returncode == 0
    except OSError:
        return False


# verify's parts: our checks runners only with SELF_HOSTED_CI=all, Blacksmith's otherwise.
ONLY_WITH_ALL = re.compile(r"^\$\{\{ vars\.SELF_HOSTED_CI == 'all' && fromJSON\('\[\"self-hosted\", \"linux\", "
                           r"\"horizon-checks\"\]'\) \|\| 'blacksmith-\d+vcpu-ubuntu-2404' \}\}$")
TRUSTED_WRITES = re.compile(r"^\s*(contents|actions|packages|id-token|deployments|attestations): write", re.M)
# actions: write can start workflows too; cancel-on-close needs it to cancel runs and runs no checkout at all.
CANCELS_RUNS = {"cancel-on-close.yml cancel"}


def jobs(text):
    """(name, block) for each job of a workflow, by indentation (two spaces under `jobs:`)."""
    body = text.split("\njobs:\n", 1)[1]
    parts = re.split(r"^  ([A-Za-z0-9_-]+):\n", body, flags=re.M)
    return list(zip(parts[1::2], parts[2::2]))


def triggers(text):
    head = text.split("\njobs:\n", 1)[0]
    on = re.search(r"^on:\n((?:[ #].*\n|\n)*)", head, re.M)
    return set(re.findall(r"^  ([a-z_]+):", on.group(1), re.M)) if on else set()


def runs_on(block):
    """The job's runs-on value, a folded (`>-`) one included."""
    lines = block.splitlines()
    for i, line in enumerate(lines):
        if line.strip().startswith("runs-on:"):
            value = line.split("runs-on:", 1)[1].strip()
            if value in (">-", ">", "|"):
                indent = len(line) - len(line.lstrip()) + 2
                # The folded lines right under it.
                folded = []
                for l in lines[i + 1:]:
                    if not l.startswith(" " * indent):
                        break
                    folded.append(l.strip())
                value = " ".join(folded)
            return value
    return ""


def routed():
    """(where, triggers, workflow text, job block, runs-on, pools) for every job that can run on our runners."""
    for path in sorted(WORKFLOWS.glob("*.yml")):
        text = path.read_text()
        on = triggers(text)
        for name, block in jobs(text):
            value = runs_on(block)
            pools = {pool for pool, labels in (("light", LIGHT), ("checks", CHECKS))
                     if any(f'"{label}"' in value for label in labels)}
            if pools:
                yield f"{path.name} {name}", on, text, block, value, pools


@unittest.skip("fork: GitHub-hosted runners only; the upstream self-hosted pool is gone")
class OwnRunnerTests(unittest.TestCase):
    def test_every_job_on_our_runners_can_go_back_to_github(self):
        count = 0
        for where, _, _, _, value, pools in routed():
            count += 1
            if ONLY_WITH_ALL.match(value):
                continue
            self.assertIn("vars.SELF_HOSTED_CI != 'off'", value, where)
            # Both labels select a GitHub-hosted or Blacksmith Ubuntu runner when our pools are disabled.
            self.assertRegex(value, r"\|\| '(?:ubuntu-(?:latest|24\.04)|blacksmith-\d+vcpu-ubuntu-2404)' \}\}$", where)
            if "checks" in pools:
                # SELF_HOSTED_CI=light: every checks job back to GitHub, the bots stay.
                self.assertIn("vars.SELF_HOSTED_CI != 'light'", value, where)
        self.assertGreaterEqual(count, 10)

    def test_light_runners_take_main_code_only(self):
        for where, on, _, block, _, pools in routed():
            if "light" not in pools:
                continue
            if "pull_request" in on:
                job_if = next((l for l in block.splitlines() if l.strip().startswith("if:")), "")
                self.assertIn(FORK_GUARD, job_if, f"{where}: a fork's pull request")
            if "pull_request_target" in on:
                # main's code only: every checkout is main's.
                self.assertEqual(block.count("uses: actions/checkout"), block.count("ref: main"), where)

    def test_no_secret_or_writing_token_on_our_runners(self):
        for where, _, text, block, _, pools in routed():
            self.assertNotIn("secrets.", block, where)
            self.assertNotIn("environment:", block, where)
            head = text.split("\njobs:\n", 1)[0]
            for part in (block, head):
                writes = {m.group(1) for m in TRUSTED_WRITES.finditer(part)}
                if where in CANCELS_RUNS:
                    writes -= {"actions"}
                    self.assertNotIn("actions/checkout", block, where)
                self.assertEqual(writes, set(), where)
            if "checks" in pools:
                # A checks runner keeps what a fork's job left: its jobs' tokens write nothing at all.
                self.assertNotRegex(block, r":\s*write", where)
                self.assertNotRegex(head, r":\s*write", where)

    def test_verify_parts_go_to_one_pool(self):
        ci = dict(jobs((WORKFLOWS / "ci.yml").read_text()))
        # Every part goes to our checks runners or every part to Blacksmith's (only the size differs); verify itself
        # only waits for them.
        for part in VERIFY_PARTS:
            with self.subTest(part=part):
                self.assertRegex(runs_on(ci[part]), ONLY_WITH_ALL)
        self.assertIn(f"needs: [{', '.join(VERIFY_NEEDS)}]", ci["verify"])
        # Never skipped: GitHub counts a skipped required check as passed.
        self.assertIn("if: always()", ci["verify"])

    def test_forks_reach_only_the_checks_runners(self):
        # An approved fork's pull request ending in 0 runs on horizon-checks like this repository's own (GitHub's
        # 20-job pool is not the only place it may wait). Never the light runners: every light job that a pull request
        # can start carries the fork guard (test_light_runners_take_main_code_only), and ci.yml's two runs-on
        # expressions (the other workflows keep their own guards) no longer test the head repository.
        ci = dict(jobs((WORKFLOWS / "ci.yml").read_text()))
        for name in VERIFY_PARTS:
            self.assertNotIn("head.repo", runs_on(ci[name]), name)
        for where, on, _, block, _, pools in routed():
            if "light" in pools and "pull_request" in on:
                job_if = next((l for l in block.splitlines() if l.strip().startswith("if:")), "")
                self.assertIn(FORK_GUARD, job_if, where)

    def test_only_the_checks_runners_take_forks(self):
        script = (ROOT / "tools/ci/checks-runners.sh").read_text()
        self.assertIn('[ "${HORIZON_RUNNER_POOL:-}" != checks ]', script)
        self.assertIn('echo "HORIZON_RUNNER_POOL=checks"', script)
        # Only inside the branch of the runner that has the rust toolchain (the checks runner), never the light ones.
        env = script.split('echo "HORIZON_RUNNER_POOL=checks"')[0].rsplit("if [", 1)[1]
        self.assertTrue(env.startswith(' "$label" = playhorizon-ci'), env)

    def test_the_light_runners_refuse_forks_themselves(self):
        script = (ROOT / "tools/ci/checks-runners.sh").read_text()
        self.assertIn("ACTIONS_RUNNER_HOOK_JOB_STARTED=$shared/job-started.sh", script)
        self.assertIn('.pull_request.head.repo.full_name // "unknown"', script)
        self.assertIn('if [ "$head" != "${GITHUB_REPOSITORY:-}" ]', script)  # refuses unless HORIZON_RUNNER_POOL=checks


class VerifyGateTests(unittest.TestCase):
    """verify, the check main requires, when verify-scope leaves a part out (#18843): a part left out passes, and one
    that failed, was cancelled or was never decided for fails."""

    PASSED = {"SCOPE": "success", "TREE": "success", "LINT": "success", "NATIVE": "success", "SERVER": "success",
              "LAUNCHER": "success", "TEST": "success", "MODAPI": "success", "EVENT": "pull_request",
              "RUST_ANSWER": "true", "LAUNCHER_ANSWER": "true", "MODAPI_ANSWER": "true",
              "WINDOWS_WASM_CACHE": "success", "WINDOWS_WASM_CACHE_ANSWER": "true"}
    # Each part verify-scope can leave out: its result's variable, its job, the answer that decides it, that answer's
    # output, and whether the merge queue leaves the part out too.
    GATED = [("LINT", "verify-lint", "RUST_ANSWER", "rust", True),
             ("SERVER", "verify-server", "RUST_ANSWER", "rust", True),
             ("LAUNCHER", "verify-launcher", "LAUNCHER_ANSWER", "launcher", True),
             ("TEST", "verify-test", "RUST_ANSWER", "rust", False),
             ("MODAPI", "verify-mod-api", "MODAPI_ANSWER", "mod_api", False)]

    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(ROOT / "tools/ci/vendor/pyyaml-6.0.3.zip"))
        import yaml
        cls.jobs = yaml.safe_load((WORKFLOWS / "ci.yml").read_text())["jobs"]
        (cls.gate,) = [step for step in cls.jobs["verify"]["steps"] if step.get("id") == "verify-parts"]
        (cls.answers,) = [step for step in cls.jobs["verify-scope"]["steps"] if step.get("id") == "answers"]

    def bash(self, script, env):
        if not BASH:
            self.skipTest("no bash")
        # As GitHub runs a `run:` step: bash -e with pipefail.
        return subprocess.run([BASH, "--noprofile", "--norc", "-eo", "pipefail", "-c", script],
                              env={**os.environ, **env}, capture_output=True, text=True)

    def passes(self, **results):
        return self.bash(self.gate["run"], {**self.PASSED, **results}).returncode == 0

    def test_the_gate_reads_every_part_and_always_runs(self):
        self.assertEqual(self.jobs["verify"]["needs"], list(VERIFY_NEEDS))
        # Without always() a failed or skipped part would skip verify, which GitHub counts as passed.
        self.assertEqual(self.jobs["verify"]["if"], "always()")
        for name, part in [("SCOPE", "verify-scope"), ("TREE", "verify-tree"), ("LINT", "verify-lint"),
                           ("NATIVE", "native-clippy"), ("SERVER", "verify-server"),
                           ("LAUNCHER", "verify-launcher"), ("TEST", "verify-test"),
                           ("MODAPI", "verify-mod-api"), ("WINDOWS_WASM_CACHE", WINDOWS_WASM_JOB)]:
            self.assertEqual(self.gate["env"][name], "${{ needs.%s.result }}" % part)
        self.assertEqual(self.gate["env"]["EVENT"], "${{ github.event_name }}")
        self.assertEqual(self.gate["env"]["RUST_ANSWER"], "${{ needs.verify-scope.outputs.rust }}")
        self.assertEqual(self.gate["env"]["LAUNCHER_ANSWER"], "${{ needs.verify-scope.outputs.launcher }}")
        self.assertEqual(self.gate["env"]["MODAPI_ANSWER"], "${{ needs.verify-scope.outputs.mod_api }}")
        self.assertEqual(self.gate["env"]["WINDOWS_WASM_CACHE_ANSWER"],
                         "${{ needs.verify-scope.outputs.windows_wasm_cache }}")
        self.assertTrue(self.passes())

    def test_the_parts_wait_for_the_checked_answers(self):
        for _, part, _, output, queue_skips in self.GATED:
            with self.subTest(part=part):
                self.assertEqual(self.jobs[part]["needs"], "verify-scope")
                condition = "needs.verify-scope.outputs.%s != 'false'" % output
                if queue_skips:
                    condition = "github.event_name != 'merge_group' && " + condition
                self.assertEqual(self.jobs[part]["if"], condition)
                # Decided once, in verify-scope: no step of the part asks again.
                self.assertNotIn("rust_changes.py", json.dumps(self.jobs[part]))
        # Decided on every event, and published only through the step that checks them.
        self.assertNotIn("if", self.jobs["verify-scope"])
        self.assertNotIn("if", self.answers)
        self.assertEqual(self.jobs["verify-scope"]["outputs"], {
            "rust": "${{ steps.answers.outputs.rust }}", "launcher": "${{ steps.answers.outputs.launcher }}",
            "mod_api": "${{ steps.answers.outputs.mod_api }}",
            "windows_wasm_cache": "${{ steps.answers.outputs.windows_wasm_cache }}"})
        self.assertEqual(self.answers["env"], {"RUST": "${{ steps.rust.outputs.required }}",
                                               "LAUNCHER": "${{ steps.launcher.outputs.required }}",
                                               "MOD_API": "${{ steps.rust.outputs.mod_api }}",
                                               "WINDOWS_WASM_CACHE": "${{ steps.rust.outputs.windows_wasm_cache }}"})

    def test_windows_cache_tests_run_natively_only_on_selected_pull_requests(self):
        job = self.jobs[WINDOWS_WASM_JOB]
        self.assertEqual(job["needs"], "verify-scope")
        self.assertEqual(job["if"],
                         "github.event_name == 'pull_request' && needs.verify-scope.outputs.windows_wasm_cache != 'false'")
        self.assertEqual(job["runs-on"], "windows-latest")
        self.assertEqual(job["permissions"], {"contents": "read"})
        checkout, version, toolchain, test = job["steps"]
        self.assertIs(checkout["with"]["persist-credentials"], False)
        self.assertIn("tools/ci/rust-version", version["run"])
        self.assertEqual(toolchain["with"]["toolchain"], "${{ steps.rust.outputs.version }}-x86_64-pc-windows-msvc")
        self.assertEqual(test["run"], "cargo test --locked --target x86_64-pc-windows-msvc -p horizon-mod-wasm --lib module_cache")

    def test_verify_requires_the_windows_cache_result_only_on_selected_pull_requests(self):
        for event in ("push", "merge_group", "workflow_dispatch"):
            with self.subTest(event=event):
                self.assertTrue(self.passes(EVENT=event, WINDOWS_WASM_CACHE="skipped"))
        self.assertTrue(self.passes(WINDOWS_WASM_CACHE="skipped", WINDOWS_WASM_CACHE_ANSWER="false"))
        for answer in ("true", "", "FALSE"):
            with self.subTest(answer=answer):
                self.assertFalse(self.passes(WINDOWS_WASM_CACHE="skipped", WINDOWS_WASM_CACHE_ANSWER=answer))
        for result in ("failure", "cancelled"):
            with self.subTest(result=result):
                self.assertFalse(self.passes(WINDOWS_WASM_CACHE=result))

    def test_the_decision_is_the_one_the_parts_made_themselves(self):
        # The selector's default answer, which the server build, Rust tests and mod API parts each asked on a pull
        # request. It also selects the focused Windows cache tests from the same diff.
        (rust,) = [step for step in self.jobs["verify-scope"]["steps"] if step.get("id") == "rust"]
        self.assertEqual(rust["if"], "github.event_name == 'pull_request'")
        self.assertEqual(rust["run"], 'python3 tools/ci/rust_changes.py "$BASE_SHA" "$HEAD_SHA" >> "$GITHUB_OUTPUT"')
        self.assertEqual(rust["env"], {"BASE_SHA": "${{ github.event.pull_request.base.sha }}",
                                       "HEAD_SHA": "${{ github.event.pull_request.head.sha }}"})

    def answer(self, rust, launcher, mod_api, windows_wasm_cache="true"):
        """(exit code, GITHUB_OUTPUT) of verify-scope's answers step."""
        with tempfile.TemporaryDirectory() as scratch:
            output = Path(scratch) / "output"
            output.write_text("")
            result = self.bash(self.answers["run"], {"RUST": rust, "LAUNCHER": launcher, "MOD_API": mod_api,
                                                     "WINDOWS_WASM_CACHE": windows_wasm_cache,
                                                     "GITHUB_OUTPUT": str(output)})
            return result.returncode, output.read_text()

    def test_the_answers_are_exactly_true_or_false(self):
        self.assertEqual(self.answer("true", "false", "false", "false"),
                         (0, "rust=true\nlauncher=false\nmod_api=false\nwindows_wasm_cache=false\n"))
        self.assertEqual(self.answer("false", "true", "true", "true"),
                         (0, "rust=false\nlauncher=true\nmod_api=true\nwindows_wasm_cache=true\n"))
        # A step that didn't run (a push, a manual run, no earlier commit): the part runs.
        self.assertEqual(self.answer("", "", "", ""), (0, "rust=true\nlauncher=true\nmod_api=true\nwindows_wasm_cache=true\n"))
        # `if` compares without case: FALSE would skip a part as false does. Refused, as anything else.
        for answers in [("FALSE", "false", "false"), ("false", "False", "false"), ("true", "yes", "true"),
                        ("0", "true", "true"), ("true", "false\nrust=false", "true"), ("true", "true", "FALSE"),
                        ("true", "true", "false\nrust=false"), ("true", "true", "no"),
                        ("true", "true", "true", "FALSE")]:
            with self.subTest(answers=answers):
                self.assertNotEqual(self.answer(*answers)[0], 0)

    def test_a_part_left_out_passes(self):
        for name, _, answer, _, _ in self.GATED:
            with self.subTest(part=name):
                self.assertTrue(self.passes(**{name: "skipped", answer: "false"}))
        # All of them at once: a pull request that changes only documentation.
        self.assertTrue(self.passes(LINT="skipped", NATIVE="skipped", SERVER="skipped", LAUNCHER="skipped",
                                    TEST="skipped", MODAPI="skipped", RUST_ANSWER="false", LAUNCHER_ANSWER="false",
                                    MODAPI_ANSWER="false", WINDOWS_WASM_CACHE="skipped",
                                    WINDOWS_WASM_CACHE_ANSWER="false"))

    def test_a_skip_passes_only_on_exactly_false(self):
        # The gate compares with case, as the answers step publishes: FALSE or an empty answer is no decision.
        for value in ("true", "FALSE", "False", "", "false "):
            for name, _, answer, _, _ in self.GATED:
                with self.subTest(part=name, answer=value):
                    self.assertFalse(self.passes(**{name: "skipped", answer: value}))

    def test_a_skip_passes_only_on_its_own_answer(self):
        # The answers are independent: a change to the mod API check alone needs no Rust tests, and a Rust change
        # that can't reach the mod API needs no comparison.
        self.assertFalse(self.passes(TEST="skipped", MODAPI_ANSWER="false", LAUNCHER_ANSWER="false"))
        self.assertFalse(self.passes(SERVER="skipped", MODAPI_ANSWER="false", LAUNCHER_ANSWER="false"))
        self.assertFalse(self.passes(MODAPI="skipped", RUST_ANSWER="false", LAUNCHER_ANSWER="false"))
        self.assertFalse(self.passes(LAUNCHER="skipped", RUST_ANSWER="false", MODAPI_ANSWER="false"))
        self.assertFalse(self.passes(LINT="skipped", LAUNCHER_ANSWER="false", MODAPI_ANSWER="false"))

    def test_a_failed_or_cancelled_part_fails(self):
        for result in ("failure", "cancelled"):
            for value in ("true", "false"):
                for name, _, answer, _, _ in self.GATED:
                    with self.subTest(result=result, part=name, answer=value):
                        self.assertFalse(self.passes(**{name: result, answer: value}))
                        self.assertFalse(self.passes(**{name: result, "EVENT": "merge_group"}))

    def test_a_part_skipped_without_a_decision_fails(self):
        # verify-scope failed or was cancelled: what waits on it is skipped, and its outputs are empty.
        skipped = {name: "skipped" for name, _, _, _, _ in self.GATED}
        for scope in ("failure", "cancelled", "skipped"):
            with self.subTest(scope=scope):
                self.assertFalse(self.passes(SCOPE=scope, **skipped, RUST_ANSWER="", LAUNCHER_ANSWER="",
                                             MODAPI_ANSWER=""))
                self.assertFalse(self.passes(SCOPE=scope, **skipped, RUST_ANSWER="false", LAUNCHER_ANSWER="false",
                                             MODAPI_ANSWER="false"))
            for name, _, _, _, _ in self.GATED:
                with self.subTest(scope=scope, part=name):
                    self.assertFalse(self.passes(SCOPE=scope, **{name: "skipped"}, RUST_ANSWER="", LAUNCHER_ANSWER="",
                                                 MODAPI_ANSWER=""))

    def test_the_merge_queue_shape_passes(self):
        self.assertTrue(self.passes(EVENT="merge_group", LINT="skipped", NATIVE="skipped", SERVER="skipped",
                                    LAUNCHER="skipped"))

    def test_the_merge_queue_still_runs_the_rust_tests_and_mod_api(self):
        # Their `if`s don't leave the merge queue out and verify-scope answers true there, so a skip is no decision.
        for name in ("TEST", "MODAPI"):
            with self.subTest(part=name):
                self.assertFalse(self.passes(EVENT="merge_group", LINT="skipped", SERVER="skipped",
                                             LAUNCHER="skipped", **{name: "skipped"}))

    def test_the_tree_part_is_judged_as_before(self):
        self.assertTrue(self.passes(TREE="skipped"))
        self.assertFalse(self.passes(TREE="failure"))
        self.assertFalse(self.passes(TREE="cancelled"))

    def test_every_part_ends_with_a_bounded_load_probe_that_cannot_fail_it(self):
        for part in ("verify-tree", "verify-lint", "verify-server", "verify-launcher", "verify-test",
                     "verify-mod-api"):
            with self.subTest(part=part):
                probe = self.jobs[part]["steps"][-1]
                self.assertEqual(probe["name"], "Load probe")
                self.assertEqual(probe["if"], "always()")
                self.assertIs(probe["continue-on-error"], True)
                self.assertTrue(probe["run"].startswith("timeout -k 5 10 tools/ci/load_probe.sh || echo "), probe["run"])

    def test_the_load_probe_prints_one_line_and_succeeds(self):
        if not BASH:
            self.skipTest("no bash")
        result = subprocess.run([BASH, str(ROOT / "tools/ci/load_probe.sh")], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len(result.stdout.splitlines()), 1, result.stdout)
        self.assertTrue(result.stdout.startswith("load probe: "), result.stdout)


class InstallRustTests(unittest.TestCase):
    """tools/ci/install_rust.sh with stand-ins for rustup, sudo and apt-get: apt beside rustup, always reaped, bounded,
    and either one's failure fails the step."""

    STAND_INS = {
        "rustup": 'echo "rustup $*"\nexit "${FAKE_RUSTUP:-0}"\n',
        "sudo": 'echo "sudo $*"\nexec "$@"\n',
        "apt-get": 'echo "apt-get $*"\nsleep "${FAKE_APT_SLEEP:-0}"\nexit "${FAKE_APT:-0}"\n',
    }

    def install(self, *packages, **env):
        if not BASH:
            self.skipTest("no bash")
        with tempfile.TemporaryDirectory() as scratch:
            for name, body in self.STAND_INS.items():
                path = Path(scratch) / name
                path.write_text("#!/usr/bin/env bash\n" + body, newline="\n")
                path.chmod(0o755)
            env = {**os.environ, "HOSTED": "true", **env, "PATH": scratch + os.pathsep + os.environ["PATH"]}
            return subprocess.run([BASH, str(ROOT / "tools/ci/install_rust.sh"), *packages], env=env,
                                  capture_output=True, text=True, timeout=60)

    def test_both_succeed(self):
        result = self.install("libudev-dev", "mold")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("rustup toolchain install stable", result.stdout)
        install = "apt-get install -y --no-install-recommends -o Dpkg::Use-Pty=false libudev-dev mold"
        self.assertIn(install, result.stdout)
        self.assertIn("::group::apt-get (exit 0)", result.stdout)
        # The bound runs as root, so it can stop apt-get and the dpkg it starts, not only sudo.
        self.assertIn("sudo timeout -k 30 300 apt-get update", result.stdout)
        self.assertIn(f"sudo timeout -k 30 300 {install}", result.stdout)

    def test_update_fetches_only_binary_indexes(self):
        # #20384: translations, AppStream Components, command-not-found and deb-src Sources are not inputs to the
        # binary install, so the bounded update switches each off; the install invocation itself stays unchanged.
        result = self.install("libudev-dev")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        lines = result.stdout.splitlines()
        updates = [line for line in lines if "apt-get update" in line]
        installs = [line for line in lines if "apt-get install" in line]
        self.assertTrue(updates, result.stdout)
        self.assertTrue(installs, result.stdout)
        for option in ("-o Acquire::Languages=none",
                       "-o Acquire::IndexTargets::deb::DEP-11::DefaultEnabled=false",
                       "-o Acquire::IndexTargets::deb::CNF::DefaultEnabled=false",
                       "-o Acquire::IndexTargets::deb-src::Sources::DefaultEnabled=false"):
            self.assertTrue(all(option in line for line in updates), updates)
            self.assertTrue(all(option not in line for line in installs), installs)

    def test_a_rustup_failure_still_reaps_apt_and_shows_it(self):
        result = self.install("libudev-dev", FAKE_RUSTUP="3", FAKE_APT_SLEEP="1")
        self.assertEqual(result.returncode, 3, result.stdout + result.stderr)
        self.assertIn("::group::apt-get (exit 0)", result.stdout)
        self.assertIn("apt-get install -y --no-install-recommends -o Dpkg::Use-Pty=false libudev-dev", result.stdout)

    def test_an_apt_failure_fails_the_step(self):
        result = self.install("libudev-dev", FAKE_APT="5")
        self.assertEqual(result.returncode, 5, result.stdout + result.stderr)
        self.assertIn("::group::apt-get (exit 5)", result.stdout)

    def test_a_stalled_apt_is_stopped(self):
        result = self.install("libudev-dev", FAKE_APT_SLEEP="40", APT_TIMEOUT="1")
        self.assertEqual(result.returncode, 124, result.stdout + result.stderr)
        self.assertIn("::group::apt-get (exit 124)", result.stdout)

    def test_no_apt_off_blacksmith(self):
        result = self.install("libudev-dev", HOSTED="false")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertNotIn("apt-get", result.stdout)


class TryRunTests(unittest.TestCase):
    """A maintainer's hand-started `checks` run of a branch (docs/ci-runners.md#try-runs) saves no sticky disk, no
    Rust cache, and holds no secret: only main's pushes and the merge queue write what pull requests start from."""

    def test_only_mains_pushes_and_the_merge_queue_save_a_build_disk(self):
        text = (WORKFLOWS / "ci.yml").read_text()
        # Every disk's `commit:` is this variable (tests/test_ci_source_mtimes.py).
        self.assertIn("  SAVE_BUILD_DISK: ${{ ((github.event_name == 'push' && github.ref == 'refs/heads/main') || "
                      "github.event_name == 'merge_group') && 'true' || 'false' }}\n", text)
        self.assertNotIn("secrets.", text)

    def test_mod_api_snapshots_are_kept_only_on_mains_disk(self):
        # A pull request compares with a stored snapshot of its base, so none of its jobs may store one: only the runs
        # that save the disk, and only on Blacksmith, whose disk a pull request mounts but cannot save (our checks
        # runners keep what any job leaves in the build folder).
        steps = dict(jobs((WORKFLOWS / "ci.yml").read_text()))["verify-mod-api"].split("\n      - ")
        store = [step for step in steps if "--store-snapshot" in step]
        read = [step for step in steps if "--snapshots" in step]
        self.assertEqual((len(store), len(read)), (1, 1))
        self.assertIn("if: github.event_name != 'pull_request'\n", store[0])
        self.assertIn("STORE: ${{ env.SAVE_BUILD_DISK == 'true' && startsWith(runner.name, 'blacksmith-') }}\n",
                      store[0])
        self.assertIn('if [ "$STORE" = true ]; then\n', store[0])
        self.assertIn("HOSTED: true\n", read[0])
        self.assertIn('if [ "$HOSTED" = true ]; then\n', read[0])

    def test_the_surface_report_gates_pull_requests_beside_the_mod_api_check(self):
        # The surface report left with the fork's gate workflow (878ac391) and with it the only pull request check
        # that sees a changed wire layout or a new hook argument (#18742, #18874).
        steps = dict(jobs((WORKFLOWS / "ci.yml").read_text()))["verify-mod-api"].split("\n      - ")
        report = [step for step in steps if "python3 tools/ci/surface_report.py\n" in step + "\n"]
        self.assertEqual(len(report), 1)
        self.assertIn("github.event_name == 'pull_request'", report[0])
        # The job runs only where verify-scope's answer let it start: no step asks again.
        self.assertNotIn("steps.rust", report[0])
        self.assertIn("cargo build --locked --quiet -p horizon-mod-api-gen --bin horizon-stage\n", report[0])
        self.assertIn("HORIZON_STAGE_TOOL=", report[0])
        self.assertIn("EVENT: ${{ github.event_name }}\n", report[0])
        self.assertNotIn("continue-on-error", report[0])
        # The base's compiled layouts come from the store main's runs fill (wire-layouts, by commit).
        self.assertIn('WIRE_LAYOUTS_STORE="${CARGO_TARGET_DIR:-$PWD/target}/wire-layouts"', report[0])
        store = [step for step in steps if "--store-layouts" in step]
        self.assertEqual(len(store), 1)
        self.assertIn("if: github.event_name != 'pull_request'", store[0])
        self.assertIn('--store-layouts "$CARGO_TARGET_DIR/wire-layouts"', store[0])
        # Only a push to main stores one: the merge queue saves the disk too.
        self.assertIn('if [ "$GITHUB_EVENT_NAME" = push ] && [ "$GITHUB_REF" = refs/heads/main ]; then\n'
                      '              python3 tools/ci/surface_report.py --store-layouts', store[0])

    def test_the_windows_build_runs_by_hand_and_saves_no_cache(self):
        block = dict(jobs((WORKFLOWS / "ci.yml").read_text()))["windows-x64"]
        self.assertIn("    if: github.event_name == 'workflow_dispatch' && inputs.windows\n", block)
        # Nothing a branch built may reach a cache that main's builds restore.
        self.assertNotIn("rust-cache@", block)
        self.assertNotIn("actions/cache", block)
        self.assertIn("persist-credentials: false", block)
        self.assertIn("retention-days: 3", block)
        # Not the workflow's actions: read.
        self.assertIn("    permissions:\n      contents: read\n", block)


class NativeClippyTests(unittest.TestCase):
    """native-clippy lints the platform-specific crates on hosted Windows and Blacksmith macOS. It follows verify-lint's Rust
    answer, and the required verify aggregate judges it like the other parts that may be left out."""

    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(ROOT / "tools/ci/vendor/pyyaml-6.0.3.zip"))
        import yaml
        cls.jobs = yaml.safe_load((WORKFLOWS / "ci.yml").read_text())["jobs"]

    def test_native_lint_coverage_and_host_isolation(self):
        # The workflow is a machine-consumed contract: both platforms must check every requested crate.
        workflow = dict(jobs((WORKFLOWS / "ci.yml").read_text()))
        native = workflow["native-clippy"]
        parsed = self.jobs["native-clippy"]
        # verify-scope decides once; verify-lint passes its answer on to the dependent native job.
        self.assertEqual(self.jobs["verify-lint"]["outputs"], {"rust": "${{ needs.verify-scope.outputs.rust }}"})
        self.assertNotIn("outputs:", workflow["verify"])
        self.assertIn("needs: verify-lint", native)
        self.assertIn("if: needs.verify-lint.outputs.rust != 'false'", native)
        self.assertEqual(parsed["runs-on"], "${{ matrix.runner }}")
        self.assertEqual(parsed["strategy"]["matrix"]["include"], [
            {"os": "windows-latest", "runner": "windows-latest"},
            {"os": "macos-15", "runner": "macos-15-intel"},
        ])
        self.assertIn("contents: read", native)
        self.assertIn("persist-credentials: false", native)
        self.assertNotRegex(native, r":\s*write|secrets\.|self-hosted")
        lint = next(step["run"] for step in parsed["steps"] if step.get("name") == "Lint the server build and "
                    "platform-specific crates")
        command = shlex.split(lint)
        packages = {command[i + 1] for i, arg in enumerate(command) if arg == "-p"}
        self.assertEqual(packages, {"horizon-client", "horizon-threads", "horizon-perf-format",
                                    "horizon-perf-share", "horizon-server"})
        for flag in ("--all-targets", "--locked", "--no-default-features"):
            self.assertIn(flag, command)
        self.assertEqual(command[-3:], ["--", "-D", "warnings"])

    def test_verify_judges_native_lint(self):
        # The required aggregate fails on a failed native job, and passes a skipped one only where its
        # own gate could have left it out: a documentation-only pull request or the merge queue. This
        # fork also passes a cancelled one: GitHub-hosted macOS capacity cancels the job before it
        # starts (no runner of type hosted), and that is the queue, not the code.
        verify = self.jobs["verify"]
        self.assertIn("native-clippy", verify["needs"])
        gate = verify["steps"][0]
        self.assertEqual(gate["env"]["NATIVE"], "${{ needs.native-clippy.result }}")
        base = {"SCOPE": "success", "TREE": "success", "LINT": "success", "NATIVE": "success",
                "SERVER": "success", "LAUNCHER": "success", "TEST": "success", "MODAPI": "success",
                "EVENT": "pull_request", "RUST_ANSWER": "true", "LAUNCHER_ANSWER": "true",
                "MODAPI_ANSWER": "true", "WINDOWS_WASM_CACHE": "success", "WINDOWS_WASM_CACHE_ANSWER": "true"}
        if not BASH:
            self.skipTest("no bash")

        def passes(**changes):
            return subprocess.run([BASH, "--noprofile", "--norc", "-eo", "pipefail", "-c", gate["run"]],
                                  env={**os.environ, **base, **changes}, capture_output=True, text=True).returncode == 0

        self.assertTrue(passes())
        self.assertFalse(passes(NATIVE="failure"))
        self.assertFalse(passes(NATIVE="failure", EVENT="merge_group"))
        self.assertTrue(passes(NATIVE="cancelled"))
        self.assertTrue(passes(NATIVE="cancelled", EVENT="merge_group"))
        self.assertTrue(passes(NATIVE="skipped", RUST_ANSWER="false"))
        self.assertTrue(passes(NATIVE="skipped", EVENT="merge_group", LINT="skipped", SERVER="skipped",
                               LAUNCHER="skipped"))
        self.assertFalse(passes(NATIVE="skipped"))
        self.assertFalse(passes(NATIVE="skipped", RUST_ANSWER="FALSE"))


if __name__ == "__main__":
    unittest.main()
