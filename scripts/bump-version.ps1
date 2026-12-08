# BiaoTerm 改版本号：发版第一步，只改文件，不提交、不打 tag、不推送、不碰私钥。
#
# 做什么：
#   1. 统一改所有版本号来源（Cargo.toml、native/Cargo.toml 的 [workspace.package] version，以及两个 Cargo.lock
#      里跟随工作区的 biaoterm-* 包；和 release.ps1 共用 scripts/release-lib.ps1 里的同一份实现）；
#   2. 把 CHANGELOG.md 里 "## [Unreleased]" 下面的内容切成 "## [x.y.z] - <今天>"，[Unreleased] 留空；
#   3. 最后打印接下来要执行的 git 命令（提交、推 main、打 tag、推 tag），由发版人自己执行。
# 开始之前先检查，任何一条不满足就报错退出、不改任何文件：
#   版本号格式正确；默认新版本必须高于当前（品牌重置可用 -AllowDowngrade）；
#   docs/release-notes/<版本>.md（中文）和 <版本>.en.md（英文）都存在且不是空的；
#   tag v<版本> 还不存在；
#   CHANGELOG.md 有 [Unreleased] 一节、还没有 [<版本>] 一节。
#
# 自动递增（不传 -Version，或传 -Next）：在当前正式版 X.Y.Z 上 patch+1；
#   patch 满 99 → minor+1、patch=0；minor 满 99 → major+1、minor=0、patch=0。
#   例：1.0.0 → 1.0.1 → … → 1.0.99 → 1.1.0。每个 CI push 不会改版本号，只在正式发版时跑本脚本。
#
# 用法：
#   powershell -File scripts/bump-version.ps1                      # 按规则自动算下一个版本
#   powershell -File scripts/bump-version.ps1 -Next                # 同上
#   powershell -File scripts/bump-version.ps1 -Version 1.2.0       # 显式指定
#   powershell -File scripts/bump-version.ps1 -Version 1.0.0 -AllowDowngrade  # 品牌重置等允许降号
#   powershell -File scripts/bump-version.ps1 -DryRun              # 演练：照常检查和修改，结束后原样还原
param(
    [string]$Version = '',
    [switch]$Next,
    [switch]$AllowDowngrade,
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $repoRoot
. (Join-Path $PSScriptRoot 'release-lib.ps1')

foreach ($tool in @('cargo', 'git')) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { Stop-WithError "找不到 $tool。" }
}

# ---------- 检查（全部通过才动文件） ----------
$currentVersion = Get-CurrentVersion $repoRoot
if ($Next -and $Version) {
    Stop-WithError '不要同时传 -Next 和 -Version；不传 -Version（或只传 -Next）即自动递增。'
}
if (-not $Version) {
    # 自动递增：跳过 CHANGELOG / release-notes / tag 已占用的号（上游 ZeeTerm 历史占过 1.0.1–1.1.4 等）。
    $candidate = Get-NextVersion $currentVersion
    $skipped = @()
    while ($true) {
        $notesTaken = Test-Path -LiteralPath (Join-Path $repoRoot "docs\release-notes\$candidate.md")
        $notesEnTaken = Test-Path -LiteralPath (Join-Path $repoRoot "docs\release-notes\$candidate.en.md")
        $changelog = Read-Text (Join-Path $repoRoot 'CHANGELOG.md')
        $sectionTaken = [regex]::IsMatch($changelog.Text, '(?m)^## \[' + [regex]::Escape($candidate) + '\]')
        $tagTaken = (@(& git tag --list "v$candidate").Count -gt 0)
        if (-not $notesTaken -and -not $notesEnTaken -and -not $sectionTaken -and -not $tagTaken) { break }
        $skipped += $candidate
        $candidate = Get-NextVersion $candidate
        if ($skipped.Count -gt 500) {
            Stop-WithError "自动递增跳过超过 500 个已占用版本号，请显式传 -Version。"
        }
    }
    $Version = $candidate
    if ($skipped.Count -gt 0) {
        Write-Host ("自动递增：当前 {0} → 下一个 {1}（已跳过已占用：{2}）" -f $currentVersion, $Version, ($skipped -join ', '))
    } else {
        Write-Host "自动递增：当前 $currentVersion → 下一个 $Version"
    }
} elseif (-not (Test-VersionFormat $Version)) {
    Stop-WithError "版本号要写成 X.Y.Z（可带 -rc.1 这类预发布后缀，不带 v）：$Version"
}
$cmp = Compare-Version $Version $currentVersion
if ($cmp -eq 0) {
    Stop-WithError "新版本 $Version 与当前版本相同。"
}
if ($cmp -lt 0 -and -not $AllowDowngrade) {
    Stop-WithError "新版本 $Version 必须高于当前版本 $currentVersion。品牌重置等需要降号时加 -AllowDowngrade。"
}
if ($cmp -lt 0 -and $AllowDowngrade) {
    Write-Host "允许降号：$currentVersion → $Version（-AllowDowngrade）" -ForegroundColor Yellow
}

$notesPath = Join-Path $repoRoot "docs\release-notes\$Version.md"
if (-not (Test-Path -LiteralPath $notesPath -PathType Leaf)) {
    Stop-WithError "缺少 docs/release-notes/$Version.md。先写好面向用户的更新说明（格式见 docs/release-notes/README.md），再改版本号。"
}
if ((Read-Text $notesPath).Text.Trim() -eq '') {
    Stop-WithError "docs/release-notes/$Version.md 是空的。先写好面向用户的更新说明。"
}
# 每个版本要两份更新说明：中文 <版本>.md 和英文 <版本>.en.md（GitHub Release 正文、英文界面的更新窗口用）。
$notesEnPath = Join-Path $repoRoot "docs\release-notes\$Version.en.md"
if (-not (Test-Path -LiteralPath $notesEnPath -PathType Leaf)) {
    Stop-WithError "缺少英文更新说明 docs/release-notes/$Version.en.md。每次发版要准备两份：$Version.md（中文）和 $Version.en.md（英文），格式见 docs/release-notes/README.md。"
}
if ((Read-Text $notesEnPath).Text.Trim() -eq '') {
    Stop-WithError "docs/release-notes/$Version.en.md 是空的。先写好英文更新说明。"
}

if (@(& git tag --list "v$Version").Count -gt 0) { Stop-WithError "tag v$Version 已经存在。" }

$changelogPath = Join-Path $repoRoot 'CHANGELOG.md'
$changelog = Read-Text $changelogPath
$newline = if ($changelog.Text.Contains("`r`n")) { "`r`n" } else { "`n" }
$unreleased = [regex]::Match($changelog.Text, '(?m)^## \[Unreleased\][^\r\n]*\r?\n')
if (-not $unreleased.Success) { Stop-WithError 'CHANGELOG.md 里找不到 "## [Unreleased]" 一节。' }
if ([regex]::IsMatch($changelog.Text, '(?m)^## \[' + [regex]::Escape($Version) + '\]')) {
    Stop-WithError "CHANGELOG.md 里已经有 ## [$Version] 一节。"
}
$afterUnreleased = $changelog.Text.Substring($unreleased.Index + $unreleased.Length)
$nextSection = [regex]::Match($afterUnreleased, '(?m)^## \[')
$unreleasedBody = if ($nextSection.Success) { $afterUnreleased.Substring(0, $nextSection.Index) } else { $afterUnreleased }
if ($unreleasedBody.Trim() -eq '') {
    Write-Host '提示：CHANGELOG.md 的 [Unreleased] 下面是空的，新版本一节会是空的；确认这是对的（更新说明取自 docs/release-notes）。' -ForegroundColor Yellow
}

# ---------- 修改（出错或演练时在 finally 里还原） ----------
$ok = $false
try {
    Step "统一版本号 $currentVersion -> $Version$(if ($DryRun) { '（演练：结束后还原）' })"
    Set-WorkspaceVersion $repoRoot $currentVersion $Version

    Step 'CHANGELOG.md：[Unreleased] 的内容切成新版本一节'
    Backup-File $changelogPath
    $date = (Get-Date).ToString('yyyy-MM-dd')
    $heading = $unreleased.Value.TrimEnd("`r", "`n")
    # 在 [Unreleased] 标题后插入新版本标题：原来紧跟在标题后面的内容（以空行开头）自然落到新标题下面。
    $replacement = $heading + $newline + $newline + "## [$Version] - $date" + $newline
    $newText = $changelog.Text.Substring(0, $unreleased.Index) + $replacement + $afterUnreleased
    Write-Text $changelogPath $newText $changelog.Bom
    Write-Host "  CHANGELOG.md：## [$Version] - $date"
    $ok = $true
} finally {
    if ($DryRun -or -not $ok) {
        if ($script:VersionBackups.Count -gt 0) {
            Restore-VersionFiles | Out-Null
            Write-Host ''
            Write-Host '（已改的文件已原样还原）' -ForegroundColor DarkGray
        }
    }
}

# ---------- 下一步 ----------
Write-Host ''
if ($DryRun) {
    Write-Host "这是演练：以上都已还原，没有任何文件被改动。去掉 -DryRun 才会真的改 $currentVersion -> $Version。" -ForegroundColor Yellow
    exit 0
}
Write-Host "版本号已改到 $Version。接下来由你执行（脚本不提交、不打 tag、不推送）：" -ForegroundColor Cyan
Write-Host '  1. 检查改动：'
Write-Host '       git diff'
Write-Host '  2. 提交，推到 main，等 main 上的 CI 通过：'
Write-Host "       git add Cargo.toml Cargo.lock native/Cargo.toml native/Cargo.lock CHANGELOG.md docs/release-notes/$Version.md docs/release-notes/$Version.en.md"
Write-Host "       git commit -m `"chore(release): v$Version`""
Write-Host '       git push origin main'
Write-Host '  3. 打 tag 并推送（推 tag 会触发 GitHub Actions 的发版工作流：编译、签名、发布 Release）：'
Write-Host "       git tag v$Version"
Write-Host "       git push origin v$Version"
Write-Host '  4. 在 Actions 页看 Release 工作流；成功后下载安装包核对 SHA-256，再用旧版本点一次「检查更新」验证。'
exit 0
