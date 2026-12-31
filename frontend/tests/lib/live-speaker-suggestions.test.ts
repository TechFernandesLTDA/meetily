import { describe, expect, test } from 'bun:test';
import {
  LIVE_SUGGESTION_GAP_MS,
  callLineCount,
  clearPendingLiveSuggestionFeedback,
  pendingDismissedKeys,
  flushPendingLiveSuggestionFeedback,
  liveTurnsFrom,
  recordLiveSuggestionFeedback,
  shouldAskForNames,
  takePendingLiveSuggestionFeedback,
  type LiveSuggestionFeedback,
} from '../../src/lib/liveSpeakerSuggestions';

describe('falas mandadas para a sugestão ao vivo', () => {
  test('só falas com voz e texto, com o rótulo atual', () => {
    expect(liveTurnsFrom([
      { speaker: 'Pessoa 1', speaker_key: 'system:1', text: ' Meu nome é Carla. ' },
      { speaker: 'Pessoa 2', speaker_key: '', text: 'sem voz' },
      { speaker: null, speaker_key: 'system:2', text: '   ' },
      { speaker: null, speaker_key: 'mic:0', text: 'Oi' },
    ])).toEqual([
      { speakerKey: 'system:1', label: 'Pessoa 1', text: 'Meu nome é Carla.' },
      { speakerKey: 'mic:0', label: '', text: 'Oi' },
    ]);
  });

  test('a contagem ignora o microfone e falas vazias', () => {
    expect(callLineCount([
      { speaker_key: 'system:1', text: 'a' },
      { speaker_key: 'mic:0', text: 'b' },
      { speaker_key: 'mic', text: 'c' },
      { speaker_key: 'system:2', text: ' ' },
      { speaker_key: 'system:2', text: 'd' },
    ])).toBe(2);
  });
});

describe('quando procurar nomes de novo', () => {
  test('a primeira procura espera algumas falas da chamada', () => {
    expect(shouldAskForNames({ now: 0, lastAskedAt: null, lastLineCount: 0, lineCount: 2 })).toBe(false);
    expect(shouldAskForNames({ now: 0, lastAskedAt: null, lastLineCount: 0, lineCount: 3 })).toBe(true);
  });

  test('depois, só com falas novas e passado o intervalo', () => {
    const asked = { lastAskedAt: 1_000, lastLineCount: 10 };
    expect(shouldAskForNames({ ...asked, now: 1_000 + LIVE_SUGGESTION_GAP_MS - 1, lineCount: 30 })).toBe(false);
    expect(shouldAskForNames({ ...asked, now: 1_000 + LIVE_SUGGESTION_GAP_MS, lineCount: 12 })).toBe(false);
    expect(shouldAskForNames({ ...asked, now: 1_000 + LIVE_SUGGESTION_GAP_MS, lineCount: 13 })).toBe(true);
  });
});

describe('fila de recusas e confirmações ao vivo', () => {
  test('normaliza espaços, ignora vazio e substitui status do mesmo par', () => {
    clearPendingLiveSuggestionFeedback();
    recordLiveSuggestionFeedback({ speakerKey: '  ', name: 'Carla', status: 'dismissed' });
    recordLiveSuggestionFeedback({ speakerKey: 'system:1', name: '   ', status: 'dismissed' });
    recordLiveSuggestionFeedback({ speakerKey: 'system:1', name: ' Carla   Mendes ', status: 'dismissed' });
    recordLiveSuggestionFeedback({ speakerKey: 'system:1', name: 'carla mendes', status: 'confirmed' });
    recordLiveSuggestionFeedback({ speakerKey: 'system:2', name: 'Bruno', status: 'dismissed' });

    expect(takePendingLiveSuggestionFeedback()).toEqual([
      { speakerKey: 'system:1', name: 'carla mendes', status: 'confirmed' },
      { speakerKey: 'system:2', name: 'Bruno', status: 'dismissed' },
    ]);
    expect(takePendingLiveSuggestionFeedback()).toEqual([]);
  });

  test('flush salva cada item, tolera erro individual e limpa a fila', async () => {
    clearPendingLiveSuggestionFeedback();
    recordLiveSuggestionFeedback({ speakerKey: 'system:1', name: 'Marina', status: 'dismissed' });
    recordLiveSuggestionFeedback({ speakerKey: 'system:2', name: 'Paulo', status: 'confirmed' });

    const saved: Array<{ meetingId: string; item: LiveSuggestionFeedback }> = [];
    const count = await flushPendingLiveSuggestionFeedback('m-42', async (meetingId, item) => {
      if (item.name === 'Marina') throw new Error('falha simulada');
      saved.push({ meetingId, item });
    });

    expect(count).toBe(1);
    expect(saved).toEqual([
      { meetingId: 'm-42', item: { speakerKey: 'system:2', name: 'Paulo', status: 'confirmed' } },
    ]);
    expect(takePendingLiveSuggestionFeedback()).toEqual([]);
  });

  test('flush sem meetingId não consome a fila e clear limpa tudo', async () => {
    clearPendingLiveSuggestionFeedback();
    recordLiveSuggestionFeedback({ speakerKey: 'system:1', name: 'Helena', status: 'dismissed' });

    expect(await flushPendingLiveSuggestionFeedback('')).toBe(0);
    expect(takePendingLiveSuggestionFeedback()).toHaveLength(1);

    recordLiveSuggestionFeedback({ speakerKey: 'system:3', name: 'Rafael', status: 'dismissed' });
    clearPendingLiveSuggestionFeedback();
    expect(takePendingLiveSuggestionFeedback()).toEqual([]);
  });

  test('recusas voltam ao reabrir a tela no meio da gravação', () => {
    clearPendingLiveSuggestionFeedback();
    recordLiveSuggestionFeedback({ speakerKey: 'system:1', name: 'Helena', status: 'dismissed' });
    recordLiveSuggestionFeedback({ speakerKey: 'system:2', name: 'Marcos', status: 'confirmed' });

    expect(pendingDismissedKeys()).toEqual(['system:1:Helena']);
    // Ler não consome a fila: ela ainda vai para o banco ao salvar.
    expect(takePendingLiveSuggestionFeedback()).toHaveLength(2);
  });
});
