use crate::api::{MeetingDetails, MeetingTranscript};
use crate::database::repositories::transcript::TranscriptsRepository;
use crate::database::models::{MeetingModel, Transcript};
use chrono::Utc;
use sqlx::{Connection, Error as SqlxError, SqliteConnection, SqlitePool};
use log::{error, info};

pub struct MeetingsRepository;

impl MeetingsRepository {
    pub async fn get_meetings(pool: &SqlitePool) -> Result<Vec<MeetingModel>, sqlx::Error> {
        let meetings =
            sqlx::query_as::<_, MeetingModel>("SELECT * FROM meetings ORDER BY created_at DESC")
                .fetch_all(pool)
                .await?;
        Ok(meetings)
    }

    /// Where the files of the meeting are, and whether another meeting uses the same folder.
    pub async fn folder_of(pool: &SqlitePool, meeting_id: &str) -> Result<Option<(String, bool)>, SqlxError> {
        let folder: Option<Option<String>> = sqlx::query_scalar("SELECT folder_path FROM meetings WHERE id = ?")
            .bind(meeting_id)
            .fetch_optional(pool)
            .await?;
        let Some(folder) = folder.flatten().filter(|folder| !folder.trim().is_empty()) else {
            return Ok(None);
        };
        let users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM meetings WHERE folder_path = ?")
            .bind(&folder)
            .fetch_one(pool)
            .await?;
        Ok(Some((folder, users > 1)))
    }

    pub async fn delete_meeting(pool: &SqlitePool, meeting_id: &str) -> Result<bool, SqlxError> {
        if meeting_id.trim().is_empty() {
            return Err(SqlxError::Protocol(
                "meeting_id cannot be empty".to_string(),
            ));
        }

        let mut conn = pool.acquire().await?;
        let mut transaction = conn.begin().await?;

        match delete_meeting_with_transaction(&mut transaction, meeting_id).await {
            Ok(success) => {
                if success {
                    transaction.commit().await?;
                    info!(
                        "Successfully deleted meeting {} and all associated data",
                        meeting_id
                    );
                    Ok(true)
                } else {
                    transaction.rollback().await?;
                    Ok(false)
                }
            }
            Err(e) => {
                let _ = transaction.rollback().await;
                error!("Failed to delete meeting {}: {}", meeting_id, e);
                Err(e)
            }
        }
    }

    pub async fn get_meeting(
        pool: &SqlitePool,
        meeting_id: &str,
    ) -> Result<Option<MeetingDetails>, SqlxError> {
        if meeting_id.trim().is_empty() {
            return Err(SqlxError::Protocol(
                "meeting_id cannot be empty".to_string(),
            ));
        }

        let mut conn = pool.acquire().await?;
        let mut transaction = conn.begin().await?;

        // Get meeting details
        let meeting: Option<MeetingModel> =
            sqlx::query_as("SELECT id, title, created_at, updated_at, folder_path FROM meetings WHERE id = ?")
                .bind(meeting_id)
                .fetch_optional(&mut *transaction)
                .await?;

        if meeting.is_none() {
            transaction.rollback().await?;
            return Err(SqlxError::RowNotFound);
        }

        if let Some(meeting) = meeting {
            // Get all transcripts for this meeting
            let transcripts =
                sqlx::query_as::<_, Transcript>("SELECT * FROM transcripts WHERE meeting_id = ?")
                    .bind(meeting_id)
                    .fetch_all(&mut *transaction)
                    .await?;

            transaction.commit().await?;

            // Convert Transcript to MeetingTranscript
            let aliases = TranscriptsRepository::speaker_aliases(pool, meeting_id)
                .await
                .unwrap_or_default();
            let meeting_transcripts = transcripts
                .into_iter()
                .map(|t| {
                    let speaker_key = t.speaker_key.clone();
                    MeetingTranscript {
                        id: t.id,
                        text: t.transcript,
                        timestamp: t.timestamp,
                        audio_start_time: t.audio_start_time,
                        audio_end_time: t.audio_end_time,
                        duration: t.duration,
                        speaker: TranscriptsRepository::display_speaker(&aliases, t.speaker, t.speaker_key),
                        speaker_key,
                    }
                })
                .collect::<Vec<_>>();

            Ok(Some(MeetingDetails {
                id: meeting.id,
                title: meeting.title,
                created_at: meeting.created_at.0.to_rfc3339(),
                updated_at: meeting.updated_at.0.to_rfc3339(),
                transcripts: meeting_transcripts,
            }))
        } else {
            transaction.rollback().await?;
            Ok(None)
        }
    }

    /// Get meeting metadata without transcripts (for pagination)
    pub async fn get_meeting_metadata(
        pool: &SqlitePool,
        meeting_id: &str,
    ) -> Result<Option<MeetingModel>, SqlxError> {
        if meeting_id.trim().is_empty() {
            return Err(SqlxError::Protocol(
                "meeting_id cannot be empty".to_string(),
            ));
        }

        let meeting: Option<MeetingModel> =
            sqlx::query_as("SELECT id, title, created_at, updated_at, folder_path FROM meetings WHERE id = ?")
                .bind(meeting_id)
                .fetch_optional(pool)
                .await?;

        Ok(meeting)
    }

    /// Get meeting transcripts with pagination support
    pub async fn get_meeting_transcripts_paginated(
        pool: &SqlitePool,
        meeting_id: &str,
        limit: i64,
        offset: i64,
    ) -> Result<(Vec<Transcript>, i64), SqlxError> {
        if meeting_id.trim().is_empty() {
            return Err(SqlxError::Protocol(
                "meeting_id cannot be empty".to_string(),
            ));
        }

        // Get total count of transcripts for this meeting
        let total: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM transcripts WHERE meeting_id = ?"
        )
        .bind(meeting_id)
        .fetch_one(pool)
        .await?;

        // Get paginated transcripts ordered by audio_start_time
        let transcripts = sqlx::query_as::<_, Transcript>(
            "SELECT * FROM transcripts
             WHERE meeting_id = ?
             ORDER BY audio_start_time ASC
             LIMIT ? OFFSET ?"
        )
        .bind(meeting_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        Ok((transcripts, total.0))
    }

    pub async fn update_meeting_title(
        pool: &SqlitePool,
        meeting_id: &str,
        new_title: &str,
    ) -> Result<bool, SqlxError> {
        if meeting_id.trim().is_empty() {
            return Err(SqlxError::Protocol(
                "meeting_id cannot be empty".to_string(),
            ));
        }

        let mut conn = pool.acquire().await?;
        let mut transaction = conn.begin().await?;

        let now = Utc::now().naive_utc();

        // A title saved through this path was typed by the user: mark it so the
        // automatic organizer and the summary rename leave it alone.
        let rows_affected = sqlx::query(
            "UPDATE meetings SET title = ?, title_source = 'manual', updated_at = ? WHERE id = ?",
        )
        .bind(new_title)
        .bind(now)
        .bind(meeting_id)
        .execute(&mut *transaction)
        .await?;
        if rows_affected.rows_affected() == 0 {
            transaction.rollback().await?;
            return Ok(false);
        }
        transaction.commit().await?;
        Ok(true)
    }

    pub async fn update_meeting_name(
        pool: &SqlitePool,
        meeting_id: &str,
        new_title: &str,
    ) -> Result<bool, SqlxError> {
        let mut transaction = pool.begin().await?;
        let now = Utc::now();

        // Update meetings table. The summary's suggested name only replaces the
        // placeholder title from recording time; a title typed by the user
        // ('manual') or built by the organizer ('auto') is kept.
        let meeting_update = sqlx::query(
            "UPDATE meetings
             SET title = CASE WHEN title_source = 'default' THEN ? ELSE title END, updated_at = ?
             WHERE id = ?",
        )
        .bind(new_title)
        .bind(now)
        .bind(meeting_id)
        .execute(&mut *transaction)
        .await?;

        if meeting_update.rows_affected() == 0 {
            transaction.rollback().await?;
            return Ok(false); // Meeting not found
        }

        // Update transcript_chunks table
        sqlx::query(
            "UPDATE transcript_chunks
             SET meeting_name = (SELECT title FROM meetings WHERE id = ?1)
             WHERE meeting_id = ?1",
        )
        .bind(meeting_id)
        .execute(&mut *transaction)
        .await?;

        transaction.commit().await?;
        Ok(true)
    }
}

async fn delete_meeting_with_transaction(
    transaction: &mut SqliteConnection,
    meeting_id: &str,
) -> Result<bool, SqlxError> {
    // Check if meeting exists
    let meeting_exists: Option<(i64,)> = sqlx::query_as("SELECT 1 FROM meetings WHERE id = ?")
        .bind(meeting_id)
        .fetch_optional(&mut *transaction)
        .await?;

    if meeting_exists.is_none() {
        error!("Meeting {} not found for deletion", meeting_id);
        return Ok(false);
    }

    // Delete from related tables in proper order
    // 1. Delete from transcript_chunks
    sqlx::query("DELETE FROM transcript_chunks WHERE meeting_id = ?")
        .bind(meeting_id)
        .execute(&mut *transaction)
        .await?;

    // 2. Delete from summary_processes
    sqlx::query("DELETE FROM summary_processes WHERE meeting_id = ?")
        .bind(meeting_id)
        .execute(&mut *transaction)
        .await?;

    // 3. Delete from transcripts
    sqlx::query("DELETE FROM transcripts WHERE meeting_id = ?")
        .bind(meeting_id)
        .execute(&mut *transaction)
        .await?;

    // Rows kept by newer features, which have no foreign key. Tasks typed by
    // hand or already done are kept, detached from the meeting.
    for statement in [
        "DELETE FROM speaker_aliases WHERE meeting_id = ?",
        "DELETE FROM speaker_suggestion_feedback WHERE meeting_id = ?",
        "DELETE FROM autopilot_results WHERE meeting_id = ?",
        "DELETE FROM meeting_participants WHERE meeting_id = ?",
        "DELETE FROM task_runs WHERE meeting_id = ?",
        "DELETE FROM obsidian_notes WHERE meeting_id = ?",
        "DELETE FROM tasks WHERE meeting_id = ? AND source = 'auto' AND status = 'open' AND edited = 0",
        "UPDATE tasks SET meeting_id = NULL WHERE meeting_id = ?",
    ] {
        sqlx::query(statement)
            .bind(meeting_id)
            .execute(&mut *transaction)
            .await?;
    }

    // 4. Finally, delete the meeting
    let result = sqlx::query("DELETE FROM meetings WHERE id = ?")
        .bind(meeting_id)
        .execute(&mut *transaction)
        .await?;

    Ok(result.rows_affected() > 0)
}

#[cfg(test)]
mod folder_tests {
    use super::*;

    #[tokio::test]
    async fn a_folder_used_by_two_meetings_is_reported_as_shared() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        for (id, folder) in [("a", Some("/x/um")), ("b", Some("/x/dois")), ("c", Some("/x/dois")), ("d", None)] {
            sqlx::query("INSERT INTO meetings (id, title, created_at, updated_at, folder_path) VALUES (?, 't', '2026-12-01', '2026-12-01', ?)")
                .bind(id)
                .bind(folder)
                .execute(&pool)
                .await
                .unwrap();
        }
        let of = |id: &'static str| MeetingsRepository::folder_of(&pool, id);
        assert_eq!(of("a").await.unwrap(), Some(("/x/um".to_string(), false)));
        assert_eq!(of("b").await.unwrap(), Some(("/x/dois".to_string(), true)));
        assert_eq!(of("d").await.unwrap(), None);
        assert_eq!(of("nenhuma").await.unwrap(), None);
    }

    #[tokio::test]
    async fn delete_meeting_removes_speaker_suggestion_feedback_and_rollback_works() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();

        sqlx::query("INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m1', 'Teste', '2026-12-30', '2026-12-30')")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO speaker_suggestion_feedback (meeting_id, speaker_key, name_folded, status, created_at) VALUES ('m1', 'system:1', 'paulo souza', 'dismissed', '2026-12-30')")
            .execute(&pool)
            .await
            .unwrap();

        assert!(MeetingsRepository::delete_meeting(&pool, "m1").await.unwrap());
        let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM speaker_suggestion_feedback WHERE meeting_id = 'm1'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(left, 0);

        // Testa o SQL documentado de volta atrás da migração.
        sqlx::query("DROP TABLE IF EXISTS speaker_suggestion_feedback").execute(&pool).await.unwrap();
        sqlx::query("DELETE FROM _sqlx_migrations WHERE version = 20261230000000").execute(&pool).await.unwrap();
        let mig_left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations WHERE version = 20261230000000")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(mig_left, 0);
    }
}
