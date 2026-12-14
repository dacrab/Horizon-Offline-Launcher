# mods/horizon

Java oracle and benchmark sources (no build file of its own): the parity
oracles under `src/test/java/dev/horizonlab/parity/` (`Vanilla*Oracle.java`),
compiled on demand by the Python harnesses in `tools/` (e.g.
`tools/oracle_harness.py`) via `javac -sourcepath`. Prepared game data lives
under `.local/` (see `tools/lab.py`); `build/` output is gitignored.
