# 數值基礎:插值與求根

> 對應需求:REQ-NUM-001(插值)、REQ-NUM-004(求根)。程式:`crates/wts-math`(`interp.rs`、`roots.rs`)。
> V&V:VV-NUM-001(L2 精確重現性質)、VV-NUM-002(L3 收斂階數)、VV-NUM-003(L2 封閉解求根)。
> 後續 ROADMAP 0.6(旋轉)、0.7(積分器)、0.8(亂數)會在本文件新增章節。

## 符號

| 符號 | 意義 |
|---|---|
| x₀ < x₁ < … < xₙ₋₁ | 嚴格遞增節點(n ≥ 2,有限值)|
| yₖ | 節點值 |
| hₖ = xₖ₊₁ − xₖ | 區間長度 |
| δₖ = (yₖ₊₁ − yₖ)/hₖ | 區間割線斜率 |
| dₖ | 節點斜率(PCHIP)|
| t = (x − xₖ)/hₖ | 區間內正規化座標 |
| ε | 機器精度(f64:2.22 × 10⁻¹⁶)|

## 1. 一維插值

### 1.1 分段線性(N-1)

x ∈ [xₖ, xₖ₊₁]:

  p(x) = yₖ + t (yₖ₊₁ − yₖ)                                                    (N-1)

C⁰ 連續;對一次函數資料逐點精確。區間搜尋以二分法(`partition_point`)取得 k,成本 O(log n)。

### 1.2 PCHIP:保形分段三次 Hermite(N-2 ~ N-4)

**Hermite 形式**(Fritsch & Carlson 1980):

  p(x) = yₖ + (yₖ₊₁ − yₖ) H₀₁(t) + hₖ [dₖ H₁₀(t) + dₖ₊₁ H₁₁(t)]              (N-2)

  H₀₁ = t²(3 − 2t),H₁₀ = t(1 − t)²,H₁₁ = −t²(1 − t)

(這是標準形式 H₀₀yₖ + H₁₀hdₖ + H₀₁yₖ₊₁ + H₁₁hdₖ₊₁ 代入 H₀₀ = 1 − H₀₁ 後的增量形式。兩者在實數上相同;
增量形式在浮點運算下對常數區間(Δy = 0、d = 0)給出精確的 yₖ,不會出現 1 ulp 等級的上下抖動。
VV-NUM-001 在採用標準形式時抓到平坦區間 990 次 1 ulp 遞減,改用 N-2 後為 0。)

**內部節點斜率**(Fritsch & Butland 1984;權重取自 Brodlie 1980):

  若 δₖ₋₁ δₖ ≤ 0:dₖ = 0(資料局部極值或平坦處)
  否則:(w₁ + w₂)/dₖ = w₁/δₖ₋₁ + w₂/δₖ,w₁ = 2hₖ + hₖ₋₁,w₂ = hₖ + 2hₖ₋₁        (N-3)

等距網格時 w₁ = w₂,N-3 化為調和平均 dₖ = 2δₖ₋₁δₖ/(δₖ₋₁ + δₖ)。加權調和平均的值必落在 δₖ₋₁ 與 δₖ 之間,
且 |dₖ| ≤ 3 min(|δₖ₋₁|, |δₖ|),滿足 Fritsch & Carlson(1980)單調保持的充分條件(其 α、β ≤ 3 區域)。

**端點斜率**(單側三點公式加保形限制;Moler 2004 §3.4 所述的 MATLAB `pchip` 作法):

  d₀ = [(2h₀ + h₁)δ₀ − h₀δ₁] / (h₀ + h₁)
  若 d₀ δ₀ ≤ 0 → d₀ = 0;否則若 δ₀ δ₁ < 0 且 |d₀| > 3|δ₀| → d₀ = 3δ₀                  (N-4)

另一端以 (hₙ₋₂, hₙ₋₃, δₙ₋₂, δₙ₋₃) 同式計算。n = 2 時兩端皆取 δ₀(退化為線性)。

### 1.3 外插模式(N-5)

查詢點 x 在 [x₀, xₙ₋₁] 之外時的行為必須明確指定(REQ-NUM-001「外插行為明確」):

| 模式 | x < x₀ | x > xₙ₋₁ |
|---|---|---|
| `Error` | 回傳 `OutOfRange` 錯誤 | 同左 |
| `Clamp` | y₀ | yₙ₋₁ |
| `Linear`(線性插值)| 延伸第一段直線 | 延伸最後一段直線 |
| `Linear`(PCHIP)| y₀ + d₀(x − x₀) | yₙ₋₁ + dₙ₋₁(x − xₙ₋₁) |

PCHIP 的 `Linear` 外插用端點斜率,使延伸段在端點 C¹ 連續。NaN 查詢一律回傳 `NanQuery` 錯誤,不會默默傳出 NaN。
沒有預設模式:每個使用處(例如 M1 翼型極曲線、M2 風切剖面)都必須明寫並在其理論文件說明理由。

### 1.4 截斷誤差與收斂階數(L3 理論值)

設 f ∈ C⁴、最大區間長度 h。

- **線性插值**:|f − p| ≤ h² max|f″| / 8 → **2 階**。
- **三次 Hermite 插值**,節點斜率有誤差 eₖ = dₖ − f′(xₖ) 時,誤差為「精確 Hermite 誤差」加上斜率誤差經 H₁₀、H₁₁ 傳遞的部分:
  |f − p| ≤ h⁴ max|f⁗| / 384 + h · max|H₁₀|,|H₁₁| · max|eₖ|,而 max|H₁₀| = max|H₁₁| = 4/27。
  因此階數 = min(4, 1 + 斜率誤差階數)。
- **N-3 斜率誤差**(等距網格,f′(xₖ) ≠ 0):δₖ₋₁ = f′ − (h/2)f″ + O(h²)、δₖ = f′ + (h/2)f″ + O(h²),
  調和平均 2δₖ₋₁δₖ/(δₖ₋₁ + δₖ) = f′ − (h²/4)(f″)²/f′ + O(h²) → 斜率誤差 **O(h²)**。
- **N-4 端點斜率**:三點單側差分是 f′(x₀) 的二階近似(f 平滑且單調時限制器不啟動)→ **O(h²)**。
- 合併:PCHIP 對平滑、嚴格單調(f′ ≠ 0)函數為 **3 階**。在 f′ = 0 的極值附近 N-3 令 dₖ = 0,局部降階;
  這是保形的代價(見 Fritsch & Carlson 1980 的討論),所以 VV-NUM-002 選用嚴格單調的 eˣ。

VV-NUM-002 判準依 `CERTIFICATION_VV.md` 第 4 節 L3:|p_觀測 − p_理論| ≤ 0.3。

### 1.5 L2 解析性質(VV-NUM-001)

1. 一次函數資料:N-1 精確;N-3 中 δₖ₋₁ = δₖ = c 時 dₖ = c,N-4 得 d₀ = c,故 N-2 也精確,`Linear` 外插亦精確。
2. 單調資料:PCHIP 不產生遞減、不超出 [min y, max y](Fritsch & Carlson 1980 的單調區域條件)。
3. 雙線性函數 b₀ + b₁x + b₂y + b₃xy:N-6 精確(見 §2)。
4. `Clamp` 傳回端點值;`Error` 傳回錯誤。

理論誤差為 0,判準取 1e-12(只剩浮點捨入)。

## 2. 二維雙線性插值(N-6)

矩形網格 xᵢ(i = 0…nx−1)、yⱼ(j = 0…ny−1),值 zᵢⱼ(列優先儲存 z[i·ny + j])。
在格 [xᵢ, xᵢ₊₁] × [yⱼ, yⱼ₊₁] 內,tx = (x − xᵢ)/(xᵢ₊₁ − xᵢ)、ty 同理:

  z(x, y) = (1−tx)(1−ty) zᵢⱼ + tx(1−ty) zᵢ₊₁,ⱼ + (1−tx) ty zᵢ,ⱼ₊₁ + tx ty zᵢ₊₁,ⱼ₊₁          (N-6)

N-6 是 x、y 各自線性的張量積,因此對 b₀ + b₁x + b₂y + b₃xy 精確。外插模式(N-5)在兩軸各自套用:
`Clamp` 把座標夾到網格邊界、`Linear` 允許 tx、ty 超出 [0, 1](延伸邊界格)、`Error` 回傳錯誤。
用途:M1 翼型極曲線的 Re / 厚度多表插值(REQ-AF-001)與 M2 風場網格(REQ-WIND-006)會在其步驟決定是否需要更高階方法。

## 3. Brent 求根法(N-7 ~ N-9)

### 3.1 演算法

Brent(1973,第 4 章)結合二分法的保證與插值法的速度。維持三點:b(目前最佳估計,|f(b)| ≤ |f(c)|)、
c(對點,f(b)f(c) < 0,根在 b、c 之間)、a(上一步的 b)。每一步令 m = (c − b)/2:

- **割線**(a = c 時,只有兩個不同點),s = f(b)/f(a):

  p = 2ms,q = 1 − s,步長 = p/q                                                     (N-7)

- **反二次插值**(a、b、c 相異),s = f(b)/f(a)、r = f(b)/f(c)、u = f(a)/f(c):

  p = s[2mu(u − r) − (b − a)(r − 1)],q = (u − 1)(r − 1)(s − 1),步長 = p/q              (N-8)

  (由通過 (f(a), a)、(f(b), b)、(f(c), c) 的反函數二次多項式在 f = 0 的值推得。)

- **接受條件**:取 p ≥ 0 並相應調整 q 的符號,只有當 2p < min(3mq − |tol·q|, |e·q|)(e 為前前一步步長)時採用插值步;
  否則、或前一步太小(|e| < tol)、或 |f| 沒有下降(|f(a)| ≤ |f(b)|),改用二分步 m。
- 步長小於 tol 時改走 tol·sign(m),保證區間持續縮小。

### 3.2 停止條件

  tol = rtol·|b| + xtol/2,|m| ≤ tol 或 f(b) = 0 時停止                                    (N-9)

rtol 預設 2ε(Brent 1973 的設定),xtol 由呼叫者指定(預設 1e-12)。結束時根落在寬度 ≤ 2·tol 的區間內。
最壞情況的函數求值次數約為二分法的平方((log₂((b−a)/tol))² 量級;Brent 1973),對平滑單根為超線性收斂
(反二次插值的收斂階約 1.84)。

### 3.3 錯誤處理

- a、b 非有限或相等 → `InvalidInterval`;f(a)f(b) > 0 → `NotBracketed`(不自動擴張區間:呼叫者應依物理給出含根區間,
  例如 BEM 的 Ning 2014 單變數殘差法有理論保證的區間);f 回傳 NaN/∞ → `NonFinite`;超過 `max_iter` → `MaxIterations`。
- 只有符號變化而無根(不連續)時,收斂到跳躍點(二分法保底),呼叫者需自行判斷;單元測試涵蓋此情況。

VV-NUM-003 以五個封閉解方程式驗證:x² − 2(√2)、eˣ − 2(ln 2)、cos x(π/2)、x³ − 2x − 5
(Cardano:t³ + pt + q = 0 的實根 = ∛(−q/2 + √D) + ∛(−q/2 − √D),D = q²/4 + p³/27,p = −2、q = −5)、
tan x − 1(π/4)。

## 參考文獻

- Brent, R. P. (1973). *Algorithms for Minimization without Derivatives*. Prentice-Hall, ch. 4(Dover 重印 2002)。
- Brodlie, K. W. (1980). A review of methods for curve and function drawing. In *Mathematical Methods in Computer Graphics and Design*, Academic Press, 1–37.
- Fritsch, F. N., & Carlson, R. E. (1980). Monotone piecewise cubic interpolation. *SIAM J. Numer. Anal.*, 17(2), 238–246.
- Fritsch, F. N., & Butland, J. (1984). A method for constructing local monotone piecewise cubic interpolants. *SIAM J. Sci. Stat. Comput.*, 5(2), 300–304.
- Moler, C. (2004). *Numerical Computing with MATLAB*. SIAM, §3.4 (Shape-preserving piecewise cubic).
- Press, W. H., et al. (2007). *Numerical Recipes*, 3rd ed., §9.3(只參考演算法說明,未使用其程式碼)。
- Ning, S. A. (2014). A simple solution method for the blade element momentum equations with guaranteed convergence. *Wind Energy*, 17(9), 1327–1345.

## 實作與文獻的對應

| 方程式 | 程式位置 |
|---|---|
| N-1、N-2、N-5 | `wts_math::interp::Interp1::eval` |
| N-3、N-4 | `wts_math::interp::pchip_slopes`、`end_slope` |
| N-6 | `wts_math::interp::Bilinear::eval` |
| N-7 ~ N-9 | `wts_math::roots::brent` |
