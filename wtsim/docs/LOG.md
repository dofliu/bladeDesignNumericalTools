# WTSim 開發日誌

> 最新的在最上面。每筆:日期時間(台北)、PR、做了什麼、驗證結果、已知限制、下一步。

## 2026-12-16 15:23 — ROADMAP 0.4 座標系文件(排程)

- 新增 `docs/theory/coordinates.md`:WTSim 內部採用與 OpenFAST(ElastoDyn/AeroDyn)相同的座標系(慣性 `i`、塔基 `t`、塔頂 `p`、機艙 `d`、主軸 `s`、方位角 `a`、輪轂 `h`、錐角 `c`、葉片 `b`、截面 `l`),方程式 C-1~C-5(方向餘弦矩陣組合、Rodrigues 旋轉、轉換鏈、方位角運動學、齒輪比),槳距/錐角/仰角/力矩正負號,以及 IEC 61400-13 / GL 對照表(標「待核對標準條文」)。
- `wts-vv` 新增 `outb_conventions` 檢查(3 個 L1 單元測試)與 V&V 案例 VV-CS-001(L4):以 r-test `5MW_Land_DLL_WTurb.outb` 確認文件中的慣例 — 方位角總增量 4347.467° 與 ∫6·RotSpeed dt 相對差 5.9e-15(判準 1e-6);mean(GenSpeed)/mean(RotSpeed) = 96.9941 vs GBRatio 97,相對差 6.0e-5(判準 1e-3,傳動系扭轉開啟);TTDspFA、RootMyb1、RotTorq 平均值皆為正。
- `scripts/verify.sh` 全綠:fmt、clippy、11 個單元測試、refdata、V&V 2/2 PASS。
- 已知限制:槳距與主軸仰角的旋轉軸正負號、負載通道的作用/反作用慣例尚未推導確認(分別排在 0.6 與 M4);第 6 節 IEC 對照需使用者以標準原文核對。
- 下一步:ROADMAP 0.5 `wts-math` 插值(線性、PCHIP)與 Brent 求根。

## 2026-12-13 — 專案啟動(互動工作階段)

- 完成市場研究(`docs/RESEARCH.md`)、認證與 V&V 策略(`docs/CERTIFICATION_VV.md`)、架構(`docs/ARCHITECTURE.md`)、需求(`docs/REQUIREMENTS.md`)、路線圖(`docs/ROADMAP.md`)、排程規則(`docs/AUTOPILOT.md`)。
- 建立 Rust workspace:`wts-io`(OpenFAST `.out`/`.outb` 讀寫,8 個單元測試)、`wts-vv`(V&V 執行器與報告)。
- V&V:VV-IO-001 PASS — 讀取 OpenFAST r-test `5MW_Land_DLL_WTurb.outb`(FileID 3、42 通道、9601 步),時間軸與 `.fst` 的 TMax 60 s / DT 0.00625 s 一致;轉速平均 12.08 rpm、輪轂風速平均 12.94 m/s。
- `scripts/verify.sh` 全綠(fmt、clippy -D warnings、test、refdata、V&V)。
- 下一步:ROADMAP 0.4 座標系文件。
