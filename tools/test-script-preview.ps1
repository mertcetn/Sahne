#Requires -Version 7.0
param(
    [switch] $SkipBuild,
    [string[]] $Cases
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Script preview validation requires Windows' }
. (Join-Path $PSScriptRoot 'sandbox-process.ps1')

$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$run = Join-Path $repo "target/script-preview-validation/$([guid]::NewGuid().ToString('N'))"
$packages = Join-Path $run 'packages'
$preview = Join-Path $repo 'target/release/wallpaper-preview.exe'
$worker = Join-Path $repo 'target/release/wallpaper-sandbox-probe.exe'
$revision = git -C $repo rev-parse HEAD
if ($LASTEXITCODE -ne 0) { throw 'Could not identify the validation source revision' }
$workingTree = git -C $repo status --porcelain
if ($LASTEXITCODE -ne 0) { throw 'Could not identify the validation working tree state' }

$catalog = @(
    @{ Name = 'changed'; Changed = 'true'; Script = '(document) => { document.getElementById("status").textContent = "Updated"; }' }
    @{ Name = 'unchanged'; Changed = 'false'; Script = '(document) => { document.getElementById("status").textContent = "Ready"; }' }
    @{ Name = 'promise-edit'; Changed = 'true'; Script = '(document) => Promise.resolve().then(() => { document.getElementById("status").textContent = "Updated"; })' }
    @{ Name = 'invalid-edit'; Script = '(document) => { document.getElementById("status").textContent = String.fromCharCode(0); }' }
    @{ Name = 'script-error'; Script = '() => { throw new Error("private-fixture-error"); }' }
    @{ Name = 'promise-budget'; Script = '(document) => { document.getElementById("status").textContent = "Updated"; for (let i = 0; i < 65; i++) Promise.resolve().then(() => {}); }' }
    @{ Name = 'promise-at-limit'; Changed = 'true'; Script = '(document) => { document.getElementById("status").textContent = "Updated"; for (let i = 0; i < 64; i++) Promise.resolve().then(() => {}); }' }
    @{ Name = 'promise-rejection'; Script = '(document) => { document.getElementById("status").textContent = "Updated"; return Promise.reject(new Error("private-fixture-error")); }' }
    @{ Name = 'dom-over-limit-caught'; Script = '(document) => { document.getElementById("status").textContent = "Updated"; try { for (let i = 0; i < 255; i++) document.getElementById("status"); } catch (error) { if (!(error instanceof RangeError)) throw error; } }' }
    @{ Name = 'dom-at-limit'; Changed = 'true'; Script = '(document) => { document.getElementById("status").textContent = "Updated"; for (let i = 0; i < 254; i++) document.getElementById("status"); }' }
    @{ Name = 'scene-edits-at-limit'; Changed = 'true'; Targets = 32; Script = '(document) => { for (let i = 0; i < 32; i++) { const node = document.getElementById("status" + i); const style = node.style; node.textContent = "Staged"; node.textContent = "Updated"; style.color = [1, 2, 3, 255]; style.color = [4, 5, 6, 255]; } }' }
    @{ Name = 'initial-scene-edits-over-limit'; Targets = 33; BeforeLaunch = 'edit count outside bounds'; Script = '() => {}' }
    @{ Name = 'missing-script' }
    @{ Name = 'lifecycle-promise'; Lifecycle = $true; Changed = 'true'; Script = '(() => { let phase = 0; return { pause() { return Promise.resolve().then(() => { phase = 1; }); }, resume() { if (phase !== 1) throw new Error("private-fixture-error"); phase = 2; }, tick(document) { if (phase !== 2) throw new Error("private-fixture-error"); document.getElementById("status").textContent = "Resumed"; } }; })()' }
    @{ Name = 'lifecycle-resume-rejected'; Lifecycle = $true; Script = '({ pause() {}, resume() { return Promise.reject(new Error("private-fixture-error")); }, tick(document) { document.getElementById("status").textContent = "Unexpected"; } })' }
    @{ Name = 'lifecycle-scheduled'; Lifecycle = $true; Ticks = 1; Changed = 'true'; Script = '(() => { let resumed = false; return { intervalMs: 32, pause() {}, resume() { resumed = true; }, tick(document) { if (!resumed) throw new Error("private-fixture-error"); document.getElementById("status").textContent = "Timer ran"; } }; })()' }
    @{ Name = 'lifecycle-repeated'; Lifecycle = $true; Ticks = 3; Changed = 'true'; Script = '(() => { let calls = 0; return { intervalMs: 16, tickCount: 3, pause() {}, resume() {}, tick(document) { const element = document.getElementById("status"); if (calls > 0 && element.textContent !== "Tick " + calls) throw new Error("private-fixture-error"); element.textContent = "Tick " + (++calls); } }; })()' }
    @{ Name = 'lifecycle-repeated-rejected'; Lifecycle = $true; Script = '(() => { let calls = 0; return { intervalMs: 16, tickCount: 3, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Tick " + (++calls); if (calls === 2) throw new Error("private-fixture-error"); } }; })()'; RejectTick = $true }
    @{ Name = 'lifecycle-stable-callbacks'; Lifecycle = $true; Ticks = 2; Changed = 'true'; Script = '(() => { let reads = 0, calls = 0; const callbacks = { intervalMs: 32, tickCount: 2, pause() { callbacks.resume = () => { throw new Error("private-fixture-error"); }; }, resume() {}, get tick() { if (++reads !== 1) throw new Error("private-fixture-error"); return (document) => { document.getElementById("status").textContent = "Tick " + (++calls); }; } }; return callbacks; })()' }
    @{ Name = 'lifecycle-stable-dom-helpers'; Lifecycle = $true; Ticks = 2; Changed = 'true'; Script = '(() => { let calls = 0, helperCalls = 0; const original = Number.isInteger; Number.isInteger = (value) => { helperCalls++; return original(value); }; return { intervalMs: 32, tickCount: 2, pause() {}, resume() {}, tick(document) { const node = document.getElementById("status"); node.style.color = [1, 2, 3, 255]; if (helperCalls !== 0) throw new Error("private-fixture-error"); node.textContent = "Tick " + (++calls); } }; })()' }
    @{ Name = 'lifecycle-invalid-delay'; Lifecycle = $true; InvalidDelay = $true; Script = '({ intervalMs: 32.5, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'lifecycle-invalid-count'; Lifecycle = $true; InvalidDelay = $true; Script = '({ intervalMs: 16, tickCount: 4, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'lifecycle-live'; Live = $true; Script = '(() => { let phase = 0, calls = 0; return { intervalMs: 32, pause() { phase = 1; }, resume() { if (phase !== 1) throw new Error("private-fixture-error"); phase = 2; }, tick(document) { if (phase !== 2) throw new Error("private-fixture-error"); document.getElementById("status").textContent = "Tick " + (++calls); } }; })()' }
    @{ Name = 'lifecycle-live-rejected'; Live = $true; Preserved = '1 preserved after worker callback rejection'; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Tick " + (++calls); if (calls === 2) throw new Error("private-fixture-error"); } }; })()' }
    @{ Name = 'lifecycle-live-unresolved'; Live = $true; Preserved = '1 preserved after worker callback rejection'; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Tick " + (++calls); if (calls === 2) return new Promise(() => {}); } }; })()' }
    # The second callback stages a write before a finite workload that exceeds its deadline.
    @{ Name = 'lifecycle-live-deadline'; Live = $true; Preserved = '1 preserved after worker callback rejection'; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { const node = document.getElementById("status"); node.textContent = "Tick " + (++calls); if (calls === 2) { let sum = 0; for (let i = 0; i < 1000000000; i++) sum += i; node.textContent = String(sum); } } }; })()' }
    @{ Name = 'lifecycle-live-invalid-edit'; Live = $true; Preserved = '2 preserved after host scene rejection'; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { const element = document.getElementById("status"); element.textContent = "Accepted"; if (++calls === 3) { element.style.color = [1, 2, 3, 255]; element.textContent = String.fromCharCode(0); } } }; })()' }
    @{ Name = 'intake-valid'; Intake = $true; Script = '() => { throw new Error("private-fixture-error"); }'; HtmlBytes = 128 * 1024 }
    @{ Name = 'intake-invalid-manifest'; Intake = $true; Manifest = '{'; Reject = 'validation' }
    @{ Name = 'intake-missing-script'; Intake = $true; Reject = 'validation' }
    @{ Name = 'intake-invalid-html'; Intake = $true; Script = '() => {}'; Html = '<unknown></unknown>'; Reject = 'compilation' }
    @{ Name = 'intake-invalid-css'; Intake = $true; Script = '() => {}'; Html = '<span style="position:fixed">Ready</span>'; Reject = 'compilation' }
    @{ Name = 'intake-custom-font-face'; Intake = $true; Script = '() => {}'; Css = '@font-face {font-family:Fixture;src:url(fixture.ttf)}'; Font = $true; Reject = 'compilation' }
    @{ Name = 'intake-custom-font-family'; Intake = $true; Script = '() => {}'; Css = '#status {font-family:Fixture}'; Reject = 'compilation' }
    @{ Name = 'intake-image'; Intake = $true; Image = 'valid' }
    @{ Name = 'intake-invalid-image'; Intake = $true; Image = 'invalid'; Reject = 'compilation' }
    @{ Name = 'intake-missing-image'; Intake = $true; Image = 'missing'; Reject = 'compilation' }
    # Single-row RGBA8 PNGs with transparent pixels, at and above the width limit.
    @{ Name = 'intake-image-width-at-limit'; Intake = $true; Image = 'valid'; ImageBytes = 'iVBORw0KGgoAAAANSUhEUgAAEAAAAAABCAYAAABeIWt8AAAAJ0lEQVR4nO3BMQEAAADCoPVPbQwfoAAAAAAAAAAAAAAAAAAAAIDeBkABAAEK6/inAAAAAElFTkSuQmCC' }
    @{ Name = 'intake-image-width-over-limit'; Intake = $true; Image = 'valid'; ImageBytes = 'iVBORw0KGgoAAAANSUhEUgAAEAEAAAABCAYAAACx4wBCAAAAJ0lEQVR4nO3BMQEAAADCoPVPbQ0PoAAAAAAAAAAAAAAAAAAAAIAeDEAFAAGMWrldAAAAAElFTkSuQmCC'; Reject = 'compilation' }
    @{ Name = 'intake-html-over-limit'; Intake = $true; Script = '() => {}'; HtmlBytes = (1024 * 1024) + 1; Reject = 'compilation' }
    @{ Name = 'intake-html-at-limit'; Intake = $true; Script = '() => {}'; HtmlBytes = 1024 * 1024 }
    @{ Name = 'intake-css-total-at-limit'; Intake = $true; Script = '() => {}'; CssTotalBytes = 1024 * 1024 }
    @{ Name = 'intake-css-total-over-limit'; Intake = $true; Script = '() => {}'; CssTotalBytes = (1024 * 1024) + 1; Reject = 'compilation' }
    @{ Name = 'intake-stylesheet-count-at-limit'; Intake = $true; Script = '() => {}'; StylesheetCount = 16 }
    @{ Name = 'intake-stylesheet-count-over-limit'; Intake = $true; Script = '() => {}'; StylesheetCount = 17; Reject = 'compilation' }
    @{ Name = 'intake-worker-timeout'; Intake = $true; IntakeFault = 'worker-timeout'; Script = '() => {}'; ExpectLine = 'Package intake watchdog stopped helper.' }
    @{ Name = 'intake-worker-exit'; Intake = $true; IntakeFault = 'worker-exit'; Script = '() => {}'; ExpectLine = 'Package intake detected early helper exit.' }
    @{ Name = 'intake-worker-failure'; Intake = $true; IntakeFault = 'worker-failure'; Script = '() => {}'; ExpectLine = 'Package intake detected abnormal helper exit.' }
    @{ Name = 'intake-truncated-response'; Intake = $true; IntakeFault = 'truncated-response'; Script = '() => {}'; ExpectLine = 'Package intake rejected truncated helper response.' }
    @{ Name = 'intake-oversized-response'; Intake = $true; IntakeFault = 'oversized-response'; Script = '() => {}'; ExpectLine = 'Package intake rejected oversized helper response.' }
    @{ Name = 'isolated-script-changed'; Isolated = $true; Script = '(document) => { document.getElementById("status").textContent = "Updated"; }' }
    @{ Name = 'isolated-script-unchanged'; Isolated = $true; Changed = 'false'; Script = '(document) => { document.getElementById("status").textContent = "Ready"; }' }
    @{ Name = 'isolated-script-dom-at-limit'; Isolated = $true; Script = '(document) => { document.getElementById("status").textContent = "Updated"; for (let i = 0; i < 254; i++) document.getElementById("status"); }' }
    @{ Name = 'isolated-script-dom-over-limit-caught'; Isolated = $true; RuntimeReject = $true; Script = '(document) => { document.getElementById("status").textContent = "Updated"; try { for (let i = 0; i < 255; i++) document.getElementById("status"); } catch (error) { if (!(error instanceof RangeError)) throw error; } }' }
    @{ Name = 'isolated-script-scene-edits-at-limit'; Isolated = $true; Targets = 32; Script = '(document) => { for (let i = 0; i < 32; i++) { const node = document.getElementById("status" + i); const style = node.style; node.textContent = "Staged"; node.textContent = "Updated"; style.color = [1, 2, 3, 255]; style.color = [4, 5, 6, 255]; } }' }
    @{ Name = 'isolated-script-no-module-loader'; Isolated = $true; ModuleSource = 'export const value = 1;'; Script = '(document) => import("./fixture-module.js").then(() => { throw new Error("private-fixture-error"); }, () => { document.getElementById("status").textContent = "Updated"; })' }
    @{ Name = 'isolated-script-source-at-limit'; Isolated = $true; ScriptBytes = 32 * 1024; Script = '(document) => { document.getElementById("status").textContent = "Updated"; }' }
    @{ Name = 'isolated-script-source-over-limit'; Isolated = $true; ScriptBytes = (32 * 1024) + 1; Script = '(document) => { document.getElementById("status").textContent = "Updated"; }'; Reject = 'script preparation' }
    @{ Name = 'isolated-script-source-nul'; Isolated = $true; Script = '() => {}'; ScriptSuffix = [byte[]]@(0); Reject = 'script preparation' }
    @{ Name = 'isolated-script-source-invalid-utf8'; Isolated = $true; Script = '() => {}'; ScriptSuffix = [byte[]]@(0xc3, 0x28); Reject = 'validation' }
    @{ Name = 'isolated-script-runtime-rejected'; Isolated = $true; Script = '() => { throw new Error("private-fixture-error"); }'; RuntimeReject = $true }
    @{ Name = 'isolated-script-too-many-bindings'; Isolated = $true; Targets = 33; Script = '() => {}'; Reject = 'script preparation' }
    @{ Name = 'isolated-script-missing-source'; Isolated = $true; Reject = 'validation' }
    @{ Name = 'isolated-script-invalid-stylesheet'; Isolated = $true; Css = '#status {position:fixed}'; Script = '() => {}'; Reject = 'compilation' }
    @{ Name = 'isolated-script-invalid-manifest'; Isolated = $true; Live = $true; Manifest = '{'; Reject = 'validation' }
    @{ Name = 'isolated-script-manifest-traversal'; Isolated = $true; Live = $true; Manifest = '{"formatVersion":1,"apiVersion":1,"id":"probe.integration","name":"Script preview validation","entry":"../index.html","script":"update.js","permissions":[],"preferredFps":30}'; Script = '() => {}'; Reject = 'validation' }
    @{ Name = 'isolated-script-permission-denied'; Isolated = $true; Live = $true; Manifest = '{"formatVersion":1,"apiVersion":1,"id":"probe.integration","name":"Script preview validation","entry":"index.html","script":"update.js","permissions":["network"],"preferredFps":30}'; Script = '() => {}'; Reject = 'validation' }
    @{ Name = 'isolated-script-css-traversal'; Isolated = $true; Live = $true; Html = '<link rel="stylesheet" href="../style.css"><span id="status" style="width:400px;height:24px">Ready</span>'; Script = '() => {}'; Reject = 'compilation' }
    @{ Name = 'isolated-script-css-nonfinite'; Isolated = $true; Live = $true; Html = '<span id="status" style="width:NaNpx;height:24px">Ready</span>'; Script = '() => {}'; Reject = 'compilation' }
    @{ Name = 'isolated-script-custom-font-face'; Isolated = $true; Live = $true; Css = '@font-face {font-family:Fixture;src:url(fixture.ttf)}'; Font = $true; Script = '() => {}'; Reject = 'compilation' }
    @{ Name = 'isolated-script-invalid-png'; Isolated = $true; Live = $true; Image = 'invalid'; Script = '() => {}'; Reject = 'compilation' }
    @{ Name = 'isolated-script-live-with-png'; Isolated = $true; OneShotTimer = $true; Image = 'valid'; Script = '(() => { setTimeout((document) => { document.getElementById("title").textContent = "PNG and script updated"; }, 32); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-missing-png'; Isolated = $true; Image = 'missing'; Script = '() => {}'; Reject = 'compilation' }
    @{ Name = 'isolated-script-scheduled'; Isolated = $true; Lifecycle = $true; Ticks = 3; Changed = 'true'; Script = '(() => { let calls = 0; return { intervalMs: 16, tickCount: 3, pause() {}, resume() {}, tick(document) { const node = document.getElementById("status"); if (calls > 0 && node.textContent !== "Tick " + calls) throw new Error("private-fixture-error"); node.textContent = "Tick " + (++calls); } }; })()' }
    @{ Name = 'isolated-lifecycle-promise-at-limit'; Isolated = $true; Lifecycle = $true; Ticks = 1; Changed = 'true'; Script = '(() => { let phase = 0; const queue = (next) => { for (let i = 0; i < 64; i++) Promise.resolve().then(() => { if (i === 63) phase = next; }); }; return { intervalMs: 16, pause() { queue(1); }, resume() { if (phase !== 1) throw new Error("private-fixture-error"); queue(2); }, tick(document) { if (phase !== 2) throw new Error("private-fixture-error"); document.getElementById("status").textContent = "Updated"; } }; })()' }
    @{ Name = 'isolated-lifecycle-pause-promise-over-limit'; Isolated = $true; Lifecycle = $true; RejectPause = $true; Script = '({ intervalMs: 16, pause() { for (let i = 0; i < 65; i++) Promise.resolve().then(() => {}); }, resume() {}, tick() {} })' }
    @{ Name = 'isolated-lifecycle-resume-promise-over-limit'; Isolated = $true; Lifecycle = $true; Script = '({ intervalMs: 16, pause() {}, resume() { for (let i = 0; i < 65; i++) Promise.resolve().then(() => {}); }, tick() {} })' }
    @{ Name = 'isolated-lifecycle-stable-callbacks'; Isolated = $true; Lifecycle = $true; Ticks = 2; Changed = 'true'; Script = '(() => { let reads = 0, calls = 0; const callbacks = { intervalMs: 32, tickCount: 2, pause() { callbacks.resume = () => { throw new Error("private-fixture-error"); }; }, resume() {}, get tick() { if (++reads !== 1) throw new Error("private-fixture-error"); return (document) => { document.getElementById("status").textContent = "Tick " + (++calls); }; } }; return callbacks; })()' }
    @{ Name = 'isolated-lifecycle-stable-dom-helpers'; Isolated = $true; Lifecycle = $true; Ticks = 2; Changed = 'true'; Script = '(() => { let calls = 0, helperCalls = 0; const original = Number.isInteger; Number.isInteger = (value) => { helperCalls++; return original(value); }; return { intervalMs: 32, tickCount: 2, pause() {}, resume() {}, tick(document) { const node = document.getElementById("status"); node.style.color = [1, 2, 3, 255]; if (helperCalls !== 0) throw new Error("private-fixture-error"); node.textContent = "Tick " + (++calls); } }; })()' }
    @{ Name = 'isolated-script-invalid-timer'; Isolated = $true; Lifecycle = $true; InvalidDelay = $true; Script = '({ intervalMs: 16, tickCount: 4, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-timer-maximum'; Isolated = $true; Lifecycle = $true; Ticks = 1; Changed = 'true'; Script = '({ intervalMs: 1000, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Updated"; } })' }
    @{ Name = 'isolated-script-timer-below-minimum'; Isolated = $true; Lifecycle = $true; InvalidDelay = $true; Script = '({ intervalMs: 15, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-timer-above-maximum'; Isolated = $true; Lifecycle = $true; InvalidDelay = $true; Script = '({ intervalMs: 1001, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-timer-fractional'; Isolated = $true; Lifecycle = $true; InvalidDelay = $true; Script = '({ intervalMs: 32.5, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-timer-nonfinite'; Isolated = $true; Lifecycle = $true; InvalidDelay = $true; Script = '({ intervalMs: Infinity, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-timer-undefined'; Isolated = $true; Lifecycle = $true; Ticks = 0; Changed = 'true'; Script = '({ intervalMs: undefined, tickCount: undefined, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Updated"; } })' }
    @{ Name = 'isolated-script-timer-null'; Isolated = $true; Lifecycle = $true; InvalidDelay = $true; Script = '({ intervalMs: null, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-timer-string'; Isolated = $true; Lifecycle = $true; InvalidDelay = $true; Script = '({ intervalMs: "16", pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-timer-null-count'; Isolated = $true; Lifecycle = $true; InvalidDelay = $true; Script = '({ intervalMs: 16, tickCount: null, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-timer-count-without-interval'; Isolated = $true; Lifecycle = $true; InvalidDelay = $true; Script = '({ tickCount: 1, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-live'; Isolated = $true; Live = $true; Script = '(() => { let phase = 0, calls = 0; return { intervalMs: 32, pause() { phase = 1; }, resume() { if (phase !== 1) throw new Error("private-fixture-error"); phase = 2; }, tick(document) { if (phase !== 2) throw new Error("private-fixture-error"); document.getElementById("status").textContent = "Tick " + (++calls); } }; })()' }
    @{ Name = 'isolated-script-live-missing-interval'; Isolated = $true; Live = $true; InvalidDelay = $true; Script = '({ pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-live-forbidden-tick-count'; Isolated = $true; Live = $true; InvalidDelay = $true; Script = '({ intervalMs: 32, tickCount: 1, pause() {}, resume() {}, tick() {} })' }
    @{ Name = 'isolated-script-live-registered-interval'; Isolated = $true; Live = $true; Script = '(() => { let phase = 0, calls = 0; const register = setInterval; if (register((document) => { if (phase !== 2 || typeof setInterval !== "undefined") throw new Error("private-fixture-error"); let rejected = false; try { register(() => {}, 32); } catch (_) { rejected = true; } if (!rejected) throw new Error("private-fixture-error"); document.getElementById("status").textContent = "Tick " + (++calls); }, 32) !== 1) throw new Error("private-fixture-error"); return { pause() { phase = 1; }, resume() { if (phase !== 1) throw new Error("private-fixture-error"); phase = 2; } }; })()' }
    @{ Name = 'isolated-script-live-two-intervals'; Isolated = $true; IntervalCancel = $true; Script = '(() => { const first = setInterval((document) => { let refused = false; try { clearInterval(second); } catch (_) { refused = true; } if (!refused) throw new Error("private-fixture-error"); document.getElementById("status").textContent = "First"; clearInterval(first); }, 32); const second = setInterval((document) => { const node = document.getElementById("status"); if (node.textContent !== "First" || second === first) throw new Error("private-fixture-error"); node.textContent = "Second"; clearInterval(second); }, 96); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-registered-interval-invalid-delay'; Isolated = $true; Live = $true; InvalidDelay = $true; Script = '(() => { setInterval(() => {}, "32"); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-registered-interval-conflict'; Isolated = $true; Live = $true; InvalidDelay = $true; Script = '(() => { setInterval(() => {}, 32); return { intervalMs: 32, pause() {}, resume() {}, tick() {} }; })()' }
    @{ Name = 'isolated-script-live-interval-cancel'; Isolated = $true; IntervalCancel = $true; Script = '(() => { let calls = 0; const handle = setInterval((document) => { const tick = ++calls; document.getElementById("status").textContent = "Tick " + tick; if (tick === 1) { let rejected = false; try { clearInterval(handle + 1); } catch (_) { rejected = true; } if (!rejected) throw new Error("private-fixture-error"); } if (tick === 2) clearInterval(handle); }, 32); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-interval-cancel-in-setup'; Isolated = $true; Live = $true; InvalidDelay = $true; Script = '(() => { const handle = setInterval(() => {}, 32); clearInterval(handle); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-interval-cancel-invalid-edit'; Isolated = $true; Live = $true; Preserved = '1 preserved after host scene rejection'; Script = '(() => { let calls = 0; const handle = setInterval((document) => { const status = document.getElementById("status"); status.textContent = "Accepted"; if (++calls === 2) { clearInterval(handle); status.style.color = [1, 2, 3, 255]; status.textContent = String.fromCharCode(0); } }, 32); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-interval-cancel-rejected-promise'; Isolated = $true; Live = $true; RuntimeReject = $true; Script = '(() => { let calls = 0; const handle = setInterval((document) => { document.getElementById("status").textContent = "Tick " + (++calls); if (calls === 2) { clearInterval(handle); return Promise.reject(new Error("private-fixture-error")); } }, 32); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-timeout'; Isolated = $true; OneShotTimer = $true; Script = '(() => { let phase = 0; if (setTimeout((document) => { if (phase !== 2 || typeof setTimeout !== "undefined" || typeof clearInterval !== "undefined") throw new Error("private-fixture-error"); document.getElementById("status").textContent = "Once"; }, 32) !== 1) throw new Error("private-fixture-error"); return { pause() { phase = 1; }, resume() { if (phase !== 1) throw new Error("private-fixture-error"); phase = 2; } }; })()' }
    @{ Name = 'isolated-script-live-mixed-timers'; Isolated = $true; IntervalCancel = $true; Script = '(() => { const interval = setInterval((document) => { document.getElementById("status").textContent = "Interval"; clearInterval(interval); }, 32); setTimeout((document) => { const node = document.getElementById("status"); if (node.textContent !== "Interval") throw new Error("private-fixture-error"); node.textContent = "Timeout"; }, 96); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-timeout-replacement'; Isolated = $true; OneShotTimer = $true; Script = '(() => { const old = setTimeout(() => { throw new Error("private-fixture-error"); }, 32); clearTimeout(old); const current = setTimeout((document) => { document.getElementById("status").textContent = "Replacement"; }, 32); let rejected = false; try { clearTimeout(old); } catch (_) { rejected = true; } if (old === current || !rejected) throw new Error("private-fixture-error"); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-timeout-registration-limit'; Isolated = $true; Live = $true; InvalidDelay = $true; Script = '(() => { for (let i = 0; i < 64; i++) clearTimeout(setTimeout(() => {}, 32)); setTimeout(() => {}, 32); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-pending-timeout-cancel'; Isolated = $true; OneShotTimer = $true; Script = '(() => { const first = setTimeout((document) => { clearTimeout(third); Promise.resolve().then(() => { clearTimeout(second); let rejected = false; try { clearTimeout(first); } catch (_) { rejected = true; } if (!rejected) throw new Error("private-fixture-error"); document.getElementById("status").textContent = "Cancelled pending timers"; }); }, 32); const second = setTimeout(() => { throw new Error("private-fixture-error"); }, 128); const third = setTimeout(() => { throw new Error("private-fixture-error"); }, 256); return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-timer-capacity'; Isolated = $true; Live = $true; Script = '(() => { let count = 0; for (let i = 0; i < 64; i++) { const handle = setTimeout((document) => { if (++count !== handle) throw new Error("private-fixture-error"); document.getElementById("status").textContent = "Timer " + count; }, 32); if (handle !== i + 1) throw new Error("private-fixture-error"); } return { pause() {}, resume() {} }; })()' }
    @{ Name = 'isolated-script-live-host-globals'; Isolated = $true; Live = $true; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { if (typeof console !== "undefined" || typeof print !== "undefined" || typeof fetch !== "undefined" || typeof require !== "undefined" || typeof std !== "undefined" || typeof os !== "undefined") throw new Error("private-fixture-error"); document.getElementById("status").textContent = "Tick " + (++calls); } }; })()' }
    @{ Name = 'isolated-script-live-rejected'; Isolated = $true; Live = $true; RuntimeReject = $true; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Tick " + (++calls); if (calls === 2) throw new Error("private-fixture-error"); } }; })()' }
    @{ Name = 'isolated-script-live-nonfinite-color'; Isolated = $true; Live = $true; RuntimeReject = $true; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { const status = document.getElementById("status"); status.textContent = "Tick " + (++calls); if (calls === 2) status.style.color = [NaN, Infinity, 0, 255]; } }; })()' }
    @{ Name = 'isolated-script-live-out-of-range-color'; Isolated = $true; Live = $true; RuntimeReject = $true; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { const status = document.getElementById("status"); status.textContent = "Tick " + (++calls); if (calls === 2) status.style.color = [256, -1, 0, 255]; } }; })()' }
    @{ Name = 'isolated-script-live-unresolved'; Isolated = $true; Live = $true; Preserved = '1 preserved after worker callback rejection'; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Tick " + (++calls); if (calls === 2) return new Promise(() => {}); } }; })()' }
    @{ Name = 'isolated-script-live-atomic-reject'; Isolated = $true; Live = $true; Preserved = '2 preserved after host scene rejection'; Html = '<span id="first" style="width:400px;height:24px">First</span><span id="status" style="width:400px;height:24px">Ready</span>'; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { const status = document.getElementById("status"); status.textContent = "Accepted"; if (++calls === 3) { document.getElementById("first").textContent = "Uncommitted"; status.textContent = String.fromCharCode(0); } } }; })()' }
    @{ Name = 'isolated-script-live-promise-at-limit'; Isolated = $true; Live = $true; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { const status = document.getElementById("status"); const tick = ++calls; for (let job = 0; job < 64; job++) Promise.resolve().then(() => { if (job === 63) status.textContent = "Tick " + tick; }); } }; })()' }
    @{ Name = 'isolated-script-live-promise-over-limit'; Isolated = $true; Live = $true; RuntimeReject = $true; Script = '(() => { let calls = 0; return { intervalMs: 32, pause() {}, resume() {}, tick(document) { const status = document.getElementById("status"); status.textContent = "Tick " + (++calls); if (calls === 2) { for (let job = 0; job < 65; job++) Promise.resolve().then(() => {}); } } }; })()' }
    @{ Name = 'isolated-script-ack-pressure'; Isolated = $true; AckPressure = $true; Script = '(() => { let calls = 0; return { intervalMs: 16, pause() {}, resume() {}, tick(document) { const node = document.getElementById("status"); if (calls > 0 && node.textContent !== "Tick " + calls) throw new Error("private-fixture-error"); node.textContent = "Tick " + (++calls); } }; })()' }
    @{ Name = 'isolated-script-write-stall'; Isolated = $true; WriteStall = $true; ScriptBytes = 32 * 1024; Script = '(document) => { document.getElementById("status").textContent = "Updated"; }' }
    @{ Name = 'isolated-script-live-heap-limit'; Isolated = $true; Live = $true; RuntimeReject = $true; Script = '(() => { let calls = 0; return { intervalMs: 250, pause() {}, resume() {}, tick(document) { const node = document.getElementById("status"); node.textContent = "Tick " + (++calls); if (calls !== 2) return; const allocations = []; try { for (let i = 0; i < 64; i++) allocations.push(new Array(65536).fill(1)); } catch (error) { allocations.length = 0; if (error instanceof InternalError && error.message === "out of memory") throw error; } } }; })()' }
    @{ Name = 'isolated-script-live-stack-limit'; Isolated = $true; Live = $true; RuntimeReject = $true; Script = '(() => { let calls = 0; function depth(n) { return n === 0 ? 0 : 1 + depth(n - 1); } return { intervalMs: 250, pause() {}, resume() {}, tick(document) { const node = document.getElementById("status"); node.textContent = "Tick " + (++calls); if (calls !== 2) return; try { depth(10000); } catch (error) { if (error instanceof RangeError && error.message.includes("stack")) throw error; } } }; })()' }
    @{ Name = 'isolated-script-worker-timeout'; Isolated = $true; Watchdog = $true; Script = '({ intervalMs: 32, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Accepted"; } })' }
    @{ Name = 'isolated-script-worker-exit'; Isolated = $true; WorkerExit = $true; Script = '({ intervalMs: 250, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Accepted"; } })' }
    @{ Name = 'isolated-script-worker-failure'; Isolated = $true; WorkerFailure = $true; Script = '({ intervalMs: 250, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Accepted"; } })' }
    @{ Name = 'isolated-script-worker-failure-with-png'; Isolated = $true; WorkerFailure = $true; Image = 'valid'; Script = '({ intervalMs: 250, pause() {}, resume() {}, tick(document) { document.getElementById("title").textContent = "Accepted"; } })' }
    @{ Name = 'isolated-script-stale-batch'; Isolated = $true; StaleBatch = $true; Script = '({ intervalMs: 250, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Accepted"; } })' }
    @{ Name = 'isolated-script-truncated-batch'; Isolated = $true; TruncatedBatch = $true; Script = '({ intervalMs: 250, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Accepted"; } })' }
    @{ Name = 'isolated-script-startup-timeout'; Isolated = $true; StartupFault = 'startup-timeout'; Script = '({ intervalMs: 250, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Accepted"; } })' }
    @{ Name = 'isolated-script-startup-failure'; Isolated = $true; StartupFault = 'startup-failure'; Script = '({ intervalMs: 250, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Accepted"; } })' }
    @{ Name = 'isolated-script-wrong-hello'; Isolated = $true; StartupFault = 'wrong-hello'; Script = '({ intervalMs: 250, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Accepted"; } })' }
)
foreach ($fault in @('wrong-session', 'skipped-sequence', 'wrong-message', 'oversized-response')) {
    $catalog += @{
        Name = "isolated-script-$fault"
        Isolated = $true
        ContextFault = $fault
        Script = '({ intervalMs: 250, pause() {}, resume() {}, tick(document) { document.getElementById("status").textContent = "Accepted"; } })'
    }
}
$manifest = '{"formatVersion":1,"apiVersion":1,"id":"probe.integration","name":"Script preview validation","entry":"index.html","script":"update.js","permissions":[],"preferredFps":30}'
$fullSuite = -not $PSBoundParameters.ContainsKey('Cases')
if (-not $fullSuite) {
    if (-not $Cases -or @($Cases | Sort-Object -Unique).Count -ne $Cases.Count) {
        throw 'Supply at least one case name with no duplicates'
    }
    foreach ($name in $Cases) {
        if ($name -notin $catalog.Name) { throw "Unknown script preview case: $name" }
    }
    $catalog = @($catalog | Where-Object { $_.Name -in $Cases })
}
if (-not $SkipBuild) {
    Push-Location $repo
    try {
        cargo build --release -p wallpaper-preview -p wallpaper-sandbox-probe --locked
        if ($LASTEXITCODE -ne 0) { throw 'Script preview release build failed' }
    }
    finally { Pop-Location }
}
foreach ($binary in @($preview, $worker)) {
    if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) { throw "Missing binary $binary" }
}
$provenance = [ordered]@{
    SchemaVersion = 1
    SourceRevision = $revision
    DirtyWorktree = [bool]$workingTree
    ReusedBinaries = $SkipBuild.IsPresent
    FullSuite = $fullSuite
    Cases = @($catalog.Name)
    PreviewSha256 = (Get-FileHash -LiteralPath $preview -Algorithm SHA256).Hash.ToLowerInvariant()
    WorkerSha256 = (Get-FileHash -LiteralPath $worker -Algorithm SHA256).Hash.ToLowerInvariant()
}
New-Item -ItemType Directory -Path $run | Out-Null
$provenance | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'provenance.json')
Write-Host "Script preview validation reports in $run"
$results = foreach ($case in $catalog) {
    $inputFolder = Join-Path $packages $case.Name
    New-Item -ItemType Directory -Path $inputFolder -Force | Out-Null
    $manifestSource = if ($case.ContainsKey('Manifest')) { $case.Manifest } else { $manifest }
    [IO.File]::WriteAllText((Join-Path $inputFolder 'manifest.json'), $manifestSource)
    [IO.File]::WriteAllText((Join-Path $inputFolder 'index.html'), '<span id="status" style="width:400px;height:24px">Ready</span>')
    if ($case.ContainsKey('Html')) {
        [IO.File]::WriteAllText((Join-Path $inputFolder 'index.html'), $case.Html)
    }
    if ($case.ContainsKey('Css')) {
        [IO.File]::WriteAllText((Join-Path $inputFolder 'index.html'), '<link rel="stylesheet" href="style.css"><span id="status">Ready</span>')
        [IO.File]::WriteAllText((Join-Path $inputFolder 'style.css'), $case.Css)
    }
    if ($case.ContainsKey('CssTotalBytes')) {
        [IO.File]::WriteAllText((Join-Path $inputFolder 'index.html'), '<link rel="stylesheet" href="first.css"><link rel="stylesheet" href="second.css"><span id="status">Ready</span>')
        $rule = '#status {width:400px;height:24px}'
        $firstBytes = 512 * 1024
        [IO.File]::WriteAllText((Join-Path $inputFolder 'first.css'), $rule + (' ' * ($firstBytes - $rule.Length)))
        [IO.File]::WriteAllText((Join-Path $inputFolder 'second.css'), ' ' * ($case.CssTotalBytes - $firstBytes))
    }
    if ($case.ContainsKey('StylesheetCount')) {
        $links = '<link rel="stylesheet" href="style.css">' * $case.StylesheetCount
        [IO.File]::WriteAllText((Join-Path $inputFolder 'index.html'), $links + '<span id="status">Ready</span>')
        [IO.File]::WriteAllText((Join-Path $inputFolder 'style.css'), '#status {width:400px;height:24px}')
    }
    if ($case.ContainsKey('Font')) {
        Copy-Item -LiteralPath (Join-Path $repo 'assets/fonts/NotoSans.ttf') -Destination (Join-Path $inputFolder 'fixture.ttf')
    }
    if ($case.ContainsKey('Targets')) {
        $elements = for ($index = 0; $index -lt $case.Targets; $index++) {
            '<span id="status{0}" style="width:400px;height:24px">Ready</span>' -f $index
        }
        [IO.File]::WriteAllText((Join-Path $inputFolder 'index.html'), ($elements -join "`n"))
    }
    if ($case.ContainsKey('Image')) {
        $example = Join-Path $repo 'examples/static-image'
        foreach ($file in @('manifest.json', 'index.html', 'style.css', 'checker.png')) {
            if ($file -eq 'checker.png' -and $case.Image -eq 'missing') { continue }
            if ($file -eq 'manifest.json' -and $case.ContainsKey('Script')) { continue }
            Copy-Item -LiteralPath (Join-Path $example $file) -Destination $inputFolder
        }
        if ($case.Image -eq 'invalid') {
            [IO.File]::WriteAllBytes((Join-Path $inputFolder 'checker.png'), [byte[]]@(0, 1, 2))
        }
        if ($case.ContainsKey('ImageBytes')) {
            [IO.File]::WriteAllBytes((Join-Path $inputFolder 'checker.png'), [Convert]::FromBase64String($case.ImageBytes))
        }
    }
    if ($case.ContainsKey('Script')) {
        $scriptPath = Join-Path $inputFolder 'update.js'
        if ($case.ContainsKey('ScriptSuffix')) {
            [IO.File]::WriteAllBytes($scriptPath, [byte[]]([Text.Encoding]::UTF8.GetBytes($case.Script) + $case.ScriptSuffix))
        } else {
            [IO.File]::WriteAllText($scriptPath, $case.Script)
        }
    }
    if ($case.ContainsKey('ModuleSource')) {
        [IO.File]::WriteAllText((Join-Path $inputFolder 'fixture-module.js'), $case.ModuleSource)
    }
    if ($case.ContainsKey('ScriptBytes')) {
        $scriptPath = Join-Path $inputFolder 'update.js'
        $padding = $case.ScriptBytes - (Get-Item -LiteralPath $scriptPath).Length
        [IO.File]::AppendAllText($scriptPath, ' ' * $padding)
        if ((Get-Item -LiteralPath $scriptPath).Length -ne $case.ScriptBytes) {
            throw "Incorrect script fixture size for $($case.Name)"
        }
    }
    if ($case.ContainsKey('HtmlBytes')) {
        $htmlPath = Join-Path $inputFolder 'index.html'
        $padding = $case.HtmlBytes - (Get-Item -LiteralPath $htmlPath).Length
        [IO.File]::AppendAllText($htmlPath, ' ' * $padding)
        if ((Get-Item -LiteralPath $htmlPath).Length -ne $case.HtmlBytes) {
            throw "Incorrect HTML fixture size for $($case.Name)"
        }
    }

    $mode = if ($case.ContainsKey('IntakeFault')) { "--check-package-intake-$($case.IntakeFault)" }
        elseif ($case.ContainsKey('Intake')) { '--check-package-intake' }
        elseif ($case.ContainsKey('StartupFault')) { "--check-isolated-script-$($case.StartupFault)" }
        elseif ($case.ContainsKey('Watchdog')) { '--check-isolated-script-worker-timeout' }
        elseif ($case.ContainsKey('WorkerExit')) { '--check-isolated-script-worker-exit' }
        elseif ($case.ContainsKey('WorkerFailure')) { '--check-isolated-script-worker-failure' }
        elseif ($case.ContainsKey('StaleBatch')) { '--check-isolated-script-stale-batch' }
        elseif ($case.ContainsKey('TruncatedBatch')) { '--check-isolated-script-truncated-batch' }
        elseif ($case.ContainsKey('ContextFault')) { "--check-isolated-script-$($case.ContextFault)" }
        elseif ($case.ContainsKey('AckPressure')) { '--check-isolated-script-ack-pressure' }
        elseif ($case.ContainsKey('IntervalCancel')) { '--check-isolated-script-interval-cancel' }
        elseif ($case.ContainsKey('OneShotTimer')) { '--check-isolated-script-timeout' }
        elseif ($case.ContainsKey('WriteStall')) { '--check-isolated-script-write-stall' }
        elseif ($case.ContainsKey('Isolated') -and $case.ContainsKey('Live')) { '--check-isolated-script-live' }
        elseif ($case.ContainsKey('Isolated') -and $case.ContainsKey('Lifecycle')) { '--check-isolated-script-lifecycle' }
        elseif ($case.ContainsKey('Isolated')) { '--check-isolated-script-preview' }
        elseif ($case.ContainsKey('Lifecycle')) { '--check-trusted-script-lifecycle' }
        elseif ($case.ContainsKey('Live')) { '--check-trusted-script-live' }
        else { '--check-trusted-script-preview' }
    $result = Invoke-SahneGuardedProcess -FilePath $preview -ArgumentList @($mode) `
        -PackageFolder $inputFolder -WorkingDirectory $repo -OutputDirectory (Join-Path $run "logs/$($case.Name)")
    $stdout = Read-SahneBoundedLog -Path $result.StdoutPath
    $stderr = Read-SahneBoundedLog -Path $result.StderrPath
    $containment = $null
    $cleanupCount = [regex]::Matches($stdout, '(?m)^Package worker profile cleanup verified\.\r?$').Count
    $accepted = '(?m)^Live package transaction verified; scene changed=(true|false); worker cleaned up\.\r?$'
    $passed = $result.Completion -eq 'Exited' -and "$stdout$stderr" -notmatch 'private-fixture-error'
    $lpacCount = [regex]::Matches($stdout, '(?m)^Package LPAC access verified; restricted-package control allowed, All Application Packages denied\.\r?$').Count
    if ($case.ContainsKey('Isolated')) {
        $helperCount = [regex]::Matches($stdout, '(?m)^Package helper profile cleanup verified\.\r?$').Count
        $passed = $passed -and $helperCount -eq 1
        $launches = [regex]::Matches($stdout, '(?m)^Package execution worker launch requested\.\r?$')
        if ($case.ContainsKey('Reject')) {
            $passed = $passed -and $launches.Count -eq 0 -and $lpacCount -eq 1
        }
        else {
            $helperCleaned = $stdout.IndexOf('Package helper profile cleanup verified.', [StringComparison]::Ordinal)
            $passed = $passed -and $launches.Count -eq 1 -and $lpacCount -eq 2 -and $helperCleaned -ge 0 -and
                $launches[0].Index -gt $helperCleaned
        }
    }
    if ($case.ContainsKey('Intake')) {
        $cleanupCount = [regex]::Matches($stdout, '(?m)^Package helper profile cleanup verified\.\r?$').Count
        $validated = $stdout -match '(?m)^Package validated and compiled in AppContainer\.\r?$'
        $passed = $passed -and $cleanupCount -eq 1 -and $lpacCount -eq 1
        if ($case.ContainsKey('IntakeFault')) {
            $passed = $passed -and $result.ExitCode -eq 0 -and -not $validated -and
                $stdout.Contains($case.ExpectLine) -and [string]::IsNullOrWhiteSpace($stderr)
        }
        elseif ($case.ContainsKey('Reject')) {
            $passed = $passed -and $result.ExitCode -ne 0 -and -not $validated -and
                $stderr.Contains("Package rejected by AppContainer $($case.Reject)")
        }
        else {
            $imageCount = if ($case.ContainsKey('Image')) { 1 } else { 0 }
            $outputVerified = $stdout -match "(?m)^Host independently validated flat output\. Nodes: [1-9][0-9]*\. Images: $imageCount\.\r?$"
            $passed = $passed -and $result.ExitCode -eq 0 -and $validated -and $outputVerified -and
                [string]::IsNullOrWhiteSpace($stderr)
        }
    }
    elseif ($case.ContainsKey('Isolated') -and -not $case.ContainsKey('Lifecycle')) {
        $successPattern = if ($case.ContainsKey('StartupFault')) {
                if ($case.StartupFault -eq 'startup-timeout') {
                    '(?m)^Live package watchdog stopped worker before handshake\.\r?$'
                }
                elseif ($case.StartupFault -eq 'startup-failure') {
                    '(?m)^Live package detected abnormal worker exit before handshake\.\r?$'
                }
                else { '(?m)^Live package rejected invalid worker handshake\.\r?$' }
            }
            elseif ($case.ContainsKey('Watchdog')) { '(?m)^Live package watchdog stopped worker after one accepted snapshot\.\r?$' }
            elseif ($case.ContainsKey('WorkerExit')) { '(?m)^Live package worker exit preserved one accepted snapshot\.\r?$' }
            elseif ($case.ContainsKey('WorkerFailure')) { '(?m)^Live package detected an abnormal worker exit and preserved one accepted snapshot\.\r?$' }
            elseif ($case.ContainsKey('StaleBatch')) { '(?m)^Live package rejected a stale batch and preserved one accepted snapshot\.\r?$' }
            elseif ($case.ContainsKey('TruncatedBatch')) { '(?m)^Live package rejected a truncated batch and preserved one accepted snapshot\.\r?$' }
            elseif ($case.ContainsKey('ContextFault')) {
                if ($case.ContextFault -eq 'wrong-message') {
                    '(?m)^Live package rejected the unexpected message and preserved one accepted snapshot\.\r?$'
                }
                elseif ($case.ContextFault -eq 'oversized-response') {
                    '(?m)^Live package rejected the oversized response and preserved one accepted snapshot\.\r?$'
                }
                else { '(?m)^Live package rejected the invalid context and preserved one accepted snapshot\.\r?$' }
            }
            elseif ($case.ContainsKey('AckPressure')) { '(?m)^Live package ACK pressure verified: (?<revisions>[0-9]+) revisions\.\r?$' }
            elseif ($case.ContainsKey('IntervalCancel')) { '(?m)^Live package interval cancelled after two accepted snapshots\.\r?$' }
            elseif ($case.ContainsKey('OneShotTimer')) { '(?m)^Live package timeout completed after one accepted snapshot\.\r?$' }
            elseif ($case.ContainsKey('WriteStall')) { '(?m)^Package watchdog stopped worker while the program write was pending\.\r?$' }
            elseif ($case.ContainsKey('Live')) { '(?m)^Live package pause, resume and two updates verified\.\r?$' }
            else {
                $changed = if ($case.ContainsKey('Changed')) { $case.Changed } else { 'true' }
                $accepted.Replace('(true|false)', $changed)
            }
        if ($case.ContainsKey('Reject')) {
            $passed = $passed -and $result.ExitCode -ne 0 -and $cleanupCount -eq 0 -and
                $stdout -notmatch $accepted -and $stderr.Contains("Package rejected by AppContainer $($case.Reject)")
        }
        elseif ($case.ContainsKey('InvalidDelay')) {
            $passed = $passed -and $result.ExitCode -ne 0 -and $cleanupCount -eq 1 -and
                $stdout -notmatch $successPattern -and $stderr.Contains('Package lifecycle initialization rejected')
        }
        elseif ($case.ContainsKey('Preserved')) {
            $passed = $passed -and $result.ExitCode -ne 0 -and $cleanupCount -eq 1 -and
                $stdout -notmatch $successPattern -and $stdout.Contains("Live package revision $($case.Preserved).") -and
                $stderr.Contains('Package scene batch rejected')
        }
        elseif ($case.ContainsKey('RuntimeReject')) {
            $passed = $passed -and $result.ExitCode -ne 0 -and $cleanupCount -eq 1 -and
                $stdout -notmatch $successPattern -and $stderr.Contains('Package scene batch rejected')
            if ($case.ContainsKey('Live')) {
                $passed = $passed -and $stdout.Contains('Live package revision 1 preserved after worker callback rejection.')
            }
        }
        else {
            $passed = $passed -and $result.ExitCode -eq 0 -and $cleanupCount -eq 1 -and
                $stdout -match $successPattern -and [string]::IsNullOrWhiteSpace($stderr)
            if ($case.ContainsKey('AckPressure')) {
                $ackEvidence = [regex]::Match($stdout, $successPattern)
                $passed = $passed -and $ackEvidence.Success -and [int]$ackEvidence.Groups['revisions'].Value -ge 128
            }
        }
    }
    elseif ($case.ContainsKey('Live')) {
        $verified = $stdout.Contains('Live package pause, resume and two updates verified.')
        $passed = $passed -and $cleanupCount -eq 1
        if ($case.ContainsKey('Preserved')) {
            $passed = $passed -and $result.ExitCode -ne 0 -and -not $verified -and
                $stdout.Contains("Live package revision $($case.Preserved).") -and
                $stderr.Contains('Package scene batch rejected')
        }
        else {
            $passed = $passed -and $result.ExitCode -eq 0 -and $verified -and [string]::IsNullOrWhiteSpace($stderr)
        }
    }
    elseif ($case.ContainsKey('Lifecycle')) {
        $pause = $stdout.IndexOf('Package lifecycle acknowledged: pause.')
        $resume = $stdout.IndexOf('Package lifecycle acknowledged: resume.')
        $dispatches = [regex]::Matches($stdout, 'Host dispatched scheduled package tick\.')
        $acks = [regex]::Matches($stdout, 'Host acknowledged scheduled package revision ([0-9]+)\.')
        $passed = $passed -and $cleanupCount -eq 1
        if ($case.ContainsKey('Changed')) {
            $ticks = if ($case.ContainsKey('Ticks')) { $case.Ticks } else { 0 }
            $tickOrder = $dispatches.Count -eq $ticks -and $acks.Count -eq $ticks
            $previous = $resume
            for ($i = 0; $tickOrder -and $i -lt $ticks; $i++) {
                $tickOrder = $dispatches[$i].Index -gt $previous -and $acks[$i].Index -gt $dispatches[$i].Index -and
                    [int]$acks[$i].Groups[1].Value -eq ($i + 1)
                $previous = $acks[$i].Index
            }
            $passed = $passed -and $pause -ge 0 -and $resume -gt $pause -and $tickOrder -and $result.ExitCode -eq 0 -and
                $stdout -match ($accepted.Replace('(true|false)', $case.Changed)) -and [string]::IsNullOrWhiteSpace($stderr)
        }
        elseif ($case.ContainsKey('InvalidDelay')) {
            $passed = $passed -and $pause -eq -1 -and $resume -eq -1 -and $dispatches.Count -eq 0 -and $result.ExitCode -ne 0 -and
                $stdout -notmatch $accepted -and $stderr.Contains('Package lifecycle initialization rejected')
        }
        elseif ($case.ContainsKey('RejectTick')) {
            $passed = $passed -and $pause -ge 0 -and $resume -gt $pause -and $dispatches.Count -eq 2 -and $acks.Count -eq 1 -and
                $acks[0].Groups[1].Value -eq '1' -and $acks[0].Index -gt $dispatches[0].Index -and
                $dispatches[1].Index -gt $acks[0].Index -and $result.ExitCode -ne 0 -and
                $stdout -notmatch $accepted -and $stderr.Contains('Package scene batch rejected')
        }
        elseif ($case.ContainsKey('RejectPause')) {
            $passed = $passed -and $pause -eq -1 -and $resume -eq -1 -and $dispatches.Count -eq 0 -and $acks.Count -eq 0 -and
                $result.ExitCode -ne 0 -and $stdout -notmatch $accepted -and $stderr.Contains('Package pause callback rejected')
        }
        else {
            $passed = $passed -and $pause -ge 0 -and $resume -eq -1 -and $dispatches.Count -eq 0 -and $acks.Count -eq 0 -and $result.ExitCode -ne 0 -and
                $stdout -notmatch $accepted -and $stderr.Contains('Package resume callback rejected')
        }
    }
    elseif ($case.ContainsKey('Changed')) {
        $passed = $passed -and $result.ExitCode -eq 0 -and $cleanupCount -eq 1 -and
            $stdout -match ($accepted.Replace('(true|false)', $case.Changed)) -and [string]::IsNullOrWhiteSpace($stderr)
    }
    else {
        $expectedError = 'Package scene batch rejected'
        $expectedCleanup = 1
        if (-not $case.ContainsKey('Script')) {
            $expectedError = 'MissingSource'
            $expectedCleanup = 0
        }
        if ($case.ContainsKey('BeforeLaunch')) {
            $expectedError = $case.BeforeLaunch
            $expectedCleanup = 0
        }
        $passed = $passed -and $result.ExitCode -ne 0 -and $cleanupCount -eq $expectedCleanup -and
            $stdout -notmatch $accepted -and $stderr.Contains($expectedError)
    }
    if ($case.ContainsKey('Watchdog') -or $case.ContainsKey('WriteStall') -or
        ($case.ContainsKey('StartupFault') -and $case.StartupFault -eq 'startup-timeout') -or
        ($case.ContainsKey('ContextFault') -and $case.ContextFault -eq 'oversized-response')) {
        $timing = [regex]::Matches($stdout, '(?m)^Package failure containment: worker_stop_us=([0-9]+) io_join_us=([0-9]+)\.\r?$')
        $passed = $passed -and $timing.Count -eq 1
        if ($timing.Count -eq 1) {
            $containment = [pscustomobject]@{
                WorkerStopMicroseconds = [long]$timing[0].Groups[1].Value
                IoJoinMicroseconds = [long]$timing[0].Groups[2].Value
            }
            $passed = $passed -and $containment.WorkerStopMicroseconds -le $containment.IoJoinMicroseconds -and
                $containment.IoJoinMicroseconds -le 1000000
        }
    }
    if (($case.ContainsKey('OneShotTimer') -or $case.ContainsKey('WorkerFailure')) -and $case.ContainsKey('Image')) {
        $passed = $passed -and $stdout.Contains('Live package snapshot retained validated image assets.')
    }
    Write-Host "$($case.Name) passed=$passed ($($result.Completion), exit $($result.ExitCode))"
    [pscustomobject]@{
        Case = $case.Name
        Passed = $passed
        CleanupCount = $cleanupCount
        FailureContainment = $containment
        Process = $result
    }
}
ConvertTo-Json -InputObject @($results) -Depth 4 | Set-Content -LiteralPath (Join-Path $run 'summary.json')
if ($results.Passed -contains $false) { throw 'Script preview validation failed. See the per-case logs.' }
