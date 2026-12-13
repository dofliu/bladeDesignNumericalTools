# WTSim V&V 報告

> 由 `cargo run -p wts-vv` 自動產生,請勿手動編輯。案例定義在 `vv/cases/`,
> 證據等級定義見 `docs/CERTIFICATION_VV.md`。

通過 1 / 1 個案例。

| 案例 | 標題 | 等級 | 需求 | 狀態 | 結果 |
|---|---|---|---|---|---|
| VV-IO-001 | 讀取 OpenFAST r-test 參考輸出:NREL 5MW 陸域紊流風(.outb) | L4 | REQ-IO-001, REQ-VV-002 | active | **PASS** |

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
