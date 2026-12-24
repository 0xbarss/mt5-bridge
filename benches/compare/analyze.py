"""Analysis: percentiles, ratios, CI, and markdown report from raw.jsonl."""

from __future__ import annotations

import json
import math
import statistics
import sys
from pathlib import Path
from typing import Any


def _percentile(sorted_data: list[float], p: float) -> float:
    if not sorted_data:
        return float("nan")
    if len(sorted_data) == 1:
        return sorted_data[0]
    k = (len(sorted_data) - 1) * (p / 100.0)
    f = math.floor(k)
    c = math.ceil(k)
    if f == c:
        return sorted_data[int(k)]
    d0 = sorted_data[int(f)] * (c - k)
    d1 = sorted_data[int(c)] * (k - f)
    return d0 + d1


def stats(latency_ns: list[int]) -> dict[str, float]:
    s = sorted(float(x) for x in latency_ns)
    n = len(s)
    if n == 0:
        return {"n": 0, "p50": float("nan"), "p95": float("nan"),
                "p99": float("nan"), "p99_9": float("nan"), "max": float("nan"),
                "mean_ns": float("nan"), "calls_per_s": float("nan")}
    return {
        "n": n,
        "p50": _percentile(s, 50),
        "p95": _percentile(s, 95),
        "p99": _percentile(s, 99),
        "p99_9": _percentile(s, 99.9),
        "max": s[-1],
        "mean_ns": statistics.mean(s),
        "calls_per_s": (n * 1_000_000_000) / sum(s) if sum(s) > 0 else float("nan"),
    }


def load_raw(raw_path: Path) -> list[dict]:
    records = []
    with raw_path.open() as f:
        for line in f:
            line = line.strip()
            if line:
                records.append(json.loads(line))
    return records


def aggregate(records: list[dict]) -> dict[str, Any]:
    """Group records by (scenario, lib) and compute stats per group."""
    groups: dict[tuple[str, str], list[dict]] = {}
    for rec in records:
        key = (rec["scenario"], rec["lib"])
        groups.setdefault(key, []).append(rec)

    out: dict[str, Any] = {}
    for (scenario, lib), recs in groups.items():
        # Collect all latency samples across rounds.
        # s01/s02/s03/s05 store latency_ns directly.
        # s04 stores fresh_latency_ns and cached_latency_ns.
        # s10/s07/s08/s09 store it under results[].latency_ns or results[].wall_ns.
        all_latencies: list[int] = []
        wall_ns_list: list[int] = []
        calls_per_s_list: list[float] = []
        for rec in recs:
            r = rec["result"]
            if "latency_ns" in r:
                all_latencies.extend(r["latency_ns"])
            if "fresh_latency_ns" in r:
                all_latencies.extend(r["fresh_latency_ns"])
            if "cached_latency_ns" in r:
                all_latencies.extend(r["cached_latency_ns"])
            if "results" in r:
                for sub in r["results"]:
                    if "latency_ns" in sub:
                        all_latencies.extend(sub["latency_ns"])
                    if "wall_ns" in sub:
                        wn = sub["wall_ns"]
                        if isinstance(wn, list):
                            wall_ns_list.extend(wn)
                        else:
                            wall_ns_list.append(wn)
                    if "calls_per_s" in sub:
                        calls_per_s_list.append(sub["calls_per_s"])
            if "wall_ns" in r:
                wn = r["wall_ns"]
                if isinstance(wn, list):
                    wall_ns_list.extend(wn)
                else:
                    wall_ns_list.append(wn)
            if "calls_per_s" in r:
                calls_per_s_list.append(r["calls_per_s"])

        # Fall back to wall_ns as latency source when no latency_ns exists
        # (s07/s08/s09 record wall_ns per sub-result, not latency_ns).
        latency_source = all_latencies if all_latencies else wall_ns_list
        out[f"{scenario}/{lib}"] = {
            "scenario": scenario,
            "lib": lib,
            "rounds": len(recs),
            "latency_stats": stats(latency_source) if latency_source else None,
            "wall_ns": wall_ns_list,
            "calls_per_s": calls_per_s_list,
        }
    return out


def markdown_table(agg: dict[str, Any]) -> str:
    lines = [
        "| Scenario | Lib | Rounds | p50 (µs) | p95 (µs) | p99 (µs) | p99.9 (µs) | max (µs) | calls/s |",
        "| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |",
    ]
    # Sort: scenario order, then official before bridge.
    scenario_order = ["s01", "s02", "s03", "s04", "s05", "s06", "s07", "s08", "s09", "s10", "s11", "s12"]
    keys = sorted(agg.keys(), key=lambda k: (
        scenario_order.index(k.split("/")[0]) if k.split("/")[0] in scenario_order else 99,
        0 if k.split("/")[1] == "official" else 1,
        k,
    ))
    for key in keys:
        g = agg[key]
        ls = g["latency_stats"]
        if ls is None:
            continue
        def us(x):
            return f"{x/1000:.1f}" if not math.isnan(x) else "n/a"
        lines.append(
            f"| {g['scenario']} | {g['lib']} | {g['rounds']} | "
            f"{us(ls['p50'])} | {us(ls['p95'])} | {us(ls['p99'])} | "
            f"{us(ls['p99_9'])} | {us(ls['max'])} | "
            f"{ls['calls_per_s']:.0f} |"
        )
    return "\n".join(lines)


def main() -> int:
    if len(sys.argv) < 2:
        print("Usage: python analyze.py <raw.jsonl> [--out results.md]")
        return 1
    raw_path = Path(sys.argv[1])
    out_md = Path(sys.argv[2]) if len(sys.argv) > 2 else None

    records = load_raw(raw_path)
    agg = aggregate(records)
    md = markdown_table(agg)

    if out_md:
        out_md.write_text(md)
        print(f"Wrote {out_md}")
    else:
        print(md)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
