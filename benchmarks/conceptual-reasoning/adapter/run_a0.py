#!/usr/bin/env python3
"""Run the A0 deterministic engine over the conceptual-reasoning pilot.

End-to-end track (Track B): the pilot's rendered state text and question go
through the real `opencodifier serve` pipeline exactly as a caller would send
them. The oracle's typed expected outcome is the gold.

Inference-only track (Track A) is not run here: A0 has no internal seam that
accepts pre-extracted typed facts (the solver always re-extracts from state
text), and adding one would be a public API change. This limitation is
recorded in the Phase 2 report instead of distorting the production
architecture.

Raw per-item output is written outside the repository tree; only compact
summaries are committed.

Usage:
  python3 run_a0.py --binary ../../../target/release/opencodifier \
      --pilot ../pilot/pilot.jsonl --out /nas/Temp/work/.../a0.jsonl
"""

from __future__ import annotations

import argparse
import json
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path


def post(url: str, payload: dict, timeout: float = 120.0) -> dict:
    req = urllib.request.Request(
        url, data=json.dumps(payload).encode(), headers={"Content-Type": "application/json"}
    )
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read())


def wait_health(port: int, proc: subprocess.Popen, deadline_s: float = 60.0) -> dict:
    end = time.monotonic() + deadline_s
    while time.monotonic() < end:
        if proc.poll() is not None:
            raise RuntimeError(f"opencodifier serve exited early with {proc.returncode}")
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/v1/healthz", timeout=2) as r:
                if r.status == 200:
                    return json.loads(r.read())
        except (urllib.error.URLError, ConnectionError, socket.timeout):
            time.sleep(0.2)
    raise RuntimeError("opencodifier serve did not become healthy in time")


def payload(record: dict) -> dict:
    question = record["scenario"]["question"]
    candidates = []
    for cand in question["candidates"]:
        # The IR requires a description on every choice candidate; when the
        # oracle has none the id itself is the description (never invented
        # semantics).
        candidates.append(
            {"id": cand["id"], "description": cand.get("description") or cand["id"]}
        )
    return {
        "state": {"text": record["state_text"], "facts": {}},
        "questions": [
            {
                "type": "choice",
                "id": "decision",
                "text": question["text"],
                "candidates": candidates,
            }
        ],
        "policy": {
            "min_confidence": 0.8,
            "verify_below": 0.65,
            "abstain_below": 0.5,
            "risk": "low",
        },
        "metadata": {
            "request_id": f"cr-{record['id']}",
            "limits": {
                "max_input_bytes": 1048576,
                "max_questions": 32,
                "max_candidates": 256,
                "max_graph_nodes": 128,
                "max_execution_time": {"secs": 10, "nanos": 0},
                "max_retrieval_results": 64,
            },
        },
    }


def decide(port: int, record: dict) -> dict:
    t0 = time.monotonic()
    resp = post(f"http://127.0.0.1:{port}/v1/decide", payload(record))
    wall_ms = (time.monotonic() - t0) * 1000.0
    answer = resp["answers"][0]
    dist = sorted(
        (
            {"key": e["key"], "probability": float(e["probability"])}
            for e in answer["distribution"]["entries"]
        ),
        key=lambda e: -e["probability"],
    )
    return {
        "pred": answer.get("choice"),
        "confidence": answer.get("confidence"),
        "outcome": resp.get("outcome"),
        "wall_ms": wall_ms,
        "dist": dist,
    }


def classify(oracle: dict, engine: dict) -> dict:
    """Primary error class from observable A0 output only.

    Extraction correctness is not observable through A0's public surface
    (it returns no facts), so no item is labeled 'extraction' here. That
    needs the fact-level probe planned for the proof phase.
    """
    status = oracle["status"]
    answer = oracle.get("answer")
    pred = engine["pred"]
    outcome = engine["outcome"]
    if status == "proven":
        if pred == answer:
            return {"correct": True, "primary": "correct"}
        if outcome == "abstain":
            return {"correct": False, "primary": "no_proof_then_abstain"}
        if outcome == "verify":
            return {"correct": False, "primary": "delegated_verify"}
        return {"correct": False, "primary": "wrong_accept"}
    if outcome == "accept":
        tied = oracle.get("answers") or []
        if pred in tied:
            return {"correct": False, "primary": "accepted_ambiguous"}
        return {"correct": False, "primary": "false_acceptance"}
    if outcome == "abstain":
        return {"correct": None, "primary": "appropriate_abstain"}
    if outcome == "verify":
        return {"correct": None, "primary": "delegated_on_ambiguous"}
    return {"correct": None, "primary": f"other_{outcome}"}


def summarize(rows: list[dict]) -> dict:
    def bucket(key):
        out: dict[str, dict[str, int]] = {}
        for row in rows:
            value = key(row)
            entry = out.setdefault(value, {"n": 0, "correct": 0, "wrong": 0, "neutral": 0})
            entry["n"] += 1
            verdict = row["classification"]["correct"]
            if verdict is True:
                entry["correct"] += 1
            elif verdict is False:
                entry["wrong"] += 1
            else:
                entry["neutral"] += 1
        return out

    primary: dict[str, int] = {}
    for row in rows:
        name = row["classification"]["primary"]
        primary[name] = primary.get(name, 0) + 1
    proven = [r for r in rows if r["oracle"]["status"] == "proven"]
    correct = sum(1 for r in proven if r["classification"]["correct"] is True)
    lat = sorted(r["engine"]["wall_ms"] for r in rows)
    return {
        "items": len(rows),
        "proven_items": len(proven),
        "proven_accuracy": correct / len(proven) if proven else None,
        "by_family": bucket(lambda r: r["family"]),
        "by_split": bucket(lambda r: r["split"]),
        "by_perturbation": bucket(lambda r: r["perturbation"]),
        "by_primary": primary,
        "latency_ms": {
            "p50": lat[len(lat) // 2],
            "p95": lat[int(len(lat) * 0.95)],
        },
        "determinism": {
            "items_compared": len(rows),
            "pred_match": sum(1 for r in rows if r["deterministic"]["pred_match"]),
        },
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", type=Path, required=True)
    ap.add_argument("--pilot", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--summary", type=Path, default=None)
    ap.add_argument("--port", type=int, default=8181)
    args = ap.parse_args()

    records = [json.loads(line) for line in args.pilot.read_text().splitlines() if line]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    cmd = [str(args.binary), "serve", "--bind", f"127.0.0.1:{args.port}"]
    with open(args.out.with_suffix(".server.log"), "wb") as log:
        proc = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT)
    rows = []
    try:
        wait_health(args.port, proc)
        for record in records:
            first = decide(args.port, record)
            replay = decide(args.port, record)
            oracle = {
                "status": record["expected"]["outcome"]["status"],
                **{
                    k: record["expected"]["outcome"][k]
                    for k in ("answer", "answers", "atom")
                    if k in record["expected"]["outcome"]
                },
            }
            row = {
                "id": record["id"],
                "family": record["family"],
                "split": record["split"],
                "perturbation": record["perturbation"]["kind"],
                "oracle": oracle,
                "engine": first,
                "deterministic": {
                    "pred_match": first["pred"] == replay["pred"],
                    "max_prob_delta": max(
                        (
                            abs(a["probability"] - b["probability"])
                            for a, b in zip(first["dist"], replay["dist"])
                        ),
                        default=0.0,
                    ),
                },
            }
            row["classification"] = classify(oracle, first)
            rows.append(row)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()

    with open(args.out, "w") as handle:
        for row in rows:
            handle.write(json.dumps(row) + "\n")
    summary = summarize(rows)
    if args.summary:
        args.summary.parent.mkdir(parents=True, exist_ok=True)
        args.summary.write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps({k: summary[k] for k in ("items", "proven_items", "proven_accuracy", "by_primary", "latency_ms", "determinism")}, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
