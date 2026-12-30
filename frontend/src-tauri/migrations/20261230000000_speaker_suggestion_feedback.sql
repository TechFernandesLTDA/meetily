-- Guarda sugestões de nome recusadas ou confirmadas para que uma sugestão
-- recusada nunca volte a aparecer na tela "Quem é quem?".
CREATE TABLE IF NOT EXISTS speaker_suggestion_feedback (
    meeting_id TEXT NOT NULL,
    speaker_key TEXT NOT NULL,
    name_folded TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('dismissed', 'confirmed')),
    created_at TEXT NOT NULL,
    PRIMARY KEY (meeting_id, speaker_key, name_folded)
);
