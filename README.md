# Get Started

## Dependencies

- Rust
- uv

## Build and Run

```sh
git clone https://github.com/lhz07/nlp.git
cd nlp
cargo build --release
./target/release/nlp build scifact
./target/release/nlp test scifact test.tsv
cd evaluate
uv run main.py ../scifact/qrels/test.tsv
```

# 已知问题

## trec-covid 的 MRR 分数很高，但 Recall 很低

- qrels 标注不完整，大量相关文档没有被标注;
- BM25 缺失语义匹配，检索 query 50 的时候, 3vjj5m3s 里面提到的是 “COVID-19”，但搜索词是 “SARS-CoV-2”;
- 文档重复，检索 query 50 的时候，Top-10 里有三个 id 不同，但内容完全相同的未标注或不相关文档。
