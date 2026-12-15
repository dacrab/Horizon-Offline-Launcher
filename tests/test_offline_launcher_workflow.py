"""The fork's offline launcher release workflow: manual-only, AppImage + setup exe, unsigned.

offline-launcher-release.yml is this fork's own release path (upstream's signed releases stay in
launcher.yml, pinned by tests/test_launcher_workflow.py). These checks keep its shape: dispatch
only, the two packaging steps, and the write token only on the publishing job.
"""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools/ci/vendor/pyyaml-6.0.3.zip"))
import yaml  # noqa: E402

WORKFLOW = ROOT / ".github/workflows/offline-launcher-release.yml"


class OfflineLauncherWorkflow(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = WORKFLOW.read_text(encoding="utf-8")
        cls.doc = yaml.safe_load(cls.text)

    def test_manual_dispatch_only(self):
        self.assertEqual(list(self.doc[True].keys()), ["workflow_dispatch"])

    def test_jobs_and_their_order(self):
        jobs = self.doc["jobs"]
        self.assertEqual(set(jobs), {"meta", "linux-appimage", "windows-setup", "publish"})
        self.assertEqual(
            set(jobs["publish"]["needs"]), {"meta", "linux-appimage", "windows-setup"}
        )

    def test_only_the_publish_job_can_write(self):
        self.assertEqual(self.doc["permissions"]["contents"], "read")
        for name, job in self.doc["jobs"].items():
            permissions = job.get("permissions", {})
            if name == "publish":
                self.assertEqual(permissions.get("contents"), "write")
            else:
                self.assertNotEqual(permissions.get("contents"), "write", name)
        self.assertNotIn("secrets.", self.text)

    def test_both_packages_are_built_and_published(self):
        linux = self.doc["jobs"]["linux-appimage"]
        # appimage.sh promises a glibc 2.35 floor; a newer build machine raises it silently.
        self.assertEqual(linux["runs-on"], "ubuntu-22.04")
        linux_steps = "\n".join(str(step.get("run", "")) for step in linux["steps"])
        self.assertIn("packaging/linux/appimage.sh", linux_steps)
        windows = self.doc["jobs"]["windows-setup"]
        self.assertEqual(windows["runs-on"], "windows-latest")
        windows_steps = "\n".join(str(step.get("run", "")) for step in windows["steps"])
        self.assertIn("horizon-launcher-setup.exe", windows_steps)
        publish = self.doc["jobs"]["publish"]
        publish_steps = "\n".join(str(step.get("run", "")) for step in publish["steps"])
        self.assertIn("gh release create", publish_steps)
        self.assertIn("horizon-launcher-linux-x86_64.AppImage", publish_steps)
        self.assertIn("horizon-launcher-setup.exe", publish_steps)
        self.assertIn("SHA256SUMS", publish_steps)

    def test_neither_build_self_updates_into_an_upstream_launcher(self):
        # The setup exe has no AppRun to set it, so the flag is baked into both builds: otherwise
        # a Windows player's launcher offers upstream's and offline accounts disappear.
        for name in ("linux-appimage", "windows-setup"):
            self.assertEqual(self.doc["jobs"][name]["env"]["HORIZON_LAUNCHER_NO_SELF_UPDATE"], "1", name)

    def test_a_tag_must_name_the_built_version(self):
        # Wrong tag: a 0.2.3 AppImage published as offline-v0.2.0, with 0.2.0's changelog section.
        meta = "\n".join(str(step.get("run", "")) for step in self.doc["jobs"]["meta"]["steps"])
        self.assertIn('"$tag" != "offline-v$version"', meta)

    def test_release_body_comes_from_the_changelog(self):
        # The release says what changed for players, not a compare/commit list: the body is the
        # version's CHANGELOG.md section, and generated notes are only the fallback.
        publish = self.doc["jobs"]["publish"]
        self.assertTrue((ROOT / "CHANGELOG.md").is_file())
        self.assertEqual(publish["env"]["VERSION"], "${{ needs.meta.outputs.version }}")
        checkouts = [
            step for step in publish["steps"] if str(step.get("uses", "")).startswith("actions/checkout@")
        ]
        self.assertTrue(checkouts and checkouts[0]["with"].get("sparse-checkout") == "CHANGELOG.md")
        steps = "\n".join(str(step.get("run", "")) for step in publish["steps"])
        self.assertIn('awk -v head="## $VERSION"', steps)
        self.assertIn("--notes-file", steps)
        self.assertIn("--generate-notes", steps)


if __name__ == "__main__":
    unittest.main()
