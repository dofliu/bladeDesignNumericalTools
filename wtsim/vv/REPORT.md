# WTSim V&V 報告

> 由 `cargo run -p wts-vv` 自動產生,請勿手動編輯。案例定義在 `vv/cases/`,
> 證據等級定義見 `docs/CERTIFICATION_VV.md`。

通過 2 / 2 個案例。

| 案例 | 標題 | 等級 | 需求 | 狀態 | 結果 |
|---|---|---|---|---|---|
| VV-CS-001 | 座標系與正負號慣例:以 OpenFAST r-test 輸出確認(NREL 5MW 陸域紊流風) | L4 | REQ-NUM-002, REQ-IO-005 | active | **PASS** |
| VV-IO-001 | 讀取 OpenFAST r-test 參考輸出:NREL 5MW 陸域紊流風(.outb) | L4 | REQ-IO-001, REQ-VV-002 | active | **PASS** |

## VV-CS-001 — 座標系與正負號慣例:以 OpenFAST r-test 輸出確認(NREL 5MW 陸域紊流風)

- 結果:**PASS**(狀態 `active`)
- 參考來源:OpenFAST r-test @ dd5feaa, glue-codes/openfast/5MW_Land_DLL_WTurb(Apache-2.0)
- 說明:WTSim 採用與 OpenFAST 相同的座標系定義(docs/theory/coordinates.md),code-to-code 比對才不需要翻轉正負號。
本案例只用參考輸出本身確認文件中會被後續模組依賴的慣例:(C-4) 方位角以轉速遞增、(C-5) 高速軸 = 齒輪比 × 低速軸,
以及 §5 由座標方向推得的平均值符號(正推力下塔頂前後位移、葉根揮舞彎矩、轉子轉矩為正)。
判準:方位角運動學 1e-6(.outb FileID 3 為未壓縮 float64,依第 4 節 L2 等級的數值判準;實際差異約 1e-14);
齒輪比 1e-3(傳動系扭轉自由度開啟 DrTrDOF = True,GenSpeed 含扭轉角速率,60 s 平均下其貢獻約 1e-4 量級,
故以 1e-3 判斷「高速軸 = 齒輪比 × 低速軸」的慣例,而非解析等式)。

| 量 | 本程式 | 參考 | 判準 | 通過 |
|---|---|---|---|---|
| 方位角總增量 ψ(T)−ψ(0) (deg) | 4347.467 | ∫6·RotSpeed dt = 4347.467 | 相對差 5.86e-15 ≤ 1e-6 | 是 |
| mean(GenSpeed)/mean(RotSpeed) | 96.9941 | GBRatio = 97 | 相對差 6.04e-5 ≤ 1e-3 | 是 |
| RootMyb1 平均值符號 | 8126.7752 | + | 平均值為 + | 是 |
| RotTorq 平均值符號 | 4070.5081 | + | 平均值為 + | 是 |
| TTDspFA 平均值符號 | 0.3292 | + | 平均值為 + | 是 |

## VV-IO-001 — 讀取 OpenFAST r-test 參考輸出:NREL 5MW 陸域紊流風(.outb)

- 結果:**PASS**(狀態 `active`)
- 參考來源:OpenFAST r-test @ dd5feaa, glue-codes/openfast/5MW_Land_DLL_WTurb(Apache-2.0)
- 說明:確認二進位讀取器能正確解碼 OpenFAST 實際輸出(FileID 3),時間軸與 .fst 的 TMax/DT 一致、
必要通道齊全、數值有限,且轉速/風速平均值落在物理合理區間。之後所有 code-to-code 比對都以此讀取器為基礎。

| 量 | 本程式 | 參考 | 判準 | 通過 |
|---|---|---|---|---|
| 起始時間 (s) | 0 | 0 | \|Δ\| ≤ 1e-9 | 是 |
| 時間步長與 DT_Out 最大差 (s) | 5.685e-15 | DT_Out = 0.00625 | ≤ 1e-9 | 是 |
| 結束時間 (s) | 60 | 60 | \|Δ\| ≤ 1e-9 | 是 |
| 時間步數 | 9601 | 9601 | 相等 | 是 |
| 通道數(含時間) | 42 | 42 | 相等 | 是 |
| 必要通道缺少數 | 0 | 0 | = 0 | 是 |
| 非有限值個數 | 0 | 0 | = 0 | 是 |
| RotSpeed 平均值(合理性) | 12.0763 | [10, 13] | 落在區間內 | 是 |
| Wind1VelX 平均值(合理性) | 12.9361 | [8, 16] | 落在區間內 | 是 |
