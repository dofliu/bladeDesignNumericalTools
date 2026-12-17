# WTSim — 風力機氣動彈性模擬平台

目標:自行開發一套物理模型與 DNV Bladed、NREL OpenFAST 同級的風力機設計模擬分析軟體,
並以可追溯的驗證與確認(V&V)證據,讓計算結果達到認證機構可接受的公信力。用於風力機設計開發前期的模擬分析。

> 狀態:M0 基礎建設中。目前有 I/O、V&V 框架與數值基礎(插值、求根、旋轉矩陣與座標轉換鏈),**尚無可用於設計的物理模型**。

## 文件

| 文件 | 內容 |
|---|---|
| [docs/RESEARCH.md](docs/RESEARCH.md) | Bladed 與 OpenFAST 功能模組、物理模型、認證脈絡研究 |
| [docs/CERTIFICATION_VV.md](docs/CERTIFICATION_VV.md) | 「認證等級」的意義、依據標準、證據等級 L0–L6、驗收判準、可追溯性 |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | 技術選擇(Rust)、crate 結構、模組框架、座標與單位 |
| [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md) | 需求規格(編號、狀態、對應 V&V 案例)|
| [docs/ROADMAP.md](docs/ROADMAP.md) | 開發流程與里程碑 M0–M13 |
| [docs/AUTOPILOT.md](docs/AUTOPILOT.md) | 每日兩次自動開發排程的規則 |
| [docs/theory/](docs/theory/) | 理論文件(方程式、假設、文獻出處);目前:[座標系](docs/theory/coordinates.md)、[插值與求根](docs/theory/numerics.md) |
| [docs/LOG.md](docs/LOG.md) | 開發日誌 |
| [vv/REPORT.md](vv/REPORT.md) | 自動產生的 V&V 報告 |

## 指令

```bash
cd wtsim
scripts/verify.sh            # 合併前驗證閘門:fmt、clippy、test、下載參考資料、V&V
cargo test --workspace       # 只跑單元測試
cargo run -p wts-vv          # 只跑 V&V 案例,更新 vv/REPORT.md
```

## 授權與參考資料

程式碼採 MIT(與本 repo 相同)。V&V 使用的 OpenFAST r-test 基準解(Apache-2.0)只在執行時下載到 `refdata/`,不進 repo;WTSim 不含 OpenFAST 或其他軟體的原始碼。
