# Benchmark Plan — Ompong vs Madify, Edge, Brave, Firefox

No performance claim is published until this plan is executed and raw data is
committed under `benchmarks/results/`.

## Rules for a fair comparison

- Same machine, same OS build, fresh profiles, no extensions first; an
  identical-extension scenario is measured separately.
- Local snapshot sites (no live ads/A-B tests) for repeatable page loads.
- Scenarios: cold start, warm start, idle home, 1/10/50/100/500 tabs,
  session restore, 10 minutes idle, wake a sleeping tab, network lag suite
  (DNS, TLS, HTTP/3, many small requests, one large download).
- Two regimes: factory defaults, and equalized tab-sleep aggressiveness.
- Metrics: Private Working Set of the whole process tree, commit, CPU time,
  process count, disk profile size, page load timings.
- At least 5 repetitions; report median and range, never the fastest run.
- Publish browser versions, site list, scripts, and raw data.

## Harness

`harness.py` records process-tree memory/CPU for a named process on Linux
(`/proc`) and prints JSON. Windows measurement uses the same scenario
definitions with Performance Counters / ETW in the Windows spike; the numbers
are only comparable within one OS and machine.
