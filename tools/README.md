# tools/

Everything here is a dev tool or test harness; nothing players run lives here
(player-facing code is Rust, in `crates/` and `launcher/`). `AGENTS.md` names
the entry points that matter (`parity.py`, `pr_ready.py`, `check_changed.py`,
`lab.py`, `port_ledger.py`); this page maps the rest so "no references" is a
visible decision, not a surprise.

## Kinds of script

- **Parity harnesses** — `test_<name>_parity.py` (703 files). Globbed by
  `tools/parity.py`, not by `unittest discover`. A same-named
  `tests/test_<name>_parity.py` twin is intentional: it imports the harness's
  corpus functions and runs under normal test discovery.
- **Corpus libraries** — `*_corpus.py`. Data and helpers imported by harnesses
  (above all `command_exec_corpus.py`); not entry points.
- **Manual QA scripts** — `*_e2e.py`, `*_fixture.py`, `*_bench.py` and
  `*_probe.py` (including `*_mutations_probe.py`, which edit production
  sources in an exclusive checkout and restore them). Run them directly:
  `python3 tools/<name>.py`. Nothing discovers them; some need prepared game
  data under `.local/` (`HORIZON_TEST_RESOURCES`, see `tools/lab.py`).
  `tests/test_dev_tool_usage.py` lists a few of the fixtures it checks.
- **Benchmarks** — `bench.py` is the older, smaller server benchmark kept for
  its own `horizon-bench` report format; `server_bench.py` is the documented
  multi-server driver and also takes `--pre-generated` and `--pumpkin-config`.
- **Checks** — `check_*.py` at this level, or under `tools/ci/` when CI-only.
  `check_changed.py` is the quick scoped check; `pr_ready.py` is the full
  pre-PR gate. They are a documented pair, not duplicates.

## Naming for new scripts

Python: underscores (`check_<thing>.py`, `<thing>_probe.py` for manual tools).
Shell: underscores for new scripts. A `test_` prefix in `tools/` means a
parity harness (`test_<name>_parity.py`); real unit tests belong in `tests/`.
