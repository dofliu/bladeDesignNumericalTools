# WTSim 開發日誌

> 最新的在最上面。每筆:日期時間(台北)、PR、做了什麼、驗證結果、已知限制、下一步。

## 2026-12-13 — 專案啟動(互動工作階段)

- 完成市場研究(`docs/RESEARCH.md`)、認證與 V&V 策略(`docs/CERTIFICATION_VV.md`)、架構(`docs/ARCHITECTURE.md`)、需求(`docs/REQUIREMENTS.md`)、路線圖(`docs/ROADMAP.md`)、排程規則(`docs/AUTOPILOT.md`)。
- 建立 Rust workspace:`wts-io`(OpenFAST `.out`/`.outb` 讀寫,8 個單元測試)、`wts-vv`(V&V 執行器與報告)。
- V&V:VV-IO-001 PASS — 讀取 OpenFAST r-test `5MW_Land_DLL_WTurb.outb`(FileID 3、42 通道、9601 步),時間軸與 `.fst` 的 TMax 60 s / DT 0.00625 s 一致;轉速平均 12.08 rpm、輪轂風速平均 12.94 m/s。
- `scripts/verify.sh` 全綠(fmt、clippy -D warnings、test、refdata、V&V)。
- 下一步:ROADMAP 0.4 座標系文件。
