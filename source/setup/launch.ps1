# Starts the game with the program in this folder, in its window, and waits for it to end. Started by
# series-x.cmd (the game sees an Xbox Series X) and series-s.cmd (which passes -SeriesS); both hand on
# -Intro, which keeps the game's intro video.
#
# The game's folder is read from game-dir.txt (configure.cmd writes it), the frame-rate cap and the
# stream budget from options.ini, both in the package's folder, at each launch. The shader cache, the
# game's saves and settings, and the log stay there too: cache\, data\, logs\play.log (written anew at
# each launch).
param(
    [switch]$Intro,
    [switch]$SeriesS,
    [switch]$CheckOnly,
    [switch]$Rx6600Optimized,
    [switch]$EarlyTexturePlacement,
    [ValidateSet('Auto','Off','192','256','320')][string]$TextureCacheReserve = 'Auto',
    [switch]$LowResolution,
    [switch]$Fullscreen,
    [ValidateSet('default', '720p', '936p', '1080p', '1440p', '3440x1440', '5120x1440', '2160p')][string]$ResolutionPreset = 'default',
    [switch]$ReducePipelineHitches,
    [switch]$KeepMeshPipelines,
    [ValidateSet('direct', 'staged')][string]$GraphicsHeapMode,
    [switch]$PreloadShaders,
    [ValidateRange(1, 32)][int]$PreloadThreads,
    [switch]$StreamingTest,
    [ValidateRange(16, 512)][int]$StorageStagingMb,
    [ValidateRange(1, 64)][int]$StorageWorkers,
    [switch]$TraceVram,
    [switch]$TextureDetailTest,
    [switch]$TextureDiagnostics,
    [switch]$QualityCandidate,
    [switch]$SavedRayTracing,
    [switch]$YaoMenu,
    [switch]$PhoneSystems,
    [switch]$ThirdPerson,
    [switch]$RoutePreload,
    [switch]$ShaderCompatibility,
    [switch]$FullTextures,
    [ValidateSet('ultra-performance', 'performance', 'balanced', 'quality', 'ultra-quality', 'native')][string]$FsrMode,
    [switch]$FrameGeneration,
    [ValidateSet('off','2x','3x','4x','adaptive60')][string]$FgMode = 'off',
    [switch]$DisableMotionBlur,
    [ValidateSet('off', '0.1', '0.2', '0.3', '0.4', '0.5', '0.6', '0.7', '0.8', '0.9', '1')][string]$UpscalerSharpening,
    [switch]$RetainSlowPipelines,
    [switch]$MeshExact,
    [switch]$CardTimes,
    [ValidateSet('0.25', '0.5', '0.75', '1', '1.5', '2', '4')][string]$ObjectDetailScale,
    [ValidateSet(30, 40, 60)][int]$BenchmarkCap,
    [switch]$UncappedFrameRate,
    [switch]$UseAutomaticCardBudget,
    [string]$RuntimeHotkeys,
    [ValidateRange(-95.0, 95.0)][double]$LeftStickDeadzone,
    [ValidateRange(-95.0, 95.0)][double]$RightStickDeadzone,
    [ValidateRange(0.1, 4.0)][double]$LeftStickSensitivity = 1,
    [ValidateRange(0.1, 4.0)][double]$RightStickSensitivity = 1,
    [ValidateSet('pad', 'auto', 'mnk')][string]$InputMode,
    [string]$ControlsFile,
    [switch]$TestWithoutFsr,
    [switch]$TestWindowed,
    [switch]$TestFullRenderScale,
    [ValidateRange(1, 9999999)][int]$StreamBudgetOverrideMb,
    [ValidateRange(1, 9999999)][int]$CardBudgetMb
)
$ErrorActionPreference = 'Stop'
if ($Fullscreen -and $TestWindowed) { throw 'Choose fullscreen or the windowed test mode.' }
if ($QualityCandidate -and !$TextureDetailTest) { $FullTextures = $true }
if ($SavedRayTracing -and !$QualityCandidate) { throw 'Saved ray tracing is a Quality profile comparison.' }

if ($TextureDetailTest -and $FullTextures) { throw 'Choose one texture detail override.' }
if ($RoutePreload -and (!$QualityCandidate -or !$RetainSlowPipelines -or $PreloadShaders -or $ReducePipelineHitches)) {
    throw 'Route preload requires the Quality candidate and retained pipelines, with full pipeline waits in gameplay.'
}
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

$gameFile = Join-Path $here 'game-dir.txt'
if (-not (Test-Path $gameFile)) { throw 'no game-dir.txt: run configure.cmd first' }
$gameDir = (Get-Content $gameFile -TotalCount 1).Trim()
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path $title)) { throw "no game at ${title}: run configure.cmd again" }

# options.ini: `key = value` lines, `;` starts a comment. A key left out keeps the value below.
$ini = Join-Path $here 'options.ini'
$opt = @{ frame_rate = '60'; stream_budget = 'default'; controls = 'pad' }
if (Test-Path $ini) {
    foreach ($line in Get-Content $ini) {
        $t = ($line -replace '[;#].*$', '').Trim()
        if (-not $t) { continue }
        $k, $v = $t -split '=', 2 | ForEach-Object { $_.Trim().ToLowerInvariant() }
        if ($null -eq $v -or -not $opt.ContainsKey($k)) { throw "${ini}: not an option: $line" }
        $opt[$k] = $v
    }
}
if ($opt['frame_rate'] -notin '30', '40', '60', 'uncapped') {
    throw "${ini}: frame_rate is 30, 40, 60, or uncapped, not $($opt['frame_rate'])"
}
if ($opt['stream_budget'] -notmatch '^(default|[1-9][0-9]{0,6})$') {
    throw "${ini}: stream_budget is default or a number of MB (as 2000), not $($opt['stream_budget'])"
}

if ($opt['controls'] -notin 'pad', 'auto', 'mnk') {
    throw 'options.ini: controls must be pad, auto, or mnk'
}

# Only these switches: none taken over from the shell this is started in.
Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
# VDRC-W. This RX 6600 profile leaves resource residency priorities to Windows.
if ($YaoMenu) {
    try {
        $adapters = @(Get-CimInstance -ClassName Win32_VideoController -Property Name,PNPDeviceID -ErrorAction Stop)
        if ($adapters.Count -eq 1 -and $adapters[0].Name -eq 'AMD Radeon RX 6600' -and $adapters[0].PNPDeviceID -like 'PCI\VEN_1002&DEV_73FF*') {
            $env:LARP_RESIDENCY_PRIORITY = '0'
            Write-Host 'YAO Menu RX 6600 uses Windows residency priorities'
        }
    } catch {
        Write-Verbose 'Adapter detection unavailable. Keeping runtime defaults.'
    }
}
$env:LARP_CACHE_DIR = Join-Path $here 'cache-v1.3.0-amd'
$env:LARP_DATA_DIR = Join-Path $here 'data'
$env:LARP_FRAME_RATE = $opt['frame_rate']
if ($PSBoundParameters.ContainsKey('BenchmarkCap')) { $env:LARP_FRAME_RATE = $BenchmarkCap.ToString() }
if ($UncappedFrameRate -or $env:LARP_FRAME_RATE -eq 'uncapped') {
    $env:LARP_FRAME_RATE = '1000'
    $env:LARP_FRAME_UNCAPPED = '1'
}
$menuVirtualKey = 0x79
if ($RuntimeHotkeys) {
    $actions = @('settings', 'performance', 'perspective', 'cursor', 'vehicle_camera', 'on_foot')
    $bindings = @{}
    foreach ($binding in $RuntimeHotkeys.Split(',')) {
        if ($binding -cnotmatch '^([a-z_]+)=(F(?:[1-9]|1[0-9]|2[0-4])|0x[0-9A-F]{2})$' -or $Matches[1] -notin $actions) {
            throw 'Runtime hotkeys require a valid keyboard key or mouse button.'
        }
        $action = $Matches[1]
        $key = $Matches[2]
        $vk = if ($key.StartsWith('F')) { 111 + [int]$key.Substring(1) } else { [Convert]::ToInt32($key.Substring(2),16) }
        if ($vk -lt 1 -or $vk -gt 254 -or $vk -eq 3 -or $bindings.ContainsKey($action) -or $bindings.ContainsValue($vk)) {
            throw 'Runtime hotkeys must be distinct keyboard keys or mouse buttons.'
        }
        $bindings[$action] = $vk
    }
    if ($bindings.Count -ne $actions.Count) { throw 'Specify a binding for each runtime hotkey.' }
    $env:LARP_HOTKEYS = $RuntimeHotkeys
    $menuVirtualKey = $bindings['settings']
}
$culture = [Globalization.CultureInfo]::InvariantCulture
$env:LARP_LEFT_STICK_DEADZONE = ($LeftStickDeadzone / 100).ToString($culture)
$env:LARP_RIGHT_STICK_DEADZONE = ($RightStickDeadzone / 100).ToString($culture)
$env:LARP_LEFT_STICK_SENSITIVITY = $LeftStickSensitivity.ToString($culture)
$env:LARP_RIGHT_STICK_SENSITIVITY = $RightStickSensitivity.ToString($culture)
if ($ControlsFile) { $env:LARP_CONTROLS_INI = (Resolve-Path -LiteralPath $ControlsFile).Path }
$env:LARP_STALL_S = '1'
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
$env:LARP_DS_TRIGGERS = '1'
$env:LARP_PROMPTS = 'auto'
$env:LARP_CONTROLS = if ($InputMode) { $InputMode } else { $opt['controls'] }
# Use the shader policy and upload settings of the saved benchmark.
$env:LARP_SHADER_REPLACE = Join-Path $bin 'shader-replace'
$env:LARP_ANTILAG2 = '0'
if ($KeepMeshPipelines) {
    $env:LARP_KEEP_MESH_PIPELINES = '1'
    $env:LARP_KEEP_WORLD_LOAD = '1'
}
if (!$GraphicsHeapMode) {
    if ($YaoMenu -and $TestWithoutFsr -and $ResolutionPreset -eq '1080p') {
        $GraphicsHeapMode = 'staged'
    } elseif ($QualityCandidate -and $ResolutionPreset -eq '1080p') {
        $GraphicsHeapMode = 'direct'
    } else {
        $GraphicsHeapMode = 'staged'
    }
}
if ($GraphicsHeapMode -eq 'direct') {
    $env:LARP_FEED_DIRECT = '1'
}
# Native YAO profile validated in the full-detail city and combat runs.
if ($YaoMenu -and $ResolutionPreset -eq '1080p' -and $TestWithoutFsr) {
    $env:LARP_SUBRENDER_WORKERS = '5'
    $env:LARP_SCALING_MODE = '1/1'
    $env:LARP_ASYNC_COMPUTE_ENABLED = 'on'
}
$env:LARP_COPY_QUEUE_HIGH = '0'
if ($LowResolution -and $ResolutionPreset -eq 'default') { $ResolutionPreset = '936p' }
$resolutions = @{
    '720p' = '1280x720'
    '936p' = '1664x936'
    '1080p' = '1920x1080'
    '1440p' = '2560x1440'
    '3440x1440' = '3440x1440'
    '5120x1440' = '5120x1440'
    '2160p' = '3840x2160'
}
if ($resolutions.ContainsKey($ResolutionPreset)) {
    $env:LARP_RESOLUTION = $resolutions[$ResolutionPreset]
}
if ($ReducePipelineHitches) { $env:LARP_PIPELINE_WAIT_MS = '4' }

if ($PreloadShaders) { $env:LARP_PRELOAD = '1' }
if ($RoutePreload) { $env:LARP_ROUTE_PRELOAD = '1' }
if ($ShaderCompatibility) { $env:LARP_NO_LIVE_QUADS = 'all' }
if ($PreloadThreads) { $env:LARP_PRELOAD_THREADS = $PreloadThreads.ToString() }
if ($StorageStagingMb) {
    $env:LARP_DSTORAGE_STAGING_MB = $StorageStagingMb.ToString()
} elseif ($StreamingTest -or $RetainSlowPipelines) {
    $env:LARP_DSTORAGE_STAGING_MB = '64'
}
if ($StorageWorkers) { $env:LARP_DSTORAGE_WORKERS = $StorageWorkers.ToString() }
if ($TextureDetailTest) { $env:LARP_TEXTURE_DETAIL = '1 level down' }
if ($FullTextures) { $env:LARP_TEXTURE_DETAIL = 'full' }
if ($RetainSlowPipelines -and !$FsrMode -and !$TestWithoutFsr -and !$TestFullRenderScale) {
    $FsrMode = if ($QualityCandidate) { 'quality' } else { 'performance' }
}
if ($FrameGeneration -and $PSBoundParameters.ContainsKey('FgMode')) { throw 'Use either -FrameGeneration or -FgMode.' }
if ($FrameGeneration) { $FgMode = '2x' }
$FrameGeneration = $FgMode -eq '2x'
$experimentalFg = $FgMode -in '3x','4x','adaptive60'
if ($experimentalFg -and !$FsrMode) { throw 'Experimental frame generation requires an FSR preset.' }
if ($FgMode -eq 'adaptive60') {
    if ($UncappedFrameRate -or $env:LARP_FRAME_RATE -ne '30') { throw 'Adaptive 60 requires a 30 FPS base cap.' }
    $display = @(Get-CimInstance Win32_VideoController | Where-Object { $_.Name -eq 'AMD Radeon RX 6600' })
    if ($display.Count -ne 1 -or $display[0].CurrentRefreshRate -notin 60,120) {
        throw 'Adaptive 60 requires the RX 6600 at 60 or 120 Hz. Choose another mode.'
    }
    $env:LARP_ADAPTIVE_FG = '60'
    $env:LARP_ADAPTIVE_FG_REFRESH = [string]$display[0].CurrentRefreshRate
}
if ($FrameGeneration -and !$FsrMode) { throw 'FSR frame generation requires an FSR render mode.' }
$env:LARP_FRAME_GENERATION = 'off'
if ($FsrMode) {
    if ($TestWithoutFsr -or $TestFullRenderScale) { throw 'Choose one upscaler override.' }
    $env:LARP_UPSCALER = 'fsr'
    if ($QualityCandidate) { $env:LARP_FSR_VERSION = '4.1.2' }
    $env:LARP_UPSCALER_SCALE = @{
        'ultra-performance' = '0.33333334'
        performance = '0.5'
        balanced = '0.58'
        quality = '0.6666667'
        'ultra-quality' = '0.77'
        native = '1.0'
    }[$FsrMode]
    # Q47: avoid the neon waterline at 1280x720. The renderer rounds to 1296x736.
    if ($SeriesS -and $Rx6600Optimized -and $EarlyTexturePlacement -and $ResolutionPreset -eq '1080p' -and $FsrMode -eq 'quality' -and !$FrameGeneration -and !$experimentalFg) {
        $env:LARP_UPSCALER_SCALE = '0.675'
        Write-Host 'Waterline workaround active (FSR 1296 x 736).'
    }
    if ($FrameGeneration) {
        $env:LARP_FRAME_GENERATOR = 'fsr'
        $env:LARP_FRAME_GENERATION = '2x'
    } elseif ($experimentalFg) {
        $env:LARP_FRAME_GENERATOR = 'mvfg'
        $env:LARP_FRAME_GENERATION = if ($FgMode -eq 'adaptive60') { '2x' } else { $FgMode.ToLowerInvariant() }
        $env:LARP_RESIDENCY_PRIORITY = '0'
        $env:RUST_LOG += ',larp_gpu::dlssfg=info,larp_gpu::mvfg=info'
        Write-Host "Experimental MVFG mode $FgMode"
        if ($FgMode -eq 'adaptive60') { Write-Host "Adaptive display refresh: $env:LARP_ADAPTIVE_FG_REFRESH Hz" }
    }
}
# Reuse upload heaps for every FSR mode on the RX 6600 menu profile.
if ($YaoMenu -and $ResolutionPreset -eq '1080p' -and $FsrMode -and
    $env:LARP_FRAME_GENERATION -eq 'off' -and $env:LARP_RESIDENCY_PRIORITY -eq '0') {
    $env:LARP_HEAP_SINGLE_GROW = '1'
    $env:LARP_HEAP_RESERVE = '1'
    $env:LARP_THIN_LARGEST_FIRST = '1'
    if (!$StorageWorkers) { $StorageWorkers = 16 }
    $env:LARP_DSTORAGE_WORKERS = $StorageWorkers.ToString()
    Write-Host "RX 6600 upload memory reuse enabled for FSR $FsrMode"
}
if ($QualityCandidate) {
    if (!$CardBudgetMb -and !$UseAutomaticCardBudget) { $CardBudgetMb = 7680 }
    if (!$PreloadThreads) { $PreloadThreads = 8; $env:LARP_PRELOAD_THREADS = '8' }
}
if ($QualityCandidate -and !$SavedRayTracing) {
    $env:LARP_GLOBAL_ILLUMINATION_QUALITY = 'low'
    $env:LARP_BVH_QUALITY = 'low'
    $env:LARP_RT_DIRECTIONAL_SHADOWS = 'low'
    $env:LARP_RT_LOCAL_SHADOWS = 'low'
    $env:LARP_RT_LOD_LIGHT_SHADOWS = 'off'
    $env:LARP_RT_DYNAMIC_SHADOWS = 'off'
}
if ($ThirdPerson) { $env:LARP_FIRST_PERSON = 'off' }
if ($DisableMotionBlur) { $env:LARP_MOTION_BLUR = 'off' }
if ($UpscalerSharpening) { $env:LARP_SHARPENING = $UpscalerSharpening }
if ($RetainSlowPipelines) {
    $retentionList = 'slow-pipelines.txt'
    if ($QualityCandidate) {
        $retentionList = 'gameplay-pipelines.txt'
        $env:LARP_RETAIN_PIPELINE_LIMIT = '1280'
    }
    $env:LARP_RETAIN_PIPELINES = Join-Path $here $retentionList
    if (-not (Test-Path -LiteralPath $env:LARP_RETAIN_PIPELINES -PathType Leaf)) { throw "Missing $retentionList." }
}
if ($MeshExact) { $env:LARP_MESH_COUNTS = 'exact' }
if ($CardTimes) { $env:LARP_CARD_TIMES = '1' }
if ($RetainSlowPipelines -and !$ObjectDetailScale) { $ObjectDetailScale = '0.75' }
if ($ObjectDetailScale) { $env:LARP_OBJECT_LOD_SCALE = $ObjectDetailScale }

# Keep frame-time summaries when the shell defaults to warnings.
if (-not $env:RUST_LOG) { $env:RUST_LOG = 'warn' }
$env:RUST_LOG += ',larp_gpu::host=info,larp_gpu::pipeline::make=info,larp_gpu::pipeline::blobs=info'
if ($CardBudgetMb) { $env:RUST_LOG += ',larp_gpu::cardmem=info' }
if ($CardTimes) { $env:RUST_LOG += ',larp_gpu::cardzones=info' }
if ($GraphicsHeapMode -eq 'direct') { $env:RUST_LOG += ',larp_gpu::heapfeed=info' }
if ($env:LARP_DSTORAGE_STAGING_MB) { $env:RUST_LOG += ',larp_gpu::pager=info,larp_hle::modules::dstorage=info' }
if ($TextureDiagnostics) {
    $env:RUST_LOG += ',larp_gpu::texevents=debug,larp_gpu::mips=debug,larp_gpu::pager=debug,larp_gpu::streamed=debug,larp_gpu::finals=debug,larp_gpu::hostmem=debug,larp_hle::modules::dstorage::stats=debug'
    $env:RUST_LOG += ',larp_gpu::texlevels=debug,larp_gpu::nullviews=debug,larp_gpu::descriptor::host::drawstat=debug'
}
# Optional: uncomment to enable MFGUnlocker (DLSS FG on RTX 30-series) or HDR10 output:
# $env:LARP_MFG_UNLOCKER = '1'
# $env:LARP_HDR = '1'

$logs = Join-Path $here 'logs'
$logName = if ($ResolutionPreset -eq 'default') { 'play' } else { "play-$ResolutionPreset" }
if ($ReducePipelineHitches) { $logName += '-pipeline-wait' }
if ($KeepMeshPipelines) { $logName += '-mesh-resident' }
if ($GraphicsHeapMode -eq 'direct') { $logName += '-direct-heap' }
if ($PreloadShaders) { $logName += '-preload' }
if ($RoutePreload) { $logName += '-route-preload' }
if ($ShaderCompatibility) { $logName += '-shader-compatibility' }
if ($PreloadThreads) { $logName += "-preload-threads-$PreloadThreads" }
if ($env:LARP_DSTORAGE_STAGING_MB) { $logName += "-staging-$env:LARP_DSTORAGE_STAGING_MB" }
if ($StorageWorkers) { $logName += "-storage-workers-$StorageWorkers" }
$streamBudget = $opt['stream_budget']
if ($PSBoundParameters.ContainsKey('StreamBudgetOverrideMb')) {
    $streamBudget = $StreamBudgetOverrideMb.ToString()
}
if ($TraceVram) { $logName += "-vram-$streamBudget" }
if ($CardBudgetMb) { $logName += "-card-$CardBudgetMb" }
if ($TextureDetailTest) { $logName += '-textures' }
if ($FullTextures) { $logName += '-full-textures' }
if ($TextureDiagnostics) { $logName += '-texture-diagnostics' }
if ($QualityCandidate) { $logName += '-candidate' }
if ($SavedRayTracing) { $logName += '-saved-rt' }
if ($PhoneSystems) { $logName += '-phone' }
if ($YaoMenu) { $logName += '-yao-menu' }
if ($ThirdPerson) { $logName += '-third-person' }
if ($FsrMode) { $logName += "-fsr-$FsrMode" }
if ($FrameGeneration) { $logName += '-fg-2x' }
if ($experimentalFg) { $logName += "-mvfg-$FgMode" }
if ($DisableMotionBlur) { $logName += '-motion-blur-off' }
if ($UpscalerSharpening) { $logName += "-sharpening-$UpscalerSharpening" }
if ($RetainSlowPipelines) { $logName += '-retained' }
if ($MeshExact) { $logName += '-exact-mesh' }
if ($CardTimes) { $logName += '-card-times' }
if ($ObjectDetailScale) { $logName += "-lod-$ObjectDetailScale" }
if ($PSBoundParameters.ContainsKey('BenchmarkCap')) { $logName += "-cap-$BenchmarkCap" }
if ($TestWithoutFsr) {
    $env:LARP_UPSCALER = 'off'
    $logName += '-ui-fsr-off'
    Write-Host 'UI test: FSR off for this session'
}
if ($TestWindowed) {
    $env:LARP_DISPLAY_MODE = 'windowed'
    $logName += '-ui-windowed'
    Write-Host 'UI test: windowed mode for this session'
}
if ($Fullscreen) {
    $env:LARP_DISPLAY_MODE = 'borderless'
    $logName += '-fullscreen'
    Write-Host 'Game display: borderless fullscreen (Alt+Enter toggles)'
}
if ($TestFullRenderScale) {
    $env:LARP_UPSCALER = 'fsr'
    $env:LARP_UPSCALER_SCALE = '1.0'
    $env:LARP_FRAME_GENERATION = 'off'
    $logName += '-full-render-scale'
    Write-Host 'Render test: FSR native mode, frame generation off'
}
$log = Join-Path $logs "$logName.log"
$args_ = @('run', "`"$title`"", '--execute')
if ($SeriesS) { $args_ += @('--console', 'series-s') } elseif ($QualityCandidate) { $args_ += @('--console', 'series-x') }
if ($streamBudget -ne 'default') { $args_ += @('--stream-budget', $streamBudget) }
if ($CardBudgetMb) { $args_ += @('--card-budget', $CardBudgetMb.ToString()) }
$args_ += '--'
if (-not $Intro) { $args_ += '-skipToIIS' }
Write-Host "game: $title, as an Xbox Series $(if ($SeriesS) { 'S' } else { 'X' })"
$frameCap = if ($env:LARP_FRAME_UNCAPPED) { 'uncapped' } else { "$($env:LARP_FRAME_RATE) FPS cap" }
Write-Host "YAO-ZEN3-RDNA2: $frameCap, stream budget $streamBudget"
if ($RuntimeHotkeys) { Write-Host "Runtime hotkeys: $RuntimeHotkeys" }
if ($CardBudgetMb) { Write-Host "GPU local memory budget: $CardBudgetMb MiB or the lower DXGI budget" }
if ($TraceVram) {
    $vramLog = Join-Path $logs "$logName-memory.csv"
    Write-Host "VRAM logging: dedicated and shared memory usage to $vramLog"
}
Write-Host 'Stall diagnostics: report after one second without a new frame'
Write-Host "log:  $log"
$exe = Join-Path $bin 'larp.exe'
if ($YaoMenu -or $PhoneSystems) {
    $exe = Join-Path $bin 'larp-yao-menu.exe'
}
function Get-YaoRuntimeDigest([string]$path) {
    $hasher = [Security.Cryptography.SHA256]::Create()
    try {
        $stream = [IO.File]::OpenRead($path)
        try { $digest = [BitConverter]::ToString($hasher.ComputeHash($stream)).Replace('-', '') }
        finally { $stream.Dispose() }
    } finally { $hasher.Dispose() }
    return $digest
}
$env:YAO_Q44_PREP = '0'
$env:YAO_Q48_CPU = '0'
if ($EarlyTexturePlacement -and (!$Rx6600Optimized -or $experimentalFg -or $FrameGeneration)) {
    throw 'Early texture placement requires RX 6600 Optimized with frame generation off.'
}
if ($Rx6600Optimized) {
    if ($experimentalFg) { throw 'RX 6600 Optimized requires frame generation Off or 2x.' }
    $exe = Join-Path $bin 'larp-rx6600.exe'
    $rxDigest = 'D235B8B0CA3FDBE125C9BDE268EC0DAE1A7EDFF1320849965AAC6A364CF4E836'
    if ($EarlyTexturePlacement) {
        $exe = Join-Path $bin 'larp-rx6600-prep.exe'
        $rxDigest = 'BA07FE902C4F461805B383F2C4FFAB6C16F78E9C5516DF95AAE820D0F7D90D65'
        $env:YAO_Q44_PREP = '1'
        $env:YAO_Q48_CPU = '1'
        Write-Host 'Early texture placement requested.'
        Write-Host "Q48 CPU preparation requested (worker flag $env:YAO_Q48_CPU)."
    }
    if ((Get-YaoRuntimeDigest $exe) -ne $rxDigest) {
        throw 'RX 6600 Optimized executable failed verification.'
    }
    $env:LARP_Q32_MIP_RESERVE = switch ($TextureCacheReserve) {
        'Auto' { '320' }
        'Off'  { '0' }
        default { $TextureCacheReserve }
    }
    $env:LARP_Q35_CLOCK = '0'
    Write-Host "RX 6600 Optimized | texture reserve $env:LARP_Q32_MIP_RESERVE MiB | CLOCK $env:LARP_Q35_CLOCK"
}
if ($experimentalFg) {
    $exe = Join-Path $bin 'experimental/larp.exe'
    if ((Get-YaoRuntimeDigest $exe) -ne 'E470652930AC61E460622DF3DE4352BC9FD5DF42450523A9C4BB78AAAA670B42') {
        throw 'Unexpected experimental runtime checksum.'
    }
}
if ($YaoMenu) {
    $profile = Join-Path $here 'bin/menu/shvi'
    foreach ($file in @('YaoMenuHost.dll', 'shvi_core.dll', 'plugins/trainer.asi')) {
        if (!(Test-Path -LiteralPath (Join-Path $profile $file) -PathType Leaf)) {
            throw "Yao Menu profile is missing $file. Install the launcher package that includes Yao Menu."
        }
    }
    $env:LARP_LOAD_DLLS = Join-Path $profile 'YaoMenuHost.dll'
    Write-Host 'Yao Menu enabled. Backslash or B / Circle + D-pad Left in Story Mode.'
}
# Keep phone state local to this launch, including when the parent set test flags.
Get-ChildItem env:YAO_PHONE_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
if ($PhoneSystems) {
    if ($experimentalFg) { throw 'Phone Systems requires frame generation Off or 2x.' }
    foreach ($file in @('YaoFirefoxHost.exe','geckodriver.exe','ubo-1.77.4.xpi')) {
        if (!(Test-Path -LiteralPath (Join-Path $bin "phone/$file") -PathType Leaf)) {
            throw "In-game Phone Systems is missing $file."
        }
    }
    $env:YAO_PHONE_FIREFOX_HELPER = Join-Path $bin 'phone/YaoFirefoxHost.exe'
    $env:YAO_PHONE_FIREFOX_BROWSER = '1'
    $env:YAO_PHONE_FIREFOX_YOUTUBE = '1'
    $env:YAO_PHONE_FIREFOX_UBLOCK = '1'
    Write-Host 'In-game Phone Systems enabled.'
}
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Missing executable: $exe" }
if ($env:LARP_RESOLUTION) { Write-Host "resolution override: $env:LARP_RESOLUTION" }
if ($ReducePipelineHitches) { Write-Host "pipeline wait budget: $env:LARP_PIPELINE_WAIT_MS ms per frame" }
if ($PreloadShaders) { Write-Host 'pipeline preload: exits when the startup queue is prepared' }
if ($RoutePreload) { Write-Host 'Route preload: prepare measured pipelines and wait for other pipelines on first use' }
if ($ShaderCompatibility) { Write-Host 'AMD pixel shader compatibility: translate without live quads' }
if ($env:LARP_RETAIN_PIPELINE_LIMIT) { Write-Host "Loading-screen warmup: prepare pipelines from $retentionList before Continue" }
if ($PreloadThreads) { Write-Host "Pipeline workers: $PreloadThreads" }
if ($env:LARP_DSTORAGE_STAGING_MB) { Write-Host "DirectStorage staging: $env:LARP_DSTORAGE_STAGING_MB MiB" }
if ($StorageWorkers) { Write-Host "DirectStorage workers: $StorageWorkers" }
if ($TextureDetailTest -or $FullTextures) { Write-Host "F10 texture detail override: $env:LARP_TEXTURE_DETAIL" }
if ($FsrMode) { Write-Host "FSR $FsrMode, frame generation $env:LARP_FRAME_GENERATION" }
Write-Host "Graphics heap uploads: $GraphicsHeapMode"
if ($DisableMotionBlur) { Write-Host 'Motion blur: off for this session' }
if ($UpscalerSharpening) { Write-Host "Upscaler sharpening: $UpscalerSharpening for this session" }
if ($ThirdPerson) { Write-Host 'Camera: third person for this session' }
if ($SavedRayTracing) {
    Write-Host 'Ray tracing and global illumination: use the saved game settings'
} elseif ($QualityCandidate) {
    Write-Host 'Ray tracing: distant and moving shadows off; sun and local shadows, BVH and global illumination low'
}
if ($MeshExact) { Write-Host 'Mesh experiment: use requested output counts for eligible shaders' }
if ($CardTimes) { Write-Host 'GPU profiling: collect GPU timestamps by shader, copy and queue' }
if ($ObjectDetailScale) { Write-Host "Object detail distance scale: $ObjectDetailScale" }
if ($CheckOnly) {
    Write-Host "Phone browser: $($env:YAO_PHONE_FIREFOX_BROWSER -eq '1'); trainer loaded on launch: $([bool]$env:LARP_LOAD_DLLS)"

    $checksumName = if ($experimentalFg) { [regex]::Escape('experimental/larp.exe') } else { [regex]::Escape((Split-Path -Leaf $exe)) }
    $checksums = @(Get-Content -LiteralPath (Join-Path $here 'BUILD.txt') |
        Select-String "^$checksumName SHA-256: ([A-F0-9]{64})$")
    if ($checksums.Count -ne 1) { throw "Missing build checksum for $exe." }
    $expected = $checksums[0].Matches[0].Groups[1].Value
    $sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $stream = [IO.File]::OpenRead($exe)
        try {
            $actual = [BitConverter]::ToString($sha256.ComputeHash($stream)).Replace('-', '')
        } finally {
            $stream.Dispose()
        }
    } finally {
        $sha256.Dispose()
    }
    if ($actual -ne $expected) {
        throw "Runtime executable does not match the release checksum: $exe"
    }
    Write-Host "runtime executable: $exe"
    Write-Host "arguments: $($args_ -join ' ')"
    Write-Host "controls: $env:LARP_CONTROLS"
    Write-Host "stick tuning: left $env:LARP_LEFT_STICK_DEADZONE/$env:LARP_LEFT_STICK_SENSITIVITY, right $env:LARP_RIGHT_STICK_DEADZONE/$env:LARP_RIGHT_STICK_SENSITIVITY"
    Write-Host "controls file: $env:LARP_CONTROLS_INI"
    Write-Host "runtime hotkeys: $env:LARP_HOTKEYS"
    Write-Host "display mode: $env:LARP_DISPLAY_MODE; FSR scale: $env:LARP_UPSCALER_SCALE; frame generation: $env:LARP_FRAME_GENERATION; FSR version: $env:LARP_FSR_VERSION"
    Write-Host "shader cache: $env:LARP_CACHE_DIR"
    Write-Host "save data: $env:LARP_DATA_DIR"
    Write-Host 'Setup check passed. The game was not started.'
    return
}

New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $env:LARP_DATA_DIR, $logs | Out-Null
Set-Location -LiteralPath $here
$env:LARP_TEST_FULL_BACKEND = Join-Path $bin 'rdna2-shaders'
# Yao Menu M6. A confirmed request is applied only before the process starts.
$garage = Join-Path $here 'CarGarage'
$garageTool = Join-Path $bin 'car-garage/launch.py'
$garagePython = Get-Command py.exe -ErrorAction SilentlyContinue
$garageRestart = $false
do {
    $restarting = $garageRestart
    $garageRestart = $false
    $env:YAO_GARAGE_DIR = $null
    if ($YaoMenu -and $garagePython -and (Test-Path -LiteralPath $garageTool)) {
        & $garagePython.Source -3 -B $garageTool prepare
        if ($LASTEXITCODE -eq 0) {
            $env:YAO_GARAGE_DIR = $garage + '\'
        } elseif ((Test-Path -LiteralPath (Join-Path $garage 'committing.json')) -or $restarting) {
            throw 'Car Garage could not verify the save. Game launch stopped.'
        } else {
            Write-Warning 'Car Garage unavailable for this save. No swap applied.'
        }
    }
    if (Test-Path -LiteralPath (Join-Path $garage 'committing.json')) {
        throw 'An interrupted garage exchange needs recovery before starting.'
    }

$p = Start-Process -FilePath $exe -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
$hotkeyScript = if ($experimentalFg) { 'experimental/menu-hotkey.ps1' } else { 'menu-hotkey.ps1' }
$hotkeyArguments = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File',
    ('"' + (Join-Path $bin $hotkeyScript) + '"'), '-GameProcessId', $p.Id,'-MenuVirtualKey',$menuVirtualKey)
try {
    Start-Process -FilePath 'powershell.exe' -ArgumentList $hotkeyArguments -WindowStyle Hidden
} catch {
    Write-Warning "Could not start the menu hotkey: $_"
}
if ($TraceVram) {
    try {
        $memoryLog = [IO.StreamWriter]::new($vramLog, $false)
        try {
            $memoryLog.AutoFlush = $true
            $memoryLog.WriteLine('utc,adapter_instance,dedicated_bytes,shared_bytes')
            while (-not $p.WaitForExit(1000)) {
                $time = [DateTimeOffset]::UtcNow.ToString('o')
                $gpuMemory = Get-CimInstance -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -Filter "Name LIKE 'pid[_]$($p.Id)[_]%'"
                foreach ($adapter in $gpuMemory) {
                    $memoryLog.WriteLine(('{0},{1},{2},{3}' -f $time, $adapter.Name, $adapter.DedicatedUsage, $adapter.SharedUsage))
                }
            }
        } finally {
            $memoryLog.Dispose()
        }
    } catch {
        Write-Warning "GPU memory logging stopped: $_"
    }
}
if ($env:YAO_GARAGE_DIR) {
    $restartPath = Join-Path $garage "restart-$($p.Id).txt"
    $requestPath = Join-Path $garage 'garage-request.txt'
    $waiting = $null
    $lastAttempt = ''
    while (-not $p.WaitForExit(750)) {
        if (-not [IO.File]::Exists($restartPath)) { $waiting = $null; continue }
        if (!$waiting) {
            $waiting = [DateTime]::UtcNow
            $lastAttempt = ''
        }
        if (([DateTime]::UtcNow - $waiting).TotalSeconds -gt 90 -or ![IO.File]::Exists($requestPath)) {
            [IO.File]::Delete($restartPath)
            continue
        }
        $slot = @(Get-ChildItem -Path (Join-Path $env:LARP_DATA_DIR '7952987A/saves/*/*/SARC0015~*/v*/0') -File -ErrorAction SilentlyContinue)
        if ($slot.Count -ne 1) { continue }
        $stamp = $slot[0].LastWriteTimeUtc
        if ($stamp -lt [IO.File]::GetLastWriteTimeUtc($requestPath) -or
            ([DateTime]::UtcNow - $stamp).TotalSeconds -lt 2 -or $stamp.Ticks -eq $lastAttempt) { continue }
        $lastAttempt = $stamp.Ticks
        & $garagePython.Source -3 -B $garageTool verify
        if ($LASTEXITCODE -ne 0 -or $p.HasExited -or ![IO.File]::Exists($restartPath) -or
            ![IO.File]::Exists($requestPath) -or ![IO.File]::Exists($slot[0].FullName) -or
            [IO.File]::GetLastWriteTimeUtc($slot[0].FullName) -ne $stamp) { continue }
        $p.Refresh()
        # LARP handles SC_CLOSE through the title suspend path. WM_CLOSE alone misses it.
        if (-not ('Yao.YaoGarageWindow' -as [type])) {
            Add-Type -Name YaoGarageWindow -Namespace Yao -MemberDefinition '[System.Runtime.InteropServices.DllImport("user32.dll", EntryPoint="PostMessageW")] public static extern bool PostMessage(System.IntPtr window, uint message, System.UIntPtr wparam, System.IntPtr lparam);'
        }
        $p.Refresh()
        if ($p.HasExited -or ![IO.File]::Exists($restartPath) -or ![IO.File]::Exists($requestPath)) { continue }
        if ($p.MainWindowHandle -ne [IntPtr]::Zero -and
            [Yao.YaoGarageWindow]::PostMessage($p.MainWindowHandle,0x112,[UIntPtr]::new([uint32]0xF060),[IntPtr]::Zero)) {
            $garageRestart = $p.WaitForExit(30000)
            if ($garageRestart) { break }
            Write-Warning 'Game did not close. Restart cancelled.' 
        }
        [IO.File]::Delete($restartPath)
    }
    if ($p.HasExited -and [IO.File]::Exists($restartPath)) { [IO.File]::Delete($restartPath) }
}

$p.WaitForExit()
Get-Content "$log.err" | Add-Content $log
Remove-Item -LiteralPath "$log.err"
Add-Content -LiteralPath $log -Value "launcher exit $($p.ExitCode)"
Write-Host "exit $($p.ExitCode)"
if ($p.ExitCode -ne 0) { $garageRestart = $false }
} while ($garageRestart)
exit $p.ExitCode
