"""Exact status at the true offset for atlas blocks with a positive conditional gap.

For each block, asks exact_dp (--offset first house, --force) for a plan
at least one minute cheaper than the incumbent's block, with a per-block time
limit. "optimal": no such plan, so the conditional gap is all bound looseness.
"improvable": a cheaper plan exists for the block's houses at that offset.
"undecided": time limit hit.

usage: python atlas_exact.py <manifest> <atlas.json> <seconds>
"""
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

EXE = Path(__file__).resolve().parents[2] / "target" / "release" / "exact_dp"


def main():
    s = open(sys.argv[1]).read().strip()
    atlas = json.load(open(sys.argv[2]))
    secs = int(sys.argv[3])

    def decide(blk):
        a, b = blk["first"], blk["last"] + 1
        ws = [2 if c == "C" else 5 * int(c) for c in s[a:b]]
        suf = travel = 0
        for x in reversed(ws):
            suf += x
            travel += -(-suf // 100)
        lift = blk["cost"] - ((3 + a) * -(-sum(ws) // 100) + travel)
        try:
            out = subprocess.run([EXE, "--force", "--offset", str(a), "--ub", str(lift - 1), "--list", s[a:b]],
                                 capture_output=True, text=True, timeout=secs)
        except subprocess.TimeoutExpired:
            return "undecided", None
        if out.returncode != 0:
            return "optimal", None
        return "improvable", json.loads(out.stdout)["opt"] - blk["cost"]

    todo = [x for x in atlas if x["conditional_gap"] > 0 and x["houses"] <= 200]
    with ThreadPoolExecutor(10) as ex:
        for blk, (status, delta) in zip(todo, ex.map(decide, todo)):
            blk["exact_status"] = f"{status} ({secs} s)"
            if delta is not None:
                blk["saving"] = delta
    json.dump(atlas, open(sys.argv[2], "w"), indent=0)
    for st in ("optimal", "improvable", "undecided"):
        sel = [x for x in todo if x["exact_status"].startswith(st)]
        print(f"{st}: {len(sel)} blocks, conditional gap {sum(x['conditional_gap'] for x in sel)}")
    print("undecided, by conditional gap:")
    for x in sorted((x for x in todo if x["exact_status"].startswith("undecided")), key=lambda x: -x["conditional_gap"]):
        print(f"  houses {x['first']}-{x['last']} ({x['houses']} houses, {x['trips']} trips): conditional gap {x['conditional_gap']}")


if __name__ == "__main__":
    main()
