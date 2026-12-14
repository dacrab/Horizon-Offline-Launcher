import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
README = ROOT / "docs" / "README.md"
LINK = re.compile(r"\]\(([^)]+)\)")


class DocsReadmeLinksTests(unittest.TestCase):
    def targets(self):
        text = README.read_text(encoding="utf-8")
        return [target.split("#", 1)[0] for target in LINK.findall(text)]

    def test_relative_links_resolve(self):
        for target in self.targets():
            if not target or "://" in target or target.startswith(("mailto:", "#")):
                continue
            with self.subTest(target=target):
                self.assertTrue((README.parent / target).exists(), target)

    def test_every_top_level_doc_is_linked(self):
        linked = {Path(target).name for target in self.targets()}
        for doc in sorted((ROOT / "docs").glob("*.md")):
            if doc.name != "README.md":
                self.assertIn(doc.name, linked, doc.name)


if __name__ == "__main__":
    unittest.main()
