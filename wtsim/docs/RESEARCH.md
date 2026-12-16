# 市場軟體研究:DNV Bladed 與 NREL OpenFAST

> 研究日期 2026-12-13。目的:了解兩套業界主流風力機氣動彈性(aeroelastic)模擬軟體的功能模組、物理模型、驗證與認證脈絡,作為 WTSim 的功能規格依據。
> 標「已查證」的項目有附來源;其餘為公開文獻與業界常識的整理,實作前要再對照原始文獻(理論手冊、論文)確認。

## 1. 總覽

| 項目 | DNV Bladed | NREL OpenFAST |
|---|---|---|
| 來源 | Garrad Hassan 於 1990 年代開發(GH Bladed)→ GL Garrad Hassan → DNV GL → DNV | 美國 NREL;FAST(1990 年代)→ FAST v8 模組化框架 → 2017 起 OpenFAST 開源 |
| 授權 | 商業授權(Bladed 5 改為 token 計量授權)| Apache-2.0 開源 |
| 主要語言 / 介面 | Windows GUI + 計算核心 dtbladed;Project / Batch API;Bladed 5 改 JSON 輸入與 Python API | Fortran 2003 核心 + 文字輸入檔;Python 工具(pyOpenFAST、openfast_toolbox)|
| 最新版本(已查證)| 4.18(2025-09:64 位元計算核心、Campbell 圖與線性化升級、Sesam 浮式整合);Bladed 5 beta(2025-10)| v4.x(4.0 加入大角度平台偏航、Simplified-ElastoDyn、AeroDisk;4.1 MoorDyn 直連 SeaState、矩形構件、VIV;4.2 波浪運動學三次插值),Zenodo 上已有 v5.0(結構模組隱式緊耦合、單一支撐結構多轉子)|
| 認證脈絡(已查證)| GL 曾驗證 Bladed 可用於設計與認證的負載計算(GL Garrad Hassan 新聞稿,屬廠商自述)| NREL 與 GL WindEnergie 進行程式比對後,GL 聲明製造商可用 NREL 程式做陸域風機認證(2000 年代 NREL 報告);r-test 回歸測試最初取自 GL 認證流程(舊稱 FAST v8 CertTests)|

## 2. DNV Bladed

### 2.1 授權模組(已查證,DNV Knowledge Centre)

| 模組 | 內容 |
|---|---|
| Base(所有授權皆含)| GUI、穩態計算、模態分析、時域模擬、紊流風場、波浪、後處理、Batch 批次執行、Project/Batch API;4.17 起 Campbell 圖併入 Base(取代已停售的 Blade Stability 模組)|
| Control | 產生線性狀態空間模型供控制器設計;LIDAR 前饋控制 |
| Seismic | 產生地震並納入時域模擬(陸域、固定式離岸)|
| Offshore Support Structure | 多構件(jacket 等)與浮式支撐結構 |
| Advanced Hydrodynamics | 以邊界元素法(BEM)處理大型支撐結構的繞射與輻射 |
| Hardware Test | 真實控制器與即時 Bladed 模擬對接(硬體迴路測試 HIL)|
| 已停售 | Advanced Pitch Actuator Interface、Advanced Transmission Interface、Blade Stability |

### 2.2 物理模型(依 Bladed 理論手冊與公開資料整理)

- **轉子氣動**:葉片元素動量理論(BEM)為基礎,加上兩個非定常延伸:尾流動態(dynamic wake / dynamic inflow)與動態失速(失速遲滯模型,手冊已查證);葉尖/輪轂損失、偏斜尾流修正、塔影(位勢流/經驗模型)。DNV FAQ 建議停機或怠速時使用 IAG 動態失速模型(已查證);4.13 起極曲線斜率改用「線性擬合斜率」(已查證)。較新版本另有渦線(vortex line)尾流模型 — 待查證版本與細節。
- **結構動力**:4.0 起採多體動力學(multibody),葉片與塔架可用模態縮減或有限元素;傳動系、發電機、槳距致動器、偏航系統動態。
- **控制**:外部控制器 DLL(Bladed 式「swap array」介面,業界標準;OpenFAST ServoDyn 也支援同一介面)、內建控制器、線性化模型(Control 模組)、LIDAR 前饋。
- **風場**:Kaimal / von Kármán / Mann 三維紊流;IEC 61400-1 確定性事件(EOG 極端陣風、EDC 風向變化、ECD 相干陣風+風向變化、EWS 風切);風切與塔影。
- **水動力 / 離岸**:Morison 方程、線性 Airy 與流函數波、JONSWAP / Pierson-Moskowitz 譜、受限波(NewWave)、海流;Advanced Hydrodynamics 匯入繞射輻射係數;繫泊纜(準靜態與動態);浮式平台。
- **其他**:地震、Campbell 圖與穩定性、硬體迴路。
- **後處理**:基本統計、頻譜(PSD)、雨流計數、疲勞等效負載(DEL)、Markov 矩陣、負載持續分佈(LDD)、極值負載表(含安全係數組合)、功率曲線與年發電量。

### 2.3 Bladed 5(已查證,DNV 產品頁)

模組化組裝樹(可建任意風機架構)、自我驗證的 JSON schema(模擬前抓輸入錯誤)、Python API(產生輸入、執行、自動化流程)、大規模批次、標準化輸入輸出、token 授權。物理模型細節官方頁面未列出。

**對 WTSim 的啟示**:新一代工具的方向是「結構化 JSON 輸入 + schema 驗證 + Python API + 大量批次」,WTSim 一開始就採用同樣方向,不必背負舊格式包袱。

## 3. NREL OpenFAST

### 3.1 模組(glue code 串接,各模組可單獨驅動)

| 模組 | 內容 |
|---|---|
| InflowWind | 均勻風、TurbSim 全場紊流(.bts)、Bladed 格式(.wnd)、HAWC 格式、LIDAR 模擬 |
| AeroDyn(v15+)| BEM(Prandtl 葉尖/輪轂損失、Pitt-Peters 偏斜尾流修正,已查證)、動態 BEM(DBEMT,兩種 Øye 動態入流版本,已查證)、非定常氣動 UA(Beddoes-Leishman 系列、HGM、Øye 等)、塔影/塔架阻力、OLAF 自由渦尾流、AeroAcoustics 氣動噪音 |
| AeroDisk / Simplified-ElastoDyn(v4)| 剛性轉子盤 + 簡化結構,用於降階與快速研究 |
| ElastoDyn | Kane 方法推導的降階結構:葉片揮舞 2 模態 + 擺振 1 模態、塔架前後/側向各 2 模態、傳動系扭轉、平台 6 自由度等(最多約 24 DOF)|
| BeamDyn | 幾何精確梁理論(GEBT)+ Legendre 譜有限元,處理大變形與彎扭耦合葉片 |
| ServoDyn | 槳距、發電機轉矩、偏航、高速軸煞車;Bladed 式 DLL 介面;結構控制 StC(TMD)|
| HydroDyn / SeaState | 位勢流(WAMIT 一階、二階)、Morison 條帶理論;SeaState 負責波浪運動學 |
| SubDyn | 線性有限元 + Craig-Bampton 降階的底部結構(monopile、jacket)|
| MoorDyn / MAP++ / FEAMooring | 集中質量動態繫泊 / 準靜態繫泊 / 有限元繫泊 |
| ExtPtfm、IceFloe、IceDyn | 外部平台超元素、海冰負載 |
| 線性化 | 對操作點線性化、MBC3 多葉座標轉換、Campbell 圖 |

周邊工具:TurbSim(紊流產生)、FAST.Farm(風場尾流)、ROSCO(參考控制器,以 DISCON 介面提供)、MLife / pCrunch(疲勞與統計後處理)、BModes(模態)、WEIS / WISDEM(多學科最佳化)。

### 3.2 驗證體系

- **r-test 回歸測試**(已查證):輸入檔、基準解(「gold standards」)與風機模型,分系統級(glue-codes)與模組級;最初取自 GL 認證流程(FAST v8 CertTests);只支援雙精度。WTSim 已用它當第一個 code-to-code 參考資料來源(見 `vv/cases/VV-IO-001.toml`)。
- **IEA Wind Task 30(OC3–OC6)**:離岸風機國際程式比對與程式對實驗比對。
- **實測驗證文獻**:例如 FAST v8 對 2.3 MW 風機的驗證與 code-to-code 比對(Wind Energy Science 2017)。
- **參考風機**:NREL 5 MW、IEA 3.4 MW、IEA 10 MW、IEA 15 MW、IEA 22 MW 等,都有公開的 OpenFAST 模型。

## 4. 認證與標準脈絡

| 文件 | 與本專案的關係 |
|---|---|
| IEC 61400-1 Ed.4(2019),Ed.4.1 合併版(2025-12,已查證)| 設計要求:外部條件、設計負載情況(DLC 1.1–8.x)、安全係數、負載計算方法;要求負載計算模型經過驗證 |
| IEC 61400-2 | 小型風機:含**簡化負載計算法**,對研究室熟悉的小型風機是最快能產出認證用數值的路徑 |
| IEC 61400-3-1 / TS 61400-3-2 | 固定式 / 浮式離岸風機 |
| IEC 61400-5 | 葉片設計 |
| IEC 61400-13 | 機械負載量測 — 實測驗證模擬負載的依據 |
| IEC 61400-12-1 | 功率性能量測 — 驗證功率曲線 |
| **IEC PAS 61400-60:2026**(2026-10-06,已查證)| 「計算模型的驗證(validation)」:適用既有與未來模型及其更新;不規定精度門檻,而是要求透明地呈現模型在預期用途(有量測涵蓋)與外推預測能力上的表現;補充 IEC 61400-1:2019、61400-5、61400-27-2、IECRE OD-501 的模型驗證要求。**WTSim 的驗證報告格式應直接對齊這份文件** |
| DNV-ST-0437(2024-05,已查證)| 負載與場址條件,補充 IEC 61400-1 Ed.4 與 61400-3-1 |
| IECRE OD-501 | 型式認證(取代已撤銷的 IEC 61400-22)|

**重點**:IEC 體系認證的是「風機設計」而不是「軟體」。認證機構接受的是「以經過驗證的工具算出的負載」。軟體取得公信力有三條路,後面都要走:

1. 認證機構對軟體做評估或出具聲明(Bladed、FAST 都走過,當年是 GL)
2. 系統化的 code-to-code 比對(r-test、OC3–OC6、IEA 參考風機)
3. 依 IEC PAS 61400-60 做 code-to-measurement 驗證(公開資料集與自家原型機依 IEC 61400-13 / 12-1 的量測)

詳細策略見 `docs/CERTIFICATION_VV.md`。

## 5. WTSim 功能對照(要做到的範圍)

| 功能領域 | Bladed | OpenFAST | WTSim 規劃階段 |
|---|---|---|---|
| 翼型極曲線處理、3D 修正、外插 | ✓ | ✓(AirfoilInfo)| M1 |
| 穩態 BEM、功率曲線、Cp-λ | ✓ | ✓(AeroDyn driver)| M1 |
| 風場:風切、IEC 確定性事件、Kaimal/Mann 紊流 | ✓ | ✓(InflowWind + TurbSim)| M2 |
| 小型風機簡化負載法(IEC 61400-2)| — | — | M3(差異化功能)|
| 結構:模態降階(塔架、葉片、傳動系)| ✓ | ✓(ElastoDyn)| M4 |
| 非定常氣動:動態入流、動態失速 | ✓ | ✓(DBEMT、UA)| M5 |
| 控制:內建控制器、Bladed 式 DLL | ✓ | ✓(ServoDyn)| M6 |
| 耦合時域求解 | ✓ | ✓(glue code)| M7 |
| 負載後處理:雨流、DEL、極值、DLC 批次 | ✓ | 部分(MLife/pCrunch)| M8 |
| 線性化、Campbell 圖、MBC3 | ✓ | ✓ | M9 |
| 幾何精確梁(大變形葉片)| ✓(多體 FE)| ✓(BeamDyn)| M10 |
| 離岸:波浪、Morison、繫泊、浮式 | ✓ | ✓ | M11 |
| 地震、HIL、自由渦尾流、風場尾流 | ✓(部分)| ✓(部分)| M13 以後 |

## 參考來源

- DNV Bladed 模組說明:<https://mysoftware.dnv.com/knowledge-centre/bladed/help-library/licensing-and-modules/modules>
- DNV Bladed 5:<https://www.dnv.com/services/bladed-5/>
- DNV Bladed 新聞(4.18、Bladed 5 beta):<https://mysoftware.dnv.com/knowledge-centre/bladed/news>
- DNV Bladed 氣動 FAQ:<https://mysoftware.dnv.com/knowledge-centre/bladed/faqs/aerodynamics>
- Bladed Theory Manual v4.3(第三方轉載):<https://www.scribd.com/document/660804364/Theory-Manual>
- OpenFAST v4.0.0:<https://zenodo.org/records/14553563>;v4.1.2:<https://zenodo.org/records/16755336>;v4.2.0:<https://zenodo.org/records/18395218>;v5.0.0:<https://zenodo.org/records/15178504/latest>
- AeroDyn 理論:<https://openfast.readthedocs.io/en/dev/source/user/aerodyn/theory.html>
- OpenFAST 回歸測試:<https://openfast.readthedocs.io/en/dev/source/testing/regression_test.html>;r-test:<https://github.com/OpenFAST/r-test>
- NREL 與 GL 程式比對報告(2000 年代):<https://webarchive.library.unt.edu/eot2008/20081106014302/http:/www.nrel.gov/wind/pdfs/39113.pdf>
- FAST v8 驗證(WES 2017):<https://wes.copernicus.org/articles/2/443/2017/wes-2-443-2017-metrics.html>
- IEC PAS 61400-60:2026:<https://webstore.iec.ch/en/publication/87993>
- IEC 61400-1 Ed.4.1 預覽:<https://www.vde-verlag.de/iec-normen/preview-pdf/info_iec61400-1{ed4.1}en.pdf>
- DNV-ST-0437:<https://www.dnv.com/energy/standards-guidelines/dnv-st-0437-loads-and-site-conditions-for-wind-turbines>
