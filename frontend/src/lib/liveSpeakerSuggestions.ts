import { invoke } from '@tauri-apps/api/core';
import { isMineKey } from '@/lib/workspace';

/**
 * Sugestões de nome durante a gravação: a cada tanto tempo, o que foi dito até
 * ali vai para o Rust, que procura apresentações, agradecimentos e "passo a
 * palavra para…". Nada é renomeado sem o clique em Confirmar.
 */

/** Intervalo mínimo entre duas procuras. */
export const LIVE_SUGGESTION_GAP_MS = 25_000;
/** Falas novas de outras vozes (não do microfone) antes de procurar de novo. */
export const LIVE_SUGGESTION_MIN_NEW_LINES = 3;

export interface LiveTurnInput {
  speaker?: string | null;
  speaker_key?: string | null;
  text: string;
  audio_start_time?: number | null;
}

export interface LiveTurn {
  speakerKey: string;
  label: string;
  text: string;
  startTime?: number;
}

/** Falas que interessam: com voz conhecida e com texto. */
export function liveTurnsFrom(transcripts: readonly LiveTurnInput[]): LiveTurn[] {
  const turns: LiveTurn[] = [];
  for (const item of transcripts) {
    const speakerKey = item.speaker_key?.trim();
    const text = item.text?.trim();
    if (!speakerKey || !text) continue;
    const turn: LiveTurn = { speakerKey, label: item.speaker?.trim() ?? '', text };
    if (typeof item.audio_start_time === 'number' && Number.isFinite(item.audio_start_time)) {
      turn.startTime = item.audio_start_time;
    }
    turns.push(turn);
  }
  return turns;
}

/** Quantas falas vieram de vozes da chamada (o microfone não ganha sugestão). */
export function callLineCount(transcripts: readonly LiveTurnInput[]): number {
  let count = 0;
  for (const item of transcripts) {
    const key = item.speaker_key?.trim();
    if (key && !isMineKey(key) && item.text?.trim()) count += 1;
  }
  return count;
}

/** Procura de novo só com falas novas da chamada e depois do intervalo. */
export function shouldAskForNames(input: {
  now: number;
  lastAskedAt: number | null;
  lastLineCount: number;
  lineCount: number;
}): boolean {
  if (input.lineCount - input.lastLineCount < LIVE_SUGGESTION_MIN_NEW_LINES) return false;
  return input.lastAskedAt === null || input.now - input.lastAskedAt >= LIVE_SUGGESTION_GAP_MS;
}

export interface LiveSuggestionFeedback {
  speakerKey: string;
  name: string;
  status: 'dismissed' | 'confirmed';
}

const pendingLiveFeedback = new Map<string, LiveSuggestionFeedback>();

function feedbackKey(speakerKey: string, name: string): string {
  return `${speakerKey}:${name.toLowerCase()}`;
}

/** Guarda uma recusa ou confirmação feita durante a gravação para gravar ao salvar a reunião. */
export function recordLiveSuggestionFeedback(entry: LiveSuggestionFeedback): void {
  const speakerKey = entry.speakerKey.trim();
  const name = entry.name.trim().replace(/\s+/g, ' ');
  if (!speakerKey || !name) return;
  pendingLiveFeedback.set(feedbackKey(speakerKey, name), {
    speakerKey,
    name,
    status: entry.status,
  });
}

/** Recusas já feitas nesta gravação, no formato usado pela tela (`chave:nome`). */
export function pendingDismissedKeys(): string[] {
  return Array.from(pendingLiveFeedback.values())
    .filter((item) => item.status === 'dismissed')
    .map((item) => `${item.speakerKey}:${item.name}`);
}

/** Devolve e limpa a fila de recusas/confirmações da gravação atual. */
export function takePendingLiveSuggestionFeedback(): LiveSuggestionFeedback[] {
  const items = Array.from(pendingLiveFeedback.values());
  pendingLiveFeedback.clear();
  return items;
}

/** Descarta recusas/confirmações pendentes (nova gravação ou descarte). */
export function clearPendingLiveSuggestionFeedback(): void {
  pendingLiveFeedback.clear();
}

/** Grava no banco todas as recusas/confirmações feitas durante a gravação. */
export async function flushPendingLiveSuggestionFeedback(
  meetingId: string,
  persist: (meetingId: string, item: LiveSuggestionFeedback) => Promise<unknown> = (id, item) =>
    invoke('api_record_speaker_suggestion_feedback', {
      meetingId: id,
      speakerKey: item.speakerKey,
      name: item.name,
      status: item.status,
    }),
): Promise<number> {
  if (!meetingId) return 0;
  const items = takePendingLiveSuggestionFeedback();
  if (items.length === 0) return 0;
  const results = await Promise.allSettled(items.map((item) => persist(meetingId, item)));
  return results.filter((result) => result.status === 'fulfilled').length;
}
