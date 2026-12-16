# WTSim 自動開發排程規則

排程每天兩次(台北時間 03:23、15:23)啟動一個全新的 Claude Code 雲端工作階段,依 `docs/ROADMAP.md` 推進**一步**,
每次都要測試與驗證。使用者已授權:驗證全數通過後自動 commit → push → 建立 PR → squash merge 到 `main`。
要調整排程行為,改這份檔案(排程提示詞只叫 Claude 讀這裡)。全程繁體中文(台灣用語)。

## 每次執行的流程

1. **準備**
   - `git fetch origin`;從最新的 `origin/main` 開始。若 `main` 還沒有 `wtsim/` 目錄,改從 `origin/claude/tender-babbage-qxxi6m` 開始(WTSim 的基礎建設在那裡,第一次合併會一起帶進 `main`)。
   - 讀 `CLAUDE.md`、`wtsim/README.md`、本文件、`wtsim/docs/ROADMAP.md`、`wtsim/docs/LOG.md` 最上面 3 筆,以及這一步相關的需求(`REQUIREMENTS.md`)與 `CERTIFICATION_VV.md`。
2. **先處理未完成的 PR**:列出標題以 `[wtsim]` 開頭、仍開著的 PR。有的話先把它修好、驗證、合併(或確認做不下去就關閉並在 LOG 說明),**本次不開新工作**。建立 PR 前與合併前再檢查一次,避免與同時執行的工作階段重複。
3. **選工作**:`ROADMAP.md` 中第一個 `- [ ]` 步驟(跳過標「需使用者」者)。預估超過一次執行(約 2 小時、diff 約 800 行)就先在原地拆成子步驟,本次只做第一個子步驟。
4. **開發**(依 ROADMAP 開頭的 V 型流程)
   - 先寫或更新理論文件(`wtsim/docs/theory/*.md`):方程式、符號、假設、文獻出處。
   - 實作:doc comment 標註 `REQ-xxx` 與方程式出處;不使用 `unsafe`(DISCON FFI 例外,集中在單一模組)。
   - 單元測試(L1)與 V&V 案例(L2 以上,`wtsim/vv/cases/VV-<組>-<號>.toml`);需要外部參考資料就加到 `scripts/fetch-refdata.sh`(固定 commit / 版本)。
   - 更新 `REQUIREMENTS.md` 狀態欄與 V&V 欄。
5. **驗證(全部通過才可以合併)**
   ```bash
   cd wtsim && scripts/verify.sh
   ```
   `vv/REPORT.md` 必須是本次重新產生的結果,一起 commit。
6. **記錄**:在 `docs/LOG.md` 最上方新增一筆(日期時間、PR、做了什麼、驗證結果數字、已知限制、下一步);勾選 ROADMAP。
7. **提交與合併**
   - 分支:工作階段指定的 `claude/` 分支;沒有就建 `claude/wtsim-YYYYMMDD-HHMM`(UTC)。
   - PR 標題:`[wtsim] <ROADMAP 步驟編號>:<做了什麼>`;內文:做了什麼、對應需求、V&V 結果(貼 `verify.sh` 摘要與案例結果)、已知限制、下一步。
   - GitHub 操作用當下可用的工具(`gh api` REST 或 GitHub MCP)。合併:`gh api -X PUT repos/dofliu/bladeDesignNumericalTools/pulls/<n>/merge -f merge_method=squash`。合併後不要刪除遠端分支。
   - 驗證沒通過且修不好 → 不合併,PR 保持開啟,內文寫清楚卡在哪裡。合併被權限擋 → PR 內文註明「等待手動合併」。

## 絕對不能做

- 不可跳過、停用、刪除測試或 V&V 案例,不可放寬判準來讓驗證通過;判準只能依 `CERTIFICATION_VV.md` 第 4 節的規則、附理由調整。
- 不可修改第三方參考資料、不可把參考值改成本程式的結果、不可手動編輯 `vv/REPORT.md`、不可捏造任何參考數值或實測資料。
- 不可複製 OpenFAST、Bladed 或其他軟體的原始碼;只能依公開理論文獻獨立實作(讀它們的輸入格式與輸出結果做比對可以)。
- 不可把 IEC 等需購買的標準原文放進 repo;不可宣稱軟體「已通過認證」。
- 不可修改 repo 根目錄既有的網頁工具(`src/`、`tests/`、`dist/` 等)。
- 不可 force-push `main`、不可改寫 `main` 歷史、不可在驗證失敗時合併。
- 不可修改本節。

## 何時停下來

- 步驟需要使用者決定或提供資料 → 在 LOG 記一筆「需要使用者:…」,改做下一個不相依的步驟。
- 連續兩次執行卡在同一問題 → 在 LOG 與 PR 說明,改做下一個不相依的步驟。
- 某動作被權限擋下 → 不要繞過,寫進 PR 與 LOG。

## 環境備忘

- 雲端容器已預裝 Rust stable(含 clippy、rustfmt);crates.io 與 GitHub 可連線。
- `scripts/fetch-refdata.sh` 會 sparse clone OpenFAST r-test 的指定案例到 `wtsim/refdata/`(已 gitignore)。
- PyPI 的 `rosco` wheel 內含編譯好的 DISCON 控制器,可用 `pip download --no-deps rosco` 取得(M6 用)。
