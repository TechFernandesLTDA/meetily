import { afterEach, beforeEach, expect, mock, test } from 'bun:test';
import { act, create, type ReactTestRenderer } from 'react-test-renderer';
import * as sonner from 'sonner';

(globalThis as Record<string, unknown>).IS_REACT_ACT_ENVIRONMENT = true;

let stored = ['Ana', 'Bruno'];
let broken = false;
const invoke = mock(async (command: string, args?: { name: string | null }) => {
  if (command === 'saved_voices_list') {
    if (broken) throw new Error('banco ocupado');
    return stored;
  }
  if (command === 'saved_voices_delete') {
    stored = args?.name ? stored.filter((name) => name !== args.name) : [];
    return stored;
  }
  throw new Error(`unexpected ${command}`);
});
// O card também puxa `@tauri-apps/api/event`, que precisa dos outros nomes do core.
const core = { ...(await import('@tauri-apps/api/core')) };
mock.module('@tauri-apps/api/core', () => ({ ...core, invoke, convertFileSrc: (path: string) => path }));
mock.module('sonner', () => ({ ...sonner, toast: Object.assign(() => {}, { success: () => {}, error: () => {} }) }));

const { SavedVoicesCard } = await import('../../src/components/VoiceModel/SavedVoicesCard');

let renderer: ReactTestRenderer;
beforeEach(() => { stored = ['Ana', 'Bruno']; broken = false; });
afterEach(async () => { await act(async () => renderer.unmount()); });

const buttons = () => renderer.root.findAllByType('button');
const press = (test: (props: Record<string, unknown>, text: string) => boolean) => act(async () => {
  const text = (node: { children: unknown[] }): string => node.children.map((child) => (typeof child === 'string' ? child : text(child as never))).join('');
  buttons().find((button) => test(button.props, text(button as never)))!.props.onClick();
});

test('apagar pede confirmação, para uma voz e para todas', async () => {
  await act(async () => { renderer = create(<SavedVoicesCard />); });
  expect(JSON.stringify(renderer.toJSON())).toContain('Bruno');
  await press((props) => props['aria-label'] === 'Apagar a voz de Ana');
  expect(stored).toEqual(['Ana', 'Bruno']);
  await press((_, text) => text === 'Sim, apagar');
  expect(stored).toEqual(['Bruno']);
  await press((_, text) => text === 'Apagar todas');
  expect(stored).toEqual(['Bruno']);
  await press((_, text) => text === 'Sim, apagar');
  expect(stored).toEqual([]);
  expect(JSON.stringify(renderer.toJSON())).toContain('Nenhuma voz salva');
});

test('se a lista não abre, o cartão diz isso e deixa tentar de novo', async () => {
  broken = true;
  await act(async () => { renderer = create(<SavedVoicesCard />); });
  expect(JSON.stringify(renderer.toJSON())).toContain('Não foi possível ler as vozes salvas');
  broken = false;
  stored = ['Caio'];
  await press((_, text) => text === 'Tentar de novo');
  expect(JSON.stringify(renderer.toJSON())).toContain('Caio');
});
