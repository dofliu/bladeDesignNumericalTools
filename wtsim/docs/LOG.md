# WTSim 開發日誌

> 最新的在最上面。每筆:日期時間(台北)、PR、做了什麼、驗證結果、已知限制、下一步。

## 2026-12-17 15:23 — ROADMAP 0.6 旋轉矩陣與座標轉換(排程)

- `wts-math` 新增 `rotation` 模組:`Rot3`(方向餘弦矩陣 `R_jk`,組合 `*`、轉置/逆、`apply`/`apply_inverse`、`from_matrix` 正交性檢查)、Rodrigues 軸角(以 2 sin²(φ/2) 計算 1 − cos φ)、x/y/z 基本旋轉封閉式、旋轉向量 exp/log(log 經四元數,0 與 π 附近穩定)、單位四元數(Shepperd 1978)、小角度近似 `I + [θ]×`(回傳一般矩陣,因不正交)。新增 `frames` 模組:OpenFAST 慣例的未變形轉換鏈(偏航、仰角、方位角、錐角、槳距、`blade_dcm`、`apex_offset`)。
- 理論:`docs/theory/coordinates.md` 新增 §3.1(C-6~C-10,含小角度誤差界 |θ|²/2 的推導)與 §4 旋轉軸方向推導 — 仰角 R_ds = R_y(−ShftTilt)(正值下風端抬高)、錐角繞 +ŷ、槳距 R_cb = R_z(−θ)(繞 −ẑ_c),以及驗證用的剛性轉子攻角式 C-16。0.4 留下的「槳距、仰角旋轉軸待推導」已補上。
- V&V 新增 3 案例:VV-NUM-004(L2)4672 個旋轉的正交性 1.7e-15、det 1.2e-15、Rodrigues vs 基本旋轉 4.4e-16、120° 軸循環置換 1.1e-16、組合 1.0e-15、逆轉換 1.7e-15、exp/log 往返 5.0e-16、四元數往返 1.1e-15(判準 1e-14);小角度誤差/上界最大 1.0000(≤ 1)、觀測階數 2.0000;VV-CS-002(L2)19440 組剛性旋轉葉片攻角由 R_ib 計算 vs 封閉式 atan2(V cos β, Ω r cos β) − θ 最大差 3.3e-16 rad(判準 1e-12),正槳距使攻角減小;VV-CS-003(L4)NREL 5 MW r-test ElastoDyn 輸入算出輪轂高度 90.00000 m vs Jonkman et al. 2009 公開值 90 m(判準 0.01 m),反向慣例為 89.125 m(確認案例能區分)。
- `scripts/verify.sh` 全綠:fmt、clippy、42 個單元測試(wts-math 29、wts-io 8、wts-vv 5)、refdata、V&V 8/8 PASS。
- 已知限制:葉片編號(第 k 葉方位 ψ + 2π(k−1)/B)相對旋轉方向尚未以 r-test 多葉通道確認;撓曲後的小角度正交化(OpenFAST 作法)留到 M4;槳距軸方向是由物理定義推導並以運動學 L2 驗證,尚無 OpenFAST 輸出的直接 L4 佐證(現有 r-test 案例沒有 `RootMxc`/`RootMyc` 通道)。
- 下一步:ROADMAP 0.7 `wts-math` RK4、ABM4、廣義 α 積分器與 L3 收斂階數(REQ-NUM-003)。

## 2026-12-17 03:23 — ROADMAP 0.5 插值與 Brent 求根(排程)

- 新增 crate `wts-math`:`Interp1`(線性 N-1、PCHIP N-2~N-4,Fritsch–Butland/Brodlie 加權調和平均斜率與保形端點斜率)、`Bilinear`(N-6),外插模式 `Error`/`Clamp`/`Linear` 必須明確指定(N-5,無預設);`brent`(Brent 1973 第 4 章,割線/反二次插值/二分法,停止條件 N-9,錯誤型別涵蓋未含根、非有限值、超過迭代數)。理論文件 `docs/theory/numerics.md`(方程式、PCHIP 3 階收斂推導、文獻)。
- V&V 新增 3 案例:VV-NUM-001(L2)一次函數/雙線性函數精確重現(最大相對誤差 1.3e-16~6.8e-16,判準 1e-12)、PCHIP 單調資料 10001 點遞減 0 次且不超出範圍、Clamp/Error 行為;VV-NUM-002(L3)eˣ 於 N = 8…256 觀測階數 線性 1.997(理論 2)、PCHIP 2.996(理論 3),判準 ±0.3;VV-NUM-003(L2)五個封閉解方程式(√2、ln 2、π/2、Cardano、π/4)相對誤差 ≤ 2.2e-16,迭代 5~8 次(二分法約 50)。
- V&V 抓到的問題:PCHIP 原用標準 Hermite 基底,平坦區間因捨入出現 990 次 1 ulp 遞減;改為增量形式 yₖ + Δy·H₀₁ + h(dₖH₁₀ + dₖ₊₁H₁₁)後為 0,並補 L1 測試。
- `scripts/verify.sh` 全綠:fmt、clippy、29 個單元測試(wts-math 16、wts-io 8、wts-vv 5)、refdata、V&V 5/5 PASS。
- 已知限制:Akima 插值與二維 PCHIP 未做(REQ-NUM-001 註記,M1 極曲線多表插值時再評估);PCHIP 在資料局部極值處降階(保形的代價);Brent 不自動擴張含根區間。
- 下一步:ROADMAP 0.6 `wts-math` 旋轉矩陣 / 座標轉換工具(REQ-NUM-002)。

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
