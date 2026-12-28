import { afterAll, afterEach, expect, mock, test } from 'bun:test';
import React from 'react';
import { act, create, type ReactTestRenderer } from 'react-test-renderer';
import * as sonner from 'sonner';
import * as navigation from 'next/navigation';
import * as core from '@tauri-apps/api/core';

(globalThis as Record<string, unknown>).IS_REACT_ACT_ENVIRONMENT = true;

const original = { core: { ...core }, sonner: { ...sonner }, navigation: { ...navigation } };

let calls: Record<string, unknown>[] = [];
let filesLeft = true;
const said: string[] = [];
const say = (title: string, options?: { description?: string }) => { said.push(`${title}|${options?.description ?? ''}`); };
mock.module('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: Record<string, unknown>) => {
    if (command !== 'api_delete_meeting') return null;
    calls.push(args);
    return { status: 'success', filesLeft };
  },
  convertFileSrc: (path: string) => path,
}));
mock.module('sonner', () => ({ ...original.sonner, toast: Object.assign(() => {}, { success: say, error: say, warning: say, loading: () => 1 }) }));
mock.module('next/navigation', () => ({ ...original.navigation, useRouter: () => ({ push: () => {} }) }));
const sidebar = { ...(await import('../../src/components/Sidebar/SidebarProvider')) };
mock.module('../../src/components/Sidebar/SidebarProvider', () => ({
  ...sidebar,
  useSidebar: () => ({
    meetings: [], setMeetings: () => {}, currentMeeting: null, setCurrentMeeting: () => {}, organizedMeetings: [],
    organizeAvailable: false, upsertOrganizedMeeting: () => {}, removeOrganizedMeeting: () => {}, setOrganizedMeetings: () => {},
  }),
}));
// Module mocks outlive the file: put the real ones back for the next files.
afterAll(() => {
  mock.module('@tauri-apps/api/core', () => original.core);
  mock.module('sonner', () => original.sonner);
  mock.module('next/navigation', () => original.navigation);
  mock.module('../../src/components/Sidebar/SidebarProvider', () => sidebar);
});

const { useMeetingActions } = await import('../../src/components/Organize/MeetingActions');
const { ConfirmationModal } = await import('../../src/components/ConfirmationModel/confirmation-modal');

let hook: ReturnType<typeof useMeetingActions>;
function Host() {
  hook = useMeetingActions();
  return null;
}
let renderer: ReactTestRenderer;
afterEach(async () => { await act(async () => renderer.unmount()); });

// The dialog lives in a portal, so its elements are read from what the hook returns.
const find = (node: React.ReactNode, match: (element: React.ReactElement<any>) => boolean): React.ReactElement<any> | undefined => {
  for (const child of React.Children.toArray(node)) {
    if (!React.isValidElement<any>(child)) continue;
    if (match(child)) return child;
    const inside = find(child.props.children, match);
    if (inside) return inside;
  }
  return undefined;
};
const modal = () => find(hook.dialogs, (element) => element.type === ConfirmationModal)!;
const checkbox = () => find(modal().props.children, (element) => element.props.type === 'checkbox')!;
const ask = (id: string) => act(async () => { hook.actions.remove({ id, title: 'Teste' } as never); });

test('os arquivos só são apagados quando a pessoa marca a opção, e a marca não passa para a próxima', async () => {
  await act(async () => { renderer = create(<Host />); });

  await ask('a');
  expect(checkbox().props.checked).toBe(false);
  await act(async () => { modal().props.onConfirm(); });
  expect(calls.at(-1)).toEqual({ meetingId: 'a', deleteFiles: false });
  expect(said.at(-1)).toContain('continuam na pasta de gravações');

  await ask('b');
  await act(async () => { checkbox().props.onChange({ target: { checked: true } }); });
  await act(async () => { modal().props.onConfirm(); });
  expect(calls.at(-1)).toEqual({ meetingId: 'b', deleteFiles: true });
  expect(said.at(-1)).toContain('mas os arquivos ficaram');

  filesLeft = false;
  await ask('c');
  expect(checkbox().props.checked).toBe(false);
  await act(async () => { checkbox().props.onChange({ target: { checked: true } }); });
  await act(async () => { modal().props.onConfirm(); });
  expect(said.at(-1)).toBe('Reunião excluída|');
});
