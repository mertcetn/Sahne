use std::fs;

use wallpaper_compiler::Viewport;
use wallpaper_compiler::fixtures;
use wallpaper_compiler::provenance::{Mode, verify_compiled, write_compiled};
use wallpaper_format::ErrorCode;
use wallpaper_media::tiling::plan_image_tiles;
use wallpaper_media::{Error as MediaError, decode_png};
use wallpaper_platform::archive_limits::{
    ArchiveError, BoundedDecompressor, DecompressionLimits, TempStagingDir, validate_archive_paths,
};
use wallpaper_scene::Color;

#[test]
fn archive_traversal_and_path_conflicts_are_rejected() {
    for bad_path in [
        "../secret.txt",
        "assets/../../secret.txt",
        "/etc/passwd",
        "C:/Windows/System32/cmd.exe",
        "assets\\bg.png",
        "CON.txt",
        "LPT1.js",
    ] {
        let err = validate_archive_paths(&["manifest.json", bad_path])
            .expect_err("must reject unsafe archive path");
        assert!(matches!(
            err,
            ArchiveError::Diagnostic(diag) if diag.code == ErrorCode::InvalidPath
        ));
    }

    let case_err = validate_archive_paths(&["manifest.json", "Manifest.json"])
        .expect_err("must reject case collision");
    assert!(matches!(
        case_err,
        ArchiveError::Diagnostic(diag) if diag.code == ErrorCode::CaseCollision
    ));

    let conflict_err = validate_archive_paths(&["assets", "assets/bg.png"])
        .expect_err("must reject file/directory prefix conflict");
    assert!(matches!(
        conflict_err,
        ArchiveError::Diagnostic(diag) if diag.code == ErrorCode::PathConflict
    ));
}

#[test]
fn decompression_limits_reject_zip_bombs_and_cumulative_overflow() {
    let limits = DecompressionLimits {
        max_entries: 4,
        max_compressed_bytes: 64,
        max_uncompressed_bytes: 256,
        max_total_uncompressed_bytes: 300,
        max_expansion_ratio: 16,
    };
    let mut decompressor = BoundedDecompressor::new(limits);

    // 2 compressed bytes expanding to 100 bytes (50x ratio > 16x limit).
    let bomb = [100u8, b'A'];
    let err = decompressor
        .unpack_rle_entry(&bomb, 100)
        .expect_err("must reject excessive expansion ratio");
    assert_eq!(err, ArchiveError::ExpansionRatioExceeded);

    // Valid 160-byte entry (20 compressed bytes -> 8x ratio).
    let mut valid_200 = Vec::new();
    for _ in 0..10 {
        valid_200.extend_from_slice(&[16u8, b'X']);
    }
    let unpacked = decompressor
        .unpack_rle_entry(&valid_200, 160)
        .expect("160-byte entry within limits");
    assert_eq!(unpacked.len(), 160);

    // Second 160-byte entry pushes total to 320 > 300 limit.
    let err = decompressor
        .unpack_rle_entry(&valid_200, 160)
        .expect_err("must reject cumulative total overflow");
    assert_eq!(err, ArchiveError::DecompressionBudgetExceeded);
}

#[test]
fn decoded_asset_limits_reject_oversized_and_corrupt_images() {
    let truncated_png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
    assert!(decode_png(truncated_png, 128 * 1024 * 1024).is_err());

    let err = plan_image_tiles(16_384, 4096, 4096, 128 * 1024 * 1024)
        .expect_err("256 MiB decoded image must exceed 128 MiB budget");
    assert_eq!(err, MediaError::BudgetExceeded);
}

#[test]
fn malformed_compiled_packages_fail_provenance_verification() {
    let package = fixtures::static_package().expect("static fixture");
    let viewport = Viewport {
        width: 1920,
        height: 1080,
        background: Color([12, 17, 22, 255]),
    };

    let mut valid_record = Vec::new();
    write_compiled(&mut valid_record, &package, viewport, Mode::Flat)
        .expect("write compiled provenance record");

    // Truncated record.
    let truncated = &valid_record[..valid_record.len() / 2];
    assert!(verify_compiled(truncated, &package, viewport, Mode::Flat).is_err());

    // Corrupted payload byte.
    let mut corrupted = valid_record.clone();
    let mid = corrupted.len() / 2;
    corrupted[mid] ^= 0xFF;
    assert!(verify_compiled(corrupted.as_slice(), &package, viewport, Mode::Flat).is_err());

    // Trailing garbage byte.
    let mut trailing = valid_record.clone();
    trailing.push(0x00);
    assert!(verify_compiled(trailing.as_slice(), &package, viewport, Mode::Flat).is_err());

    // Wrong compilation mode.
    assert!(verify_compiled(valid_record.as_slice(), &package, viewport, Mode::Groups).is_err());
}

#[test]
fn staging_resources_are_cleaned_up_when_validation_fails() {
    let staged_path = {
        let staging = TempStagingDir::create("sahne_m5_cleanup").expect("create staging dir");
        let temp_file = staging.path().join("untrusted.bin");
        fs::write(&temp_file, b"malformed").expect("write staged file");
        assert!(temp_file.exists());

        // Simulate failed archive path validation before returning early.
        let result = validate_archive_paths(&["manifest.json", "../escape.txt"]);
        assert!(result.is_err());

        staging.path().to_path_buf()
    };

    assert!(
        !staged_path.exists(),
        "staging directory must be removed on drop after validation failure"
    );
}
