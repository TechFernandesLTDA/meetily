'use client';

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { visibleSuggestions, type SpeakerNameSuggestion } from '@/hooks/meeting-details/useSpeakerSuggestions';
import {
  LIVE_SUGGESTION_GAP_MS,
  callLineCount,
  liveTurnsFrom,
  pendingDismissedKeys,
  recordLiveSuggestionFeedback,
  shouldAskForNames,
  type LiveTurnInput,
} from '@/lib/liveSpeakerSuggestions';

const NONE: SpeakerNameSuggestion[] = [];

/**
 * Sugestões de nome enquanto a reunião é gravada. Procura de tempos em tempos
 * (não a cada fala) e só quando chegaram falas novas da chamada. Confirmar
 * usa o mesmo `rename` do clique no nome; dispensar vale até o fim da gravação.
 */
export function useLiveSpeakerSuggestions(
  transcripts: readonly LiveTurnInput[],
  isRecording: boolean,
  rename: (speakerKey: string, displayName: string) => Promise<void>,
  participants: readonly string[] = [],
) {
  const [suggestions, setSuggestions] = useState<SpeakerNameSuggestion[]>([]);
  const [dismissed, setDismissed] = useState<Set<string>>(new Set());
  const transcriptsRef = useRef(transcripts);
  transcriptsRef.current = transcripts;
  const participantsRef = useRef(participants);
  participantsRef.current = participants;
  const dismissedRef = useRef(dismissed);
  dismissedRef.current = dismissed;
  const lastAskedAt = useRef<number | null>(null);
  const lastLineCount = useRef(0);
  const busy = useRef(false);

  // Também roda ao voltar para esta tela no meio da gravação: as recusas já feitas
  // continuam valendo. A fila só é esvaziada quando outra gravação começa.
  useEffect(() => {
    setSuggestions([]);
    setDismissed(new Set(isRecording ? pendingDismissedKeys() : []));
    lastAskedAt.current = null;
    lastLineCount.current = 0;
  }, [isRecording]);

  const ask = useCallback(async () => {
    const current = transcriptsRef.current;
    const lineCount = callLineCount(current);
    const now = Date.now();
    if (busy.current || !shouldAskForNames({ now, lastAskedAt: lastAskedAt.current, lastLineCount: lastLineCount.current, lineCount })) {
      return;
    }
    busy.current = true;
    lastAskedAt.current = now;
    lastLineCount.current = lineCount;
    try {
      const dismissedPairs = Array.from(dismissedRef.current).map((entry) => {
        const idx = entry.lastIndexOf(':');
        return {
          speakerKey: idx >= 0 ? entry.slice(0, idx) : entry,
          name: idx >= 0 ? entry.slice(idx + 1) : '',
        };
      });
      const found = await invoke<SpeakerNameSuggestion[]>('api_suggest_speaker_names_live', {
        turns: liveTurnsFrom(current),
        participants: Array.from(participantsRef.current),
        dismissed: dismissedPairs,
      });
      setSuggestions(Array.isArray(found) ? found : []);
    } catch {
      // Conveniência: sem sugestão é o mesmo que nenhuma encontrada.
    } finally {
      busy.current = false;
    }
  }, []);

  useEffect(() => {
    if (!isRecording) return;
    const timer = window.setInterval(() => void ask(), Math.round(LIVE_SUGGESTION_GAP_MS / 5));
    return () => window.clearInterval(timer);
  }, [isRecording, ask]);

  const dismiss = useCallback((item: SpeakerNameSuggestion) => {
    setDismissed((previous) => new Set(previous).add(`${item.speaker_key}:${item.name}`));
    recordLiveSuggestionFeedback({
      speakerKey: item.speaker_key,
      name: item.name,
      status: 'dismissed',
    });
  }, []);

  const confirm = useCallback(async (item: SpeakerNameSuggestion) => {
    await rename(item.speaker_key, item.name);
    recordLiveSuggestionFeedback({
      speakerKey: item.speaker_key,
      name: item.name,
      status: 'confirmed',
    });
    setSuggestions((previous) => previous.filter((other) => other.speaker_key !== item.speaker_key));
  }, [rename]);

  // Lista estável entre renderizações: as linhas da transcrição dependem dela.
  const visible = useMemo(
    () => (isRecording ? visibleSuggestions(suggestions, dismissed) : NONE),
    [isRecording, suggestions, dismissed],
  );

  return { suggestions: visible, confirm, dismiss };
}
