#!/usr/bin/env python3
"""Two-tier benchmark and validation gate for Santa solver experiments.

Tier 1 (Proxy, <3s):
  Deterministic 10,000-house slices of docs/santas_list.txt (near, mid, far)
  plus docs/sample.txt, validated with ./target/release/check.

Tier 2 (Full Judge):
  Full 300,000-house docs/santas_list.txt -> candidates/<name>.json,
  validated with ./target/release/check and ADR-0001 ordering checks,
  compared against nick_twyman_solution.json, and logged to
  candidates/experiments.tsv.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import re
import shlex
import subprocess
import sys
import time
from pathlib import Path

PROXY_SLICES = [
    ("near_10k", 0, 10_000),
    ("mid_10k", 145_000, 155_000),
    ("far_10k", 290_000, 300_000),
]

TIME_RE = re.compile(r"total time:\s+(\d+)\s+min")
LB_RE = re.compile(r"lower bound:\s+(\d+)\s+min")
GAP_RE = re.compile(r"gap:\s+(\d+)\s+min")
TRIPS_RE = re.compile(r"trips:\s+(\d+)")


def repo_root() -> Path:
    return Path.cwd()


def run_check(check_bin: Path, manifest: Path, plan_path: Path) -> dict:
    proc = subprocess.run(
        [str(check_bin), str(manifest), str(plan_path)],
        capture_output=True,
        text=True,
        check=False,
    )
    out = proc.stdout + "\n" + proc.stderr
    if proc.returncode != 0 or not proc.stdout.startswith("VALID"):
        raise RuntimeError(f"check failed on {plan_path}:\n{out}")
    time_m = TIME_RE.search(proc.stdout)
    lb_m = LB_RE.search(proc.stdout)
    gap_m = GAP_RE.search(proc.stdout)
    trips_m = TRIPS_RE.search(proc.stdout)
    if not (time_m and lb_m and gap_m and trips_m):
        raise RuntimeError(f"unexpected check output:\n{proc.stdout}")

    # Verify ADR-0001 invariants directly.
    plan = json.loads(plan_path.read_text())
    desc_ok = all(all(a > b for a, b in zip(t, t[1:])) for t in plan)
    maxes = [max(t) for t in plan]
    farthest_last_ok = bool(maxes) and maxes[-1] == max(maxes)
    if not (desc_ok and farthest_last_ok):
        raise RuntimeError(
            f"ADR-0001 violation on {plan_path}: descending={desc_ok}, farthest_last={farthest_last_ok}"
        )

    return {
        "trips": int(trips_m.group(1)),
        "total_time": int(time_m.group(1)),
        "lower_bound": int(lb_m.group(1)),
        "gap": int(gap_m.group(1)),
    }


def ensure_proxy_slices(out_root: Path, root: Path, manifest: Path, need_base_plans: bool, solve_bin: Path) -> list[tuple[str, Path, Path | None]]:
    proxy_dir = out_root / "proxy"
    proxy_dir.mkdir(parents=True, exist_ok=True)
    text = manifest.read_text().strip()
    items: list[tuple[str, Path, Path | None]] = []

    for name, lo, hi in PROXY_SLICES:
        mpath = proxy_dir / f"{name}.txt"
        if not mpath.exists():
            mpath.write_text(text[lo:hi] + "\n")
        bpath: Path | None = None
        if need_base_plans:
            bpath = proxy_dir / f"{name}_base.json"
            if not bpath.exists():
                subprocess.run([str(solve_bin), str(mpath), str(bpath)], check=True)
        items.append((name, mpath, bpath))

    sample = root / "docs" / "sample.txt"
    if sample.exists():
        bpath = None
        if need_base_plans:
            bpath = proxy_dir / "sample_base.json"
            if not bpath.exists():
                subprocess.run([str(solve_bin), str(sample), str(bpath)], check=True)
        items.append(("sample", sample, bpath))
    return items


def run_template(template: str, manifest: Path, out: Path, in_plan: Path | None = None) -> float:
    filled = template.format(
        manifest=str(manifest),
        out=str(out),
        in_plan=str(in_plan) if in_plan else "",
    )
    argv = shlex.split(filled)
    t0 = time.perf_counter()
    proc = subprocess.run(argv, capture_output=True, text=True, check=False)
    dt_s = time.perf_counter() - t0
    if proc.returncode != 0:
        raise RuntimeError(
            f"command failed ({proc.returncode}): {filled}\nstdout:\n{proc.stdout}\nstderr:\n{proc.stderr}"
        )
    return dt_s


def git_rev() -> str:
    proc = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True, check=False)
    return proc.stdout.strip() if proc.returncode == 0 else "unknown"


def append_tsv(tsv_path: Path, row: list[str]) -> None:
    tsv_path.parent.mkdir(parents=True, exist_ok=True)
    header = [
        "timestamp",
        "name",
        "mode",
        "proxy_gap",
        "proxy_s",
        "full_time",
        "full_gap",
        "delta_vs_incumbent",
        "full_s",
        "git_rev",
    ]
    write_header = not tsv_path.exists()
    with tsv_path.open("a", encoding="utf-8") as f:
        if write_header:
            f.write("\t".join(header) + "\n")
        f.write("\t".join(row) + "\n")


def main() -> int:
    ap = argparse.ArgumentParser(description="Two-tier evaluator for Santa solver candidates.")
    ap.add_argument("--name", required=True, help="Experiment identifier (used for candidates/<name>.json).")
    grp = ap.add_mutually_exclusive_group(required=True)
    grp.add_argument("--cmd", help="Constructive command template using {manifest} and {out}.")
    grp.add_argument("--improve-cmd", help="Improvement command template using {manifest}, {in_plan}, {out}.")
    ap.add_argument("--manifest", type=Path, default=Path("docs/santas_list.txt"))
    ap.add_argument("--base-plan", type=Path, default=Path("nick_twyman_solution.json"))
    ap.add_argument("--target-dir", type=Path, default=None, help="Cargo target directory (default: CARGO_TARGET_DIR or ./target).")
    ap.add_argument("--out-dir", type=Path, default=None, help="Output directory for candidates/proxy/ledger (default: ./candidates).")
    ap.add_argument("--proxy-only", action="store_true", help="Stop after Tier 1 proxy slices.")
    ap.add_argument("--skip-proxy", action="store_true", help="Skip Tier 1 proxy slices and run full 300k directly.")
    ap.add_argument("--json", action="store_true", help="Emit JSON summary to stdout.")
    args = ap.parse_args()

    root = repo_root()
    if args.target_dir is not None:
        target_dir = args.target_dir
    elif "CARGO_TARGET_DIR" in os.environ:
        target_dir = Path(os.environ["CARGO_TARGET_DIR"])
    else:
        target_dir = root / "target"
    check_bin = target_dir / "release" / "check"
    solve_bin = target_dir / "release" / "solve"
    if not check_bin.exists():
        raise SystemExit(f"missing {check_bin}; run `cargo build --release` first")

    is_improve = args.improve_cmd is not None
    template = args.improve_cmd if is_improve else args.cmd

    out_root = args.out_dir if args.out_dir is not None else (root / "candidates")

    proxy_gap = None
    proxy_s = 0.0
    proxy_details = {}
    if not args.skip_proxy:
        slices = ensure_proxy_slices(out_root, root, root / args.manifest, is_improve, solve_bin)
        proxy_gap = 0
        out_dir = out_root / "proxy" / args.name
        out_dir.mkdir(parents=True, exist_ok=True)
        for sname, mpath, bpath in slices:
            opath = out_dir / f"{sname}.json"
            elapsed = run_template(template, mpath, opath, bpath)
            res = run_check(check_bin, mpath, opath)
            proxy_s += elapsed
            if sname != "sample":
                proxy_gap += res["gap"]
            proxy_details[sname] = {**res, "runtime_s": round(elapsed, 3)}
            if not args.json:
                print(
                    f"[proxy:{sname:>8}] VALID  time={res['total_time']:,}  "
                    f"gap={res['gap']:,}  ({elapsed:.2f}s)"
                )
        if not args.json:
            print(f"[proxy TOTAL] 3x10k gap={proxy_gap:,} min  ({proxy_s:.2f}s)")

    full_res = None
    full_s = None
    delta = None
    if not args.proxy_only:
        incumbent_path = root / args.base_plan
        incumbent_res = run_check(check_bin, root / args.manifest, incumbent_path)
        out_path = out_root / f"{args.name}.json"
        out_path.parent.mkdir(parents=True, exist_ok=True)
        full_s = run_template(
            template,
            root / args.manifest,
            out_path,
            incumbent_path if is_improve else None,
        )
        full_res = run_check(check_bin, root / args.manifest, out_path)
        delta = full_res["total_time"] - incumbent_res["total_time"]
        if not args.json:
            sign = "+" if delta > 0 else ""
            print(
                f"[FULL 300k]   VALID  time={full_res['total_time']:,}  "
                f"gap={full_res['gap']:,}  delta={sign}{delta:,} min  ({full_s:.2f}s)"
            )

    append_tsv(
        out_root / "experiments.tsv",
        [
            dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            args.name,
            "improve" if is_improve else "construct",
            str(proxy_gap) if proxy_gap is not None else "",
            f"{proxy_s:.2f}" if proxy_gap is not None else "",
            str(full_res["total_time"]) if full_res else "",
            str(full_res["gap"]) if full_res else "",
            str(delta) if delta is not None else "",
            f"{full_s:.2f}" if full_s is not None else "",
            git_rev(),
        ],
    )

    if args.json:
        print(
            json.dumps(
                {
                    "name": args.name,
                    "proxy_gap": proxy_gap,
                    "proxy_s": round(proxy_s, 3),
                    "proxy_details": proxy_details,
                    "full": full_res,
                    "full_s": round(full_s, 3) if full_s is not None else None,
                    "delta_vs_incumbent": delta,
                },
                indent=2,
            )
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
