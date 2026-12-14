# tests/

Python unit tests for the tools and CI in `tools/` (`python3 -m unittest
discover -s tests`). A `tests/test_<name>_parity.py` file with a twin in
`tools/` is intentional: the twin is the parity harness, this file imports
its corpus and runs under normal discovery. Product tests live with the
crates (`crates/<crate>/tests/`, inline `#[cfg(test)]`).
