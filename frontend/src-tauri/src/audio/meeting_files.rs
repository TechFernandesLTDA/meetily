//! The files the app keeps in the folder of a meeting, and how to erase them.

use std::path::Path;

/// Written by the recorder, the import and the summary. Anything else in the folder is of the user.
fn is_ours(name: &str) -> bool {
    name.starts_with("audio.")
        || matches!(name, "metadata.json" | "transcripts.json" | ".checkpoints" | ".DS_Store")
        || name.starts_with(".metadata.json.")
        || name.starts_with(".transcripts.json.")
}

/// Erases the audio, the transcript and the data of one meeting. The folder goes too when
/// nothing of the user is left in it. Returns whether everything of the app is gone.
pub fn erase(folder: &Path) -> std::io::Result<bool> {
    // A link would lead the deletion somewhere else.
    let kind = std::fs::symlink_metadata(folder)?;
    if !kind.is_dir() {
        return Ok(false);
    }
    // Only a folder this app made: every recording and import writes one of these.
    let made_here = ["metadata.json", "transcripts.json"].iter().any(|name| folder.join(name).is_file());
    if !made_here {
        return Ok(false);
    }
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if !entry.file_name().to_str().is_some_and(is_ours) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            std::fs::remove_dir_all(entry.path())?;
        } else {
            std::fs::remove_file(entry.path())?;
        }
    }
    // Refuses a folder that still has something inside.
    let _ = std::fs::remove_dir(folder);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_files_of_the_app_are_erased() {
        let root = tempfile::tempdir().unwrap();
        let mine = root.path().join("reuniao");
        std::fs::create_dir_all(mine.join(".checkpoints")).unwrap();
        for name in ["audio.mp4", "metadata.json", "transcripts.json", ".checkpoints/1.mp4"] {
            std::fs::write(mine.join(name), b"x").unwrap();
        }
        assert!(erase(&mine).unwrap());
        assert!(!mine.exists());

        let shared = root.path().join("com-anotacoes");
        std::fs::create_dir_all(&shared).unwrap();
        for name in ["audio.mp4", "metadata.json", "minhas anotações.docx"] {
            std::fs::write(shared.join(name), b"x").unwrap();
        }
        assert!(erase(&shared).unwrap());
        let left: Vec<_> = std::fs::read_dir(&shared).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(left, vec!["minhas anotações.docx"]);
    }

    #[test]
    fn a_folder_that_is_not_of_a_meeting_is_left_alone() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("audio.mp4"), b"x").unwrap();
        assert!(!erase(root.path()).unwrap());
        assert!(root.path().join("audio.mp4").exists());
        assert!(erase(&root.path().join("nao-existe")).is_err());
    }
}
