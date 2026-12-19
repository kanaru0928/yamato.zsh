window.BENCHMARK_DATA = {
  "lastUpdate": 1797697857775,
  "repoUrl": "https://github.com/kanaru0928/yamato.zsh",
  "entries": {
    "Prompt": [
      {
        "commit": {
          "author": {
            "email": "kanaru0928@gmail.com",
            "name": "Kanaru Azuma",
            "username": "kanaru0928"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "037fb89f8753b022154b18744266f2216cbef0a0",
          "message": "Merge pull request #45 from kanaru0928/ci/benchmark\n\nci: ベンチマークを実行し、github-action-benchmark で推移を記録する",
          "timestamp": "2026-12-19T22:16:45+09:00",
          "tree_id": "64cfc0461074f23d7bf0ee6304adaec529438048",
          "url": "https://github.com/kanaru0928/yamato.zsh/commit/037fb89f8753b022154b18744266f2216cbef0a0"
        },
        "date": 1797697857431,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "first arrow p50",
            "value": 5.033,
            "unit": "ms"
          },
          {
            "name": "first arrow p95",
            "value": 5.316,
            "unit": "ms"
          },
          {
            "name": "key echo p50",
            "value": 1.327,
            "unit": "ms"
          },
          {
            "name": "key echo p95",
            "value": 1.414,
            "unit": "ms"
          },
          {
            "name": "git + rust p50",
            "value": 18.484,
            "unit": "ms"
          },
          {
            "name": "git + rust p95",
            "value": 22.963,
            "unit": "ms"
          },
          {
            "name": "100 empty enters p50",
            "value": 34.975,
            "unit": "ms"
          },
          {
            "name": "100 empty enters p95",
            "value": 37.829,
            "unit": "ms"
          },
          {
            "name": "first arrow without config p50",
            "value": 4.711,
            "unit": "ms"
          },
          {
            "name": "first arrow without config p95",
            "value": 4.936,
            "unit": "ms"
          },
          {
            "name": "first arrow with config p50",
            "value": 4.831,
            "unit": "ms"
          },
          {
            "name": "first arrow with config p95",
            "value": 4.97,
            "unit": "ms"
          }
        ]
      }
    ]
  }
}