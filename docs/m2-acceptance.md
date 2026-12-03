# M2 completion record

Reviewed: November 14, 2026. Decision: the Windows sandbox and bounded IPC **technical spike is complete for the fixed trusted fixtures on the recorded local machine**. This delivers the roadmap's initial G2 evidence. The full integrated G2 gate remains open; arbitrary content stays disabled.

## Acceptance against the planned milestone

The [roadmap](roadmap.md#5-m2--windows-sandbox-and-bounded-ipc) places production source/scene/callback integration in M3/M4. This record evaluates M2's minimal-worker feasibility work, without treating missing product APIs as tested or removing their validation requirements.

| M2 requirement | Implemented and exercised evidence | Limits |
| --- | --- | --- |
| Actual restricted worker | Fresh exact AppContainer SID, independently queried token, zero capabilities, explicit two-handle inheritance, curated environment | Standard AppContainer; production/LPAC policy and broker inventory remain open |
| Job limits | 256 MiB process commit, one active process, kill-on-close configured, CPU hard cap read back; direct child quota denial and single-worker CPU membership checked | Abrupt host-death kill/cleanup and all nested-Job environments not exercised |
| Permitted IPC | Protected host-user-only pipe DACLs, data-only inherited handle rights, bounded codec, exact session/sequence/revision/nonce validation | No source/package or scene protocol yet |
| Queue and progress bounds | One-slot result/handshake/command queues, one outstanding request, at most 128 roundtrips, cumulative response deadline, EOF in both directions | Production pipelines, callback traffic and scene ACK scheduling remain M4 work |
| Direct filesystem denial | Sixteen synthetic access/create/listing denials, host positive controls, unchanged post-stop contents/namespace | Selected staged/system reads allowed and documented; not an exhaustive system-read inventory |
| Direct registry denial | Ten synthetic rights/create/delete denials with host controls and exact owned-key cleanup | Other namespaces and independent AppContainer hive/registration deletion audit open |
| Network evidence | Explicit outbound TCP denial to IPv4 and IPv6 documentation addresses. Controlled IPv4 and IPv6 TCP and UDP loopback accepted locally with WFP blocks correlated to the worker's source port. Worker-correlated WFP records confirmed IPv4 UDP egress blocking to a documentation address and IPv6 UDP blocking to a reachable non-loopback WSL peer. Direct Windows DNS API A and AAAA calls were explicitly denied for the local reserved-name fixture. | Public IPv6 UDP destinations, other DNS resolvers and transports, broker coverage, and other Windows builds and firewall configurations remain open. |
| Process/endpoint/handle denial | Host VM access denied, child creation rejected by quota, excluded handle denied or strict-policy terminated, unrelated named pipe denied, channel ACL changes/reverse I/O denied | Synthetic objects and selected APIs only |
| Memory/stack and JS | Native single and cumulative commit tests, release/recovery allocation, host peak accounting; fixed JS heap/stack/interruption/Promise-job cases | QuickJS maintenance uncertainty remains; no arbitrary scripts or host callbacks |
| Failure containment | Native stalls, malformed/truncated/replayed/overlong/flooded/open IPC, crashes, blocked host writes, mid-session stalls/replay | Every accepted attempt retains the one-second classification/Job-stop/I/O-join check; OS construction/profile-call timing is separate |
| Bounded recovery | Three-attempt run-wide budget, backoff, fresh identities/channels, stale completion protection, permanent protocol failures | Explicit fixtures, not a complete production supervisor |
| Cleanup | Explicit Job stop/wait, reader/writer joins, populated profile directory absence; registry sentinel/namespace and owned-key absence | Drop fallback and abrupt host-death/profile-hive audit remain open |
| Import boundary | No imported capability escalation, raw worker paths, sample execution or inspection-time execution | I1 overall mappings/callback semantics and actual importers remain later work |

Implementation details and source references are in [native foundation](m2-sandbox.md), [channel security](m2-ipc-security.md), [filesystem](m2-filesystem.md), [registry](m2-registry.md), [loopback diagnosis](m2-loopback.md), [incremental memory](m2-incremental-memory.md), [roundtrip IPC](m2-roundtrip.md), [JS](m2-js.md), [recovery](m2-recovery.md) and [runner](m2-validation-runner.md).

## Reproducible local evidence

- Final corpus report: ignored `target/sandbox-validation/0bc8f4624c404d7d9a262a0bcbdbf17c/summary.json`, `Status=Passed`, thirty-five cases, forty-one launches/profile cleanups and one registry cleanup. Its metadata records base commit 5b71ff1 with a dirty working tree; the validated implementation was subsequently committed in 06a253a. It is not a clean-checkout or hosted-CI claim.
- Binary SHA256: `efc2d18f2e7629b463c30317da2bf45fa403f22e0665673e404c7c0d7aa9dcb7`.
- Local platform: Windows 11 build 26200, x64, pinned Rust 1.99.1 MSVC. CPU usage observations apply to this eight-logical-processor machine.
- Twenty-one workspace Rust tests, Clippy with warnings denied, formatting and local documentation-link checks passed. Runner self-checks exercised four profile-free helper processes and nine evidence checks; loopback matcher checks passed one positive and twenty negative cases. The queue-full reader regression also passed independently.
- Existing Cargo incremental-cache hardlink/copy notices remain. Manual sandbox CI configuration exists; hosted execution and non-Windows runtime checks for this spike remain unverified.

`G2Complete=false` in runner reports remains intentional: a fixed-corpus run is not an automatic decision to enable untrusted content. M2 completion does not change the security gate, capabilities, limits or release contents. No additional user hardware/visual test is needed for this developer-only transport/worker milestone.

## Mandatory follow-up before untrusted content

These requirements remain active, rather than being declared passed by the fixed corpus:

| Stage | Remaining work |
| --- | --- |
| M3 / G3 | Bounded restricted compiler and scene data, hostile syntax/resources, finite numeric validation, tree/image/archive budgets and source diagnostics; parsing/decoding isolation before untrusted input |
| M4 / integrated G2 | Actual production source/scene transport; IDs/revisions/transactions/ACKs; invalid floats, stale/reordered updates and ACK/log floods; last accepted scene preservation |
| M4 / integrated G2 | Timers, callbacks, Promise/host-callback fairness, pause/resume and their count/time/memory/queue limits; none exists merely because fixed JS executes |
| M4 / isolation review | Final allowed-read/capability/broker policy, broader OS/network endpoint coverage, host-death lifecycle/cleanup and profile registry/hive audit; rerun failures through the real content path |
| M4 / dependency review | Reassess the adopted engine snapshot and full active dependency graph using current advisories and source review before arbitrary source is enabled; preserve unresolved risks in the gate decision |
| M5 / M6 | Product/session/performance and declared Windows/Linux target matrices; no untested platform support claims |

Known dependency findings, including QuickJS source/maintenance uncertainty and the separately assessed renderer lru/ttf-parser issues, remain in [JS dependency review](m2-js-dependencies.md) and [M1 dependency review](m1-dependencies.md). This task changes no dependency or feature and does not resolve those risks. No third-party sample has been executed by these fixtures.

## M4 integrated evidence checkpoint

Reviewed November 29, 2026. The full Windows headless package regression passed 104 local cases using the existing release binaries, including the integrated oversized response and abnormal worker exit checks. The table records the evidence for the trusted development package path and the open work for integrated G2. Local report: `target/script-preview-validation/9d13ecd57ce54630ba02dcb36de694a5/summary.json`. The same directory contains the binary provenance.

New runs of `tools/test-script-preview.ps1` record the checkout revision, working tree status, build reuse flag and SHA256 hashes of the preview and worker in `provenance.json` beside `summary.json`. With `-SkipBuild`, the revision identifies the checkout used to run the tests. The hashes identify the existing binaries used by that run.

For a focused check, run `pwsh -NoProfile -File tools/test-script-preview.ps1 -SkipBuild -Cases intake-missing-image`. In an existing PowerShell session, pass multiple case names as an array. Omit `-Cases` for the full suite. The provenance report records the selected names and whether the full suite ran. The summary remains a JSON array even for a single result.

| Area | Evidence | Remaining verification |
| --- | --- | --- |
| Native intake | The restricted helper validates the manifest, compiles flat HTML/CSS and decodes supported PNGs. The host independently validates the scene and pixels. The current corpus covers missing and malformed PNGs, the PNG width boundary, stylesheet count and byte budgets, and rejection of package-defined fonts. | Define and verify the accepted untrusted input scope. Formats outside that scope require their own validation and isolated processing before acceptance. |
| Live transactions and transport | The preview preserves the last accepted scene on stale, skipped, unexpected and truncated responses. Tests also cover blocked program writes, a burst of unexpected responses, and 128 acknowledged updates. | Compare the fixed failure suite with the integrated entry point and account for the remaining process-level failure cases. |
| Callback limits and lifecycle | Promise, DOM, edit, deadline, heap and stack tests run through AppContainer. Windows desktop checks cover timers, cancellation and pause/resume. | Verify the adapter and limits on the path selected for untrusted packages. |
| Process exit and cleanup | The integrated watchdog stops a stalled worker. A separate abrupt-host-exit test observed worker termination and recovery of the owned profile on the next launch. | Complete the profile registry/hive audit and the broader allowed-read, broker and OS isolation review. |

See [Windows AppContainer intake check](m3-manifest.md#windows-appcontainer-intake-check), [integrated script regression](m4-scene-transactions.md#integrated-script-preview-regression), and [live trusted package lifecycle](m4-timers.md#live-trusted-package-lifecycle-preview).

### Candidate package scope for integrated G2

Evaluate native flat directory packages collected through the existing Windows directory intake. The candidate includes the versioned manifest, the flat HTML/CSS subset, referenced RGBA8 PNGs and source-only JavaScript using the bounded DOM, timers and lifecycle callbacks. Archives, package-defined fonts, video and imported formats require a separate acceptance decision. Arbitrary packages remain disabled until the integrated gate passes.

The isolated script package path accepts validated PNGs alongside JavaScript. The host retains the independently validated image data and sends the execution worker its script program and bindings. Headless validation checks the image assets against the updated scene after a timer callback. A missing PNG fails during preparation before the execution worker is requested. Both cases passed with the static PNG and image-free timeout controls in a fresh release build. Local report: `target/script-preview-validation/c83866d9525142b396ba9d68b2935c94/summary.json`.

The user confirmed that the checkerboard PNG and “PNG and script updated” were visible together behind the Windows desktop icons. The logs show an initial frame, an accepted worker snapshot, the updated frame, scene retention after worker completion and both AppContainer profile cleanups. Local evidence: `target/script-png-visual-363da7a89b6246f3bddb0e1e4a951d19/desktop.stderr.log` and `desktop.stdout.log`.

The live PNG failure case validates the retained image against the first accepted snapshot, then observes an abnormal worker exit before the next batch. The host preserves the snapshot and cleans up both AppContainer profiles. The complete Windows package suite passed 108 cases with the combined PNG and script release binaries. Local report: `target/script-preview-validation/abb9d796a6874c598a6eaf7ebf0f3729/summary.json`.

The full 105-case package regression passed with a fresh release build. The invalid stylesheet case exercised compilation rejection through the isolated script entry point. Its helper profile was cleaned up and no execution worker launch was requested. The runner also checked the launch boundary for manifest and script preparation failures and verified helper cleanup before successful launch requests. Local report: `target/script-preview-validation/e5f226650c53421c8542b41d08a28a0e/summary.json`.

Both isolated package stages and the fixed probes use the shared Windows launcher. It verifies the expected AppContainer SID, zero capabilities and membership in the configured Job before resuming the child. Package preparation and execution now additionally use the documented LPAC creation attribute. The fixed probes retain their standard AppContainer policy, so their direct filesystem, registry, process and network observations apply to the tested standard AppContainer and fixtures. [Microsoft LPAC launch documentation](https://learn.microsoft.com/en-us/windows/win32/secauthz/implementing-an-appcontainer)

The targeted LPAC run passed static PNG intake, compilation rejection, live PNG updates and abnormal execution exit. The local Win32 query for `TokenIsLessPrivilegedAppContainer` returned error 87. The initial run therefore recorded successful creation with the LPAC attribute and the independently verified AppContainer SID and capability count. Local successful report: `target/script-preview-validation/bb3f3d3ee6cd4d5b9e799faa4f1a12b8/summary.json`. Query failure report: `target/script-preview-validation/4888a7342e3942ac82b8fad703e727ef/summary.json`.

All 108 cases passed in the subsequent full package suite. The runner required the expected LPAC launch record counts for the isolated intake and execution stages. Local report: `target/script-preview-validation/0ec7592a8eb74c6c94ca410a09bc9a1e/summary.json`.

The host now verifies LPAC-specific behavior with two in-memory access checks before resuming the worker. Both package stages denied the All Application Packages grant and allowed the restricted application packages positive control. The ordinary AppContainer healthy fixture allowed both. This distinguishes the two policies for the checked descriptors. Endpoint and broker coverage still requires separate evidence. Local reports: `target/script-preview-validation/c38b531d5dfb4112997020851529aeda/summary.json` and `target/sandbox-validation/3372f2016c954e03a02c1654c72ce464/summary.json`. [AccessCheck](https://learn.microsoft.com/en-us/windows/win32/api/securitybaseapi/nf-securitybaseapi-accesscheck)

On December 3, 2026, nine direct isolation probes (`lpac-healthy`, `lpac-filesystem`, `lpac-process`, `lpac-handles`, `lpac-endpoint`, `lpac-ipc-rights`, `lpac-memory`, `lpac-memory-incremental`, `lpac-cpu-busy`) also passed under the LPAC launch policy with pre-resume `AccessCheck` and verified profile cleanup. Separate exploratory runs under LPAC observed `GetAppContainerRegistryLocation` failing with `HRESULT 0x80070005` (`E_ACCESSDENIED`), `std::net` egress initialization panicking in the worker (exit `101`), and `DnsQuery_W` returning `87` (`ERROR_INVALID_PARAMETER`) for `A` and `AAAA`; those three probes remain on the standard AppContainer allowlist while their LPAC-specific OS differences are recorded here.

Stage-1 package intake (`package_intake.rs`) now also has five headless failure-containment checks (`--check-package-intake-worker-exit`, `--check-package-intake-worker-failure`, `--check-package-intake-truncated-response`, `--check-package-intake-oversized-response`, `--check-package-intake-worker-timeout`), added to `tools/test-script-preview.ps1`. All five passed locally on December 3, 2026, verifying LPAC pre-resume access, abnormal exit `42` distinction, 1.4089 ms watchdog stop after detection, and helper profile cleanup with no execution worker launch.

| Evidence needed to close the candidate scope | Existing baseline | Open verification |
| --- | --- | --- |
| Package and resource boundary | Restricted preparation, independent host validation, and source and resource limit regressions. The isolated package runner checks that preparation errors prevent an execution worker launch request and that every execution request follows helper profile cleanup. | Revalidate the preparation boundary through the final candidate entry point. |
| Worker failure containment | Integrated deadline, clean and abnormal early worker exit, heap and stack limits, stale, truncated and oversized responses, unsolicited response burst, and blocked program write. The watchdog, blocked-write and oversized-response cases verify the one-second threshold from host detection through worker stop and I/O join. | Revalidate the integrated failure cases against the final candidate package entry point. |
| Isolation and cleanup | Shared launch policy, fixed direct OS checks, integrated normal cleanup and restart recovery after abrupt host exit. Read-only registry checks observed removal of the exact package profile mappings on normal exit and explicit orphan recovery. The fixed registry fixture also verified removal of its private storage key. | Establish the remaining private-storage and hive evidence for the candidate package path. Review allowed reads and broker reachability for both package stages. |
| Script dependency review | Recorded QuickJS-NG snapshot, exposed feature review and advisory check | Refresh advisories and resolve or record the remaining source and maintenance risks before enabling arbitrary source. |

The documented deletion API is idempotent and can return success for an absent profile. Sahne also checks that the filesystem storage observed for its owned profile is absent after deletion. The documented registry-location API returns a key for the caller's profile context and provides no named-profile absence query. Keep those API results, the exact-key observations and any separate hive evidence distinct in the acceptance decision. [DeleteAppContainerProfile](https://learn.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-deleteappcontainerprofile) · [GetAppContainerRegistryLocation](https://learn.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-getappcontainerregistrylocation) · [Registry cleanup observations](m2-profile-cleanup.md#integrated-package-registry-mapping-check)

The targeted package run exercised a stalled callback exchange, a blocked program write and an early worker exit. All three passed. The watchdog confirmed worker exit and I/O join at 1.329 ms and 1.335 ms after detection. The blocked-write case recorded 1.421 ms and 1.428 ms. These measurements exclude the response deadline before detection and profile deletion after I/O join. Local report: `target/script-preview-validation/9d360d5c869c4f849c208a3ea4bcb45b/summary.json`.

On November 29, 2026, the Windows default AppContainer probe suite passed all 50 fixed cases and verified profile cleanup for all 56 launches. The separate headless package suite passed all 94 cases. Both runs reused the local release binaries. The fixed-probe results cover the fixture entry point. The remaining integrated G2 cases still require evidence from the package entry point. Local reports: `target/sandbox-validation/234d04b3faa34872a85ca8cfe6fef23f/summary.json` and `target/script-preview-validation/dfab289667bb49c291c5691b9400a6c4/summary.json`.

The [M4 advisory refresh](m2-js-dependencies.md#m4-advisory-refresh) checked all 243 locked crates.io versions and the embedded engine's upstream advisories. It confirmed the existing renderer findings and the need to retain the G2 decision until the remaining source and isolation work is complete.

The preview's package response reader has a local byte-stream regression after the host has accepted revision 1. Responses with a different session, repeated or skipped sequence, stale base revision, unexpected message kind or truncated frame fail without changing the accepted revision or snapshot. Real AppContainer fixtures cover a different session, skipped sequence, unexpected message kind, a repeated batch with its original base revision and an incomplete response payload.

The same preview regression checks an oversized frame prefix. The reader returns the frame length error without requesting a payload and preserves revision 1 and its snapshot. This check exercises the package response handler with an in-memory stream. The fixed Windows probe supplies separate process-level evidence for oversized frames.

The integrated oversized-response check repeated that boundary in a live AppContainer package session after one accepted snapshot. The worker declared a frame one byte above the limit and kept the pipe open without sending a payload. The host reported the length error, retained the accepted snapshot, stopped the worker in 2.615 ms and joined I/O in 2.630 ms from detection. Both profiles were cleaned up. The oversized, truncated and unexpected response cases passed against freshly built binaries. Local report: `target/script-preview-validation/2c97211754e7455289ce8be9ff7689e5/summary.json`.

The integrated early-exit checks distinguish a worker exiting with status zero before the second scene batch from a worker exiting directly with status 42 at the same point. Both preserve the first snapshot and clean up both profiles. The early-exit, abnormal-exit, truncated-response and watchdog cases passed with a fresh release build. Local report: `target/script-preview-validation/cbcdde50694242a782695be1c0fefa4f/summary.json`.

The November 27, 2026 run passed all 55 package cases, including the three real-process response context cases. Each preserved the first snapshot and verified both profile cleanups. Integrated pressure and acknowledgement traffic remain open. Local report: `target/script-preview-validation/753e1278ce2746b9a4ac7e26a8eb8232/summary.json`.

A subsequent run passed all 56 package cases and recorded 128 consecutive live acknowledgements and both profile cleanups at the 16 ms minimum interval. The fixture checked that later callbacks read previously acknowledged values. This is sustained valid traffic; integrated unsolicited traffic and backpressure checks remain open. Local report: `target/script-preview-validation/8eb0651111414af480e47e75369939b9/summary.json`.

A follow-up run passed all 57 package cases. When an isolated execution worker completed the handshake and stopped reading, the 32 KiB script program write was still pending at the host deadline. The preview stopped the worker, joined the I/O thread, verified both profile cleanups and published no updates. This covers host-side program-write backpressure. Local report: `target/script-preview-validation/60dadb166b5a4b4ea865197889abac59/summary.json`.

On 2026-11-27, all 57 package cases passed with the expanded unexpected-message fixture. The worker sent 16 unexpected control messages after a valid frame and kept the pipe open. The preview rejected the first unexpected message, retained the single accepted snapshot, and verified cleanup of both AppContainer profiles. The case exited successfully after 1.22 seconds, before the fixture's 15-second wait could end. Local report: `target/script-preview-validation/67feb26e8cab4071ae4cef4a3dc5f739/summary.json`.

On 2026-11-28, all 59 package cases passed. The two new cases verified that AppContainer intake rejects package-defined font faces and font-family selection during compilation and cleans up the helper profile. The font-face fixture included the referenced TrueType file. Local report: `target/script-preview-validation/c4dee13c1009437794a4280b2b4f61d7/summary.json`.

On 2026-11-29, the package intake regression kept the HTML and stylesheet from the valid PNG example and omitted the referenced image. The AppContainer helper rejected the package during compilation, the host reported no validated scene, and the helper profile was removed. Local report: `target/script-preview-validation/a7a77e3bf542444e8019307536d88606/summary.json`.

The package intake image width regression used two single-row RGBA8 PNGs. The helper accepted the 4096-pixel image and the host independently validated the returned scene and image. The helper rejected the 4097-pixel image during compilation. Both runs verified helper profile cleanup. Local report: `target/script-preview-validation/859773f4b53542ee96afe8a8351b7e3c/summary.json`.

A subsequent isolated live fixture verified that `console`, `print`, `fetch`, `require`, `std` and `os` were absent during package callbacks while the bounded DOM update path remained usable. All 60 cases passed when the suite ran on its own. Two earlier concurrent validation runs each recorded one lifecycle initialization rejection while other heavy checks were running. The standalone result does not establish behavior under system-wide load. Local report: `target/script-preview-validation/36092ee0ddcd4c45a65ac0dc3eab1504/summary.json`.

The November 27, 2026 package regression passed all 49 cases. Its stale-batch case observed one accepted snapshot, a terminal context rejection and both AppContainer profile cleanups. Local report: `target/script-preview-validation/a0a163885e044380838b98afef58e944/summary.json`.

A follow-up run passed all 50 cases. Its truncated-response case distinguished incomplete data from clean end of stream and preserved the first accepted snapshot while cleaning up both profiles. Local report: `target/script-preview-validation/be50656d4e77491d9c3a6ce57a90e2dd/summary.json`.

The November 27, 2026 resource run passed 52 package cases. In two isolated live cases the second tick staged a change before exercising the heap or stack limit. Both returned a generic worker rejection, preserved revision 1 and cleaned up both profiles. The separate `js-memory` and `js-stack` probes confirmed the engine's specific allocation and stack errors without a deadline interrupt. Local package report: `target/script-preview-validation/87ca357f6f4c4e10ad2643bbbaea5d97/summary.json`.

### Baseline sandbox revalidation

On November 27, 2026, the full default sandbox suite passed 50 cases and confirmed 56 profile cleanups on the local Windows machine. The run used the existing release binary with `-SkipBuild`. The source tree was clean and the latest commit only changed tests and documentation. Local report: `target/sandbox-validation/75449bcbcb5c421c8d04c2e3e6060bf0/summary.json`.

The separate strict `network` loopback case failed. The host connected to its own local fixture and the AppContainer worker's connection timed out without an explicit access-denied result. The profile was cleaned up. The timeout remains inconclusive under the existing acceptance rule. The default suite includes the distinct `network-egress` case, which passed, and reports `G2Complete=false`. Separate loopback report: `target/sandbox-validation/d16feee6575f408a9e2d594ee1795972/summary.json`.

A separate elevated read-only rerun matched two receiving-side WFP AppContainer Loopback drops for its own test port. A subsequent run correlated both drops with the source port of the verified worker in the Windows TCP table. The updated acceptance rule accepts that captured evidence for controlled IPv4 TCP loopback. Overall G2 stays open. See [Loopback acceptance rule](m2-loopback.md#acceptance-rule).

The isolated live package path now has a real-worker watchdog regression. The test worker publishes one valid snapshot and stops responding at the second tick. The host deadline terminates the job and verifies both profile cleanups. This covers an unresponsive worker after startup. Host-death cleanup and the remaining process-level fault cases stay open. See [Integrated package watchdog check](m4-timers.md#integrated-package-watchdog-check).

### Abrupt preview termination

On November 27, 2026, a headless test using the isolated live package path verified that killing the preview process also terminated its live AppContainer worker. The test identified the child by its parent process ID and exact staged executable path, then waited on the child's process handle. The execution worker's AppContainer storage remained after both processes exited. The test explicitly removed its own profile using the Windows API and confirmed the storage was gone. Local report: `target/host-death-validation/fb468288994f4cacb7cbeaa4c7959e6e/result.json`.

The Windows job terminates the worker when the host's last job handle closes. Abrupt exit prevents the host's Rust cleanup from deleting the profile. G2 still requires recovery of test-owned or application-owned orphaned profiles with proof of ownership and liveness checks. [Windows job objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) · [DeleteAppContainerProfile](https://learn.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-deleteappcontainerprofile)

The launcher writes a per-run ownership record and holds it open exclusively during the profile lifetime. A headless check observed Windows reject a concurrent open, then verified that the record matched the run after both profiles were cleaned up. All 47 package regression cases also passed. Local report: `target/profile-lease-validation/a5742c7fd843454f8476be87b9cee878/result.json`. [Windows file sharing modes](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew)

From the preview's working directory, run `wallpaper-preview.exe --recover-preview-profile <run-name>` with one `preview-<pid>-<session>` or `intake-<pid>-<session>` name from `target/sandbox-runs`. Use the same Windows user that launched the preview. The command checks the ownership record and both recorded process IDs before removing the exact matching profile. Incomplete records, reused or inaccessible PIDs, and already missing profile storage cause the command to stop. Recovery is explicit and does not scan other runs. [OpenProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-openprocess)

On November 27, 2026, a follow-up process test confirmed that recovery refused an active lease, a live PID and a mismatched ownership token. After the test host and worker exited, the command deleted the test-owned profile with both original records present and verified that its storage was gone. Local report: `target/profile-recovery-validation/0d55edeef78a4a9595ae752bcca3e218/result.json`.

When a preview process starts its first sandbox worker, it checks up to 128 entries in `target/sandbox-runs/pending-profiles` under its working directory. Clean exits remove their markers. The same lease, ownership and liveness checks protect startup recovery. Earlier runs without index markers remain available to the explicit command if their records are complete. A version 2 record can also establish that the host stopped before starting worker creation. If launch intent is present and the worker PID is missing, the record stays in place for inspection.

On November 27, 2026, two separate preview launches verified that startup skipped the live test worker and recovered its orphaned profile on the next launch after forced host exit. The unrelated index marker remained in place. Local report: `target/auto-profile-validation/df0801fe60f245f6b79c0a9a1e163436/result.json`.

A separate run used a real test-owned AppContainer profile to verify the version 2 journal decisions. After both test processes exited, the test supplied a launch-intent-only record and observed that automatic recovery retained the profile. It then supplied the pre-launch record and verified deletion on the next startup. This simulates the journal phases. It does not reproduce a host crash during the Windows process creation call. Local report: `target/profile-phase-validation/c4c493fe5e514eed8fbe2950736ab2e6/result.json`.

With Job membership established at process creation, a November 27, 2026 follow-up again observed the live test worker terminate when its host was killed and its profile recover on the next launch. The healthy probe also verified zero capabilities, the Job limits and the baseline direct OS denials. This run exercised abrupt exit after worker launch. Local report: `target/atomic-job-validation/f34961a4221144e99165b2748af97691/result.json`.
