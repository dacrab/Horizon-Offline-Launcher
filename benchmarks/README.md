# benchmarks/

Saved benchmark evidence; each dated folder's `README.md` (where present)
says what produced it. These files are cited from docs and PRs, so deleting a
folder breaks its citations — move the citation with the folder.

- `perf/` — JSON reports from `tools/perf_bench.py`.
- `graphics/` — JSON reports from `tools/graphics_bench.py` (same scenes,
  different report format).
- `server-four-way-2026-10-19/`, `server-five-way-2026-12-07.json`,
  `server-vs-pumpkin-2026-10-31.json` — server benchmarks from
  `tools/server_bench.py` (see `docs/performance/server-benchmarks.md`).
- `entity-occlusion/`, `particle-culling/` — dated screenshot evidence for
  culling work; the 2026-11-05 entity-occlusion run has captures only.
- `craft-match-2026-11-04/`, `fake-player-actions-2026-11-04/` — README-only;
  results are in the prose.
