# M5 Archive Traversal, Decompression, Asset, and Compiled Package Limits

This document records the M5 security and boundary tests implemented in `wallpaper-platform` (`archive_limits.rs` and `tests/archive_and_asset_limits.rs`).

## Covered Threat and Failure Vectors

1. **Archive Traversal & Path Conflicts (`validate_archive_paths`)**:
   - Rejects `..` traversal (`../secret.txt`, `assets/../../secret.txt`), rooted/drive paths (`/etc/passwd`, `C:/...`), backslashes, and Windows reserved device names (`CON.txt`, `LPT1.js`).
   - Rejects ASCII case collisions (`manifest.json` vs `Manifest.json`) and file/directory prefix conflicts (`assets` vs `assets/bg.png`).
2. **Decompression & Expansion Limits (`BoundedDecompressor`, `DecompressionLimits`)**:
   - Enforces `max_entries`, `max_compressed_bytes`, `max_uncompressed_bytes`, `max_total_uncompressed_bytes`, and `max_expansion_ratio` before allocating or expanding outputs (blocking zip-bomb expansion ratios and cumulative multi-entry overflows).
3. **Decoded Asset Limits (`wallpaper_media::decode_png`, `wallpaper_media::tiling::plan_image_tiles`)**:
   - Rejects truncated/corrupt PNG streams and images whose decoded RGBA8 footprint exceeds the active `maxDecodedImageBytes` budget before pixel allocation.
4. **Malformed Compiled Packages (`wallpaper_compiler::provenance::verify_compiled`)**:
   - Rejects truncated compiled provenance records, corrupted payload bytes, unexpected trailing bytes, and mismatched compilation modes (`Flat` vs `Groups`).
5. **Resource Cleanup (`TempStagingDir`)**:
   - Verifies RAII cleanup deletes all temporary staging files and directories when archive or package validation fails mid-import.
