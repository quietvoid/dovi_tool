use std::path::Path;

use anyhow::Result;
use assert_cmd::cargo;
use assert_fs::prelude::*;
use predicates::prelude::*;

use dolby_vision::rpu::extension_metadata::blocks::ExtMetadataBlock;

const SUBCOMMAND: &str = "extract-rpu";

#[test]
fn help() -> Result<()> {
    let mut cmd = cargo::cargo_bin_cmd!();
    let assert = cmd.arg(SUBCOMMAND).arg("--help").assert();

    assert
        .success()
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains(
            "dovi_tool extract-rpu [OPTIONS] [input_pos]",
        ));
    Ok(())
}

#[test]
fn extract_rpu() -> Result<()> {
    let mut cmd = cargo::cargo_bin_cmd!();
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/hevc_tests/regular.hevc");
    let expected_rpu = Path::new("assets/hevc_tests/regular_rpu.bin");

    let output_rpu = temp.child("RPU.bin");

    let assert = cmd
        .arg(SUBCOMMAND)
        .arg(input_file)
        .arg("--rpu-out")
        .arg(output_rpu.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_rpu
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_rpu));

    Ok(())
}

#[test]
fn mode_mel() -> Result<()> {
    let mut cmd = cargo::cargo_bin_cmd!();
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/hevc_tests/regular.hevc");
    let expected_rpu = Path::new("assets/hevc_tests/regular_rpu_mel.bin");

    let output_rpu = temp.child("RPU.bin");

    let assert = cmd
        .arg("--mode")
        .arg("1")
        .arg(SUBCOMMAND)
        .arg(input_file)
        .arg("--rpu-out")
        .arg(output_rpu.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_rpu
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_rpu));

    Ok(())
}

/// Edit config with specific active area
#[test]
fn edit_config() -> Result<()> {
    let mut cmd = cargo::cargo_bin_cmd!();
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/hevc_tests/regular.hevc");
    let edit_config = Path::new("assets/editor_examples/active_area_all.json");

    let output_rpu = temp.child("RPU.bin");

    let assert = cmd
        .arg("--edit-config")
        .arg(edit_config)
        .arg(SUBCOMMAND)
        .arg(input_file)
        .arg("--rpu-out")
        .arg(output_rpu.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_rpu.assert(predicate::path::is_file());

    let rpus = dolby_vision::rpu::utils::parse_rpu_file(output_rpu.as_ref())?;
    assert_eq!(rpus.len(), 259);

    rpus.iter().for_each(|rpu| {
        let block = rpu.vdr_dm_data.as_ref().unwrap().get_block(5).unwrap();
        if let ExtMetadataBlock::Level5(b) = block {
            assert_eq!(vec![0, 0, 210, 210], b.get_offsets_vec());
        }
    });

    Ok(())
}

#[test]
fn extract_rpu_mkv() -> Result<()> {
    let mut cmd = cargo::cargo_bin_cmd!();
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/hevc_tests/regular.mkv");
    let expected_rpu = Path::new("assets/hevc_tests/regular_rpu.bin");

    let output_rpu = temp.child("RPU.bin");

    let assert = cmd
        .arg(SUBCOMMAND)
        .arg(input_file)
        .arg("--rpu-out")
        .arg(output_rpu.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_rpu
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_rpu));

    Ok(())
}

#[test]
fn extract_rpu_not_found() -> Result<()> {
    let mut cmd = cargo::cargo_bin_cmd!();
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/hevc_tests/regular_bl_start_code_4.hevc");
    let output_rpu = temp.child("RPU.bin");

    let assert = cmd
        .arg(SUBCOMMAND)
        .arg(input_file)
        .arg("--rpu-out")
        .arg(output_rpu.as_ref())
        .assert();

    assert
        .failure()
        .stderr(predicate::str::contains(
            "Error: No RPU was found in input file",
        ))
        .stdout(predicate::str::is_empty());

    output_rpu.assert(predicate::path::exists().not());

    Ok(())
}

#[test]
fn extract_rpu_duplicate_frame_0() -> Result<()> {
    let mut cmd = cargo::cargo_bin_cmd!();
    let temp = assert_fs::TempDir::new().unwrap();

    let expected_rpu = Path::new("assets/hevc_tests/regular_rpu.bin");
    let hevc_bytes = std::fs::read("assets/hevc_tests/regular.hevc")?;

    // Duplicate the first RPU NALU (frame 0) in place
    let rpu_start = hevc_bytes
        .windows(6)
        .position(|w| w == [0, 0, 0, 1, 0x7C, 0x01])
        .unwrap();
    let rpu_end = rpu_start
        + 6
        + hevc_bytes[rpu_start + 6..]
            .windows(4)
            .position(|w| w == [0, 0, 0, 1])
            .unwrap();

    let dup_hevc_bytes = [
        &hevc_bytes[..rpu_end],
        &hevc_bytes[rpu_start..rpu_end],
        &hevc_bytes[rpu_end..],
    ]
    .concat();

    let dup_input = temp.child("dup_frame_0.hevc");
    dup_input.write_binary(&dup_hevc_bytes)?;

    let output_rpu = temp.child("RPU.bin");

    let assert = cmd
        .arg(SUBCOMMAND)
        .arg(dup_input.as_ref())
        .arg("--rpu-out")
        .arg(output_rpu.as_ref())
        .assert();

    assert
        .success()
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains(
            "Warning: Unexpected RPU NALU found for frame 0. Discarding.",
        ));

    output_rpu
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_rpu));

    Ok(())
}
