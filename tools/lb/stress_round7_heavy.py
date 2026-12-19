"""Stress santai Round 7 bounds on heavy-item lists (items above 50 lb cannot share a trip).
On lists solved to proven optimality, no bound may exceed the optimum.
Usage: stress_round7_heavy.py <seed> <lists> <min_n> <max_n>
Needs /tmp/r7/levels and /tmp/r7/audit6, compiled with g++ -O3 -std=c++17 from santai solvers/experiments/math/r7/levels.cpp
and solvers/experiments/lead/r6/audit.cpp (commit 7c1be2c), and ortools for the exact oracle."""
import sys, random, subprocess
sys.path.insert(0, str(__import__("pathlib").Path(__file__).resolve().parent.parent / "solvers"))
from exact_window import solve_pool_cpsat, brute_force_opt
D = "/tmp/r7"  # directory holding compiled levels and audit6 from santai r7; see usage
def run(cmd, w):
    out = subprocess.run(cmd, input=f"{len(w)}\n{' '.join(map(str, w))}\n", capture_output=True, text=True)
    assert out.returncode == 0, (cmd, out.stderr[:200])
    return int(out.stdout)
def greedy(w):
    left = list(range(len(w)))[::-1]; trips = []
    while left:
        t = [left.pop(0)]; load = w[t[0]]
        for h in list(left):
            if load + w[h] <= 100: t.append(h); load += w[h]; left.remove(h)
        trips.append(t)
    return trips
CFGS = [("levels", 1, 3, 3), ("levels", 1, 4, 4), ("levels", 2, 4, 4), ("levels", 4, 4, 4), ("levels", 8, 4, 3), ("levels", 16, 5, 5), ("levels", 512, 4, 4),
        ("audit6", 1, 4, 4), ("audit6", 4, 3, 3), ("audit6", 512, 4, 4)]
random.seed(int(sys.argv[1])); n_cases = int(sys.argv[2]); lo, hi = int(sys.argv[3]), int(sys.argv[4])
ALPH = ["ACC"]
bad = proved = exact = 0
for _ in range(n_cases):
    n = random.randint(lo, hi)
    al = random.choice(ALPH)
    if al == "ACC":  # heavy items 55..100 (above 50), small items interspersed
        dens = random.choice([0.2, 0.4, 0.6])
        heavy = [55, 60, 65, 70, 75, 80, 85, 90, 95, 100]; small = [2, 2, 2, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50]
        w = [random.choice(heavy) if random.random() < dens else random.choice(small) for _ in range(n)]
    else:
        w = [2 if ch == "C" else 5 * int(ch) for ch in random.choices(al, k=n)]
    if n <= 9: opt = brute_force_opt(w); ok = True
    else:
        r = solve_pool_cpsat(w, list(range(n)), incumbent_trips=greedy(w), time_limit_s=20, workers=8)
        ok = r.status in ("OPTIMAL", "OPTIMAL_INCUMBENT") or r.cost == r.lower_bound; opt = r.cost
    if not ok: continue
    proved += 1
    for prog, k, thr, ch in CFGS:
        b = run([f"{D}/{prog}", str(k), str(thr), str(ch)], w)
        if b > opt: bad += 1; print("INVALID", prog, k, thr, ch, b, opt, w, flush=True)
        if (prog, k, thr, ch) == ("levels", 512, 4, 4) and b == opt: exact += 1
print(f"seed {sys.argv[1]}: {proved} lists proved optimal; {bad} bound violations; levels K=512 4/4 equals OPT on {exact}")
