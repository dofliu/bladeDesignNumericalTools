# WTSim 系統架構

## 1. 技術選擇

| 決定 | 選擇 | 理由 |
|---|---|---|
| 核心語言 | **Rust**(stable,edition 2021)| 效能與 Fortran/C++ 同級(DLC 批次要跑上千個 10 分鐘模擬);記憶體安全、沒有未定義行為;`cargo test` 內建測試、`Cargo.lock` 可重現建置,對品質系統有利;可編譯成 WebAssembly(沿用本 repo 既有網頁工具的經驗做前端)與 Python 擴充(PyO3)|
| 數值型別 | 全部 f64 | 與 OpenFAST 雙精度回歸測試一致 |
| 相依套件 | 核心計算 crate 盡量只用 std;必要時選成熟套件(例:`nalgebra` 線性代數、`serde` 序列化),新增相依要在 PR 說明 | 減少第三方風險,方便審查 |
| 輸入格式 | WTSim 自有 JSON/YAML schema(有版本號、可做 schema 驗證)+ OpenFAST 輸入檔匯入器 | 對齊 Bladed 5 的結構化輸入方向;匯入 OpenFAST 才能直接用公開參考風機做比對 |
| 輸出格式 | OpenFAST 相容 `.out`/`.outb`(已完成讀寫)+ 之後加 HDF5 或 Parquet | 現成後處理工具可直接讀 |
| 控制器介面 | Bladed 式 DISCON(swap array)動態函式庫 | 業界標準;可直接用 ROSCO 等現成控制器(PyPI 的 `rosco` wheel 內含 `libdiscon.so`,可當測試對象)|
| 腳本 / UI | 第一階段 CLI;之後 Python API(PyO3)與網頁檢視器(WASM)| CLI 最容易做自動測試;UI 不影響數值核心 |

## 2. Workspace 結構(規劃,`[x]` 為已建立)

```
wtsim/
  Cargo.toml                 workspace
  crates/
    [x] wts-io               OpenFAST 相容輸出讀寫、輸入檔解析、(之後)WTSim schema 與 OpenFAST 匯入器
    [x] wts-vv               V&V 執行器:vv/cases/*.toml → vv/REPORT.md
    [ ] wts-math             插值、座標轉換/旋轉、積分器(RK4、ABM4、廣義 α)、求根、稀疏/稠密線代包裝
    [ ] wts-airfoil          極曲線資料、攻角/Re/厚度插值、Viterna 外插、3D 旋轉修正(Snel、Du-Selig)
    [ ] wts-wind             風切、IEC 確定性事件、Kaimal/Mann 紊流產生、.bts/.wnd 讀寫、凍結紊流插值
    [ ] wts-aero             BEM(穩態與時域)、葉尖/輪轂損失、高誘導修正、偏斜尾流、DBEMT、動態失速、塔影
    [ ] wts-struct           傳動系、塔架與葉片模態(含離心剛化)、Kane 方法整機運動學;之後 GEBT 梁元素
    [ ] wts-servo            內建控制器、DISCON 動態函式庫介面、槳距致動器、發電機、偏航、煞車與故障事件
    [ ] wts-hydro            波浪(Airy、JONSWAP)、Morison、位勢流係數匯入(WAMIT 格式)
    [ ] wts-moor             準靜態懸鏈線、集中質量動態繫泊
    [ ] wts-solver           模組框架與 glue code:狀態推進、輸入輸出耦合、輸出通道
    [ ] wts-post             統計、頻譜、雨流計數、DEL、極值、Markov、負載表、年發電量
    [ ] wts-dlc              IEC 61400-1 / 61400-2 設計負載情況產生器與批次執行(rayon 平行)
    [ ] wts-lin              線性化、MBC3、Campbell 圖
    [ ] wts-cli              命令列:wtsim run / dlc / post / lin / vv
  vv/
    cases/*.toml             V&V 案例(每案列需求、等級、參考來源、判準)
    REPORT.md                自動產生的 V&V 報告
    DISCREPANCIES.md         (需要時建立)open 案例的差異分析
  docs/                      研究、需求、架構、理論、路線圖、排程規則與日誌
  scripts/
    verify.sh                合併前驗證閘門(fmt、clippy、test、refdata、V&V)
    fetch-refdata.sh         下載固定版本的第三方參考資料到 refdata/(不進 repo)
```

## 3. 模組框架(wts-solver)

參考 FAST 模組化框架的公開論文(Jonkman 2013, *The New Modularization Framework for the FAST Wind Turbine CAE Tool*)的**概念**,自行設計 Rust trait:

```rust
pub trait Module {
    type Param;  type Input;  type Output;
    type ContState;  type DiscState;  type ConstrState;  type Other;
    fn init(cfg) -> (Self, Self::Output, ...);
    fn calc_output(&self, t, u: &Self::Input, x: &States) -> Self::Output;
    fn calc_cont_state_deriv(&self, t, u, x) -> Self::ContState;
    fn update_discrete(&mut self, t, u, x);
    fn update_states(&mut self, t, dt, u_interp, x: &mut States);
}
```

- 耦合:先做顯式鬆耦合(預測-修正、輸入外插),再做輸入-輸出隱式求解(數值 Jacobian),最後評估結構模組一起解的緊耦合。
- 每個模組都可單獨驅動(例:AeroDyn driver 式的「只跑氣動」),方便做模組級 V&V。
- 輸出通道命名盡量採 OpenFAST 慣例(`RootMyb1`、`TwrBsMyt`、`GenPwr` 等),比對時一對一對應;另建通道對照表。

## 4. 座標系與慣例

- 依 IEC 61400-13 / GL 慣用座標系(葉片、輪轂、機艙、塔架座標),同時記錄與 OpenFAST 座標系的轉換(`docs/theory/coordinates.md`,M0 建立)。
- 單位 SI;角度內部弧度,輸入/輸出可用度並在通道單位標明。

## 5. 效能目標

- NREL 5 MW 模態結構 + BEM + DBEMT + 動態失速:單核心至少 10 倍即時(10 分鐘模擬 < 1 分鐘)。
- DLC 批次以程序或執行緒平行,結果與執行順序無關(可重現)。

## 6. 與既有網頁工具的關係

repo 根目錄原有的 `src/`(葉片設計網頁工具)保持不動。WTSim 數值核心成熟後(M12),可編譯成 WASM 供新網頁前端使用,沿用既有的 UI 與 3D 經驗。
