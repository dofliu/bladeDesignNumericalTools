# WTSim 開發路線圖

> 排程每次取**第一個未勾選**的步驟(`- [ ]`),做完勾選並在 `docs/LOG.md` 記錄。步驟太大就在原地拆成子步驟(縮排 `- [ ]`)。
> 每一步都要有:實作 + L1 單元測試 + 至少一個 V&V 案例(或說明為何此步不需要)+ `scripts/verify.sh` 全綠。
> 標「需使用者」的步驟跳過,改做下一個不相依的步驟,並在 LOG 提醒。

## 開發流程(每一步都走一次的 V 型流程)

```
需求(REQUIREMENTS.md 編號)──────────────────────────► V&V 案例(vv/cases)
   │                                                          ▲
理論(docs/theory/*.md:方程式 + 文獻)─────────────► L2 解析解 / L3 收斂 / L4 比對
   │                                                          ▲
實作(crates/*,doc comment 標 REQ 與方程式)──────► L1 單元測試
```

里程碑完成時:更新 `docs/REQUIREMENTS.md` 狀態、在 LOG 寫里程碑摘要(做了什麼、驗證到哪一級、已知限制)。

---

## M0 基礎建設

- [x] 0.1 Rust workspace、`scripts/verify.sh`(fmt / clippy -D warnings / test / refdata / V&V)
- [x] 0.2 `wts-io`:OpenFAST `.out` / `.outb`(FileID 1–4)讀寫 + 單元測試(REQ-IO-001)
- [x] 0.3 `wts-vv`:案例 TOML、執行器、`vv/REPORT.md` 產生;`fetch-refdata.sh` 固定 r-test 版本;VV-IO-001(REQ-VV-001/002)
- [x] 0.4 `docs/theory/coordinates.md`:WTSim 座標系定義(慣性、塔頂、機艙、輪轂、葉片、截面)與 OpenFAST / IEC 61400-13 對照
- [ ] 0.5 `wts-math`:插值(線性、PCHIP)+ 測試;Brent 求根(REQ-NUM-001、004)
- [ ] 0.6 `wts-math`:旋轉矩陣 / 座標轉換工具 + 正交性、組合、逆轉換測試(REQ-NUM-002)
- [ ] 0.7 `wts-math`:RK4、ABM4、廣義 α 積分器;V&V L3:以簡諧振子 / 阻尼振子量測收斂階數(REQ-NUM-003)
- [ ] 0.8 `wts-math`:可重現亂數產生器(自行實作已公開的演算法,例如 PCG 或 xoshiro,附官方測試向量)(REQ-NUM-005)
- [ ] 0.9 `wts-io`:OpenFAST 輸入檔解析器擴充(表格、列表、檔案路徑)— 能讀 NREL 5 MW 的 ElastoDyn / AeroDyn / 翼型檔(REQ-IO-002 第一部分)
- [ ] 0.10 WTSim 模型 schema v0(轉子、葉片分佈、翼型、塔架、機艙、傳動系)+ 由 OpenFAST 匯入 NREL 5 MW(REQ-IO-002、003)

## M1 穩態氣動(對應 AeroDyn 穩態 / WT_Perf / CCBlade)

- [ ] 1.1 `docs/theory/bem.md`:BEM 方程式、葉尖/輪轂損失、高誘導修正、單變數殘差法(Ning 2014)與文獻
- [ ] 1.2 `wts-airfoil`:極曲線結構、攻角插值、多表(Re/厚度)插值(REQ-AF-001)
- [ ] 1.3 `wts-airfoil`:Viterna 外插(REQ-AF-002);L2:與手算值比對
- [ ] 1.4 `wts-aero`:穩態 BEM 求解器(REQ-AERO-001);L2:無阻力、無損失時收斂到致動盤理論(a = 1/3 時 Cp = 16/27)
- [ ] 1.5 L4:NREL 5 MW 穩態 Cp / Ct / 截面誘導因子 vs OpenFAST(r-test 的 AeroDyn driver 案例或 NREL 報告公開值)— 先在 `fetch-refdata.sh` 加入對應案例
- [ ] 1.6 偏斜尾流修正(REQ-AERO-002);L4:偏航 30° 比對
- [ ] 1.7 3D 旋轉修正 Snel / Du-Selig(REQ-AF-003)
- [ ] 1.8 穩態性能表:Cp-λ-β、功率曲線、推力曲線(REQ-AERO-003);`wts-cli` 第一個子命令 `wtsim perf`
- [ ] 1.9 年發電量(REQ-POST-004);L2:Rayleigh 分佈解析積分比對
- [ ] 1.10 里程碑 M1 總結 + `docs/theory/bem.md` 定稿

## M2 風場(對應 InflowWind + TurbSim)

- [ ] 2.1 穩定風、冪次律/對數律風切、風向(REQ-WIND-001)
- [ ] 2.2 IEC 61400-1 等級、NTM/ETM、EWM(REQ-WIND-002);L2:與公開文獻(例如 TurbSim 使用手冊)列出的公式值比對;標「待核對標準條文」
- [ ] 2.3 IEC 確定性事件 EOG/EDC/ECD/EWS 時間序列(REQ-WIND-003)
- [ ] 2.4 Kaimal 譜 + 指數相干 Veers 法紊流產生(REQ-WIND-004);L2:統計驗證(標準差、PSD、相干函數)
- [ ] 2.5 `.bts` 讀寫(REQ-IO-004);L4:讀 r-test 的 TurbSim 檔
- [ ] 2.6 凍結紊流時空插值(REQ-WIND-006)
- [ ] 2.7 Mann 模型(REQ-WIND-005)
- [ ] 2.8 里程碑 M2 總結

## M3 小型風機簡化負載法(IEC 61400-2,差異化功能)

- [ ] 3.1 需使用者:提供 IEC 61400-2 簡化負載法條文核對(在 `docs/STANDARDS_CHECK.md` 記錄),排程先依公開文獻實作框架
- [ ] 3.2 簡化負載法框架:輸入(額定、轉速、葉片質量、重心位置…)→ 各負載情況 → 設計負載表(REQ-SLM-001)
- [ ] 3.3 以本 repo 既有葉片設計工具的小型風機為範例產出報告

## M4 結構動力(對應 ElastoDyn)

- [ ] 4.1 `docs/theory/structure.md`:自由度、Kane 方法、模態假設、離心剛化
- [ ] 4.2 剛性轉子 + 傳動系扭轉(REQ-STR-001);L2:兩慣量扭轉系統固有頻率解析解
- [ ] 4.3 由分佈性質計算模態形狀(REQ-STR-005);L2:均勻懸臂梁前 3 階頻率解析解;旋轉梁 Southwell 係數
- [ ] 4.4 塔架模態自由度(REQ-STR-002);L4:NREL 5 MW 塔架頻率 vs 公開值
- [ ] 4.5 葉片揮舞/擺振模態自由度(REQ-STR-003);L4:NREL 5 MW 葉片頻率 vs 公開值
- [ ] 4.6 整機運動學(REQ-STR-004),拆多步
- [ ] 4.7 里程碑 M4 總結

## M5 非定常氣動(對應 AeroDyn DBEMT / UA)

- [ ] 5.1 時域 BEM 準穩態入流(REQ-AERO-004)
- [ ] 5.2 DBEMT Øye 動態入流(REQ-AERO-005);L2:步階槳距的時間常數
- [ ] 5.3 附著流非定常氣動(指數近似 Wagner 函數);L2:與 Theodorsen 解析頻率響應比對
- [ ] 5.4 Beddoes-Leishman 動態失速(REQ-AERO-006);L5:公開的振盪翼型實驗資料(需確認授權與取得方式)
- [ ] 5.5 塔影與塔架負載(REQ-AERO-007)
- [ ] 5.6 里程碑 M5 總結

## M6 控制與電氣(對應 ServoDyn)

- [ ] 6.1 內建變速變槳控制器(REQ-CTRL-001)
- [ ] 6.2 DISCON 介面(REQ-CTRL-002):`libloading` + 集中管理的 `unsafe` FFI;測試用 PyPI `rosco` wheel 的 `libdiscon.so`
- [ ] 6.3 槳距致動器、偏航、煞車(REQ-CTRL-003)
- [ ] 6.4 故障事件(REQ-CTRL-004)

## M7 耦合時域求解(對應 OpenFAST glue code)

- [ ] 7.1 模組框架 trait 與鬆耦合求解器(REQ-SOL-001)
- [ ] 7.2 配平初始條件(REQ-SOL-002)
- [ ] 7.3 L4:r-test 陸域 NREL 5 MW 穩定風案例時域統計比對
- [ ] 7.4 L4:r-test `5MW_Land_DLL_WTurb` 紊流案例(同一風檔)統計與 DEL 比對
- [ ] 7.5 效能量測與最佳化(REQ-SOL-003)
- [ ] 7.6 里程碑 M7 總結:第一個完整陸域風機 code-to-code 報告

## M8 負載分析(對應 Bladed 後處理 / MLife)

- [ ] 8.1 統計與 PSD(REQ-POST-001)
- [ ] 8.2 雨流計數與 DEL(REQ-POST-002);L2:ASTM E1049 範例
- [ ] 8.3 極值負載表(REQ-POST-003)
- [ ] 8.4 Markov / LDD(REQ-POST-005)
- [ ] 8.5 DLC 產生器(REQ-DLC-001)、平行批次(REQ-DLC-002)、壽命加權(REQ-DLC-003)
- [ ] 8.6 里程碑 M8 總結:NREL 5 MW 簡化 DLC 組負載報告

## M9 線性化(對應 OpenFAST 線性化 / Bladed Campbell)

- [ ] 9.1 數值線性化(REQ-LIN-001)
- [ ] 9.2 MBC3 與 Campbell 圖(REQ-LIN-002);L4:r-test 線性化案例

## M10 幾何精確梁(對應 BeamDyn)

- [ ] 10.1 GEBT 靜態;L2:大變形懸臂梁解析解
- [ ] 10.2 GEBT 動態與耦合(REQ-STR-006)

## M11 離岸(對應 HydroDyn / SubDyn / MoorDyn)

- [ ] 11.1 波浪運動學(REQ-OFF-001)
- [ ] 11.2 Morison(REQ-OFF-002)、單樁(REQ-OFF-003);L4:OC3 單樁
- [ ] 11.3 繫泊(REQ-OFF-004);L2:懸鏈線解析解
- [ ] 11.4 浮式平台(REQ-OFF-005);L4:OC3 Hywind spar

## M12 確認與認證準備

- [ ] 12.1 L5:NREL Phase VI(UAE)公開資料比對(需確認資料取得)
- [ ] 12.2 IEC PAS 61400-60 格式驗證報告產生器(REQ-VV-003)
- [ ] 12.3 理論手冊彙整(REQ-VV-004)、使用手冊
- [ ] 12.4 需使用者:原型機量測(IEC 61400-13 / 12-1)、洽詢認證機構評估
- [ ] 12.5 v1.0 發佈候選:封存 V&V 報告

## M13 介面與擴充

- [ ] 13.1 Python API(PyO3)
- [ ] 13.2 WASM 網頁檢視器(沿用 repo 既有前端經驗)
- [ ] 13.3 地震、自由渦尾流、風場尾流等進階功能(依需求排序)
