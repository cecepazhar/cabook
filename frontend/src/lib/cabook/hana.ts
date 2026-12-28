import { invoke_cabookHana } from '$lib/api/generated_bindings';
import type { HanaBridge } from '@cecepazhar/hana-ui';

export const hana = <T = any>(request: { op: string } & Record<string, unknown>): Promise<T> =>
  invoke_cabookHana(request) as Promise<T>;

export const bridgeFor = (book: () => string): HanaBridge => ({
  ask: (text) => hana({ op: 'ask', book: book(), text }),
  confirm: (id) => hana({ op: 'confirm', id }),
  cancel: (id) => hana({ op: 'cancel', id }),
  undo: (id) => hana({ op: 'undo', id }),
  consent: () => hana({ op: 'consent' }),
});
