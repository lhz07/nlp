import csv
import json
import sys
from pathlib import Path
from beir.retrieval.evaluation import EvaluateRetrieval


def load_qrels(path):
    qrels = {}

    with open(path, "r", encoding="utf-8") as f:
        reader = csv.DictReader(f, delimiter="\t")

        for row in reader:
            qid = str(row["query-id"])
            docid = str(row["corpus-id"])
            score = int(row["score"])

            if score <= 0:
                continue

            qrels.setdefault(qid, {})
            qrels[qid][docid] = score

    return qrels


def load_results(path):
    with open(path, "r", encoding="utf-8") as f:
        data = json.load(f)

    results = {}

    for qid, docs in data.items():
        results[str(qid)] = {
            str(docid): float(score)
            for docid, score in docs.items()
        }

    return results


def main():
    qrels = load_qrels(sys.argv[1])
    # qrels = load_qrels("../scifact/qrels/test.tsv")

    results = load_results("../result.json")

    k_values = [1, 3, 5, 10, 100, 1000]

    ndcg, map_scores, recall, precision = (
        EvaluateRetrieval.evaluate(
            qrels,
            results,
            k_values,
        )
    )

    mrr = EvaluateRetrieval.evaluate_custom(
        qrels,
        results,
        [10],
        metric="mrr",
    )

    print()
    print("========= NDCG =========")
    for k, value in ndcg.items():
        print(f" {k:14}\t{value:.4f}")

    print()
    print("========== MAP =========")
    for k, value in map_scores.items():
        print(f" {k:14}\t{value:.4f}")

    print()
    print("======== Recall ========")
    for k, value in recall.items():
        print(f" {k:14}\t{value:.4f}")

    print()
    print("====== Precision =======")
    for k, value in precision.items():
        print(f" {k:14}\t{value:.4f}")

    print()
    print("========= MRR =========")
    for k, value in mrr.items():
        print(f" {k:14}\t{value:.4f}")


if __name__ == "__main__":
    main()
