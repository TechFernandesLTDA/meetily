import { afterEach, expect, mock, test } from 'bun:test';
import { act, create, type ReactTestRenderer } from 'react-test-renderer';
import * as sonner from 'sonner';

(globalThis as Record<string, unknown>).IS_REACT_ACT_ENVIRONMENT = true;

let stored = ['Ana', 'Bruno'];
const invoke = mock(async (command: string, args?: { name: string | null }) => {
  if (command === 'saved_voices_list') return stored;
  if (command === 'saved_voices_delete') {
    stored = args?.name ? stored.filter((name) => name !== args.name) : [];
    return stored;
  }
  throw new Error(`unexpected ${command}`);
});
mock.module('@tauri-apps/api/core', () => ({ invoke, convertFileSrc: (path: string) => path }));
mock.module('sonner', () => ({ ...sonner, toast: Object.assign(() => {}, { success: () => {}, error: () => {} }) }));

const { SavedVoicesCard } = await import('../../src/components/VoiceModel/SavedVoicesCard');

let renderer: ReactTestRenderer;
afterEach(async () => { await act(async () => renderer.unmount()); });

const buttons = () => renderer.root.findAllByType('button');
const press = (test: (props: Record<string, unknown>, text: string) => boolean) => act(async () => {
  const text = (node: { children: unknown[] }): string => node.children.map((child) => (typeof child === 'string' ? child : text(child as never))).join('');
  buttons().find((button) => test(button.props, text(button as never)))!.props.onClick();
});

test('uma voz pode ser apagada sozinha; todas, só depois de confirmar', async () => {
  await act(async () => { renderer = create(<SavedVoicesCard />); });
  expect(JSON.stringify(renderer.toJSON())).toContain('Bruno');
  await press((props) => props['aria-label'] === 'Apagar a voz de Ana');
  expect(stored).toEqual(['Bruno']);
  await press((_, text) => text === 'Apagar todas');
  expect(stored).toEqual(['Bruno']);
  await press((_, text) => text === 'Apagar todas');
  expect(stored).toEqual([]);
  expect(JSON.stringify(renderer.toJSON())).toContain('Nenhuma voz salva');
});
