**VIBE REPO WARNING**

# Campaign for North Africa archive and Rust engine

**Campaign work is paused.** The [handoff](docs/handoff.md) shows how to replay the opening, where play stops and how to recover the unfinished work after an explicit restart.

This repository preserves a [192-page scan](source/CampaignNorthAfrica.pdf) and the evidence used to transcribe its rules, charts, forms, counters and maps. **G0 archive integrity was accepted. G1 verification remains open.** After restart, headless Rust development and mechanic tests can proceed alongside source review. Gameplay visualization is a separate G3 milestone. Competitive bots require whole-game conformance, privacy and reliability. See the [work queue and decisions](docs/backlog.md).

The engine targets only the [full §64 campaign](docs/backlog.md#campaign-scope) from the Italian opening at Game-Turn 1, Stage 1 through Game-Turn 111, Stage 3 or earlier victory. The campaign combines Land, Air and detailed Logistics under [§48](data/rulebook/rulebook.md#rule-48-0). §§64.3–4 import setup and initiative from §60. Other openings, standalone scenarios and abstract modes remain in the archive and existing component tests only.

**Read the combined rulebook** in [Markdown](data/rulebook/rulebook.md), [plain text](data/rulebook/rulebook.txt) or [JSON Lines](data/rulebook/blocks.jsonl). The initial S02 extraction covers PDF pages 1–90 and all 65 sections. All 1,765 indexed anchors have full text and draft summaries. The [11 brief reviews](data/rule-briefs/reviews/) cover all summaries. The [existing rule annotations](data/evidence/coverage.json) preserve earlier readings and disputes. New structured extraction focuses on charts and tables. See the [rulebook guide](docs/rulebook.md) for queries and source spans.

Start at the [task router](docs/index.md) for one case, cell, piece or field. The [extraction workflow](ingestion/README.md) traces inputs to outputs, and the [source register](ingestion/sources.md) distinguishes print, later corrections and outside comparisons.

| Area | Start here |
|---|---|
| [Ingestion](ingestion/README.md) | Extract scans, rebuild indexes and verify the archive |
| [Game](game/README.md) | Read the [split reading copies](game/rules.md), [chart directory](docs/charts.md), map and paper records |
| [Visualization](visualization/README.md) | Compare [pieces and joins](visualization/review.html), [maps](visualization/map-review.html) or [forms](visualization/review-logs.html) offline |
| [Engine](engine/README.md) | Build and test headless mechanics. See the [first movement segment](engine/engine.md#first-movement-segment). |
| [Strategy view](prototype/strategy-view/README.md) | Exploratory 3D map and replay prototype with seat views and a decision panel. Outside the G3 plan. |

The original [source](source/), [data](data/) and [assets](assets/) keep stable paths for citations and digest checks. The [campaign package](campaign/__init__.py) keeps the existing module commands available from the repository root.

## Work on one mechanic

After restart, the lead reserves assignments in the [engine work table](docs/engine-work.md). Give implementers, blind outcome designers, independent reviewers and practice bot authors only the relevant extracted rules, corrections, chart cells and data. Withhold proposed results, code and tests during blind design. Write Rust tests for the printed examples, limits and rejected orders. Record unresolved interpretations in the [ambiguity register](docs/ambiguities.md). After the implementer reports what passed and the limits of the claim, [fresh reviewers](docs/review-assignments.md#review-a-rust-mechanic) check test coverage and validity. A mechanic can be implemented without a JSON transcription of its prose.

Run the [headless Rust tests](engine/README.md) from the repository root with `cargo test --manifest-path engine/Cargo.toml --locked --offline`.

## Verify a checkout

Full archive verification requires the original scan, a **134,328,922-byte PDF stored with Git LFS**. Routine text lookup and headless mechanic work use the extracted records. Install [Git LFS](https://git-lfs.com/) and run `git lfs install` before cloning. In an existing checkout, run `git lfs pull` from the repository root to download the scan. Keep the full PDF with an offline archive intended for verification or rebuilds. A Git archive may contain only a small pointer file.

The [commit map](docs/lfs-commit-map.csv) translates the original commit IDs in review notes to the published Git history. The scan bytes are unchanged. The expected SHA-256 is `836c14949c4fef1b066043e19a570256b22598d8ae2948d26844b949f53b60a5`.

Run from the repository root using Python 3.11 or later and uv. Only the setup step needs a package source or populated local cache.

```sh
uv sync --frozen
.venv/bin/python -m campaign.verify
.venv/bin/python -m unittest discover -s tests
```

The verifier checks the source digest, page ranges, OCR checksums, rule and chart page references, log and counter inventories, all 385 full-resolution tile dimensions, five previews, terrain rows and named locations. The tests also exercise seams, SVG coverage, counter pairing and log entry history. These checks establish file integrity and consistency. Independent source review remains necessary for semantic accuracy.

## Read one record

```sh
.venv/bin/python -m campaign.lookup rule 8.31
.venv/bin/python -m campaign.lookup hex B4534 --json
.venv/bin/python -m campaign.evidence show rule-8-31
```

Check the extracted case, its continuation and amendments. Follow the [evidence policy](docs/index.md#choose-evidence-first) for a specific omission, suspected transcription error or unresolved interpretation. Inspect only the relevant scan region and cite the trigger and location. [Primary chart, map or asset capture and explicit fidelity checks](docs/review-assignments.md#blind-source-capture) are separate assignments with the same region limit.

## Rebuild the archive

Follow the [ordered commands](ingestion/README.md#rebuild-the-archive) in a clean checkout. Preserve manual inputs, OCR and prior reviews.
