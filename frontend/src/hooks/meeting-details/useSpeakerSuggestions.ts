import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke as invokeTauri } from '@tauri-apps/api/core';

export interface SpeakerNameSuggestion {
  speaker_key: string;
  label: string;
  name: string;
  confidence: number;
  reason: string;
  /** As palavras que entregaram o nome, encurtadas; vazio quando a sugestão vem por eliminação. */
  excerpt?: string;
}

/** Nome sugerido de cada voz, para o seletor de nomes oferecer primeiro. */
export function suggestedNameByVoice(suggestions: readonly SpeakerNameSuggestion[]): Record<string, string> {
  const map: Record<string, string> = {};
  for (const item of suggestions) {
    if (!(item.speaker_key in map)) map[item.speaker_key] = item.name;
  }
  return map;
}

function foldSimple(value: string): string {
  return value
    .trim()
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '');
}

function samePersonName(a: string, b: string): boolean {
  const fa = foldSimple(a);
  const fb = foldSimple(b);
  if (!fa || !fb) return false;
  if (fa === fb) return true;
  const firstA = fa.split(/\s+/)[0] ?? '';
  const firstB = fb.split(/\s+/)[0] ?? '';
  return (!fa.includes(' ') && fa === firstB) || (!fb.includes(' ') && fb === firstA);
}

/** Drops suggestions the person already dismissed (matching full or first name). */
export function visibleSuggestions(
  suggestions: SpeakerNameSuggestion[],
  dismissed: ReadonlySet<string>,
): SpeakerNameSuggestion[] {
  const pairs: Array<[string, string]> = [];
  for (const entry of dismissed) {
    const idx = entry.lastIndexOf(':');
    if (idx < 0) continue;
    pairs.push([entry.slice(0, idx), entry.slice(idx + 1)]);
  }
  return suggestions.filter(
    (item) =>
      !pairs.some(
        ([key, name]) => key === item.speaker_key && samePersonName(name, item.name),
      ),
  );
}

/**
 * Name suggestions for the speakers of a saved meeting. They are only
 * suggestions: `confirm` renames through the caller's own rename function.
 */
export function useSpeakerSuggestions(
  meetingId: string | undefined,
  transcriptCount: number,
  rename: (speakerKey: string, displayName: string) => Promise<void>,
  /** Muda quando as vozes da reunião foram recuperadas: procura de novo. */
  refreshKey = 0,
) {
  const [suggestions, setSuggestions] = useState<SpeakerNameSuggestion[]>([]);
  const [dismissed, setDismissed] = useState<Set<string>>(new Set());

  useEffect(() => {
    setDismissed(new Set());
    if (!meetingId || transcriptCount === 0) {
      setSuggestions([]);
      return;
    }
    let cancelled = false;
    (async () => {
      try {
        const found = await invokeTauri('api_suggest_speaker_names', { meetingId }) as SpeakerNameSuggestion[];
        if (!cancelled) setSuggestions(found);
      } catch (error) {
        // A convenience only: no suggestions is the same as none found.
        console.error('Speaker name suggestions failed:', error);
        if (!cancelled) setSuggestions([]);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [meetingId, transcriptCount > 0, refreshKey]); // eslint-disable-line react-hooks/exhaustive-deps

  const recordFeedback = useCallback(
    (item: SpeakerNameSuggestion, status: 'dismissed' | 'confirmed') => {
      if (!meetingId) return;
      void invokeTauri('api_record_speaker_suggestion_feedback', {
        meetingId,
        speakerKey: item.speaker_key,
        name: item.name,
        status,
      }).catch((error) => {
        console.error('Speaker suggestion feedback failed:', error);
      });
    },
    [meetingId],
  );

  const dismiss = useCallback(
    (item: SpeakerNameSuggestion) => {
      setDismissed((previous) => new Set(previous).add(`${item.speaker_key}:${item.name}`));
      recordFeedback(item, 'dismissed');
    },
    [recordFeedback],
  );

  const dismissAll = useCallback(() => {
    setDismissed(new Set(suggestions.map((item) => `${item.speaker_key}:${item.name}`)));
    for (const item of suggestions) {
      recordFeedback(item, 'dismissed');
    }
  }, [suggestions, recordFeedback]);

  const confirm = useCallback(
    async (item: SpeakerNameSuggestion) => {
      await rename(item.speaker_key, item.name);
      recordFeedback(item, 'confirmed');
      setSuggestions((previous) => previous.filter((other) => other.speaker_key !== item.speaker_key));
    },
    [rename, recordFeedback],
  );

  // Lista estável entre renderizações: o seletor de nomes depende dela.
  const visible = useMemo(() => visibleSuggestions(suggestions, dismissed), [suggestions, dismissed]);

  return {
    suggestions: visible,
    confirm,
    dismiss,
    dismissAll,
  };
}
