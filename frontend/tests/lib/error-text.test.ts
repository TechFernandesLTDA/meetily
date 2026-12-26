import { describe, expect, test } from 'bun:test';
import { errorText, translateError } from '../../src/lib/errorText';

describe('errorText', () => {
  test('translates the error and its cause', () => {
    expect(errorText('Failed to start recording: Recording already in progress')).toBe(
      'Não foi possível iniciar a gravação. Já existe uma gravação em andamento.',
    );
    expect(errorText(new Error('Import failed: No speech detected in audio file'))).toBe(
      'Não foi possível importar. Nenhuma fala foi encontrada no áudio.',
    );
  });

  test('keeps names and an unknown cause', () => {
    expect(errorText("Audio device 'MacBook Pro Microphone' not found; select an available device")).toContain('"MacBook Pro Microphone"');
    expect(errorText("Model 'large-v3' is corrupted. Please delete it and download again from the settings.")).toStartWith('O modelo large-v3 está danificado');
    expect(errorText("Failed to load Whisper model 'small': bad magic 7")).toBe('Não foi possível carregar o modelo. (bad magic 7)');
  });

  test('leaves Portuguese and unknown messages as they came', () => {
    expect(errorText('A chave expirou.')).toBe('A chave expirou.');
    expect(errorText('xyz 42')).toBe('xyz 42');
    expect(translateError('xyz 42')).toBeNull();
  });

  test('reads event payloads and survives empty errors', () => {
    expect(errorText({ error: 'x', userMessage: 'Recording cannot start: Device not found: Mic' })).toStartWith('Não foi possível iniciar a gravação. O aparelho');
    for (const empty of [undefined, null, '', {}, new Error('')]) expect(errorText(empty)).toBe('Algo deu errado.');
    expect(errorText(undefined, 'Outro texto')).toBe('Outro texto');
  });

  test('explains system failures by what to do', () => {
    expect(errorText('Failed to create file: No space left on device (os error 28)')).toContain('disco está cheio');
    expect(errorText('Connection failed with status 401: {"error":"bad key"}')).toBe('O servidor recusou a chave de API.');
  });
});

/** Um erro novo num comando destas áreas precisa de tradução. */
test('errors returned by the user-facing commands have a translation', async () => {
  const files = ['audio/recording_commands.rs', 'audio/import.rs', 'audio/retranscription.rs', 'whisper_engine/commands.rs', 'parakeet_engine/commands.rs', 'audio/transcription/engine.rs'];
  const missing: string[] = [];
  for (const file of files) {
    const source = (await Bun.file(`${import.meta.dir}/../../src-tauri/src/${file}`).text()).split('#[cfg(test)]\nmod')[0];
    const pattern = /(?:\bErr\(|\.map_err\(|ok_or(?:_else)?\(|"userMessage":|anyhow!\()(?:\s|\|\w*\||format!\(|anyhow!\(|\{)*"((?:[^"\\]|\\.)+)"/g;
    for (const [, text] of source.matchAll(pattern)) {
      const sample = text.replace(/\{:?[^}]*\}/g, 'x1');
      if (!/[áéíóúãõç]/i.test(sample) && sample.includes(' ') && !translateError(sample)) missing.push(`${file}: ${text}`);
    }
  }
  expect(missing).toEqual([]);
});
