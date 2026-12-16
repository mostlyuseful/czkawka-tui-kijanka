use czkawka_core::tools::broken_files::CheckedTypes;
use std::{fs, process::Command};

#[test]
fn inspection_rejects_disguised_concat_for_probe_and_decode() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let movie = root.join("control.mp4");
    let playlist = root.join("playlist.mp4");
    let report = root.join("report.log");
    assert!(
        Command::new("ffmpeg")
            .env_remove("FFREPORT")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=128x80:duration=1",
                "-threads",
                "1",
                "-c:v",
                "mpeg4"
            ])
            .arg(&movie)
            .status()
            .unwrap()
            .success()
    );
    fs::write(&playlist, "ffconcat version 1.0\nfile control.mp4\n").unwrap();
    // A real, decodable local movie referenced by a working indirect input.
    assert!(
        Command::new("ffprobe")
            .env_remove("FFREPORT")
            .args(["-v", "error"])
            .arg(&playlist)
            .status()
            .unwrap()
            .success()
    );
    for flag in [CheckedTypes::VIDEO_FFPROBE, CheckedTypes::VIDEO_FFMPEG] {
        let output = Command::new(env!("CARGO_BIN_EXE_kijanka"))
            .env("HOME", root)
            .env("RAYON_NUM_THREADS", "2")
            .env("FFREPORT", format!("file={}", report.display()))
            .arg("--internal-check-inputs")
            .arg(flag.bits().to_string())
            .arg(&movie)
            .arg(&playlist)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(result[0].is_null(), "{result}");
        let broken = result[2].as_array().unwrap();
        assert_eq!(broken.len(), 1, "{result}");
        assert_eq!(broken[0]["path"], playlist.to_str().unwrap());
        assert!(!report.exists());
    }
}
