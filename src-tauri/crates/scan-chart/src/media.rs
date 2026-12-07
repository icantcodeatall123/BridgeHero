//! Ports of `audio/audio-scanner.ts` and `video/video-scanner.ts`.

use crate::interfaces::{ChartFile, FolderIssue, FolderIssueType};
use crate::utils::{
    get_basename, has_audio_extension, has_audio_name, has_bad_video_name, has_video_name,
};

/// `scanAudio` (audio fingerprinting is not implemented in the original either).
pub(crate) fn scan_audio(files: &[ChartFile]) -> Vec<FolderIssue> {
    let mut folder_issues = Vec::new();
    let mut audio_count = 0;
    let mut stem_names: Vec<&str> = Vec::new();

    for file in files {
        if has_audio_extension(&file.file_name) {
            if has_audio_name(&file.file_name) {
                let basename = get_basename(&file.file_name);
                stem_names.push(basename);
                if !matches!(basename.to_lowercase().as_str(), "preview" | "crowd") {
                    audio_count += 1;
                }
            } else {
                folder_issues.push(FolderIssue {
                    folder_issue: FolderIssueType::InvalidAudio,
                    description: format!("\"{}\" is not a valid audio stem name.", file.file_name),
                });
            }
        }
    }

    let mut unique = stem_names.clone();
    unique.sort_unstable();
    unique.dedup();
    if unique.len() != stem_names.len() {
        folder_issues.push(FolderIssue {
            folder_issue: FolderIssueType::MultipleAudio,
            description: "This chart has multiple audio files of the same stem.".to_string(),
        });
    }

    if audio_count == 0 {
        folder_issues.push(FolderIssue {
            folder_issue: FolderIssueType::NoAudio,
            description: "This chart doesn't have an audio file.".to_string(),
        });
    }

    folder_issues
}

/// `scanVideo`: returns `(hasVideoBackground, folderIssues)`.
pub(crate) fn scan_video(files: &[ChartFile]) -> (bool, Vec<FolderIssue>) {
    let mut folder_issues = Vec::new();
    let mut video_count = 0;

    for file in files {
        if has_video_name(&file.file_name) {
            video_count += 1;
            if has_bad_video_name(&file.file_name) {
                folder_issues.push(FolderIssue {
                    folder_issue: FolderIssueType::BadVideo,
                    description: format!(
                        "\"{}\" will not work on Linux and should be converted to .webm.",
                        file.file_name
                    ),
                });
            }
        }
    }

    if video_count > 1 {
        folder_issues.push(FolderIssue {
            folder_issue: FolderIssueType::MultipleVideo,
            description: "This chart has multiple video background files.".to_string(),
        });
    }

    (video_count > 0, folder_issues)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> ChartFile {
        ChartFile::new(name, Vec::new())
    }

    #[test]
    fn audio_issues() {
        let issues = scan_audio(&[
            file("song.ogg"),
            file("Song.ogg"),
            file("guitar.mp3"),
            file("guitar.ogg"),
            file("preview.ogg"),
        ]);
        let kinds: Vec<FolderIssueType> = issues.iter().map(|i| i.folder_issue).collect();
        assert_eq!(
            kinds,
            vec![
                FolderIssueType::InvalidAudio,
                FolderIssueType::MultipleAudio
            ]
        );
        assert_eq!(
            issues[0].description,
            "\"Song.ogg\" is not a valid audio stem name."
        );

        let issues = scan_audio(&[file("preview.ogg"), file("crowd.ogg")]);
        assert_eq!(
            issues.last().map(|i| i.folder_issue),
            Some(FolderIssueType::NoAudio)
        );
    }

    #[test]
    fn video_issues() {
        let (has_video, issues) =
            scan_video(&[file("video.mp4"), file("video.webm"), file("Video.webm")]);
        assert!(has_video);
        let kinds: Vec<FolderIssueType> = issues.iter().map(|i| i.folder_issue).collect();
        assert_eq!(
            kinds,
            vec![FolderIssueType::BadVideo, FolderIssueType::MultipleVideo]
        );
        assert!(!scan_video(&[file("video.mkv")]).0);
    }
}
